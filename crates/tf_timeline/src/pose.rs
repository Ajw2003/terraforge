//! A character's pose from the clips its track plays at one moment.

use crate::sequence::ClipWeight;
use tf_anim::{Character, Pose};

/// Lay each playing clip over `base`, in order, by its weight. Clips the
/// character does not have are skipped. None if the character has no skeleton.
pub fn character_pose(ch: &Character, base: &Pose, playing: &[ClipWeight]) -> Option<Pose> {
    let skel = ch.skeleton.as_ref()?;
    let mut pose = if base.local.len() == skel.len() {
        base.clone()
    } else {
        Pose::rest(skel)
    };
    for w in playing {
        if w.weight <= 0.0 {
            continue;
        }
        if let Some(clip) = ch.clips.iter().find(|c| c.name == w.clip) {
            clip.apply(skel, &mut pose, w.time, w.weight);
        }
    }
    Some(pose)
}

/// Length in seconds of the character's clip called `name`.
pub fn clip_length(ch: &Character, name: &str) -> Option<f32> {
    ch.clips.iter().find(|c| c.name == name).map(|c| c.length)
}
