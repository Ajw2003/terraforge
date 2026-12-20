//! A box in a Logic graph and the values that flow between boxes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tf_graph::{Graph, NodeKind};

use crate::vocab::{Op, PinKind};

/// Which thing a Thing pin means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThingRef {
    /// The thing the behaviour belongs to.
    Me,
    /// The one who is playing.
    Player,
    /// No thing at all.
    Nobody,
    /// One thing in the running game (never saved: ids are only known while playing).
    #[serde(skip)]
    Id(u64),
}

/// A value on a pin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Number(f32),
    YesNo(bool),
    Text(String),
    Position([f32; 3]),
    Thing(ThingRef),
}

impl Value {
    /// What an unlinked pin of this kind starts as.
    pub fn default_for(kind: PinKind) -> Option<Self> {
        Some(match kind {
            PinKind::Flow => return None,
            PinKind::Number => Self::Number(0.0),
            PinKind::YesNo => Self::YesNo(false),
            PinKind::Text => Self::Text(String::new()),
            PinKind::Position => Self::Position([0.0; 3]),
            PinKind::Thing => Self::Thing(ThingRef::Me),
        })
    }

    pub fn kind(&self) -> PinKind {
        match self {
            Self::Number(_) => PinKind::Number,
            Self::YesNo(_) => PinKind::YesNo,
            Self::Text(_) => PinKind::Text,
            Self::Position(_) => PinKind::Position,
            Self::Thing(_) => PinKind::Thing,
        }
    }

    pub fn number(&self) -> f32 {
        match self {
            Self::Number(n) => *n,
            Self::YesNo(b) => f32::from(u8::from(*b)),
            _ => 0.0,
        }
    }

    pub fn yes(&self) -> bool {
        match self {
            Self::YesNo(b) => *b,
            Self::Number(n) => *n != 0.0,
            Self::Text(t) => !t.is_empty(),
            Self::Thing(t) => *t != ThingRef::Nobody,
            Self::Position(_) => true,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::Text(t) => t.clone(),
            Self::Number(n) => trim(*n),
            Self::YesNo(b) => if *b { "yes" } else { "no" }.into(),
            Self::Position([x, y, z]) => format!("{}, {}, {}", trim(*x), trim(*y), trim(*z)),
            Self::Thing(ThingRef::Me) => "this thing".into(),
            Self::Thing(ThingRef::Player) => "the player".into(),
            Self::Thing(ThingRef::Nobody) => "nobody".into(),
            Self::Thing(ThingRef::Id(id)) => format!("thing {id}"),
        }
    }

    pub fn position(&self) -> [f32; 3] {
        match self {
            Self::Position(p) => *p,
            _ => [0.0; 3],
        }
    }

    pub fn thing(&self) -> ThingRef {
        match self {
            Self::Thing(t) => *t,
            _ => ThingRef::Nobody,
        }
    }
}

/// A number written without trailing zeros: 3, 0.5, -1.25.
pub fn trim(n: f32) -> String {
    if n.is_finite() {
        let s = format!("{n:.3}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".into() } else { s.into() }
    } else {
        "0".into()
    }
}

/// One box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogicNode {
    pub op: Op,
    /// The key, message, timer or variable name, for boxes that have one.
    pub name: String,
    /// What each input pin is when nothing is linked to it, one per input
    /// (flow pins hold nothing).
    pub values: Vec<Option<Value>>,
    /// The value of a Number, Yes or no, or Text box.
    pub constant: Option<Value>,
}

impl Default for LogicNode {
    fn default() -> Self {
        Self::new(Op::PlayStarts)
    }
}

impl LogicNode {
    pub fn new(op: Op) -> Self {
        let w = op.word();
        let constant = match op {
            Op::Number => Some(Value::Number(0.0)),
            Op::YesNo => Some(Value::YesNo(true)),
            Op::Text => Some(Value::Text("Hello".into())),
            _ => None,
        };
        let name = match op {
            Op::KeyPressed | Op::KeyReleased => "E".into(),
            _ if op.is_phone() && w.named.is_some() => "A".into(),
            _ if w.named.is_some() => match w.named {
                Some("Message") => "Open".into(),
                Some("Timer") => "Timer".into(),
                _ => "score".into(),
            },
            _ => String::new(),
        };
        let mut values: Vec<Option<Value>> = w
            .inputs
            .iter()
            .map(|p| Value::default_for(p.kind))
            .collect();
        // Starting values that already do something you can see.
        let mut start = |pin: usize, v: Value| {
            if let Some(slot) = values.get_mut(pin) {
                *slot = Some(v);
            }
        };
        match op {
            Op::ShowText => start(1, Value::Text("Hello".into())),
            Op::Wait | Op::StartTimer => start(1, Value::Number(1.0)),
            Op::Repeat => start(1, Value::Number(3.0)),
            Op::MoveBy => start(2, Value::Position([0.0, 1.0, 0.0])),
            Op::Push => {
                start(2, Value::Position([0.0, 0.0, -1.0]));
                start(3, Value::Number(10.0));
            }
            Op::SetVariable | Op::ChangeVariable | Op::Random => start(1, Value::Number(1.0)),
            Op::PhoneTilt | Op::PhoneStick => start(1, Value::Number(5.0)),
            Op::BuzzPhone => {
                start(2, Value::Number(1.0));
                start(3, Value::Number(0.2));
            }
            _ => {}
        }
        // Every phone box starts on phone 1.
        for (pin, p) in w.inputs.iter().enumerate() {
            if op.is_phone() && p.name == "Phone" {
                start(pin, Value::Number(1.0));
            }
        }
        Self {
            op,
            name,
            values,
            constant,
        }
    }

    /// Put things right after loading a file from another version: one
    /// value for each input, of the right kind.
    pub fn repair(&mut self) {
        let inputs = self.op.word().inputs;
        self.values.resize(inputs.len(), None);
        for (v, p) in self.values.iter_mut().zip(inputs) {
            let fits = match v {
                Some(v) => v.kind() == p.kind,
                None => p.kind == PinKind::Flow,
            };
            if !fits {
                *v = Value::default_for(p.kind);
            }
        }
        if let Some(c) = &self.constant {
            let want = self.op.word().outputs[0].kind;
            if c.kind() != want {
                self.constant = Value::default_for(want);
            }
        }
    }

    /// The box's title, with its name when it has one: "When a key is pressed: E".
    pub fn title(&self) -> String {
        let w = self.op.word();
        match (w.named, &self.constant) {
            (Some(_), _) if !self.name.is_empty() => format!("{}: {}", w.title, self.name),
            (_, Some(c)) => format!("{}: {}", w.title, c.text()),
            _ => w.title.to_owned(),
        }
    }
}

impl NodeKind for LogicNode {
    fn input_count(&self) -> usize {
        self.op.word().inputs.len()
    }

    fn output_count(&self) -> usize {
        self.op.word().outputs.len()
    }

    fn takes_settings_of(&self, other: &Self) -> bool {
        self.op == other.op
    }
}

/// One set of game rules on a thing: a Logic graph, or a C# script, with a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Behaviour {
    pub name: String,
    pub graph: Graph<LogicNode>,
    /// The C# source, for a behaviour written in C#. Its graph is then unused.
    pub script: Option<String>,
    /// `[Tweak]` values changed in the Inspector, by field name.
    pub tweaks: BTreeMap<String, f32>,
}

impl Behaviour {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// A behaviour written in C#.
    pub fn script(name: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            script: Some(source.into()),
            ..Self::default()
        }
    }

    /// The C# class a script behaviour runs: the first `class X : Behaviour`
    /// in its source, or one made from the behaviour's name.
    pub fn class(&self) -> String {
        self.script
            .as_deref()
            .and_then(script_class)
            .unwrap_or_else(|| crate::csharp::class_name(&self.name))
    }

    /// Mend links and values after loading.
    pub fn repair(&mut self) {
        for n in self.graph.nodes_mut() {
            n.kind.repair();
        }
        self.graph.repair();
    }
}

/// The first `class Name : Behaviour` in C# source.
pub fn script_class(source: &str) -> Option<String> {
    // Words and colons, with // comments left out.
    let mut tokens: Vec<&str> = Vec::new();
    for line in source.lines() {
        let line = line.split("//").next().unwrap_or("");
        let mut start = None;
        for (i, c) in line.char_indices() {
            let word = c.is_alphanumeric() || c == '_' || c == '.';
            match (word, start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    tokens.push(&line[s..i]);
                    start = None;
                }
                _ => {}
            }
            if c == ':' {
                tokens.push(":");
            }
        }
        if let Some(s) = start {
            tokens.push(&line[s..]);
        }
    }
    tokens.windows(4).find_map(|w| match w {
        ["class", name, ":", base] if *base == "Behaviour" || base.ends_with(".Behaviour") => {
            Some((*name).to_owned())
        }
        _ => None,
    })
}

/// The key for behaviours that belong to the whole scene, not to a thing.
pub const SCENE: &str = "scene";

/// Every behaviour in the scene, by the key of what has it: [`SCENE`], a
/// Library key such as `builtin:boulder` (every copy runs it), or a model
/// key such as `model:3`.
pub type Behaviours = BTreeMap<String, Vec<Behaviour>>;
