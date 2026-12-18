//! Heightmap terrain: the height grid, sculpt and paint brushes, erosion,
//! mesh building, and heightmap and layer files. No GPU code lives here.
//!
//! Other tools (scatter, foliage) that place things on the ground should use
//! [`Heightmap::sample`], [`Heightmap::sample_normal`],
//! [`Heightmap::slope_degrees`] and [`PaintLayers::sample`]. See
//! `docs/TERRAIN.md`.

mod brush;
pub mod erosion;
mod export;
mod generate;
mod heightmap;
mod import;
mod layers;
mod mesh;
mod ramp;

pub use brush::{Brush, BrushMode, Falloff};
pub use erosion::{ErosionReport, ErosionSettings, SPIKE_LIMIT, erode_terrain, spike_fix};
pub use export::{RawExport, encode_png8, file_to_grid, to_png16, to_raw16};
pub use generate::add_hills;
pub use heightmap::Heightmap;
pub use import::{ByteOrder, ImportError, ImportSettings, from_raw16, import_heightmap};
pub use layers::{
    MAX_LAYERS, PaintBrush, PaintKind, PaintLayer, PaintLayers, PaintLimits, default_layers,
};
pub use mesh::{TerrainMesh, TerrainVertex, build_mesh, update_vertices, update_vertices_in};
/// Error from writing a PNG file.
pub use png::EncodingError as PngError;
pub use ramp::Ramp;
