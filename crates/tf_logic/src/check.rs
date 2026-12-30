//! Looking a graph over before it runs, so mistakes show while editing in
//! plain words, with the box they are on. The rules are C#'s: a link
//! carries a value only where C# would let it go by itself, and variables
//! are used only where they exist (see [`crate::types`]).

use tf_graph::{NodeId, OutPin};

use crate::node::Behaviour;
use crate::types::Typing;
use crate::vocab::{Op, PinKind};

/// Something that won't work as it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    /// The box it is on; None for a field.
    pub node: Option<NodeId>,
    pub message: String,
}

/// Every issue in a behaviour's graph.
pub fn check(b: &Behaviour) -> Vec<Issue> {
    check_with(b, &Typing::of(b))
}

/// The box that turns a value into `kind`, for the hint on a link C#
/// wouldn't take.
fn convert_box(kind: PinKind) -> Option<&'static str> {
    Some(match kind {
        PinKind::Int => Op::ToInt.word().title,
        PinKind::Number => Op::ToFloat.word().title,
        PinKind::Double => Op::ToDouble.word().title,
        PinKind::Text => Op::ToText.word().title,
        _ => return None,
    })
}

/// [`check`] with types already worked out.
pub fn check_with(b: &Behaviour, t: &Typing) -> Vec<Issue> {
    let graph = &b.graph;
    let mut out = Vec::new();
    for l in graph.links() {
        let (Some(from), Some(to)) = (graph.node(l.from.node), graph.node(l.to.node)) else {
            continue;
        };
        let (Some(a), Some(p)) = (from.kind.output(l.from.pin), to.kind.input(l.to.pin)) else {
            continue;
        };
        if (a.kind == PinKind::Flow) != (p.kind == PinKind::Flow) {
            out.push(Issue {
                node: Some(l.to.node),
                message: format!(
                    "This link joins {} (a value) to an order dot, so it does nothing. White dots say what runs next and coloured dots carry values: link Then to Go, and colour to colour.",
                    if a.kind == PinKind::Flow { p.name } else { a.name }
                ),
            });
            continue;
        }
        if a.kind == PinKind::Flow {
            continue;
        }
        let have = t.out_kind(
            graph,
            OutPin {
                node: l.from.node,
                pin: l.from.pin,
            },
        );
        let want = t.in_kind(graph, l.to.node, l.to.pin);
        // `i < times` works with any number in C#.
        let any_number = to.kind.op == Op::Repeat && have.is_number();
        if have.fits(want) || any_number {
            continue;
        }
        let fix = match convert_box(want) {
            Some(b) if have.is_number() || want == PinKind::Text => {
                format!(" Put a {b} box between them to turn one into the other.")
            }
            _ => format!(
                " One can't be turned into the other, so link something that gives {}.",
                want.gist()
            ),
        };
        out.push(Issue {
            node: Some(l.to.node),
            message: format!(
                "{} gives {} ({}) but {} wants {} ({}).{fix}",
                a.name,
                a_or_an(&b.type_name(have)),
                have.gist(),
                p.name,
                a_or_an(&b.type_name(want)),
                want.gist()
            ),
        });
    }
    for n in graph.nodes() {
        let w = n.kind.op.word();
        if let Some(what) = w.named
            && n.kind.name.trim().is_empty()
        {
            out.push(Issue {
                node: Some(n.id),
                message: format!(
                    "{} needs a {} name. Click the box and type it in the Inspector.",
                    w.title,
                    what.to_lowercase()
                ),
            });
        }
        if n.kind.op == Op::AddForce
            && !n.kind.name.trim().is_empty()
            && tf_physics::ForceMode::named(&n.kind.name).is_none()
        {
            out.push(Issue {
                node: Some(n.id),
                message: format!(
                    "Add force has no way to push called {}. Pick Force (a steady push), Impulse (a quick kick), Acceleration or VelocityChange (the same two, ignoring weight), as Unity's ForceMode.",
                    n.kind.name.trim()
                ),
            });
        }
        if n.kind.op.takes_flow()
            && graph
                .source(tf_graph::InPin { node: n.id, pin: 0 })
                .is_none()
        {
            out.push(Issue {
                node: Some(n.id),
                message: format!(
                    "Nothing tells {} when to run. Drag from the Then of a When box (like When play starts), or of another box, to its Go.",
                    w.title
                ),
            });
        }
    }
    out.extend(t.issues.iter().cloned());
    out
}

/// "a float", "an int".
fn a_or_an(word: &str) -> String {
    let an = word.starts_with(|c: char| "aeiouAEIOU".contains(c));
    format!("{} {word}", if an { "an" } else { "a" })
}
