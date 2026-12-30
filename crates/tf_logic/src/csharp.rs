//! Show as C#: any behaviour written as the C# that does the same, with the
//! same words, so a graph teaches C#. Each line remembers the box it came
//! from, so the editor can show them side by side.

use std::collections::BTreeMap;

use tf_graph::{Graph, InPin, NodeId, OutPin};

use crate::node::{Behaviour, Field, LogicNode, ThingRef, Value, trim, trim_double};
use crate::types::{Typing, VarRef};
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
    let mut w = Writer::new(b);
    let class = class_name(&b.name);
    let uses_lists = b.fields.iter().any(|f| matches!(f.kind, PinKind::List(_)))
        || b.graph.nodes().iter().any(|n| {
            matches!(w.typing.box_kind(n.id), PinKind::List(_))
                && (n.kind.op.follows_links() || n.kind.op == Op::LocalVariable)
        });
    if uses_lists {
        w.line(None, "using System.Collections.Generic;".into());
    }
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
    // Fields first, as C# style puts them: they last as long as the thing.
    // Your own types, inside the class so two behaviours can each have one
    // of the same name.
    for e in &b.enums {
        w.line(
            None,
            format!(
                "public enum {} {{ {} }}",
                e.name.trim(),
                e.values.join(", ")
            ),
        );
    }
    for st in &b.structs {
        w.line(None, format!("public struct {}", st.name.trim()));
        w.open();
        for f in &st.fields {
            w.line(
                None,
                format!("public {} {};", b.type_name(f.kind), f.name.trim()),
            );
        }
        w.close();
    }
    if !b.enums.is_empty() || !b.structs.is_empty() {
        w.line(None, String::new());
    }
    for f in &b.fields {
        w.line(None, field_line(b, f));
    }
    if !b.fields.is_empty() {
        w.line(None, String::new());
    }
    // One method for each kind of event, in the order of the word list.
    let mut by_op: BTreeMap<Op, Vec<NodeId>> = BTreeMap::new();
    for n in b.graph.nodes() {
        if n.kind.op.is_event() && n.kind.op != Op::Method {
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
        let (params, filter) = event_params(op);
        w.line(
            nodes.first().copied(),
            format!("{asyn}void {}({params})", op.word().csharp),
        );
        w.open();
        w.calls.clear();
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
    // Your own methods, each from its Method box.
    for m in &b.methods {
        let Some(n) = b
            .graph
            .nodes()
            .iter()
            .find(|n| n.kind.op == Op::Method && n.kind.name.trim() == m.name.trim())
        else {
            continue;
        };
        if !first {
            w.line(None, String::new());
        }
        first = false;
        w.line(Some(n.id), method_line(b, m));
        w.open();
        w.calls.clear();
        w.chain(n.id, OutPin { node: n.id, pin: 0 });
        w.close();
    }
    w.close();
    w.out
}

/// An event method's parameters, and the one an `if` checks the box's
/// name against.
fn event_params(op: Op) -> (&'static str, Option<&'static str>) {
    match op {
        Op::PlayStarts | Op::WhenMade | Op::WhenShown | Op::WhenHidden | Op::WhenDestroyed => {
            ("", None)
        }
        Op::EveryStep | Op::EveryFrame | Op::AfterEveryStep => ("float seconds", None),
        Op::KeyPressed | Op::KeyReleased => ("string key", Some("key")),
        Op::SomethingEnters | Op::SomethingLeaves | Op::SomethingStopsTouching => {
            ("Thing other", None)
        }
        Op::SomethingTouches => ("Thing other, Touch touch", None),
        Op::TimerEnds => ("string timer", Some("timer")),
        Op::ClipEnds => ("string clip", Some("clip")),
        Op::MessageArrives => ("string message, float value", Some("message")),
        Op::ButtonPressed => ("string button", Some("button")),
        op if op.is_phone() => phones::params(op),
        _ => ("", None),
    }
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
    b: &'a Behaviour,
    typing: Typing,
    out: Vec<Line>,
    depth: usize,
    loops: usize,
    /// The counter's name for each Repeat being written (i, j, k), and the
    /// item's for each For each (item, item2).
    loop_vars: BTreeMap<NodeId, String>,
    /// For eaches being written, inside one another.
    eaches: usize,
    /// The local each Call box keeps its Result in, in the method being
    /// written: `bonusResult`.
    calls: BTreeMap<NodeId, String>,
}

impl<'a> Writer<'a> {
    fn new(b: &'a Behaviour) -> Self {
        Self {
            graph: &b.graph,
            b,
            typing: Typing::of(b),
            out: Vec::new(),
            depth: 0,
            loops: 0,
            loop_vars: BTreeMap::new(),
            eaches: 0,
            calls: BTreeMap::new(),
        }
    }

    /// The C# name of the variable a box means.
    fn var_name(&self, id: NodeId, fallback: &str) -> String {
        match self.typing.refs.get(&id) {
            Some(VarRef::Field(i)) => self
                .b
                .fields
                .get(*i)
                .map_or_else(|| fallback.trim().to_owned(), |f| f.name.clone()),
            _ => fallback.trim().to_owned(),
        }
    }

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
            matches!(node.kind.op, Op::Wait | Op::WaitUntil)
                || (0..node.kind.outputs().len())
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
            Op::SetRotation | Op::LookAt | Op::SetSize => {
                let s = format!(
                    "{}({}, {});",
                    k.op.word().csharp,
                    arg(self, 1),
                    arg(self, 2)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::MakeCopy => {
                let call = format!(
                    "Instantiate({}, {}, {})",
                    arg(self, 1),
                    arg(self, 2),
                    arg(self, 3)
                );
                let used = self
                    .graph
                    .links()
                    .iter()
                    .any(|l| l.from == OutPin { node: id, pin: 1 });
                if used {
                    let taken = self
                        .calls
                        .values()
                        .filter(|v| v.starts_with("copy"))
                        .count();
                    let v = if taken == 0 {
                        "copy".to_string()
                    } else {
                        format!("copy{}", taken + 1)
                    };
                    self.calls.insert(id, v.clone());
                    self.line(Some(id), format!("Thing {v} = {call};"));
                } else {
                    self.line(Some(id), format!("{call};"));
                }
                self.chain(event, then);
            }
            Op::CallOn => {
                let args: Vec<String> = (2..k.inputs().len()).map(|p| arg(self, p)).collect();
                let (class, method) = (k.name.trim(), k.member.trim());
                let call = if class.is_empty() || method.is_empty() {
                    "default /* pick a behaviour and a method */".to_owned()
                } else {
                    format!(
                        "{}.Get<{class}>().{method}({})",
                        arg(self, 1),
                        args.join(", ")
                    )
                };
                let used = self
                    .graph
                    .links()
                    .iter()
                    .any(|l| l.from == OutPin { node: id, pin: 1 });
                match k.returns {
                    Some(r) if used => {
                        let base = format!("{}Result", crate::names::lower_first(method));
                        let taken = self.calls.values().filter(|v| v.starts_with(&base)).count();
                        let v = if taken == 0 {
                            base
                        } else {
                            format!("{base}{}", taken + 1)
                        };
                        self.calls.insert(id, v.clone());
                        let s = format!("{} {v} = {call};", self.b.type_name(r));
                        self.line(Some(id), s);
                    }
                    _ => self.line(Some(id), format!("{call};")),
                }
                self.chain(event, then);
            }
            Op::SaveInt | Op::SaveFloat | Op::SaveString => {
                let s = format!(
                    "{}({}, {});",
                    k.op.word().csharp,
                    arg(self, 1),
                    arg(self, 2)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::DeleteSaved => {
                let s = format!("PlayerPrefs.DeleteKey({});", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::LoadScene => {
                let s = format!("SceneManager.LoadScene({});", string(k.name.trim()));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::DeleteAllSaved => {
                self.line(Some(id), "PlayerPrefs.DeleteAll();".into());
                self.chain(event, then);
            }
            Op::SetGameSpeed => {
                let s = format!("Time.timeScale = {};", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::SetLayer => {
                let s = format!("{}.layer = {};", arg(self, 1), arg(self, 2));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::IgnoreLayers => {
                let s = format!(
                    "Physics.IgnoreLayerCollision({}, {}, {});",
                    arg(self, 1),
                    arg(self, 2),
                    arg(self, 3)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::SetVelocity | Op::SetSpin | Op::UseGravity => {
                let field = match k.op {
                    Op::SetVelocity => "linearVelocity",
                    Op::SetSpin => "angularVelocity",
                    _ => "useGravity",
                };
                let s = format!("{}.Rigidbody.{field} = {};", arg(self, 1), arg(self, 2));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::AddForce => {
                let mode = tf_physics::ForceMode::named(&k.name).map_or_else(
                    || "default /* pick a mode */".to_owned(),
                    |m| format!("ForceMode.{}", m.name()),
                );
                let s = format!(
                    "{}.Rigidbody.AddForce({}, {mode});",
                    arg(self, 1),
                    arg(self, 2)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::WalkPlayer => {
                let taken = self
                    .calls
                    .values()
                    .filter(|v| v.starts_with("moved"))
                    .count();
                let base = if taken == 0 {
                    "moved".to_string()
                } else {
                    format!("moved{}", taken + 1)
                };
                self.calls.insert(id, base.clone());
                let s = format!(
                    "Vector2 {base} = Player.Move({}, {});",
                    arg(self, 1),
                    arg(self, 2)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::SetPlayerFacing | Op::SetAnimationSpeed => {
                let s = format!("{} {};", k.op.word().csharp, arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::PlayAnimation => {
                let s = format!("Animator.CrossFade({}, {});", arg(self, 1), arg(self, 2));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::CastRay => {
                let taken = self.calls.values().filter(|v| v.starts_with("ray")).count();
                let base = if taken == 0 {
                    "ray".to_string()
                } else {
                    format!("ray{}", taken + 1)
                };
                self.calls.insert(id, base.clone());
                let mask = if self.given(id, 4, tf_physics::DEFAULT_RAYCAST as i32) {
                    format!(", {}", arg(self, 4))
                } else {
                    String::new()
                };
                let s = format!(
                    "bool {base}Hit = Physics.Raycast({}, {}, out RaycastHit {base}Info, {}{mask});",
                    arg(self, 1),
                    arg(self, 2),
                    arg(self, 3)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::SetFieldOf => {
                let s = format!("{} = {};", reach(k, || arg(self, 1)), arg(self, 2));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::AttachTo => {
                let s = format!("AttachTo({}, {});", arg(self, 1), arg(self, 2));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::Detach => {
                let s = format!("Detach({});", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::Turn => {
                let s = format!(
                    "Turn({}, {}, {}, {});",
                    arg(self, 1),
                    arg(self, 2),
                    arg(self, 3),
                    arg(self, 4)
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
            Op::SendMessageTo => {
                let s = format!(
                    "{}.SendMessage({}, {});",
                    arg(self, 1),
                    string(k.name.trim()),
                    arg(self, 2)
                );
                self.line(Some(id), s);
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
            Op::Destroy => {
                self.line(Some(id), format!("Destroy({});", arg(self, 1)));
                self.chain(event, then);
            }
            Op::Hide | Op::Show => {
                let on = if k.op == Op::Show { "true" } else { "false" };
                self.line(Some(id), format!("SetActive({}, {on});", arg(self, 1)));
                self.chain(event, then);
            }
            Op::PlaySound | Op::PlaySoundLooping | Op::StopSound => {
                let s = format!("{}({});", k.op.word().csharp, string(k.name.trim()));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::PlayClip => {
                let s = format!("PlayClip({});", string(k.name.trim()));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::CrossfadeClip => {
                let s = format!(
                    "CrossFadeClip({}, {});",
                    string(k.name.trim()),
                    arg(self, 1)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::PlayEffect => {
                let s = format!(
                    "PlayEffect({}, {}, {});",
                    string(k.name.trim()),
                    arg(self, 1),
                    arg(self, 2)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::StopEffects => {
                self.line(Some(id), format!("StopEffects({});", arg(self, 1)));
                self.chain(event, then);
            }
            Op::SetColour => {
                let s = format!("SetColor({}, {});", arg(self, 1), arg(self, 2));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::SetSunColour | Op::SetSunBrightness => {
                let s = format!("{}({});", k.op.word().csharp, arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::StopClip => {
                self.line(Some(id), "StopClip();".into());
                self.chain(event, then);
            }
            Op::SetClipSpeed => {
                self.line(Some(id), format!("SetClipSpeed({});", arg(self, 1)));
                self.chain(event, then);
            }
            Op::SetSoundVolume | Op::SetSoundPitch => {
                let s = format!(
                    "{}({}, {});",
                    k.op.word().csharp,
                    string(k.name.trim()),
                    arg(self, 1)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::LocalVariable => {
                let ty = self.b.type_name(k.ty.unwrap_or(PinKind::Number));
                let s = format!("{ty} {} = {};", k.name.trim(), arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::SetVariable | Op::ChangeVariable | Op::TakeFromVariable => {
                let sign = match k.op {
                    Op::SetVariable => "=",
                    Op::ChangeVariable => "+=",
                    _ => "-=",
                };
                let name = self.var_name(id, &k.name);
                let s = format!("{name} {sign} {};", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::CountUp | Op::CountDown => {
                let name = self.var_name(id, &k.name);
                self.line(Some(id), format!("{name}{};", k.op.word().csharp));
                self.chain(event, then);
            }
            Op::If => self.write_if(event, id, "if"),
            Op::While => {
                let cond = arg(self, 1);
                self.line(Some(id), format!("while ({cond})"));
                self.open();
                self.chain(event, OutPin { node: id, pin: 0 });
                self.close();
                self.chain(event, OutPin { node: id, pin: 1 });
            }
            Op::ForEach => {
                let list = arg(self, 1);
                let ty = self
                    .b
                    .type_name(crate::types::item_of(self.typing.box_kind(id)));
                self.eaches += 1;
                let v = if self.eaches == 1 {
                    "item".to_owned()
                } else {
                    format!("item{}", self.eaches)
                };
                self.line(Some(id), format!("foreach ({ty} {v} in {list})"));
                self.loop_vars.insert(id, v);
                self.open();
                self.chain(event, OutPin { node: id, pin: 0 });
                self.close();
                self.loop_vars.remove(&id);
                self.eaches -= 1;
                self.chain(event, OutPin { node: id, pin: 1 });
            }
            Op::Break => self.line(Some(id), "break;".into()),
            Op::Continue => self.line(Some(id), "continue;".into()),
            Op::ListAdd | Op::ListRemove => {
                let s = format!("{}{}({});", arg(self, 1), k.op.word().csharp, arg(self, 2));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::ListInsert => {
                let s = format!(
                    "{}.Insert({}, {});",
                    arg(self, 1),
                    arg(self, 2),
                    arg(self, 3)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::ListRemoveAt => {
                let s = format!("{}.RemoveAt({});", arg(self, 1), arg(self, 2));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::Return => {
                if k.returns.is_some() {
                    let s = format!("return {};", arg(self, 1));
                    self.line(Some(id), s);
                } else {
                    self.line(Some(id), "return;".into());
                }
            }
            Op::Call => {
                let args: Vec<String> = (1..k.inputs().len()).map(|p| arg(self, p)).collect();
                let call = format!("{}({})", k.name.trim(), args.join(", "));
                let used = self
                    .graph
                    .links()
                    .iter()
                    .any(|l| l.from == OutPin { node: id, pin: 1 });
                match k.returns {
                    Some(r) if used => {
                        let base = format!("{}Result", crate::names::lower_first(k.name.trim()));
                        let taken = self.calls.values().filter(|v| v.starts_with(&base)).count();
                        let v = if taken == 0 {
                            base
                        } else {
                            format!("{base}{}", taken + 1)
                        };
                        self.calls.insert(id, v.clone());
                        let s = format!("{} {v} = {call};", self.b.type_name(r));
                        self.line(Some(id), s);
                    }
                    _ => self.line(Some(id), format!("{call};")),
                }
                self.chain(event, then);
            }
            Op::Switch => {
                let s = format!("switch ({})", arg(self, 1));
                self.line(Some(id), s);
                self.open();
                for (i, c) in k.cases.iter().enumerate() {
                    self.line(Some(id), format!("case {}:", literal_in(Some(self.b), c)));
                    self.depth += 1;
                    self.chain(event, OutPin { node: id, pin: i });
                    self.line(Some(id), "break;".into());
                    self.depth -= 1;
                }
                let default = OutPin {
                    node: id,
                    pin: k.cases.len(),
                };
                if !self.next(default).is_empty() {
                    self.line(Some(id), "default:".into());
                    self.depth += 1;
                    self.chain(event, default);
                    self.line(Some(id), "break;".into());
                    self.depth -= 1;
                }
                self.close();
            }
            Op::SetStructField => {
                let s = format!(
                    "{}.{} = {};",
                    self.var_name(id, &k.name),
                    k.member.trim(),
                    arg(self, 1)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::DebugLog => {
                let s = format!("Debug.Log({});", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::ListSort | Op::ListReverse => {
                let s = format!("{}{}();", arg(self, 1), k.op.word().csharp);
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::ListClear => {
                let s = format!("{}.Clear();", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::SetItem => {
                let s = format!("{}[{}] = {};", arg(self, 1), arg(self, 2), arg(self, 3));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::Repeat => {
                let times = arg(self, 1);
                let names = ["i", "j", "k"];
                let v = names
                    .get(self.loops)
                    .map_or_else(|| format!("i{}", self.loops), |s| (*s).to_owned());
                self.loops += 1;
                self.line(Some(id), format!("for (int {v} = 0; {v} < {times}; {v}++)"));
                self.loop_vars.insert(id, v);
                self.open();
                self.chain(event, OutPin { node: id, pin: 0 });
                self.close();
                self.loop_vars.remove(&id);
                self.loops -= 1;
                self.chain(event, OutPin { node: id, pin: 1 });
            }
            Op::Wait => {
                let s = format!("await Wait({});", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::WaitUntil => {
                let s = format!("await WaitUntil(() => {});", arg(self, 1));
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::StopWaiting => {
                self.line(Some(id), "StopAllCoroutines();".into());
                self.chain(event, then);
            }
            Op::StartRepeatingTimer => {
                let s = format!(
                    "StartRepeatingTimer({}, {}, {});",
                    string(k.name.trim()),
                    arg(self, 1),
                    arg(self, 2)
                );
                self.line(Some(id), s);
                self.chain(event, then);
            }
            Op::StopTimer => {
                self.line(Some(id), format!("StopTimer({});", string(k.name.trim())));
                self.chain(event, then);
            }
            Op::SetRulesOn => {
                self.line(Some(id), format!("enabled = {};", arg(self, 1)));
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

    /// An If, and its No as `else`, or as `else if` when No goes on to
    /// just one more If, as C# writes a chain of choices.
    fn write_if(&mut self, event: NodeId, id: NodeId, word: &str) {
        let cond = self.expr(event, id, 1);
        self.line(Some(id), format!("{word} ({cond})"));
        self.open();
        self.chain(event, OutPin { node: id, pin: 0 });
        self.close();
        let no = OutPin { node: id, pin: 1 };
        match self.next(no).as_slice() {
            [] => {}
            [only] if self.graph.node(*only).is_some_and(|n| n.kind.op == Op::If) => {
                self.write_if(event, *only, "else if");
            }
            _ => {
                self.line(Some(id), "else".into());
                self.open();
                self.chain(event, no);
                self.close();
            }
        }
    }

    /// The C# for input `pin` of box `id`.
    /// Whether input `pin` of box `id` is linked, or set to a number other
    /// than C#'s `default` for that argument, so it must be written.
    fn given(&self, id: NodeId, pin: usize, default: i32) -> bool {
        self.graph.source(InPin { node: id, pin }).is_some()
            || self
                .graph
                .node(id)
                .and_then(|n| n.kind.values.get(pin))
                .and_then(Option::as_ref)
                .is_some_and(|v| v.int() != default)
    }

    fn expr(&self, event: NodeId, id: NodeId, pin: usize) -> String {
        let Some(node) = self.graph.node(id) else {
            return "default".into();
        };
        match self.graph.source(InPin { node: id, pin }) {
            None => {
                let want = self.typing.in_kind(self.graph, id, pin);
                let v = node
                    .kind
                    .values
                    .get(pin)
                    .cloned()
                    .flatten()
                    .map(|v| v.cast(want))
                    .or_else(|| Value::default_for(want));
                v.map_or_else(|| "default".into(), |v| literal_in(Some(self.b), &v))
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
                Op::Method => k
                    .pins
                    .get(from.pin.wrapping_sub(1))
                    .map_or_else(|| "default".into(), |p| p.name.trim().to_owned()),
                Op::EveryStep | Op::EveryFrame | Op::AfterEveryStep => "seconds".into(),
                Op::MessageArrives => "value".into(),
                Op::ClipEnds => "clip".into(),
                Op::SomethingTouches => match from.pin {
                    2 => "touch.point",
                    3 => "touch.normal",
                    4 => "touch.speed",
                    _ => "other",
                }
                .into(),
                op if op.is_phone() => phones::event_value(op, from.pin),
                _ => "other".into(),
            };
        }
        let a = |p| self.expr(event, from.node, p);
        let kind = self.typing.box_kind(from.node);
        match k.op {
            op if op.has_constant() => k
                .constant
                .as_ref()
                .map_or_else(|| "default".into(), |c| literal_in(Some(self.b), c)),
            Op::Repeat | Op::ForEach => match self.loop_vars.get(&from.node) {
                Some(v) if from.pin == 2 => v.clone(),
                _ => "default /* only inside its loop */".into(),
            },
            Op::NewList => format!("new {}()", self.b.type_name(kind)),
            Op::NewArray => {
                let ty = self.b.type_name(crate::types::item_of(kind));
                format!("new {ty}[{}]", a(0))
            }
            Op::ListCount => format!("{}.Count", a(0)),
            Op::ArrayLength => format!("{}.Length", a(0)),
            Op::ListContains | Op::ListIndexOf => {
                format!("{}{}({})", a(0), k.op.word().csharp, a(1))
            }
            Op::GetItem => format!("{}[{}]", a(0), a(1)),
            Op::MakePosition => format!("new Position({}, {}, {})", a(0), a(1), a(2)),
            Op::PositionParts => {
                let part = ["X", "Y", "Z"].get(from.pin).copied().unwrap_or("X");
                format!("{}.{part}", a(0))
            }
            Op::MakeVector2 => format!("new Vector2({}, {})", a(0), a(1)),
            Op::Vector2Parts => {
                let part = ["x", "y"].get(from.pin).copied().unwrap_or("x");
                format!("{}.{part}", a(0))
            }
            Op::MakeColor => format!("new Color({}, {}, {}, {})", a(0), a(1), a(2), a(3)),
            Op::ColorParts => {
                let part = ["r", "g", "b", "a"].get(from.pin).copied().unwrap_or("r");
                format!("{}.{part}", a(0))
            }
            // Position is TerraForge's own type, with capitals like X and
            // Length; Vector2 is Unity's, with x and magnitude.
            Op::VectorLength if kind == PinKind::Vector2 => format!("{}.magnitude", a(0)),
            Op::VectorLength => format!("{}.Length", a(0)),
            Op::Normalize if kind == PinKind::Vector2 => format!("{}.normalized", a(0)),
            Op::Normalize => format!("{}.Normalized", a(0)),
            Op::Dot => format!("{}.Dot({}, {})", kind.csharp(), a(0), a(1)),
            Op::Cross => format!("Position.Cross({}, {})", a(0), a(1)),
            Op::Lerp | Op::MoveTowards => {
                let ty = if kind.is_number() {
                    "Mathf"
                } else {
                    kind.csharp()
                };
                format!("{ty}.{}({}, {}, {})", k.op.word().csharp, a(0), a(1), a(2))
            }
            Op::Pi => "Mathf.PI".into(),
            Op::Rad2Deg => "Mathf.Rad2Deg".into(),
            Op::ClampLength => format!("Vector2.ClampMagnitude({}, {})", a(0), a(1)),
            Op::IsOnGround | Op::JumpSpeed | Op::PlayerFacing | Op::PlayingAnimation => {
                k.op.word().csharp.into()
            }
            Op::StrideOf => format!("Animator.Stride({})", a(0)),
            Op::WalkPlayer => self
                .calls
                .get(&from.node)
                .cloned()
                .unwrap_or_else(|| "default /* only after its Walk the player */".into()),
            op if op.word().group == crate::vocab::Group::Mathf => {
                let args: Vec<String> = (0..op.word().inputs.len()).map(a).collect();
                format!("{}({})", op.word().csharp, args.join(", "))
            }
            Op::TextLength => format!("{}.Length", a(0)),
            Op::ToUpper | Op::ToLower => format!("{}{}", a(0), k.op.word().csharp),
            Op::TextContains => format!("{}.Contains({})", a(0), a(1)),
            Op::Replace => format!("{}.Replace({}, {})", a(0), a(1), a(2)),
            Op::Substring => format!("{}.Substring({}, {})", a(0), a(1), a(2)),
            Op::TextWithValues => template(&k.name),
            Op::Call => self
                .calls
                .get(&from.node)
                .cloned()
                .unwrap_or_else(|| "default /* only after its Call */".into()),
            Op::CastRay => match self.calls.get(&from.node) {
                Some(base) => match from.pin {
                    1 => format!("{base}Hit"),
                    2 => format!("{base}Info.thing"),
                    3 => format!("{base}Info.point"),
                    4 => format!("{base}Info.normal"),
                    _ => format!("{base}Info.distance"),
                },
                None => "default /* only after its Ray */".into(),
            },
            Op::VelocityOf => format!("{}.Rigidbody.linearVelocity", a(0)),
            Op::SpinOf => format!("{}.Rigidbody.angularVelocity", a(0)),
            Op::MassOf => format!("{}.Rigidbody.mass", a(0)),
            Op::ThingsNear if self.given(from.node, 2, -1) => {
                format!("Physics.OverlapSphere({}, {}, {})", a(0), a(1), a(2))
            }
            Op::ThingsNear => format!("Physics.OverlapSphere({}, {})", a(0), a(1)),
            Op::LayerOf => format!("{}.layer", a(0)),
            Op::LayerNamed => format!(
                "LayerMask.NameToLayer({})",
                literal_in(None, &Value::Text(k.name.trim().to_owned()))
            ),
            Op::LayerMask => {
                let names: Vec<String> = k
                    .name
                    .split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(|n| literal_in(None, &Value::Text(n.to_owned())))
                    .collect();
                format!("LayerMask.GetMask({})", names.join(", "))
            }
            Op::CallOn => self
                .calls
                .get(&from.node)
                .cloned()
                .unwrap_or_else(|| "default /* only after its Call on */".into()),
            Op::MakeCopy => self
                .calls
                .get(&from.node)
                .cloned()
                .unwrap_or_else(|| "null /* only after its Make a copy */".into()),
            Op::EnumValue => k
                .constant
                .as_ref()
                .map_or_else(|| "default".into(), |c| literal_in(Some(self.b), c)),
            Op::NewStruct => {
                let name = self.b.type_name(kind);
                let parts: Vec<String> = k
                    .pins
                    .iter()
                    .enumerate()
                    .map(|(i, p)| format!("{} = {}", p.name.trim(), a(i)))
                    .collect();
                if parts.is_empty() {
                    format!("new {name}()")
                } else {
                    format!("new {name} {{ {} }}", parts.join(", "))
                }
            }
            Op::StructFields => {
                let field = k.pins.get(from.pin).map_or("field", |p| p.name.trim());
                format!("{}.{field}", a(0))
            }
            // A struct of your own has no ==, so C# compares it with Equals.
            Op::IsEqual if matches!(kind, PinKind::Struct(_)) => {
                format!("{}.Equals({})", a(0), a(1))
            }
            Op::IsNotEqual if matches!(kind, PinKind::Struct(_)) => {
                format!("!{}.Equals({})", a(0), a(1))
            }
            Op::Me => "Me".into(),
            Op::ThePlayer => "Player".into(),
            Op::Nobody => "null".into(),
            Op::PositionOf => format!("PositionOf({})", a(0)),
            Op::FieldOf => reach(k, || a(0)),
            Op::RotationOf | Op::SizeOf | Op::NameOf | Op::ParentOf => {
                format!("{}({})", k.op.word().csharp, a(0))
            }
            Op::Directions => {
                let f = ["ForwardOf", "RightOf", "UpOf"]
                    .get(from.pin)
                    .copied()
                    .unwrap_or("ForwardOf");
                format!("{f}({})", a(0))
            }
            Op::EveryCopyOf | Op::FindByName => {
                format!("{}({})", k.op.word().csharp, string(k.name.trim()))
            }
            Op::MakeRotation => format!("Rotation.Euler({}, {}, {})", a(0), a(1), a(2)),
            Op::RotationAngles => format!("{}.EulerAngles", a(0)),
            Op::TurnPosition | Op::CombineRotations => format!("({} * {})", a(0), a(1)),
            Op::LookRotation => format!("Rotation.LookRotation({})", a(0)),
            Op::Distance => format!("Distance({}, {})", a(0), a(1)),
            Op::IsPlayer => format!("IsPlayer({})", a(0)),
            // Position has Equals, not ==.
            Op::IsEqual if kind == PinKind::Position => format!("{}.Equals({})", a(0), a(1)),
            Op::IsNotEqual if kind == PinKind::Position => {
                format!("!{}.Equals({})", a(0), a(1))
            }
            Op::Add
            | Op::Subtract
            | Op::Multiply
            | Op::Divide
            | Op::Remainder
            | Op::Scale
            | Op::IsMore
            | Op::IsLess
            | Op::IsEqual
            | Op::IsNotEqual
            | Op::AtLeast
            | Op::AtMost
            | Op::And
            | Op::Or
            | Op::Join => {
                format!("({} {} {})", a(0), k.op.word().csharp, a(1))
            }
            Op::Negate => format!("(-{})", a(0)),
            Op::Not => format!("!{}", a(0)),
            Op::PickOne => format!("({} ? {} : {})", a(0), a(1), a(2)),
            Op::ToInt | Op::ToFloat | Op::ToDouble => {
                format!("({}{})", k.op.word().csharp, a(0))
            }
            Op::ToText => format!("{}.ToString()", a(0)),
            Op::ReadInt | Op::ReadFloat => format!("{}({})", k.op.word().csharp, a(0)),
            Op::Random => format!("Random({}, {})", a(0), a(1)),
            Op::SecondsPlayed => "SecondsPlayed".into(),
            Op::GameSpeed => "Time.timeScale".into(),
            Op::LoadInt | Op::LoadFloat | Op::LoadString => {
                format!("{}({}, {})", k.op.word().csharp, a(0), a(1))
            }
            Op::HasSaved => format!("PlayerPrefs.HasKey({})", a(0)),
            Op::ToJson => format!("JsonUtility.ToJson({})", a(0)),
            Op::SceneName => "SceneManager.GetActiveScene().name".into(),
            Op::IsSoundPlaying => format!("IsSoundPlaying({})", string(k.name.trim())),
            Op::IsClipPlaying => format!("IsClipPlaying({})", string(k.name.trim())),
            Op::FromJson => format!("JsonUtility.FromJson<{}>({})", self.b.type_name(kind), a(0)),
            Op::RulesOn => "enabled".into(),
            Op::IsKeyHeld | Op::KeyWentDown | Op::KeyWentUp => {
                let key = crate::input::key_code(&k.name)
                    .map_or_else(|| string(k.name.trim()), |c| format!("KeyCode.{c}"));
                format!("{}({key})", k.op.word().csharp)
            }
            Op::IsMouseButtonHeld => format!("Input.GetMouseButton({})", a(0)),
            Op::MousePosition | Op::MouseMovement => {
                format!("((Vector2){})", k.op.word().csharp)
            }
            Op::MouseWheel | Op::MoveInput => k.op.word().csharp.into(),
            Op::Axis
            | Op::AxisRaw
            | Op::IsInputButtonHeld
            | Op::InputButtonWentDown
            | Op::InputButtonWentUp => {
                format!("{}({})", k.op.word().csharp, string(k.name.trim()))
            }
            Op::GetVariable => self.var_name(from.node, &k.name),
            op if op.is_phone() => phones::value(self, event, from),
            _ => "default".into(),
        }
    }
}

/// A Text with values box as C#'s `$"Score: {score}"`.
fn template(t: &str) -> String {
    match crate::fill::parts(t) {
        Ok(parts) => {
            let mut body = String::new();
            for p in parts {
                match p {
                    crate::fill::Part::Text(x) => body.push_str(&crate::fill::csharp_text(&x)),
                    crate::fill::Part::Name(n) => {
                        body.push('{');
                        body.push_str(&n);
                        body.push('}');
                    }
                }
            }
            format!("${}", string(&body))
        }
        // Things to fix names the mistake; write the text as it is.
        Err(_) => string(t),
    }
}

/// Where Field of and Set field of reach: `enemy.Get<Enemy>().health`, or
/// `Enemy.count` for a shared (static) field, which needs no thing.
fn reach(k: &LogicNode, thing: impl FnOnce() -> String) -> String {
    let class = k.name.trim();
    let field = k.member.trim();
    if class.is_empty() || field.is_empty() {
        return "default /* pick a behaviour and a field */".into();
    }
    if k.shared {
        format!("{class}.{field}")
    } else {
        format!("{}.Get<{class}>().{field}", thing())
    }
}

/// A field as one C# line: `public float score = 0f;`.
pub fn field_line(b: &Behaviour, f: &Field) -> String {
    let access = if f.public { "public" } else { "private" };
    // A const is already static in C#, so a shared constant is just const.
    let konst = if f.constant {
        "const "
    } else if f.shared {
        "static "
    } else {
        ""
    };
    let name = f.name.trim();
    let ty = b.type_name(f.kind);
    if f.kind == PinKind::Thing {
        // C# can't start a field with Me or Player: set it in WhenPlayStarts.
        return format!("{access} {konst}{ty} {name};");
    }
    format!(
        "{access} {konst}{ty} {name} = {};",
        literal_in(Some(b), &f.start.cast(f.kind))
    )
}

/// The C# for one box on its own, for its hover note: an event's method,
/// an action's statement, or a value's expression. Variables are called
/// `score` and boxes use their starting values.
pub fn example(op: Op) -> String {
    let mut b = Behaviour::new("Example");
    let mut f = Field::new("score", PinKind::Number);
    f.public = true;
    b.fields.push(f);
    // Your own method, enum and struct, for the boxes that use them.
    b.methods.push(crate::defs::MethodDef {
        public: false,
        name: "Bonus".into(),
        params: vec![
            crate::defs::Param {
                name: "score".into(),
                kind: PinKind::Int,
            },
            crate::defs::Param {
                name: "times".into(),
                kind: PinKind::Number,
            },
        ],
        returns: Some(PinKind::Int),
    });
    b.enums.push(crate::defs::EnumDef {
        name: "Weapon".into(),
        values: vec!["Sword".into(), "Bow".into(), "Wand".into()],
    });
    b.structs.push(crate::defs::StructDef {
        name: "Enemy".into(),
        fields: vec![
            crate::defs::Param {
                name: "name".into(),
                kind: PinKind::Text,
            },
            crate::defs::Param {
                name: "health".into(),
                kind: PinKind::Int,
            },
        ],
    });
    b.fields.push(Field::new("boss", PinKind::Struct(0)));
    let mut node = LogicNode::new(op);
    if op.uses_variable() && op != Op::LocalVariable {
        node.name = if op == Op::SetStructField {
            "boss"
        } else {
            "score"
        }
        .into();
    }
    if matches!(op, Op::Method | Op::Call | Op::Return) {
        node.name = "Bonus".into();
    }
    // Another behaviour's method: an enemy's TakeDamage(int amount).
    if op == Op::CallOn {
        node.name = "Enemy".into();
        node.member = "TakeDamage".into();
        node.pins = vec![crate::defs::Param {
            name: "amount".into(),
            kind: PinKind::Int,
        }];
        node.repair();
    }
    // Another behaviour's field: an enemy's health.
    if crate::others::reaches_out(op) {
        node.name = "Enemy".into();
        node.member = "health".into();
        node.ty = Some(PinKind::Int);
    }
    let w = op.word();
    if op == Op::Method {
        return "int Bonus(int score, float times)".into();
    }
    let id = b.graph.add(node, [0.0, 0.0]);
    if op == Op::StructFields {
        let mut get = LogicNode::new(Op::GetVariable);
        get.name = "boss".into();
        let get = b.graph.add(get, [0.0, 0.0]);
        let _ = b.graph.connect(
            OutPin { node: get, pin: 0 },
            tf_graph::InPin { node: id, pin: 0 },
        );
    }
    b.sync_boxes();
    // List boxes read better on a named list: `scores.Add(0);`.
    if let Some(pin) = crate::types::container_pin(op) {
        let elem = crate::vocab::Elem::Int;
        let kind = if op == Op::ArrayLength {
            PinKind::Array(elem)
        } else {
            PinKind::List(elem)
        };
        b.fields.push(Field::new("scores", kind));
        let mut get = LogicNode::new(Op::GetVariable);
        get.name = "scores".into();
        let get = b.graph.add(get, [0.0, 0.0]);
        let _ = b.graph.connect(
            OutPin { node: get, pin: 0 },
            tf_graph::InPin { node: id, pin },
        );
    }
    if op.is_event() {
        let (params, _) = event_params(op);
        return format!("void {}({params})", w.csharp);
    }
    let mut writer = Writer::new(&b);
    if op.takes_flow() {
        writer.statement(id, id);
        return writer
            .out
            .first()
            .map(|l| l.text.trim().to_owned())
            .unwrap_or_default();
    }
    let outs = b.graph.node(id).map_or(0, |n| n.kind.outputs().len());
    let parts: Vec<String> = (0..outs)
        .map(|pin| writer.value(id, OutPin { node: id, pin }))
        .collect();
    parts.join(", ")
}

/// A value as C# writes it: `2.5f`, `3`, `true`, `"Hi"`, `'A'`.
pub fn literal(v: &Value) -> String {
    literal_in(None, v)
}

/// A value as C# writes it, with your own enums' and structs' names from
/// the behaviour: `Weapon.Bow`, `new Enemy { health = 50 }`.
/// A method's first line, as C# writes it: `int Bonus(int score, float times)`.
pub fn method_line(b: &Behaviour, m: &crate::MethodDef) -> String {
    let ret = m
        .returns
        .map_or_else(|| "void".to_owned(), |k| b.type_name(k));
    let params: Vec<String> = m
        .params
        .iter()
        .map(|p| format!("{} {}", b.type_name(p.kind), p.name.trim()))
        .collect();
    let access = if m.public { "public " } else { "" };
    format!("{access}{ret} {}({})", m.name.trim(), params.join(", "))
}

pub fn literal_in(b: Option<&Behaviour>, v: &Value) -> String {
    let ty = |k: PinKind| b.map_or_else(|| k.csharp().to_owned(), |b| b.type_name(k));
    let lit = |x: &Value| literal_in(b, x);
    match v {
        Value::Enum {
            ty: t,
            index,
            label,
        } => match b.and_then(|b| b.enums.get(usize::from(*t))) {
            Some(d) => match usize::try_from(*index).ok().and_then(|i| d.values.get(i)) {
                Some(name) => format!("{}.{name}", d.name),
                None => format!("({}){index}", d.name),
            },
            None if !label.is_empty() => label.to_string(),
            None => index.to_string(),
        },
        Value::Struct { ty: t, fields, .. } => match b.and_then(|b| b.structs.get(usize::from(*t)))
        {
            Some(d) => {
                let parts: Vec<String> = d
                    .fields
                    .iter()
                    .zip(fields)
                    .filter(|(f, _)| f.kind != PinKind::Thing)
                    .map(|(f, x)| format!("{} = {}", f.name, lit(x)))
                    .collect();
                if parts.is_empty() {
                    format!("new {}()", d.name)
                } else {
                    format!("new {} {{ {} }}", d.name, parts.join(", "))
                }
            }
            None => "default".into(),
        },
        Value::Number(n) => number(*n),
        Value::Int(n) => n.to_string(),
        Value::Double(n) => format!("{}d", trim_double(*n)),
        Value::Char(c) => match c {
            '\'' => "'\\''".into(),
            '\\' => "'\\\\'".into(),
            '\0' => "'\\0'".into(),
            '\n' => "'\\n'".into(),
            c => format!("'{c}'"),
        },
        Value::YesNo(b) => b.to_string(),
        Value::Text(t) => string(t),
        Value::Position([x, y, z]) => format!(
            "new Position({}, {}, {})",
            number(*x),
            number(*y),
            number(*z)
        ),
        Value::Vector2([x, y]) => format!("new Vector2({}, {})", number(*x), number(*y)),
        Value::Rotation([0.0, 0.0, 0.0, 1.0]) => "Rotation.Identity".into(),
        Value::Rotation([x, y, z, w]) => format!(
            "new Rotation({}, {}, {}, {})",
            number(*x),
            number(*y),
            number(*z),
            number(*w)
        ),
        Value::Color([r, g, b, a]) => format!(
            "new Color({}, {}, {}, {})",
            number(*r),
            number(*g),
            number(*b),
            number(*a)
        ),
        Value::List(i) => {
            let items = i.to_vec();
            if items.is_empty() {
                format!("new List<{}>()", ty(i.elem.kind()))
            } else {
                let parts: Vec<String> = items.iter().map(lit).collect();
                format!("new List<{}> {{ {} }}", ty(i.elem.kind()), parts.join(", "))
            }
        }
        Value::Array(i) => {
            let items = i.to_vec();
            let blank = Value::array(i.elem, 1).as_items().and_then(|b| b.get(0));
            if items.iter().all(|v| Some(v) == blank.as_ref()) {
                format!("new {}[{}]", ty(i.elem.kind()), items.len())
            } else {
                let parts: Vec<String> = items.iter().map(lit).collect();
                format!("new {}[] {{ {} }}", ty(i.elem.kind()), parts.join(", "))
            }
        }
        Value::Thing(ThingRef::Me) => "Me".into(),
        Value::Thing(ThingRef::Player) => "Player".into(),
        Value::Thing(_) => "null".into(),
    }
}
