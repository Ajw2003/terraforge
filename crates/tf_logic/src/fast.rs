//! Maths worked out without `Value`s: the number and bool boxes most rules
//! are made of (constants, variables, Repeat's i, + - * / %, comparing, Not,
//! And, Or and the number casts) are turned into a small tree once, when
//! play starts, and worked out on plain numbers. Anything else in the tree
//! is read the usual way. The answers are exactly the usual ones: the same
//! casts, C#'s int maths and its errors. docs/LOGIC.md, "While playing".

use tf_graph::{Graph, NodeId};

use crate::node::{LogicNode, Value};
use crate::plan::{Plan, Src};
use crate::types::VarRef;
use crate::vocab::{Op, PinKind};

/// The biggest tree made for one pin. A bigger one (boxes that share their
/// inputs many times over) is read the usual way.
const MOST_BOXES: usize = 256;

/// A number or bool, as one of C#'s value types.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum N {
    I(i32),
    F(f32),
    D(f64),
    B(bool),
}

impl N {
    /// A value of one of the four types, as it is.
    #[inline]
    pub fn of(v: &Value) -> Option<N> {
        Some(match v {
            Value::Int(n) => N::I(*n),
            Value::Number(n) => N::F(*n),
            Value::Double(n) => N::D(*n),
            Value::YesNo(b) => N::B(*b),
            _ => return None,
        })
    }

    /// As a double, as `Value::double` gives it.
    #[inline]
    fn double(self) -> f64 {
        match self {
            N::I(n) => f64::from(n),
            N::F(n) => f64::from(n),
            N::D(n) => n,
            N::B(b) => f64::from(u8::from(b)),
        }
    }

    #[inline]
    pub fn int(self) -> i32 {
        match self {
            N::I(n) => n,
            v => v.double() as i32,
        }
    }

    #[inline]
    pub fn float(self) -> f32 {
        self.double() as f32
    }

    #[inline]
    pub fn yes(self) -> bool {
        match self {
            N::B(b) => b,
            v => v.double() != 0.0,
        }
    }

    /// Turned into `kind` as `Value::cast` turns it.
    #[inline]
    pub fn to(self, kind: Kind) -> N {
        match kind {
            Kind::Int => N::I(self.int()),
            Kind::Float => N::F(self.float()),
            Kind::Double => N::D(self.double()),
            Kind::Bool => N::B(self.yes()),
        }
    }

    #[inline]
    pub fn value(self) -> Value {
        match self {
            N::I(n) => Value::Int(n),
            N::F(n) => Value::Number(n),
            N::D(n) => Value::Double(n),
            N::B(b) => Value::YesNo(b),
        }
    }
}

/// The four types this works in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Int,
    Float,
    Double,
    Bool,
}

impl Kind {
    pub fn of(k: PinKind) -> Option<Kind> {
        Some(match k {
            PinKind::Int => Kind::Int,
            PinKind::Number => Kind::Float,
            PinKind::Double => Kind::Double,
            PinKind::YesNo => Kind::Bool,
            _ => return None,
        })
    }

    pub fn pin(self) -> PinKind {
        match self {
            Kind::Int => PinKind::Int,
            Kind::Float => PinKind::Number,
            Kind::Double => PinKind::Double,
            Kind::Bool => PinKind::YesNo,
        }
    }
}

/// One step of a tree. Each step that is a box counts as one box run, as
/// the box would.
#[derive(Debug)]
pub enum Expr {
    /// A value typed into a box's pin, already in the pin's type.
    Typed(N),
    /// An int, float, double or bool box.
    Constant(NodeId, N),
    /// A Variable box reading a field or a local variable.
    Var(NodeId, VarRef),
    /// A Repeat's i.
    Index(NodeId),
    /// Read input `pin` of `node` the usual way (an event's value, a
    /// Call's result, a For each's item).
    Input(NodeId, usize),
    /// Work out output `pin` of `node` the usual way.
    Slow(NodeId, usize),
    /// `(kind)e`, for a pin of another type than what comes in.
    Cast(Kind, Box<Expr>),
    /// Add, Take away, Times, Divide or Remainder in `kind`.
    Arith(NodeId, Op, Kind, Box<Expr>, Box<Expr>),
    /// Negative.
    Negate(NodeId, Kind, Box<Expr>),
    /// The comparing boxes, in `kind`.
    Compare(NodeId, Op, Kind, Box<Expr>, Box<Expr>),
    Not(NodeId, Box<Expr>),
    And(NodeId, Box<Expr>, Box<Expr>),
    Or(NodeId, Box<Expr>, Box<Expr>),
    /// To int, To float and To double.
    Convert(NodeId, Kind, Box<Expr>),
}

/// A tree for input `pin` of `node`, when what is linked there is maths
/// this can do and the pin takes an int, float, double or bool.
pub fn compile(g: &Graph<LogicNode>, plan: &Plan, node: NodeId, pin: usize) -> Option<Expr> {
    let ip = plan.input(node, pin)?;
    let want = Kind::of(ip.want)?;
    if ip.src != Src::Box {
        return None;
    }
    let from = ip.from?;
    let mut left = MOST_BOXES;
    let e = output(g, plan, from.node, from.pin, &mut left)?;
    // Only worth it when at least one box is done here.
    if matches!(e.0, Expr::Slow(..)) {
        return None;
    }
    Some(cast(e, want))
}

/// What output `pin` of `node` gives, and its type when known now (a
/// variable's or a slow box's is only known when read).
fn output(
    g: &Graph<LogicNode>,
    plan: &Plan,
    node: NodeId,
    pin: usize,
    left: &mut usize,
) -> Option<(Expr, Option<Kind>)> {
    let slow = (Expr::Slow(node, pin), None);
    if *left == 0 {
        return Some(slow);
    }
    *left -= 1;
    let n = plan.node(g, node)?;
    // A box this can't do, or whose inputs it can't do, is read the usual
    // way; the boxes linked into it are then read the usual way too.
    Some(boxed(g, plan, n, left).unwrap_or(slow))
}

/// A tree for a box this can do.
fn boxed(
    g: &Graph<LogicNode>,
    plan: &Plan,
    n: &tf_graph::Node<LogicNode>,
    left: &mut usize,
) -> Option<(Expr, Option<Kind>)> {
    let (node, k) = (n.id, &n.kind);
    let kind = plan.box_kind(node);
    let mut arg = |pin| input(g, plan, node, pin, left).map(Box::new);
    Some(match k.op {
        Op::Int | Op::Number | Op::Double | Op::YesNo => {
            let v = k.constant.clone().unwrap_or(Value::Number(0.0));
            let c = N::of(&v)?;
            (Expr::Constant(node, c), Some(kind_of(c)))
        }
        Op::GetVariable => {
            Kind::of(kind)?;
            (Expr::Var(node, plan.var(node)?), None)
        }
        Op::Add | Op::Subtract | Op::Multiply | Op::Divide | Op::Remainder => {
            let kk = Kind::of(kind).filter(|k| *k != Kind::Bool)?;
            let a = arg(0)?;
            let b = arg(1)?;
            (Expr::Arith(node, k.op, kk, a, b), Some(kk))
        }
        Op::Negate => {
            let kk = Kind::of(kind).filter(|k| *k != Kind::Bool)?;
            (Expr::Negate(node, kk, arg(0)?), Some(kk))
        }
        Op::IsMore | Op::IsLess | Op::IsEqual | Op::IsNotEqual | Op::AtLeast | Op::AtMost => {
            let kk = Kind::of(kind)?;
            let a = arg(0)?;
            let b = arg(1)?;
            (Expr::Compare(node, k.op, kk, a, b), Some(Kind::Bool))
        }
        Op::Not => (Expr::Not(node, arg(0)?), Some(Kind::Bool)),
        Op::And | Op::Or => {
            let a = arg(0)?;
            let b = arg(1)?;
            let e = if k.op == Op::And {
                Expr::And(node, a, b)
            } else {
                Expr::Or(node, a, b)
            };
            (e, Some(Kind::Bool))
        }
        Op::ToInt | Op::ToFloat | Op::ToDouble => {
            let out = Kind::of(k.op.word().outputs[0].kind)?;
            (Expr::Convert(node, out, arg(0)?), Some(out))
        }
        _ => return None,
    })
}

/// Input `pin` of `node`, turned into the pin's type. `None` when the pin
/// doesn't take an int, float, double or bool: the box is then read the
/// usual way.
fn input(
    g: &Graph<LogicNode>,
    plan: &Plan,
    node: NodeId,
    pin: usize,
    left: &mut usize,
) -> Option<Expr> {
    let ip = plan.input(node, pin)?;
    let want = Kind::of(ip.want)?;
    let e = match (ip.from, ip.src) {
        (None, _) => {
            let typed = plan
                .node(g, node)?
                .kind
                .values
                .get(pin)
                .and_then(Option::as_ref)
                .map(Value::fresh)
                .or_else(|| Value::default_for(ip.want))?;
            return Some(Expr::Typed(N::of(&typed.cast(ip.want))?.to(want)));
        }
        (Some(from), Src::Repeat) => (Expr::Index(from.node), Some(Kind::Int)),
        (Some(from), Src::Box) => output(g, plan, from.node, from.pin, left)?,
        (Some(_), _) => return Some(Expr::Input(node, pin)),
    };
    Some(cast(e, want))
}

/// `e` turned into `want`, when it may be something else.
fn cast((e, kind): (Expr, Option<Kind>), want: Kind) -> Expr {
    if kind == Some(want) {
        e
    } else {
        Expr::Cast(want, Box::new(e))
    }
}

fn kind_of(n: N) -> Kind {
    match n {
        N::I(_) => Kind::Int,
        N::F(_) => Kind::Float,
        N::D(_) => Kind::Double,
        N::B(_) => Kind::Bool,
    }
}
