//! Photographs the real app offscreen, so the look can be checked without opening a window.
//!
//! `GRUE_SHOTS=<dir> cargo run -p zed --features visual-tests,gpui_platform/runtime_shaders`

use crate::{screenshot, zed};
use anyhow::{Context as _, Result};
use assets::Assets;
use futures::FutureExt as _;
use gpui::{
    AppContext as _, Bounds, Entity, UpdateGlobal as _, VisualTestAppContext, WindowBounds,
    WindowHandle, point, px, size,
};
use project_panel::ProjectPanel;
use settings::SettingsStore;
use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use terminal_view::{TerminalView, terminal_panel::TerminalPanel};
use util::rel_path::rel_path;
use workspace::{AppState, MultiWorkspace, Workspace, pane};

const MOCKUP_TABS: [&str; 4] = [
    "ratelimit/limiter.go",
    "ratelimit/limiter_test.go",
    "ratelimit/middleware.go",
    "ratelimit/limiter.go",
];
const TERMINAL_OUTPUT: &str = "\x1b]8;;grue-prompt:1?\x07\x1b[34mratelimit\x1b[0m \x1b]8;;\x07git switch -c refill-cap\r\n\
    Switched to a new branch 'refill-cap'\r\n\r\n\
    \x1b]8;;grue-prompt:2?status=0&ms=41\x07\x1b[34mratelimit\x1b[0m \x1b]8;;\x07go test ./...\r\n\
    \x1b[31m--- FAIL: TestRefillStopsAtBurst\x1b[0m\r\n\
    \x20   limiter_test.go:24: tokens = 36003, want at most 3\r\n\r\n\
    \x1b]8;;grue-prompt:3?status=1&ms=1830\x07\x1b[34mratelimit\x1b[0m \x1b]8;;\x07";

#[derive(Clone, Copy)]
struct Scene {
    name: &'static str,
    files: &'static [&'static str],
    terminal: bool,
    sidebar: bool,
    arrange: Arrange,
}

#[derive(Clone, Copy, PartialEq)]
enum Arrange {
    Plain,
    Split,
    ZoomTerminal,
    ManyTabs,
    Palette,
    Focus,
    GitPanel,
    OutlinePanel,
    CollabPanel,
    RealShell,
    Welcome,
}

const SCENES: &[Scene] = &[
    Scene {
        name: "editor",
        files: &MOCKUP_TABS,
        terminal: true,
        sidebar: true,
        arrange: Arrange::Plain,
    },
    Scene {
        name: "split",
        files: &MOCKUP_TABS,
        terminal: false,
        sidebar: true,
        arrange: Arrange::Split,
    },
    Scene {
        name: "zoomed-terminal",
        files: &MOCKUP_TABS,
        terminal: true,
        sidebar: true,
        arrange: Arrange::ZoomTerminal,
    },
    Scene {
        name: "no-sidebar",
        files: &MOCKUP_TABS,
        terminal: false,
        sidebar: false,
        arrange: Arrange::Plain,
    },
    Scene {
        name: "many-tabs",
        files: &MOCKUP_TABS,
        terminal: false,
        sidebar: true,
        arrange: Arrange::ManyTabs,
    },
    Scene {
        name: "palette",
        files: &MOCKUP_TABS,
        terminal: true,
        sidebar: true,
        arrange: Arrange::Palette,
    },
    Scene {
        name: "focus",
        files: &MOCKUP_TABS,
        terminal: true,
        sidebar: true,
        arrange: Arrange::Focus,
    },
    Scene {
        name: "markdown",
        files: &["config.yaml", "README.md"],
        terminal: false,
        sidebar: true,
        arrange: Arrange::Plain,
    },
    Scene {
        name: "empty",
        files: &[],
        terminal: true,
        sidebar: true,
        arrange: Arrange::Plain,
    },
    Scene {
        name: "welcome",
        files: &[],
        terminal: false,
        sidebar: true,
        arrange: Arrange::Welcome,
    },
    Scene {
        name: "git-panel",
        files: &MOCKUP_TABS,
        terminal: true,
        sidebar: true,
        arrange: Arrange::GitPanel,
    },
    Scene {
        name: "outline-panel",
        files: &MOCKUP_TABS,
        terminal: true,
        sidebar: true,
        arrange: Arrange::OutlinePanel,
    },
    Scene {
        name: "collab-panel",
        files: &MOCKUP_TABS,
        terminal: true,
        sidebar: true,
        arrange: Arrange::CollabPanel,
    },
    Scene {
        name: "real-shell",
        files: &["ratelimit/limiter_test.go"],
        terminal: false,
        sidebar: true,
        arrange: Arrange::RealShell,
    },
];

pub fn run(output: PathBuf) -> Result<()> {
    std::fs::create_dir_all(&output)?;
    let project = copy_fixture()?;
    let mut cx = VisualTestAppContext::with_asset_source(
        gpui_platform::current_platform(false),
        Arc::new(Assets),
    );
    let app_state = init(&mut cx);
    let only = std::env::var("GRUE_SCENE").ok();

    for (theme, suffix) in [
        ("Grue Dark", "dark"),
        ("Grue Light", "light"),
        ("Grue Ember", "ember"),
        ("Grue Tide", "tide"),
        ("Grue Dusk", "dusk"),
        ("Grue Midnight", "midnight"),
        ("Grue Cobalt", "cobalt"),
        ("Grue Glacier", "glacier"),
        ("Grue Steel", "steel"),
        ("Grue Sky", "sky"),
        ("Grue Moonlight", "moonlight"),
        ("Grue Surf", "surf"),
        ("Grue Bonfire", "bonfire"),
        ("Grue Sunset", "sunset"),
        ("Grue Blueprint", "blueprint"),
        ("Grue Iceberg", "iceberg"),
        ("Grue Foundry", "foundry"),
        ("Grue Clouds", "clouds"),
        ("Grue Lantern", "lantern"),
        ("Grue Phosphor", "phosphor"),
        ("Grue Arcade", "arcade"),
        ("Grue Bleen", "bleen"),
        ("Grue Bubblegum", "bubblegum"),
        ("Grue Matcha", "matcha"),
        ("Grue Blue Hour", "hour-06"),
        ("Grue Blue Hour", "hour-10"),
        ("Grue Blue Hour", "hour-16"),
        ("Grue Blue Hour", "hour-20"),
        ("One Dark", "one-dark"),
    ] {
        if let Some(hour) = suffix.strip_prefix("hour-") {
            let minute = hour.parse::<u32>()? * 60;
            cx.update(|cx| theme_settings::blue_hour::show(minute, cx))?;
        }
        cx.update(|cx| {
            SettingsStore::update_global(cx, |store, cx| {
                store
                    .set_user_settings(&format!(r#"{{"theme": "{theme}", "session": {{"trust_all_worktrees": true}}, "enable_language_server": false, "restore_on_startup": "none", "reduce_motion": "on", "terminal": {{"scrollbar": {{"show": "always"}}}}}}"#), cx)
                    .result()
            })
        })?;
        for scene in SCENES {
            if !["dark", "light"].contains(&suffix) && scene.name != "editor"
                || only.as_ref().is_some_and(|only| only != scene.name)
            {
                continue;
            }
            let name = format!("{}-{suffix}.png", scene.name);
            let window = open(scene, &project, &app_state, &mut cx)
                .with_context(|| format!("setting up {name}"))?;
            over_desktop(
                screenshot::capture(window.into(), &mut cx)?,
                ["light", "sky", "clouds", "bubblegum", "matcha"].contains(&suffix),
            )
            .save(output.join(&name))?;
            println!("{name}");
            if scene.arrange == Arrange::Focus {
                window.update(&mut cx, |_, window, cx| {
                    window.dispatch_action(Box::new(workspace::ToggleFocusMode), cx)
                })?;
            }
            cx.update_window(window.into(), |_, window, _| window.remove_window())?;
            cx.run_until_parked();
        }
    }
    Ok(())
}

/// Puts a plain desktop behind the window: black, or pale for the light theme.
fn over_desktop(mut photo: image::RgbaImage, pale: bool) -> image::RgbaImage {
    let desktop: [u32; 3] = if pale { [228, 235, 245] } else { [0, 0, 0] };
    for pixel in photo.pixels_mut() {
        let alpha = pixel[3] as u32;
        for channel in 0..3 {
            pixel[channel] =
                ((pixel[channel] as u32 * alpha + desktop[channel] * (255 - alpha)) / 255) as u8;
        }
        pixel[3] = 255;
    }
    photo
}

fn copy_fixture() -> Result<PathBuf> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("test_fixtures/grue_shots/gateway");
    let project = std::env::temp_dir().join("grue-shots/gateway");
    if project.exists() {
        std::fs::remove_dir_all(&project)?;
    }
    copy_dir(&fixture, &project)?;
    for index in 0..12 {
        std::fs::write(
            project.join(format!("router/route_{index:02}.go")),
            format!("package router\n\nconst route{index} = \"/v1/orders/{index}\"\n"),
        )?;
    }
    for args in [
        ["init", "-q", "-b", "refill-cap"].as_slice(),
        &["add", "."],
        &[
            "-c",
            "user.name=Shots",
            "-c",
            "user.email=shots@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "start",
        ],
    ] {
        let status = std::process::Command::new("git")
            .current_dir(&project)
            .args(args)
            .status()?;
        anyhow::ensure!(status.success(), "git {args:?} failed");
    }
    let limiter = project.join("ratelimit/limiter.go");
    let edited =
        std::fs::read_to_string(&limiter)?.replace("\tl.last = now\n}", "\tl.last = now\n}\n");
    std::fs::write(&limiter, edited)?;
    Ok(project.canonicalize()?)
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn init(cx: &mut VisualTestAppContext) -> Arc<AppState> {
    cx.update(|cx| {
        Assets.load_fonts(cx).unwrap();
        settings::init(cx);
        cx.set_global(db::AppDatabase::test_new());
        release_channel::init(semver::Version::new(0, 0, 0), cx);

        let fs: Arc<dyn fs::Fs> = fs::RealFs::new(None, cx.background_executor().clone());
        <dyn fs::Fs>::set_global(fs.clone(), cx);
        let languages = Arc::new(language::LanguageRegistry::new(
            cx.background_executor().clone(),
        ));
        let http = http_client::FakeHttpClient::with_404_response();
        let client = client::Client::new(Arc::new(clock::FakeSystemClock::new()), http, cx);
        let user_store = cx.new(|cx| client::UserStore::new(client.clone(), cx));
        let managed_resources = AppState::create_managed_resources(fs.clone(), cx);
        let app_state = Arc::new(AppState {
            workspace_store: cx.new(|cx| workspace::WorkspaceStore::new(client.clone(), cx)),
            session: cx.new(|cx| session::AppSession::new(session::Session::test(), cx)),
            build_window_options: zed::build_window_options,
            managed_resources: managed_resources.clone(),
            languages: languages.clone(),
            fs: fs.clone(),
            user_store: user_store.clone(),
            client: client.clone(),
        });
        AppState::set_global(app_state.clone(), cx);

        gpui_tokio::init(cx);
        theme_settings::init(theme::LoadThemes::All(Box::new(Assets)), cx);
        theme_settings::blue_hour::start(cx);
        client::init(&client, cx);
        languages::init(languages.clone(), fs.clone(), managed_resources, cx);
        audio::init(cx);
        workspace::init(app_state.clone(), cx);
        command_palette::init(cx);
        editor::init(cx);
        channel::init(&client, user_store.clone(), cx);
        call::init(client.clone(), user_store.clone(), cx);
        notifications::init(client.clone(), user_store.clone(), cx);
        collab_ui::init(&app_state, cx);
        title_bar::init(cx);
        project_panel::init(cx);
        outline_panel::init(cx);
        terminal_view::init(cx);
        image_viewer::init(cx);
        search::init(cx);
        language_model::init(cx);
        client::RefreshLlmTokenListener::register(client.clone(), user_store.clone(), cx);
        language_models::init(user_store, client, cx);
        git_ui::init(cx);
        lsp_locations::init(cx);
        cx.set_global(workspace::PaneSearchBarCallbacks {
            setup_search_bar: |languages, toolbar, window, cx| {
                let search_bar = cx.new(|cx| search::BufferSearchBar::new(languages, window, cx));
                toolbar.update(cx, |toolbar, cx| toolbar.add_item(search_bar, window, cx));
            },
            wrap_div_with_search_actions: search::buffer_search::register_pane_search_actions,
        });
        repl::init(fs.clone(), cx);
        repl::notebook::init(cx);
        tasks_ui::init(cx);
        recent_projects::init(cx);
        file_finder::init(cx);
        diagnostics::init(cx);
        let anonymous_client = app_state.client.clone().into();
        project::debugger::breakpoint_store::BreakpointStore::init(&anonymous_client);
        project::debugger::dap_store::DapStore::init(&anonymous_client, cx);
        debugger_ui::init(cx);
        project::AgentRegistryStore::init_global(cx, fs.clone(), app_state.client.http_client());
        agent_ui::init(fs, languages.clone(), true, false, cx);
        zed::initialize_workspace(app_state.clone(), cx);
        zed::load_default_keymap(cx);
        languages.set_theme(theme::ActiveTheme::theme(cx).clone());
        cx.observe_global::<theme::GlobalTheme>(move |cx| {
            languages.set_theme(theme::ActiveTheme::theme(cx).clone())
        })
        .detach();
        app_state
    })
}

fn wait<T>(cx: &mut VisualTestAppContext, task: impl Future<Output = T>) -> T {
    cx.background_executor.allow_parking();
    let result = cx.foreground_executor.block_test(task);
    cx.background_executor.forbid_parking();
    cx.run_until_parked();
    result
}

fn open(
    scene: &Scene,
    root: &Path,
    app_state: &Arc<AppState>,
    cx: &mut VisualTestAppContext,
) -> Result<WindowHandle<MultiWorkspace>> {
    let project = cx.update(|cx| {
        project::Project::local(
            app_state.client.clone(),
            app_state.managed_resources.clone(),
            app_state.user_store.clone(),
            app_state.languages.clone(),
            app_state.fs.clone(),
            None,
            project::LocalProjectFlags {
                init_worktree_trust: false,
                ..Default::default()
            },
            cx,
        )
    });
    let mut options = cx.update(|cx| zed::build_window_options(None, cx));
    options.window_bounds = Some(WindowBounds::Windowed(Bounds {
        origin: point(px(0.), px(0.)),
        size: size(px(1440.), px(900.)),
    }));
    options.focus = false;
    options.show = false;
    let window = cx.update(|cx| {
        let (project, app_state) = (project.clone(), app_state.clone());
        cx.open_window(options, move |window, cx| {
            let workspace = cx.new(|cx| Workspace::new(None, project, app_state, window, cx));
            cx.new(|cx| MultiWorkspace::new(workspace, window, cx))
        })
    });
    cx.run_until_parked();
    let window = window.now_or_never().context("the window did not open")??;
    let workspace: Entity<Workspace> =
        window.update(cx, |multi, _, _| multi.workspace().clone())?;

    if scene.arrange == Arrange::Welcome {
        let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_default();
        let folders = [
            "Documents/projects/plans",
            "Documents/projects/plans/code-editor",
            "Documents/projects/watson",
            "Documents/projects/grue",
            "Documents/projects/plans/code-editor/sample",
        ]
        .map(|folder| home.join(folder));
        window.update(cx, |_, window, cx| {
            let weak = workspace.downgrade();
            let page = cx.new(|cx| {
                let mut page = workspace::welcome::WelcomePage::new(weak, false, window, cx);
                page.show_recent_projects_for_photos(&folders.each_ref().map(|f| f.as_path()));
                page
            });
            workspace.update(cx, |workspace, cx| {
                workspace.add_item_to_active_pane(Box::new(page), None, true, window, cx);
            })
        })?;
        settle(cx);
        return Ok(window);
    }

    let worktree = cx.update(|cx| {
        project.update(cx, |project, cx| {
            project.find_or_create_worktree(root, true, cx)
        })
    });
    let (worktree, _) = wait(cx, worktree)?;
    let worktree_id = cx.read(|cx| worktree.read(cx).id());
    settle(cx);

    let mut files: Vec<String> = scene.files.iter().map(|file| file.to_string()).collect();
    if scene.arrange == Arrange::ManyTabs {
        files.splice(
            0..0,
            (0..12).map(|index| format!("router/route_{index:02}.go")),
        );
    }
    for file in &files {
        let task = window.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.open_path((worktree_id, rel_path(file)), None, true, window, cx)
            })
        })?;
        wait(cx, task)?;
    }
    settle(cx);

    window.update(cx, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            if scene.sidebar {
                workspace.open_panel::<ProjectPanel>(window, cx);
            } else {
                workspace.close_panel::<ProjectPanel>(window, cx);
            }
            if let Some(editor) = workspace.active_item_as::<editor::Editor>(cx) {
                editor.update(cx, |editor, cx| {
                    let row = if files
                        .last()
                        .is_some_and(|file| file.ends_with("limiter.go"))
                    {
                        40u32
                    } else if scene.arrange == Arrange::RealShell {
                        22
                    } else {
                        8
                    };
                    let text = editor.buffer().read(cx).snapshot(cx).text();
                    let length = text.lines().nth(row as usize).map_or(0, str::len);
                    let end = language::Point::new(row, length as u32);
                    editor.change_selections(
                        editor::SelectionEffects::scroll(editor::scroll::Autoscroll::center()),
                        window,
                        cx,
                        |selections| selections.select_ranges([end..end]),
                    );
                });
            }
        })
    })?;
    if scene.terminal {
        window.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.open_panel::<TerminalPanel>(window, cx)
            })
        })?;
        settle(cx);
        open_terminal(window, &workspace, cx)?;
    }
    settle(cx);

    window.update(cx, |_, window, cx| match scene.arrange {
        Arrange::Split => {
            window.dispatch_action(Box::new(workspace::pane::SplitRight::default()), cx);
        }
        Arrange::Palette => {
            window.dispatch_action(Box::new(zed_actions::command_palette::Toggle), cx)
        }
        Arrange::Focus => window.dispatch_action(Box::new(workspace::ToggleFocusMode), cx),
        Arrange::GitPanel => {
            window.dispatch_action(Box::new(zed_actions::git_panel::ToggleFocus), cx)
        }
        Arrange::ZoomTerminal => {
            window.dispatch_action(Box::new(workspace::ToggleZoom), cx);
        }
        Arrange::OutlinePanel => window.dispatch_action(Box::new(outline_panel::ToggleFocus), cx),
        Arrange::CollabPanel => {
            window.dispatch_action(Box::new(collab_ui::collab_panel::ToggleFocus), cx)
        }
        Arrange::Plain | Arrange::ManyTabs | Arrange::RealShell | Arrange::Welcome => {}
    })?;
    settle(cx);
    if scene.arrange == Arrange::RealShell {
        use_real_shell(window, &workspace, cx)?;
    }
    Ok(window)
}

/// Runs real commands in the user's own shell, which shows that its prompts get marked.
fn use_real_shell(
    window: WindowHandle<MultiWorkspace>,
    workspace: &Entity<Workspace>,
    cx: &mut VisualTestAppContext,
) -> Result<()> {
    window.update(cx, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.open_panel::<TerminalPanel>(window, cx)
        })
    })?;
    let wait = |seconds: u64, cx: &mut VisualTestAppContext| {
        for _ in 0..seconds * 5 {
            std::thread::sleep(Duration::from_millis(200));
            cx.advance_clock(Duration::from_millis(200));
            cx.run_until_parked();
        }
    };
    wait(6, cx);
    let terminal = window.update(cx, |_, _, cx| {
        let panel = workspace.read(cx).panel::<TerminalPanel>(cx)?;
        let pane = panel.read(cx).panes().first()?.to_owned().clone();
        let view = pane.read(cx).active_item()?.downcast::<TerminalView>()?;
        Some(view.read(cx).terminal().clone())
    })?;
    let terminal = terminal.context("the shell did not start")?;
    for command in ["seq 12", "sleep 1.2", "go test ./...", ""] {
        cx.update(|cx| {
            terminal.update(cx, |terminal, _| {
                terminal.input(format!("{command}\r").into_bytes())
            })
        });
        wait(if command.starts_with("go") { 20 } else { 3 }, cx);
    }
    Ok(())
}

fn open_terminal(
    window: WindowHandle<MultiWorkspace>,
    workspace: &Entity<Workspace>,
    cx: &mut VisualTestAppContext,
) -> Result<()> {
    window.update(cx, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.open_panel::<TerminalPanel>(window, cx);
            let panel = workspace
                .panel::<TerminalPanel>(cx)
                .context("no terminal panel")?;
            let pane = panel
                .read(cx)
                .panes()
                .first()
                .context("no terminal pane")?
                .to_owned()
                .clone();
            let builder = terminal::TerminalBuilder::new_display_only(
                Default::default(),
                terminal::terminal_settings::AlternateScroll::On,
                None,
                window.window_handle().window_id().as_u64(),
                cx.background_executor(),
                util::paths::PathStyle::local(),
            );
            let terminal = cx.new(|cx| builder.subscribe(cx));
            terminal.update(cx, |terminal, cx| {
                terminal.write_output(TERMINAL_OUTPUT.as_bytes(), cx)
            });
            let project = workspace.project().downgrade();
            let handle = cx.weak_entity();
            let view = cx.new(|cx| TerminalView::new(terminal, handle, None, project, window, cx));
            pane.update(cx, |pane: &mut pane::Pane, cx| {
                for item in pane.items().map(|item| item.item_id()).collect::<Vec<_>>() {
                    pane.remove_item(item, false, false, window, cx);
                }
                pane.add_item(Box::new(view), true, true, None, window, cx)
            });
            anyhow::Ok(())
        })
    })??;
    Ok(())
}

/// Lets parsing, git status and animations finish.
fn settle(cx: &mut VisualTestAppContext) {
    for _ in 0..10 {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(30));
        cx.advance_clock(Duration::from_millis(250));
    }
    cx.run_until_parked();
}
