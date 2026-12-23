use crate::{
    NewFile, Open, OpenMode, PathList, RecentWorkspace, SerializedWorkspaceLocation, Workspace,
    WorkspaceSettings,
    item::{Item, ItemEvent},
    persistence::WorkspaceDb,
};
use git::Clone as GitClone;
use gpui::{
    Action, App, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    ParentElement, Render, Styled, Task, TaskExt, WeakEntity, Window, actions, rgb, svg,
};
use menu::{SelectNext, SelectPrevious};
use release_channel::AppVersion;

use gpui::AnyElement;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use settings::{DefaultOpenBehavior, Settings};
use ui::{ButtonLike, KeyBinding, prelude::*};
use util::{ResultExt, paths::PathExt};
use zed_actions::{Extensions, OpenKeymap, OpenOnboarding, OpenSettings, command_palette};

#[derive(PartialEq, Clone, Debug, Deserialize, Serialize, JsonSchema, Action)]
#[action(namespace = welcome)]
#[serde(transparent)]
pub struct OpenRecentProject {
    pub index: usize,
}

actions!(
    zed,
    [
        /// Show the Zed welcome screen
        ShowWelcome
    ]
);

const CONTENT_WIDTH: f32 = 520.;
const GROUP_RADIUS: f32 = 12.;

/// The app icon, drawn natively so it stays crisp at any size. Brand colours are fixed, not themed.
#[derive(IntoElement)]
pub struct AppMark {
    size: Pixels,
}

impl AppMark {
    /// Draws the icon as a square of `size`.
    pub fn new(size: Pixels) -> Self {
        Self { size }
    }
}

impl RenderOnce for AppMark {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let size = self.size;
        let unit = size / 824.;
        div()
            .relative()
            .size(size)
            .rounded(unit * 185.)
            .bg(rgb(0x1E1F22))
            .child(
                svg()
                    .absolute()
                    .size(size)
                    .path("images/grue_chevron.svg")
                    .text_color(rgb(0x8AB4F8)),
            )
            .child(
                div()
                    .absolute()
                    .left(unit * 510.)
                    .top(unit * 230.)
                    .w(unit * 84.)
                    .h(unit * 364.)
                    .rounded(unit * 42.)
                    .bg(rgb(0xFFFFFF)),
            )
    }
}

#[derive(IntoElement)]
struct ActionTile {
    label: SharedString,
    icon: IconName,
    action: Box<dyn Action>,
    tab_index: usize,
    focus_handle: FocusHandle,
}

impl RenderOnce for ActionTile {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors();
        let hover = colors.element_hover;
        let binding = KeyBinding::for_action_in(&*self.action, &self.focus_handle, cx)
            .size(rems_from_px(11_f32));

        pressable(
            SharedString::from(format!("welcome-tile-{}", self.tab_index)),
            self.tab_index,
            hover,
            colors.element_active,
        )
        .flex_1()
        .h(px(76.))
        .flex()
        .flex_col()
        .gap_2()
        .items_center()
        .justify_center()
        .rounded(px(GROUP_RADIUS))
        .border_1()
        .border_color(colors.border_variant)
        .bg(colors.element_background.opacity(0.35))
        .child(
            Icon::new(self.icon)
                .color(Color::Accent)
                .size(IconSize::Custom(rems_from_px(20_f32))),
        )
        .child(
            h_flex()
                .gap_1p5()
                .child(Label::new(self.label).weight(gpui::FontWeight::MEDIUM))
                .child(binding),
        )
        .on_click(move |_, window, cx| self.focus_handle.dispatch_action(&*self.action, window, cx))
    }
}

/// A focusable, clickable surface whose hover and focus fill follow its own corner radius.
fn pressable(
    id: SharedString,
    tab_index: usize,
    hover: gpui::Hsla,
    active: gpui::Hsla,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .tab_index(tab_index as isize)
        .tab_stop(true)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .focus_visible(move |style| style.bg(hover))
        .active(move |style| style.bg(active))
}

#[derive(IntoElement)]
struct ListRow {
    title: SharedString,
    detail: Option<SharedString>,
    action: Box<dyn Action>,
    tab_index: usize,
    focus_handle: FocusHandle,
}

impl RenderOnce for ListRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors();
        let binding = KeyBinding::for_action_in(&*self.action, &self.focus_handle, cx)
            .size(rems_from_px(11_f32));

        pressable(
            SharedString::from(format!("welcome-row-{}", self.tab_index)),
            self.tab_index,
            colors.element_selected,
            colors.element_active,
        )
        .w_full()
        .h(px(if self.detail.is_some() { 48. } else { 36. }))
        .px_3()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .rounded(px(GROUP_RADIUS - 4.))
        .child(
            v_flex()
                .min_w_0()
                .child(
                    Label::new(self.title)
                        .weight(gpui::FontWeight::MEDIUM)
                        .truncate(),
                )
                .children(self.detail.map(|detail| {
                    Label::new(detail)
                        .size(LabelSize::Small)
                        .color(Color::Muted)
                        .truncate()
                })),
        )
        .child(binding)
        .on_click(move |_, window, cx| self.focus_handle.dispatch_action(&*self.action, window, cx))
    }
}

struct Entry {
    icon: IconName,
    title: &'static str,
    action: &'static dyn Action,
}

const GET_STARTED: [Entry; 3] = [
    Entry {
        icon: IconName::Plus,
        title: "New File",
        action: &NewFile,
    },
    Entry {
        icon: IconName::FolderOpen,
        title: "Open Folder",
        action: &Open::DEFAULT,
    },
    Entry {
        icon: IconName::GitBranch,
        title: "Clone",
        action: &GitClone,
    },
];

const CONFIGURE: [Entry; 3] = [
    Entry {
        icon: IconName::Settings,
        title: "Open Settings",
        action: &OpenSettings,
    },
    Entry {
        icon: IconName::Keyboard,
        title: "Customize Keymaps",
        action: &OpenKeymap,
    },
    Entry {
        icon: IconName::Blocks,
        title: "Explore Extensions",
        action: &Extensions {
            category_filter: None,
            id: None,
        },
    },
];

pub struct WelcomePage {
    workspace: WeakEntity<Workspace>,
    focus_handle: FocusHandle,
    fallback_to_recent_projects: bool,
    recent_workspaces: Option<Vec<RecentWorkspace>>,
}

impl WelcomePage {
    pub fn new(
        workspace: WeakEntity<Workspace>,
        fallback_to_recent_projects: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        cx.on_focus(&focus_handle, window, |_, _, cx| cx.notify())
            .detach();

        if fallback_to_recent_projects {
            let fs = workspace
                .upgrade()
                .map(|ws| ws.read(cx).app_state().fs.clone());
            let db = WorkspaceDb::global(cx);
            cx.spawn_in(window, async move |this: WeakEntity<Self>, cx| {
                let Some(fs) = fs else { return };
                let workspaces = db
                    .recent_project_workspaces(fs.as_ref())
                    .await
                    .log_err()
                    .unwrap_or_default();

                this.update(cx, |this, cx| {
                    this.recent_workspaces = Some(workspaces);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }

        WelcomePage {
            workspace,
            focus_handle,
            fallback_to_recent_projects,
            recent_workspaces: None,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn show_recent_projects_for_photos(&mut self, folders: &[&std::path::Path]) {
        self.fallback_to_recent_projects = true;
        self.recent_workspaces = Some(
            folders
                .iter()
                .enumerate()
                .map(|(index, folder)| RecentWorkspace {
                    workspace_id: crate::WorkspaceId::from_i64(index as i64 + 1),
                    location: SerializedWorkspaceLocation::Local,
                    paths: PathList::new(&[folder]),
                    identity_paths: PathList::new(&[folder]),
                    path_style: None,
                    timestamp: chrono::Utc::now(),
                })
                .collect(),
        );
    }

    fn select_next(&mut self, _: &SelectNext, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_next(cx);
        cx.notify();
    }

    fn select_previous(&mut self, _: &SelectPrevious, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_prev(cx);
        cx.notify();
    }

    fn open_recent_project(
        &mut self,
        action: &OpenRecentProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(recent_workspaces) = &self.recent_workspaces {
            if let Some(workspace) = recent_workspaces.get(action.index) {
                let is_local = matches!(workspace.location, SerializedWorkspaceLocation::Local);

                if is_local {
                    let paths = workspace.paths.paths().to_vec();
                    let open_mode = match WorkspaceSettings::get_global(cx).default_open_behavior {
                        DefaultOpenBehavior::ExistingWindow => OpenMode::Activate,
                        DefaultOpenBehavior::NewWindow => OpenMode::NewWindow,
                    };
                    self.workspace
                        .update(cx, |workspace, cx| {
                            workspace
                                .open_workspace_for_paths(open_mode, paths, window, cx)
                                .detach_and_log_err(cx);
                        })
                        .log_err();
                } else {
                    use zed_actions::OpenRecent;
                    window.dispatch_action(OpenRecent::default().boxed_clone(), cx);
                }
            }
        }
    }

    fn render_group(&self, title: &'static str, rows: Vec<ListRow>, cx: &App) -> AnyElement {
        let colors = cx.theme().colors();
        v_flex()
            .w_full()
            .gap_1p5()
            .child(
                div().px_3().child(
                    Label::new(title)
                        .size(LabelSize::Small)
                        .weight(gpui::FontWeight::SEMIBOLD)
                        .color(Color::Muted),
                ),
            )
            .child(
                v_flex()
                    .w_full()
                    .p_1()
                    .gap_0p5()
                    .rounded(px(GROUP_RADIUS))
                    .border_1()
                    .border_color(colors.border_variant)
                    .bg(colors.element_background.opacity(0.35))
                    .children(rows),
            )
            .into_any_element()
    }

    fn render_palette_hint(&self, tab_index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus_handle.clone();
        ButtonLike::new("welcome-all-commands")
            .tab_index(tab_index as isize)
            .child(
                h_flex()
                    .px_1()
                    .gap_2()
                    .child(
                        KeyBinding::for_action_in(&command_palette::Toggle, &self.focus_handle, cx)
                            .size(rems_from_px(11_f32)),
                    )
                    .child(
                        Label::new("All commands")
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    ),
            )
            .on_click(move |_, window, cx| {
                focus.dispatch_action(&command_palette::Toggle, window, cx)
            })
    }
}

impl Render for WelcomePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tab_index = 0;
        let mut next_tab = || {
            tab_index += 1;
            tab_index - 1
        };

        let tiles = GET_STARTED
            .iter()
            .map(|entry| ActionTile {
                label: entry.title.into(),
                icon: entry.icon,
                action: entry.action.boxed_clone(),
                tab_index: next_tab(),
                focus_handle: self.focus_handle.clone(),
            })
            .collect::<Vec<_>>();

        let recent_rows = self
            .recent_workspaces
            .as_ref()
            .into_iter()
            .flatten()
            .take(5)
            .enumerate()
            .map(|(index, workspace)| ListRow {
                title: project_name(&workspace.identity_paths).into(),
                detail: Some(project_location(&workspace.identity_paths).into()),
                action: OpenRecentProject { index }.boxed_clone(),
                tab_index: next_tab(),
                focus_handle: self.focus_handle.clone(),
            })
            .collect::<Vec<_>>();

        let showing_recent_projects = self.fallback_to_recent_projects && !recent_rows.is_empty();
        let group = if showing_recent_projects {
            self.render_group("Recent", recent_rows, cx)
        } else {
            let rows = CONFIGURE
                .iter()
                .map(|entry| ListRow {
                    title: entry.title.into(),
                    detail: None,
                    action: entry.action.boxed_clone(),
                    tab_index: next_tab(),
                    focus_handle: self.focus_handle.clone(),
                })
                .collect();
            self.render_group("Configure", rows, cx)
        };

        let hint_tab = next_tab();
        let onboarding_tab = next_tab();
        let version = AppVersion::global(cx);

        h_flex()
            .key_context("Welcome")
            .track_focus(&self.focus_handle(cx))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::open_recent_project))
            .size_full()
            .bg(cx.theme().colors().editor_background)
            .justify_center()
            .child(
                v_flex()
                    .id("welcome-content")
                    .p_8()
                    .w(px(CONTENT_WIDTH + 64.))
                    .h_full()
                    .items_center()
                    .justify_center()
                    .overflow_y_scroll()
                    .child(AppMark { size: px(64.) })
                    .child(
                        div()
                            .mt_4()
                            .text_size(px(26.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(cx.theme().colors().text)
                            .child("Grue"),
                    )
                    .child(
                        Label::new(format!(
                            "Version {}.{}.{}",
                            version.major, version.minor, version.patch
                        ))
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                    )
                    .child(h_flex().w_full().mt_7().gap_2p5().children(tiles))
                    .child(div().w_full().mt_6().child(group))
                    .child(div().mt_5().child(self.render_palette_hint(hint_tab, cx)))
                    .when(!self.fallback_to_recent_projects, |this| {
                        this.child(
                            Button::new("welcome-exit", "Return to Onboarding")
                                .tab_index(onboarding_tab as isize)
                                .label_size(LabelSize::XSmall)
                                .color(Color::Muted)
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(OpenOnboarding.boxed_clone(), cx);
                                }),
                        )
                    }),
            )
    }
}

impl EventEmitter<ItemEvent> for WelcomePage {}

impl Focusable for WelcomePage {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for WelcomePage {
    type Event = ItemEvent;

    fn tab_content_text(&self, _detail: usize, _cx: &App) -> SharedString {
        "Welcome".into()
    }

    fn telemetry_event_text(&self) -> Option<&'static str> {
        Some("New Welcome Page Opened")
    }

    fn show_toolbar(&self) -> bool {
        false
    }

    fn to_item_events(event: &Self::Event, f: &mut dyn FnMut(crate::item::ItemEvent)) {
        f(*event)
    }
}

impl crate::SerializableItem for WelcomePage {
    fn serialized_item_kind() -> &'static str {
        "WelcomePage"
    }

    fn cleanup(
        workspace_id: crate::WorkspaceId,
        alive_items: Vec<crate::ItemId>,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<gpui::Result<()>> {
        crate::delete_unloaded_items(
            alive_items,
            workspace_id,
            "welcome_pages",
            &persistence::WelcomePagesDb::global(cx),
            cx,
        )
    }

    fn deserialize(
        _project: Entity<project::Project>,
        workspace: gpui::WeakEntity<Workspace>,
        workspace_id: crate::WorkspaceId,
        item_id: crate::ItemId,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<gpui::Result<Entity<Self>>> {
        if persistence::WelcomePagesDb::global(cx)
            .get_welcome_page(item_id, workspace_id)
            .ok()
            .is_some_and(|is_open| is_open)
        {
            Task::ready(Ok(
                cx.new(|cx| WelcomePage::new(workspace, false, window, cx))
            ))
        } else {
            Task::ready(Err(anyhow::anyhow!("No welcome page to deserialize")))
        }
    }

    fn serialize(
        &mut self,
        workspace: &mut Workspace,
        item_id: crate::ItemId,
        _closing: bool,
        cx: &mut Context<Self>,
    ) -> Option<Task<gpui::Result<()>>> {
        let workspace_id = workspace.database_id()?;
        let db = persistence::WelcomePagesDb::global(cx);
        Some(cx.background_spawn(
            async move { db.save_welcome_page(item_id, workspace_id, true).await },
        ))
    }

    fn should_serialize(&self, event: &Self::Event) -> bool {
        event == &ItemEvent::UpdateTab
    }
}

mod persistence {
    use crate::WorkspaceDb;
    use db::{
        query,
        sqlez::{domain::Domain, thread_safe_connection::ThreadSafeConnection},
        sqlez_macros::sql,
    };

    pub struct WelcomePagesDb(ThreadSafeConnection);

    impl Domain for WelcomePagesDb {
        const NAME: &str = stringify!(WelcomePagesDb);

        const MIGRATIONS: &[&str] = (&[sql!(
                    CREATE TABLE welcome_pages (
                        workspace_id INTEGER,
                        item_id INTEGER UNIQUE,
                        is_open INTEGER DEFAULT FALSE,

                        PRIMARY KEY(workspace_id, item_id),
                        FOREIGN KEY(workspace_id) REFERENCES workspaces(workspace_id)
                        ON DELETE CASCADE
                    ) STRICT;
        )]);
    }

    db::static_connection!(WelcomePagesDb, [WorkspaceDb]);

    impl WelcomePagesDb {
        query! {
            pub async fn save_welcome_page(
                item_id: crate::ItemId,
                workspace_id: crate::WorkspaceId,
                is_open: bool
            ) -> Result<()> {
                INSERT OR REPLACE INTO welcome_pages(item_id, workspace_id, is_open)
                VALUES (?, ?, ?)
            }
        }

        query! {
            pub fn get_welcome_page(
                item_id: crate::ItemId,
                workspace_id: crate::WorkspaceId
            ) -> Result<bool> {
                SELECT is_open
                FROM welcome_pages
                WHERE item_id = ? AND workspace_id = ?
            }
        }
    }
}

fn project_name(paths: &PathList) -> String {
    let joined = paths
        .paths()
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .collect::<Vec<_>>()
        .join(", ");
    if joined.is_empty() {
        "Untitled".to_string()
    } else {
        joined
    }
}

fn project_location(paths: &PathList) -> String {
    paths
        .paths()
        .iter()
        .map(|path| path.compact().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_name_empty() {
        let paths = PathList::new::<&str>(&[]);
        assert_eq!(project_name(&paths), "Untitled");
    }

    #[test]
    fn test_project_name_single() {
        let paths = PathList::new(&["/home/user/my-project"]);
        assert_eq!(project_name(&paths), "my-project");
    }

    #[test]
    fn test_project_name_multiple() {
        // PathList sorts lexicographically, so filenames appear in alpha order
        let paths = PathList::new(&["/home/user/zed", "/home/user/api"]);
        assert_eq!(project_name(&paths), "api, zed");
    }

    #[test]
    fn test_project_location_lists_full_paths() {
        let paths = PathList::new(&["/srv/work/plans", "/srv/work/plans/code-editor"]);
        assert_eq!(
            project_location(&paths),
            "/srv/work/plans, /srv/work/plans/code-editor"
        );
    }

    #[test]
    fn test_project_name_root_path_filtered() {
        // A bare root "/" has no file_name(), falls back to "Untitled"
        let paths = PathList::new(&["/"]);
        assert_eq!(project_name(&paths), "Untitled");
    }
}
