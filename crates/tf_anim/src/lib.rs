//! Characters: bringing in models, giving them a skeleton, posing them and
//! playing animation clips.
//!
//! Nothing here knows about windows or the GPU, so every step can be tested
//! without a screen, and the timeline and exporters can reuse it.
//!
//! The usual path for a model without a skeleton:
//!
//! 1. [`import::load`] (or a [`samples`] model) gives a [`Character`] with a [`Mesh`].
//! 2. [`rig::BodyType`] picks a skeleton template. [`rig::fit_markers`] guesses
//!    where the joints are; the user can move the markers.
//! 3. [`rig::build_skeleton`] turns markers into a [`Skeleton`], and
//!    [`weights::auto_weights`] decides which bones move which part of the skin.
//! 4. A [`Pose`] says how each bone is turned. [`ik`] moves a hand or foot to a
//!    point, [`library`] has ready-made poses and starter clips, and a
//!    [`Clip`] plays poses over time.
//!
//! Directions: Y is up, the character faces +Z, and its left side is +X.
//! That matches glTF, so files from Blender, Unity and Mixamo line up.

pub mod bake;
pub mod character;
pub mod clip;
pub mod controls;
pub mod export;
pub mod ik;
pub mod import;
pub mod joint_edit;
pub mod keys;
pub mod library;
pub mod locomotion;
pub mod mesh;
pub mod motion;
pub mod names;
pub mod pose;
pub mod posing;
pub mod retarget;
pub mod rig;
pub mod samples;
pub mod skeleton;
pub mod transform;
pub mod weights;

pub use character::Character;
pub use clip::{Clip, Interpolation, Key, Layer, LayerBlend, Track};
pub use mesh::{Mesh, Skin};
pub use pose::Pose;
pub use rig::{BodyType, Markers};
pub use skeleton::{Bone, Skeleton};
pub use transform::Transform;
