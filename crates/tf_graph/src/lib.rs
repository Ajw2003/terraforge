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
    /// True when `other`'s settings can be pasted onto this node: the same
    /// sort of node, such as two Noise nodes. Only the editor knows, so the
    /// default says no.
    fn takes_settings_of(&self, _other: &Self) -> bool {
        false
    }
}

/// Copied nodes and the links between them, ready to paste into this graph
/// or another one with the same kind of nodes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "K: Serialize", deserialize = "K: Deserialize<'de>"))]
pub struct Clip<K> {
    /// With the ids they had where they were copied from.
    pub nodes: Vec<Node<K>>,
    /// Only links with both ends among `nodes`.
    pub links: Vec<Link>,
}

impl<K> Clip<K> {
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The top-left corner of the copied nodes on the canvas.
    pub fn top_left(&self) -> [f32; 2] {
        let mut min = [f32::INFINITY; 2];
        for n in &self.nodes {
            min[0] = min[0].min(n.pos[0]);
            min[1] = min[1].min(n.pos[1]);
        }
        if min[0].is_finite() { min } else { [0.0; 2] }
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

    /// Copy the nodes in `ids` that may be removed, with the links between
    /// them. Nodes every graph keeps one of (such as the material output)
    /// are left out. None when nothing is left to copy.
    pub fn copy(&self, ids: &BTreeSet<NodeId>) -> Option<Clip<K>>
    where
        K: Clone,
    {
        let nodes: Vec<Node<K>> = self
            .nodes
            .iter()
            .filter(|n| ids.contains(&n.id) && n.kind.removable())
            .cloned()
            .collect();
        if nodes.is_empty() {
            return None;
        }
        let kept: BTreeSet<NodeId> = nodes.iter().map(|n| n.id).collect();
        let links = self
            .links
            .iter()
            .filter(|l| kept.contains(&l.from.node) && kept.contains(&l.to.node))
            .copied()
            .collect();
        Some(Clip { nodes, links })
    }

    /// Add copies of a clip's nodes with new ids, moved by `offset`, linked
    /// to each other as they were. Returns the new ids in the clip's order.
    pub fn paste(&mut self, clip: &Clip<K>, offset: [f32; 2]) -> Vec<NodeId>
    where
        K: Clone,
    {
        let mut new_ids = BTreeMap::new();
        let mut out = Vec::with_capacity(clip.nodes.len());
        for n in &clip.nodes {
            let id = self.add(n.kind.clone(), [n.pos[0] + offset[0], n.pos[1] + offset[1]]);
            new_ids.insert(n.id, id);
            out.push(id);
        }
        for l in &clip.links {
            if let (Some(&a), Some(&b)) = (new_ids.get(&l.from.node), new_ids.get(&l.to.node)) {
                // The copied links never loop, so this only fails on a pin
                // the node no longer has; such a link is left out.
                let _ = self.connect(
                    OutPin {
                        node: a,
                        pin: l.from.pin,
                    },
                    InPin {
                        node: b,
                        pin: l.to.pin,
                    },
                );
            }
        }
        out
    }

    /// Give node `id` the settings of `from` (same sort of node only, see
    /// [`NodeKind::takes_settings_of`]). Its links stay where its pins still
    /// exist. Returns true if the node changed.
    pub fn paste_settings(&mut self, id: NodeId, from: &K) -> bool
    where
        K: Clone + PartialEq,
    {
        let Some(node) = self.node_mut(id) else {
            return false;
        };
        if !node.kind.takes_settings_of(from) || node.kind == *from {
            return false;
        }
        node.kind = from.clone();
        self.repair();
        true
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
        fn takes_settings_of(&self, other: &Self) -> bool {
            self.ins == other.ins && self.outs == other.outs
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

    #[test]
    fn copy_and_paste_keeps_inner_links_with_new_ids() {
        let mut g = Graph::new();
        let fixed = g.add(
            T {
                ins: 1,
                outs: 0,
                fixed: true,
            },
            [500.0, 0.0],
        );
        let a = g.add(t(0, 1), [10.0, 20.0]);
        let b = g.add(t(1, 1), [200.0, 50.0]);
        let c = g.add(t(0, 1), [0.0, 300.0]);
        g.connect(out(a, 0), inp(b, 0)).unwrap();
        g.connect(out(b, 0), inp(fixed, 0)).unwrap();
        // c is picked but feeds nothing; the output is picked but stays.
        let picked = BTreeSet::from([a, b, c, fixed]);
        let clip = g.copy(&picked).unwrap();
        assert_eq!(clip.len(), 3, "the output is left out");
        assert_eq!(clip.links.len(), 1, "only the a to b link is inside");
        assert_eq!(clip.top_left(), [0.0, 20.0]);

        let new = g.paste(&clip, [100.0, 0.0]);
        assert_eq!(new.len(), 3);
        assert!(new.iter().all(|id| ![a, b, c, fixed].contains(id)));
        assert_eq!(g.nodes().len(), 7);
        assert_eq!(g.node(new[0]).unwrap().pos, [110.0, 20.0]);
        assert_eq!(g.source(inp(new[1], 0)), Some(out(new[0], 0)));
        // The originals keep their links.
        assert_eq!(g.source(inp(fixed, 0)), Some(out(b, 0)));
        assert_eq!(g.links().len(), 3);
    }

    #[test]
    fn a_clip_pastes_into_another_graph() {
        let mut g = Graph::new();
        let a = g.add(t(0, 1), [0.0; 2]);
        let b = g.add(t(1, 0), [0.0; 2]);
        g.connect(out(a, 0), inp(b, 0)).unwrap();
        let clip = g.copy(&BTreeSet::from([a, b])).unwrap();
        let mut other = Graph::new();
        other.add(t(0, 0), [0.0; 2]);
        let new = other.paste(&clip, [0.0; 2]);
        assert_eq!(other.nodes().len(), 3);
        assert_eq!(other.links().len(), 1);
        assert_eq!(other.source(inp(new[1], 0)), Some(out(new[0], 0)));
    }

    #[test]
    fn nothing_to_copy_gives_none() {
        let mut g: Graph<T> = Graph::new();
        let fixed = g.add(
            T {
                ins: 0,
                outs: 0,
                fixed: true,
            },
            [0.0; 2],
        );
        assert!(g.copy(&BTreeSet::new()).is_none());
        assert!(g.copy(&BTreeSet::from([fixed])).is_none());
    }

    #[test]
    fn paste_settings_only_onto_the_same_sort() {
        let mut g = Graph::new();
        let a = g.add(t(1, 1), [0.0; 2]);
        let b = g.add(t(2, 1), [0.0; 2]);
        let mut from = t(1, 1);
        from.fixed = true;
        assert!(g.paste_settings(a, &from));
        assert!(g.node(a).unwrap().kind.fixed);
        assert!(!g.paste_settings(a, &from), "already the same");
        assert!(!g.paste_settings(b, &from), "another sort of node");
        assert!(!g.paste_settings(NodeId(99), &from));
    }
}
