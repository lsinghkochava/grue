//! Moves the cursor and the current line highlight on springs instead of jumping.

use gpui::{Pixels, SpringConfig, SpringState};
use std::time::Instant;

const CURSOR_ACROSS: SpringConfig = settles_in(0.16);
const CURSOR_DOWN: SpringConfig = settles_in(0.2);
const LINE: SpringConfig = settles_in(0.35);
/// In pixels across and rows down: what is left to travel is too small to see.
const SETTLED_PIXELS: f32 = 0.25;
const SETTLED_ROWS: f32 = 0.01;

/// A spring without bounce. Critical damping is `2 * sqrt(stiffness)`.
const fn settles_in(seconds: f32) -> SpringConfig {
    let frequency = std::f32::consts::TAU / seconds;
    SpringConfig::new(frequency * frequency, 2. * frequency, 1.)
}

/// Text laid out the same way. When this changes, the old position means nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextLayout {
    pub edits: usize,
    pub rows: u32,
    pub line_height: Pixels,
    pub width: Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GlidePosition {
    /// Distance from the start of the line, in pixels.
    pub x: f32,
    pub row: f32,
    pub moving: bool,
}

#[derive(Debug)]
struct Motion {
    layout: TextLayout,
    target_x: f32,
    target_row: u32,
    x: SpringState,
    row: SpringState,
    line: SpringState,
    updated_at: Instant,
}

/// Where the cursor and its line are drawn while they travel.
#[derive(Debug, Default)]
pub(crate) struct Glide(Option<Motion>);

impl Glide {
    /// Advances to `now`, heading for the cursor's real position from wherever it is drawn.
    pub(crate) fn step(
        &mut self,
        layout: TextLayout,
        x: f32,
        row: u32,
        now: Instant,
    ) -> GlidePosition {
        let at_rest = |position| SpringState {
            position,
            velocity: 0.,
        };
        let motion = match &mut self.0 {
            Some(motion) if motion.layout == layout => motion,
            stale => stale.insert(Motion {
                layout,
                target_x: x,
                target_row: row,
                x: at_rest(x),
                row: at_rest(row as f32),
                line: at_rest(row as f32),
                updated_at: now,
            }),
        };
        let elapsed = now
            .saturating_duration_since(motion.updated_at)
            .as_secs_f32();
        let old_row = motion.target_row as f32;
        motion.x = CURSOR_ACROSS.step(motion.x, motion.target_x, elapsed);
        motion.row = CURSOR_DOWN.step(motion.row, old_row, elapsed);
        motion.line = LINE.step(motion.line, old_row, elapsed);
        motion.updated_at = now;
        motion.target_x = x;
        motion.target_row = row;

        let new_row = row as f32;
        let mut moving = false;
        for (config, state, target, epsilon) in [
            (CURSOR_ACROSS, &mut motion.x, x, SETTLED_PIXELS),
            (CURSOR_DOWN, &mut motion.row, new_row, SETTLED_ROWS),
            (LINE, &mut motion.line, new_row, SETTLED_ROWS),
        ] {
            if config.is_settled(*state, target, epsilon) {
                *state = at_rest(target);
            } else {
                moving = true;
            }
        }
        GlidePosition {
            x: motion.x.position,
            row: motion.row.position,
            moving,
        }
    }

    /// Where to draw the highlight of the line at `row`, if the cursor is on that line.
    pub(crate) fn line(&self, row: u32) -> Option<f32> {
        self.0
            .as_ref()
            .filter(|motion| motion.target_row == row)
            .map(|motion| motion.line.position)
    }

    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;
    use std::time::Duration;

    const LAYOUT: TextLayout = TextLayout {
        edits: 0,
        rows: 100,
        line_height: px(20.),
        width: px(800.),
    };

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    #[test]
    fn travels_to_the_new_line_and_rests_there() {
        let start = Instant::now();
        let mut glide = Glide::default();
        assert!(!glide.step(LAYOUT, 0., 10, start).moving);
        assert!(glide.step(LAYOUT, 80., 14, start).moving);

        let halfway = glide.step(LAYOUT, 80., 14, after(start, 50));
        assert!(halfway.row > 10. && halfway.row < 14.);
        assert!(halfway.x > 0. && halfway.x < 80.);
        let line = glide.line(14).unwrap();
        assert!(
            line > 10. && line < halfway.row,
            "the line trails the cursor"
        );

        let end = glide.step(LAYOUT, 80., 14, after(start, 1000));
        assert_eq!((end.x, end.row, end.moving), (80., 14., false));
        assert_eq!(glide.line(14), Some(14.));
    }

    #[test]
    fn turns_around_without_a_jump() {
        let start = Instant::now();
        let mut glide = Glide::default();
        glide.step(LAYOUT, 0., 10, start);
        glide.step(LAYOUT, 0., 20, start);
        let out = glide.step(LAYOUT, 0., 20, after(start, 40)).row;
        let turned = glide.step(LAYOUT, 0., 10, after(start, 40)).row;
        assert_eq!(out, turned);
        let carried_on = glide.step(LAYOUT, 0., 10, after(start, 44)).row;
        assert!(carried_on > out, "it keeps its speed before it turns");
        assert_eq!(glide.step(LAYOUT, 0., 10, after(start, 1000)).row, 10.);
    }

    #[test]
    fn typing_never_waits() {
        let start = Instant::now();
        let mut glide = Glide::default();
        glide.step(LAYOUT, 0., 10, start);
        let typed = TextLayout { edits: 1, ..LAYOUT };
        let position = glide.step(typed, 8., 10, after(start, 8));
        assert_eq!((position.x, position.moving), (8., false));
    }

    #[test]
    fn another_line_has_no_glide() {
        let mut glide = Glide::default();
        glide.step(LAYOUT, 0., 10, Instant::now());
        assert_eq!(glide.line(11), None);
        glide.clear();
        assert_eq!(glide.line(10), None);
    }
}
