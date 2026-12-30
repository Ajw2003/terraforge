//! A box in a Logic graph and the values that flow between boxes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tf_graph::{Graph, NodeKind};

use crate::defs::{EnumDef, Label, MethodDef, Param, StructDef};
use crate::items::Items;
use crate::vocab::{Elem, Op, PinKind};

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

/// A value on a pin, a field or a local variable. The first five keep
/// their saved names so old scenes open: `Number` is C#'s `float`, `YesNo`
/// its `bool`, `Text` its `string`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Number(f32),
    YesNo(bool),
    Text(String),
    Position([f32; 3]),
    Thing(ThingRef),
    Int(i32),
    Double(f64),
    Char(char),
    /// C# `List<T>`, shared like a C# reference.
    List(Items),
    /// C# `T[]`, shared like a C# reference.
    Array(Items),
    /// Unity's `Vector2`.
    Vector2([f32; 2]),
    /// Unity's `Color`: r, g, b, a.
    Color([f32; 4]),
    /// One value of the behaviour's own enum `ty`: its number, and its name
    /// (filled in from the behaviour, for text).
    Enum {
        ty: u8,
        index: i32,
        label: Label,
    },
    /// The behaviour's own struct `ty`, one value for each of its fields,
    /// and C#'s name for the type (for text). Copied when set, as in C#.
    Struct {
        ty: u8,
        fields: Vec<Value>,
        label: Label,
    },
    /// Which way something faces: a quaternion, x, y, z and w, as Unity's.
    Rotation([f32; 4]),
}

impl Value {
    /// What an unlinked pin of this kind starts as: C#'s `default`, except
    /// that a Thing pin starts as the thing the rules are on.
    pub fn default_for(kind: PinKind) -> Option<Self> {
        Some(match kind {
            PinKind::Flow => return None,
            PinKind::Number | PinKind::Same | PinKind::Item => Self::Number(0.0),
            PinKind::List(e) => Self::List(Items::new(e, Vec::new())),
            PinKind::Array(e) => Self::Array(Items::new(e, Vec::new())),
            PinKind::YesNo => Self::YesNo(false),
            PinKind::Text => Self::Text(String::new()),
            PinKind::Position => Self::Position([0.0; 3]),
            PinKind::Thing => Self::Thing(ThingRef::Me),
            PinKind::Int => Self::Int(0),
            PinKind::Double => Self::Double(0.0),
            PinKind::Char => Self::Char('\0'),
            PinKind::Vector2 => Self::Vector2([0.0; 2]),
            // default(Color) in Unity is clear: 0, 0, 0, 0.
            PinKind::Color => Self::Color([0.0; 4]),
            // default(Quaternion) in C# is all zeros, but Unity and Terra
            // Forge start a facing as no turn at all.
            PinKind::Rotation => Self::Rotation([0.0, 0.0, 0.0, 1.0]),
            // The behaviour fills in names and fields: Behaviour::default_value.
            PinKind::Enum(ty) => Self::Enum {
                ty,
                index: 0,
                label: Label::default(),
            },
            PinKind::Struct(ty) => Self::Struct {
                ty,
                fields: Vec::new(),
                label: Label::default(),
            },
        })
    }

    pub fn kind(&self) -> PinKind {
        match self {
            Self::Number(_) => PinKind::Number,
            Self::YesNo(_) => PinKind::YesNo,
            Self::Text(_) => PinKind::Text,
            Self::Position(_) => PinKind::Position,
            Self::Thing(_) => PinKind::Thing,
            Self::Int(_) => PinKind::Int,
            Self::Double(_) => PinKind::Double,
            Self::Char(_) => PinKind::Char,
            Self::List(i) => PinKind::List(i.elem),
            Self::Array(i) => PinKind::Array(i.elem),
            Self::Vector2(_) => PinKind::Vector2,
            Self::Color(_) => PinKind::Color,
            Self::Enum { ty, .. } => PinKind::Enum(*ty),
            Self::Struct { ty, .. } => PinKind::Struct(*ty),
            Self::Rotation(_) => PinKind::Rotation,
        }
    }

    /// The same value, with any list or array copied so that it is shared
    /// with nothing: a field's own starting list for each thing.
    pub fn fresh(&self) -> Self {
        match self {
            Self::List(i) => Self::List(i.fresh()),
            Self::Array(i) => Self::Array(i.fresh()),
            Self::Struct { ty, fields, label } => Self::Struct {
                ty: *ty,
                fields: fields.iter().map(Value::fresh).collect(),
                label: label.clone(),
            },
            v => v.clone(),
        }
    }

    /// The items of a list or an array.
    pub fn as_items(&self) -> Option<&Items> {
        match self {
            Self::List(i) | Self::Array(i) => Some(i),
            _ => None,
        }
    }

    /// An array of `len` slots, each the item type's default, as C#'s
    /// `new int[len]` makes.
    pub fn array(elem: Elem, len: usize) -> Self {
        let blank = if elem == Elem::Thing {
            Self::Thing(ThingRef::Nobody)
        } else {
            Self::default_for(elem.kind()).unwrap_or(Self::Number(0.0))
        };
        Self::Array(Items::new(elem, vec![blank; len]))
    }

    /// As a float, for anything that wants a float.
    pub fn number(&self) -> f32 {
        self.double() as f32
    }

    /// As a double: the widest number, for maths in any number type.
    pub fn double(&self) -> f64 {
        match self {
            Self::Number(n) => f64::from(*n),
            Self::Int(n) => f64::from(*n),
            Self::Double(n) => *n,
            Self::Char(c) => f64::from(u32::from(*c)),
            Self::YesNo(b) => f64::from(u8::from(*b)),
            Self::Enum { index, .. } => f64::from(*index),
            _ => 0.0,
        }
    }

    /// As an int, dropping any fraction, as C#'s `(int)` cast does.
    pub fn int(&self) -> i32 {
        match self {
            Self::Int(n) => *n,
            Self::Char(c) => u32::from(*c) as i32,
            // `as` drops the fraction and keeps NaN and huge numbers in range.
            v => v.double() as i32,
        }
    }

    pub fn yes(&self) -> bool {
        match self {
            Self::YesNo(b) => *b,
            Self::Number(_) | Self::Int(_) | Self::Double(_) | Self::Char(_) => {
                self.double() != 0.0
            }
            Self::Text(t) => !t.is_empty(),
            Self::Thing(t) => *t != ThingRef::Nobody,
            Self::Vector2(v) => v.iter().any(|x| *x != 0.0),
            Self::Color(c) => c.iter().any(|x| *x != 0.0),
            Self::Rotation(_) => true,
            Self::Enum { index, .. } => *index != 0,
            Self::Position(_) | Self::List(_) | Self::Array(_) | Self::Struct { .. } => true,
        }
    }

    /// The value as text, as C#'s `ToString()` writes it.
    pub fn text(&self) -> String {
        match self {
            Self::Text(t) => t.clone(),
            Self::Number(n) => trim(*n),
            Self::Int(n) => n.to_string(),
            Self::Double(n) => trim_double(*n),
            Self::Char(c) => c.to_string(),
            Self::YesNo(b) => if *b { "True" } else { "False" }.into(),
            Self::Position([x, y, z]) => format!("{}, {}, {}", trim(*x), trim(*y), trim(*z)),
            Self::Thing(ThingRef::Me) => "this thing".into(),
            Self::Thing(ThingRef::Player) => "the player".into(),
            Self::Thing(ThingRef::Nobody) => String::new(),
            Self::Thing(ThingRef::Id(id)) => format!("thing {id}"),
            // What C#'s ToString gives for a list and an array.
            Self::List(i) => format!("System.Collections.Generic.List`1[{}]", i.elem.dotnet()),
            Self::Array(i) => format!("{}[]", i.elem.dotnet()),
            // Unity's ToString for these.
            Self::Vector2([x, y]) => format!("({x:.2}, {y:.2})"),
            Self::Color([r, g, b, a]) => format!("RGBA({r:.3}, {g:.3}, {b:.3}, {a:.3})"),
            Self::Rotation([x, y, z, w]) => format!("({x:.5}, {y:.5}, {z:.5}, {w:.5})"),
            // C# writes an enum's name, or its number when it has none.
            Self::Enum { index, label, .. } if label.is_empty() => index.to_string(),
            Self::Enum { label, .. } | Self::Struct { label, .. } => label.to_string(),
        }
    }

    pub fn vector2(&self) -> [f32; 2] {
        match self {
            Self::Vector2(v) => *v,
            _ => [0.0; 2],
        }
    }

    pub fn color(&self) -> [f32; 4] {
        match self {
            Self::Color(c) => *c,
            _ => [0.0; 4],
        }
    }

    /// A rotation as x, y, z and w; no turn for anything else.
    pub fn rotation(&self) -> [f32; 4] {
        match self {
            Self::Rotation(r) => *r,
            _ => [0.0, 0.0, 0.0, 1.0],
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

    /// The value as `kind`, where C# would let it go there by itself (int
    /// into float, float into double). None where C# needs a cast.
    pub fn fit(&self, kind: PinKind) -> Option<Self> {
        if matches!(kind, PinKind::Same | PinKind::Item) || self.kind() == kind {
            return Some(self.clone());
        }
        if !self.kind().fits(kind) {
            return None;
        }
        Some(self.cast(kind))
    }

    /// The value turned into `kind` as a C# cast would: `(int)2.9` is 2,
    /// `(float)3` is 3. Text is read as a number where it is one. What
    /// can't be turned into `kind` becomes its default.
    pub fn cast(&self, kind: PinKind) -> Self {
        if self.kind() == kind || matches!(kind, PinKind::Same | PinKind::Item) {
            return self.clone();
        }
        match (kind, self) {
            (PinKind::Number, Self::Text(t)) => Self::Number(t.trim().parse().unwrap_or(0.0)),
            (PinKind::Double, Self::Text(t)) => Self::Double(t.trim().parse().unwrap_or(0.0)),
            (PinKind::Int, Self::Text(t)) => {
                Self::Int(t.trim().parse::<f64>().map(|n| n as i32).unwrap_or(0))
            }
            (PinKind::Number, v) => Self::Number(v.number()),
            (PinKind::Double, v) => Self::Double(v.double()),
            (PinKind::Int, v) => Self::Int(v.int()),
            (PinKind::Char, v) if v.kind().is_number() => {
                Self::Char(char::from_u32(v.int().max(0) as u32).unwrap_or('\0'))
            }
            (PinKind::Char, Self::Text(t)) => Self::Char(t.chars().next().unwrap_or('\0')),
            (PinKind::Text, v) => Self::Text(v.text()),
            (PinKind::YesNo, v) => Self::YesNo(v.yes()),
            // `(Weapon)2`: the behaviour fills in the name later.
            (PinKind::Enum(ty), v) if v.kind().is_number() => Self::Enum {
                ty,
                index: v.int(),
                label: Label::default(),
            },
            _ => Self::default_for(kind).unwrap_or(Self::Number(0.0)),
        }
    }
}

/// A double written without trailing zeros, like [`trim`].
pub fn trim_double(n: f64) -> String {
    if n.is_finite() {
        let s = format!("{n:.6}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".into() } else { s.into() }
    } else if n.is_nan() {
        "NaN".into()
    } else if n > 0.0 {
        "∞".into()
    } else {
        "-∞".into()
    }
}

/// A number written without trailing zeros: 3, 0.5, -1.25.
pub fn trim(n: f32) -> String {
    if n.is_finite() {
        let s = format!("{n:.3}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".into() } else { s.into() }
    } else {
        trim_double(f64::from(n))
    }
}

/// One pin of one box: its name on the box and its type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinInfo {
    pub name: std::borrow::Cow<'static, str>,
    pub kind: PinKind,
}

impl From<&crate::vocab::Pin> for PinInfo {
    fn from(p: &crate::vocab::Pin) -> Self {
        Self {
            name: p.name.into(),
            kind: p.kind,
        }
    }
}

impl From<&Param> for PinInfo {
    fn from(p: &Param) -> Self {
        Self {
            name: p.name.clone().into(),
            kind: p.kind,
        }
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
    /// The value of an int, float, bool, string... box.
    pub constant: Option<Value>,
    /// The type a Local variable box makes, or the type an Add, Is the same
    /// as or other box with [`PinKind::Same`] pins is set to. None for a
    /// box that follows its links.
    pub ty: Option<PinKind>,
    /// Pins of its own, for boxes whose pins come from your method, struct
    /// or switch: a Method's parameters, a Call's arguments, a struct's
    /// fields, a Switch's cases. Kept in step by `Behaviour::sync_boxes`.
    pub pins: Vec<Param>,
    /// What a Call or Return box's method gives back; None for void.
    pub returns: Option<PinKind>,
    /// A Switch's cases.
    pub cases: Vec<Value>,
    /// The struct field a Set field box sets, or the field a Field of or
    /// Set field of box reaches (with the behaviour's class in `name`).
    pub member: String,
    /// Field of and Set field of: the field is shared (static), so it is
    /// read from the class (`Enemy.count`), not from a thing. Kept in step
    /// by [`crate::link_scene`].
    pub shared: bool,
    /// What a Show screen, Hide screen, When a button is pressed, Every
    /// copy of or Find by name box points at, by its fixed key (see
    /// [`crate::links`]): `name` follows it, so renaming the screen, button
    /// or object never breaks the box. Empty for a box not linked yet,
    /// such as one from 0.9.0 and before, which links by its name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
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
            Op::Int => Some(Value::Int(0)),
            Op::Double => Some(Value::Double(0.0)),
            Op::Char => Some(Value::Char('A')),
            _ => None,
        };
        let name = match op {
            Op::KeyPressed | Op::KeyReleased => "E".into(),
            Op::IsKeyHeld | Op::KeyWentDown | Op::KeyWentUp => "Space".into(),
            Op::Axis | Op::AxisRaw => "Horizontal".into(),
            Op::AddForce => "Force".into(),
            Op::IsInputButtonHeld | Op::InputButtonWentDown | Op::InputButtonWentUp => {
                "Jump".into()
            }
            Op::LocalVariable => "temp".into(),
            Op::TextWithValues => "Score: {Score}".into(),
            _ if op.is_phone() && w.named.is_some() => "A".into(),
            // Picked from a list in the box's settings (see crate::links).
            _ if crate::links::Kind::of(op).is_some() => String::new(),
            _ if w.named.is_some() => match w.named {
                Some("Message") => "Open".into(),
                Some("Timer") => "Timer".into(),
                // The HUD's ready-made "Score: {Score}" reads this name.
                _ => "Score".into(),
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
            Op::Repeat => start(1, Value::Int(3)),
            Op::MoveBy => start(2, Value::Position([0.0, 1.0, 0.0])),
            Op::Push => {
                start(2, Value::Position([0.0, 0.0, -1.0]));
                start(3, Value::Number(10.0));
            }
            Op::SetVariable | Op::ChangeVariable | Op::TakeFromVariable | Op::Random => {
                start(1, Value::Number(1.0));
            }
            Op::Scale
            | Op::SetSoundVolume
            | Op::SetSoundPitch
            | Op::SetAnimationSpeed
            | Op::SetClipSpeed
            | Op::SetSunBrightness => start(1, Value::Number(1.0)),
            Op::SetColour => start(2, Value::Color([1.0, 0.2, 0.2, 1.0])),
            Op::SetSunColour => start(1, Value::Color([1.0, 0.6, 0.35, 1.0])),
            Op::CrossfadeClip => start(1, Value::Number(0.25)),
            // Unity's defaults: every layer but Ignore Raycast, every layer.
            Op::CastRay => start(4, Value::Int(tf_physics::DEFAULT_RAYCAST as i32)),
            Op::ThingsNear => start(2, Value::Int(-1)),
            Op::Join => start(0, Value::Text("Score: ".into())),
            Op::DebugLog => start(1, Value::Text("Hello".into())),
            Op::MakeColor => {
                start(0, Value::Number(1.0));
                start(3, Value::Number(1.0));
            }
            Op::Clamp => start(2, Value::Number(1.0)),
            Op::Lerp => {
                start(1, Value::Number(1.0));
                start(2, Value::Number(0.5));
            }
            Op::MoveTowards => start(2, Value::Number(1.0)),
            Op::Pow => {
                start(0, Value::Number(2.0));
                start(1, Value::Number(3.0));
            }
            Op::Sqrt => start(0, Value::Number(9.0)),
            Op::TextLength | Op::ToUpper | Op::ToLower => start(0, Value::Text("Hello".into())),
            Op::TextContains => {
                start(0, Value::Text("Hello".into()));
                start(1, Value::Text("ell".into()));
            }
            Op::Replace => {
                start(0, Value::Text("Hello".into()));
                start(1, Value::Text("l".into()));
                start(2, Value::Text("L".into()));
            }
            Op::Substring => {
                start(0, Value::Text("Hello".into()));
                start(2, Value::Int(1));
            }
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
            ty: (op == Op::LocalVariable).then_some(PinKind::Number),
            pins: Vec::new(),
            returns: None,
            cases: if op == Op::Switch {
                vec![Value::Int(1), Value::Int(2)]
            } else {
                Vec::new()
            },
            member: String::new(),
            shared: false,
            link: String::new(),
        }
    }

    /// Put things right after loading a file from another version: one
    /// value for each input, of the right type. A value of another type is
    /// turned into the right one where it can be (a Repeat's 3.0 times
    /// becomes the int 3), so old scenes run the same.
    pub fn repair(&mut self) {
        let inputs = self.inputs();
        self.values.resize(inputs.len(), None);
        for (v, p) in self.values.iter_mut().zip(&inputs) {
            *v = match (v.take(), p.kind) {
                (_, PinKind::Flow) => None,
                (Some(x), PinKind::Same) => Some(x),
                (Some(x), k) if x.kind() == k => Some(x),
                (Some(x), k) => Some(x.cast(k)),
                (None, k) => Value::default_for(k),
            };
        }
        let want = self.output(0).map(|p| p.kind);
        self.constant = match (self.constant.take(), want) {
            _ if !self.op.has_constant() => None,
            (Some(c), Some(k)) => Some(c.cast(k)),
            (None, Some(k)) => Value::default_for(k),
            (c, None) => c,
        };
        if matches!(self.ty, Some(PinKind::Flow | PinKind::Same)) {
            self.ty = None;
        }
        if self.op == Op::LocalVariable && self.ty.is_none() {
            self.ty = Some(PinKind::Number);
        }
    }

    /// The box's input pins. Today these are its word's; boxes for your own
    /// methods will add pins of their own here.
    pub fn inputs(&self) -> Vec<PinInfo> {
        let mut out: Vec<PinInfo> = self.op.word().inputs.iter().map(PinInfo::from).collect();
        match self.op {
            Op::Call | Op::CallOn | Op::NewStruct | Op::SetStructField => {
                out.extend(self.pins.iter().map(PinInfo::from));
            }
            Op::Return => {
                if let Some(k) = self.returns {
                    out.push(PinInfo {
                        name: "Value".into(),
                        kind: k,
                    });
                }
            }
            _ => {}
        }
        out
    }

    /// The box's output pins.
    pub fn outputs(&self) -> Vec<PinInfo> {
        let mut out: Vec<PinInfo> = self.op.word().outputs.iter().map(PinInfo::from).collect();
        match self.op {
            Op::Method | Op::StructFields => out.extend(self.pins.iter().map(PinInfo::from)),
            Op::Call | Op::CallOn => {
                if let Some(k) = self.returns {
                    out.push(PinInfo {
                        name: "Result".into(),
                        kind: k,
                    });
                }
            }
            Op::Switch => {
                for c in &self.cases {
                    out.push(PinInfo {
                        name: c.text().into(),
                        kind: PinKind::Flow,
                    });
                }
                out.push(PinInfo {
                    name: "default".into(),
                    kind: PinKind::Flow,
                });
            }
            _ => {}
        }
        out
    }

    pub fn input(&self, pin: usize) -> Option<PinInfo> {
        self.inputs().into_iter().nth(pin)
    }

    pub fn output(&self, pin: usize) -> Option<PinInfo> {
        self.outputs().into_iter().nth(pin)
    }

    /// The box's title, with its name when it has one: "When a key is pressed: E".
    pub fn title(&self) -> String {
        let w = self.op.word();
        match (w.named, &self.constant) {
            (Some(_), _) if !self.name.is_empty() => format!("{}: {}", w.title, self.name),
            (_, Some(c)) => format!("{}: {}", w.title, crate::csharp::literal(c)),
            _ => w.title.to_owned(),
        }
    }
}

impl NodeKind for LogicNode {
    fn input_count(&self) -> usize {
        self.inputs().len()
    }

    fn output_count(&self) -> usize {
        self.outputs().len()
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
    /// Your own methods. C#: methods of the class.
    pub methods: Vec<MethodDef>,
    /// Your own enums. C#: enums inside the class.
    pub enums: Vec<EnumDef>,
    /// Your own structs. C#: structs inside the class.
    pub structs: Vec<StructDef>,
    /// `[Tweak]` values changed in the Inspector, by field name.
    pub tweaks: BTreeMap<String, f32>,
    /// The graph's fields: variables that belong to these rules, one set
    /// for each thing they run on, kept while playing. C#: the class's
    /// fields, written above its methods.
    pub fields: Vec<Field>,
}

/// A field of a Logic graph: a variable that lasts as long as the thing
/// the rules are on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    /// A C# name: letters, digits and `_`, not starting with a digit.
    pub name: String,
    /// Its type: int, float, bool, string, Position...
    pub kind: PinKind,
    /// The value it has when play starts. A Thing field starts as null,
    /// as C# can't start a field with `Me`.
    pub start: Value,
    /// Other rules and screens can read it (C# `public`). Otherwise it is
    /// `private`, as C# advises.
    pub public: bool,
    /// It never changes (C# `const`).
    pub constant: bool,
    /// One value for every thing these rules are on, not one each (C#
    /// `static`): a count of enemies, a best score.
    pub shared: bool,
}

impl Default for Field {
    fn default() -> Self {
        Self::new("newField", PinKind::Number)
    }
}

impl Field {
    pub fn new(name: impl Into<String>, kind: PinKind) -> Self {
        let start = match kind {
            PinKind::Thing => Value::Thing(ThingRef::Nobody),
            PinKind::Array(e) => Value::array(e, 3),
            _ => Value::default_for(kind).unwrap_or(Value::Number(0.0)),
        };
        Self {
            name: name.into(),
            kind,
            start,
            public: false,
            constant: false,
            shared: false,
        }
    }

    /// Change its type, turning the starting value into the new type.
    pub fn set_kind(&mut self, kind: PinKind) {
        self.kind = kind;
        self.repair();
    }

    /// The starting value of the right type; a constant only where C#
    /// allows one.
    pub fn repair(&mut self) {
        if !PinKind::VALUES.contains(&self.kind)
            && !self.kind.is_collection()
            && !matches!(self.kind, PinKind::Enum(_) | PinKind::Struct(_))
        {
            self.kind = PinKind::Number;
        }
        self.start = if self.kind == PinKind::Thing {
            Value::Thing(ThingRef::Nobody)
        } else {
            self.start.cast(self.kind)
        };
        if !self.kind.can_be_constant() {
            self.constant = false;
        }
    }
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

    /// Mend links and values after loading, and give every variable an
    /// old scene's boxes name a field (see [`Behaviour::declare_missing`]).
    pub fn repair(&mut self) {
        for n in self.graph.nodes_mut() {
            n.kind.repair();
        }
        self.graph.repair();
        for f in &mut self.fields {
            f.repair();
        }
        if self.script.is_none() {
            self.declare_missing();
            self.sync_boxes();
        }
    }

    /// The field with this name.
    pub fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name.trim())
    }

    /// C# needs every variable declared. A Variable, Set variable or other
    /// box naming a variable that no field and no Local variable box has
    /// gets a public float field of that name, starting at 0: what a named
    /// variable was before Logic had types, so old scenes run the same. A
    /// name that isn't a C# name becomes one ("high score" becomes
    /// `highScore`) on the boxes too. Returns the fields it added.
    pub fn declare_missing(&mut self) -> Vec<String> {
        let locals: std::collections::BTreeSet<String> = self
            .graph
            .nodes()
            .iter()
            .filter(|n| n.kind.op == Op::LocalVariable)
            .map(|n| n.kind.name.trim().to_owned())
            .collect();
        let mut added = Vec::new();
        for n in self.graph.nodes_mut() {
            let k = &mut n.kind;
            if !k.op.uses_variable() || k.op == Op::LocalVariable {
                continue;
            }
            let name = k.name.trim().to_owned();
            if name.is_empty() || locals.contains(&name) {
                continue;
            }
            if self.fields.iter().any(|f| f.name == name) {
                continue;
            }
            let id = crate::names::csharp_name(&name);
            if id != k.name {
                k.name = id.clone();
            }
            if !self.fields.iter().any(|f| f.name == id) && !locals.contains(&id) {
                let mut f = Field::new(id.clone(), PinKind::Number);
                f.public = true;
                self.fields.push(f);
                added.push(id);
            }
        }
        added
    }
}

impl Behaviour {
    /// Take away the fields named in `names` that no box uses now. For the
    /// fields [`Behaviour::declare_missing`] added while a box's name was
    /// being typed ("s", "sc", ...) or before it was changed ("score" to
    /// "Score"), so a renamed box doesn't leave fields behind that read as
    /// the same variable. Returns the fields taken away.
    pub fn drop_unused_fields(
        &mut self,
        names: &std::collections::BTreeSet<String>,
    ) -> Vec<String> {
        let used: std::collections::BTreeSet<&str> = self
            .graph
            .nodes()
            .iter()
            .filter(|n| n.kind.op.uses_variable())
            .map(|n| n.kind.name.trim())
            .collect();
        let gone: Vec<String> = self
            .fields
            .iter()
            .filter(|f| names.contains(&f.name) && !used.contains(f.name.as_str()))
            .map(|f| f.name.clone())
            .collect();
        self.fields.retain(|f| !gone.contains(&f.name));
        gone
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
/// The key of the player's own rules: "This thing" in them is the player.
pub const PLAYER: &str = "player";

/// Every behaviour in the scene, by the key of what has it: [`SCENE`], a
/// Library key such as `builtin:boulder` (every copy runs it), or a model
/// key such as `model:3`.
pub type Behaviours = BTreeMap<String, Vec<Behaviour>>;
