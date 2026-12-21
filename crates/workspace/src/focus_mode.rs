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

/// The focus mode switch at the top right of the window.
pub(crate) fn focus_mode_toggle(cx: &App) -> impl IntoElement + use<> {
    IconButton::new("toggle-focus-mode", IconName::Focus)
        .shape(IconButtonShape::Wide)
        .size(ButtonSize::Large)
        .icon_size(IconSize::Medium)
        .icon_color(Color::Muted)
        .toggle_state(focus_mode(cx))
        .selected_icon_color(Color::Accent)
        .selected_style(ButtonStyle::Tinted(TintColor::Accent))
        .tooltip(|_, cx| Tooltip::for_action("Focus on This Function", &ToggleFocusMode, cx))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleFocusMode), cx))
}
