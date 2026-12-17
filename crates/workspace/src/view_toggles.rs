use crate::{Workspace, dock::DockPosition};
use gpui::{Global, actions};
use ui::{IconButtonShape, TintColor, Tooltip, prelude::*};

actions!(
    workspace,
    [
        /// Dims everything except the function the cursor is in.
        ToggleFocusMode,
    ]
);

#[derive(Default)]
struct FocusMode(bool);

impl Global for FocusMode {}

pub(crate) fn init(cx: &mut App) {
    cx.on_action(|_: &ToggleFocusMode, cx| {
        let on = &mut cx.default_global::<FocusMode>().0;
        *on = !*on;
        cx.refresh_windows();
    });
}

/// Whether editors dim everything except the function the cursor is in.
pub fn focus_mode(cx: &App) -> bool {
    cx.try_global::<FocusMode>().is_some_and(|mode| mode.0)
}

/// The two switches at the top right of the window: focus mode and the terminal.
pub(crate) fn view_toggles(workspace: &Workspace, cx: &App) -> impl IntoElement + use<> {
    let terminal_open = workspace
        .dock_at_position(DockPosition::Bottom)
        .read(cx)
        .is_open();
    h_flex()
        .gap_1()
        .child(toggle(
            "toggle-focus-mode",
            IconName::Focus,
            focus_mode(cx),
            "Focus on This Function",
            "workspace::ToggleFocusMode",
        ))
        .child(toggle(
            "toggle-terminal",
            IconName::ToolTerminal,
            terminal_open,
            "Terminal",
            "terminal_panel::Toggle",
        ))
}

fn toggle(
    id: &'static str,
    icon: IconName,
    on: bool,
    label: &'static str,
    action: &'static str,
) -> impl IntoElement {
    IconButton::new(id, icon)
        .shape(IconButtonShape::Wide)
        .size(ButtonSize::Large)
        .icon_size(IconSize::Medium)
        .icon_color(Color::Muted)
        .toggle_state(on)
        .selected_icon_color(Color::Accent)
        .selected_style(ButtonStyle::Tinted(TintColor::Accent))
        .tooltip(move |_, cx| match cx.build_action(action, None) {
            Ok(action) => Tooltip::for_action(label, &*action, cx),
            Err(_) => Tooltip::simple(label, cx),
        })
        .on_click(move |_, window, cx| {
            if let Ok(action) = cx.build_action(action, None) {
                window.dispatch_action(action, cx);
            }
        })
}
