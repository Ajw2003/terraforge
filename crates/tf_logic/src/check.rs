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
                    "{} is a value pin and What happens next is a flow pin, so this link does nothing. Link Then to Go, and values to values.",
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
                format!(" Put a {b} box between them, as C# needs a cast here.")
            }
            _ => " C# can't turn one into the other.".into(),
        };
        out.push(Issue {
            node: Some(l.to.node),
            message: format!(
                "{} gives a {} but {} wants a {}.{fix}",
                a.name,
                b.type_name(have),
                p.name,
                b.type_name(want)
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
                message: format!("{} needs a {} name.", w.title, what.to_lowercase()),
            });
        }
        let named = !n.kind.name.trim().is_empty();
        let axis = matches!(n.kind.op, Op::Axis | Op::AxisRaw);
        let button = matches!(
            n.kind.op,
            Op::IsInputButtonHeld | Op::InputButtonWentDown | Op::InputButtonWentUp
        );
        if named
            && (axis || button)
            && let Some(m) = crate::input::name_issue(axis, &n.kind.name)
        {
            out.push(Issue {
                node: Some(n.id),
                message: m,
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
                    "Nothing starts {}. Link the Then of a When box, or of another box, to its Go.",
                    w.title
                ),
            });
        }
    }
    out.extend(t.issues.iter().cloned());
    out
}
