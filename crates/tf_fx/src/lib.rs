//! Visual effects for TerraForge: particle emitters, forces, colour and size
//! over life, sprite sheets, mesh particles, trails and sub-emitters.
//!
//! No windows or GPU here, so everything can be tested. The editor draws the
//! preview from `Sim::particles`; `unity` turns an effect into a description
//! of Unity Particle Systems for the companion package.
//!
//! - `effect`: what an effect is made of.
//! - `curve`: values over a particle's life, and random ranges.
//! - `sim`: running an effect in fixed steps.
//! - `presets`: ready-made effects.
//! - `file`: `.tfx.json` effect files.
//! - `art`: built-in pictures and shapes, and .png files.
//! - `unity`: the Unity Particle System export.

pub mod art;
pub mod curve;
pub mod effect;
pub mod file;
pub mod presets;
pub mod sim;
pub mod unity;

pub use curve::{Colour, CountRange, Curve, CurveShape, Gradient, Range};
pub use effect::*;
pub use presets::Preset;
pub use sim::{Env, FxEvent, Motion, Particle, Sim};
