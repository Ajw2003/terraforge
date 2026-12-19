//! Fixed steps from frames of any length.

use tf_physics::STEP;

/// Play speeds people can pick: normal, half and a quarter.
pub const SPEEDS: [f32; 3] = [1.0, 0.5, 0.25];

/// More steps than this owed in one frame (a slow frame) are dropped, so a
/// slow computer never falls further and further behind.
pub const MAX_STEPS_A_FRAME: u32 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    pub paused: bool,
    /// One of [`SPEEDS`]; other values work too.
    pub speed: f32,
    /// Time owed to the next step, in seconds of play.
    owed: f32,
    /// Steps taken since play started.
    pub steps: u64,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            paused: false,
            speed: 1.0,
            owed: 0.0,
            steps: 0,
        }
    }
}

impl Clock {
    /// How many steps this frame needs, and whether some were dropped.
    pub fn advance(&mut self, frame_seconds: f32) -> (u32, bool) {
        if self.paused {
            return (0, false);
        }
        self.owed += frame_seconds.max(0.0) * self.speed.max(0.0);
        let mut steps = 0;
        while self.owed >= STEP && steps < MAX_STEPS_A_FRAME {
            self.owed -= STEP;
            steps += 1;
        }
        let dropped = self.owed >= STEP;
        if dropped {
            self.owed %= STEP;
        }
        (steps, dropped)
    }

    /// How far between the last step and the next one this frame is, 0 to 1,
    /// for drawing smoothly between steps.
    pub fn between(&self) -> f32 {
        (self.owed / STEP).clamp(0.0, 1.0)
    }

    /// Seconds of play so far.
    pub fn seconds(&self) -> f64 {
        self.steps as f64 * STEP as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_steps_a_second_at_any_frame_rate() {
        let mut c = Clock::default();
        let mut total = 0;
        for _ in 0..144 {
            total += c.advance(1.0 / 144.0).0;
        }
        assert!((59..=61).contains(&total), "{total}");
    }

    #[test]
    fn a_slow_frame_drops_steps_instead_of_catching_up() {
        let mut c = Clock::default();
        assert_eq!(c.advance(1.0), (MAX_STEPS_A_FRAME, true));
        assert!(c.between() < 1.0);
        assert_eq!(c.advance(1.0 / 60.0).0, 1);
    }

    #[test]
    fn paused_and_slow_play() {
        let mut c = Clock {
            paused: true,
            ..Default::default()
        };
        assert_eq!(c.advance(1.0), (0, false));
        c.paused = false;
        c.speed = 0.25;
        let mut total = 0;
        for _ in 0..60 {
            total += c.advance(1.0 / 60.0).0;
        }
        assert!((14..=16).contains(&total), "{total}");
    }
}
