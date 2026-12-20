//! Performance budgets and profiling (docs/PERFORMANCE.md).
//!
//! Two questions, kept apart on purpose:
//! - **Budgets**: will the game fit on a phone, a Steam Deck or a PC? Answered
//!   with counts ([`count`]), because a triangle in view is the same on every
//!   device. Each count gets a traffic light ([`Light`]) and, when it is over,
//!   plain advice ([`advice`]).
//! - **Profiling**: where does this computer spend each frame? Answered with
//!   times ([`Profiler`]). Times don't travel to another device, so they never
//!   feed the lights.
//!
//! Nothing here opens a window or touches the graphics card, so it all tests
//! headless.

mod advice;
mod count;
mod profiler;
mod targets;
mod words;

pub use advice::{Advice, advice};
pub use count::{
    Camera, Copy, Counts, Extra, Frustum, Ground, ModelKind, Picture, PlantKindInfo, Scene, Source,
    SourceKind, count, game_bytes, lod_level, screen_percent,
};
pub use profiler::{FrameTimes, Part, Profiler, Stopwatch, Summary, UploadPart};
pub use targets::{Budgets, Light, Measure, Target};
pub use words::{amount, memory, thousands};
