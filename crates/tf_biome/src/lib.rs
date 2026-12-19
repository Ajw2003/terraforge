//! Biome rules: place plants, Library objects and ground paint by height,
//! slope, wetness, distance from water and masks, and keep them right when
//! the ground changes.
//!
//! - [`Biomes`] holds the scene's biomes, top of the list first. A
//!   [`Biome`] grows where its [`Conditions`] fit; where two fit, the higher
//!   one wins, with soft edges so borders fade.
//! - A [`Rule`] says what a biome places ([`What`]): plants, objects or
//!   paint, with conditions of its own.
//! - [`Fields`] are wetness and distance from water, worked out for the
//!   whole terrain.
//! - [`plan`] works out what the rules want in some chunks; [`Plan::apply`]
//!   writes it into the existing plants, paint and objects, so drawing and
//!   every export work as before.
//! - [`Made`] remembers what the rules wrote in each chunk, so a re-run
//!   changes only the rules' own output and leaves hand edits alone.
//!
//! No windows or GPU code here, so it is easy to test. See docs/BIOMES.md.

mod fields;
mod made;
mod presets;
mod rules;
mod run;

pub use fields::{FULL_WET_AREA, Fields, MAX_WATER_DISTANCE, WATER_CHANGE, WETNESS_CHANGE};
pub use made::{ChunkMade, Made, MadeObject, MadePaint, MadePlant, MadeUndo, Slot};
pub use presets::{PRESETS, Preset, from_preset_json, preset_file_name, to_preset_json};
pub use rules::{
    Biome, Biomes, Conditions, HEIGHT_EDGE, MASK_EDGE, MaskRange, ObjectSource, Range, Rule,
    SLOPE_EDGE, WATER_EDGE, WETNESS_EDGE, What,
};
pub use run::{Applied, Ground, MaskSource, NoMasks, Plan, Resolve, Scene, plan};

#[cfg(test)]
mod tests;
