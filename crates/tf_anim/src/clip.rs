//! Animation clips: poses over time.
//!
//! A clip keeps keyframes per bone, found by bone *name*, so the same clip
//! can play on any skeleton that uses the same names. Values are the bone's
//! local transform, like glTF animation channels, so clips export to glTF
//! and Unity without conversion. The timeline places clips on tracks and
//! asks [`Clip::sample`] for the pose at any time.

use crate::pose::Pose;
use crate::skeleton::Skeleton;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Interpolation {
    /// Blend smoothly between keys.
    #[default]
    Linear,
    /// Jump to each key and hold it.
    Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key<T> {
    /// Seconds from the start of the clip.
    pub time: f32,
    pub value: T,
}

/// Keyframes for one bone. Empty lists leave that part of the bone alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub bone: String,
    pub translation: Vec<Key<Vec3>>,
    pub rotation: Vec<Key<Quat>>,
    pub scale: Vec<Key<Vec3>>,
    pub interpolation: Interpolation,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub name: String,
    /// Length in seconds.
    pub length: f32,
    /// Starts again from the beginning when it reaches the end.
    pub looping: bool,
    pub tracks: Vec<Track>,
}

impl Clip {
    /// The clip's pose at `time` seconds, laid over `base` (bones without a
    /// track keep their `base` transform).
    pub fn sample(&self, skeleton: &Skeleton, base: &Pose, time: f32) -> Pose {
        let mut pose = base.clone();
        self.apply(skeleton, &mut pose, time, 1.0);
        pose
    }

    /// Blend this clip into `pose` at `time`, by `weight` (0 to 1).
    pub fn apply(&self, skeleton: &Skeleton, pose: &mut Pose, time: f32, weight: f32) {
        let t = self.wrap(time);
        for track in &self.tracks {
            let Some(bone) = skeleton.find(&track.bone) else {
                continue;
            };
            let local = &mut pose.local[bone];
            if let Some(v) = sample_vec(&track.translation, t, track.interpolation) {
                local.translation = local.translation.lerp(v, weight);
            }
            if let Some(q) = sample_quat(&track.rotation, t, track.interpolation) {
                local.rotation = local.rotation.slerp(q, weight).normalize();
            }
            if let Some(v) = sample_vec(&track.scale, t, track.interpolation) {
                local.scale = local.scale.lerp(v, weight);
            }
        }
    }

    /// Time inside the clip: loops around, or holds the last frame.
    pub fn wrap(&self, time: f32) -> f32 {
        if self.length <= 0.0 {
            return 0.0;
        }
        if self.looping {
            time.rem_euclid(self.length)
        } else {
            time.clamp(0.0, self.length)
        }
    }

    /// Build a clip from whole poses at given times. Each bone that ever moves
    /// away from `rest` gets a rotation track; the root also gets position.
    pub fn from_poses(
        name: &str,
        skeleton: &Skeleton,
        keys: &[(f32, Pose)],
        looping: bool,
    ) -> Clip {
        let length = keys.iter().map(|k| k.0).fold(0.0, f32::max);
        let rest = Pose::rest(skeleton);
        let mut tracks = Vec::new();
        for (i, bone) in skeleton.bones.iter().enumerate() {
            let moves_rot = keys
                .iter()
                .any(|(_, p)| p.local[i].rotation.angle_between(rest.local[i].rotation) > 1e-4);
            let moves_pos = keys
                .iter()
                .any(|(_, p)| p.local[i].translation.distance(rest.local[i].translation) > 1e-5);
            if !moves_rot && !moves_pos {
                continue;
            }
            tracks.push(Track {
                bone: bone.name.clone(),
                rotation: keys
                    .iter()
                    .map(|(t, p)| Key {
                        time: *t,
                        value: p.local[i].rotation,
                    })
                    .collect(),
                translation: if moves_pos {
                    keys.iter()
                        .map(|(t, p)| Key {
                            time: *t,
                            value: p.local[i].translation,
                        })
                        .collect()
                } else {
                    Vec::new()
                },
                scale: Vec::new(),
                interpolation: Interpolation::Linear,
            });
        }
        Clip {
            name: name.into(),
            length,
            looping,
            tracks,
        }
    }

    /// How many bones of `skeleton` this clip moves.
    pub fn matching_bones(&self, skeleton: &Skeleton) -> usize {
        self.tracks
            .iter()
            .filter(|t| skeleton.find(&t.bone).is_some())
            .count()
    }
}

fn span<T>(keys: &[Key<T>], t: f32) -> Option<(usize, usize, f32)> {
    if keys.is_empty() {
        return None;
    }
    let last = keys.len() - 1;
    if t <= keys[0].time {
        return Some((0, 0, 0.0));
    }
    if t >= keys[last].time {
        return Some((last, last, 0.0));
    }
    let next = keys.partition_point(|k| k.time <= t);
    let prev = next - 1;
    let gap = keys[next].time - keys[prev].time;
    let f = if gap > 0.0 {
        (t - keys[prev].time) / gap
    } else {
        0.0
    };
    Some((prev, next, f))
}

fn sample_vec(keys: &[Key<Vec3>], t: f32, mode: Interpolation) -> Option<Vec3> {
    let (a, b, f) = span(keys, t)?;
    Some(match mode {
        Interpolation::Step => keys[a].value,
        Interpolation::Linear => keys[a].value.lerp(keys[b].value, f),
    })
}

fn sample_quat(keys: &[Key<Quat>], t: f32, mode: Interpolation) -> Option<Quat> {
    let (a, b, f) = span(keys, t)?;
    Some(match mode {
        Interpolation::Step => keys[a].value,
        Interpolation::Linear => keys[a].value.slerp(keys[b].value, f).normalize(),
    })
}
