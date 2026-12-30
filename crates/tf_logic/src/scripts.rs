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

/// One thing as the scripts know it.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptThing {
    pub id: u64,
    pub position: Vec3,
    /// Which way it faces: x, y, z and w.
    pub rotation: [f32; 4],
    /// Its size as a multiple of its model's.
    pub size: f32,
    /// "Coin 12".
    pub name: String,
    /// What it is a copy of: "Coin".
    pub kind: String,
}

/// A copy made while playing that the scripts should know: by the boxes,
/// or by a script (then they learn its final name).
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptMade {
    pub thing: ScriptThing,
    /// The thing it was copied from, whose C# behaviours it gets.
    pub original: u64,
}

/// A message on its way: to every behaviour, or to one thing's.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptMessage {
    pub name: String,
    /// The thing it is for; None for every behaviour.
    pub to: Option<u64>,
    /// The number sent with it; 0 when none was.
    pub value: f32,
}

impl ScriptMessage {
    /// A message to every behaviour, with no number.
    pub fn to_all(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            to: None,
            value: 0.0,
        }
    }
}

/// Everything the scripts start from.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptStart {
    pub instances: Vec<ScriptInstance>,
    pub player: u64,
    /// Every thing: where it is, which way it faces, its size and name.
    pub things: Vec<ScriptThing>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScriptEvent {
    Enters {
        me: u64,
        other: Option<u64>,
    },
    Leaves {
        me: u64,
        other: Option<u64>,
    },
    /// `touch` is seen from `me`.
    Touches {
        me: u64,
        other: Option<u64>,
        touch: tf_physics::Touch,
    },
    StopsTouching {
        me: u64,
        other: Option<u64>,
    },
    /// `me` was shown, hidden or destroyed last step.
    Shown {
        me: u64,
    },
    Hidden {
        me: u64,
    },
    Destroyed {
        me: u64,
    },
}

/// One fixed step for the scripts.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptStep {
    pub step: u64,
    /// The first step of play: WhenPlayStarts runs.
    pub first: bool,
    pub player: Vec3,
    /// Which way the player looks, in radians: 0 is along -Z, turning left adds.
    pub yaw: f32,
    /// Things that may have moved or turned: where they are, which way they
    /// face and their size.
    pub moved: Vec<(u64, Vec3, [f32; 4], f32)>,
    /// Things hidden or destroyed now: behaviours on them wait or stop.
    pub gone: Vec<u64>,
    pub events: Vec<ScriptEvent>,
    pub keys: Vec<KeyChange>,
    pub messages: Vec<ScriptMessage>,
    /// Every phone's values and what the phones did, when phones are on.
    pub phones: Option<tf_motion::PhoneStep>,
    /// Buttons the player pressed on a screen, by name.
    pub buttons: Vec<String>,
    /// Values a screen's slider or toggle set, to copy into `Vars`.
    pub values: Vec<(String, f32)>,
    /// Copies made since the last step.
    pub made: Vec<ScriptMade>,
    /// Every attached thing and what carries it.
    pub attached: Vec<(u64, u64)>,
    /// The mouse this step, as the Keys and mouse boxes see it: where it is
    /// (None while it looks around), how far it moved and the wheel.
    pub mouse: (Option<[f32; 2]>, [f32; 2], f32),
    /// The first gamepad: left stick x and y, right stick x and y, left and
    /// right trigger.
    pub pad: [f32; 6],
    /// The game's own controls, when they changed since the last step.
    pub controls: Option<Vec<crate::input::Control>>,
    /// The layers' names, 32 of them, on the first step.
    pub layers: Option<Vec<String>>,
    /// `Time.timeScale`.
    pub speed: f32,
    /// Every saved value (`PlayerPrefs`), on the first step and after the
    /// boxes change one.
    pub saved: Option<crate::SavedValues>,
    /// The scene's name, on the first step.
    pub scene: Option<String>,
    /// Sounds playing, by the name each was started with and the thing it
    /// plays from.
    pub playing: Vec<(String, Option<u64>)>,
    /// The character's clip playing now.
    pub clip: Option<String>,
    /// The character's clips that ended since the last step.
    pub clips_ended: Vec<String>,
}

/// One frame for the scripts' EveryFrame, as Unity's Update.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptFrame {
    /// How long the frame took, slowed by the game speed (`Time.deltaTime`).
    pub seconds: f32,
    /// `Time.timeScale`.
    pub speed: f32,
    /// At game speed 0, the keys and screen buttons pressed this frame.
    pub keys: Vec<KeyChange>,
    pub buttons: Vec<String>,
}

/// What the scripts did in a step.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptCommand {
    Set(u64, Vec3),
    /// Face this way: x, y, z and w.
    Turn(u64, [f32; 4]),
    /// Make it this many times its model's size.
    Size(u64, f32),
    /// Make a copy with this id of a thing, at a place, facing this way.
    Copy {
        id: u64,
        original: u64,
        position: Vec3,
        rotation: [f32; 4],
    },
    /// Attach a thing to another, or let go of it (None).
    Attach(u64, Option<u64>),
    Push(u64, Vec3),
    Text(String),
    Message(String),
    /// A message to one thing's behaviours, with a number.
    MessageTo(u64, String, f32),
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
    /// `rigidbody.linearVelocity = v`.
    Velocity(u64, Vec3),
    /// `rigidbody.angularVelocity = v`.
    Spin(u64, Vec3),
    /// `rigidbody.AddForce(force, mode)`.
    Force(u64, Vec3, tf_physics::ForceMode),
    /// `rigidbody.useGravity = on`.
    Gravity(u64, bool),
    /// `thing.layer = n`.
    Layer(u64, u8),
    /// `Time.timeScale = s`.
    Speed(f32),
    /// `Physics.IgnoreLayerCollision(a, b, ignore)`.
    IgnoreLayers(u8, u8, bool),
    /// `PlayerPrefs.SetInt`, `SetFloat` or `SetString`.
    Save(String, crate::SavedValue),
    /// `PlayerPrefs.DeleteKey`.
    DeleteSaved(String),
    /// `PlayerPrefs.DeleteAll`.
    DeleteAllSaved,
    /// `SceneManager.LoadScene(name)`.
    LoadScene(String),
    /// A sound that loops, stops or changes, from a thing or the scene's.
    Sound(String, Option<u64>, crate::run::SoundDo),
    /// `PlayClip`, `CrossFadeClip`, `StopClip`, `SetClipSpeed`.
    Animation(crate::run::AnimDo),
    /// `PlayEffect(name, thing, offset)` or `StopEffects(thing)`.
    Effect(crate::run::EffectDo),
    /// `SetColor(thing, color)`: the thing's tint, by play id.
    Colour(u64, [f32; 3]),
    /// `SetSunColor(color)`.
    SunColour([f32; 3]),
    /// `SetSunBrightness(brightness)`.
    SunBrightness(f32),
}

/// A question a C# script asks physics in the middle of its step, as
/// Unity's `Physics.Raycast` and `rigidbody.linearVelocity` read it at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScriptAsk {
    /// `mask` is the layers the ray sees.
    Ray {
        from: Vec3,
        dir: Vec3,
        max: f32,
        mask: u32,
    },
    Near {
        centre: Vec3,
        radius: f32,
        mask: u32,
    },
    Body(u64),
    /// A thing's layer.
    Layer(u64),
}

/// A thing's physics body, as a script reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptBody {
    pub velocity: Vec3,
    pub spin: Vec3,
    pub mass: f32,
    /// Physics pushes it: its velocity, forces and gravity can be set.
    pub pushed: bool,
    /// Gravity pulls it.
    pub gravity: bool,
}

/// The answer to a [`ScriptAsk`].
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptAnswer {
    /// What a ray hit (the thing, or None for the ground), where, its
    /// normal and how far; None when it hit nothing.
    Ray(Option<(Option<u64>, Vec3, Vec3, f32)>),
    Near(Vec<u64>),
    /// None for a thing that isn't there.
    Body(Option<ScriptBody>),
    /// None for a thing that isn't there.
    Layer(Option<u8>),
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
    /// A step during which the scripts can ask physics questions.
    fn step_asking(
        &mut self,
        step: &ScriptStep,
        _ask: &mut dyn FnMut(ScriptAsk) -> ScriptAnswer,
    ) -> Result<Vec<ScriptCommand>, ScriptError> {
        self.step(step)
    }
    /// A frame: the scripts' EveryFrame methods, after the frame's steps.
    fn frame_asking(
        &mut self,
        _frame: &ScriptFrame,
        _ask: &mut dyn FnMut(ScriptAsk) -> ScriptAnswer,
    ) -> Result<Vec<ScriptCommand>, ScriptError> {
        Ok(Vec::new())
    }
    /// Lines the scripts printed since the last call, oldest first.
    fn take_printed(&mut self) -> Vec<String> {
        Vec::new()
    }
}
