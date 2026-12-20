//! Building the terrain: the Ground output worked out at the terrain's own
//! size. Runs on a background thread in the app, with a progress bar and
//! Cancel, so the app keeps drawing.
//!
//! Only the nodes that feed Ground are worked out. Each node's numbers are
//! freed as soon as every node it feeds is done, so a long chain at 4097
//! points (64 MiB per step) holds only a few steps at once.

use crate::eval::inputs_of;
use crate::field::{Field, Frame};
use crate::nodes::TerrainOp;
use crate::ops;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use tf_graph::{Graph, NodeId};
use tf_terrain::Heightmap;

/// Shared between a build and the app: how far it has got, and Cancel.
#[derive(Debug, Default)]
pub struct Progress {
    stop: AtomicBool,
    done: AtomicU32,
    total: AtomicU32,
}

impl Progress {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ask the build to stop. It stops after the band of rows, or the
    /// erosion, it is working on.
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// How much is done, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            0.0
        } else {
            self.done.load(Ordering::Relaxed) as f32 / total as f32
        }
    }
}

/// Why a build gave no terrain. Each has a plain sentence for the status bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// The graph has no Ground node.
    NoGround,
    /// Nothing is linked into Ground.
    NothingLinked,
    /// Cancel was pressed.
    Cancelled,
}

impl BuildError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NoGround => "This graph has no Ground node, so there is nothing to build.",
            Self::NothingLinked => {
                "Nothing is linked into Ground yet. Link a step into it, then build."
            }
            Self::Cancelled => "Stopped building. Nothing changed.",
        }
    }
}

/// A finished build.
#[derive(Debug)]
pub struct Built {
    pub heights: Heightmap,
    /// Steps worked out.
    pub steps: usize,
    /// Most full-size fields held at once.
    pub peak_fields: usize,
}

/// Work out Ground at the size of `terrain`.
pub fn build(
    graph: &Graph<TerrainOp>,
    terrain: &Heightmap,
    progress: &Progress,
) -> Result<Built, BuildError> {
    let ground = graph
        .nodes()
        .iter()
        .find(|n| matches!(n.kind, TerrainOp::Ground))
        .map(|n| n.id)
        .ok_or(BuildError::NoGround)?;
    if graph
        .source(tf_graph::InPin {
            node: ground,
            pin: 0,
        })
        .is_none()
    {
        return Err(BuildError::NothingLinked);
    }
    let mut needed = graph.upstream(ground);
    needed.insert(ground);
    let order: Vec<NodeId> = graph
        .order()
        .into_iter()
        .filter(|id| needed.contains(id))
        .collect();
    // How many links still read each node's result.
    let mut readers: HashMap<NodeId, usize> = HashMap::new();
    for l in graph.links() {
        if needed.contains(&l.to.node) {
            *readers.entry(l.from.node).or_default() += 1;
        }
    }
    let total: u32 = order
        .iter()
        .map(|id| graph.node(*id).map_or(1, |n| n.kind.weight()))
        .sum();
    progress.total.store(total.max(1), Ordering::Relaxed);
    progress.done.store(0, Ordering::Relaxed);

    let frame = Frame::of_terrain(terrain);
    let mut fields: HashMap<NodeId, Arc<Field>> = HashMap::new();
    let mut peak = 0;
    for &id in &order {
        if progress.cancelled() {
            return Err(BuildError::Cancelled);
        }
        let node = graph.node(id).expect("ordered nodes exist");
        let field = {
            let inputs = inputs_of(graph, id, &fields);
            ops::compute(&node.kind, &inputs, frame, terrain, &progress.stop)
        };
        if progress.cancelled() {
            return Err(BuildError::Cancelled);
        }
        // Free what this node read once nothing else needs it.
        for l in graph.links().iter().filter(|l| l.to.node == id) {
            if let Some(n) = readers.get_mut(&l.from.node) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    fields.remove(&l.from.node);
                }
            }
        }
        fields.insert(id, Arc::new(field));
        peak = peak.max(fields.len());
        progress
            .done
            .fetch_add(node.kind.weight(), Ordering::Relaxed);
    }
    let out = fields.remove(&ground).expect("ground was worked out");
    let field = Arc::try_unwrap(out).unwrap_or_else(|a| (*a).clone());
    let heights = field
        .into_heightmap()
        .expect("the terrain's own frame makes a valid heightmap");
    Ok(Built {
        heights,
        steps: order.len(),
        peak_fields: peak,
    })
}
