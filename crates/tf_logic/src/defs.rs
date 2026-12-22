//! Your own methods, enums and structs: what a behaviour declares, and how
//! boxes that use them get their pins, names and default values from it.

use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::node::{Behaviour, ThingRef, Value};
use crate::types::Typing;
use crate::vocab::{Elem, Op, PinKind};

/// A name and a type: a method's parameter, or a struct's field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Param {
    pub name: String,
    pub kind: PinKind,
}

impl Default for Param {
    fn default() -> Self {
        Self {
            name: "value".into(),
            kind: PinKind::Number,
        }
    }
}

/// One of your own methods. C#: `int Bonus(int score, float times)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MethodDef {
    /// A C# name; C# style is PascalCase, like GiveBonus.
    pub name: String,
    pub params: Vec<Param>,
    /// What it gives back; None for `void`.
    pub returns: Option<PinKind>,
    /// Other behaviours can call it with Call on (C# `public`). Otherwise
    /// it is private, as C# advises.
    pub public: bool,
}

impl Default for MethodDef {
    fn default() -> Self {
        Self {
            name: "MyMethod".into(),
            params: Vec::new(),
            returns: None,
            public: false,
        }
    }
}

/// One of your own enums. C#: `enum Weapon { Sword, Bow, Wand }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnumDef {
    pub name: String,
    pub values: Vec<String>,
}

impl Default for EnumDef {
    fn default() -> Self {
        Self {
            name: "MyEnum".into(),
            values: vec!["First".into(), "Second".into()],
        }
    }
}

/// One of your own structs. C#: `struct Enemy { public int health; }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<Param>,
}

impl Default for StructDef {
    fn default() -> Self {
        Self {
            name: "MyStruct".into(),
            fields: vec![Param::default()],
        }
    }
}

/// A name a value carries for its text, like an enum value's "Bow". It
/// takes no part in comparing, so two values are the same whatever their
/// names say, as in C#.
#[derive(Clone, Default)]
pub struct Label(Arc<str>);

impl Label {
    pub fn new(s: &str) -> Self {
        Self(s.into())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Display for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::fmt::Debug for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", &*self.0)
    }
}

impl PartialEq for Label {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Serialize for Label {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Label {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::new(&String::deserialize(d)?))
    }
}

/// Structs inside structs deeper than this are cut off: C# refuses a
/// struct that holds itself (CS0523), and Things to fix says so.
const DEEPEST: usize = 8;

impl Behaviour {
    /// The method with this name.
    pub fn method(&self, name: &str) -> Option<&MethodDef> {
        self.methods.iter().find(|m| m.name == name.trim())
    }

    /// A type's C# name, your own enums and structs included: `Weapon`,
    /// `List<Enemy>`.
    pub fn type_name(&self, kind: PinKind) -> String {
        let own = |e: Elem| match e {
            Elem::Enum(i) => self.enums.get(usize::from(i)).map(|d| d.name.clone()),
            Elem::Struct(i) => self.structs.get(usize::from(i)).map(|d| d.name.clone()),
            _ => None,
        };
        match kind {
            PinKind::Enum(i) => own(Elem::Enum(i)).unwrap_or_else(|| "enum".into()),
            PinKind::Struct(i) => own(Elem::Struct(i)).unwrap_or_else(|| "struct".into()),
            PinKind::List(e) => match own(e) {
                Some(n) => format!("List<{n}>"),
                None => kind.csharp().into(),
            },
            PinKind::Array(e) => match own(e) {
                Some(n) => format!("{n}[]"),
                None => kind.csharp().into(),
            },
            k => k.csharp().into(),
        }
    }

    /// Your own enums and structs, as types for the pickers.
    pub fn own_types(&self) -> Vec<PinKind> {
        (0..self.enums.len().min(256))
            .map(|i| PinKind::Enum(i as u8))
            .chain((0..self.structs.len().min(256)).map(|i| PinKind::Struct(i as u8)))
            .collect()
    }

    /// C#'s `default` for a type, with your structs' fields and your enums'
    /// names filled in.
    pub fn default_value(&self, kind: PinKind) -> Value {
        self.default_at(kind, 0)
    }

    fn default_at(&self, kind: PinKind, depth: usize) -> Value {
        match kind {
            // A field holding a thing starts as null.
            PinKind::Thing => Value::Thing(ThingRef::Nobody),
            PinKind::Struct(ty) => {
                let fields = match self.structs.get(usize::from(ty)) {
                    Some(d) if depth < DEEPEST => d
                        .fields
                        .iter()
                        .map(|f| self.default_at(f.kind, depth + 1))
                        .collect(),
                    _ => Vec::new(),
                };
                self.label_at(
                    Value::Struct {
                        ty,
                        fields,
                        label: Default::default(),
                    },
                    depth,
                )
            }
            k => self.label(Value::default_for(k).unwrap_or(Value::Number(0.0))),
        }
    }

    /// The value with your types' names filled in, and a struct's fields
    /// made to match its struct.
    pub fn label(&self, v: Value) -> Value {
        self.label_at(v, 0)
    }

    fn label_at(&self, v: Value, depth: usize) -> Value {
        match v {
            Value::Enum { ty, index, .. } => {
                let name = self
                    .enums
                    .get(usize::from(ty))
                    .and_then(|d| usize::try_from(index).ok().and_then(|i| d.values.get(i)))
                    .map_or(String::new(), |n| n.clone());
                Value::Enum {
                    ty,
                    index,
                    label: crate::defs::Label::new(&name),
                }
            }
            Value::Struct { ty, mut fields, .. } => {
                let Some(d) = self.structs.get(usize::from(ty)) else {
                    return Value::Struct {
                        ty,
                        fields,
                        label: Default::default(),
                    };
                };
                if depth < DEEPEST {
                    fields.truncate(d.fields.len());
                    for (i, f) in d.fields.iter().enumerate() {
                        let x = match fields.get(i) {
                            Some(x) if x.kind() == f.kind => self.label_at(x.clone(), depth + 1),
                            Some(x) => self.label_at(x.cast(f.kind), depth + 1),
                            None => self.default_at(f.kind, depth + 1),
                        };
                        if i < fields.len() {
                            fields[i] = x;
                        } else {
                            fields.push(x);
                        }
                    }
                }
                Value::Struct {
                    ty,
                    fields,
                    label: crate::defs::Label::new(&format!(
                        "{}+{}",
                        crate::csharp::class_name(&self.name),
                        d.name
                    )),
                }
            }
            Value::List(ref items) | Value::Array(ref items)
                if matches!(items.elem, Elem::Enum(_) | Elem::Struct(_)) =>
            {
                let list = matches!(v, Value::List(_));
                let items = items.clone();
                let named: Vec<Value> = items
                    .to_vec()
                    .into_iter()
                    .map(|x| self.label_at(x, depth + 1))
                    .collect();
                items.change(|all| *all = named);
                if list {
                    Value::List(items)
                } else {
                    Value::Array(items)
                }
            }
            v => v,
        }
    }

    /// How many fields, boxes, method parts and struct fields use one of
    /// your own types, alone or in a List or array.
    pub fn uses_of(&self, kind: PinKind) -> usize {
        let hits = |k: PinKind| usize::from(k == kind || k.elem().map(Elem::kind) == Some(kind));
        let params = |ps: &[Param]| ps.iter().map(|p| hits(p.kind)).sum::<usize>();
        self.fields.iter().map(|f| hits(f.kind)).sum::<usize>()
            + self
                .graph
                .nodes()
                .iter()
                .map(|n| n.kind.ty.map_or(0, hits) + n.kind.returns.map_or(0, hits))
                .sum::<usize>()
            + self
                .methods
                .iter()
                .map(|m| params(&m.params) + m.returns.map_or(0, hits))
                .sum::<usize>()
            + self
                .structs
                .iter()
                .map(|d| params(&d.fields))
                .sum::<usize>()
    }

    /// Take out an enum or a struct that nothing uses. Your types after it
    /// move up one place, and everything that names them follows. False if
    /// something still uses it.
    pub fn remove_type(&mut self, kind: PinKind) -> bool {
        if self.uses_of(kind) > 0 {
            return false;
        }
        let shift = |k: PinKind| shift_kind(k, kind);
        match kind {
            PinKind::Enum(i) if usize::from(i) < self.enums.len() => {
                self.enums.remove(usize::from(i));
            }
            PinKind::Struct(i) if usize::from(i) < self.structs.len() => {
                self.structs.remove(usize::from(i));
            }
            _ => return false,
        }
        for f in &mut self.fields {
            f.kind = shift(f.kind);
            f.start = shift_value(f.start.clone(), kind);
        }
        for m in &mut self.methods {
            m.returns = m.returns.map(shift);
            for p in &mut m.params {
                p.kind = shift(p.kind);
            }
        }
        for d in &mut self.structs {
            for p in &mut d.fields {
                p.kind = shift(p.kind);
            }
        }
        for n in self.graph.nodes_mut() {
            let k = &mut n.kind;
            k.ty = k.ty.map(shift);
            k.returns = k.returns.map(shift);
            for p in &mut k.pins {
                p.kind = shift(p.kind);
            }
            k.constant = k.constant.take().map(|v| shift_value(v, kind));
            for v in k.values.iter_mut().flatten() {
                *v = shift_value(v.clone(), kind);
            }
            for v in &mut k.cases {
                *v = shift_value(v.clone(), kind);
            }
        }
        self.sync_boxes();
        true
    }

    /// Give boxes that use your methods, enums and structs the pins, names
    /// and values those have now. Call after changing any of them, and
    /// after loading.
    pub fn sync_boxes(&mut self) {
        let typing = Typing::of(self);
        let ids: Vec<_> = self.graph.nodes().iter().map(|n| n.id).collect();
        for id in ids {
            let kind_here = typing.box_kind(id);
            let Some(n) = self.graph.node(id) else {
                continue;
            };
            let k = n.kind.clone();
            let mut k2 = k.clone();
            match k.op {
                Op::Method | Op::Call => match self.method(&k.name) {
                    Some(m) => {
                        k2.pins = m.params.clone();
                        k2.returns = m.returns;
                    }
                    None if k.op == Op::Call => k2.returns = None,
                    None => {}
                },
                Op::Return => {
                    k2.returns = if k.name.trim().is_empty() {
                        None
                    } else {
                        self.method(&k.name).and_then(|m| m.returns)
                    };
                }
                Op::EnumValue => {
                    if let Some(PinKind::Enum(ty)) = k.ty
                        && usize::from(ty) < self.enums.len()
                    {
                        let index = match &k.constant {
                            Some(Value::Enum { index, .. }) => *index,
                            _ => 0,
                        };
                        let count = self.enums[usize::from(ty)].values.len() as i32;
                        let index = index.clamp(0, (count - 1).max(0));
                        k2.constant = Some(self.label(Value::Enum {
                            ty,
                            index,
                            label: Default::default(),
                        }));
                    } else {
                        k2.ty = self
                            .own_types()
                            .into_iter()
                            .find(|t| matches!(t, PinKind::Enum(_)));
                        k2.constant = k2.ty.map(|t| self.default_value(t));
                    }
                }
                Op::FromJson => {
                    let known = matches!(k.ty, Some(PinKind::Struct(t)) if usize::from(t) < self.structs.len());
                    if !known {
                        k2.ty = self
                            .own_types()
                            .into_iter()
                            .find(|t| matches!(t, PinKind::Struct(_)));
                    }
                }
                Op::NewStruct | Op::StructFields => {
                    let ty = match (k.op, k.ty) {
                        (Op::NewStruct, Some(PinKind::Struct(t))) => Some(t),
                        (Op::NewStruct, _) => {
                            let first = self
                                .own_types()
                                .into_iter()
                                .find(|t| matches!(t, PinKind::Struct(_)));
                            k2.ty = first;
                            match first {
                                Some(PinKind::Struct(t)) => Some(t),
                                _ => None,
                            }
                        }
                        _ => match kind_here {
                            PinKind::Struct(t) => Some(t),
                            _ => None,
                        },
                    };
                    k2.pins = ty
                        .and_then(|t| self.structs.get(usize::from(t)))
                        .map_or(Vec::new(), |d| d.fields.clone());
                }
                Op::SetStructField => {
                    let field = match kind_here {
                        PinKind::Struct(t) => self
                            .structs
                            .get(usize::from(t))
                            .and_then(|d| {
                                d.fields
                                    .iter()
                                    .find(|f| f.name == k.member.trim())
                                    .or(d.fields.first())
                            })
                            .cloned(),
                        _ => None,
                    };
                    match field {
                        Some(f) => {
                            k2.member = f.name.clone();
                            k2.pins = vec![crate::defs::Param {
                                name: "Value".into(),
                                kind: f.kind,
                            }];
                        }
                        None => k2.pins.clear(),
                    }
                }
                Op::Switch => {
                    k2.cases = match kind_here {
                        PinKind::Enum(ty) => (0..self
                            .enums
                            .get(usize::from(ty))
                            .map_or(0, |d| d.values.len()))
                            .map(|index| {
                                self.label(Value::Enum {
                                    ty,
                                    index: index as i32,
                                    label: Default::default(),
                                })
                            })
                            .collect(),
                        want @ (PinKind::Int | PinKind::Text | PinKind::Char) => {
                            k.cases.iter().map(|c| c.cast(want)).collect()
                        }
                        _ => k.cases.clone(),
                    };
                }
                _ => {}
            }
            // Values typed into pins, in the pins' types, with names.
            let inputs = k2.inputs();
            k2.values.resize(inputs.len(), None);
            for (v, p) in k2.values.iter_mut().zip(&inputs) {
                *v = match (v.take(), p.kind) {
                    (_, PinKind::Flow) => None,
                    (Some(x), PinKind::Same | PinKind::Item) => Some(x),
                    (Some(x), want @ (PinKind::Enum(_) | PinKind::Struct(_)))
                        if x.kind() == want =>
                    {
                        Some(self.label(x))
                    }
                    (_, want @ (PinKind::Enum(_) | PinKind::Struct(_))) => {
                        Some(self.default_value(want))
                    }
                    (Some(x), want) if x.kind() == want => Some(x),
                    (Some(x), want) => Some(x.cast(want)),
                    (None, want) => Value::default_for(want),
                };
            }
            if k2 != k
                && let Some(n) = self.graph.node_mut(id)
            {
                n.kind = k2;
            }
        }
        // Links to pins a box no longer has are dropped.
        self.graph.repair();
        let starts: Vec<Value> = self
            .fields
            .iter()
            .map(|f| match f.kind {
                PinKind::Enum(_) | PinKind::Struct(_) if f.start.kind() != f.kind => {
                    self.default_value(f.kind)
                }
                _ => self.label(f.start.clone()),
            })
            .collect();
        for (f, s) in self.fields.iter_mut().zip(starts) {
            f.start = s;
        }
    }
}

/// `k` with your types after `gone` moved up one place.
fn shift_kind(k: PinKind, gone: PinKind) -> PinKind {
    let e = |e: Elem| match (e, gone) {
        (Elem::Enum(i), PinKind::Enum(g)) if i > g => Elem::Enum(i - 1),
        (Elem::Struct(i), PinKind::Struct(g)) if i > g => Elem::Struct(i - 1),
        (e, _) => e,
    };
    match k {
        PinKind::List(x) => PinKind::List(e(x)),
        PinKind::Array(x) => PinKind::Array(e(x)),
        k => Elem::of(k).map_or(k, |x| e(x).kind()),
    }
}

fn shift_value(v: Value, gone: PinKind) -> Value {
    match v {
        Value::Enum { ty, index, label } => match gone {
            PinKind::Enum(g) if ty > g => Value::Enum {
                ty: ty - 1,
                index,
                label,
            },
            _ => Value::Enum { ty, index, label },
        },
        Value::Struct { ty, fields, label } => Value::Struct {
            ty: match gone {
                PinKind::Struct(g) if ty > g => ty - 1,
                _ => ty,
            },
            fields: fields.into_iter().map(|f| shift_value(f, gone)).collect(),
            label,
        },
        Value::List(items) => Value::List(shift_items(&items, gone)),
        Value::Array(items) => Value::Array(shift_items(&items, gone)),
        v => v,
    }
}

fn shift_items(items: &crate::Items, gone: PinKind) -> crate::Items {
    let elem = PinKind::List(items.elem);
    let PinKind::List(elem) = shift_kind(elem, gone) else {
        return items.clone();
    };
    crate::Items::new(
        elem,
        items
            .to_vec()
            .into_iter()
            .map(|x| shift_value(x, gone))
            .collect(),
    )
}
