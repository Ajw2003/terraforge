//! The one list of words: every box in the Logic graph, with the name C#
//! uses for the same thing, its pins and a plain sentence. Graph and C#
//! never drift apart because both come from here.

use serde::{Deserialize, Serialize};

/// What flows along a pin: the "go on" of a chain, or a kind of value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PinKind {
    /// Thick, with an arrow: what happens next.
    Flow,
    Number,
    YesNo,
    Text,
    Position,
    Thing,
}

impl PinKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Flow => "What happens next",
            Self::Number => "Number",
            Self::YesNo => "Yes or no",
            Self::Text => "Text",
            Self::Position => "Position",
            Self::Thing => "Thing",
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
        }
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

/// The groups in the Tool shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// Start a chain.
    Events,
    /// Do something.
    Actions,
    /// Decide, repeat and wait.
    Flow,
    /// Numbers, yes or no, text, positions and things.
    Values,
    /// Named values that last while playing.
    Variables,
    /// Phones as motion controllers, through Drop Motion.
    Phones,
}

impl Group {
    pub const ALL: [Self; 6] = [
        Self::Events,
        Self::Actions,
        Self::Flow,
        Self::Values,
        Self::Variables,
        Self::Phones,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Self::Events => "When",
            Self::Actions => "Do",
            Self::Flow => "Decide and wait",
            Self::Values => "Values",
            Self::Variables => "Variables",
            Self::Phones => "Phones",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Events => "Boxes that start a chain when something happens.",
            Self::Actions => "Boxes that make something happen.",
            Self::Flow => "Boxes that choose a way, repeat, or wait before going on.",
            Self::Values => "Boxes that give a number, a yes or no, text, a position or a thing.",
            Self::Variables => "Named numbers that last while playing, such as a score.",
            Self::Phones => {
                "Phones as motion controllers, through Drop Motion: tilt, twist, turn, pointer, swing, shake and throw."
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
    KeyPressed,
    KeyReleased,
    SomethingEnters,
    SomethingLeaves,
    SomethingTouches,
    TimerEnds,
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
    StopPlay,
    // ---- Flow ----
    If,
    Repeat,
    Wait,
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
    pub const ALL: [Op; 64] = [
        Op::PlayStarts,
        Op::EveryStep,
        Op::KeyPressed,
        Op::KeyReleased,
        Op::SomethingEnters,
        Op::SomethingLeaves,
        Op::SomethingTouches,
        Op::TimerEnds,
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
        Op::StopPlay,
        Op::If,
        Op::Repeat,
        Op::Wait,
        Op::Number,
        Op::YesNo,
        Op::Text,
        Op::MakePosition,
        Op::Me,
        Op::ThePlayer,
        Op::PositionOf,
        Op::Distance,
        Op::IsPlayer,
        Op::Add,
        Op::Subtract,
        Op::Multiply,
        Op::Divide,
        Op::IsMore,
        Op::IsLess,
        Op::IsEqual,
        Op::Not,
        Op::And,
        Op::Or,
        Op::Random,
        Op::SecondsPlayed,
        Op::GetVariable,
        Op::SetVariable,
        Op::ChangeVariable,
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
                "Starts its chain when something bumps into this solid thing. Other is what touched it.",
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
            Op::MessageArrives => w(
                "When a message arrives",
                "WhenMessageArrives",
                G::Events,
                "Starts its chain when Send message sends a message with this name.",
                &[],
                THEN,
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
            Op::StopPlay => w(
                "Stop play",
                "StopPlay",
                G::Actions,
                "Stops playing, as the Stop button does.",
                const { &[GO] },
                &[],
                None,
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
                "Runs Each time this many times, then goes on along Then.",
                const { &[GO, pin("Times", Number)] },
                const { &[flow("Each time"), flow("Then")] },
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
            Op::Number => w(
                "Number",
                "float",
                G::Values,
                "A number you type in.",
                &[],
                const { &[pin("Number", Number)] },
                None,
            ),
            Op::YesNo => w(
                "Yes or no",
                "bool",
                G::Values,
                "A yes or no you pick.",
                &[],
                const { &[pin("Yes or no", YesNo)] },
                None,
            ),
            Op::Text => w(
                "Text",
                "string",
                G::Values,
                "Words you type in.",
                &[],
                const { &[pin("Text", Text)] },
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
                G::Values,
                "Adds two numbers.",
                const { &[pin("A", Number), pin("B", Number)] },
                const { &[pin("Sum", Number)] },
                None,
            ),
            Op::Subtract => w(
                "Take away",
                "-",
                G::Values,
                "Takes B away from A.",
                const { &[pin("A", Number), pin("B", Number)] },
                const { &[pin("Left", Number)] },
                None,
            ),
            Op::Multiply => w(
                "Times",
                "*",
                G::Values,
                "Multiplies two numbers.",
                const { &[pin("A", Number), pin("B", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::Divide => w(
                "Divide",
                "/",
                G::Values,
                "Divides A by B. Dividing by 0 gives 0.",
                const { &[pin("A", Number), pin("B", Number)] },
                const { &[pin("Result", Number)] },
                None,
            ),
            Op::IsMore => w(
                "Is more than",
                ">",
                G::Values,
                "Yes when A is more than B.",
                const { &[pin("A", Number), pin("B", Number)] },
                const { &[pin("Yes or no", YesNo)] },
                None,
            ),
            Op::IsLess => w(
                "Is less than",
                "<",
                G::Values,
                "Yes when A is less than B.",
                const { &[pin("A", Number), pin("B", Number)] },
                const { &[pin("Yes or no", YesNo)] },
                None,
            ),
            Op::IsEqual => w(
                "Is the same as",
                "==",
                G::Values,
                "Yes when A and B are the same number.",
                const { &[pin("A", Number), pin("B", Number)] },
                const { &[pin("Yes or no", YesNo)] },
                None,
            ),
            Op::Not => w(
                "Not",
                "!",
                G::Values,
                "Turns yes into no and no into yes.",
                const { &[pin("Yes or no", YesNo)] },
                const { &[pin("Opposite", YesNo)] },
                None,
            ),
            Op::And => w(
                "And",
                "&&",
                G::Values,
                "Yes when both are yes.",
                const { &[pin("A", YesNo), pin("B", YesNo)] },
                const { &[pin("Both", YesNo)] },
                None,
            ),
            Op::Or => w(
                "Or",
                "||",
                G::Values,
                "Yes when either is yes.",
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
            Op::GetVariable => w(
                "Variable",
                "Vars",
                G::Variables,
                "The number in the variable with this name. A new variable starts at 0.",
                &[],
                const { &[pin("Number", Number)] },
                Some("Variable"),
            ),
            Op::SetVariable => w(
                "Set variable",
                "Vars",
                G::Variables,
                "Puts a number in the variable with this name.",
                const { &[GO, pin("To", Number)] },
                THEN,
                Some("Variable"),
            ),
            Op::ChangeVariable => w(
                "Change variable",
                "Vars",
                G::Variables,
                "Adds to the number in the variable with this name. Use a minus number to take away.",
                const { &[GO, pin("By", Number)] },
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
        }
    }

    /// The box starts a chain: no Go in, a Then out.
    pub fn is_event(self) -> bool {
        let w = self.word();
        !self.takes_flow() && w.outputs.first().is_some_and(|p| p.kind == PinKind::Flow)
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
