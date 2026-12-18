//! Whole-scene export: one file with the ground, water, placed objects,
//! plants, characters, cameras, the sun and the timeline's animation.
//!
//! Exporting is two steps, so every file format shares the first:
//!
//! 1. Gather the scene into a [`Scene`]: a neutral node tree with meshes,
//!    materials, skins, cameras, lights and animations. The editor does
//!    this (`apps/terraforge/src/export_scene.rs`) with the helpers here:
//!    [`terrain::terrain_mesh`], [`character::add_character`],
//!    [`character::clip_animations`] and [`timeline::bake`].
//! 2. Write it. [`gltf::to_glb`] writes one binary glTF 2.0 file. Writers
//!    for other formats (USD, Godot, Unreal) can read the same [`Scene`].
//!
//! The file format and how engines read it are in docs/EXPORT-SCENE.md.
//! Nothing here knows about windows or the GPU, so all of it is tested
//! without a screen. Axes are TerraForge's: metres, +Y up, right-handed.

pub mod character;
pub mod gltf;
pub mod scene;
pub mod terrain;
pub mod timeline;

pub use character::{CharacterNodes, add_character, clip_animations};
pub use scene::{
    AlphaMode, Animation, Camera, Channel, Interpolation, Light, LightKind, Material, MaterialId,
    Mesh, MeshId, Node, NodeId, Scene, SceneError, Skin, SkinId, Transform, Values,
};
pub use timeline::{BakeTargets, CharacterTarget, bake};

#[cfg(test)]
mod tests;
