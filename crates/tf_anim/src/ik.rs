//! Reaching: move a hand, foot or chain end to a point and let the bones
//! above it bend to follow (inverse kinematics, "IK").

use crate::pose::Pose;
use crate::skeleton::Skeleton;
use glam::{Quat, Vec3};

/// Bend a two-bone limb (upper arm and forearm, or thigh and shin) so the
/// start of `end_bone` reaches `target`. `bend_toward` is a point the elbow or
/// knee should point at; None keeps the current bend direction.
/// Returns false when the bone has no two parents to bend.
pub fn reach_two_bone(
    pose: &mut Pose,
    skeleton: &Skeleton,
    end_bone: usize,
    target: Vec3,
    bend_toward: Option<Vec3>,
) -> bool {
    let Some(mid) = skeleton.bones[end_bone].parent else {
        return false;
    };
    let Some(root) = skeleton.bones[mid].parent else {
        return false;
    };
    let joints = pose.joint_positions(skeleton);
    let (a, b, c) = (joints[root], joints[mid], joints[end_bone]);
    let l1 = a.distance(b);
    let l2 = b.distance(c);
    if l1 < 1e-6 || l2 < 1e-6 {
        return false;
    }
    let to_target = target - a;
    let reach = to_target
        .length()
        .clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
    let dir = to_target.normalize_or((c - a).normalize_or(Vec3::NEG_Y));

    let current_bend = (b - a) - dir * (b - a).dot(dir);
    let wanted = bend_toward.map_or(current_bend, |p| {
        let v = p - a;
        v - dir * v.dot(dir)
    });
    let bend = wanted
        .try_normalize()
        .or_else(|| current_bend.try_normalize())
        .unwrap_or_else(|| dir.any_orthonormal_vector());

    let cos_a = ((l1 * l1 + reach * reach - l2 * l2) / (2.0 * l1 * reach)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).sqrt();
    let new_b = a + dir * l1 * cos_a + bend * l1 * sin_a;

    pose.rotate_world(skeleton, root, arc(b - a, new_b - a));
    let joints = pose.joint_positions(skeleton);
    let (b, c) = (joints[mid], joints[end_bone]);
    let goal = a + dir * reach;
    pose.rotate_world(skeleton, mid, arc(c - b, goal - b));
    true
}

/// Bend a row of bones so the end of the last one reaches `target`.
/// `chain` lists bones from the root outward. Works for tails and snakes.
pub fn reach_chain(
    pose: &mut Pose,
    skeleton: &Skeleton,
    chain: &[usize],
    target: Vec3,
    iterations: usize,
) {
    let Some(&last) = chain.last() else { return };
    for _ in 0..iterations {
        for &bone in chain.iter().rev() {
            let segments = pose.bone_segments(skeleton);
            let end = segments[last].1;
            if end.distance(target) < 1e-4 {
                return;
            }
            let joint = segments[bone].0;
            pose.rotate_world(skeleton, bone, arc(end - joint, target - joint));
        }
    }
}

/// Turn one bone so its end points at `target`.
pub fn aim(pose: &mut Pose, skeleton: &Skeleton, bone: usize, target: Vec3) {
    let (start, end) = pose.bone_segments(skeleton)[bone];
    pose.rotate_world(skeleton, bone, arc(end - start, target - start));
}

/// The bones from `end` back toward the root, `count` of them, root first.
pub fn chain_to(skeleton: &Skeleton, end: usize, count: usize) -> Vec<usize> {
    let mut out = vec![end];
    let mut cur = end;
    while out.len() < count {
        match skeleton.bones[cur].parent {
            Some(p) => {
                out.push(p);
                cur = p;
            }
            None => break,
        }
    }
    out.reverse();
    out
}

fn arc(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(f), Some(t)) => Quat::from_rotation_arc(f, t),
        _ => Quat::IDENTITY,
    }
}
