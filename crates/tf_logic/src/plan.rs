//! What a graph means while playing, worked out once when play starts.
//!
//! A graph can't change while playing, so each box gets a number (its place
//! in the graph's list), and its links, pin types and variable are written
//! into tables by that number. Running then reads the tables instead of
//! searching the graph again on every pin, which is most of what the
//! runner used to spend its time on. docs/LOGIC.md, "While playing".

use std::collections::BTreeMap;

use tf_graph::{Graph, InPin, Node, NodeId, OutPin};

use crate::fast::{self, Expr};
use crate::node::LogicNode;
use crate::types::{Typing, VarRef, item_of};
use crate::vocab::{Op, PinKind};

/// Not a box in this graph.
const NONE: u32 = u32::MAX;

/// Where an input pin's value comes from, worked out once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    /// Nothing is linked: the value typed into the box.
    Typed,
    /// Linked to a box that isn't in the graph.
    Missing,
    /// A When or Method box's value: only known in its own chain.
    Starts,
    /// A Repeat's `i`.
    Repeat,
    /// A Call box's Result.
    Call,
    /// A For each's item.
    ForEach,
    /// Any other box: worked out when it is read.
    Box,
}

/// One input pin: its C# type and where its value comes from.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub want: PinKind,
    pub from: Option<OutPin>,
    pub src: Src,
}

/// One graph's tables, by box number.
#[derive(Debug, Default)]
pub struct Plan {
    /// A box id to its number (its place in `Graph::nodes`).
    numbers: Vec<u32>,
    /// For each box and each of its outputs, the boxes its flow link goes
    /// on to, in link order.
    next: Vec<Vec<Vec<NodeId>>>,
    /// For each box and each of its inputs: its type and what is linked.
    inputs: Vec<Vec<Input>>,
    /// The type each box works in (`Typing::box_kind`).
    box_kinds: Vec<PinKind>,
    /// The variable each variable box means.
    refs: Vec<Option<VarRef>>,
    /// The box each event or Method box starts, in graph order.
    pub events: Vec<NodeId>,
    /// For each Call box, the Method box it runs.
    methods: Vec<Option<NodeId>>,
    /// Which boxes start chains, and which read phones (`Op::is_event`,
    /// `Op::is_phone`, which look through the whole word list).
    starts: Vec<bool>,
    phones: Vec<bool>,
    /// For each box and each of its inputs, the maths tree for what is
    /// linked there, when `crate::fast` can do it.
    fast: Vec<Vec<Option<Expr>>>,
    /// How many boxes the graph has.
    pub len: usize,
}

impl Plan {
    /// Work out the tables for `graph`, with its types from `typing`.
    pub fn of(graph: &Graph<LogicNode>, typing: &Typing) -> Self {
        let nodes = graph.nodes();
        let top = nodes.iter().map(|n| n.id.0).max().unwrap_or(0) as usize;
        let mut numbers = vec![NONE; top + 1];
        for (i, n) in nodes.iter().enumerate() {
            numbers[n.id.0 as usize] = i as u32;
        }
        let mut plan = Plan {
            numbers,
            len: nodes.len(),
            ..Default::default()
        };
        let by_name: BTreeMap<&str, NodeId> = nodes
            .iter()
            .rev()
            .filter(|n| n.kind.op == Op::Method)
            .map(|n| (n.kind.name.trim(), n.id))
            .collect();
        for n in nodes {
            let ins = n.kind.inputs();
            let outs = n.kind.outputs();
            let kind = typing.box_kind(n.id);
            plan.box_kinds.push(kind);
            plan.refs.push(typing.refs.get(&n.id).copied());
            plan.inputs.push(
                ins.iter()
                    .enumerate()
                    .map(|(pin, p)| {
                        let want = match p.kind {
                            PinKind::Same => kind,
                            PinKind::Item => item_of(kind),
                            k => k,
                        };
                        let from = graph.source(InPin { node: n.id, pin });
                        let src = match from.map(|f| graph.node(f.node)) {
                            None => Src::Typed,
                            Some(None) => Src::Missing,
                            Some(Some(s)) if s.kind.op.is_event() => Src::Starts,
                            Some(Some(s)) => match s.kind.op {
                                Op::Repeat => Src::Repeat,
                                Op::Call
                                | Op::CallOn
                                | Op::MakeCopy
                                | Op::CastRay
                                | Op::WalkPlayer => Src::Call,
                                Op::ForEach => Src::ForEach,
                                _ => Src::Box,
                            },
                        };
                        Input { want, from, src }
                    })
                    .collect(),
            );
            plan.next.push(vec![Vec::new(); outs.len()]);
            plan.methods.push(if n.kind.op == Op::Call {
                by_name.get(n.kind.name.trim()).copied()
            } else {
                None
            });
            let starts = n.kind.op.is_event();
            plan.starts.push(starts);
            plan.phones.push(n.kind.op.is_phone());
            if starts {
                plan.events.push(n.id);
            }
        }
        for l in graph.links() {
            if l.to.pin != 0 {
                continue;
            }
            let (Some(from), Some(to)) = (plan.number(l.from.node), plan.node(graph, l.to.node))
            else {
                continue;
            };
            if !to.kind.op.takes_flow() {
                continue;
            }
            if let Some(list) = plan.next[from].get_mut(l.from.pin) {
                list.push(l.to.node);
            }
        }
        plan.fast = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                (0..plan.inputs[i].len())
                    .map(|pin| fast::compile(graph, &plan, n.id, pin))
                    .collect()
            })
            .collect();
        plan
    }

    /// The maths tree for input `pin` of `node`, if there is one.
    pub fn fast(&self, node: NodeId, pin: usize) -> Option<&Expr> {
        self.fast.get(self.number(node)?)?.get(pin)?.as_ref()
    }

    /// A box's number, if it is in the graph.
    pub fn number(&self, id: NodeId) -> Option<usize> {
        match self.numbers.get(id.0 as usize) {
            Some(&n) if n != NONE => Some(n as usize),
            _ => None,
        }
    }

    /// The box with this id, found by its number.
    pub fn node<'g>(&self, graph: &'g Graph<LogicNode>, id: NodeId) -> Option<&'g Node<LogicNode>> {
        graph.nodes().get(self.number(id)?)
    }

    /// The boxes the flow from `out` goes on to.
    pub fn next(&self, out: OutPin) -> &[NodeId] {
        self.number(out.node)
            .and_then(|n| self.next[n].get(out.pin))
            .map_or(&[], |v| v.as_slice())
    }

    /// Input `pin` of `node`: its type and what is linked to it.
    pub fn input(&self, node: NodeId, pin: usize) -> Option<&Input> {
        self.inputs.get(self.number(node)?)?.get(pin)
    }

    /// What is linked to input `pin` of `node`.
    pub fn source(&self, node: NodeId, pin: usize) -> Option<OutPin> {
        self.input(node, pin).and_then(|i| i.from)
    }

    /// The type a box works in.
    pub fn box_kind(&self, node: NodeId) -> PinKind {
        self.number(node)
            .map_or(PinKind::Number, |n| self.box_kinds[n])
    }

    /// The variable a variable box means.
    pub fn var(&self, node: NodeId) -> Option<VarRef> {
        self.number(node).and_then(|n| self.refs[n])
    }

    /// Whether a box starts a chain (a When or Method box).
    pub fn starts(&self, node: NodeId) -> bool {
        self.number(node).is_some_and(|n| self.starts[n])
    }

    /// Whether a box reads phones.
    pub fn phone(&self, node: NodeId) -> bool {
        self.number(node).is_some_and(|n| self.phones[n])
    }

    /// The Method box a Call box runs.
    pub fn method(&self, call: NodeId) -> Option<NodeId> {
        self.number(call).and_then(|n| self.methods[n])
    }
}
