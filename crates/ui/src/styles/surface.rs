//! The Zed Next look: one softly lit window with cards resting on it.

use gpui::{App, Background, Div, Hsla, Pixels, Styled, linear_color_stop, linear_gradient, px};
use theme::ActiveTheme;

use crate::prelude::*;

/// The corner radius of a card.
pub const CARD_RADIUS: Pixels = px(14.);
/// Half the space between two cards. Each side of a seam adds one.
pub const HALF_GAP: Pixels = px(6.);
/// The height of a row of controls, such as the tabs.
pub const CONTROL_HEIGHT: Pixels = px(32.);

/// The window's own surface: the theme's background with the theme's light from the left.
///
/// GPUI has straight gradients only, so the round glow of the design is two of them crossing.
///
/// In full screen nothing is behind the window, so letting it through would only darken the light
/// theme: the window turns solid there.
pub fn backdrop(window: &Window, cx: &App) -> Div {
    if window.is_fullscreen() || window.is_simple_fullscreen() {
        solid_backdrop(cx)
    } else {
        lit(cx.theme().colors().background, cx)
    }
}

/// The backdrop with nothing showing through, for what is laid over other content.
pub fn solid_backdrop(cx: &App) -> Div {
    let background = cx.theme().colors().background;
    lit(
        Hsla {
            a: 1.,
            ..background
        },
        cx,
    )
}

fn lit(background: Hsla, cx: &App) -> Div {
    let base = div().absolute().inset_0().bg(background);
    let light = cx.theme().colors().window_light;
    if light.is_transparent() {
        return base;
    }
    base.child(
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(gpui::relative(0.5))
            .bg(fade(90., light)),
    )
    .child(
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(gpui::relative(0.6))
            .bg(fade(0., light.opacity(0.3))),
    )
}

fn fade(angle: f32, color: Hsla) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(color, 0.),
        linear_color_stop(color.opacity(0.), 1.),
    )
}

/// A rounded sheet that holds an editor, a terminal or anything else in a pane.
///
/// GPUI clips children to straight rectangles, so whatever goes in a card must not paint its
/// own background.
pub fn card(cx: &App) -> Div {
    let colors = cx.theme().colors();
    div()
        .rounded(CARD_RADIUS)
        .border_1()
        .border_color(colors.border)
        .bg(colors.card_background)
}
