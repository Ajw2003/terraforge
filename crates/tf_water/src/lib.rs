//! Lakes and rivers: where the water is, how it looks, how it moves.
//!
//! No GPU code lives here. The renderer draws [`WaterMesh`]es with the
//! numbers from [`gpu`], and the Unity companion package ports the same
//! maths (see `docs/WATER.md`).
//!
//! - [`WaterDoc`] holds every lake and river in the scene.
//! - A lake is a water level plus a spot that is under water. The shape is
//!   found by flooding the terrain from that spot ([`flood_lake`]), so it
//!   follows the ground when the ground changes.
//! - A river is a line of points with a width. Its surface only ever goes
//!   downhill, and it can dig its own bed ([`River::carve`]).
//! - [`WaterLook`] is colour, foam, waves and the ink style; [`PRESETS`]
//!   are ready-made looks.
//! - [`waves`] turns wind into waves, [`Ripples`] are rings where things
//!   hit the water (the API for rock skips and splashes).

mod body;
mod export;
pub mod gpu;
mod lake;
mod look;
mod mesh;
mod ripples;
mod river;
pub mod test_scene;
mod waves;

pub use body::{WaterBody, WaterDoc, WaterShape};
pub use export::{WATER_FORMAT, WATER_VERSION, water_json};
pub use lake::{Lake, LakeError, LakeShape, flood_lake};
pub use look::{PRESETS, Preset, WaterLook, WaterStyle, preset};
pub use mesh::{WaterMesh, WaterVertex, build_mesh};
pub use ripples::{
    Impact, MAX_RIPPLES, RIPPLE_LIFETIME, RIPPLE_SPEED, RIPPLE_WAVELENGTH, Ripple, Ripples,
    skip_impacts,
};
pub use river::{River, RiverPoint};
pub use waves::{WAVE_COUNT, WaterWeather, Wave, surface_offset, waves};

/// Standard gravity, m/s². Wave speed comes from it.
pub const GRAVITY: f32 = 9.81;
