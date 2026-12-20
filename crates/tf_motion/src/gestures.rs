//! Tilt, pointer, turn, twist, swing and shake for one phone, from its
//! centred turn, acceleration and spin. Drop Motion's `MotionGestures.cs`,
//! moved into Rust with the same thresholds, so a game feels the same in
//! Unity and in Terra Forge.

use glam::{Quat, Vec2, Vec3};

/// Thresholds for the gestures: Drop Motion's `MotionTuning` defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// Lean, in degrees, that reads as a full tilt of 1.
    pub tilt_full_degrees: f32,
    /// Lean, in degrees, that still reads as 0, so a resting hand does not drift.
    pub tilt_deadzone_degrees: f32,
    /// Turn left or right, in degrees, that spans the pointer's full width.
    pub pointer_width_degrees: f32,
    /// Tip up or down, in degrees, that spans the pointer's full height.
    pub pointer_height_degrees: f32,
    /// Spin speed, in degrees a second, that starts a swing.
    pub swing_start_degrees_per_second: f32,
    /// Spin speed, in degrees a second, that reads as a swing strength of 1.
    pub swing_full_degrees_per_second: f32,
    /// Change in acceleration from 1 g, in g, that counts as one shake jolt.
    pub shake_jolt_g: f32,
    /// Jolts needed inside `shake_window_seconds` to read as a shake.
    pub shake_jolts: usize,
    pub shake_window_seconds: f32,
    /// Turn left or right, in degrees, that reads as a full turn of 1.
    pub turn_full_degrees: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            tilt_full_degrees: 30.0,
            tilt_deadzone_degrees: 3.0,
            pointer_width_degrees: 40.0,
            pointer_height_degrees: 25.0,
            swing_start_degrees_per_second: 400.0,
            swing_full_degrees_per_second: 1200.0,
            shake_jolt_g: 1.2,
            shake_jolts: 3,
            shake_window_seconds: 0.6,
            turn_full_degrees: 90.0,
        }
    }
}

/// One phone's gestures, worked out each step.
#[derive(Clone, Debug)]
pub struct Gestures {
    /// x: lean right (+) or left (-); y: nose up, or top edge toward you
    /// (+), or the other way (-). Each -1 to 1.
    pub tilt: Vec2,
    /// Where the phone points: 0 to 1 across and up, 0.5 is the middle.
    pub pointer: Vec2,
    /// Turned right (+) or left (-) like turning your head, -1 to 1.
    /// Drop Motion's Unity package calls this Twist.
    pub turn: f32,
    /// The same turn in degrees, unclamped.
    pub turn_degrees: f32,
    /// Swinging now.
    pub swing: bool,
    /// The hardest part of the current or last swing, 0 to 1.
    pub swing_strength: f32,
    /// Shaking now.
    pub shake: bool,
    jolts: [f32; 16],
    jolt_count: usize,
    was_jolting: bool,
    last_jolt: f32,
}

impl Default for Gestures {
    fn default() -> Self {
        Self {
            tilt: Vec2::ZERO,
            pointer: Vec2::splat(0.5),
            turn: 0.0,
            turn_degrees: 0.0,
            swing: false,
            swing_strength: 0.0,
            shake: false,
            jolts: [0.0; 16],
            jolt_count: 0,
            was_jolting: false,
            last_jolt: f32::NEG_INFINITY,
        }
    }
}

impl Gestures {
    /// Work out every gesture. `orientation` is centred, in the motion frame;
    /// `acceleration` is in g with gravity; `spin` is degrees a second; `time`
    /// is seconds from any steady clock.
    pub fn update(
        &mut self,
        orientation: Quat,
        acceleration: Vec3,
        spin: Vec3,
        time: f32,
        t: &Tuning,
    ) {
        let forward = orientation * Vec3::Z;
        let right = orientation * Vec3::X;
        let pitch = forward.y.clamp(-1.0, 1.0).asin().to_degrees();
        let roll = -right.y.clamp(-1.0, 1.0).asin().to_degrees();
        let yaw = forward.x.atan2(forward.z).to_degrees();

        self.tilt = Vec2::new(lean(roll, t), lean(pitch, t));
        self.pointer = Vec2::new(
            (0.5 + yaw / t.pointer_width_degrees).clamp(0.0, 1.0),
            (0.5 + pitch / t.pointer_height_degrees).clamp(0.0, 1.0),
        );
        self.turn = (yaw / t.turn_full_degrees).clamp(-1.0, 1.0);
        self.turn_degrees = yaw;

        self.update_swing(spin.length(), t);
        self.update_shake(acceleration.length(), time, t);
    }

    /// Starts above the start speed, ends below half of it, so one flick is
    /// one swing.
    fn update_swing(&mut self, speed: f32, t: &Tuning) {
        if !self.swing && speed >= t.swing_start_degrees_per_second {
            self.swing = true;
            self.swing_strength = 0.0;
        } else if self.swing && speed < t.swing_start_degrees_per_second * 0.5 {
            self.swing = false;
        }
        if self.swing {
            let strength = (speed / t.swing_full_degrees_per_second.max(1.0)).clamp(0.0, 1.0);
            self.swing_strength = self.swing_strength.max(strength);
        }
    }

    /// A jolt is acceleration leaving the 1 g band; enough jolts in the
    /// window is a shake.
    fn update_shake(&mut self, g: f32, time: f32, t: &Tuning) {
        let jolting = (g - 1.0).abs() >= t.shake_jolt_g;
        if jolting && !self.was_jolting {
            let n = self.jolts.len();
            self.jolts[self.jolt_count % n] = time;
            self.jolt_count += 1;
            self.last_jolt = time;
        }
        self.was_jolting = jolting;
        let stored = self.jolt_count.min(self.jolts.len());
        let recent = self.jolts[..stored]
            .iter()
            .filter(|j| time - **j <= t.shake_window_seconds)
            .count();
        if recent >= t.shake_jolts {
            self.shake = true;
        } else if time - self.last_jolt > t.shake_window_seconds {
            self.shake = false;
        }
    }
}

fn lean(degrees: f32, t: &Tuning) -> f32 {
    let size = degrees.abs();
    if size <= t.tilt_deadzone_degrees {
        return 0.0;
    }
    let span = (t.tilt_full_degrees - t.tilt_deadzone_degrees).max(0.001);
    degrees.signum() * ((size - t.tilt_deadzone_degrees) / span).clamp(0.0, 1.0)
}
