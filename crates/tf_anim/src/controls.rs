//! Rig controls like Eden's Blender plugin: each arm, leg and the spine can
//! be posed by IK (a square control at the hand or foot, and a diamond that
//! says which way the elbow or knee folds) or by FK (turning each bone on
//! its own). Every joint also gets a circle sized to the body, and a ring on
//! the ground carries the whole character.
//!
//! The pose stays the one source of truth: the controls are read from it
//! and write back into it, so switching between IK and FK never moves a bone.

use crate::character::Character;
use crate::ik;
use crate::pose::{Pose, rotation_of};
use crate::skeleton::Skeleton;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// One limb or the back, posed as a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Chain {
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
    Spine,
}

impl Chain {
    pub const ALL: [Chain; 5] = [
        Self::LeftArm,
        Self::RightArm,
        Self::LeftLeg,
        Self::RightLeg,
        Self::Spine,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::LeftArm => "Left arm",
            Self::RightArm => "Right arm",
            Self::LeftLeg => "Left leg",
            Self::RightLeg => "Right leg",
            Self::Spine => "Back",
        }
    }

    /// The control's name for hover text: "left hand", "back".
    pub fn end_label(self) -> &'static str {
        match self {
            Self::LeftArm => "left hand",
            Self::RightArm => "right hand",
            Self::LeftLeg => "left foot",
            Self::RightLeg => "right foot",
            Self::Spine => "chest",
        }
    }

    /// The joint the diamond bends: "left elbow".
    pub fn fold_label(self) -> &'static str {
        match self {
            Self::LeftArm => "left elbow",
            Self::RightArm => "right elbow",
            Self::LeftLeg => "left knee",
            Self::RightLeg => "right knee",
            Self::Spine => "back",
        }
    }

    pub fn is_leg(self) -> bool {
        matches!(self, Self::LeftLeg | Self::RightLeg)
    }

    /// Humanoid slots, root first: two bones that bend, then the end bone
    /// that the square control moves.
    fn slots(self) -> [&'static str; 3] {
        match self {
            Self::LeftArm => ["LeftUpperArm", "LeftLowerArm", "LeftHand"],
            Self::RightArm => ["RightUpperArm", "RightLowerArm", "RightHand"],
            Self::LeftLeg => ["LeftUpperLeg", "LeftLowerLeg", "LeftFoot"],
            Self::RightLeg => ["RightUpperLeg", "RightLowerLeg", "RightFoot"],
            // The neck is the end: the back bends so the neck's base reaches
            // the square, and the neck keeps its own turn (as in the plugin,
            // where the neck is not joined to the chest).
            Self::Spine => ["Spine", "Chest", "Neck"],
        }
    }

    /// The chain's three bones, root first, when the skeleton has them in a
    /// parent row. None for skeletons without Humanoid bones.
    pub fn bones(self, skeleton: &Skeleton) -> Option<[usize; 3]> {
        let [a, b, c] = self.slots().map(|s| find_slot(skeleton, s));
        let (a, b, c) = (a?, b?, c?);
        (skeleton.bones[c].parent == Some(b) && skeleton.bones[b].parent == Some(a))
            .then_some([a, b, c])
    }

    /// Which way the joint folds when the chain is straight, in the
    /// character's own axes (it faces +Z): elbows back, knees and back forward.
    fn default_fold(self) -> Vec3 {
        match self {
            Self::LeftArm | Self::RightArm => Vec3::NEG_Z,
            _ => Vec3::Z,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

fn find_slot(skeleton: &Skeleton, slot: &str) -> Option<usize> {
    skeleton
        .bones
        .iter()
        .position(|b| b.unity.as_deref() == Some(slot))
        .or_else(|| skeleton.find(slot))
}

/// How a chain is posed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChainMode {
    /// Move the square at the hand or foot and the bones bend to reach it.
    #[default]
    Ik,
    /// Turn each bone on its own.
    Fk,
}

impl ChainMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ik => "IK",
            Self::Fk => "FK",
        }
    }
}

/// IK or FK for each chain. All start in IK, like the plugin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainModes([ChainMode; 5]);

impl ChainModes {
    pub fn get(&self, chain: Chain) -> ChainMode {
        self.0[chain.index()]
    }

    pub fn set(&mut self, chain: Chain, mode: ChainMode) {
        self.0[chain.index()] = mode;
    }

    /// The IK chain whose bending bones include `bone`, if any. Those bones
    /// are moved by the chain's controls, not turned one by one. The end
    /// bone (hand, foot, neck) can still be turned: that is the control's turn.
    pub fn ik_chain_of(&self, skeleton: &Skeleton, bone: usize) -> Option<Chain> {
        Chain::ALL.into_iter().find(|&c| {
            self.get(c) == ChainMode::Ik
                && c.bones(skeleton).is_some_and(|b| b[..2].contains(&bone))
        })
    }
}

/// The square and the diamond of one IK chain, read from a pose. Model space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IkControl {
    pub chain: Chain,
    /// Where the end bone starts (the wrist, ankle or base of the neck).
    pub target: Vec3,
    /// The end bone's turn in model space. The hand or foot copies it.
    pub rotation: Quat,
    /// The diamond: the elbow, knee or back folds toward it.
    pub pole: Vec3,
    /// The middle joint (elbow, knee, chest), for the line to the diamond.
    pub middle: Vec3,
}

/// Where the square and the diamond sit for `chain` in `pose`.
pub fn ik_control(skeleton: &Skeleton, pose: &Pose, chain: Chain) -> Option<IkControl> {
    let [a, b, c] = chain.bones(skeleton)?;
    let joints = pose.joint_positions(skeleton);
    let (ja, jb, jc) = (joints[a], joints[b], joints[c]);
    let length = ja.distance(jb) + jb.distance(jc);
    let along = (jc - ja).normalize_or(Vec3::NEG_Y);
    let bend = (jb - ja) - along * (jb - ja).dot(along);
    let fold = if bend.length() > length * 0.01 {
        bend.normalize()
    } else {
        // Straight: fold the usual way, turned with the body.
        let body = rotation_of(pose.world(skeleton)[a]) * skeleton_rest_turn(skeleton, a).inverse();
        let f = body * chain.default_fold();
        (f - along * f.dot(along)).normalize_or(along.any_orthonormal_vector())
    };
    Some(IkControl {
        chain,
        target: jc,
        rotation: rotation_of(pose.world(skeleton)[c]),
        pole: jb + fold * (length * 0.6),
        middle: jb,
    })
}

fn skeleton_rest_turn(skeleton: &Skeleton, bone: usize) -> Quat {
    rotation_of(skeleton.rest_world()[bone])
}

/// Pose `control.chain` so its end reaches `control.target`, the middle
/// joint folds toward `control.pole`, and the end bone takes
/// `control.rotation`. Returns the three bones it changed.
pub fn solve(skeleton: &Skeleton, pose: &mut Pose, control: &IkControl) -> Option<[usize; 3]> {
    let bones = control.chain.bones(skeleton)?;
    let [a, b, c] = bones;
    let joints = pose.joint_positions(skeleton);
    let unmoved = ik_control(skeleton, pose, control.chain).is_some_and(|now| {
        now.target.distance(control.target) < 1e-5 && now.pole.distance(control.pole) < 1e-4
    });
    if unmoved {
        // Already there (for example right after switching to IK): only the turn.
        pose.set_world_rotation(skeleton, c, control.rotation);
        return Some(bones);
    }
    // A tiny bend first, so a straight chain still knows which way to fold
    // (the plugin's 0.01 rad pre-bend).
    let along = (joints[c] - joints[a]).normalize_or_zero();
    let upper = joints[b] - joints[a];
    if (upper - along * upper.dot(along)).length() < 1e-4 {
        let axis = along.cross(control.pole - joints[a]).normalize_or(Vec3::X);
        pose.rotate_world(skeleton, b, Quat::from_axis_angle(axis, -0.01));
    }
    ik::reach_two_bone(pose, skeleton, c, control.target, Some(control.pole));
    pose.set_world_rotation(skeleton, c, control.rotation);
    Some(bones)
}

/// After the body moved, put every leg in IK back where its foot was in
/// `before` (feet hang from the ground ring, not from the hips). Legs whose
/// foot did not move, and those in `skip`, are left alone. Returns the bones
/// it changed.
pub fn hold_feet(
    skeleton: &Skeleton,
    modes: &ChainModes,
    before: &Pose,
    pose: &mut Pose,
    skip: &[Chain],
) -> Vec<usize> {
    let mut changed = Vec::new();
    for chain in [Chain::LeftLeg, Chain::RightLeg] {
        if skip.contains(&chain) || modes.get(chain) != ChainMode::Ik {
            continue;
        }
        let (Some(was), Some(now)) = (
            ik_control(skeleton, before, chain),
            ik_control(skeleton, pose, chain),
        ) else {
            continue;
        };
        if was.target.distance(now.target) < 1e-5 && was.rotation.angle_between(now.rotation) < 1e-5
        {
            continue;
        }
        // Keep the knee folding the way it did, moved along with the body.
        let control = IkControl {
            pole: was.pole + (now.middle - was.middle),
            ..was
        };
        if let Some(bones) = solve(skeleton, pose, &control) {
            changed.extend(bones);
        }
    }
    changed
}

/// The ring on the ground that carries the whole character: under the hips,
/// on the ground (y = 0), wide enough to hold both feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundRing {
    pub centre: Vec3,
    pub radius: f32,
    /// The top bone, which the ring moves.
    pub bone: usize,
}

pub fn ground_ring(skeleton: &Skeleton, pose: &Pose) -> Option<GroundRing> {
    let bone = skeleton.bones.iter().position(|b| b.parent.is_none())?;
    let hips = pose.joint_positions(skeleton)[bone];
    let rest = Pose::rest(skeleton).joint_positions(skeleton);
    let height = rest.iter().map(|p| p.y).fold(0.0, f32::max);
    // The character's origin is at its feet, so the ground is y = 0.
    Some(GroundRing {
        centre: Vec3::new(hips.x, 0.0, hips.z),
        radius: (height * 0.22).max(0.1),
        bone,
    })
}

/// Move the whole character by `delta` (the ground ring). Everything moves,
/// feet too.
pub fn move_ring(pose: &mut Pose, ring: &GroundRing, delta: Vec3) {
    pose.local[ring.bone].translation += delta;
}

/// The radius of each joint's circle, in metres: how thick the body is
/// around the bone, read from the skin, a little wider so it sits outside.
pub fn joint_ring_sizes(character: &Character) -> Vec<f32> {
    let Some(skeleton) = &character.skeleton else {
        return Vec::new();
    };
    let height = character.height().max(0.1);
    let segments = Pose::rest(skeleton).bone_segments(skeleton);
    let mut near: Vec<Vec<f32>> = vec![Vec::new(); skeleton.len()];
    if let Some(skin) = &character.skin {
        for (i, p) in character.mesh.positions.iter().enumerate() {
            let (Some(j), Some(w)) = (skin.joints.get(i), skin.weights.get(i)) else {
                continue;
            };
            for k in 0..4 {
                let bone = j[k] as usize;
                if bone >= skeleton.len() || w[k] < 0.3 {
                    continue;
                }
                // How far the skin is from the bone, measured across it.
                let (s, e) = segments[bone];
                let len = (e - s).length();
                let axis = (e - s).normalize_or(Vec3::Y);
                let along = (*p - s).dot(axis).clamp(0.0, len);
                near[bone].push(p.distance(s + axis * along));
            }
        }
    }
    let measured: Vec<Option<f32>> = near
        .into_iter()
        .map(|mut d| {
            if d.len() < 6 {
                return None;
            }
            d.sort_by(f32::total_cmp);
            Some(d[(d.len() * 4 / 5).min(d.len() - 1)] * 1.25)
        })
        .collect();
    (0..skeleton.len())
        .map(|i| {
            // A bone with too little skin of its own (a low-poly back) takes
            // the size of the bones next to it.
            let size = measured[i].or_else(|| {
                let parent = skeleton.bones[i].parent.and_then(|p| measured[p]);
                let child = skeleton.children(i).find_map(|c| measured[c]);
                match (parent, child) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                }
            });
            size.unwrap_or(height * 0.05)
                .clamp(height * 0.02, height * 0.2)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_start_in_ik() {
        let m = ChainModes::default();
        assert!(Chain::ALL.iter().all(|c| m.get(*c) == ChainMode::Ik));
    }
}
