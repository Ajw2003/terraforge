//! The Terrain graph: build the ground from linked steps (noise, shapes,
//! erosion, terraces, blur, blends and masks), with a picture of every step.
//!
//! CPU only, with no GPU or window code, so it is tested headless. The graph
//! is `tf_graph`'s, shared with the material, texture and logic editors; the
//! editor UI lives in the app (`apps/terraforge/src/terrain_graph_ui.rs`).
//! Design: docs/design/2026-12-19-terrain-graph-design.md. Guide:
//! docs/TERRAIN-GRAPH.md.
//!
//! Every size and height a node uses is in metres (slopes in degrees), so a
//! small picture and the full-size build show the same shapes:
//!
//! - [`Evaluator`] works out every node at a small size for the pictures,
//!   and keeps results so a slider only redoes the nodes after it.
//! - [`build`] works out the Ground output at the terrain's own size, on
//!   every core, freeing each step's numbers as soon as nothing needs them.
//!
//! Unlike the texture maker's maps, these fields do not wrap around their
//! edges: a mountain at the east edge stays at the east edge.

mod build;
mod doc;
mod eval;
mod field;
mod nodes;
pub mod noise;
mod ops;
mod picture;

pub use build::{BuildError, Built, Progress, build};
pub use doc::{PICTURE_SIZES, TerrainGraphDoc};
pub use eval::Evaluator;
pub use field::{Field, Frame};
pub use nodes::{BlendMode, Erosion, Group, PinInfo, PinKind, ShapeKind, TerrainOp, catalogue};
pub use noise::NoiseKind;
pub use picture::{Picture, picture};
pub use tf_graph;

#[cfg(test)]
mod tests;
