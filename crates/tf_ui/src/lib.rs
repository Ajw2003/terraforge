//! Game UI for TerraForge: the screens a game shows (menus, a HUD, settings),
//! where each element sits at any screen size, layout groups, text fill-ins,
//! checks for small text and low contrast, ready-made screens, the running UI
//! that turns the mouse and keys into button presses, and writers for Godot
//! and Unity. No window, GPU or egui code: the app draws what [`lay_out`]
//! works out. docs/GAME-UI.md has the rest.

pub mod check;
pub mod export;
pub mod godot;
pub mod layout;
pub mod model;
pub mod ready;
pub mod run;
pub mod scale;
pub mod text;
pub mod unity;

pub use check::{Issue, IssueKind, check};
pub use layout::{Estimate, Laid, LaidItem, Measure, lay_out};
pub use model::{
    Action, Align, Arrange, Axis, BarEl, ButtonEl, Element, ElementId, GroupEl, Kind, Look,
    Overflow, Place, Preset, Screen, ScreenId, SliderEl, TextEl, TextStyle, ToggleEl, UiDoc,
};
pub use run::{Input, Nav, Output, UiRun};
pub use scale::{Fit, PREVIEWS, Preview, Scaling};

use serde::{Deserialize, Serialize};

/// The player's "Menu and text size" setting, as a value name. 1 is normal.
pub const UI_SCALE: &str = "UiScale";

/// Red, green, blue and see-through (0 is clear, 255 is solid).
pub type Rgba = [u8; 4];

/// A rectangle in screen pixels, from its top-left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn centre(&self) -> [f32; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }

    pub fn contains(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x && p[0] <= self.right() && p[1] >= self.y && p[1] <= self.bottom()
    }

    /// Smaller by `d` on every side, never below zero size.
    pub fn shrink(&self, d: f32) -> Self {
        let dx = d.min(self.w * 0.5);
        let dy = d.min(self.h * 0.5);
        Self::new(
            self.x + dx,
            self.y + dy,
            self.w - 2.0 * dx,
            self.h - 2.0 * dy,
        )
    }

    /// The start and length along one axis (0 is across, 1 is down).
    pub fn axis(&self, a: usize) -> (f32, f32) {
        if a == 0 {
            (self.x, self.w)
        } else {
            (self.y, self.h)
        }
    }

    pub fn from_axes(x: (f32, f32), y: (f32, f32)) -> Self {
        Self::new(x.0, y.0, x.1, y.1)
    }

    /// Some part is inside `other`.
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// `#RRGGBB` or `#RRGGBBAA`.
pub fn hex(c: Rgba) -> String {
    if c[3] == 255 {
        format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
    } else {
        format!("#{:02X}{:02X}{:02X}{:02X}", c[0], c[1], c[2], c[3])
    }
}

/// Reads `#RGB`, `#RRGGBB` or `#RRGGBBAA` (the `#` may be left out).
pub fn parse_hex(s: &str) -> Option<Rgba> {
    let s = s.trim().trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        3 => {
            let d = |i: usize| {
                u8::from_str_radix(s.get(i..i + 1)?, 16)
                    .ok()
                    .map(|v| v * 17)
            };
            Some([d(0)?, d(1)?, d(2)?, 255])
        }
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips() {
        assert_eq!(hex([255, 128, 0, 255]), "#FF8000");
        assert_eq!(hex([1, 2, 3, 4]), "#01020304");
        assert_eq!(parse_hex("#FF8000"), Some([255, 128, 0, 255]));
        assert_eq!(parse_hex("01020304"), Some([1, 2, 3, 4]));
        assert_eq!(parse_hex("#fff"), Some([255, 255, 255, 255]));
        assert_eq!(parse_hex("#ff80"), None);
        assert_eq!(parse_hex("#gg0000"), None);
    }

    #[test]
    fn rects() {
        let r = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert!(r.contains([10.0, 20.0]));
        assert!(!r.contains([111.0, 30.0]));
        assert_eq!(r.centre(), [60.0, 45.0]);
        assert_eq!(r.shrink(10.0), Rect::new(20.0, 30.0, 80.0, 30.0));
        assert_eq!(r.shrink(40.0).h, 0.0);
        assert!(r.overlaps(&Rect::new(100.0, 60.0, 10.0, 10.0)));
        assert!(!r.overlaps(&Rect::new(110.0, 20.0, 10.0, 10.0)));
    }
}
