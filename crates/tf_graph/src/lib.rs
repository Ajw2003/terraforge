//! A node graph with no UI and no GPU, shared by every graph editor in
//! TerraForge (materials now, the texture maker next).
//!
//! A graph holds nodes and links. Each node has a kind `K` chosen by the
//! editor that uses the graph (for example a material node), a stable id and
//! a position on the canvas. A link joins one output pin of a node to one
//! input pin of another. An input takes at most one link; an output can feed
//! many inputs. Links never make a loop.
//!
//! The kind only has to say how many inputs and outputs it has (see
//! [`NodeKind`]); what the pins mean and how they are drawn stays with the
//! editor that owns the kind.

mod arrange;

pub use arrange::{ArrangeSpacing, auto_arrange};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Stays the same for as long as the node exists, and is never reused in
/// the same graph, so undo, links and saved files can refer to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u64);

/// Output pin `pin` of `node`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct OutPin {
    pub node: NodeId,
    pub pin: usize,
}

/// Input pin `pin` of `node`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct InPin {
    pub node: NodeId,
    pub pin: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub from: OutPin,
    pub to: InPin,
}

/// What the graph needs to know about a node kind.
pub trait NodeKind {
    fn input_count(&self) -> usize;
    fn output_count(&self) -> usize;
    /// False for nodes the user may not delete, such as the material output.
    fn removable(&self) -> bool {
        true
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node<K> {
    pub id: NodeId,
    pub kind: K,
    /// Top-left corner on the canvas, in canvas units.
    pub pos: [f32; 2],
}

/// Why a link could not be made. Each has a plain sentence for the status bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectError {
    NoSuchNode,
    NoSuchPin,
    SameNode,
    WouldLoop,
}

impl ConnectError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NoSuchNode => "That node no longer exists.",
            Self::NoSuchPin => "That node has no such pin.",
            Self::SameNode => "A node cannot feed itself.",
            Self::WouldLoop => {
                "That link would make a loop, where a node ends up feeding itself. Links must only flow one way."
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "K: Serialize", deserialize = "K: Deserialize<'de>"))]
pub struct Graph<K> {
    nodes: Vec<Node<K>>,
    links: Vec<Link>,
    next_id: u64,
}

impl<K> Default for Graph<K> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            links: Vec::new(),
            next_id: 1,
        }
    }
}

impl<K: NodeKind> Graph<K> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a node and return its id.
    pub fn add(&mut self, kind: K, pos: [f32; 2]) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.push(Node { id, kind, pos });
        id
    }

    /// Remove a node and every link to or from it. Returns the node, or None
    /// if it does not exist or may not be removed.
    pub fn remove(&mut self, id: NodeId) -> Option<Node<K>> {
        let index = self.nodes.iter().position(|n| n.id == id)?;
        if !self.nodes[index].kind.removable() {
            return None;
        }
        self.links.retain(|l| l.from.node != id && l.to.node != id);
        Some(self.nodes.remove(index))
    }

    pub fn nodes(&self) -> &[Node<K>] {
        &self.nodes
    }

    pub fn nodes_mut(&mut self) -> &mut [Node<K>] {
        &mut self.nodes
    }

    pub fn node(&self, id: NodeId) -> Option<&Node<K>> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut Node<K>> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    /// The output feeding `to`, if one is linked.
    pub fn source(&self, to: InPin) -> Option<OutPin> {
        self.links.iter().find(|l| l.to == to).map(|l| l.from)
    }

    /// Link `from` to `to`. A link already going into `to` is replaced.
    pub fn connect(&mut self, from: OutPin, to: InPin) -> Result<(), ConnectError> {
        let (Some(a), Some(b)) = (self.node(from.node), self.node(to.node)) else {
            return Err(ConnectError::NoSuchNode);
        };
        if from.pin >= a.kind.output_count() || to.pin >= b.kind.input_count() {
            return Err(ConnectError::NoSuchPin);
        }
        if from.node == to.node {
            return Err(ConnectError::SameNode);
        }
        // `to.node` already feeds `from.node`: the new link would close a loop.
        if self.upstream(from.node).contains(&to.node) {
            return Err(ConnectError::WouldLoop);
        }
        self.links.retain(|l| l.to != to);
        self.links.push(Link { from, to });
        Ok(())
    }

    /// Remove the link into `to`. Returns true if there was one.
    pub fn disconnect(&mut self, to: InPin) -> bool {
        let before = self.links.len();
        self.links.retain(|l| l.to != to);
        self.links.len() != before
    }

    /// Every node that feeds `id`, directly or through other nodes.
    pub fn upstream(&self, id: NodeId) -> BTreeSet<NodeId> {
        let mut seen = BTreeSet::new();
        let mut queue = VecDeque::from([id]);
        while let Some(n) = queue.pop_front() {
            for l in self.links.iter().filter(|l| l.to.node == n) {
                if seen.insert(l.from.node) {
                    queue.push_back(l.from.node);
                }
            }
        }
        seen
    }

    /// Every node, ordered so that each node comes after all the nodes that
    /// feed it. Nodes with equal standing keep their order in the graph.
    pub fn order(&self) -> Vec<NodeId> {
        let mut waiting: BTreeMap<NodeId, usize> = self.nodes.iter().map(|n| (n.id, 0)).collect();
        for l in &self.links {
            *waiting.entry(l.to.node).or_default() += 1;
        }
        let mut ready: VecDeque<NodeId> = self
            .nodes
            .iter()
            .filter(|n| waiting[&n.id] == 0)
            .map(|n| n.id)
            .collect();
        let mut out = Vec::with_capacity(self.nodes.len());
        while let Some(n) = ready.pop_front() {
            out.push(n);
            for l in self.links.iter().filter(|l| l.from.node == n) {
                let w = waiting.get_mut(&l.to.node).expect("link to a known node");
                *w -= 1;
                if *w == 0 {
                    ready.push_back(l.to.node);
                }
            }
        }
        debug_assert_eq!(out.len(), self.nodes.len(), "graph has a loop");
        out
    }

    /// Drop links that point at missing nodes or pins. Used after loading a
    /// file written by an older version whose nodes had more pins.
    pub fn repair(&mut self) {
        let nodes: BTreeMap<NodeId, (usize, usize)> = self
            .nodes
            .iter()
            .map(|n| (n.id, (n.kind.input_count(), n.kind.output_count())))
            .collect();
        self.links.retain(|l| {
            matches!(nodes.get(&l.from.node), Some(&(_, outs)) if l.from.pin < outs)
                && matches!(nodes.get(&l.to.node), Some(&(ins, _)) if l.to.pin < ins)
        });
        let mut seen = BTreeSet::new();
        self.links.retain(|l| seen.insert(l.to));
        let highest = self.nodes.iter().map(|n| n.id.0).max().unwrap_or(0);
        self.next_id = self.next_id.max(highest + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub(crate) struct T {
        pub ins: usize,
        pub outs: usize,
        pub fixed: bool,
    }

    impl NodeKind for T {
        fn input_count(&self) -> usize {
            self.ins
        }
        fn output_count(&self) -> usize {
            self.outs
        }
        fn removable(&self) -> bool {
            !self.fixed
        }
    }

    pub(crate) fn t(ins: usize, outs: usize) -> T {
        T {
            ins,
            outs,
            fixed: false,
        }
    }

    fn out(node: NodeId, pin: usize) -> OutPin {
        OutPin { node, pin }
    }
    fn inp(node: NodeId, pin: usize) -> InPin {
        InPin { node, pin }
    }

    #[test]
    fn connect_replaces_existing_input_link() {
        let mut g = Graph::new();
        let a = g.add(t(0, 1), [0.0; 2]);
        let b = g.add(t(0, 1), [0.0; 2]);
        let c = g.add(t(1, 0), [0.0; 2]);
        g.connect(out(a, 0), inp(c, 0)).unwrap();
        g.connect(out(b, 0), inp(c, 0)).unwrap();
        assert_eq!(g.links().len(), 1);
        assert_eq!(g.source(inp(c, 0)), Some(out(b, 0)));
    }

    #[test]
    fn refuses_loops_and_bad_pins() {
        let mut g = Graph::new();
        let a = g.add(t(1, 1), [0.0; 2]);
        let b = g.add(t(1, 1), [0.0; 2]);
        g.connect(out(a, 0), inp(b, 0)).unwrap();
        assert_eq!(
            g.connect(out(b, 0), inp(a, 0)),
            Err(ConnectError::WouldLoop)
        );
        assert_eq!(g.connect(out(a, 0), inp(a, 0)), Err(ConnectError::SameNode));
        assert_eq!(
            g.connect(out(a, 3), inp(b, 0)),
            Err(ConnectError::NoSuchPin)
        );
        assert_eq!(
            g.connect(out(NodeId(99), 0), inp(b, 0)),
            Err(ConnectError::NoSuchNode)
        );
    }

    #[test]
    fn order_puts_sources_first() {
        let mut g = Graph::new();
        let out_node = g.add(t(2, 0), [0.0; 2]);
        let mid = g.add(t(1, 1), [0.0; 2]);
        let src = g.add(t(0, 1), [0.0; 2]);
        g.connect(out(src, 0), inp(mid, 0)).unwrap();
        g.connect(out(mid, 0), inp(out_node, 0)).unwrap();
        g.connect(out(src, 0), inp(out_node, 1)).unwrap();
        let order = g.order();
        let pos = |id| order.iter().position(|&n| n == id).unwrap();
        assert!(pos(src) < pos(mid));
        assert!(pos(mid) < pos(out_node));
    }

    #[test]
    fn removing_a_node_removes_its_links_but_fixed_nodes_stay() {
        let mut g = Graph::new();
        let fixed = g.add(
            T {
                ins: 1,
                outs: 0,
                fixed: true,
            },
            [0.0; 2],
        );
        let a = g.add(t(0, 1), [0.0; 2]);
        g.connect(out(a, 0), inp(fixed, 0)).unwrap();
        assert!(g.remove(fixed).is_none());
        assert!(g.remove(a).is_some());
        assert!(g.links().is_empty());
        // Ids are never reused.
        let b = g.add(t(0, 1), [0.0; 2]);
        assert_ne!(a, b);
    }

    #[test]
    fn saves_and_loads() {
        let mut g = Graph::new();
        let a = g.add(t(0, 1), [1.0, 2.0]);
        let b = g.add(t(1, 0), [3.0, 4.0]);
        g.connect(out(a, 0), inp(b, 0)).unwrap();
        let text = ron::to_string(&g).unwrap();
        let back: Graph<T> = ron::from_str(&text).unwrap();
        assert_eq!(back, g);
    }

    #[test]
    fn repair_drops_broken_links_and_fixes_next_id() {
        let mut g = Graph::new();
        let a = g.add(t(0, 2), [0.0; 2]);
        let b = g.add(t(2, 0), [0.0; 2]);
        g.connect(out(a, 1), inp(b, 1)).unwrap();
        // Pretend an older file had more pins than the node now has.
        g.node_mut(a).unwrap().kind.outs = 1;
        g.next_id = 0;
        g.repair();
        assert!(g.links().is_empty());
        let c = g.add(t(0, 0), [0.0; 2]);
        assert!(c.0 > b.0);
    }
}
