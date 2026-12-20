//! What the running game needs from a C# script host, so `tf_logic` stays
//! free of .NET: `tf_csharp` runs the scripts and implements [`Scripts`].

use tf_core::glam::Vec3;

use crate::run::KeyChange;

/// One C# behaviour running on one thing.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptInstance {
    pub class: String,
    pub key: String,
    pub behaviour: usize,
    pub me: Option<u64>,
    pub tweaks: Vec<(String, f32)>,
}

/// Everything the scripts start from.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptStart {
    pub instances: Vec<ScriptInstance>,
    pub player: u64,
    /// Where every thing is.
    pub things: Vec<(u64, Vec3)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScriptEvent {
    Enters { me: u64, other: Option<u64> },
    Leaves { me: u64, other: Option<u64> },
    Touches { me: u64, other: Option<u64> },
}

/// One fixed step for the scripts.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptStep {
    pub step: u64,
    /// The first step of play: WhenPlayStarts runs.
    pub first: bool,
    pub player: Vec3,
    /// Things that may have moved, and where they are.
    pub moved: Vec<(u64, Vec3)>,
    /// Things hidden or destroyed now: behaviours on them wait or stop.
    pub gone: Vec<u64>,
    pub events: Vec<ScriptEvent>,
    pub keys: Vec<KeyChange>,
    pub messages: Vec<String>,
    /// Every phone's values and what the phones did, when phones are on.
    pub phones: Option<tf_motion::PhoneStep>,
    /// Buttons the player pressed on a screen, by name.
    pub buttons: Vec<String>,
    /// Values a screen's slider or toggle set, to copy into `Vars`.
    pub values: Vec<(String, f32)>,
}

/// What the scripts did in a step.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptCommand {
    Set(u64, Vec3),
    Push(u64, Vec3),
    Text(String),
    Message(String),
    Stop,
    /// Buzz the phone in this seat (0 to 7): strength 0 to 1, seconds.
    Buzz(usize, f32, f32),
    /// Make the way this seat's phone is held now straight ahead.
    Recentre(usize),
    ShowScreen(String),
    HideScreen(String),
    /// `Destroy(thing)`.
    Destroy(u64),
    /// `SetActive(thing, on)`.
    SetActive(u64, bool),
    /// `PlaySound("Coin")`, from where the thing is when there is one.
    PlaySound(String, Option<u64>),
    /// A `Vars` entry changed, so screens can show it.
    Value(String, f32),
}

/// A mistake in a script: where, if known, and what.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptError {
    /// The class it happened in; empty when not known.
    pub class: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub message: String,
}

/// Runs C# behaviours one step at a time.
pub trait Scripts {
    fn start(&mut self, start: &ScriptStart) -> Result<(), ScriptError>;
    fn step(&mut self, step: &ScriptStep) -> Result<Vec<ScriptCommand>, ScriptError>;
    /// Lines the scripts printed since the last call, oldest first.
    fn take_printed(&mut self) -> Vec<String> {
        Vec::new()
    }
}
