//! Springs shared by everything that moves.

use gpui::{SpringConfig, SpringState};
use std::time::Instant;

/// For panels, tabs and selections.
pub const SMOOTH: SpringConfig = settles_in(0.35);

/// A spring without bounce. Critical damping is `2 * sqrt(stiffness)`.
pub const fn settles_in(seconds: f32) -> SpringConfig {
    let frequency = std::f32::consts::TAU / seconds;
    SpringConfig::new(frequency * frequency, 2. * frequency, 1.)
}

/// A value on its way to a target. A new target keeps its position and speed.
#[derive(Clone, Copy, Debug)]
pub struct Moving {
    state: SpringState,
    target: f32,
    updated_at: Instant,
}

impl Moving {
    /// A value resting at `position`.
    pub fn at(position: f32, now: Instant) -> Self {
        Self {
            state: SpringState {
                position,
                velocity: 0.,
            },
            target: position,
            updated_at: now,
        }
    }

    /// A value let go at `position` with `velocity`, per second.
    pub fn released(position: f32, velocity: f32, now: Instant) -> Self {
        Self {
            state: SpringState { position, velocity },
            target: position,
            updated_at: now,
        }
    }

    /// Where it is now.
    pub fn position(&self) -> f32 {
        self.state.position
    }

    /// Advances to `now` and heads for `target`. Returns whether it is still moving.
    pub fn step(&mut self, config: SpringConfig, target: f32, epsilon: f32, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.updated_at).as_secs_f32();
        self.state = config.step(self.state, self.target, elapsed);
        self.target = target;
        self.updated_at = now;
        if config.is_settled(self.state, target, epsilon) {
            *self = Self::at(target, now);
            return false;
        }
        true
    }
}
