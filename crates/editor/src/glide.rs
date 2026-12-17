//! Moves the cursor and the current line highlight on springs instead of jumping.

use gpui::{Pixels, SpringConfig, SpringState};
use std::time::Instant;
use ui::motion::{SMOOTH, settles_in};

const CURSOR_ACROSS: SpringConfig = settles_in(0.16);
const CURSOR_DOWN: SpringConfig = settles_in(0.2);
const LINE: SpringConfig = SMOOTH;
/// In pixels across and rows down: what is left to travel is too small to see.
const SETTLED_PIXELS: f32 = 0.25;
const SETTLED_ROWS: f32 = 0.01;

/// Text laid out the same way. When this changes, the old position means nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextLayout {
    pub edits: usize,
    pub rows: u32,
    pub line_height: Pixels,
    pub width: Pixels,
}

/// How far from its real place something is drawn. Kept as a distance, because a row number deep
/// in a long file is too large for an `f32` to move in small steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GlideOffset {
    /// In pixels.
    pub x: f32,
    pub rows: f32,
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
    ) -> GlideOffset {
        let motion = match &mut self.0 {
            Some(motion) if motion.layout == layout => motion,
            stale => stale.insert(Motion {
                layout,
                target_x: x,
                target_row: row,
                x: SpringState::default(),
                row: SpringState::default(),
                line: SpringState::default(),
                updated_at: now,
            }),
        };
        let elapsed = now
            .saturating_duration_since(motion.updated_at)
            .as_secs_f32();
        let moved_x = motion.target_x - x;
        let moved_rows = (i64::from(motion.target_row) - i64::from(row)) as f32;
        motion.updated_at = now;
        motion.target_x = x;
        motion.target_row = row;

        let mut moving = false;
        for (config, state, moved, epsilon) in [
            (CURSOR_ACROSS, &mut motion.x, moved_x, SETTLED_PIXELS),
            (CURSOR_DOWN, &mut motion.row, moved_rows, SETTLED_ROWS),
            (LINE, &mut motion.line, moved_rows, SETTLED_ROWS),
        ] {
            *state = config.step(*state, 0., elapsed);
            state.position += moved;
            if config.is_settled(*state, 0., epsilon) {
                *state = SpringState::default();
            } else {
                moving = true;
            }
        }
        GlideOffset {
            x: motion.x.position,
            rows: motion.row.position,
            moving,
        }
    }

    /// How far from `row` to draw the highlight of that line, if the cursor is on it.
    pub(crate) fn line_offset(&self, row: u32) -> Option<f32> {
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
        assert!(halfway.rows > -4. && halfway.rows < 0.);
        assert!(halfway.x > -80. && halfway.x < 0.);
        let line = glide.line_offset(14).unwrap();
        assert!(
            line > -4. && line < halfway.rows,
            "the line trails the cursor"
        );

        let end = glide.step(LAYOUT, 80., 14, after(start, 1000));
        assert_eq!((end.x, end.rows, end.moving), (0., 0., false));
        assert_eq!(glide.line_offset(14), Some(0.));
    }

    #[test]
    fn turns_around_without_a_jump() {
        let start = Instant::now();
        let mut glide = Glide::default();
        let mut drawn_at = |row: u32, milliseconds| {
            row as f32 + glide.step(LAYOUT, 0., row, after(start, milliseconds)).rows
        };
        drawn_at(10, 0);
        drawn_at(20, 0);
        let out = drawn_at(20, 40);
        let turned = drawn_at(10, 40);
        assert!((out - turned).abs() < 0.001, "{out} jumped to {turned}");
        assert!(drawn_at(10, 44) > out, "it keeps its speed before it turns");
        assert_eq!(drawn_at(10, 1000), 10.);
    }

    #[test]
    fn comes_to_rest_deep_in_a_long_file() {
        for row in [40_000, 131_000, 5_000_000] {
            let start = Instant::now();
            let mut glide = Glide::default();
            glide.step(LAYOUT, 0., row, start);
            glide.step(LAYOUT, 0., row + 1, start);
            let moving = (1..=240)
                .map(|frame| {
                    glide
                        .step(LAYOUT, 0., row + 1, after(start, frame * 8))
                        .moving
                })
                .last();
            assert_eq!(moving, Some(false), "row {row}");
        }
    }

    #[test]
    fn typing_never_waits() {
        let start = Instant::now();
        let mut glide = Glide::default();
        glide.step(LAYOUT, 0., 10, start);
        let typed = TextLayout { edits: 1, ..LAYOUT };
        let position = glide.step(typed, 8., 10, after(start, 8));
        assert_eq!((position.x, position.moving), (0., false));
    }

    #[test]
    fn another_line_has_no_glide() {
        let mut glide = Glide::default();
        glide.step(LAYOUT, 0., 10, Instant::now());
        assert_eq!(glide.line_offset(11), None);
        glide.clear();
        assert_eq!(glide.line_offset(10), None);
    }
}
