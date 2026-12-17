//! How a value travels from one key to the next.
//!
//! Every ease is a cubic Hermite curve from 0 to 1 with a start and end
//! slope. That is exactly how Unity's `AnimationCurve` works, so a Unity
//! curve with the same key slopes plays the same motion (see `unity.rs`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Ease {
    /// Same speed the whole way.
    Steady,
    /// Starts gently and stops gently.
    #[default]
    Smooth,
    /// Starts gently, arrives at full speed.
    SmoothStart,
    /// Leaves at full speed, stops gently.
    SmoothStop,
    /// Stays still, then jumps to the next key.
    Hold,
}

impl Ease {
    pub const ALL: [Ease; 5] = [
        Self::Smooth,
        Self::Steady,
        Self::SmoothStart,
        Self::SmoothStop,
        Self::Hold,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Steady => "Steady",
            Self::Smooth => "Smooth start and stop",
            Self::SmoothStart => "Smooth start",
            Self::SmoothStop => "Smooth stop",
            Self::Hold => "Hold, then jump",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Steady => "Moves at the same speed from this key to the next.",
            Self::Smooth => {
                "Speeds up gently after this key and slows down gently before the next."
            }
            Self::SmoothStart => "Speeds up gently after this key and arrives at full speed.",
            Self::SmoothStop => "Leaves at full speed and slows down gently before the next key.",
            Self::Hold => {
                "Stays exactly as this key until the next key, then jumps. Good for cuts."
            }
        }
    }

    /// Short name for files (Unity export).
    pub fn id(self) -> &'static str {
        match self {
            Self::Steady => "steady",
            Self::Smooth => "smooth",
            Self::SmoothStart => "smooth_start",
            Self::SmoothStop => "smooth_stop",
            Self::Hold => "hold",
        }
    }

    /// Start and end slope of the 0..1 curve, or None for Hold.
    /// A slope of 1 is the steady speed; 0 is standing still.
    pub fn slopes(self) -> Option<(f32, f32)> {
        match self {
            Self::Steady => Some((1.0, 1.0)),
            Self::Smooth => Some((0.0, 0.0)),
            Self::SmoothStart => Some((0.0, 2.0)),
            Self::SmoothStop => Some((2.0, 0.0)),
            Self::Hold => None,
        }
    }

    /// How far along (0..1) the value is at `t` (0..1) of the way between keys.
    pub fn shape(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let Some((m0, m1)) = self.slopes() else {
            return if t >= 1.0 { 1.0 } else { 0.0 };
        };
        let (t2, t3) = (t * t, t * t * t);
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h10 = t3 - 2.0 * t2 + t;
        let h11 = t3 - t2;
        h01 + h10 * m0 + h11 * m1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ease_starts_at_0_and_ends_at_1() {
        for e in Ease::ALL {
            assert_eq!(e.shape(0.0), 0.0, "{e:?}");
            assert!((e.shape(1.0) - 1.0).abs() < 1e-6, "{e:?}");
        }
    }

    #[test]
    fn shapes_match_their_names() {
        assert!((Ease::Steady.shape(0.25) - 0.25).abs() < 1e-6);
        assert!((Ease::Smooth.shape(0.5) - 0.5).abs() < 1e-6);
        assert!((Ease::SmoothStart.shape(0.5) - 0.25).abs() < 1e-6); // t^2
        assert!((Ease::SmoothStop.shape(0.5) - 0.75).abs() < 1e-6); // t(2 - t)
        assert_eq!(Ease::Hold.shape(0.99), 0.0);
    }

    #[test]
    fn no_ease_overshoots() {
        for e in Ease::ALL {
            let mut last = 0.0;
            for i in 0..=100 {
                let v = e.shape(i as f32 / 100.0);
                assert!((-1e-6..=1.0 + 1e-6).contains(&v), "{e:?} {v}");
                assert!(v + 1e-6 >= last, "{e:?} goes backwards");
                last = v;
            }
        }
    }
}
