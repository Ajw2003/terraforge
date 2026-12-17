//! Heightmap terrain: the height grid, sculpt brushes, mesh building and
//! export. No GPU code lives here.

mod brush;
mod export;
mod generate;
mod heightmap;
mod mesh;

pub use brush::{Brush, BrushMode, Falloff};
pub use export::{RawExport, to_raw16};
pub use generate::add_hills;
pub use heightmap::Heightmap;
pub use mesh::{TerrainMesh, TerrainVertex, build_mesh, update_vertices};
