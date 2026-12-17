//! Placeable objects: the meshes behind the Library drawer.
//!
//! - [`MeshData`]: a small low-poly mesh with a colour per vertex.
//! - [`builtin`]: objects that ship with the editor (trees, plants, rocks).
//! - [`import_gltf`]: load your own `.glb` / `.gltf` models.
//! - [`render_thumbnail`]: draw a small picture of a mesh on the CPU, for drawer tiles.
//! - [`Library`]: every object the drawer shows.
//! - [`write_glb`]: save a mesh as `.glb` for Unity or other tools.
//!
//! No window or GPU code lives here.

pub mod builtin;
mod glb_export;
mod gltf_import;
mod library;
mod mesh;
mod thumbnail;

pub use glb_export::write_glb;
pub use gltf_import::{ImportError, import_gltf};
pub use library::{Asset, AssetId, Category, Library, Source};
pub use mesh::{MeshBuilder, MeshData, ObjectVertex};
pub use thumbnail::{Thumbnail, render_thumbnail};
