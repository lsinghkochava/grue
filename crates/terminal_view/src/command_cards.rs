//! Draws a card behind each command, with a chip that says how it ended.

use gpui::{
    App, Bounds, ContentMask, Hsla, Pixels, Point, ShapedLine, TextRun, Window, fill, outline,
    point, px, size,
};
use settings::Settings as _;
use std::time::Duration;
use terminal::{Terminal, TerminalBounds, commands::Command};
use theme::ActiveTheme;

const RADIUS: Pixels = px(8.);
/// How far a card reaches beyond its text.
const AROUND: Pixels = px(5.);
/// The terminal keeps this much free for its scrollbar. Cards reach over it.
const SCROLLBAR: Pixels = px(14.);
const CHIP_PADDING: Pixels = px(7.);
const CHIP_FONT_SIZE: Pixels = px(11.);

enum State {
    Waiting,
    Running,
    Done,
    Failed,
}

pub(crate) struct CommandCard {
    bounds: Bounds<Pixels>,
    state: State,
    chip: Option<(ShapedLine, Hsla)>,
    first_line: Pixels,
    line_height: Pixels,
}

impl CommandCard {
    /// The cards that show in the terminal right now.
    pub(crate) fn layout_all(
        terminal: &Terminal,
        dimensions: &TerminalBounds,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &App,
    ) -> Vec<Self> {
        let content = terminal.last_content();
        let offset = content.display_offset as i32;
        let runs = terminal.runs_command();
        content
            .commands
            .iter()
            .filter(|command| {
                *command.lines.end() + offset >= 0
                    && *command.lines.start() + offset < content.screen_lines as i32
            })
            .map(|command| Self::layout(command, offset, runs, dimensions, bounds, window, cx))
            .collect()
    }

    fn layout(
        command: &Command,
        offset: i32,
        runs: bool,
        dimensions: &TerminalBounds,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &App,
    ) -> Self {
        let line_height = dimensions.line_height;
        let top = dimensions.bounds.top() + line_height * (command.lines.start() + offset) as f32;
        let lines = command.lines.end() - command.lines.start() + 1;
        let (state, label) = match command.result {
            None if runs => (State::Running, Some("Running".to_string())),
            None => (State::Waiting, None),
            Some(result) if result.status == 0 => {
                (State::Done, Some(format!("Done{}", took(result.took))))
            }
            Some(result) => (
                State::Failed,
                Some(format!("Failed {}{}", result.status, took(result.took))),
            ),
        };
        let status = cx.theme().status();
        let color = match state {
            State::Failed => status.error,
            State::Done => status.success,
            State::Running | State::Waiting => cx.theme().colors().text_accent,
        };
        let chip = label.map(|label| {
            let run = TextRun {
                len: label.len(),
                font: theme_settings::ThemeSettings::get_global(cx)
                    .ui_font
                    .clone(),
                color,
                ..Default::default()
            };
            let shaped =
                window
                    .text_system()
                    .shape_line(label.into(), CHIP_FONT_SIZE, &[run], None);
            (shaped, color)
        });
        let above = if command.room_above { AROUND } else { px(0.) };
        let below = if command.room_below { AROUND } else { px(0.) };
        Self {
            bounds: Bounds::new(
                point(bounds.left() - AROUND, top - above),
                size(
                    bounds.size.width + SCROLLBAR + AROUND * 2.,
                    line_height * lines as f32 + above + below,
                ),
            ),
            first_line: top,
            state,
            chip,
            line_height,
        }
    }

    pub(crate) fn paint_background(&self, visible: Bounds<Pixels>, window: &mut Window, cx: &App) {
        let colors = cx.theme().colors();
        window.with_content_mask(Some(reach(visible)), |window| {
            let color = match self.state {
                State::Waiting => {
                    window.paint_quad(
                        outline(self.bounds, colors.border, gpui::BorderStyle::Solid)
                            .corner_radii(RADIUS),
                    );
                    return;
                }
                State::Failed => cx.theme().status().error.opacity(0.07),
                State::Running | State::Done => colors.element_background,
            };
            window.paint_quad(fill(self.bounds, color).corner_radii(RADIUS));
        });
    }

    /// Painted after the text, since a long command may reach under it.
    pub(crate) fn paint_chip(&self, visible: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let Some((label, color)) = &self.chip else {
            return;
        };
        let height = (self.line_height - px(2.)).min(px(18.));
        let width = label.width + CHIP_PADDING * 2.;
        let origin: Point<Pixels> = point(
            self.bounds.right() - AROUND - width,
            self.first_line + (self.line_height - height) / 2.,
        );
        let chip = Bounds::new(origin, size(width, height));
        let radius = height / 2.;
        let backing = cx.theme().colors().elevated_surface_background;
        window.with_content_mask(Some(reach(visible)), |window| {
            window.paint_quad(fill(chip, backing).corner_radii(radius));
            window.paint_quad(fill(chip, color.opacity(0.14)).corner_radii(radius));
            label
                .paint(
                    point(origin.x + CHIP_PADDING, origin.y),
                    height,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                )
                .ok();
        });
    }
}

/// What cards may paint on: the terminal and a little around it.
fn reach(visible: Bounds<Pixels>) -> ContentMask<Pixels> {
    let mut bounds = visible.dilate(AROUND);
    bounds.size.width += SCROLLBAR;
    ContentMask { bounds }
}

/// Short times say nothing, so they are left out.
fn took(time: Duration) -> String {
    let seconds = time.as_secs();
    match seconds {
        0 if time.as_millis() < 100 => String::new(),
        0..10 => format!("  {:.1}s", time.as_secs_f32()),
        10..60 => format!("  {seconds}s"),
        60..3600 => format!("  {}m {}s", seconds / 60, seconds % 60),
        _ => format!("  {}h {}m", seconds / 3600, seconds / 60 % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_the_way_people_say_them() {
        let took = |milliseconds| took(Duration::from_millis(milliseconds));
        assert_eq!(took(12), "");
        assert_eq!(took(1208), "  1.2s");
        assert_eq!(took(42_900), "  42s");
        assert_eq!(took(125_000), "  2m 5s");
        assert_eq!(took(7_500_000), "  2h 5m");
    }
}
