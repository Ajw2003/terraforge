//! Polygon modeling for TerraForge: meshes, edit tools, modifiers, UVs,
//! checks, copy and paste, and export for game engines.
//!
//! This crate has no UI or GPU code. The editor's Model mode drives it, and
//! every tool here works on plain data so it can be tested and undone by
//! keeping a copy of the [`Mesh`] before the step.
//!
//! Axes and units match the rest of TerraForge: metres, right-handed, Y up.

pub mod check;
pub mod clipboard;
pub mod csg;
pub mod decimate;
pub mod export;
pub mod fbx;
pub mod import;
pub mod mesh;
pub mod model;
pub mod modifiers;
pub mod ops;
pub mod primitives;
pub mod select;
pub mod subdiv;
pub mod uv;

pub use mesh::{Edge, Face, MaterialSlot, Mesh};
pub use model::{Model, ModelList, Transform};
pub use modifiers::{Modifier, ModifierSlot};
pub use primitives::Primitive;
pub use select::{ElementMode, MeshSelection};
