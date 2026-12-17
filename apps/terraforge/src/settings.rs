use serde::{Deserialize, Serialize};

/// Colour scheme. All three avoid bright, busy colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    CalmDark,
    CalmLight,
    HighContrast,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Self::CalmDark, Self::CalmLight, Self::HighContrast];

    pub fn label(self) -> &'static str {
        match self {
            Self::CalmDark => "Calm dark",
            Self::CalmLight => "Calm light",
            Self::HighContrast => "High contrast",
        }
    }
}

/// How many options the panels show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Detail {
    /// Only what most tasks need.
    Simple,
    /// Every option.
    Full,
}

/// Personal preferences. Saved when the app closes and loaded on start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Size of all text and controls. 1.0 is normal.
    pub ui_scale: f32,
    pub theme: Theme,
    pub detail: Detail,
    /// Turns off UI animations.
    pub reduce_motion: bool,
    pub show_grid: bool,
    /// Show which mouse button and keys do what, in the bar at the bottom.
    pub show_hints: bool,
    /// Mouse look speed multiplier.
    pub look_speed: f32,
    pub invert_y: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ui_scale: 1.0,
            theme: Theme::CalmDark,
            detail: Detail::Simple,
            reduce_motion: false,
            show_grid: true,
            show_hints: true,
            look_speed: 1.0,
            invert_y: false,
        }
    }
}
