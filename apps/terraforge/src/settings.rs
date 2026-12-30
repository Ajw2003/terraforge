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

/// How long the mouse rests on a control before its hover note shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoverSpeed {
    Fast,
    Slow,
}

impl HoverSpeed {
    pub const ALL: [HoverSpeed; 2] = [Self::Fast, Self::Slow];

    pub fn label(self) -> &'static str {
        match self {
            Self::Fast => "Fast",
            Self::Slow => "Slow",
        }
    }

    /// Seconds before the note shows.
    pub fn delay(self) -> f32 {
        match self {
            Self::Fast => 0.3,
            Self::Slow => 1.0,
        }
    }
}

/// How a guide shows its steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuidePacing {
    /// Every step, marked done, now or next.
    ShowAll,
    /// Only the steps done so far and the current one.
    OneAtATime,
}

impl GuidePacing {
    pub const ALL: [GuidePacing; 2] = [Self::ShowAll, Self::OneAtATime];

    pub fn label(self) -> &'static str {
        match self {
            Self::ShowAll => "Show all steps",
            Self::OneAtATime => "One step at a time",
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
    pub hover_speed: HoverSpeed,
    pub guide_pacing: GuidePacing,
    /// Outline the next thing to press while a guide runs.
    pub outline_next: bool,
    /// Show the "Where you left off" card when TerraForge opens.
    pub show_left_off: bool,
    /// Rain, snow and clouds in the editor view. Reduce motion makes Moving act as Still.
    pub weather_view: WeatherView,
    /// Minutes between autosaves of changed scenes. 0 turns autosave off.
    pub autosave_minutes: u32,
    /// Show every region in every mode, instead of only what the mode needs.
    pub show_every_panel: bool,
    /// Look for a newer TerraForge on the releases page when the app opens.
    pub check_updates_on_start: bool,
    /// Play sound in the editor: placed sounds, weather sound, previews and
    /// the Timeline. Movies get their sound either way.
    pub sound_on: bool,
    /// Loudness of everything the editor plays, 0 to 1.
    pub master_volume: f32,
    /// The newest version whose release notes count as seen, so What's new
    /// can tell what changed since TerraForge last ran. `None` in settings
    /// saved before What's new (release_notes.rs, `at_start`).
    pub notes_seen: Option<String>,
    /// Where Drop Motion is installed, so Start phones can start it.
    pub drop_motion_folder: Option<std::path::PathBuf>,
    /// The performance light in the bottom bar (performance_ui.rs).
    pub show_performance_light: bool,
    /// An AI app (the MCP connector, docs/MCP.md) may join this window.
    pub ai_agents: bool,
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
            reduce_motion: true,
            show_grid: true,
            show_hints: true,
            look_speed: 1.0,
            invert_y: false,
            weather_view: WeatherView::Moving,
            autosave_minutes: 2,
            hover_speed: HoverSpeed::Fast,
            guide_pacing: GuidePacing::ShowAll,
            outline_next: true,
            show_left_off: true,
            show_every_panel: false,
            check_updates_on_start: true,
            sound_on: true,
            master_volume: 0.7,
            notes_seen: None,
            drop_motion_folder: None,
            show_performance_light: true,
            ai_agents: false,
        }
    }
}
