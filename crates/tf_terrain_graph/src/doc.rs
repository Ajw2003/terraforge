//! A scene's Terrain graph, as saved in the scene file.

use crate::nodes::TerrainOp;
use serde::{Deserialize, Serialize};
use tf_graph::{Graph, InPin, NodeId, OutPin};

/// Picture sizes the Inspector offers, in points along the longer side.
pub const PICTURE_SIZES: [u32; 2] = [257, 513];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerrainGraphDoc {
    pub graph: Graph<TerrainOp>,
    /// Points along the longer side of the node pictures.
    pub picture_size: u32,
}

impl Default for TerrainGraphDoc {
    fn default() -> Self {
        Self::starter()
    }
}

impl TerrainGraphDoc {
    /// Current terrain linked straight to Ground: building it gives the
    /// same ground as now. Scenes saved before the Terrain graph start here.
    pub fn starter() -> Self {
        let mut graph = Graph::new();
        let current = graph.add(TerrainOp::CurrentTerrain, [-260.0, 0.0]);
        let ground = graph.add(TerrainOp::Ground, [40.0, 0.0]);
        graph
            .connect(
                OutPin {
                    node: current,
                    pin: 0,
                },
                InPin {
                    node: ground,
                    pin: 0,
                },
            )
            .expect("a two-node graph has no loop");
        Self {
            graph,
            picture_size: PICTURE_SIZES[0],
        }
    }

    /// The Ground node.
    pub fn ground(&self) -> Option<NodeId> {
        self.graph
            .nodes()
            .iter()
            .find(|n| matches!(n.kind, TerrainOp::Ground))
            .map(|n| n.id)
    }

    /// Mend a graph read from a file: drop broken links, make sure there is
    /// a Ground, and keep the picture size to one the app offers.
    pub fn repair(&mut self) {
        self.graph.repair();
        if self.ground().is_none() {
            self.graph.add(TerrainOp::Ground, [40.0, 0.0]);
        }
        if !PICTURE_SIZES.contains(&self.picture_size) {
            self.picture_size = PICTURE_SIZES[0];
        }
    }
}
