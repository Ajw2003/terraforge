//! Show as C#: any behaviour written as the C# that does the same, with the
//! same words, so a graph teaches C#. Each line remembers the box it came
//! from, so the editor can show them side by side.

use std::collections::BTreeMap;

use tf_graph::{Graph, InPin, NodeId, OutPin};

use crate::node::{Behaviour, LogicNode, ThingRef, Value, trim};
use crate::vocab::{Op, PinKind};

mod phones;

/// One line of C#, and the box it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub node: Option<NodeId>,
}

/// The behaviour as C# lines.
pub fn lines(b: &Behaviour) -> Vec<Line> {
    let mut w = Writer {
        graph: &b.graph,
        out: Vec::new(),
        depth: 0,
        loops: 0,
    };
    let class = class_name(&b.name);
    w.line(None, "using TerraForge;".into());
    w.line(None, String::new());
    w.line(
        None,
        format!(
            "// Made from the Logic graph \"{}\": the same rules, written in C#.",
            b.name.replace('"', "'")
        ),
    );
    w.line(None, format!("public class {class} : Behaviour"));
    w.open();
    // One method for each kind of event, in the order of the word list.
    let mut by_op: BTreeMap<Op, Vec<NodeId>> = BTreeMap::new();
    for n in b.graph.nodes() {
        if n.kind.op.is_event() {
            by_op.entry(n.kind.op).or_default().push(n.id);
        }
    }
    let mut first = true;
    for (op, nodes) in by_op {
        if !first {
            w.line(None, String::new());
        }
        first = false;
        let waits = nodes
            .iter()
            .any(|n| w.chain_waits(OutPin { node: *n, pin: 0 }));
        let asyn = if waits { "async " } else { "" };
        let (params, filter) = match op {
            Op::PlayStarts => ("", None),
            Op::EveryStep => ("float seconds", None),
            Op::KeyPressed | Op::KeyReleased => ("string key", Some("key")),
            Op::SomethingEnters | Op::SomethingLeaves | Op::SomethingTouches => {
                ("Thing other", None)
            }
            Op::TimerEnds => ("string timer", Some("timer")),
            Op::MessageArrives => ("string message", Some("message")),
            Op::ButtonPressed => ("string button", Some("button")),
            op if op.is_phone() => phones::params(op),
            _ => ("", None),
        };
        w.line(
            nodes.first().copied(),
            format!("{asyn}void {}({params})", op.word().csharp),
        );
        w.open();
        for n in nodes {
            match filter {
                Some(param) => {
                    let name = b
                        .graph
                        .node(n)
                        .map_or(String::new(), |x| x.kind.name.trim().to_owned());
                    w.line(Some(n), format!("if ({param} == {})", string(&name)));
                    w.open();
                    w.chain(n, OutPin { node: n, pin: 0 });
                    w.close();
                }
                None => w.chain(n, OutPin { node: n, pin: 0 }),
            }
        }
        w.close();
    }
    w.close();
    w.out
}

/// The behaviour as one C# text.
pub fn text(b: &Behaviour) -> String {
    let mut s = String::new();
    for l in lines(b) {
        s.push_str(&l.text);
        s.push('\n');
    }
    s
}

/// A C# class name from a behaviour's name: "Door opener" becomes `DoorOpener`.
pub fn class_name(name: &str) -> String {
    let mut out = String::new();
    for word in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut cs = word.chars();
        if let Some(c) = cs.next() {
            out.push(c.to_ascii_uppercase());
            out.extend(cs);
        }
    }
    if out.is_empty() {
        out = "MyRules".into();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert_str(0, "Rules");
    }
    out
}

/// Text as a C# string.
fn string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn number(n: f32) -> String {
    format!("{}f", trim(n))
}

struct Writer<'a> {
    graph: &'a Graph<LogicNode>,
    out: Vec<Line>,
    depth: usize,
    loops: usize,
}

impl Writer<'_> {
    fn line(&mut self, node: Option<NodeId>, text: String) {
        let pad = "    ".repeat(self.depth);
        let text = if text.is_empty() {
            text
        } else {
            format!("{pad}{text}")
        };
        self.out.push(Line { text, node });
    }

    fn open(&mut self) {
        self.line(None, "{".into());
        self.depth += 1;
    }

    fn close(&mut self) {
        self.depth = self.depth.saturating_sub(1);
        self.line(None, "}".into());
    }

    /// The boxes a flow pin goes on to, in link order.
    fn next(&self, out: OutPin) -> Vec<NodeId> {
        self.graph
            .links()
            .iter()
            .filter(|l| l.from == out && l.to.pin == 0)
            .map(|l| l.to.node)
            .filter(|n| self.graph.node(*n).is_some_and(|n| n.kind.op.takes_flow()))
            .collect()
    }

    fn chain_waits(&self, out: OutPin) -> bool {
        self.next(out).into_iter().any(|n| {
            let Some(node) = self.graph.node(n) else {
                return false;
            };
            node.kind.op == Op::Wait
                || (0..node.kind.op.word().outputs.len())
                    .any(|p| self.chain_waits(OutPin { node: n, pin: p }))
        })
    }

    /// Write every box that `out` goes on to, and what follows them.
    fn chain(&mut self, event: NodeId, out: OutPin) {
        for n in self.next(out) {
            self.statement(event, n);
        }
    }

    fn statement(&mut self, event: NodeId, id: NodeId) {
        let Some(node) = self.graph.node(id) else {
            return;
        };
        let k = &node.kind;
        let arg = |w: &Self, pin| w.expr(event, id, pin);
        let then = OutPin { node: id, pin: 0 };
        match k.op {
            Op::MoveBy | Op::SetPosition => {
                let s = format!(
                    "{}({}, {});",
                    k.op.word().csharp,
                    arg(self, 1),
                    arg(self, 2)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::Push => {
                let s = format!(
                    "Push({}, {}, {});",
                    arg(self, 1),
                    arg(self, 2),
                    arg(self, 3)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::ShowText => {
                let s = format!("ShowText({});", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::SendMessage => {
                self.line(Some(id), format!("SendMessage({});", string(k.name.trim())));
                self.chain(event, then);
            }
            Op::ShowScreen | Op::HideScreen => {
                let call = k.op.word().csharp;
                self.line(Some(id), format!("{call}({});", string(k.name.trim())));
                self.chain(event, then);
            }
            Op::StartTimer => {
                let s = format!("StartTimer({}, {});", string(k.name.trim()), arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::StopPlay => self.line(Some(id), "StopPlay();".into()),
            Op::SetVariable | Op::ChangeVariable => {
                let sign = if k.op == Op::SetVariable { "=" } else { "+=" };
                let s = format!("Vars[{}] {sign} {};", string(k.name.trim()), arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::If => {
                let cond = arg(self, 1);
                self.line(Some(id), format!("if ({cond})"));
                self.open();
                self.chain(event, OutPin { node: id, pin: 0 });
                self.close();
                let no = OutPin { node: id, pin: 1 };
                if !self.next(no).is_empty() {
                    self.line(Some(id), "else".into());
                    self.open();
                    self.chain(event, no);
                    self.close();
                }
            }
            Op::Repeat => {
                let times = arg(self, 1);
                let names = ["i", "j", "k"];
                let v = names
                    .get(self.loops)
                    .map_or_else(|| format!("i{}", self.loops), |s| (*s).to_owned());
                self.loops += 1;
                self.line(Some(id), format!("for (int {v} = 0; {v} < {times}; {v}++)"));
                self.open();
                self.chain(event, OutPin { node: id, pin: 0 });
                self.close();
                self.loops -= 1;
                self.chain(event, OutPin { node: id, pin: 1 });
            }
            Op::Wait => {
                let s = format!("await Wait({});", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::BuzzPhone => {
                let s = format!(
                    "BuzzPhone({}, {}, {});",
                    arg(self, 1),
                    arg(self, 2),
                    arg(self, 3)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::RecentrePhone => {
                let s = format!("RecentrePhone({});", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            _ => {}
        }
    }

    /// The C# for input `pin` of box `id`.
    fn expr(&self, event: NodeId, id: NodeId, pin: usize) -> String {
        let Some(node) = self.graph.node(id) else {
            return "default".into();
        };
        match self.graph.source(InPin { node: id, pin }) {
            None => {
                let want = node
                    .kind
                    .op
                    .word()
                    .inputs
                    .get(pin)
                    .map_or(PinKind::Number, |p| p.kind);
                let v = node
                    .kind
                    .values
                    .get(pin)
                    .cloned()
                    .flatten()
                    .or_else(|| Value::default_for(want));
                v.map_or_else(|| "default".into(), |v| literal(&v))
            }
            Some(from) => self.value(event, from),
        }
    }

    fn value(&self, event: NodeId, from: OutPin) -> String {
        let Some(src) = self.graph.node(from.node) else {
            return "default".into();
        };
        let k = &src.kind;
        if k.op.is_event() {
            if from.node != event {
                return "default /* only known in its own chain */".into();
            }
            return match k.op {
                Op::EveryStep => "seconds".into(),
                op if op.is_phone() => phones::event_value(op, from.pin),
                _ => "other".into(),
            };
        }
        let a = |p| self.expr(event, from.node, p);
        match k.op {
            Op::Number | Op::YesNo | Op::Text => k
                .constant
                .as_ref()
                .map_or_else(|| "default".into(), literal),
            Op::MakePosition => format!("new Position({}, {}, {})", a(0), a(1), a(2)),
            Op::Me => "Me".into(),
            Op::ThePlayer => "Player".into(),
            Op::PositionOf => format!("PositionOf({})", a(0)),
            Op::Distance => format!("Distance({}, {})", a(0), a(1)),
            Op::IsPlayer => format!("IsPlayer({})", a(0)),
            Op::Add
            | Op::Subtract
            | Op::Multiply
            | Op::Divide
            | Op::IsMore
            | Op::IsLess
            | Op::IsEqual
            | Op::And
            | Op::Or => {
                format!("({} {} {})", a(0), k.op.word().csharp, a(1))
            }
            Op::Not => format!("!{}", a(0)),
            Op::Random => format!("Random({}, {})", a(0), a(1)),
            Op::SecondsPlayed => "SecondsPlayed".into(),
            Op::GetVariable => format!("Vars[{}]", string(k.name.trim())),
            op if op.is_phone() => phones::value(self, event, from),
            _ => "default".into(),
        }
    }
}

fn literal(v: &Value) -> String {
    match v {
        Value::Number(n) => number(*n),
        Value::YesNo(b) => b.to_string(),
        Value::Text(t) => string(t),
        Value::Position([x, y, z]) => format!(
            "new Position({}, {}, {})",
            number(*x),
            number(*y),
            number(*z)
        ),
        Value::Thing(ThingRef::Me) => "Me".into(),
        Value::Thing(ThingRef::Player) => "Player".into(),
        Value::Thing(_) => "null".into(),
    }
}
