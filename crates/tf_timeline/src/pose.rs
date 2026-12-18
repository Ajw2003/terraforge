//! A character's pose at one moment: keyed bone turns from a Pose track,
//! and the clips its clips track plays.

use crate::channel::Blend;
use crate::sequence::ClipWeight;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tf_anim::{Character, Pose, Skeleton};

/// One bone in a pose key.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoneKey {
    /// Local rotation.
    pub rotation: Quat,
    /// Local translation, only for bones with no parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation: Option<Vec3>,
}

/// One pose on a Pose track: bones by NAME, so keys survive a re-import
/// with the same names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PoseKey {
    pub bones: BTreeMap<String, BoneKey>,
}

impl PoseKey {
    /// Every bone of the skeleton (decision P13): its local turn, and its
    /// local position when it has no parent.
    pub fn from_pose(skel: &Skeleton, pose: &Pose) -> PoseKey {
        let bones = skel
            .bones
            .iter()
            .zip(&pose.local)
            .map(|(b, t)| {
                let key = BoneKey {
                    rotation: t.rotation,
                    translation: b.parent.is_none().then_some(t.translation),
                };
                (b.name.clone(), key)
            })
            .collect();
        PoseKey { bones }
    }

    /// `base` with each named bone set. Returns the pose and how many
    /// names the skeleton does not have; those are ignored.
    pub fn apply(&self, skel: &Skeleton, base: &Pose) -> (Pose, usize) {
        let mut pose = if base.local.len() == skel.len() {
            base.clone()
        } else {
            Pose::rest(skel)
        };
        let mut missing = 0;
        for (name, key) in &self.bones {
            let Some(i) = skel.find(name) else {
                missing += 1;
                continue;
            };
            pose.local[i].rotation = key.rotation;
            if let Some(t) = key.translation
                && skel.bones[i].parent.is_none()
            {
                pose.local[i].translation = t;
            }
        }
        (pose, missing)
    }
}

impl Blend for PoseKey {
    /// Bone by bone: turns take the short way round, positions move in a
    /// straight line. A bone in only one key keeps that key's value.
    fn blend(&self, other: &Self, t: f32) -> Self {
        let mut bones = self.bones.clone();
        for (name, b) in &other.bones {
            let blended = match self.bones.get(name) {
                Some(a) => {
                    let to = if a.rotation.dot(b.rotation) < 0.0 {
                        -b.rotation
                    } else {
                        b.rotation
                    };
                    let translation = match (a.translation, b.translation) {
                        (Some(x), Some(y)) => Some(x.lerp(y, t)),
                        (x, y) => x.or(y),
                    };
                    BoneKey {
                        rotation: a.rotation.slerp(to, t).normalize(),
                        translation,
                    }
                }
                None => *b,
            };
            bones.insert(name.clone(), blended);
        }
        PoseKey { bones }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use tf_anim::Transform;
    use tf_anim::skeleton::{Bone, Side};

    /// A root with one child bone.
    fn two_bones() -> Skeleton {
        let bone = |name: &str, parent: Option<usize>, y: f32| Bone {
            name: name.into(),
            parent,
            label: name.into(),
            rest: Transform {
                translation: Vec3::new(0.0, y, 0.0),
                ..Default::default()
            },
            tip: Vec3::new(0.0, 0.3, 0.0),
            side: Side::Middle,
            deform: true,
            unity: None,
        };
        Skeleton {
            bones: vec![bone("Hips", None, 1.0), bone("Spine", Some(0), 0.5)],
        }
    }

    #[test]
    fn from_pose_then_apply_round_trips() {
        let skel = two_bones();
        let mut p = Pose::rest(&skel);
        p.local[0].translation = Vec3::new(0.3, 1.2, -0.4);
        p.local[0].rotation = Quat::from_rotation_y(0.7);
        p.local[1].rotation = Quat::from_rotation_x(-0.4);
        let key = PoseKey::from_pose(&skel, &p);
        assert_eq!(key.bones.len(), 2);
        assert!(key.bones["Spine"].translation.is_none());
        let (back, missing) = key.apply(&skel, &Pose::rest(&skel));
        assert_eq!(missing, 0);
        for i in 0..2 {
            assert!(
                back.local[i]
                    .rotation
                    .abs_diff_eq(p.local[i].rotation, 1e-5)
            );
        }
        assert_eq!(back.local[0].translation, p.local[0].translation);
    }

    #[test]
    fn apply_ignores_and_counts_unknown_names() {
        let skel = two_bones();
        let mut key = PoseKey::default();
        key.bones.insert(
            "Tail".into(),
            BoneKey {
                rotation: Quat::from_rotation_z(1.0),
                translation: Some(Vec3::ONE),
            },
        );
        let rest = Pose::rest(&skel);
        let (pose, missing) = key.apply(&skel, &rest);
        assert_eq!(missing, 1);
        assert_eq!(pose, rest);
    }

    #[test]
    fn blend_slerps_and_lerps() {
        let mut a = PoseKey::default();
        let mut b = PoseKey::default();
        a.bones.insert(
            "Hips".into(),
            BoneKey {
                rotation: Quat::IDENTITY,
                translation: Some(Vec3::ZERO),
            },
        );
        b.bones.insert(
            "Hips".into(),
            BoneKey {
                rotation: Quat::from_rotation_x(90f32.to_radians()),
                translation: Some(Vec3::new(2.0, 0.0, 0.0)),
            },
        );
        let only_a = BoneKey {
            rotation: Quat::from_rotation_y(0.3),
            translation: None,
        };
        a.bones.insert("Spine".into(), only_a);
        let mid = a.blend(&b, 0.5);
        let hips = mid.bones["Hips"];
        assert!(
            hips.rotation
                .abs_diff_eq(Quat::from_rotation_x(45f32.to_radians()), 1e-5)
        );
        assert!(
            hips.translation
                .unwrap()
                .abs_diff_eq(Vec3::new(1.0, 0.0, 0.0), 1e-6)
        );
        assert_eq!(mid.bones["Spine"], only_a);
    }
}
