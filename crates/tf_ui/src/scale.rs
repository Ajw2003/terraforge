//! Screen sizes: how a UI made at one size grows or shrinks on others.

use serde::{Deserialize, Serialize};

use crate::Rect;

/// How sizes change with the screen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "fit", rename_all = "snake_case")]
pub enum Fit {
    /// Everything grows and shrinks with the screen. `follow` 0 follows the
    /// screen's width, 1 its height, 0.5 both equally.
    GrowWithScreen { follow: f32 },
    /// The same number of pixels on every screen.
    SameSize,
}

impl Default for Fit {
    fn default() -> Self {
        Self::GrowWithScreen { follow: 0.5 }
    }
}

/// The game's screen-size settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scaling {
    /// The screen size the UI is made at, in pixels.
    pub reference: [f32; 2],
    pub fit: Fit,
    /// Space kept clear at every edge, as a percent of the shorter side,
    /// for TVs and phones with rounded corners.
    pub safe_margin: f32,
}

impl Default for Scaling {
    fn default() -> Self {
        Self {
            reference: [1920.0, 1080.0],
            fit: Fit::default(),
            safe_margin: 0.0,
        }
    }
}

impl Scaling {
    /// Reference pixels to screen pixels for a screen this big. `player`
    /// is the player's own Menu and text size (1 is normal).
    ///
    /// Grows with the screen uses the same sum as Unity's Canvas Scaler
    /// with Match: the width and height ratios are mixed on a log scale, so
    /// a screen twice as wide and half as high comes out at 1 when both are
    /// followed equally.
    pub fn scale(&self, screen: [f32; 2], player: f32) -> f32 {
        let player = if player.is_finite() {
            player.clamp(0.5, 2.0)
        } else {
            1.0
        };
        let base = match self.fit {
            Fit::SameSize => 1.0,
            Fit::GrowWithScreen { follow } => {
                let rw = (screen[0] / self.reference[0].max(1.0)).max(1e-4);
                let rh = (screen[1] / self.reference[1].max(1.0)).max(1e-4);
                let t = follow.clamp(0.0, 1.0);
                (rw.ln() * (1.0 - t) + rh.ln() * t).exp()
            }
        };
        base * player
    }

    /// The part of the screen the UI uses, less the safe margin.
    pub fn safe(&self, view: Rect) -> Rect {
        let m = self.safe_margin.clamp(0.0, 20.0) / 100.0 * view.w.min(view.h);
        view.shrink(m)
    }
}

/// A screen size to look at while making the UI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    pub name: &'static str,
    pub size: [f32; 2],
}

/// The preview screens, most common first.
pub const PREVIEWS: [Preview; 8] = [
    Preview {
        name: "1080p screen",
        size: [1920.0, 1080.0],
    },
    Preview {
        name: "Laptop",
        size: [1366.0, 768.0],
    },
    Preview {
        name: "Steam Deck",
        size: [1280.0, 800.0],
    },
    Preview {
        name: "Ultra-wide",
        size: [3440.0, 1440.0],
    },
    Preview {
        name: "4K screen",
        size: [3840.0, 2160.0],
    },
    Preview {
        name: "Old square screen",
        size: [1024.0, 768.0],
    },
    Preview {
        name: "Phone on its side",
        size: [2340.0, 1080.0],
    },
    Preview {
        name: "Phone upright",
        size: [1080.0, 2340.0],
    },
];

impl Preview {
    pub fn label(&self) -> String {
        format!(
            "{} ({} × {})",
            self.name, self.size[0] as u32, self.size[1] as u32
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn grows_like_unitys_match() {
        let s = Scaling::default();
        assert!(near(s.scale([1920.0, 1080.0], 1.0), 1.0));
        assert!(near(s.scale([3840.0, 2160.0], 1.0), 2.0));
        // Twice as wide and half as high: both followed equally gives 1.
        assert!(near(s.scale([3840.0, 540.0], 1.0), 1.0));
        let width = Scaling {
            fit: Fit::GrowWithScreen { follow: 0.0 },
            ..s
        };
        assert!(near(width.scale([3440.0, 1440.0], 1.0), 3440.0 / 1920.0));
        let height = Scaling {
            fit: Fit::GrowWithScreen { follow: 1.0 },
            ..s
        };
        assert!(near(height.scale([3440.0, 1440.0], 1.0), 1440.0 / 1080.0));
        // Unity: sqrt(rw * rh) at 0.5.
        let m = s.scale([1366.0, 768.0], 1.0);
        assert!(near(m, ((1366.0f32 / 1920.0) * (768.0 / 1080.0)).sqrt()));
    }

    #[test]
    fn same_size_and_the_players_size() {
        let s = Scaling {
            fit: Fit::SameSize,
            ..Scaling::default()
        };
        assert_eq!(s.scale([3840.0, 2160.0], 1.0), 1.0);
        assert_eq!(s.scale([3840.0, 2160.0], 1.25), 1.25);
        assert_eq!(s.scale([3840.0, 2160.0], f32::NAN), 1.0);
        assert_eq!(s.scale([3840.0, 2160.0], 9.0), 2.0);
    }

    #[test]
    fn safe_margin_is_a_share_of_the_short_side() {
        let s = Scaling {
            safe_margin: 5.0,
            ..Scaling::default()
        };
        let r = s.safe(Rect::new(0.0, 0.0, 1920.0, 1080.0));
        assert!(near(r.x, 54.0) && near(r.y, 54.0) && near(r.w, 1812.0));
    }
}
