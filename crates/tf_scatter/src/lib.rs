//! Scatter: painting many copies of objects onto the ground.
//!
//! This crate has no UI, GPU or file code, so the object brush and the
//! foliage brush (later) can share it, and so can a command-line tool.
//!
//! - [`Ground`]: anything with a height and a slope at each point. The
//!   terrain [`Heightmap`](tf_terrain::Heightmap) is one.
//! - [`Instance`] and [`Placements`]: placed objects. An instance stores
//!   where it stands on the ground, not a fixed height, so objects follow
//!   the terrain when it is reshaped or a terrain change is undone.
//! - [`SizeSettings`]: fixed, random, or clamped random size.
//! - [`ObjectMode`], [`Pool`] and [`weighted_pick`]: which object to place.
//! - [`ScatterBrush`]: plans one dab of the brush. The same seed always
//!   plans the same objects, so a preview shows exactly what a click places.

mod brush;
mod choice;
mod ground;
mod placements;
mod select;
mod size;

pub use brush::ScatterBrush;
pub use choice::{ObjectMode, Pool, PoolEntry, weighted_pick};
pub use ground::{FlatGround, Ground};
pub use placements::{Instance, Placements};
pub use size::{SizeMode, SizeSettings};
