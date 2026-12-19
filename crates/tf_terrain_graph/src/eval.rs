//! Working out every node of a graph at picture size, keeping results
//! between runs so a slider drag only redoes the nodes after the one that
//! changed (the same idea as the texture maker's evaluator).

use crate::field::{Field, Frame};
use crate::nodes::TerrainOp;
use crate::ops::{self, Input};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tf_graph::{Graph, InPin, NodeId, NodeKind};
use tf_terrain::Heightmap;

/// Node results from the last run, on one frame.
#[derive(Default)]
pub struct Evaluator {
    frame: Option<Frame>,
    cache: HashMap<NodeId, (u64, Arc<Field>)>,
}

/// What a node's result depends on: its settings, the frame, the terrain
/// (for Current terrain) and what feeds its inputs.
fn signature(
    graph: &Graph<TerrainOp>,
    id: NodeId,
    frame: Frame,
    terrain_version: u64,
    signatures: &HashMap<NodeId, u64>,
) -> u64 {
    let node = graph.node(id).expect("ordered nodes exist");
    let mut h = DefaultHasher::new();
    format!("{:?}", node.kind).hash(&mut h);
    format!("{frame:?}").hash(&mut h);
    if matches!(node.kind, TerrainOp::CurrentTerrain) {
        terrain_version.hash(&mut h);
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
    h.finish()
}

/// The inputs of node `id`, read from `fields`.
pub(crate) fn inputs_of<'a>(
    graph: &Graph<TerrainOp>,
    id: NodeId,
    fields: &'a HashMap<NodeId, Arc<Field>>,
) -> Vec<Input<'a>> {
    let node = graph.node(id).expect("node exists");
    node.kind
        .inputs()
        .iter()
        .enumerate()
        .map(|(pin, info)| {
            graph
                .source(InPin { node: id, pin })
                .and_then(|from| fields.get(&from.node))
                .map_or(Input::Value(info.kind.unlinked()), |f| Input::Field(f))
        })
        .collect()
}

impl Evaluator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Work out every node on `frame`, reusing results whose node and inputs
    /// have not changed. `terrain_version` must change whenever the terrain's
    /// heights do. Returns the nodes that were worked out again.
    pub fn run(
        &mut self,
        graph: &Graph<TerrainOp>,
        frame: Frame,
        terrain: &Heightmap,
        terrain_version: u64,
    ) -> Vec<NodeId> {
        if self.frame != Some(frame) {
            self.cache.clear();
            self.frame = Some(frame);
        }
        self.cache.retain(|id, _| graph.node(*id).is_some());
        let stop = AtomicBool::new(false);
        let mut signatures = HashMap::new();
        let mut redone = Vec::new();
        for id in graph.order() {
            let sig = signature(graph, id, frame, terrain_version, &signatures);
            signatures.insert(id, sig);
            if self.cache.get(&id).is_some_and(|(s, _)| *s == sig) {
                continue;
            }
            let fields: HashMap<NodeId, Arc<Field>> = self
                .cache
                .iter()
                .map(|(k, (_, f))| (*k, f.clone()))
                .collect();
            let node = graph.node(id).expect("ordered nodes exist");
            let inputs = inputs_of(graph, id, &fields);
            let field = ops::compute(&node.kind, &inputs, frame, terrain, &stop);
            self.cache.insert(id, (sig, Arc::new(field)));
            redone.push(id);
        }
        redone
    }

    /// A node's result from the last run.
    pub fn field(&self, id: NodeId) -> Option<&Arc<Field>> {
        self.cache.get(&id).map(|(_, f)| f)
    }

    /// The frame of the last run.
    pub fn frame(&self) -> Option<Frame> {
        self.frame
    }
}
