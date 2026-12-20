//! Phones as motion controllers for TerraForge, through Drop Motion.
//!
//! Drop Motion's runtime (hotspot, HTTPS controller page, QR join, up to 8
//! phones) hands every phone's raw sensors to games on this computer. This
//! crate reads that feed ([`runtime`], [`feed`]), keeps the eight seats
//! ([`phones`]), and turns the readings into what a game wants ([`gestures`],
//! [`throw`]): tilt, twist, turn, pointer, swing, shake and throw, with the
//! same maths and thresholds as Drop Motion's Unity package. Pretend phones
//! stand in for real ones in tests and while building rules. No UI.
//! docs/MOTION.md has the rest.

pub mod feed;
pub mod frame;
pub mod gestures;
pub mod phones;
pub mod runtime;
pub mod throw;

pub use feed::{BUTTONS, FeedMessage, SEATS, button_bit};
pub use gestures::{Gestures, Tuning};
pub use phones::{
    PhoneEvent, PhoneStep, Phones, PretendMove, PretendPose, Reading, SEAT_COLOURS, SharedPhones,
    shared,
};
pub use runtime::{DropMotionLink, JoinDetails, LinkState};
pub use throw::{Throw, ThrowDetector};
