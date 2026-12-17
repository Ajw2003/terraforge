//! Works out which kind of value travels along each link.

use crate::nodes::{MatNode, PinType, ValueType};
use std::collections::BTreeMap;
use tf_graph::{Graph, InPin, NodeId, OutPin};

/// The value type of every output, and of every input as the node uses it.
#[derive(Clone, Debug, Default)]
pub struct Types {
    outputs: BTreeMap<NodeId, Vec<ValueType>>,
    any: BTreeMap<NodeId, ValueType>,
}

impl Types {
    pub fn resolve(graph: &Graph<MatNode>) -> Self {
        let mut t = Self::default();
        for id in graph.order() {
            let node = graph.node(id).expect("ordered node exists");
            let mut any = ValueType::Float;
            for (i, pin) in node.kind.op.inputs().iter().enumerate() {
                if pin.ty == PinType::Any
                    && let Some(src) = graph.source(InPin { node: id, pin: i })
                {
                    any = any.max(t.output(src));
                }
            }
            t.any.insert(id, any);
            let outs = node
                .kind
                .op
                .outputs()
                .iter()
                .map(|o| match o.ty {
                    PinType::Fixed(v) => v,
                    PinType::Any => any,
                })
                .collect();
            t.outputs.insert(id, outs);
        }
        t
    }

    pub fn output(&self, pin: OutPin) -> ValueType {
        self.outputs
            .get(&pin.node)
            .and_then(|o| o.get(pin.pin))
            .copied()
            .unwrap_or(ValueType::Float)
    }

    /// The type node `id` works in for its `Any` pins.
    pub fn any(&self, id: NodeId) -> ValueType {
        self.any.get(&id).copied().unwrap_or(ValueType::Float)
    }

    /// The type input `i` of `node` is read as.
    pub fn input(&self, graph: &Graph<MatNode>, pin: InPin) -> ValueType {
        let Some(node) = graph.node(pin.node) else {
            return ValueType::Float;
        };
        match node.kind.op.inputs().get(pin.pin).map(|p| p.ty) {
            Some(PinType::Fixed(v)) => v,
            _ => self.any(pin.node),
        }
    }
}
