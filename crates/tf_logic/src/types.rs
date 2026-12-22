//! Types and scope, worked out the way the C# compiler does: which
//! variable each Variable or Set variable box means (a field, or a local
//! variable in scope), what type a box with [`PinKind::Same`] pins works in
//! (Add on two ints is int, on an int and a float is float), and the
//! mistakes C# would refuse, in plain words.
//!
//! A chain is a C# method. A Local variable box declares its variable at
//! that point; it can be used by the boxes after it in the same block, and
//! in blocks inside that one (an If's Yes, a Repeat's Each time), and not
//! after the block ends. docs/LOGIC.md, "Types and variables".

use std::collections::{BTreeMap, BTreeSet};

use tf_graph::{Graph, InPin, NodeId, OutPin};

use crate::check::Issue;
use crate::names;
use crate::node::{Behaviour, LogicNode};
use crate::vocab::{Op, PinKind};

/// The variable a box means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarRef {
    /// The behaviour's field, by its place in [`Behaviour::fields`].
    Field(usize),
    /// The local variable made by this Local variable box.
    Local(NodeId),
}

/// What [`Typing::of`] worked out for one behaviour.
#[derive(Clone, Debug, Default)]
pub struct Typing {
    /// The variable each variable box reached by a chain means.
    pub refs: BTreeMap<NodeId, VarRef>,
    /// The type each box with [`PinKind::Same`] pins, and each variable
    /// box, works in.
    kinds: BTreeMap<NodeId, PinKind>,
    /// Mistakes about types and scope.
    pub issues: Vec<Issue>,
    /// The Local variable boxes in scope just after each box a chain
    /// reaches, outermost first: what the Variables list offers when that
    /// box is picked.
    pub scope: BTreeMap<NodeId, Vec<NodeId>>,
    /// The variable each `{name}` of a Text with values box means.
    pub fills: BTreeMap<NodeId, Vec<(String, VarRef)>>,
}

impl Typing {
    /// Work out types and scope for a Logic graph behaviour.
    pub fn of(b: &Behaviour) -> Self {
        let mut w = Walk {
            b,
            g: &b.graph,
            t: Typing::default(),
            locals_anywhere: b
                .graph
                .nodes()
                .iter()
                .filter(|n| n.kind.op == Op::LocalVariable)
                .map(|n| n.kind.name.trim().to_owned())
                .collect(),
            seen: BTreeSet::new(),
            method: None,
        };
        let events: Vec<NodeId> = b
            .graph
            .nodes()
            .iter()
            .filter(|n| n.kind.op.is_event())
            .map(|n| n.id)
            .collect();
        for e in events {
            let mut scopes = vec![Vec::new()];
            let mut loops = Vec::new();
            w.method = b
                .graph
                .node(e)
                .filter(|n| n.kind.op == Op::Method)
                .map(|n| {
                    let name = n.kind.name.trim().to_owned();
                    let returns = b.method(&name).and_then(|m| m.returns);
                    (name, returns)
                });
            w.chain(e, OutPin { node: e, pin: 0 }, &mut scopes, &mut loops, 0);
        }
        let mut t = w.t;
        // Types, now that every reached box knows its variable.
        let mut memo = BTreeMap::new();
        for n in b.graph.nodes() {
            box_kind(b, &t.refs, n.id, &mut memo);
        }
        t.kinds = memo;
        t.issues.extend(kind_issues(b, &t));
        t.issues.extend(field_issues(b));
        t.issues.extend(def_issues(b, &t));
        // One line per mistake, even when a box is reached twice.
        let mut seen = BTreeSet::new();
        t.issues
            .retain(|i| seen.insert((i.node, i.message.clone())));
        t
    }

    /// The type a box works in: its variable's type, or what its links
    /// make it. Float for a box with neither.
    pub fn box_kind(&self, node: NodeId) -> PinKind {
        self.kinds.get(&node).copied().unwrap_or(PinKind::Number)
    }

    /// The type of input `pin` of `node`.
    pub fn in_kind(&self, g: &Graph<LogicNode>, node: NodeId, pin: usize) -> PinKind {
        let Some(n) = g.node(node) else {
            return PinKind::Number;
        };
        match n.kind.input(pin).map(|p| p.kind) {
            Some(PinKind::Same) => self.box_kind(node),
            Some(PinKind::Item) => item_of(self.box_kind(node)),
            Some(k) => k,
            None => PinKind::Number,
        }
    }

    /// The type of output `pin` of `node`.
    pub fn out_kind(&self, g: &Graph<LogicNode>, out: OutPin) -> PinKind {
        let Some(n) = g.node(out.node) else {
            return PinKind::Number;
        };
        match n.kind.output(out.pin).map(|p| p.kind) {
            Some(PinKind::Same) => self.box_kind(out.node),
            Some(PinKind::Item) => item_of(self.box_kind(out.node)),
            Some(k) => k,
            None => PinKind::Number,
        }
    }

    /// The type of a variable.
    pub fn var_kind(&self, b: &Behaviour, r: VarRef) -> PinKind {
        var_kind(b, r)
    }
}

/// The type of one item of a list or array type; float for anything else.
pub fn item_of(kind: PinKind) -> PinKind {
    kind.elem().map_or(PinKind::Number, |e| e.kind())
}

/// The input pin that takes the list or array, for the boxes that use one.
pub fn container_pin(op: Op) -> Option<usize> {
    Some(match op {
        Op::ListAdd
        | Op::ListInsert
        | Op::ListRemove
        | Op::ListRemoveAt
        | Op::ListClear
        | Op::SetItem
        | Op::ForEach
        | Op::ListSort
        | Op::ListReverse => 1,
        Op::ListCount | Op::ListContains | Op::ListIndexOf | Op::GetItem | Op::ArrayLength => 0,
        _ => return None,
    })
}

fn var_kind(b: &Behaviour, r: VarRef) -> PinKind {
    match r {
        VarRef::Field(i) => b.fields.get(i).map_or(PinKind::Number, |f| f.kind),
        VarRef::Local(d) => b
            .graph
            .node(d)
            .and_then(|n| n.kind.ty)
            .unwrap_or(PinKind::Number),
    }
}

/// The variable a box names when no chain reaches it: a field of that
/// name, or else a Local variable box of that name.
fn guess_ref(b: &Behaviour, name: &str) -> Option<VarRef> {
    b.field(name).map(VarRef::Field).or_else(|| {
        b.graph
            .nodes()
            .iter()
            .find(|n| n.kind.op == Op::LocalVariable && n.kind.name.trim() == name.trim())
            .map(|n| VarRef::Local(n.id))
    })
}

fn box_kind(
    b: &Behaviour,
    refs: &BTreeMap<NodeId, VarRef>,
    id: NodeId,
    memo: &mut BTreeMap<NodeId, PinKind>,
) -> PinKind {
    if let Some(k) = memo.get(&id) {
        return *k;
    }
    let Some(n) = b.graph.node(id) else {
        return PinKind::Number;
    };
    let k = &n.kind;
    let kind = if k.op == Op::LocalVariable {
        k.ty.unwrap_or(PinKind::Number)
    } else if k.op.uses_variable() {
        refs.get(&id)
            .copied()
            .or_else(|| guess_ref(b, &k.name))
            .map_or(PinKind::Number, |r| var_kind(b, r))
    } else if k.op.follows_links() {
        match k.ty {
            Some(t) => t,
            None => {
                let mut linked = |pin: usize| {
                    b.graph
                        .source(InPin { node: id, pin })
                        .map(|from| out_kind(b, refs, from, memo))
                };
                match k.op {
                    // Until it is linked to a field: see link_scene.
                    Op::FieldOf | Op::SetFieldOf => PinKind::Number,
                    Op::NewList => PinKind::List(crate::vocab::Elem::Float),
                    Op::NewArray => PinKind::Array(crate::vocab::Elem::Float),
                    op if container_pin(op).is_some() => {
                        let pin = container_pin(op).unwrap_or(0);
                        linked(pin).unwrap_or(if op == Op::ArrayLength {
                            PinKind::Array(crate::vocab::Elem::Float)
                        } else {
                            PinKind::List(crate::vocab::Elem::Float)
                        })
                    }
                    Op::Join => linked(1).unwrap_or(PinKind::Text),
                    Op::Switch => linked(1).unwrap_or(PinKind::Int),
                    Op::StructFields => linked(0).unwrap_or(PinKind::Number),
                    Op::DebugLog => linked(1).unwrap_or(PinKind::Text),
                    Op::VectorLength | Op::Normalize | Op::Dot => {
                        let (x, y) = (linked(0), linked(1));
                        x.or(y).map_or(PinKind::Position, |_| combine(k.op, x, y))
                    }
                    Op::ToInt | Op::ToFloat | Op::ToDouble | Op::ToText | Op::Negate => {
                        linked(0).unwrap_or(PinKind::Number)
                    }
                    Op::PickOne => {
                        let (x, y) = (linked(1), linked(2));
                        combine(k.op, x, y)
                    }
                    op => {
                        let (x, y) = (linked(0), linked(1));
                        combine(op, x, y)
                    }
                }
            }
        }
    } else {
        PinKind::Number
    };
    memo.insert(id, kind);
    kind
}

fn out_kind(
    b: &Behaviour,
    refs: &BTreeMap<NodeId, VarRef>,
    from: OutPin,
    memo: &mut BTreeMap<NodeId, PinKind>,
) -> PinKind {
    let Some(n) = b.graph.node(from.node) else {
        return PinKind::Number;
    };
    match n.kind.output(from.pin).map(|p| p.kind) {
        Some(PinKind::Same) => box_kind(b, refs, from.node, memo),
        Some(PinKind::Item) => item_of(box_kind(b, refs, from.node, memo)),
        Some(k) => k,
        None => PinKind::Number,
    }
}

/// The type C# gives a two-sided box: the same type, the wider number,
/// or a string when Add has one.
fn combine(op: Op, a: Option<PinKind>, b: Option<PinKind>) -> PinKind {
    match (a, b) {
        (None, None) => PinKind::Number,
        (Some(x), None) | (None, Some(x)) => {
            if x == PinKind::Char
                && op != Op::PickOne
                && !matches!(op, Op::IsEqual | Op::IsNotEqual)
            {
                PinKind::Int
            } else {
                x
            }
        }
        (Some(x), Some(y)) if x == y => {
            if x == PinKind::Char
                && matches!(
                    op,
                    Op::Add | Op::Subtract | Op::Multiply | Op::Divide | Op::Remainder
                )
            {
                PinKind::Int
            } else {
                x
            }
        }
        (Some(x), Some(y)) => {
            let num = |k: PinKind| k.is_number() || k == PinKind::Char;
            if op == Op::Add && (x == PinKind::Text || y == PinKind::Text) {
                PinKind::Text
            } else if num(x) && num(y) {
                PinKind::wider(x, y)
            } else {
                x
            }
        }
    }
}

struct Walk<'a> {
    b: &'a Behaviour,
    g: &'a Graph<LogicNode>,
    t: Typing,
    locals_anywhere: BTreeSet<String>,
    /// Boxes already walked from one event in one scope, so a box two
    /// links lead to isn't walked over and over.
    seen: BTreeSet<(NodeId, NodeId, usize)>,
    /// The method whose chain is being walked, if it is one: its name and
    /// what it gives back.
    method: Option<(String, Option<PinKind>)>,
}

/// Chains deeper than this are cut short; C# has no such limit, but a
/// graph this deep is a mistake.
const MAX_DEPTH: usize = 400;

impl Walk<'_> {
    fn issue(&mut self, node: NodeId, message: String) {
        self.t.issues.push(Issue {
            node: Some(node),
            message,
        });
    }

    fn next(&self, out: OutPin) -> Vec<NodeId> {
        self.g
            .links()
            .iter()
            .filter(|l| l.from == out && l.to.pin == 0)
            .map(|l| l.to.node)
            .filter(|n| self.g.node(*n).is_some_and(|n| n.kind.op.takes_flow()))
            .collect()
    }

    fn chain(
        &mut self,
        event: NodeId,
        out: OutPin,
        scopes: &mut Vec<Vec<NodeId>>,
        loops: &mut Vec<NodeId>,
        depth: usize,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        let next = self.next(out);
        // A path that ends outside any loop ends the method: one that gives
        // something back has to end with Return, as C# needs (CS0161).
        if next.is_empty()
            && loops
                .iter()
                .all(|l| self.g.node(*l).is_some_and(|n| n.kind.op == Op::Switch))
            && let Some((name, Some(ty))) = &self.method
        {
            let ty = self.b.type_name(*ty);
            let a = if ty.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']) {
                "an"
            } else {
                "a"
            };
            let msg = format!(
                "{name} has to give back {a} {ty} on every path, as C# needs: end this path with a Return box."
            );
            self.issue(out.node, msg);
        }
        for n in next {
            self.statement(event, n, scopes, loops, depth + 1);
        }
    }

    fn find_local(&self, scopes: &[Vec<NodeId>], name: &str) -> Option<NodeId> {
        scopes.iter().flatten().rev().copied().find(|d| {
            self.g.node(*d).is_some_and(|n| {
                n.kind.op == Op::LocalVariable && n.kind.name.trim() == name.trim()
            })
        })
    }

    fn statement(
        &mut self,
        event: NodeId,
        id: NodeId,
        scopes: &mut Vec<Vec<NodeId>>,
        loops: &mut Vec<NodeId>,
        depth: usize,
    ) {
        let Some(node) = self.g.node(id) else { return };
        let k = node.kind.clone();
        let w = k.op.word();
        // The right-hand side first, as C# reads `float x = ...;`.
        for pin in 0..k.inputs().len() {
            if let Some(from) = self.g.source(InPin { node: id, pin }) {
                self.value(event, id, from, scopes, loops, depth);
            }
        }
        let signature = scopes.iter().map(Vec::len).sum::<usize>() + 1000 * scopes.len();
        if !self.seen.insert((event, id, signature)) {
            return;
        }
        let then = |pin| OutPin { node: id, pin };
        match k.op {
            Op::LocalVariable => {
                let name = k.name.trim().to_owned();
                if let Some(p) = names::name_problem(&name) {
                    self.issue(id, p);
                } else if self.find_local(scopes, &name).is_some() {
                    self.issue(id, format!(
                        "There is already a local variable called {name} here. C# allows only one of a name in the same place: pick another name."
                    ));
                }
                if let Some(s) = scopes.last_mut() {
                    s.push(id);
                }
                self.record(id, scopes);
                self.chain(event, then(0), scopes, loops, depth);
            }
            Op::If => {
                self.record(id, scopes);
                for pin in [0, 1] {
                    scopes.push(Vec::new());
                    self.chain(event, then(pin), scopes, loops, depth);
                    scopes.pop();
                }
            }
            Op::Repeat | Op::While | Op::ForEach => {
                self.record(id, scopes);
                scopes.push(Vec::new());
                loops.push(id);
                self.chain(event, then(0), scopes, loops, depth);
                loops.pop();
                scopes.pop();
                self.chain(event, then(1), scopes, loops, depth);
            }
            Op::Break | Op::Continue => {
                self.record(id, scopes);
                let is_switch =
                    |l: &NodeId| self.g.node(*l).is_some_and(|n| n.kind.op == Op::Switch);
                let innermost_switch = loops.last().is_some_and(is_switch);
                if k.op == Op::Break && innermost_switch {
                    self.issue(id, "Break here would leave the Switch, not the loop, because C# reads break inside a switch that way. Use Return to leave the method, or an If after the Switch.".into());
                } else if loops.iter().all(is_switch) {
                    self.issue(id, format!(
                        "{} only works inside a Repeat, While or For each, as in C#. Link it after a box inside the loop.",
                        w.title
                    ));
                }
            }
            Op::Switch => {
                self.record(id, scopes);
                loops.push(id);
                for pin in 0..=k.cases.len() {
                    scopes.push(Vec::new());
                    self.chain(event, then(pin), scopes, loops, depth);
                    scopes.pop();
                }
                loops.pop();
            }
            Op::Call | Op::CallOn | Op::MakeCopy | Op::CastRay | Op::WalkPlayer => {
                self.record(id, scopes);
                // Its Result is like a local: the boxes after it can use it.
                if let Some(s) = scopes.last_mut() {
                    s.push(id);
                }
                self.chain(event, then(0), scopes, loops, depth);
            }
            Op::Return => {
                self.record(id, scopes);
                match &self.method {
                    Some((name, _)) if k.name.trim() != name.as_str() => self.issue(id, format!(
                        "This Return is set to {}, but it is in {name}'s chain. Pick {name} in the Inspector.",
                        if k.name.trim().is_empty() { "no method" } else { k.name.trim() }
                    )),
                    None if !k.name.trim().is_empty() => self.issue(id, format!(
                        "This Return gives back {}'s value, but it isn't in {}'s chain. A Return in a When chain just ends it: pick no method.",
                        k.name.trim(),
                        k.name.trim()
                    )),
                    _ => {}
                }
            }
            Op::Wait | Op::WaitUntil if self.method.is_some() => {
                self.record(id, scopes);
                self.issue(id, format!("{} only works in a When chain: a method you call runs straight through, as a C# method does unless it is async.", k.op.word().title));
            }
            op => {
                if op.changes_variable() {
                    self.resolve(id, &k.name, scopes);
                }
                self.record(id, scopes);
                for (pin, p) in k.outputs().iter().enumerate() {
                    if p.kind == PinKind::Flow {
                        self.chain(event, then(pin), scopes, loops, depth);
                    }
                }
            }
        }
    }

    fn record(&mut self, id: NodeId, scopes: &[Vec<NodeId>]) {
        let list: Vec<NodeId> = scopes.iter().flatten().copied().collect();
        // Reached from two places: keep what both have, as C# would.
        match self.t.scope.get_mut(&id) {
            Some(old) => old.retain(|d| list.contains(d)),
            None => {
                self.t.scope.insert(id, list);
            }
        }
    }

    /// Walk the value boxes feeding `user`.
    fn value(
        &mut self,
        event: NodeId,
        user: NodeId,
        from: OutPin,
        scopes: &[Vec<NodeId>],
        loops: &[NodeId],
        depth: usize,
    ) {
        if depth > MAX_DEPTH {
            return;
        }
        let Some(src) = self.g.node(from.node) else {
            return;
        };
        let k = src.kind.clone();
        let w = k.op.word();
        let pin_name = k.output(from.pin).map_or("value".into(), |p| p.name);
        if k.op.is_event() {
            if from.node != event {
                self.issue(user, format!(
                    "{pin_name} from {} is only known in the chain that starts at that box. Keep it in a field to use it later.",
                    w.title
                ));
            }
            return;
        }
        if k.op == Op::Call {
            if from.pin == 1 && !scopes.iter().flatten().any(|d| *d == from.node) {
                self.issue(user, format!(
                    "Result of Call {} only exists after that Call box, in its block, as a C# local does.",
                    k.name.trim()
                ));
            }
            return;
        }
        if k.op == Op::CallOn {
            if from.pin == 1 && !scopes.iter().flatten().any(|d| *d == from.node) {
                self.issue(user, format!(
                    "Result of Call on {}.{} only exists after that box, in its block, as a C# local does.",
                    k.name.trim(),
                    k.member.trim()
                ));
            }
            return;
        }
        if k.op == Op::CastRay {
            if from.pin >= 1 && !scopes.iter().flatten().any(|d| *d == from.node) {
                self.issue(
                    user,
                    "What a Ray found only exists after that Ray box, in its block, as C#'s out RaycastHit does. Keep it in a field to use it later.".into(),
                );
            }
            return;
        }
        if k.op == Op::WalkPlayer {
            if from.pin == 1 && !scopes.iter().flatten().any(|d| *d == from.node) {
                self.issue(
                    user,
                    "Moved from Walk the player only exists after that box, in its block, as a C# local does. Keep it in a field to use it later.".into(),
                );
            }
            return;
        }
        if k.op == Op::MakeCopy {
            if from.pin == 1 && !scopes.iter().flatten().any(|d| *d == from.node) {
                self.issue(
                    user,
                    "Copy from Make a copy only exists after that box, in its block, as a C# local does. Keep it in a field to use it later.".into(),
                );
            }
            return;
        }
        if k.op == Op::Repeat || k.op == Op::ForEach {
            if from.pin == 2 && !loops.contains(&from.node) {
                self.issue(
                    user,
                    if k.op == Op::Repeat {
                        "i from Repeat only exists inside that Repeat's Each time, as a for loop's counter does in C#.".into()
                    } else {
                        "Item from For each only exists inside that For each's Each item, as in C#.".into()
                    },
                );
            }
            return;
        }
        if k.op.takes_flow() {
            return;
        }
        if k.op == Op::GetVariable {
            self.resolve(from.node, &k.name, scopes);
        }
        if k.op == Op::TextWithValues {
            self.fill(from.node, &k.name, scopes);
        }
        for pin in 0..k.inputs().len() {
            if let Some(f2) = self.g.source(InPin {
                node: from.node,
                pin,
            }) {
                self.value(event, from.node, f2, scopes, loops, depth + 1);
            }
        }
    }

    /// The variables a Text with values box names, as `$"..."` finds them.
    fn fill(&mut self, id: NodeId, template: &str, scopes: &[Vec<NodeId>]) {
        let names = match crate::fill::parts(template) {
            Ok(_) => crate::fill::names(template),
            Err(m) => {
                self.issue(id, format!("Text with values: {m}"));
                return;
            }
        };
        let mut found = Vec::new();
        for name in names {
            let r = self
                .find_local(scopes, &name)
                .map(VarRef::Local)
                .or_else(|| self.b.field(&name).map(VarRef::Field));
            match r {
                Some(r) => found.push((name, r)),
                None if self.locals_anywhere.contains(&name) => self.issue(id, format!(
                    "{{{name}}} names a local variable that doesn't exist here. A local only lives inside its block; make it a field to use it anywhere."
                )),
                None => self.issue(id, format!(
                    "{{{name}}} names no variable. Add a field called {name}, or fix the name: C# needs every name in $\"...\" to exist."
                )),
            }
        }
        // Reached from two places: keep what both find.
        match self.t.fills.get(&id) {
            Some(old) if *old != found => self.issue(id, "This Text with values means different variables in each place it is linked to. Use one for each place.".into()),
            _ => {
                self.t.fills.insert(id, found);
            }
        }
    }

    fn resolve(&mut self, id: NodeId, name: &str, scopes: &[Vec<NodeId>]) {
        let name = name.trim();
        let found = self
            .find_local(scopes, name)
            .map(VarRef::Local)
            .or_else(|| self.b.field(name).map(VarRef::Field));
        match found {
            Some(r) => match self.t.refs.get(&id) {
                Some(old) if *old != r => self.issue(id, format!(
                    "{name} means a different variable in each place this box is linked to. Use one Variable box for each place."
                )),
                _ => {
                    self.t.refs.insert(id, r);
                }
            },
            None if name.is_empty() => {}
            None if self.locals_anywhere.contains(name) => self.issue(id, format!(
                "{name} only exists inside the block of its Local variable box, so it can't be used here. Make it a field in the Variables list to share it."
            )),
            None => self.issue(id, format!(
                "There is no variable called {name}. Add it as a field in the Variables list, or make it with a Local variable box first."
            )),
        }
    }
}

/// Boxes asked to work in a type C# doesn't allow for them.
fn kind_issues(b: &Behaviour, t: &Typing) -> Vec<Issue> {
    let mut out = Vec::new();
    for n in b.graph.nodes() {
        let k = &n.kind;
        let kind = t.box_kind(n.id);
        let say = |m: String| Issue {
            node: Some(n.id),
            message: m,
        };
        let num = kind.is_number();
        let ty = b.type_name(kind);
        if k.op.changes_variable() {
            let name = k.name.trim();
            if let Some(VarRef::Field(i)) = t.refs.get(&n.id)
                && b.fields.get(*i).is_some_and(|f| f.constant)
            {
                out.push(say(format!(
                    "{name} is a constant, so it can't be changed. Untick Constant in the Variables list to change it while playing."
                )));
                continue;
            }
            let ok = match k.op {
                Op::CountUp | Op::CountDown => num || kind == PinKind::Char,
                Op::ChangeVariable => num || matches!(kind, PinKind::Text | PinKind::Position),
                Op::TakeFromVariable => num || kind == PinKind::Position,
                _ => true,
            };
            if !ok {
                out.push(say(format!(
                    "{} doesn't work on {name}, which is a {ty}. Use Set variable instead.",
                    k.op.word().title
                )));
            }
            continue;
        }
        if let Some(m) = collection_issue(k.op, kind) {
            out.push(say(m));
            continue;
        }
        let vector = matches!(kind, PinKind::Position | PinKind::Vector2);
        let ok = match k.op {
            Op::Add => {
                num || matches!(
                    kind,
                    PinKind::Text | PinKind::Position | PinKind::Vector2 | PinKind::Color
                )
            }
            Op::Subtract => {
                num || matches!(kind, PinKind::Position | PinKind::Vector2 | PinKind::Color)
            }
            Op::Abs | Op::Min | Op::Max | Op::Clamp => {
                matches!(kind, PinKind::Int | PinKind::Number)
            }
            Op::Lerp => kind == PinKind::Number || vector || kind == PinKind::Color,
            Op::MoveTowards => kind == PinKind::Number || vector,
            Op::VectorLength | Op::Normalize | Op::Dot => vector,
            Op::Multiply | Op::Divide | Op::Remainder | Op::Negate => num,
            // C# compares enums by their numbers, and casts them to numbers.
            Op::IsMore | Op::IsLess | Op::AtLeast | Op::AtMost => {
                num || matches!(kind, PinKind::Char | PinKind::Enum(_))
            }
            Op::ToInt | Op::ToFloat | Op::ToDouble => {
                num || matches!(kind, PinKind::Char | PinKind::Enum(_))
            }
            _ => true,
        };
        if !ok {
            let hint = match (k.op, kind) {
                (Op::Multiply, PinKind::Position) => {
                    " Use Scale a position to multiply a position by a float."
                }
                (Op::IsMore | Op::IsLess | Op::AtLeast | Op::AtMost, PinKind::Text) => {
                    " Compare the text's length, or use Is the same as."
                }
                (Op::Abs | Op::Min | Op::Max | Op::Clamp, PinKind::Double) => {
                    " Mathf works on int and float; Unity games use float."
                }
                (Op::Abs | Op::Min | Op::Max | Op::Clamp, _) => " Mathf works on int and float.",
                (Op::Lerp | Op::MoveTowards | Op::VectorLength | Op::Normalize | Op::Dot, _) => {
                    " Link a float, Position or Vector2 (and for Lerp, a Color)."
                }
                _ => "",
            };
            out.push(say(format!(
                "{} doesn't work on a {ty} in C#.{hint}",
                k.op.word().title
            )));
        }
    }
    out
}

/// A list box given something that isn't the list or array it needs.
fn collection_issue(op: Op, kind: PinKind) -> Option<String> {
    let title = op.word().title;
    let ty = kind.csharp();
    let list = matches!(kind, PinKind::List(_));
    let array = matches!(kind, PinKind::Array(_));
    match op {
        Op::NewList if !list => Some(format!(
            "{title} makes a List: pick a List type in Works in."
        )),
        Op::NewArray if !array => Some(format!(
            "{title} makes an array: pick an array type in Works in."
        )),
        Op::ListCount if array => Some(format!(
            "{title} works on a List. For an array, use Length of array, as C# does."
        )),
        Op::ArrayLength if list => Some(format!(
            "{title} works on an array. For a List, use Count of list, as C# does."
        )),
        Op::ArrayLength if !array => Some(format!("{title} needs an array, and this is a {ty}.")),
        Op::GetItem | Op::SetItem | Op::ForEach if !list && !array => Some(format!(
            "{title} needs a List or an array, and this is a {ty}."
        )),
        Op::ListSort
            if list
                && !matches!(
                    kind.elem().map(|e| e.kind()),
                    Some(
                        PinKind::Int
                            | PinKind::Number
                            | PinKind::Double
                            | PinKind::YesNo
                            | PinKind::Text
                            | PinKind::Char
                    )
                ) =>
        {
            Some(format!(
                "{title} can't put a {ty} in order: C# only sorts items that can be compared, like numbers and text."
            ))
        }
        Op::ListAdd
        | Op::ListInsert
        | Op::ListRemove
        | Op::ListRemoveAt
        | Op::ListClear
        | Op::ListCount
        | Op::ListContains
        | Op::ListIndexOf
        | Op::ListSort
        | Op::ListReverse
            if !list =>
        {
            Some(if array {
                format!(
                    "{title} works on a List. An array's length is set when it is made, so it can't grow or shrink. Use a List, or Set item."
                )
            } else {
                format!("{title} needs a List, and this is a {ty}.")
            })
        }
        _ => None,
    }
}

/// Your methods, enums and structs, and the boxes that use them, where C#
/// wouldn't accept them.
fn def_issues(b: &Behaviour, t: &Typing) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut say = |node: Option<NodeId>, m: String| out.push(Issue { node, message: m });
    // Names every class here already has: the event methods, the actions
    // and the library.
    let taken: BTreeSet<&str> = Op::ALL
        .iter()
        .map(|o| o.word().csharp)
        .chain(names::TAKEN.iter().copied())
        .chain([
            "Mathf",
            "Debug",
            "Vector2",
            "Color",
            "Rotation",
            "ForwardOf",
            "RightOf",
            "UpOf",
            "Thing",
            "Behaviour",
            "List",
            "Random",
            "Distance",
            "Wait",
        ])
        .collect();
    let mut seen = BTreeSet::new();
    let mut name_ok = |what: &str, name: &str, say: &mut dyn FnMut(Option<NodeId>, String)| {
        let name = name.trim();
        if let Some(p) = names::name_problem(name) {
            say(None, format!("{what}: {p}"));
        } else if taken.contains(name) {
            say(
                None,
                format!("{what}: {name} is a name every behaviour already has. Pick another."),
            );
        } else if !seen.insert(name.to_owned()) || b.field(name).is_some() {
            say(
                None,
                format!(
                    "{what}: two things here are called {name}. C# needs each name to be different."
                ),
            );
        }
    };
    for m in &b.methods {
        name_ok("Method", &m.name, &mut say);
        let mut params = BTreeSet::new();
        for p in &m.params {
            if let Some(e) = names::name_problem(p.name.trim()) {
                say(None, format!("{}: parameter {e}", m.name.trim()));
            } else if !params.insert(p.name.trim().to_owned()) {
                say(
                    None,
                    format!(
                        "{} has two parameters called {}.",
                        m.name.trim(),
                        p.name.trim()
                    ),
                );
            }
        }
        let boxes = b
            .graph
            .nodes()
            .iter()
            .filter(|n| n.kind.op == Op::Method && n.kind.name.trim() == m.name.trim())
            .count();
        if boxes > 1 {
            say(
                None,
                format!(
                    "There are {boxes} Method boxes for {}. Keep one: a C# class has each method once.",
                    m.name.trim()
                ),
            );
        }
    }
    for e in &b.enums {
        name_ok("Enum", &e.name, &mut say);
        let mut vals = BTreeSet::new();
        if e.values.is_empty() {
            say(
                None,
                format!("{} has no values. Add at least one.", e.name.trim()),
            );
        }
        for v in &e.values {
            if !names::is_csharp_name(v.trim()) {
                say(
                    None,
                    format!(
                        "{}: {} can't be a value's name. Use letters, digits and _.",
                        e.name.trim(),
                        v.trim()
                    ),
                );
            } else if !vals.insert(v.trim().to_owned()) {
                say(
                    None,
                    format!("{} has two values called {}.", e.name.trim(), v.trim()),
                );
            }
        }
    }
    for (i, st) in b.structs.iter().enumerate() {
        name_ok("Struct", &st.name, &mut say);
        let mut fields = BTreeSet::new();
        for f in &st.fields {
            if let Some(p) = names::name_problem(f.name.trim()) {
                say(None, format!("{}: field {p}", st.name.trim()));
            } else if !fields.insert(f.name.trim().to_owned()) {
                say(
                    None,
                    format!(
                        "{} has two fields called {}.",
                        st.name.trim(),
                        f.name.trim()
                    ),
                );
            }
            if f.kind == PinKind::Struct(i as u8) {
                say(
                    None,
                    format!(
                        "{} can't hold a {} inside itself: C# refuses that (CS0523). Use a List of them instead.",
                        st.name.trim(),
                        st.name.trim()
                    ),
                );
            }
        }
    }
    for n in b.graph.nodes() {
        let k = &n.kind;
        let id = Some(n.id);
        match k.op {
            Op::Call | Op::Method => match b.method(&k.name) {
                None => say(
                    id,
                    format!(
                        "There is no method called {}. Add it under Methods in the Inspector, or pick one.",
                        k.name.trim()
                    ),
                ),
                Some(m)
                    if k.op == Op::Call
                        && !b.graph.nodes().iter().any(|x| {
                            x.kind.op == Op::Method && x.kind.name.trim() == m.name.trim()
                        }) =>
                {
                    say(
                        id,
                        format!(
                            "{} has no Method box yet, so it has nothing to run. Add one from Methods.",
                            m.name.trim()
                        ),
                    );
                }
                _ => {}
            },
            Op::EnumValue if !matches!(k.ty, Some(PinKind::Enum(_))) => {
                say(
                    id,
                    "Add an enum under Enums in the Inspector, then pick it here.".into(),
                );
            }
            Op::NewStruct | Op::FromJson if !matches!(k.ty, Some(PinKind::Struct(_))) => {
                say(
                    id,
                    "Add a struct under Structs in the Inspector, then pick it here.".into(),
                );
            }
            Op::ToJson if !matches!(t.box_kind(n.id), PinKind::Struct(_)) => {
                say(id, "To JSON needs one of your structs linked in.".into());
            }
            Op::StructFields if !matches!(t.box_kind(n.id), PinKind::Struct(_)) => {
                say(id, "Fields of needs one of your structs linked in.".into());
            }
            Op::SetStructField => match t.box_kind(n.id) {
                PinKind::Struct(_) if k.pins.is_empty() => {
                    say(id, "This struct has no fields to set.".into())
                }
                PinKind::Struct(_) => {}
                other => say(
                    id,
                    format!(
                        "Set field works on a variable that holds one of your structs, and {} is a {}.",
                        k.name.trim(),
                        b.type_name(other)
                    ),
                ),
            },
            Op::Switch => {
                let kind = t.box_kind(n.id);
                if !matches!(
                    kind,
                    PinKind::Int | PinKind::Text | PinKind::Char | PinKind::Enum(_)
                ) {
                    say(
                        id,
                        format!(
                            "Switch works on int, string, char and your enums, and this is a {}. Use If for anything else.",
                            b.type_name(kind)
                        ),
                    );
                }
                let mut seen = Vec::new();
                for c in &k.cases {
                    if seen.contains(c) {
                        say(
                            id,
                            format!(
                                "Two cases are {}: C# needs each case once (CS0152).",
                                c.text()
                            ),
                        );
                        break;
                    }
                    seen.push(c.clone());
                }
            }
            _ => {}
        }
    }
    out
}

/// Fields C# wouldn't accept.
fn field_issues(b: &Behaviour) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for f in &b.fields {
        let name = f.name.trim();
        if let Some(p) = names::name_problem(name) {
            out.push(Issue {
                node: None,
                message: format!("Field: {p}"),
            });
        } else if !seen.insert(name.to_owned()) {
            out.push(Issue {
                node: None,
                message: format!(
                    "Two fields are called {name}. C# needs each field's name to be different."
                ),
            });
        }
    }
    out
}
