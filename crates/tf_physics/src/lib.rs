//! Physics for TerraForge: solid shapes, weight, bounce and grip for things
//! in a scene, a world that steps them at a fixed rate, rays, trigger zones
//! and a walker for first-person play.
//!
//! It wraps the Rapier physics engine behind TerraForge's own small set of
//! words, so the editor, Play mode and the exporters never touch Rapier
//! directly. No window, GPU or UI code lives here. See docs/PHYSICS.md.

mod layers;
mod outline;
mod settings;
mod shape;
mod walker;
mod world;

pub use layers::{ALL_LAYERS, DEFAULT_RAYCAST, IGNORE_RAYCAST, LAYERS, Layers};
pub use outline::{MAX_LINES, outline};
pub use settings::{Moves, Settings, Shape};
pub use shape::{Resolved, ShapeError, resolve};
pub use tf_core::glam;
pub use walker::{Walker, WalkerSettings};
pub use world::{AddError, Event, ForceMode, Hit, Pose, ThingId, Touch, World};

/// One physics step, in seconds. Physics always runs at 60 steps a second.
pub const STEP: f32 = 1.0 / 60.0;
