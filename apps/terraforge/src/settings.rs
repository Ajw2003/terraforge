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

/// How falling rain and snow, and drifting clouds, look in the editor view.
/// The weather itself (wet ground, fog, grey sky) shows either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeatherView {
    Moving,
    Still,
    Hidden,
}

impl WeatherView {
    pub const ALL: [Self; 3] = [Self::Moving, Self::Still, Self::Hidden];

    pub fn label(self) -> &'static str {
        match self {
            Self::Moving => "Moving",
            Self::Still => "Still",
            Self::Hidden => "Hidden",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Moving => "Rain and snow fall, clouds drift and plants sway with the wind.",
            Self::Still => "Rain, snow, clouds and plants are shown but hold still.",
            Self::Hidden => "No falling rain or snow in the view. Clouds and plants hold still.",
        }
    }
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
    /// Rain, snow and clouds in the editor view. Reduce motion makes Moving act as Still.
    pub weather_view: WeatherView,
}

impl Settings {
    /// Whether weather may move in the view right now.
    pub fn weather_moves(&self) -> bool {
        self.weather_view == WeatherView::Moving && !self.reduce_motion
    }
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
            weather_view: WeatherView::Moving,
        }
    }
}
