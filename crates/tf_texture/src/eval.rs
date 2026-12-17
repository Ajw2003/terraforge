//! Working out a texture graph: every node's maps, kept between runs so a
//! slider drag only works out the nodes after the one that changed.

use crate::map::Map;
use crate::nodes::{TexNode, TexOp, output_pin};
use crate::ops::{self, Sources};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use tf_graph::{Graph, InPin, NodeId, NodeKind};

/// Node maps from the last run, at one size.
#[derive(Default)]
pub struct Evaluator {
    size: usize,
    /// Per node: what its maps were made from, and the maps.
    cache: HashMap<NodeId, (u64, Arc<Vec<Map>>)>,
}

impl Evaluator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// Work out every node at `size` pixels across, reusing maps whose node
    /// and inputs have not changed. Returns the nodes that were worked out
    /// again.
    pub fn run(
        &mut self,
        graph: &Graph<TexNode>,
        size: usize,
        sources: &dyn Sources,
    ) -> Vec<NodeId> {
        if size != self.size {
            self.cache.clear();
            self.size = size;
        }
        self.cache.retain(|id, _| graph.node(*id).is_some());
        let mut signatures: HashMap<NodeId, u64> = HashMap::new();
        let mut redone = Vec::new();
        for id in graph.order() {
            let node = graph.node(id).expect("ordered nodes exist");
            let mut h = DefaultHasher::new();
            format!("{:?}", node.kind).hash(&mut h);
            size.hash(&mut h);
            if matches!(
                node.kind.op,
                TexOp::Picture { .. } | TexOp::PaintedLayer { .. }
            ) {
                sources.version().hash(&mut h);
            }
            for i in 0..node.kind.input_count() {
                match graph.source(InPin { node: id, pin: i }) {
                    Some(from) => {
                        signatures.get(&from.node).hash(&mut h);
                        from.pin.hash(&mut h);
                    }
                    None => 0xffff_u32.hash(&mut h),
                }
            }
            let sig = h.finish();
            signatures.insert(id, sig);
            if self.cache.get(&id).is_some_and(|(s, _)| *s == sig) {
                continue;
            }
            let inputs: Vec<Map> = (0..node.kind.input_count())
                .map(|i| self.input_map(graph, &node.kind, InPin { node: id, pin: i }, size))
                .collect();
            let maps = ops::compute(&node.kind.op, &inputs, size, sources);
            self.cache.insert(id, (sig, Arc::new(maps)));
            redone.push(id);
        }
        redone
    }

    /// A node's output maps from the last run.
    pub fn maps(&self, id: NodeId) -> Option<&[Map]> {
        self.cache.get(&id).map(|(_, m)| m.as_slice())
    }

    /// What goes into an input: the linked output's map, or the node's own
    /// value for that input filled across the texture.
    pub fn input_map(
        &self,
        graph: &Graph<TexNode>,
        node: &TexNode,
        pin: InPin,
        size: usize,
    ) -> Map {
        if let Some(from) = graph.source(pin)
            && let Some(m) = self.maps(from.node).and_then(|m| m.get(from.pin))
        {
            return if m.size == size {
                m.clone()
            } else {
                m.resized(size)
            };
        }
        let info = &node.op.inputs()[pin.pin];
        let v = node.input_value(pin.pin);
        match info.kind {
            crate::nodes::PinKind::Colour => Map::colour(size, v),
            crate::nodes::PinKind::Normal => Map::colour(size, [0.5, 0.5, 1.0]),
            _ => Map::grey(size, v[0]),
        }
    }
}

/// The finished maps of a texture, all the same size.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureMaps {
    pub size: usize,
    /// Linear colour.
    pub base_colour: Map,
    /// Colour-coded directions (0.5, 0.5, 1 is flat), green up.
    pub normal: Map,
    pub roughness: Map,
    pub metallic: Map,
    pub height: Map,
    /// Linear colour.
    pub emissive: Map,
    pub occlusion: Map,
}

impl TextureMaps {
    /// True if anything glows.
    pub fn has_glow(&self) -> bool {
        match &self.emissive.data {
            crate::map::MapData::Colour(v) => v.iter().any(|c| c.iter().any(|&x| x > 0.0)),
            crate::map::MapData::Grey(v) => v.iter().any(|&x| x > 0.0),
        }
    }
}

/// The finished maps, read from the Texture output after [`Evaluator::run`].
pub fn final_maps(graph: &Graph<TexNode>, ev: &Evaluator) -> TextureMaps {
    let size = ev.size().max(1);
    let out = graph.nodes().iter().find(|n| n.kind.is_output());
    let default_out = TexNode::new(TexOp::output());
    let (id, node) = match out {
        Some(n) => (n.id, &n.kind),
        None => (NodeId(u64::MAX), &default_out),
    };
    let input = |pin: usize| ev.input_map(graph, node, InPin { node: id, pin }, size);
    let linked = |pin: usize| out.is_some() && graph.source(InPin { node: id, pin }).is_some();
    let height = input(output_pin::HEIGHT).to_grey();
    let normal = if linked(output_pin::NORMAL) {
        input(output_pin::NORMAL).to_colour()
    } else {
        let depth = match node.op {
            TexOp::Output { bump_depth } => bump_depth,
            _ => 0.02,
        };
        ops::normal_from_height(&height, depth)
    };
    TextureMaps {
        size,
        base_colour: input(output_pin::BASE_COLOUR).to_colour(),
        normal,
        roughness: input(output_pin::ROUGHNESS).to_grey(),
        metallic: input(output_pin::METALLIC).to_grey(),
        height,
        emissive: input(output_pin::EMISSIVE).to_colour(),
        occlusion: input(output_pin::OCCLUSION).to_grey(),
    }
}

/// Work out a graph once at `size` and return its finished maps.
pub fn bake(graph: &Graph<TexNode>, size: usize, sources: &dyn Sources) -> TextureMaps {
    let mut ev = Evaluator::new();
    ev.run(graph, size, sources);
    final_maps(graph, &ev)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NoSources;
    use crate::noise::NoiseKind;
    use tf_graph::OutPin;

    fn noise() -> TexOp {
        TexOp::Noise {
            kind: NoiseKind::Clouds,
            scale: [2, 2],
            detail: 2,
            roughness: 0.5,
            seed: 1,
        }
    }

    #[test]
    fn only_changed_nodes_are_worked_out_again() {
        let mut g = Graph::new();
        let out = g.add(TexNode::new(TexOp::output()), [0.0; 2]);
        let a = g.add(TexNode::new(noise()), [0.0; 2]);
        let b = g.add(TexNode::new(TexOp::Invert), [0.0; 2]);
        let c = g.add(TexNode::new(noise()), [0.0; 2]);
        g.connect(OutPin { node: a, pin: 0 }, InPin { node: b, pin: 0 })
            .unwrap();
        g.connect(
            OutPin { node: b, pin: 0 },
            InPin {
                node: out,
                pin: output_pin::HEIGHT,
            },
        )
        .unwrap();
        let mut ev = Evaluator::new();
        assert_eq!(ev.run(&g, 16, &NoSources).len(), 4);
        assert!(ev.run(&g, 16, &NoSources).is_empty());
        if let TexOp::Noise { seed, .. } = &mut g.node_mut(a).unwrap().kind.op {
            *seed = 9;
        }
        let redone = ev.run(&g, 16, &NoSources);
        assert!(redone.contains(&a) && redone.contains(&b) && redone.contains(&out));
        assert!(!redone.contains(&c));
        // A new size starts again.
        assert_eq!(ev.run(&g, 8, &NoSources).len(), 4);
    }

    #[test]
    fn output_defaults_and_bumps_from_height() {
        let mut g = Graph::new();
        let out = g.add(TexNode::new(TexOp::output()), [0.0; 2]);
        let maps = bake(&g, 8, &NoSources);
        assert_eq!(maps.base_colour.colour_at(0, 0), [0.5; 3]);
        assert!((maps.roughness.grey_at(3, 3) - 0.6).abs() < 1e-6);
        assert_eq!(maps.normal.colour_at(2, 2), [0.5, 0.5, 1.0]);
        assert!(!maps.has_glow());
        // Height with no Normal line makes bumps.
        let a = g.add(TexNode::new(noise()), [0.0; 2]);
        g.connect(
            OutPin { node: a, pin: 0 },
            InPin {
                node: out,
                pin: output_pin::HEIGHT,
            },
        )
        .unwrap();
        let maps = bake(&g, 32, &NoSources);
        let bumpy = (0..32).any(|x| (maps.normal.colour_at(x, 5)[0] - 0.5).abs() > 0.01);
        assert!(bumpy);
    }
}
