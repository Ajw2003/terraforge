//! Heightmap terrain: the height grid, sculpt and paint brushes, erosion,
//! mesh building, and heightmap and layer files. No GPU code lives here.
//!
//! Other tools (scatter, foliage) that place things on the ground should use
//! [`Heightmap::sample`], [`Heightmap::sample_normal`],
//! [`Heightmap::slope_degrees`] and [`PaintLayers::sample`]. See
//! `docs/TERRAIN.md`.

mod brush;
mod chunks;
pub mod erosion;
mod export;
mod generate;
mod heightmap;
mod import;
mod layers;
mod mesh;
mod patch;
mod ramp;

pub use brush::{Brush, BrushMode, Falloff};
pub use chunks::{
    CHUNK_CELLS, ChunkBounds, ChunkGrid, InnerEdges, LOD_ABOVE_POINTS, LOD_COARSEN_FACTOR,
    LOD_MAX_PIXELS, LOD_STEPS, LodView, build_chunk_mesh, choose_step, chunk_bounds,
    chunk_mesh_size, skirt_depth,
};
pub use erosion::{ErosionReport, ErosionSettings, SPIKE_LIMIT, erode_terrain, spike_fix};
pub use export::{RawExport, encode_png8, file_to_grid, to_png16, to_raw16};
pub use generate::add_hills;
pub use heightmap::Heightmap;
pub use import::{ByteOrder, ImportError, ImportSettings, from_raw16, import_heightmap};
pub use layers::{
    MAX_LAYERS, PaintBrush, PaintKind, PaintLayer, PaintLayers, PaintLimits, default_layers,
};
pub use mesh::{TerrainMesh, TerrainVertex, build_mesh, update_vertices, update_vertices_in};
pub use patch::TerrainPatch;
/// Error from writing a PNG file.
pub use png::EncodingError as PngError;
pub use ramp::Ramp;
