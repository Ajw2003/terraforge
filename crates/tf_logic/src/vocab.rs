//! The one list of words: every box in the Logic graph, with the name C#
//! uses for the same thing, its pins and a plain sentence. Graph and C#
//! never drift apart because both come from here.

use serde::{Deserialize, Serialize};

mod uses;

/// What flows along a pin: the "go on" of a chain, or a type of value.
/// Value types show their C# names (`float`, `bool`); the saved names of
/// the first five stay as they were so old scenes open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PinKind {
    /// Thick, with an arrow: what happens next.
    Flow,
    /// C# `float`.
    Number,
    /// C# `bool`.
    YesNo,
    /// C# `string`.
    Text,
    Position,
    Thing,
    /// C# `int`.
    Int,
    /// C# `double`.
    Double,
    /// C# `char`.
    Char,
    /// Whatever type the box works with: a variable's type, or what an Add
    /// box adds (it follows its links, as C# does).
    Same,
    /// C# `List<T>`: a list that grows and shrinks.
    List(Elem),
    /// C# `T[]`: an array, a set number of slots.
    Array(Elem),
    /// One item of the list or array the box works with.
    Item,
    /// Unity's `Vector2`: x and y.
    Vector2,
    /// Unity's `Color`: r, g, b and a, each 0 to 1.
    Color,
    /// One of the behaviour's own enums, by its place in `Behaviour::enums`.
    Enum(u8),
    /// One of the behaviour's own structs, by its place in `Behaviour::structs`.
    Struct(u8),
    /// Which way a thing points: Terra Forge's `Rotation`, Unity's `Quaternion`.
    Rotation,
}

/// What a list or an array holds: one of the single types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Elem {
    Int,
    Float,
    Double,
    Bool,
    String,
    Char,
    Position,
    Thing,
    Vector2,
    Color,
    /// One of the behaviour's own enums.
    Enum(u8),
    /// One of the behaviour's own structs.
    Struct(u8),
    Rotation,
}

impl Elem {
    pub const ALL: [Self; 11] = [
        Self::Int,
        Self::Float,
        Self::Double,
        Self::Bool,
        Self::String,
        Self::Char,
        Self::Position,
        Self::Thing,
        Self::Vector2,
        Self::Color,
        Self::Rotation,
    ];

    /// The single type an item has.
    pub fn kind(self) -> PinKind {
        match self {
            Self::Int => PinKind::Int,
            Self::Float => PinKind::Number,
            Self::Double => PinKind::Double,
            Self::Bool => PinKind::YesNo,
            Self::String => PinKind::Text,
            Self::Char => PinKind::Char,
            Self::Position => PinKind::Position,
            Self::Thing => PinKind::Thing,
            Self::Vector2 => PinKind::Vector2,
            Self::Color => PinKind::Color,
            Self::Rotation => PinKind::Rotation,
            Self::Enum(i) => PinKind::Enum(i),
            Self::Struct(i) => PinKind::Struct(i),
        }
    }

    /// The item type for a single type; None for flow, lists and the rest.
    pub fn of(kind: PinKind) -> Option<Self> {
        match kind {
            PinKind::Enum(i) => Some(Self::Enum(i)),
            PinKind::Struct(i) => Some(Self::Struct(i)),
            k => Self::ALL.into_iter().find(|e| e.kind() == k),
        }
    }

    /// The .NET name C#'s ToString uses for a list of these.
    pub fn dotnet(self) -> &'static str {
        match self {
            Self::Int => "System.Int32",
            Self::Float => "System.Single",
            Self::Double => "System.Double",
            Self::Bool => "System.Boolean",
            Self::String => "System.String",
            Self::Char => "System.Char",
            Self::Position => "TerraForge.Position",
            Self::Thing => "TerraForge.Thing",
            Self::Vector2 => "TerraForge.Vector2",
            Self::Color => "TerraForge.Color",
            Self::Rotation => "TerraForge.Rotation",
            // Named by the behaviour; see Behaviour::type_name.
            Self::Enum(_) | Self::Struct(_) => "",
        }
    }
}

const LIST_NAMES: [&str; 11] = [
    "List<int>",
    "List<float>",
    "List<double>",
    "List<bool>",
    "List<string>",
    "List<char>",
    "List<Position>",
    "List<Thing>",
    "List<Vector2>",
    "List<Color>",
    "List<Rotation>",
];
const ARRAY_NAMES: [&str; 11] = [
    "int[]",
    "float[]",
    "double[]",
    "bool[]",
    "string[]",
    "char[]",
    "Position[]",
    "Thing[]",
    "Vector2[]",
    "Color[]",
    "Rotation[]",
];

impl PinKind {
    /// Every type a value, a field or a local can have, in the order the
    /// pickers list them.
    pub const VALUES: [Self; 11] = [
        Self::Int,
        Self::Number,
        Self::Double,
        Self::YesNo,
        Self::Text,
        Self::Char,
        Self::Position,
        Self::Vector2,
        Self::Color,
        Self::Rotation,
        Self::Thing,
    ];

    /// The name shown on pins and in lists: the C# type.
    pub fn word(self) -> &'static str {
        match self {
            Self::Flow => "What happens next",
            Self::Same => "the box's type",
            Self::Item => "an item of the list",
            k => k.csharp(),
        }
    }

    /// The C# type for a value of this kind.
    pub fn csharp(self) -> &'static str {
        match self {
            Self::Flow => "void",
            Self::Number => "float",
            Self::YesNo => "bool",
            Self::Text => "string",
            Self::Position => "Position",
            Self::Thing => "Thing",
            Self::Int => "int",
            Self::Double => "double",
            Self::Char => "char",
            Self::Same => "var",
            Self::Item => "var",
            Self::Vector2 => "Vector2",
            Self::Color => "Color",
            Self::Rotation => "Rotation",
            // Your own types are named by the behaviour: Behaviour::type_name.
            Self::Enum(_) => "enum",
            Self::Struct(_) => "struct",
            Self::List(Elem::Enum(_) | Elem::Struct(_)) => "List<T>",
            Self::Array(Elem::Enum(_) | Elem::Struct(_)) => "T[]",
            Self::List(e) => LIST_NAMES[Elem::ALL.iter().position(|x| *x == e).unwrap_or(0)],
            Self::Array(e) => ARRAY_NAMES[Elem::ALL.iter().position(|x| *x == e).unwrap_or(0)],
        }
    }

    /// A few plain words for messages: "a float (a number)".
    pub fn gist(self) -> &'static str {
        match self {
            Self::Flow => "what happens next",
            Self::Number => "a number",
            Self::Int => "a whole number",
            Self::Double => "a long number",
            Self::YesNo => "yes or no",
            Self::Text => "text",
            Self::Char => "one letter",
            Self::Position => "a position",
            Self::Thing => "a thing in the scene",
            Self::Vector2 => "two numbers",
            Self::Color => "a colour",
            Self::Rotation => "which way it points",
            Self::Enum(_) => "one of your named values",
            Self::Struct(_) => "your own type",
            Self::List(_) => "a list",
            Self::Array(_) => "an array",
            Self::Same | Self::Item => "a value",
        }
    }

    /// What a value of this type holds, in plain words, for hover notes.
    pub fn plain(self) -> &'static str {
        match self {
            Self::Flow => "What happens next: link a Then to a Go.",
            Self::Int => "A whole number, like 3, -2 or 100: counts, lives, an index.",
            Self::Number => {
                "A number with a decimal point, like 2.5: speed, seconds, size. Unity's usual number."
            }
            Self::Double => {
                "A decimal with about twice the digits of a float. For long sums; Unity itself uses float."
            }
            Self::YesNo => "true or false.",
            Self::Text => "Text, like \"Hello\".",
            Self::Char => "One letter or symbol, like 'A'.",
            Self::Position => "A position, direction or size in 3D: X, Y and Z, in metres.",
            Self::Thing => "A thing in the scene, or null for none.",
            Self::Vector2 => {
                "Two floats, x and y: a point on the screen, a stick direction or a 2D size. Unity's Vector2."
            }
            Self::Color => {
                "A colour: red, green and blue, and alpha (how solid it is), each from 0 to 1. Unity's Color."
            }
            Self::Rotation => {
                "Which way something points. Made from angles in degrees around X, Y and Z. Unity calls it a Quaternion."
            }
            Self::Same => "The same type as the box works with.",
            Self::Item => "One item of the list or array, of the type it holds.",
            Self::Enum(_) => "One of a set of named values you list, like Weapon.Bow. C#'s enum.",
            Self::Struct(_) => {
                "Your own type made of fields, like an Enemy with a name and health. Copied when set, as C#'s struct is."
            }
            Self::List(_) => {
                "A list that grows and shrinks: Add puts an item on the end, and items are numbered from 0. C#'s List<T>."
            }
            Self::Array(_) => {
                "An array: a set number of slots, numbered from 0, made once with its length. C#'s T[]."
            }
        }
    }

    /// A list or an array.
    pub fn is_collection(self) -> bool {
        matches!(self, Self::List(_) | Self::Array(_))
    }

    /// What a list or array holds.
    pub fn elem(self) -> Option<Elem> {
        match self {
            Self::List(e) | Self::Array(e) => Some(e),
            _ => None,
        }
    }

    /// Every list and array type, for the type pickers.
    pub fn collections() -> impl Iterator<Item = Self> {
        Elem::ALL
            .into_iter()
            .map(Self::List)
            .chain(Elem::ALL.into_iter().map(Self::Array))
    }

    /// int, float or double.
    pub fn is_number(self) -> bool {
        matches!(self, Self::Int | Self::Number | Self::Double)
    }

    /// C# lets a value of this type go into `to` by itself: the same type,
    /// or a widening like int into float (C#'s implicit conversions).
    pub fn fits(self, to: Self) -> bool {
        self == to
            || matches!(
                (self, to),
                (Self::Int, Self::Number | Self::Double)
                    | (Self::Number, Self::Double)
                    | (Self::Char, Self::Int | Self::Number | Self::Double)
            )
    }

    /// The type C# gives `a op b` for two numbers: the wider one. Two chars
    /// make an int, as in C#.
    pub fn wider(a: Self, b: Self) -> Self {
        let rank = |k: Self| match k {
            Self::Double => 3,
            Self::Number => 2,
            _ => 1,
        };
        let w = if rank(a) >= rank(b) { a } else { b };
        if w == Self::Char { Self::Int } else { w }
    }

    /// C# allows a `const` of this type.
    pub fn can_be_constant(self) -> bool {
        matches!(
            self,
            Self::Int | Self::Number | Self::Double | Self::YesNo | Self::Text | Self::Char
        )
    }
}

/// One pin: its name on the box and what flows through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    pub name: &'static str,
    pub kind: PinKind,
}

const fn flow(name: &'static str) -> Pin {
    Pin {
        name,
        kind: PinKind::Flow,
    }
}

const fn pin(name: &'static str, kind: PinKind) -> Pin {
    Pin { name, kind }
}

/// The groups in the Add a box list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// Start a chain.
    Events,
    /// Do something.
    Actions,
    /// Decide, repeat and wait.
    Flow,
    /// Fields and local variables.
    Variables,
    /// Typed-in values, things and positions.
    Values,
    /// Arithmetic: + - * / %, and vectors.
    Math,
    /// Unity's Mathf: Abs, Round, Lerp and the rest.
    Mathf,
    /// == != < > <= >=, && || ! and ?:.
    Compare,
    /// Joining text.
    Text,
    /// Casts and parsing.
    Convert,
    /// List<T>.
    Lists,
    /// T[].
    Arrays,
    /// Your own methods.
    Methods,
    /// Your own enums and structs.
    Types,
    /// Phones as motion controllers, through Drop Motion.
    Phones,
    /// Things while playing: turning, size, finding them.
    Things,
    /// Keys, the mouse, axes and buttons: Unity's Input class.
    Input,
    /// Velocity, forces, gravity, rays and overlaps: Unity's Rigidbody and Physics.
    Physics,
    /// Values kept between plays: Unity's PlayerPrefs.
    Saving,
    /// Sounds that loop, stop, and change volume and pitch: Unity's AudioSource.
    Sound,
    /// The character's own clips over its walking: Unity's Animator layers.
    Animation,
    /// Particle effects: Unity's ParticleSystem.
    Effects,
    /// A thing's colour and the sun's light: Unity's material.color and Light.
    Looks,
    /// Walking, jumping, facing and animating the player: Unity's
    /// CharacterController and Animator.
    Player,
}

impl Group {
    pub const ALL: [Self; 24] = [
        Self::Events,
        Self::Input,
        Self::Player,
        Self::Physics,
        Self::Actions,
        Self::Flow,
        Self::Variables,
        Self::Values,
        Self::Things,
        Self::Math,
        Self::Mathf,
        Self::Compare,
        Self::Text,
        Self::Convert,
        Self::Lists,
        Self::Arrays,
        Self::Methods,
        Self::Types,
        Self::Saving,
        Self::Sound,
        Self::Animation,
        Self::Effects,
        Self::Looks,
        Self::Phones,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Self::Events => "When",
            Self::Actions => "Do",
            Self::Flow => "Decide and wait",
            Self::Variables => "Variables",
            Self::Values => "Values",
            Self::Math => "Math",
            Self::Mathf => "Mathf",
            Self::Compare => "Compare and logic",
            Self::Text => "Text",
            Self::Convert => "Convert",
            Self::Lists => "Lists",
            Self::Arrays => "Arrays",
            Self::Methods => "Methods",
            Self::Types => "Enums and structs",
            Self::Phones => "Phones",
            Self::Things => "Things and turning",
            Self::Input => "Keys and mouse",
            Self::Physics => "Physics",
            Self::Saving => "Scenes and saving",
            Self::Sound => "Sound",
            Self::Animation => "Animation clips",
            Self::Player => "The player",
            Self::Effects => "Effects",
            Self::Looks => "Colours and light",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Events => {
                "Boxes that start a chain when something happens. Each kind is one C# method."
            }
            Self::Actions => "Boxes that make something happen: one C# statement each.",
            Self::Flow => {
                "Boxes that choose a way, repeat, or wait before going on: if, for and await."
            }
            Self::Variables => {
                "Fields that belong to these rules and last while playing, local variables that live only inside one chain, and boxes that read and change them."
            }
            Self::Values => {
                "Values you type in (int, float, bool, string...), positions, and things in the scene."
            }
            Self::Math => {
                "Arithmetic on int, float and double: + - * / %. Add also joins text. Also the length, direction, dot and cross of vectors."
            }
            Self::Mathf => {
                "Unity's Mathf: Abs, Min, Max, Clamp, rounding, square roots, powers, Sin, Cos, Lerp, Move towards and PI."
            }
            Self::Compare => {
                "Comparing values and combining true or false: == != < > <= >=, && || ! and ?:."
            }
            Self::Text => {
                "Making and reading text: joining, filling in values, length, capitals, finding and replacing, and taking part of it."
            }
            Self::Convert => "Turning one type into another: casts like (int), ToString and Parse.",
            Self::Lists => {
                "Lists that grow and shrink, C#'s List<T>: add, insert, remove, count, and get or set an item by its number."
            }
            Self::Arrays => {
                "Arrays, C#'s T[]: a set number of slots made once, each read or set by its number."
            }
            Self::Methods => {
                "Your own methods: a chain you name once and run from anywhere with Call, with parameters and a value it gives back."
            }
            Self::Types => {
                "Your own types: enums (a set of named values, like Weapon.Bow) and structs (fields that go together, like an Enemy)."
            }
            Self::Phones => {
                "Phones as motion controllers, through Drop Motion: tilt, twist, turn, pointer, swing, shake and throw."
            }
            Self::Things => {
                "Things while playing: which way they point (Rotation, Unity's Quaternion), turning them, their size, and finding them by name. Unity's transform and Find."
            }
            Self::Physics => {
                "Moving things with physics and asking physics what is where, as Unity's Rigidbody and Physics do: velocity, forces, gravity, rays and things near a point. Works on things whose Moves is Pushed by physics."
            }
            Self::Looks => {
                "Changing how things look while playing, as Unity's material.color and the sun's Light: a thing that flashes red when hit, a door that turns green when it opens, a sunset the game makes. Works on Library objects and Model-mode models."
            }
            Self::Effects => {
                "Starting and stopping the scene's particle effect while playing, as Unity's ParticleSystem: sparks on a hit, smoke from a chimney, a burst when a coin is picked up. Make the effect in Effects mode."
            }
            Self::Animation => {
                "Playing the character's own clips over its walking, as Unity's Animator does on a layer above the base: a wave, a sword swing, a dance. Make clips in Characters and Rigging. Works on the character you play as in Third-person."
            }
            Self::Sound => {
                "Sounds that keep playing until stopped, like music or an engine, and changing a playing sound's volume and pitch, as Unity's AudioSource. Play a sound (under Do) plays one once."
            }
            Self::Saving => {
                "Levels and values that stay when the game closes. Load scene goes to another level, as Unity's SceneManager. Saved values are Unity's PlayerPrefs: a high score, the volume, the last level reached. Each is saved under a key you name, as an int, a float or a string. To JSON and From JSON (JsonUtility) keep a whole struct as a string, for save slots."
            }
            Self::Player => {
                "Walking, jumping, turning and animating the player, as Unity's CharacterController and Animator do. A new project's player moves by these boxes: open The player in the Logic list to see how."
            }
            Self::Input => {
                "Reading the keys, the mouse, axes and buttons yourself, as Unity's Input class does: is a key held, where the mouse is, Horizontal and Vertical, Fire1 and Jump. Usually read in Every step."
            }
        }
    }
}

/// What a box does. The order here is the order in the Tool shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Op {
    // ---- Events ----
    PlayStarts,
    EveryStep,
    EveryFrame,
    AfterEveryStep,
    KeyPressed,
    KeyReleased,
    SomethingEnters,
    SomethingLeaves,
    SomethingTouches,
    SomethingStopsTouching,
    TimerEnds,
    /// A clip on the character reached its end.
    ClipEnds,
    WhenMade,
    WhenShown,
    WhenHidden,
    WhenDestroyed,
    MessageArrives,
    ButtonPressed,
    // ---- Actions ----
    MoveBy,
    SetPosition,
    Push,
    ShowText,
    SendMessage,
    ShowScreen,
    HideScreen,
    StartTimer,
    StartRepeatingTimer,
    StopTimer,
    SetRulesOn,
    StopPlay,
    /// Unity's `Destroy(gameObject)`.
    Destroy,
    /// Unity's `SetActive(false)`.
    Hide,
    /// Unity's `SetActive(true)`.
    Show,
    PlaySound,
    // ---- Flow ----
    If,
    Repeat,
    Wait,
    WaitUntil,
    StopWaiting,
    // ---- Values ----
    Number,
    YesNo,
    Text,
    MakePosition,
    Me,
    ThePlayer,
    PositionOf,
    Distance,
    IsPlayer,
    Add,
    Subtract,
    Multiply,
    Divide,
    IsMore,
    IsLess,
    IsEqual,
    Not,
    And,
    Or,
    Random,
    SecondsPlayed,
    RulesOn,
    GameSpeed,
    SetGameSpeed,
    // ---- Variables ----
    GetVariable,
    SetVariable,
    ChangeVariable,
    // ---- Phones (Drop Motion) ----
    PhoneJoins,
    PhoneLeaves,
    PhoneSwung,
    PhoneShaken,
    PhoneThrows,
    PhoneButtonPressed,
    PhoneButtonReleased,
    BuzzPhone,
    RecentrePhone,
    PhoneTilt,
    PhoneTwist,
    PhoneTurn,
    PhonePointer,
    PhoneSwingSpeed,
    PhoneStick,
    PhoneButtonHeld,
    PhoneJoined,
    PhonesJoined,
    // ---- Added with C# types (saved by name, so order here is free) ----
    LocalVariable,
    TakeFromVariable,
    CountUp,
    CountDown,
    Int,
    Double,
    Char,
    Nobody,
    PositionParts,
    Remainder,
    Negate,
    Scale,
    IsNotEqual,
    AtLeast,
    AtMost,
    PickOne,
    Join,
    ToInt,
    ToFloat,
    ToDouble,
    ToText,
    ReadInt,
    ReadFloat,
    // ---- Lists, arrays and loops (slice 2) ----
    While,
    ForEach,
    Break,
    Continue,
    NewList,
    ListAdd,
    ListInsert,
    ListRemove,
    ListRemoveAt,
    ListClear,
    ListCount,
    ListContains,
    ListIndexOf,
    GetItem,
    SetItem,
    NewArray,
    ArrayLength,
    // ---- Unity's library (slice 3) ----
    DebugLog,
    MakeVector2,
    Vector2Parts,
    MakeColor,
    ColorParts,
    VectorLength,
    Normalize,
    Dot,
    Cross,
    Abs,
    Min,
    Max,
    Clamp,
    Round,
    Floor,
    Ceil,
    RoundToInt,
    FloorToInt,
    Sqrt,
    Pow,
    Sin,
    Cos,
    Lerp,
    MoveTowards,
    Pi,
    TextLength,
    ToUpper,
    ToLower,
    TextContains,
    Replace,
    Substring,
    TextWithValues,
    ListSort,
    ListReverse,
    // ---- Your own methods, enums and structs (slice 4) ----
    Method,
    Return,
    Call,
    Switch,
    EnumValue,
    NewStruct,
    StructFields,
    SetStructField,
    // ---- Things at play time (Unity plan, slice 2) ----
    MakeRotation,
    RotationOf,
    RotationAngles,
    TurnPosition,
    CombineRotations,
    LookRotation,
    MakeCopy,
    AttachTo,
    Detach,
    ParentOf,
    // ---- Saving: Unity's PlayerPrefs ----
    SaveInt,
    SaveFloat,
    SaveString,
    LoadInt,
    LoadFloat,
    LoadString,
    HasSaved,
    DeleteSaved,
    DeleteAllSaved,
    /// Unity's `JsonUtility.ToJson`.
    ToJson,
    /// Unity's `JsonUtility.FromJson<T>`.
    FromJson,
    /// Unity's `SceneManager.LoadScene`.
    LoadScene,
    /// Unity's `SceneManager.GetActiveScene().name`.
    SceneName,
    // ---- Sound: Unity's AudioSource ----
    PlaySoundLooping,
    StopSound,
    SetSoundVolume,
    SetSoundPitch,
    IsSoundPlaying,
    // ---- Animation clips: Unity's Animator, on a layer over the walking ----
    PlayClip,
    CrossfadeClip,
    StopClip,
    SetClipSpeed,
    IsClipPlaying,
    // ---- Effects: Unity's ParticleSystem ----
    PlayEffect,
    StopEffects,
    // ---- Colours and light: Unity's material.color and Light ----
    SetColour,
    SetSunColour,
    SetSunBrightness,
    FieldOf,
    SetFieldOf,
    CallOn,
    // ---- Physics ----
    VelocityOf,
    SetVelocity,
    AddForce,
    SpinOf,
    SetSpin,
    UseGravity,
    MassOf,
    CastRay,
    ThingsNear,
    LayerOf,
    SetLayer,
    LayerNamed,
    LayerMask,
    IgnoreLayers,
    // ---- The player ----
    WalkPlayer,
    IsOnGround,
    JumpSpeed,
    PlayerFacing,
    SetPlayerFacing,
    PlayAnimation,
    SetAnimationSpeed,
    PlayingAnimation,
    StrideOf,
    // ---- More maths ----
    Atan2,
    MoveTowardsAngle,
    Rad2Deg,
    ClampLength,
    // ---- Input ----
    IsKeyHeld,
    KeyWentDown,
    KeyWentUp,
    IsMouseButtonHeld,
    MousePosition,
    MouseMovement,
    MouseWheel,
    Axis,
    AxisRaw,
    MoveInput,
    IsInputButtonHeld,
    InputButtonWentDown,
    InputButtonWentUp,
    SendMessageTo,
    Directions,
    SetRotation,
    Turn,
    LookAt,
    SetSize,
    SizeOf,
    EveryCopyOf,
    FindByName,
    NameOf,
}

/// Everything about one word.
#[derive(Clone, Copy, Debug)]
pub struct Word {
    /// The box's title.
    pub title: &'static str,
    /// The same thing in C#: a method for events, a call for actions.
    pub csharp: &'static str,
    pub group: Group,
    /// One plain sentence for the hover note.
    pub help: &'static str,
    pub inputs: &'static [Pin],
    pub outputs: &'static [Pin],
    /// The box has a name to fill in (a key, a message, a timer, a variable).
    pub named: Option<&'static str>,
}

use PinKind::*;

const THEN: &[Pin] = &[flow("Then")];
const GO: Pin = flow("Go");

impl Op {
    /// Every box, in the order the Add a box list shows them in each group.
    pub const ALL: [Op; 257] = [
        Op::PlayStarts,
        Op::EveryStep,
        Op::EveryFrame,
        Op::AfterEveryStep,
        Op::KeyPressed,
        Op::KeyReleased,
        Op::SomethingEnters,
        Op::SomethingLeaves,
        Op::SomethingTouches,
        Op::SomethingStopsTouching,
        Op::TimerEnds,
        Op::ClipEnds,
        Op::WhenMade,
        Op::WhenShown,
        Op::WhenHidden,
        Op::WhenDestroyed,
        Op::MessageArrives,
        Op::ButtonPressed,
        Op::MoveBy,
        Op::SetPosition,
        Op::Push,
        Op::ShowText,
        Op::SendMessage,
        Op::ShowScreen,
        Op::HideScreen,
        Op::StartTimer,
        Op::StartRepeatingTimer,
        Op::StopTimer,
        Op::SetRulesOn,
        Op::StopPlay,
        Op::Destroy,
        Op::Hide,
        Op::Show,
        Op::PlaySound,
        Op::DebugLog,
        Op::If,
        Op::Switch,
        Op::Repeat,
        Op::While,
        Op::ForEach,
        Op::Break,
        Op::Continue,
        Op::Wait,
        Op::WaitUntil,
        Op::StopWaiting,
        Op::GetVariable,
        Op::SetVariable,
        Op::ChangeVariable,
        Op::TakeFromVariable,
        Op::CountUp,
        Op::CountDown,
        Op::LocalVariable,
        Op::Int,
        Op::Number,
        Op::Double,
        Op::YesNo,
        Op::Text,
        Op::Char,
        Op::MakePosition,
        Op::PositionParts,
        Op::MakeVector2,
        Op::Vector2Parts,
        Op::MakeColor,
        Op::ColorParts,
        Op::Me,
        Op::ThePlayer,
        Op::Nobody,
        Op::PositionOf,
        Op::Distance,
        Op::IsPlayer,
        Op::Random,
        Op::SecondsPlayed,
        Op::RulesOn,
        Op::GameSpeed,
        Op::SetGameSpeed,
        Op::Add,
        Op::Subtract,
        Op::Multiply,
        Op::Divide,
        Op::Remainder,
        Op::Negate,
        Op::Scale,
        Op::VectorLength,
        Op::Normalize,
        Op::Dot,
        Op::Cross,
        Op::Abs,
        Op::Min,
        Op::Max,
        Op::Clamp,
        Op::Round,
        Op::Floor,
        Op::Ceil,
        Op::RoundToInt,
        Op::FloorToInt,
        Op::Sqrt,
        Op::Pow,
        Op::Sin,
        Op::Cos,
        Op::Lerp,
        Op::MoveTowards,
        Op::Pi,
        Op::IsEqual,
        Op::IsNotEqual,
        Op::IsMore,
        Op::IsLess,
        Op::AtLeast,
        Op::AtMost,
        Op::Not,
        Op::And,
        Op::Or,
        Op::PickOne,
        Op::Join,
        Op::TextWithValues,
        Op::TextLength,
        Op::ToUpper,
        Op::ToLower,
        Op::TextContains,
        Op::Replace,
        Op::Substring,
        Op::ToInt,
        Op::ToFloat,
        Op::ToDouble,
        Op::ToText,
        Op::ReadInt,
        Op::ReadFloat,
        Op::NewList,
        Op::ListAdd,
        Op::ListInsert,
        Op::ListRemove,
        Op::ListRemoveAt,
        Op::ListClear,
        Op::ListCount,
        Op::ListContains,
        Op::ListIndexOf,
        Op::GetItem,
        Op::SetItem,
        Op::ListSort,
        Op::ListReverse,
        Op::NewArray,
        Op::ArrayLength,
        Op::Method,
        Op::Call,
        Op::Return,
        Op::EnumValue,
        Op::NewStruct,
        Op::StructFields,
        Op::SetStructField,
        Op::PhoneJoins,
        Op::PhoneLeaves,
        Op::PhoneSwung,
        Op::PhoneShaken,
        Op::PhoneThrows,
        Op::PhoneButtonPressed,
        Op::PhoneButtonReleased,
        Op::BuzzPhone,
        Op::RecentrePhone,
        Op::PhoneTilt,
        Op::PhoneTwist,
        Op::PhoneTurn,
        Op::PhonePointer,
        Op::PhoneSwingSpeed,
        Op::PhoneStick,
        Op::PhoneButtonHeld,
        Op::PhoneJoined,
        Op::PhonesJoined,
        Op::SetRotation,
        Op::Turn,
        Op::LookAt,
        Op::SetSize,
        Op::MakeCopy,
        Op::AttachTo,
        Op::Detach,
        Op::RotationOf,
        Op::Directions,
        Op::SizeOf,
        Op::NameOf,
        Op::ParentOf,
        Op::SaveInt,
        Op::SaveFloat,
        Op::SaveString,
        Op::LoadInt,
        Op::LoadFloat,
        Op::LoadString,
        Op::HasSaved,
        Op::DeleteSaved,
        Op::DeleteAllSaved,
        Op::ToJson,
        Op::FromJson,
        Op::LoadScene,
        Op::SceneName,
        Op::PlaySoundLooping,
        Op::StopSound,
        Op::SetSoundVolume,
        Op::SetSoundPitch,
        Op::IsSoundPlaying,
        Op::PlayClip,
        Op::CrossfadeClip,
        Op::StopClip,
        Op::SetClipSpeed,
        Op::IsClipPlaying,
        Op::PlayEffect,
        Op::StopEffects,
        Op::SetColour,
        Op::SetSunColour,
        Op::SetSunBrightness,
        Op::EveryCopyOf,
        Op::FindByName,
        Op::MakeRotation,
        Op::RotationAngles,
        Op::TurnPosition,
        Op::CombineRotations,
        Op::LookRotation,
        Op::FieldOf,
        Op::SetFieldOf,
        Op::CallOn,
        Op::SendMessageTo,
        Op::IsKeyHeld,
        Op::KeyWentDown,
        Op::KeyWentUp,
        Op::IsMouseButtonHeld,
        Op::MousePosition,
        Op::MouseMovement,
        Op::MouseWheel,
        Op::Axis,
        Op::AxisRaw,
        Op::MoveInput,
        Op::IsInputButtonHeld,
        Op::InputButtonWentDown,
        Op::InputButtonWentUp,
        Op::VelocityOf,
        Op::SetVelocity,
        Op::AddForce,
        Op::SpinOf,
        Op::SetSpin,
        Op::UseGravity,
        Op::MassOf,
        Op::CastRay,
        Op::ThingsNear,
        Op::LayerOf,
        Op::SetLayer,
        Op::LayerNamed,
        Op::LayerMask,
        Op::IgnoreLayers,
        Op::WalkPlayer,
        Op::IsOnGround,
        Op::JumpSpeed,
        Op::PlayerFacing,
        Op::SetPlayerFacing,
        Op::PlayAnimation,
        Op::SetAnimationSpeed,
        Op::PlayingAnimation,
        Op::StrideOf,
        Op::Atan2,
        Op::MoveTowardsAngle,
        Op::Rad2Deg,
        Op::ClampLength,
    ];

    pub fn word(self) -> Word {
        let w = |title, csharp, group, help, inputs, outputs, named| Word {
            title,
            csharp,
            group,
            help,
            inputs,
            outputs,
            named,
        };
        use Group as G;
        match self {
            Op::PlayStarts => w(
                "When play starts",
                "WhenPlayStarts",
                G::Events,
                "Starts its chain once, when play begins.",
                &[],
                THEN,
                None,
            ),
            Op::EveryStep => w(
                "Every step",
                "EveryStep",
                G::Events,
                "Starts its chain sixty times a second while playing. Seconds is the length of one step.",
                &[],
                const { &[flow("Then"), pin("Seconds", Number)] },
                None,
            ),
            Op::EveryFrame => w(
                "Every frame",
                "EveryFrame",
                G::Events,
                "Starts its chain once each time the screen is drawn, as Unity's Update: as often as the screen allows, so more often on a fast computer. Seconds is how long the frame took, slowed by Game speed (Unity's Time.deltaTime). Use it for what you see, like a smooth camera or a turning sign; things that move or bump belong in Every step, which runs the same on every computer.",
                &[],
                const { &[flow("Then"), pin("Seconds", Number)] },
                None,
            ),
            Op::AfterEveryStep => w(
                "After every step",
                "AfterEveryStep",
                G::Events,
                "Starts its chain at the end of each step, after every Every step and other chain of that step has run, as Unity's LateUpdate. Seconds is the length of one step.",
                &[],
                const { &[flow("Then"), pin("Seconds", Number)] },
                None,
            ),
            Op::WhenMade => w(
                "When this is made",
                "WhenMade",
                G::Events,
                "Starts its chain once when the thing comes into the game, at the start of play or when it is copied, before any When play starts, as Unity's Awake.",
                &[],
                THEN,
                None,
            ),
            Op::WhenShown => w(
                "When shown",
                "WhenShown",
                G::Events,
                "Starts its chain at the next step after this thing is shown again by Show, as Unity's OnEnable.",
                &[],
                THEN,
                None,
            ),
            Op::WhenHidden => w(
                "When hidden",
                "WhenHidden",
                G::Events,
                "Starts its chain at the next step after this thing is hidden by Hide, as Unity's OnDisable. Its other rules wait while it is hidden, but this one runs.",
                &[],
                THEN,
                None,
            ),
            Op::WhenDestroyed => w(
                "When destroyed",
                "WhenDestroyed",
                G::Events,
                "Starts its chain at the next step after this thing is destroyed, as Unity's OnDestroy: the last thing its rules do, like dropping a coin or adding to the score. A Wait in it ends the chain.",
                &[],
                THEN,
                None,
            ),
            Op::KeyPressed => w(
                "When a key is pressed",
                "WhenKeyPressed",
                G::Events,
                "Starts its chain when this key goes down.",
                &[],
                THEN,
                Some("Key"),
            ),
            Op::KeyReleased => w(
                "When a key is let go",
                "WhenKeyReleased",
                G::Events,
                "Starts its chain when this key comes back up.",
                &[],
                THEN,
                Some("Key"),
            ),
            Op::SomethingEnters => w(
                "When something enters",
                "WhenSomethingEnters",
                G::Events,
                "Starts its chain when something goes into this trigger zone. Other is what went in.",
                &[],
                const { &[flow("Then"), pin("Other", Thing)] },
                None,
            ),
            Op::SomethingLeaves => w(
                "When something leaves",
                "WhenSomethingLeaves",
                G::Events,
                "Starts its chain when something comes out of this trigger zone. Other is what left.",
                &[],
                const { &[flow("Then"), pin("Other", Thing)] },
                None,
            ),
            Op::SomethingTouches => w(
                "When something touches this",
                "WhenSomethingTouches",
                G::Events,
                "Starts its chain when something bumps into this solid thing, as Unity's OnCollisionEnter. Other is what touched it (nothing for the ground), Point is where, Normal is the surface's direction there, pointing away from Other toward this thing, and Speed is how fast they came together, in metres a second.",
                &[],
                const {
                    &[
                        flow("Then"),
                        pin("Other", Thing),
                        pin("Point", Position),
                        pin("Normal", Position),
                        pin("Speed", Number),
                    ]
                },
                None,
            ),
            Op::SomethingStopsTouching => w(
                "When something stops touching this",
                "WhenSomethingStopsTouching",
                G::Events,
                "Starts its chain when something that was touching this solid thing moves away from it, as Unity's OnCollisionExit. Other is what moved away.",
                &[],
                const { &[flow("Then"), pin("Other", Thing)] },
                None,
            ),
            Op::TimerEnds => w(
                "When a timer ends",
                "WhenTimerEnds",
                G::Events,
                "Starts its chain when the timer with this name, started by Start timer, runs out.",
                &[],
                THEN,
                Some("Timer"),
            ),
            Op::ClipEnds => w(
                "When a clip ends",
                "WhenClipEnds",
                G::Events,
                "Starts its chain when a clip played by Play clip or Fade into clip reaches its end, as a Unity animation event at the clip's end. Clip is its name. With no clip picked, any clip's end starts it.",
                &[],
                const { &[flow("Then"), pin("Clip", Text)] },
                Some("Clip"),
            ),
            Op::MessageArrives => w(
                "When a message arrives",
                "WhenMessageArrives",
                G::Events,
                "Starts its chain when Send message sends a message with this name, or Send message to sends it to this thing. Value is the number sent with it (0 when none was).",
                &[],
                const { &[flow("Then"), pin("Value", Number)] },
                Some("Message"),
            ),
            Op::ButtonPressed => w(
                "When a button is pressed",
                "WhenButtonPressed",
                G::Events,
                "Starts its chain when the player presses the button with this name on a screen from Menus and HUD.",
                &[],
                THEN,
                Some("Button"),
            ),
            Op::MoveBy => w(
                "Move",
                "MoveBy",
                G::Actions,
                "Moves the thing this far from where it is, at once: from Every step, that is 60 times a second. An empty Thing is the thing these rules are on.",
                const { &[GO, pin("Thing", Thing), pin("By", Position)] },
                THEN,
                None,
            ),
            Op::SetPosition => w(
                "Set position",
                "SetPosition",
                G::Actions,
                "Puts the thing at this position.",
                const { &[GO, pin("Thing", Thing), pin("To", Position)] },
                THEN,
                None,
            ),
            Op::Push => w(
                "Push",
                "Push",
                G::Actions,
                "Shoves a thing that is pushed by physics in a direction. Strength is in kilogram metres a second.",
                const {
                    &[
                        GO,
                        pin("Thing", Thing),
                        pin("Direction", Position),
                        pin("Strength", Number),
                    ]
                },
                THEN,
                None,
            ),
            Op::ShowText => w(
                "Show text",
                "ShowText",
                G::Actions,
                "Shows the text in the strip above the view for a few seconds.",
                const { &[GO, pin("Text", Text)] },
                THEN,
                None,
            ),
            Op::SendMessage => w(
                "Send message",
                "SendMessage",
                G::Actions,
                "Sends a message with this name to every behaviour. Their When a message arrives boxes start on the next step.",
                const { &[GO] },
                THEN,
                Some("Message"),
            ),
            Op::ShowScreen => w(
                "Show screen",
                "ShowScreen",
                G::Actions,
                "Shows the screen with this name from Menus and HUD, such as Pause, on top of the others.",
                const { &[GO] },
                THEN,
                Some("Screen"),
            ),
            Op::HideScreen => w(
                "Hide screen",
                "HideScreen",
                G::Actions,
                "Hides the screen with this name from Menus and HUD.",
                const { &[GO] },
                THEN,
                Some("Screen"),
            ),
            Op::StartTimer => w(
                "Start timer",
                "StartTimer",
                G::Actions,
                "Starts the timer with this name. When it runs out, When a timer ends starts.",
                const { &[GO, pin("Seconds", Number)] },
                THEN,
                Some("Timer"),
            ),
            Op::StartRepeatingTimer => w(
                "Start repeating timer",
                "StartRepeatingTimer",
                G::Actions,
                "Starts the timer with this name so that it ends after First seconds and then again every Every seconds, as Unity's InvokeRepeating. When a timer ends starts each time, until Stop timer.",
                const { &[GO, pin("First", Number), pin("Every", Number)] },
                THEN,
                Some("Timer"),
            ),
            Op::StopTimer => w(
                "Stop timer",
                "StopTimer",
                G::Actions,
                "Stops the timer with this name, repeating or not, before it ends, as Unity's CancelInvoke.",
                const { &[GO] },
                THEN,
                Some("Timer"),
            ),
            Op::SetRulesOn => w(
                "Turn these rules on or off",
                "enabled =",
                G::Actions,
                "Off, these rules start no more chains (When boxes wait) until they are turned on again, as setting Unity's enabled to false; chains already waiting carry on. When shown, hidden and destroyed still start.",
                const { &[GO, pin("On", YesNo)] },
                THEN,
                None,
            ),
            Op::StopPlay => w(
                "Stop play",
                "StopPlay",
                G::Actions,
                "Stops playing, as the Stop button does.",
                const { &[GO] },
                &[],
                None,
            ),
            Op::Destroy => w(
                "Destroy",
                "Destroy",
                G::Actions,
                "Takes the thing out of the game for good: it isn't drawn, bumps nothing and its rules stop, and play frees what it kept for it. Stop brings it back. An empty Thing is the thing these rules are on.",
                const { &[GO, pin("Thing", Thing)] },
                THEN,
                None,
            ),
            Op::Hide => w(
                "Hide",
                "SetActive",
                G::Actions,
                "Hides the thing until Show: it isn't drawn, bumps nothing, sets off no zone, and its rules wait. An empty Thing is the thing these rules are on.",
                const { &[GO, pin("Thing", Thing)] },
                THEN,
                None,
            ),
            Op::Show => w(
                "Show",
                "SetActive",
                G::Actions,
                "Brings back a thing Hide hid, where it was. An empty Thing is the thing these rules are on.",
                const { &[GO, pin("Thing", Thing)] },
                THEN,
                None,
            ),
            Op::PlaySound => w(
                "Play a sound",
                "PlaySound",
                G::Actions,
                "Plays the scene's sound with this name once, from where the thing is (or everywhere, for the whole scene's rules). Pick it in the box's settings.",
                const { &[GO] },
                THEN,
                Some("Sound"),
            ),
            Op::If => w(
                "If",
                "if",
                G::Flow,
                "Goes on along Yes or No.",
                const { &[GO, pin("Is it so", YesNo)] },
                const { &[flow("Yes"), flow("No")] },
                None,
            ),
            Op::Repeat => w(
                "Repeat",
                "for",
                G::Flow,
                "Runs Each time this many times, then goes on along Then. i counts 0, 1, 2 and only exists inside Each time, like a for loop's counter.",
                const { &[GO, pin("Times", Int)] },
                const { &[flow("Each time"), flow("Then"), pin("i", Int)] },
                None,
            ),
            Op::Wait => w(
                "Wait",
                "await Wait",
                G::Flow,
                "Waits this many seconds, then goes on. Other chains keep running meanwhile.",
                const { &[GO, pin("Seconds", Number)] },
                THEN,
                None,
            ),
            Op::WaitUntil => w(
                "Wait until",
                "await WaitUntil",
                G::Flow,
                "Waits until Is it so is true, checking once a step, then goes on, as Unity's WaitUntil. Other chains keep running meanwhile.",
                const { &[GO, pin("Is it so", YesNo)] },
                THEN,
                None,
            ),
            Op::StopWaiting => w(
                "Stop waiting chains",
                "StopAllCoroutines",
                G::Flow,
                "Stops every chain of these rules that is waiting at a Wait or Wait until, as Unity's StopAllCoroutines, then goes on.",
                const { &[GO] },
                THEN,
                None,
            ),
            Op::Number => w(
                "float",
                "float",
                G::Values,
                "A float you type in: a number with a decimal point, like 2.5.",
                &[],
                const { &[pin("Value", Number)] },
                None,
            ),
            Op::YesNo => w(
                "bool",
                "bool",
                G::Values,
                "A bool you pick: true or false.",
                &[],
                const { &[pin("Value", YesNo)] },
                None,
            ),
            Op::Text => w(
                "string",
                "string",
                G::Values,
                "A string you type in: text, like \"Hello\".",
                &[],
                const { &[pin("Value", Text)] },
                None,
            ),
            Op::MakePosition => w(
                "Position",
                "new Position",
                G::Values,
                "A position or a direction from across (X), up (Y) and along (Z), in metres.",
                const { &[pin("X", Number), pin("Y", Number), pin("Z", Number)] },
                const { &[pin("Position", Position)] },
                None,
            ),
            Op::Me => w(
                "This thing",
                "Me",
                G::Values,
                "The thing this behaviour belongs to.",
                &[],
                const { &[pin("Thing", Thing)] },
                None,
            ),
            Op::ThePlayer => w(
                "The player",
                "Player",
                G::Values,
                "The one who is playing.",
                &[],
                const { &[pin("Thing", Thing)] },
                None,
            ),
            Op::PositionOf => w(
                "Position of",
                "PositionOf",
                G::Values,
                "Where a thing is now.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Position", Position)] },
                None,
            ),
            Op::Distance => w(
                "Distance",
                "Distance",
                G::Values,
                "How far apart two positions are, in metres.",
                const { &[pin("From", Position), pin("To", Position)] },
                const { &[pin("Metres", Number)] },
                None,
            ),
            Op::IsPlayer => w(
                "Is the player",
                "IsPlayer",
                G::Values,
                "Yes when the thing is the one who is playing.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Yes or no", YesNo)] },
                None,
            ),
            Op::Add => w(
                "Add",
                "+",
                G::Math,
                "Adds A and B: int, float, double or Position. With a string it joins text, as C# + does.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Sum", Same)] },
                None,
            ),
            Op::Subtract => w(
                "Take away",
                "-",
                G::Math,
                "Takes B away from A: int, float, double or Position.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Left", Same)] },
                None,
            ),
            Op::Multiply => w(
                "Times",
                "*",
                G::Math,
                "Multiplies A by B: int, float or double.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::Divide => w(
                "Divide",
                "/",
                G::Math,
                "Divides A by B, as C# does: two ints give an int and drop the rest, so 7 / 2 is 3. A float divided by 0 is Infinity; an int divided by 0 stops play with C#'s DivideByZeroException.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::IsMore => w(
                "Is more than",
                ">",
                G::Compare,
                "true when A is more than B.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", YesNo)] },
                None,
            ),
            Op::IsLess => w(
                "Is less than",
                "<",
                G::Compare,
                "true when A is less than B.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", YesNo)] },
                None,
            ),
            Op::IsEqual => w(
                "Is the same as",
                "==",
                G::Compare,
                "true when A and B are the same, for any type. Floats must match exactly, as in C#.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", YesNo)] },
                None,
            ),
            Op::Not => w(
                "Not",
                "!",
                G::Compare,
                "Turns true into false and false into true.",
                const { &[pin("Value", YesNo)] },
                const { &[pin("Opposite", YesNo)] },
                None,
            ),
            Op::And => w(
                "And",
                "&&",
                G::Compare,
                "true when both are true.",
                const { &[pin("A", YesNo), pin("B", YesNo)] },
                const { &[pin("Both", YesNo)] },
                None,
            ),
            Op::Or => w(
                "Or",
                "||",
                G::Compare,
                "true when either is true.",
                const { &[pin("A", YesNo), pin("B", YesNo)] },
                const { &[pin("Either", YesNo)] },
                None,
            ),
            Op::Random => w(
                "Random number",
                "Random",
                G::Values,
                "A number picked by chance between the two. The same game picks the same numbers each time.",
                const { &[pin("From", Number), pin("To", Number)] },
                const { &[pin("Number", Number)] },
                None,
            ),
            Op::SecondsPlayed => w(
                "Seconds played",
                "SecondsPlayed",
                G::Values,
                "How long play has been running.",
                &[],
                const { &[pin("Seconds", Number)] },
                None,
            ),
            Op::RulesOn => w(
                "These rules are on",
                "enabled",
                G::Values,
                "Whether these rules are on, as Unity's enabled. Turn these rules on or off changes it.",
                &[],
                const { &[pin("On", YesNo)] },
                None,
            ),
            Op::GameSpeed => w(
                "Game speed",
                "Time.timeScale",
                G::Values,
                "How fast the game runs: 1 is normal, 0.5 half speed, 0 stopped, as Unity's Time.timeScale.",
                &[],
                const { &[pin("Speed", Number)] },
                None,
            ),
            Op::SetGameSpeed => w(
                "Set game speed",
                "Time.timeScale =",
                G::Actions,
                "Changes how fast the game runs, then goes on along Then: 0 stops it for a pause menu, 0.3 is slow motion, 1 is normal. At 0, steps, timers and Wait stop; Every frame, keys and screen buttons still work, so a button can start it again.",
                const { &[GO, pin("Speed", Number)] },
                THEN,
                None,
            ),
            Op::GetVariable => w(
                "Variable",
                "name",
                G::Variables,
                "Reads a field or a local variable by its name. Its type is the type the variable was made with.",
                &[],
                const { &[pin("Value", Same)] },
                Some("Variable"),
            ),
            Op::SetVariable => w(
                "Set variable",
                "=",
                G::Variables,
                "Puts a value in the field or local variable with this name. Naming a variable that doesn't exist yet adds it as a public float field.",
                const { &[GO, pin("To", Same)] },
                THEN,
                Some("Variable"),
            ),
            Op::ChangeVariable => w(
                "Change variable",
                "+=",
                G::Variables,
                "Adds to the field or local variable with this name. Use a minus number to take away.",
                const { &[GO, pin("By", Same)] },
                THEN,
                Some("Variable"),
            ),
            Op::PhoneJoins => w(
                "When a phone joins",
                "WhenPhoneJoins",
                G::Phones,
                "Starts its chain when a phone joins, and once at the start of play for each phone already in. Phone is its number, 1 to 8.",
                &[],
                const { &[flow("Then"), pin("Phone", Number)] },
                None,
            ),
            Op::PhoneLeaves => w(
                "When a phone leaves",
                "WhenPhoneLeaves",
                G::Phones,
                "Starts its chain when a phone leaves. Phone is its number, 1 to 8.",
                &[],
                const { &[flow("Then"), pin("Phone", Number)] },
                None,
            ),
            Op::PhoneSwung => w(
                "When a phone is swung",
                "WhenPhoneSwung",
                G::Phones,
                "Starts its chain once for each flick of a phone. Strength is how hard, 0 to 1.",
                &[],
                const { &[flow("Then"), pin("Phone", Number), pin("Strength", Number)] },
                None,
            ),
            Op::PhoneShaken => w(
                "When a phone is shaken",
                "WhenPhoneShaken",
                G::Phones,
                "Starts its chain when a phone is shaken: three quick jolts.",
                &[],
                const { &[flow("Then"), pin("Phone", Number)] },
                None,
            ),
            Op::PhoneThrows => w(
                "When a phone throws",
                "WhenPhoneThrows",
                G::Phones,
                "Starts its chain when a player holds A, swings and lets go. Power is 0 to 1, Angle is degrees above level, Aim is degrees right of straight ahead.",
                &[],
                const {
                    &[
                        flow("Then"),
                        pin("Phone", Number),
                        pin("Power", Number),
                        pin("Angle", Number),
                        pin("Aim", Number),
                    ]
                },
                None,
            ),
            Op::PhoneButtonPressed => w(
                "When a phone button is pressed",
                "WhenPhoneButtonPressed",
                G::Phones,
                "Starts its chain when this button on a phone goes down: A, B, X, Y, Start, Up and so on.",
                &[],
                const { &[flow("Then"), pin("Phone", Number)] },
                Some("Button"),
            ),
            Op::PhoneButtonReleased => w(
                "When a phone button is let go",
                "WhenPhoneButtonReleased",
                G::Phones,
                "Starts its chain when this button on a phone comes back up.",
                &[],
                const { &[flow("Then"), pin("Phone", Number)] },
                Some("Button"),
            ),
            Op::BuzzPhone => w(
                "Buzz phone",
                "BuzzPhone",
                G::Phones,
                "Buzzes a phone, strength 0 to 1, for up to 2 seconds. Android phones buzz; iPhones can't be buzzed by a web page.",
                const {
                    &[
                        GO,
                        pin("Phone", Number),
                        pin("Strength", Number),
                        pin("Seconds", Number),
                    ]
                },
                THEN,
                None,
            ),
            Op::RecentrePhone => w(
                "Recentre phone",
                "RecentrePhone",
                G::Phones,
                "Makes the way the phone is held now straight ahead. Select on the phone does the same.",
                const { &[GO, pin("Phone", Number)] },
                THEN,
                None,
            ),
            Op::PhoneTilt => w(
                "Phone tilt",
                "Phone(n).Tilt",
                G::Phones,
                "How far a phone leans, each -1 to 1. Move is the lean times Speed for one step, so Every step into Move rolls a thing the way the phone leans.",
                const { &[pin("Phone", Number), pin("Speed", Number)] },
                const {
                    &[
                        pin("Move", Position),
                        pin("Left-right", Number),
                        pin("Away-toward", Number),
                    ]
                },
                None,
            ),
            Op::PhoneTwist => w(
                "Phone twist",
                "Phone(n).Twist",
                G::Phones,
                "Turned like a key, right is up to 1 and left down to -1.",
                const { &[pin("Phone", Number)] },
                const { &[pin("Twist", Number)] },
                None,
            ),
            Op::PhoneTurn => w(
                "Phone turn",
                "Phone(n).Turn",
                G::Phones,
                "Turned right or left like turning your head: -1 to 1 for 90 degrees, and the degrees.",
                const { &[pin("Phone", Number)] },
                const { &[pin("Turn", Number), pin("Degrees", Number)] },
                None,
            ),
            Op::PhonePointer => w(
                "Phone pointer",
                "Phone(n).Pointer",
                G::Phones,
                "Where a phone points, like a Wii Remote: X and Y go 0 to 1 across and up, 0.5 is the middle.",
                const { &[pin("Phone", Number)] },
                const { &[pin("X", Number), pin("Y", Number)] },
                None,
            ),
            Op::PhoneSwingSpeed => w(
                "Phone swing speed",
                "Phone(n).SwingSpeed",
                G::Phones,
                "How fast a phone spins now, 0 to 1, and yes while it is swinging.",
                const { &[pin("Phone", Number)] },
                const { &[pin("Speed", Number), pin("Swinging", YesNo)] },
                None,
            ),
            Op::PhoneStick => w(
                "Phone stick",
                "Phone(n).Stick",
                G::Phones,
                "The left stick on a phone's screen, each -1 to 1. Move is the stick times Speed for one step.",
                const { &[pin("Phone", Number), pin("Speed", Number)] },
                const {
                    &[
                        pin("Move", Position),
                        pin("Left-right", Number),
                        pin("Up-down", Number),
                    ]
                },
                None,
            ),
            Op::PhoneButtonHeld => w(
                "Phone button held",
                "Phone(n).Held",
                G::Phones,
                "Yes while this button on a phone is held down.",
                const { &[pin("Phone", Number)] },
                const { &[pin("Held", YesNo)] },
                Some("Button"),
            ),
            Op::PhoneJoined => w(
                "Is a phone joined",
                "Phone(n).Joined",
                G::Phones,
                "Yes when there is a phone with this number.",
                const { &[pin("Phone", Number)] },
                const { &[pin("Joined", YesNo)] },
                None,
            ),
            Op::PhonesJoined => w(
                "Phones joined",
                "PhonesJoined",
                G::Phones,
                "How many phones are joined.",
                &[],
                const { &[pin("Count", Number)] },
                None,
            ),
            Op::LocalVariable => w(
                "Local variable",
                "local",
                G::Variables,
                "Makes a variable that only exists inside this chain, from this box to the end of its block, starting with this value. It is gone when the chain finishes.",
                const { &[GO, pin("Value", Same)] },
                THEN,
                Some("Variable"),
            ),
            Op::TakeFromVariable => w(
                "Take from variable",
                "-=",
                G::Variables,
                "Takes this much away from the field or local variable with this name.",
                const { &[GO, pin("By", Same)] },
                THEN,
                Some("Variable"),
            ),
            Op::CountUp => w(
                "Count up",
                "++",
                G::Variables,
                "Adds 1 to the int, float or double variable with this name.",
                const { &[GO] },
                THEN,
                Some("Variable"),
            ),
            Op::CountDown => w(
                "Count down",
                "--",
                G::Variables,
                "Takes 1 from the int, float or double variable with this name.",
                const { &[GO] },
                THEN,
                Some("Variable"),
            ),
            Op::Int => w(
                "int",
                "int",
                G::Values,
                "An int you type in: a whole number, like 3 or -2.",
                &[],
                const { &[pin("Value", Int)] },
                None,
            ),
            Op::Double => w(
                "double",
                "double",
                G::Values,
                "A double you type in: a decimal with about twice the digits of a float.",
                &[],
                const { &[pin("Value", Double)] },
                None,
            ),
            Op::Char => w(
                "char",
                "char",
                G::Values,
                "A char you type in: one letter or symbol, like 'A'.",
                &[],
                const { &[pin("Value", Char)] },
                None,
            ),
            Op::Nobody => w(
                "Nobody",
                "null",
                G::Values,
                "No thing at all: null in C#.",
                &[],
                const { &[pin("Thing", Thing)] },
                None,
            ),
            Op::PositionParts => w(
                "X, Y and Z of",
                ".X .Y .Z",
                G::Values,
                "The three parts of a position, each a float.",
                const { &[pin("Position", Position)] },
                const { &[pin("X", Number), pin("Y", Number), pin("Z", Number)] },
                None,
            ),
            Op::Remainder => w(
                "Remainder",
                "%",
                G::Math,
                "What is left over after dividing A by B: 7 % 3 is 1. An int remainder of 0 stops play, as in C#.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Rest", Same)] },
                None,
            ),
            Op::Negate => w(
                "Negative",
                "-",
                G::Math,
                "Minus A: 3 gives -3, -3 gives 3.",
                const { &[pin("A", Same)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::Scale => w(
                "Scale a position",
                "*",
                G::Math,
                "Multiplies a position's X, Y and Z by a float: a direction times a speed.",
                const { &[pin("Position", Position), pin("By", Number)] },
                const { &[pin("Result", Position)] },
                None,
            ),
            Op::IsNotEqual => w(
                "Is not the same as",
                "!=",
                G::Compare,
                "true when A and B are different, for any type.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", YesNo)] },
                None,
            ),
            Op::AtLeast => w(
                "Is at least",
                ">=",
                G::Compare,
                "true when A is more than B or the same.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", YesNo)] },
                None,
            ),
            Op::AtMost => w(
                "Is at most",
                "<=",
                G::Compare,
                "true when A is less than B or the same.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", YesNo)] },
                None,
            ),
            Op::PickOne => w(
                "Pick one",
                "?:",
                G::Compare,
                "Gives A when If is true and B when it is false: C#'s ?: operator.",
                const { &[pin("If", YesNo), pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::Join => w(
                "Join text",
                "+",
                G::Text,
                "Puts B after A as text: \"Ring \" and 3 give \"Ring 3\". B can be any type.",
                const { &[pin("A", Text), pin("B", Same)] },
                const { &[pin("Text", Text)] },
                None,
            ),
            Op::ToInt => w(
                "Round down to int",
                "(int)",
                G::Convert,
                "Turns a float or double into an int by dropping what is after the point: 2.9 gives 2, -2.9 gives -2.",
                const { &[pin("Value", Same)] },
                const { &[pin("Value", Int)] },
                None,
            ),
            Op::ToFloat => w(
                "To float",
                "(float)",
                G::Convert,
                "Turns an int or a double into a float. A double loses digits.",
                const { &[pin("Value", Same)] },
                const { &[pin("Value", Number)] },
                None,
            ),
            Op::ToDouble => w(
                "To double",
                "(double)",
                G::Convert,
                "Turns an int or a float into a double.",
                const { &[pin("Value", Same)] },
                const { &[pin("Value", Double)] },
                None,
            ),
            Op::ToText => w(
                "To text",
                "ToString()",
                G::Convert,
                "Writes any value as text: 2.5 gives \"2.5\", true gives \"True\".",
                const { &[pin("Value", Same)] },
                const { &[pin("Text", Text)] },
                None,
            ),
            Op::ReadInt => w(
                "Read an int from text",
                "int.Parse",
                G::Convert,
                "Reads a whole number written as text: \"42\" gives 42. Text that isn't one stops play, as C# does.",
                const { &[pin("Text", Text)] },
                const { &[pin("Value", Int)] },
                None,
            ),
            Op::ReadFloat => w(
                "Read a float from text",
                "float.Parse",
                G::Convert,
                "Reads a number written as text: \"2.5\" gives 2.5. Text that isn't one stops play, as C# does.",
                const { &[pin("Text", Text)] },
                const { &[pin("Value", Number)] },
                None,
            ),
            Op::While => w(
                "While",
                "while",
                G::Flow,
                "Runs Each time again and again while the bool is true, checking it before each turn, then goes on along Then.",
                const { &[GO, pin("While", YesNo)] },
                const { &[flow("Each time"), flow("Then")] },
                None,
            ),
            Op::ForEach => w(
                "For each",
                "foreach",
                G::Flow,
                "Runs Each item once for every item of a list or array, in order, with the item in Item, then goes on along Then. Changing the list while it goes through stops play, as in C#.",
                const { &[GO, pin("List or array", Same)] },
                const { &[flow("Each item"), flow("Then"), pin("Item", Item)] },
                None,
            ),
            Op::Break => w(
                "Break",
                "break",
                G::Flow,
                "Leaves the Repeat, While or For each it is in at once, and goes on along that loop's Then.",
                const { &[GO] },
                &[],
                None,
            ),
            Op::Continue => w(
                "Continue",
                "continue",
                G::Flow,
                "Skips the rest of this turn of the Repeat, While or For each it is in, and starts the next turn.",
                const { &[GO] },
                &[],
                None,
            ),
            Op::NewList => w(
                "New list",
                "new List",
                G::Lists,
                "Makes a new, empty list of the type picked in the Inspector, such as List<int>.",
                &[],
                const { &[pin("List", Same)] },
                None,
            ),
            Op::ListAdd => w(
                "Add to list",
                ".Add",
                G::Lists,
                "Puts the item on the end of the list.",
                const { &[GO, pin("List", Same), pin("Item", Item)] },
                THEN,
                None,
            ),
            Op::ListInsert => w(
                "Insert into list",
                ".Insert",
                G::Lists,
                "Puts the item in the list at this number, moving the later items up one. 0 is the start.",
                const { &[GO, pin("List", Same), pin("At", Int), pin("Item", Item)] },
                THEN,
                None,
            ),
            Op::ListRemove => w(
                "Remove from list",
                ".Remove",
                G::Lists,
                "Takes the first item that is the same as this one out of the list. Nothing happens if there is none.",
                const { &[GO, pin("List", Same), pin("Item", Item)] },
                THEN,
                None,
            ),
            Op::ListRemoveAt => w(
                "Remove at",
                ".RemoveAt",
                G::Lists,
                "Takes out the item at this number, moving the later items down one. A number past the end stops play, as in C#.",
                const { &[GO, pin("List", Same), pin("At", Int)] },
                THEN,
                None,
            ),
            Op::ListClear => w(
                "Clear list",
                ".Clear",
                G::Lists,
                "Takes every item out of the list.",
                const { &[GO, pin("List", Same)] },
                THEN,
                None,
            ),
            Op::ListCount => w(
                "Count of list",
                ".Count",
                G::Lists,
                "How many items the list has now.",
                const { &[pin("List", Same)] },
                const { &[pin("Count", Int)] },
                None,
            ),
            Op::ListContains => w(
                "List contains",
                ".Contains",
                G::Lists,
                "true when the list has an item that is the same as this one.",
                const { &[pin("List", Same), pin("Item", Item)] },
                const { &[pin("Result", YesNo)] },
                None,
            ),
            Op::ListIndexOf => w(
                "Number of item",
                ".IndexOf",
                G::Lists,
                "The number of the first item that is the same as this one, counting from 0, or -1 if the list hasn't got it.",
                const { &[pin("List", Same), pin("Item", Item)] },
                const { &[pin("Number", Int)] },
                None,
            ),
            Op::GetItem => w(
                "Get item",
                "[i]",
                G::Lists,
                "The item at this number in a list or an array, counting from 0. A number past the end stops play, as in C#.",
                const { &[pin("List or array", Same), pin("At", Int)] },
                const { &[pin("Item", Item)] },
                None,
            ),
            Op::SetItem => w(
                "Set item",
                "[i] =",
                G::Lists,
                "Puts this item in the slot at this number of a list or an array, counting from 0. A number past the end stops play, as in C#.",
                const {
                    &[
                        GO,
                        pin("List or array", Same),
                        pin("At", Int),
                        pin("Item", Item),
                    ]
                },
                THEN,
                None,
            ),
            Op::NewArray => w(
                "New array",
                "new T[]",
                G::Arrays,
                "Makes an array with this many slots, each starting at its type's default (0, false, empty text or null). Pick the type in the Inspector.",
                const { &[pin("Length", Int)] },
                const { &[pin("Array", Same)] },
                None,
            ),
            Op::ArrayLength => w(
                "Length of array",
                ".Length",
                G::Arrays,
                "How many slots the array has. It never changes.",
                const { &[pin("Array", Same)] },
                const { &[pin("Length", Int)] },
                None,
            ),
            Op::DebugLog => w(
                "Write to the log",
                "Debug.Log",
                G::Actions,
                "Writes this value to the log while playing, as Unity's Debug.Log writes to the Console. Any type works. The newest line shows in the strip above the view.",
                const { &[GO, pin("Message", Same)] },
                THEN,
                None,
            ),
            Op::MakeVector2 => w(
                "Vector2",
                "new Vector2",
                G::Values,
                "A 2D value from x and y: a point on the screen, a stick direction or a size.",
                const { &[pin("X", Number), pin("Y", Number)] },
                const { &[pin("Vector2", Vector2)] },
                None,
            ),
            Op::Vector2Parts => w(
                "x and y of",
                ".x .y",
                G::Values,
                "The two parts of a Vector2, each a float.",
                const { &[pin("Vector2", Vector2)] },
                const { &[pin("X", Number), pin("Y", Number)] },
                None,
            ),
            Op::MakeColor => w(
                "Color",
                "new Color",
                G::Values,
                "A colour from red (R), green (G) and blue (B), and alpha (A), how solid it is: each from 0 to 1, as in Unity.",
                const {
                    &[
                        pin("R", Number),
                        pin("G", Number),
                        pin("B", Number),
                        pin("A", Number),
                    ]
                },
                const { &[pin("Color", Color)] },
                None,
            ),
            Op::ColorParts => w(
                "r, g, b and a of",
                ".r .g .b .a",
                G::Values,
                "The four parts of a Color, each a float from 0 to 1.",
                const { &[pin("Color", Color)] },
                const {
                    &[
                        pin("R", Number),
                        pin("G", Number),
                        pin("B", Number),
                        pin("A", Number),
                    ]
                },
                None,
            ),
            Op::VectorLength => w(
                "Length of",
                "magnitude",
                G::Math,
                "How long a Position or Vector2 is: its distance from zero. C# writes it .Length for a Position and .magnitude for a Vector2.",
                const { &[pin("Vector", Same)] },
                const { &[pin("Length", Number)] },
                None,
            ),
            Op::Normalize => w(
                "Direction of",
                "normalized",
                G::Math,
                "The same direction with a length of 1, or zero for a zero vector, as Unity's normalized gives.",
                const { &[pin("Vector", Same)] },
                const { &[pin("Direction", Same)] },
                None,
            ),
            Op::Dot => w(
                "Dot",
                "Dot",
                G::Math,
                "Multiplies two vectors part by part and adds them up. For two directions of length 1: 1 if they point the same way, 0 at right angles, -1 if opposite.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Cross => w(
                "Cross",
                "Position.Cross",
                G::Math,
                "A direction at right angles to both positions, as Unity's Vector3.Cross gives.",
                const { &[pin("A", Position), pin("B", Position)] },
                const { &[pin("Result", Position)] },
                None,
            ),
            Op::Abs => w(
                "Abs",
                "Mathf.Abs",
                G::Mathf,
                "A without its minus sign: -3 gives 3. Works on int and float.",
                const { &[pin("A", Same)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::Min => w(
                "Min",
                "Mathf.Min",
                G::Mathf,
                "The smaller of A and B. Works on int and float.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::Max => w(
                "Max",
                "Mathf.Max",
                G::Mathf,
                "The bigger of A and B. Works on int and float.",
                const { &[pin("A", Same), pin("B", Same)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::Clamp => w(
                "Clamp",
                "Mathf.Clamp",
                G::Mathf,
                "Value kept between Min and Max: below Min gives Min, above Max gives Max. Works on int and float.",
                const { &[pin("Value", Same), pin("Min", Same), pin("Max", Same)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::Round => w(
                "Round",
                "Mathf.Round",
                G::Mathf,
                "The nearest whole number, as a float. A half goes to the even one, as in Unity: 2.5 gives 2, 3.5 gives 4.",
                const { &[pin("Value", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Floor => w(
                "Floor",
                "Mathf.Floor",
                G::Mathf,
                "The whole number at or below, as a float: 2.7 gives 2, -2.1 gives -3.",
                const { &[pin("Value", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Ceil => w(
                "Ceil",
                "Mathf.Ceil",
                G::Mathf,
                "The whole number at or above, as a float: 2.1 gives 3, -2.7 gives -2.",
                const { &[pin("Value", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::RoundToInt => w(
                "Round to int",
                "Mathf.RoundToInt",
                G::Mathf,
                "The nearest whole number, as an int. A half goes to the even one, as in Unity.",
                const { &[pin("Value", Number)] },
                const { &[pin("Result", Int)] },
                None,
            ),
            Op::FloorToInt => w(
                "Floor to int",
                "Mathf.FloorToInt",
                G::Mathf,
                "The whole number at or below, as an int: 2.7 gives 2, -2.1 gives -3.",
                const { &[pin("Value", Number)] },
                const { &[pin("Result", Int)] },
                None,
            ),
            Op::Sqrt => w(
                "Square root",
                "Mathf.Sqrt",
                G::Mathf,
                "The number that times itself gives this one: 9 gives 3. A negative number gives NaN, as in Unity.",
                const { &[pin("Value", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Pow => w(
                "Power",
                "Mathf.Pow",
                G::Mathf,
                "Base multiplied by itself Power times: 2 to the power 3 is 8.",
                const { &[pin("Base", Number), pin("Power", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Sin => w(
                "Sin",
                "Mathf.Sin",
                G::Mathf,
                "The sine of an angle in radians: a smooth wave from -1 to 1 and back.",
                const { &[pin("Radians", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Cos => w(
                "Cos",
                "Mathf.Cos",
                G::Mathf,
                "The cosine of an angle in radians: the same wave as Sin, a quarter turn ahead.",
                const { &[pin("Radians", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Lerp => w(
                "Lerp",
                "Lerp",
                G::Mathf,
                "The value part way from A to B: T of 0 gives A, 1 gives B, 0.5 halfway. T is kept between 0 and 1. Works on float, Position, Vector2 and Color.",
                const { &[pin("A", Same), pin("B", Same), pin("T", Number)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::MoveTowards => w(
                "Move towards",
                "MoveTowards",
                G::Mathf,
                "From moved towards To by at most Most, never past it. Works on float, Position and Vector2.",
                const { &[pin("From", Same), pin("To", Same), pin("Most", Number)] },
                const { &[pin("Result", Same)] },
                None,
            ),
            Op::Pi => w(
                "PI",
                "Mathf.PI",
                G::Mathf,
                "The number pi, about 3.14159: half a turn in radians.",
                &[],
                const { &[pin("Value", Number)] },
                None,
            ),
            Op::TextLength => w(
                "Length of text",
                ".Length",
                G::Text,
                "How many letters, spaces and symbols the text has.",
                const { &[pin("Text", Text)] },
                const { &[pin("Length", Int)] },
                None,
            ),
            Op::ToUpper => w(
                "Upper case",
                ".ToUpper()",
                G::Text,
                "The text in capitals: \"Hi\" gives \"HI\".",
                const { &[pin("Text", Text)] },
                const { &[pin("Result", Text)] },
                None,
            ),
            Op::ToLower => w(
                "Lower case",
                ".ToLower()",
                G::Text,
                "The text in small letters: \"Hi\" gives \"hi\".",
                const { &[pin("Text", Text)] },
                const { &[pin("Result", Text)] },
                None,
            ),
            Op::TextContains => w(
                "Text contains",
                ".Contains",
                G::Text,
                "true when the text has Part in it, with the same capitals.",
                const { &[pin("Text", Text), pin("Part", Text)] },
                const { &[pin("Result", YesNo)] },
                None,
            ),
            Op::Replace => w(
                "Replace in text",
                ".Replace",
                G::Text,
                "The text with every Find changed to With.",
                const { &[pin("Text", Text), pin("Find", Text), pin("With", Text)] },
                const { &[pin("Result", Text)] },
                None,
            ),
            Op::Substring => w(
                "Part of text",
                ".Substring",
                G::Text,
                "Length letters of the text from Start, where 0 is the first letter. Going past the end stops play, as in C#.",
                const { &[pin("Text", Text), pin("Start", Int), pin("Length", Int)] },
                const { &[pin("Result", Text)] },
                None,
            ),
            Op::TextWithValues => w(
                "Text with values",
                "$\"...\"",
                G::Text,
                "Text with variables' values written into it: type {score} to put score's value there, as C#'s $\"...\" does.",
                &[],
                const { &[pin("Text", Text)] },
                Some("Text"),
            ),
            Op::ListSort => w(
                "Sort list",
                ".Sort",
                G::Lists,
                "Puts the list's items in order: smallest first for numbers, A to Z for text, false before true.",
                const { &[GO, pin("List", Same)] },
                THEN,
                None,
            ),
            Op::ListReverse => w(
                "Reverse list",
                ".Reverse",
                G::Lists,
                "Turns the list back to front: the last item becomes the first.",
                const { &[GO, pin("List", Same)] },
                THEN,
                None,
            ),
            Op::Method => w(
                "Method",
                "void Name()",
                G::Methods,
                "Starts one of your own methods: a chain that runs when a Call box calls it. Its parameters come out as pins. Set its name, parameters and what it gives back under Methods in the Inspector.",
                &[],
                THEN,
                Some("Method"),
            ),
            Op::Call => w(
                "Call",
                "Name()",
                G::Methods,
                "Runs one of your methods with these values, then goes on along Then. Result is the value the method gives back.",
                const { &[GO] },
                THEN,
                Some("Method"),
            ),
            Op::Return => w(
                "Return",
                "return",
                G::Methods,
                "Ends the method here and gives Value back to the Call that ran it. In a method that gives nothing back (void), or a When chain, it just ends the chain.",
                const { &[GO] },
                &[],
                Some("Method"),
            ),
            Op::Switch => w(
                "Switch",
                "switch",
                G::Flow,
                "Goes along the case that matches Value, or default if none does: one way out for each case. Works on int, string, char and your enums.",
                const { &[GO, pin("Value", Same)] },
                &[],
                None,
            ),
            Op::EnumValue => w(
                "Enum value",
                "Weapon.Bow",
                G::Types,
                "One value of one of your enums, like Weapon.Bow. Pick the enum and the value in the Inspector.",
                &[],
                const { &[pin("Value", Same)] },
                None,
            ),
            Op::NewStruct => w(
                "New struct",
                "new",
                G::Types,
                "Makes one of your structs from a value for each of its fields. Pick the struct in the Inspector.",
                &[],
                const { &[pin("Struct", Same)] },
                None,
            ),
            Op::StructFields => w(
                "Fields of",
                ".field",
                G::Types,
                "Each field of one of your structs, on a pin of its own.",
                const { &[pin("Struct", Same)] },
                &[],
                None,
            ),
            Op::SetStructField => w(
                "Set field",
                "x.field =",
                G::Types,
                "Sets one field of a struct kept in a variable, like boss.health = 40. Pick the field in the Inspector.",
                const { &[GO] },
                THEN,
                Some("Variable"),
            ),
            Op::SetRotation => w(
                "Set rotation",
                "SetRotation",
                G::Things,
                "Turns the thing to point this way at once. An empty Thing is the thing these rules are on.",
                const { &[GO, pin("Thing", Thing), pin("To", Rotation)] },
                THEN,
                None,
            ),
            Op::Turn => w(
                "Turn",
                "Turn",
                G::Things,
                "Turns the thing by these angles in degrees, around its own X, Y and Z, from the way it points now. From Every step, multiply by Seconds for a steady spin.",
                const {
                    &[
                        GO,
                        pin("Thing", Thing),
                        pin("X", Number),
                        pin("Y", Number),
                        pin("Z", Number),
                    ]
                },
                THEN,
                None,
            ),
            Op::LookAt => w(
                "Look at",
                "LookAt",
                G::Things,
                "Turns the thing so its front points at the position, staying upright.",
                const { &[GO, pin("Thing", Thing), pin("Target", Position)] },
                THEN,
                None,
            ),
            Op::SetSize => w(
                "Set size",
                "SetSize",
                G::Things,
                "Makes the thing this many times the size of its model, in every direction. 1 is as made; 2 is twice as big.",
                const { &[GO, pin("Thing", Thing), pin("Size", Number)] },
                THEN,
                None,
            ),
            Op::RotationOf => w(
                "Rotation of",
                "RotationOf",
                G::Things,
                "Which way a thing points now.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Rotation", Rotation)] },
                None,
            ),
            Op::Directions => w(
                "Forward, right and up of",
                "ForwardOf RightOf UpOf",
                G::Things,
                "The directions a thing's front, right side and top point in now, each 1 metre long.",
                const { &[pin("Thing", Thing)] },
                const {
                    &[
                        pin("Forward", Position),
                        pin("Right", Position),
                        pin("Up", Position),
                    ]
                },
                None,
            ),
            Op::SizeOf => w(
                "Size of",
                "SizeOf",
                G::Things,
                "How many times the size of its model a thing is now.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Size", Number)] },
                None,
            ),
            Op::NameOf => w(
                "Name of",
                "NameOf",
                G::Things,
                "A thing's name, like Coin 12, or the player.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Name", Text)] },
                None,
            ),
            Op::EveryCopyOf => w(
                "Every copy of",
                "FindAll",
                G::Things,
                "A list of every thing in the game that is a copy of the Library object or model with this name, in the order they were placed.",
                &[],
                const { &[pin("Things", List(Elem::Thing))] },
                Some("Object"),
            ),
            Op::FindByName => w(
                "Find by name",
                "Find",
                G::Things,
                "The thing with this name, like Coin 12, or else the first copy of the object with this name. null when there is none.",
                &[],
                const { &[pin("Thing", Thing)] },
                Some("Name"),
            ),
            Op::MakeRotation => w(
                "Rotation from angles",
                "Rotation.Euler",
                G::Things,
                "A rotation from angles in degrees around X, Y and Z, like Unity's Quaternion.Euler.",
                const { &[pin("X", Number), pin("Y", Number), pin("Z", Number)] },
                const { &[pin("Rotation", Rotation)] },
                None,
            ),
            Op::RotationAngles => w(
                "Angles of",
                ".EulerAngles",
                G::Things,
                "A rotation as angles in degrees around X, Y and Z, each from 0 to 360, like Unity's eulerAngles.",
                const { &[pin("Rotation", Rotation)] },
                const { &[pin("Angles", Position)] },
                None,
            ),
            Op::TurnPosition => w(
                "Turn a position",
                "rotation * position",
                G::Things,
                "A position or direction turned by a rotation, like Unity's rotation * vector.",
                const { &[pin("Rotation", Rotation), pin("Position", Position)] },
                const { &[pin("Result", Position)] },
                None,
            ),
            Op::CombineRotations => w(
                "Combine rotations",
                "a * b",
                G::Things,
                "Turns by A, then by B around A's new axes, like Unity's a * b.",
                const { &[pin("A", Rotation), pin("B", Rotation)] },
                const { &[pin("Rotation", Rotation)] },
                None,
            ),
            Op::LookRotation => w(
                "Rotation facing",
                "Rotation.LookRotation",
                G::Things,
                "The rotation whose front points along this direction, staying upright, like Unity's Quaternion.LookRotation.",
                const { &[pin("Direction", Position)] },
                const { &[pin("Rotation", Rotation)] },
                None,
            ),
            Op::MakeCopy => w(
                "Make a copy",
                "Instantiate",
                G::Things,
                "Makes a copy of the thing at this position and rotation, then goes on along Then. Copy is the new thing: it has the thing's size, physics and rules, and its fields as they are now. Things attached to it are copied too. An empty Thing copies the thing these rules are on.",
                const {
                    &[
                        GO,
                        pin("Thing", Thing),
                        pin("Position", Position),
                        pin("Rotation", Rotation),
                    ]
                },
                const { &[flow("Then"), pin("Copy", Thing)] },
                None,
            ),
            Op::AttachTo => w(
                "Attach to",
                "AttachTo",
                G::Things,
                "Attaches the thing to Parent, keeping where it is now. From then on it goes where Parent goes and turns as it turns, and physics doesn't push it. Parent can be the player.",
                const { &[GO, pin("Thing", Thing), pin("Parent", Thing)] },
                THEN,
                None,
            ),
            Op::Detach => w(
                "Let go",
                "Detach",
                G::Things,
                "Takes the thing off what it is attached to. It stays where it is, and physics moves it again.",
                const { &[GO, pin("Thing", Thing)] },
                THEN,
                None,
            ),
            Op::FieldOf => w(
                "Field of",
                "thing.Get<Class>().field",
                G::Variables,
                "Reads a public field of another behaviour on a thing: an enemy's health, a door's locked. Pick the behaviour and the field in the Inspector. A shared (static) field needs no thing.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Value", Same)] },
                None,
            ),
            Op::SetFieldOf => w(
                "Set field of",
                "thing.Get<Class>().field =",
                G::Variables,
                "Sets a public field of another behaviour on a thing, then goes on along Then: take 10 from an enemy's health. Pick the behaviour and the field in the Inspector.",
                const { &[GO, pin("Thing", Thing), pin("Value", Same)] },
                THEN,
                None,
            ),
            Op::SendMessageTo => w(
                "Send message to",
                "thing.SendMessage",
                G::Actions,
                "Sends a message with this name and a number to one thing's behaviours only. Their When a message arrives boxes start on the next step, with the number in Value.",
                const { &[GO, pin("Thing", Thing), pin("Value", Number)] },
                THEN,
                Some("Message"),
            ),
            Op::CallOn => w(
                "Call on",
                "thing.Get<Class>().Method()",
                G::Methods,
                "Runs a public method of another behaviour on a thing, on that thing's own fields, then goes on along Then. Result is what the method gives back. Pick the behaviour and the method in the Inspector.",
                const { &[GO, pin("Thing", Thing)] },
                THEN,
                None,
            ),
            Op::IsKeyHeld => w(
                "Is key held",
                "Input.GetKey",
                G::Input,
                "True while this key is held down. Mouse0, Mouse1 and Mouse2 are the mouse buttons, as Unity's KeyCode.Mouse0.",
                &[],
                const { &[pin("Held", YesNo)] },
                Some("Key"),
            ),
            Op::KeyWentDown => w(
                "Key went down",
                "Input.GetKeyDown",
                G::Input,
                "True on the one step this key went down. Use it in Every step; When a key is pressed starts a chain instead.",
                &[],
                const { &[pin("Down", YesNo)] },
                Some("Key"),
            ),
            Op::KeyWentUp => w(
                "Key came up",
                "Input.GetKeyUp",
                G::Input,
                "True on the one step this key came back up.",
                &[],
                const { &[pin("Up", YesNo)] },
                Some("Key"),
            ),
            Op::IsMouseButtonHeld => w(
                "Is mouse button held",
                "Input.GetMouseButton",
                G::Input,
                "True while this mouse button is held: 0 is left, 1 is right, 2 is the middle, as in Unity.",
                const { &[pin("Button", Int)] },
                const { &[pin("Held", YesNo)] },
                None,
            ),
            Op::MousePosition => w(
                "Mouse position",
                "Input.mousePosition",
                G::Input,
                "Where the pointer is over the game view, in pixels from its bottom left corner, as Unity's. It stays put while the mouse looks around.",
                &[],
                const { &[pin("Position", Vector2)] },
                None,
            ),
            Op::MouseMovement => w(
                "Mouse movement",
                "Input.mousePositionDelta",
                G::Input,
                "How far the mouse moved this step, in pixels, up and right positive, even while it looks around.",
                &[],
                const { &[pin("Moved", Vector2)] },
                None,
            ),
            Op::MouseWheel => w(
                "Mouse wheel",
                "Input.mouseScrollDelta.y",
                G::Input,
                "How many notches the mouse wheel turned this step, away from you positive.",
                &[],
                const { &[pin("Notches", Number)] },
                None,
            ),
            Op::Axis => w(
                "Axis",
                "Input.GetAxis",
                G::Input,
                "One of Unity's axes, from -1 to 1: Horizontal (A and D, Left and Right) and Vertical (W and S, Up and Down) ease in and out over a third of a second; Mouse X, Mouse Y and Mouse ScrollWheel follow the mouse.",
                &[],
                const { &[pin("Value", Number)] },
                Some("Axis"),
            ),
            Op::AxisRaw => w(
                "Axis (raw)",
                "Input.GetAxisRaw",
                G::Input,
                "The same axis with no easing: Horizontal and Vertical are -1, 0 or 1 at once.",
                &[],
                const { &[pin("Value", Number)] },
                Some("Axis"),
            ),
            Op::MoveInput => w(
                "Move input",
                "Vector2.ClampMagnitude(new Vector2(Input.GetAxisRaw(\"Horizontal\"), Input.GetAxisRaw(\"Vertical\")), 1f)",
                G::Input,
                "WASD, the arrow keys or a gamepad's left stick as one direction: x is right, y is forward, no longer than 1 so diagonals aren't faster. A stick pushed halfway gives half.",
                &[],
                const { &[pin("Move", Vector2)] },
                None,
            ),
            Op::IsInputButtonHeld => w(
                "Is input button held",
                "Input.GetButton",
                G::Input,
                "True while any key of one of Unity's input buttons is held: Jump (Space), Fire1 (left mouse or Control), Fire2 (right mouse or Alt), Fire3 (middle mouse or Shift), Submit (Enter or Space) and Cancel (Escape).",
                &[],
                const { &[pin("Held", YesNo)] },
                Some("Input button"),
            ),
            Op::InputButtonWentDown => w(
                "Input button went down",
                "Input.GetButtonDown",
                G::Input,
                "True on the one step one of the input button's keys went down.",
                &[],
                const { &[pin("Down", YesNo)] },
                Some("Input button"),
            ),
            Op::InputButtonWentUp => w(
                "Input button came up",
                "Input.GetButtonUp",
                G::Input,
                "True on the one step the input button was let go, with none of its keys still held.",
                &[],
                const { &[pin("Up", YesNo)] },
                Some("Input button"),
            ),
            Op::VelocityOf => w(
                "Velocity of",
                "thing.Rigidbody.linearVelocity",
                G::Physics,
                "How fast and which way a thing moves, in metres a second, as Unity's Rigidbody.linearVelocity. Zero for a thing that stays still; the walking player's too.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Velocity", Position)] },
                None,
            ),
            Op::SetVelocity => w(
                "Set velocity",
                "thing.Rigidbody.linearVelocity =",
                G::Physics,
                "Sets how fast and which way a thing pushed by physics moves, in metres a second, then goes on along Then. Physics carries on from there: gravity, bumps and grip.",
                const { &[GO, pin("Thing", Thing), pin("Velocity", Position)] },
                THEN,
                None,
            ),
            Op::AddForce => w(
                "Add force",
                "thing.Rigidbody.AddForce",
                G::Physics,
                "Pushes a thing pushed by physics, as Unity's AddForce. Pick the Mode: Force and Acceleration act over one step, like an engine; Impulse and VelocityChange act at once, like a hit or a jump pad. Force and Impulse move heavy things less.",
                const { &[GO, pin("Thing", Thing), pin("Force", Position)] },
                THEN,
                Some("Mode"),
            ),
            Op::SpinOf => w(
                "Spin of",
                "thing.Rigidbody.angularVelocity",
                G::Physics,
                "How fast a thing turns, in radians a second about X, Y and Z, as Unity's Rigidbody.angularVelocity.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Spin", Position)] },
                None,
            ),
            Op::SetSpin => w(
                "Set spin",
                "thing.Rigidbody.angularVelocity =",
                G::Physics,
                "Sets how fast a thing pushed by physics turns, in radians a second about X, Y and Z, then goes on along Then.",
                const { &[GO, pin("Thing", Thing), pin("Spin", Position)] },
                THEN,
                None,
            ),
            Op::UseGravity => w(
                "Use gravity",
                "thing.Rigidbody.useGravity =",
                G::Physics,
                "Turns gravity on or off for a thing pushed by physics, as Unity's useGravity: off, it floats and keeps moving the way it was going.",
                const { &[GO, pin("Thing", Thing), pin("On", YesNo)] },
                THEN,
                None,
            ),
            Op::MassOf => w(
                "Mass of",
                "thing.Rigidbody.mass",
                G::Physics,
                "A thing's weight in kg, from its Physics settings, as Unity's Rigidbody.mass.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Mass", Number)] },
                None,
            ),
            Op::CastRay => w(
                "Ray",
                "Physics.Raycast",
                G::Physics,
                "Looks along a line from a point and finds the first solid thing, the player or the ground it hits, as Unity's Physics.Raycast, then goes on along Then. Hit is false when nothing is within Length. Things the line starts inside and trigger zones are passed through. Layers, from a Layer mask box, limits it to those layers; its starting -5 is Unity's DefaultRaycastLayers, every layer but Ignore Raycast.",
                const {
                    &[
                        GO,
                        pin("From", Position),
                        pin("Direction", Position),
                        pin("Length", Number),
                        pin("Layers", Int),
                    ]
                },
                const {
                    &[
                        flow("Then"),
                        pin("Hit", YesNo),
                        pin("Thing", Thing),
                        pin("Point", Position),
                        pin("Normal", Position),
                        pin("Distance", Number),
                    ]
                },
                None,
            ),
            Op::ThingsNear => w(
                "Things near",
                "Physics.OverlapSphere",
                G::Physics,
                "Every thing reaching into a ball around a point, nearest first, as Unity's Physics.OverlapSphere: solid things, trigger zones and the player. The ground isn't a thing. Layers, from a Layer mask box, limits it to those layers; its starting -1 is every layer.",
                const {
                    &[
                        pin("Centre", Position),
                        pin("Radius", Number),
                        pin("Layers", Int),
                    ]
                },
                const { &[pin("Things", List(Elem::Thing))] },
                None,
            ),
            Op::LayerOf => w(
                "Layer of",
                "thing.layer",
                G::Physics,
                "Which layer a thing is on, 0 to 31, as Unity's gameObject.layer. The player is on Default (0).",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Layer", Int)] },
                None,
            ),
            Op::SetLayer => w(
                "Set layer",
                "thing.layer =",
                G::Physics,
                "Moves a thing to another layer, 0 to 31, then goes on along Then. What it touches and which rays see it follow at once.",
                const { &[GO, pin("Thing", Thing), pin("Layer", Int)] },
                THEN,
                None,
            ),
            Op::LayerNamed => w(
                "Layer",
                "LayerMask.NameToLayer",
                G::Physics,
                "The number of the layer with this name, as Unity's LayerMask.NameToLayer: -1 when there is none. Name layers under Layers in the Logic list.",
                &[],
                const { &[pin("Layer", Int)] },
                Some("Layer"),
            ),
            Op::LayerMask => w(
                "Layer mask",
                "LayerMask.GetMask",
                G::Physics,
                "Some layers together, for Ray and Things near, as Unity's LayerMask.GetMask(\"Ground\", \"Enemy\"). Type the layers' names with commas between them.",
                &[],
                const { &[pin("Layers", Int)] },
                Some("Layers"),
            ),
            Op::IgnoreLayers => w(
                "Layers pass through",
                "Physics.IgnoreLayerCollision",
                G::Physics,
                "Makes things on two layers pass through each other (Pass through yes) or bump again (no) while playing, as Unity's Physics.IgnoreLayerCollision, then goes on along Then.",
                const {
                    &[
                        GO,
                        pin("Layer A", Int),
                        pin("Layer B", Int),
                        pin("Pass through", YesNo),
                    ]
                },
                THEN,
                None,
            ),
            Op::SaveInt => w(
                "Save int",
                "PlayerPrefs.SetInt",
                G::Saving,
                "Keeps a whole number under Key, even after the game closes, as Unity's PlayerPrefs.SetInt, then goes on along Then. Saving under a key again replaces what was there.",
                const { &[GO, pin("Key", Text), pin("Value", Int)] },
                THEN,
                None,
            ),
            Op::SaveFloat => w(
                "Save float",
                "PlayerPrefs.SetFloat",
                G::Saving,
                "Keeps a number with a point under Key, even after the game closes, as Unity's PlayerPrefs.SetFloat, then goes on along Then.",
                const { &[GO, pin("Key", Text), pin("Value", Number)] },
                THEN,
                None,
            ),
            Op::SaveString => w(
                "Save string",
                "PlayerPrefs.SetString",
                G::Saving,
                "Keeps text under Key, even after the game closes, as Unity's PlayerPrefs.SetString, then goes on along Then.",
                const { &[GO, pin("Key", Text), pin("Value", Text)] },
                THEN,
                None,
            ),
            Op::LoadInt => w(
                "Load int",
                "PlayerPrefs.GetInt",
                G::Saving,
                "The whole number saved under Key, as Unity's PlayerPrefs.GetInt. Gives Default when nothing is saved there, or what is saved there isn't an int.",
                const { &[pin("Key", Text), pin("Default", Int)] },
                const { &[pin("Value", Int)] },
                None,
            ),
            Op::LoadFloat => w(
                "Load float",
                "PlayerPrefs.GetFloat",
                G::Saving,
                "The float saved under Key, as Unity's PlayerPrefs.GetFloat. Gives Default when nothing is saved there, or what is saved there isn't a float.",
                const { &[pin("Key", Text), pin("Default", Number)] },
                const { &[pin("Value", Number)] },
                None,
            ),
            Op::LoadString => w(
                "Load string",
                "PlayerPrefs.GetString",
                G::Saving,
                "The text saved under Key, as Unity's PlayerPrefs.GetString. Gives Default when nothing is saved there, or what is saved there isn't a string.",
                const { &[pin("Key", Text), pin("Default", Text)] },
                const { &[pin("Value", Text)] },
                None,
            ),
            Op::HasSaved => w(
                "Has saved value",
                "PlayerPrefs.HasKey",
                G::Saving,
                "True when something is saved under Key, of any type, as Unity's PlayerPrefs.HasKey.",
                const { &[pin("Key", Text)] },
                const { &[pin("Has", YesNo)] },
                None,
            ),
            Op::DeleteSaved => w(
                "Delete saved value",
                "PlayerPrefs.DeleteKey",
                G::Saving,
                "Forgets what is saved under Key, as Unity's PlayerPrefs.DeleteKey, then goes on along Then.",
                const { &[GO, pin("Key", Text)] },
                THEN,
                None,
            ),
            Op::DeleteAllSaved => w(
                "Delete all saved values",
                "PlayerPrefs.DeleteAll",
                G::Saving,
                "Forgets every value this game saved, as Unity's PlayerPrefs.DeleteAll, then goes on along Then.",
                const { &[GO] },
                THEN,
                None,
            ),
            Op::ToJson => w(
                "To JSON",
                "JsonUtility.ToJson",
                G::Saving,
                "One of your structs written as JSON text, each field by its name, as Unity's JsonUtility.ToJson: save it with Save string to keep a whole struct.",
                const { &[pin("Struct", Same)] },
                const { &[pin("JSON", Text)] },
                None,
            ),
            Op::FromJson => w(
                "From JSON",
                "JsonUtility.FromJson",
                G::Saving,
                "Makes one of your structs from JSON text, as Unity's JsonUtility.FromJson. Fields the text leaves out keep their default; text that isn't JSON pauses play. Pick the struct in the Inspector.",
                const { &[pin("JSON", Text)] },
                const { &[pin("Struct", Same)] },
                None,
            ),
            Op::LoadScene => w(
                "Load scene",
                "SceneManager.LoadScene",
                G::Saving,
                "Goes to another level, as Unity's SceneManager.LoadScene: when this step ends, the scene file of this name beside this one plays in its place, from its start. Saved values stay; everything else starts as that scene has it. Pick the scene in the Inspector.",
                const { &[GO] },
                THEN,
                Some("Scene"),
            ),
            Op::SceneName => w(
                "Scene name",
                "SceneManager.GetActiveScene().name",
                G::Saving,
                "The name of the scene playing now, as Unity's SceneManager.GetActiveScene().name.",
                &[],
                const { &[pin("Name", Text)] },
                None,
            ),
            Op::PlaySoundLooping => w(
                "Play sound on loop",
                "PlaySoundLooping",
                G::Sound,
                "Plays the scene's sound with this name over and over until Stop sound, from where the thing is and following it, as an AudioSource with loop on. On the whole scene's rules it plays everywhere: music.",
                const { &[GO] },
                THEN,
                Some("Sound"),
            ),
            Op::StopSound => w(
                "Stop sound",
                "StopSound",
                G::Sound,
                "Stops this sound playing from this thing (or the whole scene's), as AudioSource.Stop. With no sound picked, it stops every sound from it.",
                const { &[GO] },
                THEN,
                Some("Sound"),
            ),
            Op::SetSoundVolume => w(
                "Set sound volume",
                "SetSoundVolume",
                G::Sound,
                "Changes how loud this sound is while it plays from this thing: 0 silent to 1 full, as AudioSource.volume.",
                const { &[GO, pin("Volume", Number)] },
                THEN,
                Some("Sound"),
            ),
            Op::SetSoundPitch => w(
                "Set sound pitch",
                "SetSoundPitch",
                G::Sound,
                "Plays this sound faster or slower while it plays from this thing, as AudioSource.pitch: 1 as recorded, 2 an octave higher and twice as fast, 0.5 lower and slower.",
                const { &[GO, pin("Pitch", Number)] },
                THEN,
                Some("Sound"),
            ),
            Op::IsSoundPlaying => w(
                "Is sound playing",
                "IsSoundPlaying",
                G::Sound,
                "True while this sound plays from this thing (or the whole scene's), as AudioSource.isPlaying. It is told by the speakers, so it can lag by a frame.",
                &[],
                const { &[pin("Playing", YesNo)] },
                Some("Sound"),
            ),
            Op::PlayClip => w(
                "Play clip",
                "PlayClip",
                G::Animation,
                "Plays one of the character's own clips from its start, over its walking, as Unity's Animator.Play on a layer above the base: a wave, a sword swing, a dance. A clip that doesn't loop goes back to the walking at its end; one that loops plays until Stop clip. Play animation (under The player) picks the walking itself.",
                const { &[GO] },
                THEN,
                Some("Clip"),
            ),
            Op::CrossfadeClip => w(
                "Fade into clip",
                "CrossFadeClip",
                G::Animation,
                "Like Play clip, but blends into the clip over Seconds instead of at once, as Unity's Animator.CrossFade on a layer above the base.",
                const { &[GO, pin("Seconds", Number)] },
                THEN,
                Some("Clip"),
            ),
            Op::StopClip => w(
                "Stop clip",
                "StopClip",
                G::Animation,
                "Blends the character from its clip back to its walking.",
                const { &[GO] },
                THEN,
                None,
            ),
            Op::SetClipSpeed => w(
                "Set clip speed",
                "SetClipSpeed",
                G::Animation,
                "How fast the clip playing over the walking plays: 1 as made, 2 twice as fast, 0 frozen, as Unity's AnimatorStateInfo.speed for that layer. Set animation speed (under The player) sets the walking's.",
                const { &[GO, pin("Speed", Number)] },
                THEN,
                None,
            ),
            Op::IsClipPlaying => w(
                "Is clip playing",
                "IsClipPlaying",
                G::Animation,
                "True while the character plays this clip over its walking, as checking Unity's GetCurrentAnimatorStateInfo(1).IsName.",
                &[],
                const { &[pin("Playing", YesNo)] },
                Some("Clip"),
            ),
            Op::PlayEffect => w(
                "Play effect",
                "PlayEffect",
                G::Effects,
                "Plays the scene's effect, made in Effects mode, at the thing (moved by Offset) and following it, as Unity's ParticleSystem.Play. An empty Thing is the thing these rules are on. A repeating effect plays until Stop effects.",
                const { &[GO, pin("Thing", Thing), pin("Offset", Position)] },
                THEN,
                Some("Effect"),
            ),
            Op::StopEffects => w(
                "Stop effects",
                "StopEffects",
                G::Effects,
                "Stops the effects playing on the thing, as Unity's ParticleSystem.Stop: no new particles, and those out fade as they would. An empty Thing is the thing these rules are on.",
                const { &[GO, pin("Thing", Thing)] },
                THEN,
                None,
            ),
            Op::SetColour => w(
                "Set colour",
                "SetColor",
                G::Looks,
                "Tints the thing with a colour while playing, as Unity's renderer.material.color: its own colours are multiplied by this one, so white shows it as made and red makes it red. An empty Thing is the thing these rules are on. Stop puts its colours back.",
                const { &[GO, pin("Thing", Thing), pin("Color", Color)] },
                THEN,
                None,
            ),
            Op::SetSunColour => w(
                "Set sun colour",
                "SetSunColor",
                G::Looks,
                "Changes the colour of the sunlight while playing, as Unity's RenderSettings.sun.color: an orange sunset, a cold blue night. The sky keeps its own colours. Stop gives the scene its weather's light back.",
                const { &[GO, pin("Color", Color)] },
                THEN,
                None,
            ),
            Op::SetSunBrightness => w(
                "Set sun brightness",
                "SetSunBrightness",
                G::Looks,
                "Makes the sunlight brighter or darker while playing, as Unity's RenderSettings.sun.intensity: 1 as the weather has it, 0 no sunlight, 2 twice as bright. Stop puts it back.",
                const { &[GO, pin("Brightness", Number)] },
                THEN,
                None,
            ),
            Op::WalkPlayer => w(
                "Walk the player",
                "Player.Move",
                G::Player,
                "Walks the player one step at Velocity across the ground (metres a second along the world's X and Z), as Unity's CharacterController.Move. A Jump above 0 leaves the ground at that many metres a second upwards. It climbs slopes and ledges, falls and bumps into things by itself. Moved is how fast it really went, which is less when something is in the way. While any rules walk the player, the built-in walking is off.",
                const { &[GO, pin("Velocity", Vector2), pin("Jump", Number)] },
                const { &[flow("Then"), pin("Moved", Vector2)] },
                None,
            ),
            Op::IsOnGround => w(
                "Is on the ground",
                "Player.isGrounded",
                G::Player,
                "True while the player's feet are on the ground or something solid, as Unity's CharacterController.isGrounded.",
                &[],
                const { &[pin("On ground", YesNo)] },
                None,
            ),
            Op::JumpSpeed => w(
                "Jump speed",
                "Player.jumpSpeed",
                G::Player,
                "The up speed, metres a second, that makes the player rise as high as its jump height. A bigger character jumps higher.",
                &[],
                const { &[pin("Speed", Number)] },
                None,
            ),
            Op::PlayerFacing => w(
                "Facing of the player",
                "Player.facing",
                G::Player,
                "Which way the player's body faces, in degrees around up: 0 faces along +Z and turning left adds. In third person this is the way the character looks.",
                &[],
                const { &[pin("Degrees", Number)] },
                None,
            ),
            Op::SetPlayerFacing => w(
                "Set facing",
                "Player.facing =",
                G::Player,
                "Turns the player's body to face a number of degrees around up, then goes on along Then. The camera stays where it is.",
                const { &[GO, pin("Degrees", Number)] },
                THEN,
                None,
            ),
            Op::PlayAnimation => w(
                "Play animation",
                "Animator.CrossFade",
                G::Player,
                "Fades the character into one of its animations over Fade seconds, as Unity's Animator.CrossFade: Idle, Walk, Run, Jump or Fall. Playing the one already playing changes nothing. Walk and Run keep their step when one fades into the other. While any rules play animations, the built-in choosing is off.",
                const { &[GO, pin("Animation", Text), pin("Fade", Number)] },
                THEN,
                None,
            ),
            Op::SetAnimationSpeed => w(
                "Set animation speed",
                "Animator.speed =",
                G::Player,
                "How fast the character's animation plays: 1 is normal, 2 twice as fast, as Unity's Animator.speed. Then goes on along Then.",
                const { &[GO, pin("Speed", Number)] },
                THEN,
                None,
            ),
            Op::PlayingAnimation => w(
                "Playing animation",
                "Animator.current",
                G::Player,
                "The name of the animation playing now: Idle, Walk, Run, Jump or Fall. Idle until one is played.",
                &[],
                const { &[pin("Animation", Text)] },
                None,
            ),
            Op::StrideOf => w(
                "Stride of",
                "Animator.Stride",
                G::Player,
                "How fast the character's feet cover the ground in an animation at normal speed, metres a second. Divide the player's speed by it to play the animation as fast as the feet move. 0 for an animation that stands still, like Idle.",
                const { &[pin("Animation", Text)] },
                const { &[pin("Metres a second", Number)] },
                None,
            ),
            Op::Atan2 => w(
                "Atan2",
                "Mathf.Atan2",
                G::Mathf,
                "The angle, in radians, of the point (X, Y) from the X axis, as Unity's Mathf.Atan2(y, x). Times Rad2Deg makes degrees. To face the way a velocity goes, give its x as Y and its y as X.",
                const { &[pin("Y", Number), pin("X", Number)] },
                const { &[pin("Radians", Number)] },
                None,
            ),
            Op::MoveTowardsAngle => w(
                "Move towards angle",
                "Mathf.MoveTowardsAngle",
                G::Mathf,
                "Turns an angle in degrees towards another by at most Most degrees, the short way round, as Unity's Mathf.MoveTowardsAngle. It never goes past the target.",
                const { &[pin("From", Number), pin("To", Number), pin("Most", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Rad2Deg => w(
                "Rad2Deg",
                "Mathf.Rad2Deg",
                G::Mathf,
                "Radians times this are degrees: 57.29578, as Unity's Mathf.Rad2Deg.",
                &[],
                const { &[pin("Value", Number)] },
                None,
            ),
            Op::ClampLength => w(
                "Clamp length",
                "Vector2.ClampMagnitude",
                G::Math,
                "The same Vector2, made shorter if it is longer than Most, as Unity's Vector2.ClampMagnitude. Keeps walking diagonally from being faster.",
                const { &[pin("Vector2", Vector2), pin("Most", Number)] },
                const { &[pin("Result", Vector2)] },
                None,
            ),
            Op::ParentOf => w(
                "Parent of",
                "ParentOf",
                G::Things,
                "What the thing is attached to, or nobody (null) when it isn't attached.",
                const { &[pin("Thing", Thing)] },
                const { &[pin("Parent", Thing)] },
                None,
            ),
        }
    }

    /// The box starts a chain: no Go in, a Then out.
    pub fn is_event(self) -> bool {
        let w = self.word();
        !self.takes_flow() && w.outputs.first().is_some_and(|p| p.kind == PinKind::Flow)
    }

    /// A box that holds a typed-in value (int, float, bool, string...).
    pub fn has_constant(self) -> bool {
        matches!(
            self,
            Op::Int | Op::Number | Op::Double | Op::YesNo | Op::Text | Op::Char
        )
    }

    /// A box that names a variable: it reads, sets or makes one.
    pub fn uses_variable(self) -> bool {
        matches!(
            self,
            Op::GetVariable
                | Op::SetStructField
                | Op::SetVariable
                | Op::ChangeVariable
                | Op::TakeFromVariable
                | Op::CountUp
                | Op::CountDown
                | Op::LocalVariable
        )
    }

    /// A box that changes a variable that already exists.
    pub fn changes_variable(self) -> bool {
        self.uses_variable() && !matches!(self, Op::GetVariable | Op::LocalVariable)
    }

    /// A box with pins of type [`PinKind::Same`] that follow what is
    /// linked to it, like Add: int + int is int, int + float is float.
    pub fn follows_links(self) -> bool {
        !self.uses_variable()
            && self
                .word()
                .inputs
                .iter()
                .chain(self.word().outputs)
                .any(|p| matches!(p.kind, PinKind::Same | PinKind::Item))
    }

    /// A loop: Repeat, While or For each. Break and Continue work inside one.
    pub fn is_loop(self) -> bool {
        matches!(self, Op::Repeat | Op::While | Op::ForEach)
    }

    /// A box on the Phones shelf.
    pub fn is_phone(self) -> bool {
        self.word().group == Group::Phones
    }

    /// The box takes a "Go" flow in and runs when reached.
    pub fn takes_flow(self) -> bool {
        self.word()
            .inputs
            .first()
            .is_some_and(|p| p.kind == PinKind::Flow)
    }
}
