//! Tidy layout: links flow left to right, in columns, with no overlaps.

use crate::{Graph, NodeId, NodeKind};
use std::collections::BTreeMap;

/// Gaps and pin positions used by [`auto_arrange`], in canvas units.
#[derive(Clone, Copy, Debug)]
pub struct ArrangeSpacing {
    /// Space between columns.
    pub column_gap: f32,
    /// Space between nodes in one column.
    pub row_gap: f32,
    /// Height of a node's title bar, above its first pin.
    pub header: f32,
    /// Height of one pin row.
    pub pin_step: f32,
}

impl Default for ArrangeSpacing {
    fn default() -> Self {
        Self {
            column_gap: 60.0,
            row_gap: 24.0,
            header: 28.0,
            pin_step: 22.0,
        }
    }
}

/// Place every node in columns so links run left to right, without
/// overlaps. `size` gives each node's width and height. `anchor` (usually
/// the output node) keeps its place on the canvas; everything else moves
/// around it. Nodes that are not linked to anything go in a column of their
/// own on the far left, so they are easy to find.
pub fn auto_arrange<K: NodeKind>(
    graph: &mut Graph<K>,
    size: impl Fn(&K) -> [f32; 2],
    spacing: ArrangeSpacing,
    anchor: Option<NodeId>,
) {
    if graph.nodes().is_empty() {
        return;
    }
    let anchor_before = anchor.and_then(|a| graph.node(a)).map(|n| n.pos);
    let sizes: BTreeMap<NodeId, [f32; 2]> = graph
        .nodes()
        .iter()
        .map(|n| (n.id, size(&n.kind)))
        .collect();

    // Column 0 is on the right (nodes that feed nothing). A node sits one
    // column left of the furthest-left node it feeds.
    let order = graph.order();
    let mut column: BTreeMap<NodeId, usize> = BTreeMap::new();
    for &id in order.iter().rev() {
        let c = graph
            .links()
            .iter()
            .filter(|l| l.from.node == id)
            .map(|l| column[&l.to.node] + 1)
            .max()
            .unwrap_or(0);
        column.insert(id, c);
    }
    let linked = |id: NodeId| {
        graph
            .links()
            .iter()
            .any(|l| l.from.node == id || l.to.node == id)
    };
    let loose_column = column.values().max().copied().unwrap_or(0) + 1;
    let mut has_loose = false;
    for n in graph.nodes() {
        if !linked(n.id) && Some(n.id) != anchor && graph.nodes().len() > 1 {
            column.insert(n.id, loose_column);
            has_loose = true;
        }
    }
    let columns = if has_loose {
        loose_column + 1
    } else {
        loose_column
    };

    // x: each column right-aligned against the column to its right.
    let mut col_width = vec![0.0f32; columns];
    for (id, &c) in &column {
        col_width[c] = col_width[c].max(sizes[id][0]);
    }
    let mut col_x = vec![0.0f32; columns];
    for c in 1..columns {
        col_x[c] = col_x[c - 1] - spacing.column_gap - col_width[c];
    }

    // y: column by column from the right, each node near the pins it feeds.
    let current_y: BTreeMap<NodeId, f32> = graph.nodes().iter().map(|n| (n.id, n.pos[1])).collect();
    let mut y: BTreeMap<NodeId, f32> = BTreeMap::new();
    for c in 0..columns {
        let mut members: Vec<(NodeId, f32)> = column
            .iter()
            .filter(|&(_, &cc)| cc == c)
            .map(|(&id, _)| {
                let targets: Vec<f32> = graph
                    .links()
                    .iter()
                    .filter(|l| l.from.node == id)
                    .filter_map(|l| {
                        let ty = y.get(&l.to.node)?;
                        Some(ty + spacing.header + (l.to.pin as f32 - 0.5) * spacing.pin_step)
                    })
                    .collect();
                let target = if targets.is_empty() {
                    current_y[&id]
                } else {
                    targets.iter().sum::<f32>() / targets.len() as f32
                };
                (id, target)
            })
            .collect();
        members.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (id, top) in spread(&members, &sizes, spacing.row_gap) {
            y.insert(id, top);
        }
    }

    let anchor_after = anchor.and_then(|a| Some([col_x[*column.get(&a)?], *y.get(&a)?]));
    let shift = match (anchor_before, anchor_after) {
        (Some(b), Some(a)) => [b[0] - a[0], b[1] - a[1]],
        _ => [0.0, 0.0],
    };
    for n in graph.nodes_mut() {
        let c = column[&n.id];
        // Right-align narrower nodes in their column so links stay short.
        let x = col_x[c] + col_width[c] - sizes[&n.id][0];
        n.pos = [x + shift[0], y[&n.id] + shift[1]];
    }
}

/// Put nodes as close to their wanted top edge as possible, in the given
/// order, without overlapping.
fn spread(
    wanted: &[(NodeId, f32)],
    sizes: &BTreeMap<NodeId, [f32; 2]>,
    gap: f32,
) -> Vec<(NodeId, f32)> {
    let h = |id: &NodeId| sizes[id][1];
    // Push down from the top, then up from the bottom, and meet halfway.
    let mut down = Vec::with_capacity(wanted.len());
    let mut bottom = f32::NEG_INFINITY;
    for (id, t) in wanted {
        let top = t.max(bottom + gap);
        bottom = top + h(id);
        down.push(top);
    }
    let mut up = vec![0.0; wanted.len()];
    let mut top_limit = f32::INFINITY;
    for (i, (id, t)) in wanted.iter().enumerate().rev() {
        let top = t.min(top_limit - gap - h(id));
        top_limit = top;
        up[i] = top;
    }
    let mut out = Vec::with_capacity(wanted.len());
    let mut bottom = f32::NEG_INFINITY;
    for (i, (id, _)) in wanted.iter().enumerate() {
        let top = ((down[i] + up[i]) * 0.5).max(bottom + gap);
        bottom = top + h(id);
        out.push((*id, top));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::t;
    use crate::{InPin, OutPin};

    fn overlaps(a: [f32; 2], b: [f32; 2], s: [f32; 2]) -> bool {
        a[0] < b[0] + s[0] && b[0] < a[0] + s[0] && a[1] < b[1] + s[1] && b[1] < a[1] + s[1]
    }

    #[test]
    fn links_flow_left_to_right_without_overlap() {
        let mut g = Graph::new();
        let output = g.add(t(3, 0), [500.0, 100.0]);
        let mut feeders = Vec::new();
        for i in 0..3 {
            let a = g.add(t(1, 1), [0.0, 0.0]);
            let b = g.add(t(0, 1), [0.0, 0.0]);
            g.connect(OutPin { node: b, pin: 0 }, InPin { node: a, pin: 0 })
                .unwrap();
            g.connect(
                OutPin { node: a, pin: 0 },
                InPin {
                    node: output,
                    pin: i,
                },
            )
            .unwrap();
            feeders.push((a, b));
        }
        let loose = g.add(t(0, 1), [0.0, 0.0]);
        let size = [120.0, 80.0];
        auto_arrange(&mut g, |_| size, ArrangeSpacing::default(), Some(output));

        assert_eq!(
            g.node(output).unwrap().pos,
            [500.0, 100.0],
            "anchor stays put"
        );
        for l in g.links() {
            let from = g.node(l.from.node).unwrap().pos;
            let to = g.node(l.to.node).unwrap().pos;
            assert!(from[0] + size[0] <= to[0], "links go left to right");
        }
        let loose_x = g.node(loose).unwrap().pos[0];
        assert!(
            g.nodes()
                .iter()
                .all(|n| n.id == loose || n.pos[0] > loose_x)
        );
        let nodes = g.nodes();
        for (i, a) in nodes.iter().enumerate() {
            for b in &nodes[i + 1..] {
                assert!(
                    !overlaps(a.pos, b.pos, size),
                    "{:?} overlaps {:?}",
                    a.id,
                    b.id
                );
            }
        }
        // Feeders keep the order of the pins they feed.
        let ys: Vec<f32> = feeders
            .iter()
            .map(|(a, _)| g.node(*a).unwrap().pos[1])
            .collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn single_node_and_empty_graph_are_fine() {
        let mut g: Graph<crate::tests::T> = Graph::new();
        auto_arrange(&mut g, |_| [10.0, 10.0], ArrangeSpacing::default(), None);
        let a = g.add(t(0, 0), [7.0, 8.0]);
        auto_arrange(&mut g, |_| [10.0, 10.0], ArrangeSpacing::default(), Some(a));
        assert_eq!(g.node(a).unwrap().pos, [7.0, 8.0]);
    }
}
