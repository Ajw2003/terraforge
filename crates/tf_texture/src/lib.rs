//! Procedural textures for TerraForge, in the spirit of node-based texture
//! tools: noise, patterns and filters linked in a graph, every step shown
//! as a picture, and the result baked into tiling maps (base colour,
//! normal, roughness, metallic, height, emissive, occlusion) as PNGs ready
//! for Unity URP.
//!
//! CPU only and free of the GPU, so it is easy to test. The graph is
//! `tf_graph`'s, shared with the material editor; the editor UI lives in
//! the app (`apps/terraforge/src/textures.rs`) and reuses its graph canvas.
//! How other tools use textures: /docs/TEXTURES.md.
//!
//! Painted layers: a `PaintedLayer` node reads a picture by name through
//! [`Sources::painted`]. The 3D texture painting task fills those in.

pub mod eval;
pub mod export;
pub mod map;
pub mod nodes;
pub mod noise;
pub mod ops;
pub mod presets;
pub mod texture;

pub use eval::{Evaluator, TextureMaps, bake, final_maps};
pub use map::{Map, MapData, Picture};
pub use nodes::{BlendMode, ColourStop, GradientKind, Group, PinKind, TexNode, TexOp};
pub use noise::NoiseKind;
pub use ops::{NoSources, Sources};
pub use presets::Preset;
pub use texture::{FILE_EXTENSION, RESOLUTIONS, TextureDoc};
pub use tf_graph;
