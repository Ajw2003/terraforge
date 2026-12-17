//! 3D texture painting for TerraForge, in the spirit of Substance Painter.
//!
//! You paint straight onto a model in the 3D view. Every stroke lands in
//! the model's UV layout, in a stack of layers, and the stack is worked out
//! (composited) into a texture set: base colour, roughness, metallic,
//! normal, height, emissive and ambient occlusion, ready for Unity URP.
//!
//! - [`Project`]: one model's painting. A resolution and a list of
//!   [`Layer`]s, bottom first. A layer is either painted by hand
//!   ([`LayerKind::Paint`]) or filled ([`LayerKind::Fill`]) with plain
//!   values, a texture from the texture maker or a node material.
//!   Each layer has a blend mode, an opacity and an optional [`Mask`];
//!   masks can be smart (worn edges, dirt in gaps, dust on top...).
//! - [`bake::MeshBake`]: what the painter knows about the model, worked out
//!   once from its shape: where every texel sits on the surface, plus helper
//!   maps (ambient occlusion, curvature, convex and concave edges).
//! - [`brush`]: dabs, strokes, symmetry, stencils, eraser, clone and
//!   picture projection. Each stroke records a [`brush::StrokeDiff`] for undo.
//! - [`composite`]: the layer stack worked out into a [`TextureSet`].
//! - [`export`]: PNG files for Unity URP and pictures for the model's .glb.
//!
//! CPU only (no window, no GPU), so everything here is tested directly.
//! Axes: TerraForge object space (metres, Y up). UV (0, 0) is the bottom
//! left of the picture, as in tf_model; pictures are stored from the top
//! row down, so texel row 0 is v = 1.

pub mod bake;
pub mod brush;
pub mod bvh;
pub mod channel;
pub mod composite;
pub mod export;
pub mod fill;
pub mod layer;
pub mod noise;
pub mod plane;
pub mod presets;
pub mod project;
pub mod save;

pub use bake::{BakeSettings, MeshBake};
pub use brush::{
    Brush, BrushMode, ProjectionPicture, Stencil, StencilPicture, Stroke, StrokeDiff, Symmetry,
    why_not,
};
pub use channel::Channel;
pub use composite::{Fills, TextureSet, composite};
pub use export::{PngSet, png_set, write_unity};
pub use fill::{FillMaps, FillSource};
pub use layer::{BlendMode, Fill, Layer, LayerKind, Mask, MaskBase, SmartKind, SmartMask, Values};
pub use plane::Plane;
pub use plane::{Dirty, add_dirty};
pub use project::{PaintDoc, PaintUndo, Part, Project, RESOLUTIONS};
pub use save::{load_dir, save_dir};
