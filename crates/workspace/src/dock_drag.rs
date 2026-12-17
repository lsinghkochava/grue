//! Dragging the terminal's edge: it follows the pointer, resists past its limits, and a flick
//! down closes it.

use std::{ops::RangeInclusive, time::Instant};

const SMALLEST: f32 = 120.;
/// How fast a flick fades, per millisecond.
const DECELERATION: f32 = 0.99;
/// Only the last stretch of a drag says how fast it was let go.
const RECENT_SECONDS: f32 = 0.08;

#[derive(Debug)]
pub(crate) struct DockDrag {
    size_before: f32,
    limits: RangeInclusive<f32>,
    samples: Vec<(Instant, f32)>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Release {
    /// Where the edge was let go.
    pub drawn: f32,
    /// In pixels per second. Negative is closing.
    pub speed: f32,
    /// The size to rest at, or to come back with when it is opened again.
    pub size: f32,
    pub closes: bool,
}

impl DockDrag {
    pub(crate) fn new(size_before: f32, available: f32) -> Self {
        let smallest = SMALLEST.min(available / 3.);
        Self {
            size_before,
            limits: smallest..=(available - smallest).max(smallest),
            samples: Vec::new(),
        }
    }

    /// The size to draw while the pointer asks for `size`.
    pub(crate) fn follow(&mut self, size: f32, now: Instant) -> f32 {
        self.samples
            .retain(|(at, _)| (now - *at).as_secs_f32() <= RECENT_SECONDS);
        self.samples.push((now, size));
        self.resisted(size)
    }

    pub(crate) fn release(self, now: Instant) -> Option<Release> {
        let &(_, last) = self.samples.last()?;
        let speed = self
            .samples
            .iter()
            .find(|(at, _)| (now - *at).as_secs_f32() <= RECENT_SECONDS)
            .map(|(at, size)| (last - size) / (now - *at).as_secs_f32().max(0.001))
            .unwrap_or(0.);
        let coasts_to = last + speed / 1000. * DECELERATION / (1. - DECELERATION);
        let closes = coasts_to < self.limits.start() / 2.;
        Some(Release {
            drawn: self.resisted(last),
            speed,
            size: if closes {
                self.size_before
            } else {
                last.clamp(*self.limits.start(), *self.limits.end())
            },
            closes,
        })
    }

    fn resisted(&self, size: f32) -> f32 {
        let limit = size.clamp(*self.limits.start(), *self.limits.end());
        let past = size - limit;
        let room = *self.limits.start();
        limit + past * room * 0.55 / (room + 0.55 * past.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn drag(steps: &[(u64, f32)], held_for: u64) -> (Vec<f32>, Release) {
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut drag = DockDrag::new(300., 900.);
        let drawn = steps
            .iter()
            .map(|(time, size)| drag.follow(*size, at(*time)))
            .collect();
        let end = steps.last().unwrap().0 + held_for;
        (drawn, drag.release(at(end)).unwrap())
    }

    #[test]
    fn follows_the_pointer_and_resists_past_the_limit() {
        let (drawn, _) = drag(&[(0, 300.), (10, 250.), (20, 60.)], 0);
        assert_eq!(drawn[..2], [300., 250.]);
        assert!(drawn[2] > 60. && drawn[2] < 120., "{drawn:?}");
    }

    #[test]
    fn a_flick_down_closes_it_and_keeps_its_size_for_later() {
        let (_, release) = drag(&[(0, 300.), (16, 260.), (32, 210.)], 4);
        assert!(release.closes && release.speed < 0., "{release:?}");
        assert_eq!(release.size, 300.);
    }

    #[test]
    fn a_slow_drag_stays_where_it_is_let_go() {
        let (_, release) = drag(&[(0, 300.), (400, 260.), (800, 210.)], 200);
        assert_eq!((release.closes, release.size), (false, 210.));
    }

    #[test]
    fn a_small_nudge_past_the_limit_springs_back() {
        let (_, release) = drag(&[(0, 130.), (400, 100.)], 200);
        assert_eq!((release.closes, release.size), (false, 120.));
    }
}
