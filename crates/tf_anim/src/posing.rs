//! Posing helpers for animating: pins that hold a hand or foot still while
//! the rest of the body moves (IK), locking a foot to the ground through part
//! of a clip, and mirroring.
//!
//! Turning bones one by one is FK (forward kinematics, [`Pose::rotate_world`]);
//! moving a hand or foot and letting the arm or leg follow is IK
//! ([`crate::ik::reach_two_bone`]). A [`Pin`] keeps an end bone where it was
//! while other bones are turned or moved.

use crate::clip::{Clip, Interpolation, Key, Track};
use crate::ik;
use crate::keys::{self, flip_quat, flip_vec};
use crate::pose::{Pose, rotation_of};
use crate::skeleton::{Side, Skeleton};
use crate::transform::Transform;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Holds the start of `bone` (a hand or foot) at `target`, turned as
/// `rotation`, both in model space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub bone: usize,
    pub target: Vec3,
    pub rotation: Quat,
}

impl Pin {
    /// A pin that holds `bone` where it is in `pose`.
    pub fn here(pose: &Pose, skeleton: &Skeleton, bone: usize) -> Pin {
        let world = pose.world(skeleton);
        Pin {
            bone,
            target: world[bone].w_axis.truncate(),
            rotation: rotation_of(world[bone]),
        }
    }
}

impl Pose {
    /// Turn `bone` so that its model-space rotation is `rotation`.
    pub fn set_world_rotation(&mut self, skeleton: &Skeleton, bone: usize, rotation: Quat) {
        let parent = skeleton.bones[bone]
            .parent
            .map_or(Quat::IDENTITY, |p| rotation_of(self.world(skeleton)[p]));
        self.local[bone].rotation = (parent.inverse() * rotation).normalize();
    }

    /// Copy one side of the body onto the other, flipped, leaving the middle
    /// alone. `from` Left puts the left arm's pose on the right arm.
    pub fn copy_side(&self, skeleton: &Skeleton, from: Side) -> Pose {
        let mut out = self.clone();
        for (i, bone) in skeleton.bones.iter().enumerate() {
            if bone.side == from || bone.side == Side::Middle {
                continue;
            }
            if let Some(src) = skeleton.mirror_of(i) {
                out.local[i].rotation = flip_quat(self.local[src].rotation);
            }
        }
        out
    }
}

/// Bend the limbs so every pinned bone is back at its pin. Call after any
/// other change to the pose. Bones without two parents are only turned.
pub fn hold_pins(pose: &mut Pose, skeleton: &Skeleton, pins: &[Pin]) {
    for pin in pins {
        if pin.bone >= skeleton.len() {
            continue;
        }
        ik::reach_two_bone(pose, skeleton, pin.bone, pin.target, None);
        pose.set_world_rotation(skeleton, pin.bone, pin.rotation);
    }
}

/// The bones a pin on `bone` bends: its two parents and itself.
pub fn pinned_chain(skeleton: &Skeleton, bone: usize) -> Vec<usize> {
    ik::chain_to(skeleton, bone, 3)
}

/// A foot (or hand) held still from `from` to `to` seconds of a clip.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipPin {
    pub bone: String,
    pub from: f32,
    pub to: f32,
    /// Seconds to ease the pin in before `from` and out after `to`.
    pub blend: f32,
}

/// Lock `pin.bone` in place between `pin.from` and `pin.to`: it stays where
/// it is at `pin.from`, and the leg (or arm) bends to keep it there. Writes
/// keys at `fps` for the three bones of the limb, so the foot stops sliding.
/// Returns how many keys were written; 0 if the bone is not found.
pub fn lock_in_clip(clip: &mut Clip, skeleton: &Skeleton, pin: &ClipPin, fps: f32) -> usize {
    let Some(bone) = skeleton.find(&pin.bone) else {
        return 0;
    };
    let (from, to) = (pin.from.min(pin.to), pin.from.max(pin.to));
    let blend = pin.blend.max(0.0);
    let rest = Pose::rest(skeleton);
    let start = clip.sample(skeleton, &rest, from);
    let held = Pin::here(&start, skeleton, bone);
    let chain = pinned_chain(skeleton, bone);

    let lo = (from - blend).max(0.0);
    let hi = (to + blend).min(clip.length.max(to));
    let step = 1.0 / fps.max(1.0);
    let mut times = Vec::new();
    let mut t = lo;
    while t < hi - 1e-5 {
        times.push(t);
        t += step;
    }
    times.push(hi);
    let original = clip.clone();
    let mut written = 0;
    for &t in &times {
        let pose = original.sample(skeleton, &rest, t);
        let mut fixed = pose.clone();
        hold_pins(&mut fixed, skeleton, &[held]);
        let w = if t < from {
            if blend > 0.0 {
                crate::clip::ease(((t - lo) / blend).clamp(0.0, 1.0))
            } else {
                1.0
            }
        } else if t > to {
            if blend > 0.0 {
                crate::clip::ease(((hi - t) / blend).clamp(0.0, 1.0))
            } else {
                1.0
            }
        } else {
            1.0
        };
        let out = pose.lerp(&fixed, w);
        for &b in &chain {
            let track = clip.track_mut(&skeleton.bones[b].name);
            keys::insert(
                &mut track.rotation,
                Key {
                    time: t,
                    value: out.local[b].rotation,
                    shape: Some(Interpolation::Linear),
                },
            );
            written += 1;
        }
    }
    written
}

/// The clip played left for right: each bone's keys go to its mirror bone,
/// flipped. Works for skeletons whose rest pose has no turn, like
/// auto-rigged ones (the same rule as [`Pose::mirrored`]).
pub fn mirror_clip(clip: &Clip, skeleton: &Skeleton) -> Clip {
    let flip_track = |t: &Track| {
        let bone = skeleton
            .find(&t.bone)
            .and_then(|i| skeleton.mirror_of(i))
            .map_or(t.bone.clone(), |m| skeleton.bones[m].name.clone());
        Track {
            bone,
            translation: t
                .translation
                .iter()
                .map(|k| Key {
                    value: flip_vec(k.value),
                    ..*k
                })
                .collect(),
            rotation: t
                .rotation
                .iter()
                .map(|k| Key {
                    value: flip_quat(k.value),
                    ..*k
                })
                .collect(),
            scale: t.scale.clone(),
            interpolation: t.interpolation,
        }
    };
    let mut out = clip.clone();
    out.tracks = clip.tracks.iter().map(flip_track).collect();
    for (l, src) in out.layers.iter_mut().zip(&clip.layers) {
        l.tracks = src.tracks.iter().map(flip_track).collect();
        l.bones = src
            .bones
            .iter()
            .map(|b| {
                skeleton
                    .find(b)
                    .and_then(|i| skeleton.mirror_of(i))
                    .map_or(b.clone(), |m| skeleton.bones[m].name.clone())
            })
            .collect();
    }
    out
}

/// Put one part of the given bones back to how the skeleton was built:
/// Blender's Alt+G (position), Alt+R (turn) and Alt+S (size).
pub fn clear_part(pose: &mut Pose, skeleton: &Skeleton, bones: &[usize], part: keys::Part) {
    for &b in bones {
        let (Some(local), Some(bone)) = (pose.local.get_mut(b), skeleton.bones.get(b)) else {
            continue;
        };
        match part {
            keys::Part::Position => local.translation = bone.rest.translation,
            keys::Part::Turn => local.rotation = bone.rest.rotation,
            keys::Part::Size => local.scale = bone.rest.scale,
        }
    }
}

/// Bones' local transforms copied with Ctrl+C, by bone name, so they can be
/// pasted onto the same bones (or, mirrored, onto the other side).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CopiedPose {
    pub bones: Vec<(String, Transform)>,
}

/// Copy the given bones of `pose` (Ctrl+C in pose mode).
pub fn copy_pose(pose: &Pose, skeleton: &Skeleton, bones: &[usize]) -> CopiedPose {
    CopiedPose {
        bones: bones
            .iter()
            .filter_map(|&b| Some((skeleton.bones.get(b)?.name.clone(), *pose.local.get(b)?)))
            .collect(),
    }
}

/// Paste copied bones onto the bones of the same name (Ctrl+V), or onto
/// the bone on the other side, flipped (Ctrl+Shift+V), as Blender does.
/// Returns the bones that changed.
pub fn paste_pose(
    pose: &mut Pose,
    skeleton: &Skeleton,
    copied: &CopiedPose,
    mirrored: bool,
) -> Vec<usize> {
    let mut changed = Vec::new();
    for (name, t) in &copied.bones {
        let Some(i) = skeleton.find(name) else {
            continue;
        };
        let j = if mirrored {
            skeleton.mirror_of(i).unwrap_or(i)
        } else {
            i
        };
        let Some(slot) = pose.local.get_mut(j) else {
            continue;
        };
        if mirrored {
            slot.rotation = flip_quat(t.rotation);
            slot.scale = t.scale;
            if skeleton.bones[i].parent.is_none() {
                slot.translation = flip_vec(t.translation);
            }
        } else {
            *slot = *t;
        }
        changed.push(j);
    }
    changed
}
