//! Materials for TerraForge: node graphs that describe a surface, small
//! previews of every node, a live GPU preview, and shader code for both
//! TerraForge (WGSL) and Unity URP (HLSL).
//!
//! The graph itself lives in `tf_graph`, which the texture maker reuses.
//! The editor UI lives in the app (`apps/terraforge/src/materials.rs`, with
//! the reusable graph canvas in `graph_view.rs`).
//! How other tools use materials: /docs/MATERIALS.md.

pub mod bake;
pub mod codegen;
pub mod eval;
pub mod export;
pub mod image;
pub mod material;
pub mod mesh;
pub mod nodes;
pub mod noise;
pub mod preview;
pub mod scene;
pub mod types;
pub mod urp;
pub mod wgsl;

pub use bake::{BakedTile, bake_tile};
pub use codegen::{CodegenError, Lang, MAX_IMAGES};
pub use eval::{Previews, Swatch, evaluate};
pub use image::{ImageData, ImageStore};
pub use material::{FILE_EXTENSION, Lighting, Material, SurfaceMode};
pub use nodes::{Group, ImageUse, MatNode, Op, PinDefault, PinType, ValueType};
pub use preview::{MaterialPreview, PreviewShape, PreviewView};
pub use scene::{BoxUnwrap, SceneImage, SceneMaterial, box_unwrap, box_uv, scene_material};
pub use tf_graph;

#[cfg(test)]
mod tests;
