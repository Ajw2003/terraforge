use crate::skeleton::Skeleton;
use crate::transform::Transform;
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// How every bone is turned right now. One local transform per bone, in the
/// same order as the skeleton.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub local: Vec<Transform>,
}

impl Pose {
    /// The pose the skeleton was built in.
    pub fn rest(skeleton: &Skeleton) -> Self {
        Self {
            local: skeleton.bones.iter().map(|b| b.rest).collect(),
        }
    }

    pub fn world(&self, skeleton: &Skeleton) -> Vec<Mat4> {
        skeleton.world_from_locals(&self.local)
    }

    /// Matrices that move skin from its bind position to this pose.
    pub fn skin_matrices(&self, skeleton: &Skeleton, inverse_bind: &[Mat4]) -> Vec<Mat4> {
        self.world(skeleton)
            .iter()
            .zip(inverse_bind)
            .map(|(w, ib)| *w * *ib)
            .collect()
    }

    /// Model-space start of each bone.
    pub fn joint_positions(&self, skeleton: &Skeleton) -> Vec<Vec3> {
        self.world(skeleton)
            .iter()
            .map(|m| m.w_axis.truncate())
            .collect()
    }

    /// Model-space start and end of each bone.
    pub fn bone_segments(&self, skeleton: &Skeleton) -> Vec<(Vec3, Vec3)> {
        self.world(skeleton)
            .iter()
            .zip(&skeleton.bones)
            .map(|(m, b)| (m.w_axis.truncate(), m.transform_point3(b.tip)))
            .collect()
    }

    /// Turn `bone` by `delta`, given in model-space axes. Its children follow.
    pub fn rotate_world(&mut self, skeleton: &Skeleton, bone: usize, delta: Quat) {
        let world = self.world(skeleton);
        let bone_rot = rotation_of(world[bone]);
        let parent_rot = skeleton.bones[bone]
            .parent
            .map_or(Quat::IDENTITY, |p| rotation_of(world[p]));
        self.local[bone].rotation = (parent_rot.inverse() * delta * bone_rot).normalize();
    }

    /// Blend toward `other`, bone by bone.
    pub fn lerp(&self, other: &Pose, t: f32) -> Pose {
        Pose {
            local: self
                .local
                .iter()
                .zip(&other.local)
                .map(|(a, b)| a.lerp(b, t))
                .collect(),
        }
    }

    /// Copy the pose of each bone onto its mirror bone, flipped left to right.
    /// Works for skeletons whose rest pose has no turn, like auto-rigged ones.
    pub fn mirrored(&self, skeleton: &Skeleton) -> Pose {
        let mut out = self.clone();
        for i in 0..skeleton.len() {
            let src = skeleton.mirror_of(i).unwrap_or(i);
            let t = self.local[src];
            let r = t.rotation;
            out.local[i].rotation = Quat::from_xyzw(r.x, -r.y, -r.z, r.w);
            // Keep each bone's own length and offset, only mirror the root's move.
            if skeleton.bones[i].parent.is_none() {
                out.local[i].translation =
                    Vec3::new(-t.translation.x, t.translation.y, t.translation.z);
            }
        }
        out
    }
}

pub(crate) fn rotation_of(m: Mat4) -> Quat {
    m.to_scale_rotation_translation().1.normalize()
}
