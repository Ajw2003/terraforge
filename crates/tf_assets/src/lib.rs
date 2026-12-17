//! Placeable objects: the meshes behind the Library drawer.
//!
//! - [`MeshData`]: a small low-poly mesh with a colour per vertex.
//! - [`builtin`]: objects that ship with the editor (trees, plants, rocks).
//! - [`import_gltf`]: load your own `.glb` / `.gltf` models.
//! - [`render_thumbnail`]: draw a small picture of a mesh on the CPU, for drawer tiles.
//! - [`Library`]: every object the drawer shows.
//! - [`write_glb`]: save a mesh as `.glb` for Unity or other tools.
//! - [`Catalog`]: folders, tags, favourites and settings kept per object.
//! - [`lod`]: lower-detail versions of a model.
//! - [`cleanup`]: merge close points, remove loose pieces, fix normals.
//! - [`unity_library`]: send chosen objects to a Unity project in one go.
//!
//! No window or GPU code lives here.

pub mod builtin;
mod catalog;
pub mod cleanup;
mod glb_export;
mod gltf_import;
mod library;
pub mod lod;
mod mesh;
mod thumbnail;
mod topology;
pub mod unity_library;

pub use catalog::{AssetInfo, Catalog, LibraryFilter, clean_folder, in_folder};
pub use cleanup::{CleanupReport, CleanupStep};
pub use glb_export::write_glb;
pub use gltf_import::{ImportError, import_gltf};
pub use library::{Asset, AssetId, Category, Library, Source};
pub use lod::{LodLevel, LodPreset, LodSettings, build_lods, simplify};
pub use mesh::{MeshBuilder, MeshData, ObjectVertex};
pub use thumbnail::{Thumbnail, render_thumbnail, render_thumbnail_with};
