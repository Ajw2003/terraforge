//! A throw the way Drop Motion's stone sample and Rock Skipping do it: hold
//! A while winding up, swing, and let go. From `ThrowDetector` in
//! `Samples/StoneSkip/StoneThrow.cs`.

use std::collections::VecDeque;

use glam::{Quat, Vec3};

/// Only the last part of the swing counts, so a slow wind-up does not.
pub const WINDOW_SECONDS: f32 = 0.35;
/// Spin speed, in degrees a second, that counts as the hardest throw.
pub const FULL_POWER_DEGREES_PER_SECOND: f32 = 1500.0;
/// How far left or right of straight ahead a throw can be aimed, in degrees.
pub const MAX_AIM_DEGREES: f32 = 30.0;

/// A throw: power 0 to 1, the launch angle in degrees above level (-10 to
/// 60), and the aim in degrees right of straight ahead (-30 to 30).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    pub power: f32,
    pub angle_degrees: f32,
    pub aim_degrees: f32,
}

#[derive(Clone, Debug, Default)]
pub struct ThrowDetector {
    recent: VecDeque<(f32, f32)>,
    holding: bool,
}

impl ThrowDetector {
    pub fn holding(&self) -> bool {
        self.holding
    }

    /// Call every step. Gives a throw on the step the button is let go.
    pub fn update(
        &mut self,
        held: bool,
        spin: Vec3,
        orientation: Quat,
        time: f32,
    ) -> Option<Throw> {
        if held {
            self.holding = true;
            self.recent.push_back((time, spin.length()));
            while self
                .recent
                .front()
                .is_some_and(|(t, _)| *t < time - WINDOW_SECONDS)
            {
                self.recent.pop_front();
            }
            return None;
        }
        if !self.holding {
            return None;
        }
        self.holding = false;
        let peak = self.recent.iter().fold(0.0f32, |m, (_, s)| m.max(*s));
        self.recent.clear();
        let forward = orientation * Vec3::Z;
        let angle = forward.y.clamp(-1.0, 1.0).asin().to_degrees();
        Some(Throw {
            power: (peak / FULL_POWER_DEGREES_PER_SECOND).clamp(0.0, 1.0),
            angle_degrees: angle.clamp(-10.0, 60.0),
            aim_degrees: aim_of(orientation),
        })
    }
}

/// Where the phone points, left (-) or right (+) of straight ahead, in
/// degrees, within [`MAX_AIM_DEGREES`].
pub fn aim_of(orientation: Quat) -> f32 {
    let forward = orientation * Vec3::Z;
    forward
        .x
        .atan2(forward.z)
        .to_degrees()
        .clamp(-MAX_AIM_DEGREES, MAX_AIM_DEGREES)
}
