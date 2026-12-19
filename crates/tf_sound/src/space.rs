//! Where a sound is heard from: fade with distance and left-right placement.

use serde::{Deserialize, Serialize};
use tf_core::glam::Vec3;

/// How a placed sound fades with distance, in metres. Full volume within
/// `near`, then a smooth fade, `(1 - t)^2`, to silence at `far`. The same
/// curve is used in the editor, in movies and (as a curve) in Unity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Falloff {
    /// "Full volume within", metres.
    pub near: f32,
    /// "Silent beyond", metres. Always more than `near`.
    pub far: f32,
}

impl Default for Falloff {
    fn default() -> Self {
        Self {
            near: 2.0,
            far: 30.0,
        }
    }
}

impl Falloff {
    /// Keeps the numbers sensible: near at least 0, far at least 0.1 m past near.
    pub fn tidy(self) -> Self {
        let near = self.near.max(0.0);
        Self {
            near,
            far: self.far.max(near + 0.1),
        }
    }

    /// Loudness, 0 to 1, at `distance` metres.
    pub fn gain(&self, distance: f32) -> f32 {
        let f = self.tidy();
        if distance <= f.near {
            1.0
        } else if distance >= f.far {
            0.0
        } else {
            let t = (distance - f.near) / (f.far - f.near);
            (1.0 - t) * (1.0 - t)
        }
    }

    /// `points` samples of the curve from 0 to `far`, as (distance, gain).
    /// Unity's custom fade curve is built from these.
    pub fn curve(&self, points: usize) -> Vec<(f32, f32)> {
        let f = self.tidy();
        let n = points.max(2);
        (0..n)
            .map(|i| {
                let d = f.far * i as f32 / (n - 1) as f32;
                (d, f.gain(d))
            })
            .collect()
    }
}

/// Who hears: a position and the direction of their right ear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub position: Vec3,
    /// Unit vector toward the listener's right.
    pub right: Vec3,
}

impl Default for Listener {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            right: Vec3::X,
        }
    }
}

impl Listener {
    /// A listener at `position` looking along `forward` (Y up).
    pub fn looking(position: Vec3, forward: Vec3) -> Self {
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        Self {
            position,
            right: if right == Vec3::ZERO { Vec3::X } else { right },
        }
    }
}

/// Where a sound plays from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// The same in both ears, whatever the listener does (music, weather).
    Everywhere,
    /// A spot in the world that fades with distance.
    At(Vec3, Falloff),
}

/// Left and right loudness for a sound at `place`.
///
/// Placement is equal-power: as a sound moves from one side to the other,
/// left² + right² stays 2, so it never gets louder or quieter just by
/// turning. A sound straight ahead or everywhere gives `[1, 1]`.
pub fn ear_gains(place: Place, listener: &Listener) -> [f32; 2] {
    match place {
        Place::Everywhere => [1.0, 1.0],
        Place::At(pos, falloff) => {
            let to = pos - listener.position;
            let d = to.length();
            let g = falloff.gain(d);
            if g <= 0.0 {
                return [0.0, 0.0];
            }
            let side = if d > 1e-4 {
                (to / d).dot(listener.right).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let angle = (side + 1.0) * std::f32::consts::FRAC_PI_4;
            let s = std::f32::consts::SQRT_2;
            [angle.cos() * s * g, angle.sin() * s * g]
        }
    }
}
