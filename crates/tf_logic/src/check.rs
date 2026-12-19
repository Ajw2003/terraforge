//! Looking a graph over before it runs, so mistakes show while editing in
//! plain words, with the box they are on.

use tf_graph::{Graph, NodeId};

use crate::node::LogicNode;
use crate::vocab::PinKind;

/// Something that won't work as it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub node: NodeId,
    pub message: String,
}

/// Every issue in a graph, box by box in the graph's order.
pub fn check(graph: &Graph<LogicNode>) -> Vec<Issue> {
    let mut out = Vec::new();
    for l in graph.links() {
        let (Some(from), Some(to)) = (graph.node(l.from.node), graph.node(l.to.node)) else {
            continue;
        };
        let (Some(a), Some(b)) = (
            from.kind.op.word().outputs.get(l.from.pin),
            to.kind.op.word().inputs.get(l.to.pin),
        ) else {
            continue;
        };
        if a.kind != b.kind {
            let message = if a.kind == PinKind::Flow || b.kind == PinKind::Flow {
                format!(
                    "{} is a value pin and What happens next is a flow pin, so this link does nothing. Link Then to Go, and values to values.",
                    if a.kind == PinKind::Flow {
                        b.name
                    } else {
                        a.name
                    }
                )
            } else {
                format!(
                    "{} gives a {} but {} wants a {}, so the box uses a stand-in instead.",
                    a.name,
                    a.kind.word().to_lowercase(),
                    b.name,
                    b.kind.word().to_lowercase()
                )
            };
            out.push(Issue {
                node: l.to.node,
                message,
            });
        }
    }
    for n in graph.nodes() {
        let w = n.kind.op.word();
        if let Some(what) = w.named
            && n.kind.name.trim().is_empty()
        {
            out.push(Issue {
                node: n.id,
                message: format!("{} needs a {} name.", w.title, what.to_lowercase()),
            });
        }
        if n.kind.op.takes_flow()
            && graph
                .source(tf_graph::InPin { node: n.id, pin: 0 })
                .is_none()
        {
            out.push(Issue {
                node: n.id,
                message: format!(
                    "Nothing starts {}. Link the Then of a When box, or of another box, to its Go.",
                    w.title
                ),
            });
        }
    }
    out
}
