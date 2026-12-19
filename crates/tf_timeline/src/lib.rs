//! The cinematic timeline: what moves when.
//!
//! A [`Sequence`] holds tracks. Camera tracks and place tracks (where an
//! object or character stands) hold keys; each key says how the value
//! travels to the next one with an [`Ease`]. Character tracks hold clip
//! strips that play, trim, loop and cross-fade animation clips. A scene
//! track keys settings such as the sun and the weather. A pose track keys
//! a character's bone turns by bone name. A sound track places sounds in
//! time (music, voices, sound effects). Camera cuts say
//! which camera the shot is seen through.
//!
//! [`Sequence::sample`] says what everything is at one moment; the editor
//! uses it for preview, scrubbing and render out. [`unity::to_json`] writes
//! the sequence so Unity can rebuild it as a Timeline.
//!
//! Nothing here knows about windows or the GPU, so all of it is tested
//! without a screen. Axes are TerraForge's: metres, Y up, right-handed.

pub mod channel;
pub mod ease;
pub mod pose;
pub mod sequence;
pub mod sound;
pub mod unity;

pub use channel::{Blend, CameraPose, Channel, Key, Place, Setting, Settings, nearest_angle};
pub use ease::Ease;
pub use pose::{BoneKey, PoseKey};
pub use sequence::{ClipWeight, Cut, Playback, Sample, Sequence, Strip, Target, Track, TrackKind};
pub use sound::SoundStrip;
