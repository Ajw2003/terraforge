//! Grass, plants and trees painted onto the terrain.
//!
//! How it fits together:
//! - [`PlantKind`]: the built-in low-poly plants and their meshes.
//! - [`FoliageMap`]: how thickly each kind grows, per square metre of ground.
//!   Painting changes this map, so a stroke is cheap to undo.
//! - [`FoliageCache`]: turns the map into plant [`FoliageInstance`]s, the
//!   same every time (no randomness that changes between runs), rebuilding
//!   only the 32 m tiles that changed.
//! - [`SWAY_WGSL`] / [`sway_offset`]: how plants bend in the wind and droop
//!   under rain and snow. Both read `tf_weather`'s shared weather.
//! - [`export`]: everything a Unity importer needs to rebuild the plants.
//!
//! No windows or GPU code here, so it is easy to test.

pub mod export;
mod instances;
mod kinds;
mod map;
mod mesh;
mod sway;

pub use instances::{
    FoliageCache, FoliageInstance, KindRanges, Preview, SINK, TILE, change_preview, plant_hash,
    preview,
};
pub use kinds::{KIND_COUNT, Mix, MixPreset, PlantKind};
pub use map::{CELL, CellValue, Dab, FoliageDiff, FoliageMap, StrokeRecord, paint, slope_degrees};
pub use mesh::FoliageVertex;
pub use sway::{MAX_LEAN, sway_offset};

/// Plant sway for WGSL shaders. Put `tf_weather::WGSL` in front of it.
/// Gives `sway_offset(root, height, bend, stiffness, phase)`.
pub const SWAY_WGSL: &str = include_str!("sway.wgsl");

#[cfg(test)]
mod tests {
    #[test]
    fn sway_wgsl_parses_and_validates() {
        let src = format!("{}\n{}", tf_weather::WGSL, super::SWAY_WGSL);
        let module = naga::front::wgsl::parse_str(&src).expect("WGSL parse error");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("WGSL validation error");
    }
}
