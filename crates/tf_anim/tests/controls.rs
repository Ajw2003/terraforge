//! IK and FK controls like Eden's Blender plugin, on the practice person.

use glam::{Quat, Vec3};
use tf_anim::controls::{self, Chain, ChainMode, ChainModes};
use tf_anim::rig::{self, BodyType, FitOptions};
use tf_anim::samples::Sample;
use tf_anim::weights::WeightOptions;
use tf_anim::{Character, Pose};

fn person() -> Character {
    let mut c = Sample::Person.build();
    let markers = rig::fit_markers(&c.mesh, BodyType::TwoLegs, FitOptions::default());
    c.rig(&markers, WeightOptions::default());
    c
}

fn joint(c: &Character, pose: &Pose, name: &str) -> Vec3 {
    let sk = c.skeleton.as_ref().unwrap();
    pose.joint_positions(sk)[sk.find(name).unwrap()]
}

fn close(a: Vec3, b: Vec3, tol: f32) -> bool {
    a.distance(b) < tol
}

#[test]
fn every_chain_is_found_and_starts_in_ik() {
    let c = person();
    let sk = c.skeleton.as_ref().unwrap();
    let modes = ChainModes::default();
    for chain in Chain::ALL {
        assert!(chain.bones(sk).is_some(), "{chain:?} not found");
        assert_eq!(modes.get(chain), ChainMode::Ik);
    }
    let forearm = sk.find("LeftLowerArm").unwrap();
    assert_eq!(modes.ik_chain_of(sk, forearm), Some(Chain::LeftArm));
    // The hand itself can still be turned: that is the control's turn.
    assert_eq!(modes.ik_chain_of(sk, sk.find("LeftHand").unwrap()), None);
    let mut fk = modes;
    fk.set(Chain::LeftArm, ChainMode::Fk);
    assert_eq!(fk.ik_chain_of(sk, forearm), None);
}

#[test]
fn solving_a_control_read_from_the_pose_changes_nothing() {
    // Switching to IK reads the controls from the pose, so the pose must not jump.
    let c = person();
    let sk = c.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    let elbow = sk.find("LeftLowerArm").unwrap();
    pose.rotate_world(sk, elbow, Quat::from_rotation_y(0.6));
    let before = pose.joint_positions(sk);
    for chain in Chain::ALL {
        let control = controls::ik_control(sk, &pose, chain).unwrap();
        controls::solve(sk, &mut pose, &control).unwrap();
    }
    for (a, b) in before.iter().zip(pose.joint_positions(sk)) {
        assert!(close(*a, b, 1e-3), "{a} moved to {b}");
    }
}

#[test]
fn moving_the_square_moves_the_hand_and_keeps_its_turn() {
    let c = person();
    let sk = c.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    let mut control = controls::ik_control(sk, &pose, Chain::LeftArm).unwrap();
    let turn = control.rotation;
    control.target += Vec3::new(-0.25, -0.2, 0.15);
    controls::solve(sk, &mut pose, &control).unwrap();
    assert!(close(joint(&c, &pose, "LeftHand"), control.target, 1e-3));
    let hand = sk.find("LeftHand").unwrap();
    let now = glam::Quat::from_mat4(&pose.world(sk)[hand]).normalize();
    assert!(now.angle_between(turn) < 1e-3);
}

#[test]
fn a_straight_leg_folds_its_knee_forward_and_the_diamond_steers_it() {
    let c = person();
    let sk = c.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    let mut control = controls::ik_control(sk, &pose, Chain::LeftLeg).unwrap();
    assert!(
        control.pole.z > control.middle.z,
        "the diamond starts in front of the knee"
    );
    let knee_before = joint(&c, &pose, "LeftLowerLeg");
    control.target.y += 0.3;
    controls::solve(sk, &mut pose, &control).unwrap();
    assert!(
        joint(&c, &pose, "LeftLowerLeg").z > knee_before.z + 0.05,
        "knee went forward"
    );

    // Diamond out to the side: the knee follows it.
    let mut pose = Pose::rest(sk);
    let mut control = controls::ik_control(sk, &pose, Chain::LeftLeg).unwrap();
    control.target.y += 0.3;
    control.pole = control.middle + Vec3::new(1.0, 0.0, 0.0);
    controls::solve(sk, &mut pose, &control).unwrap();
    assert!(
        joint(&c, &pose, "LeftLowerLeg").x > knee_before.x + 0.05,
        "knee went out"
    );
}

#[test]
fn elbows_fold_backward_by_default() {
    let c = person();
    let sk = c.skeleton.as_ref().unwrap();
    let control = controls::ik_control(sk, &Pose::rest(sk), Chain::RightArm).unwrap();
    assert!(control.pole.z < control.middle.z);
}

#[test]
fn feet_in_ik_stay_put_when_the_hips_move_and_go_along_in_fk() {
    let c = person();
    let sk = c.skeleton.as_ref().unwrap();
    let hips = sk.find("Hips").unwrap();
    let before = Pose::rest(sk);
    let foot = joint(&c, &before, "LeftFoot");

    let mut pose = before.clone();
    pose.local[hips].translation += Vec3::new(0.05, -0.12, 0.04);
    let changed = controls::hold_feet(sk, &ChainModes::default(), &before, &mut pose, &[]);
    assert_eq!(changed.len(), 6, "both legs re-bent");
    assert!(close(joint(&c, &pose, "LeftFoot"), foot, 2e-3));
    assert!(close(
        joint(&c, &pose, "RightFoot"),
        joint(&c, &before, "RightFoot"),
        2e-3
    ));
    assert!(joint(&c, &pose, "LeftLowerLeg").z > joint(&c, &before, "LeftLowerLeg").z);

    let mut modes = ChainModes::default();
    modes.set(Chain::LeftLeg, ChainMode::Fk);
    let mut pose = before.clone();
    pose.local[hips].translation += Vec3::new(0.0, -0.12, 0.0);
    controls::hold_feet(sk, &modes, &before, &mut pose, &[]);
    assert!(
        joint(&c, &pose, "LeftFoot").y < foot.y - 0.1,
        "FK foot went down with the hips"
    );
}

#[test]
fn the_ground_ring_carries_everything() {
    let c = person();
    let sk = c.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    let ring = controls::ground_ring(sk, &pose).unwrap();
    assert_eq!(ring.centre.y, 0.0);
    assert!(ring.radius > 0.2 && ring.radius < 0.6, "{}", ring.radius);
    let foot = joint(&c, &pose, "RightFoot");
    controls::move_ring(&mut pose, &ring, Vec3::new(0.5, 0.0, -0.3));
    assert!(close(
        joint(&c, &pose, "RightFoot"),
        foot + Vec3::new(0.5, 0.0, -0.3),
        1e-4
    ));
}

#[test]
fn joint_circles_fit_the_body() {
    let c = person();
    let sk = c.skeleton.as_ref().unwrap();
    let sizes = controls::joint_ring_sizes(&c);
    assert_eq!(sizes.len(), sk.len());
    let size = |n: &str| sizes[sk.find(n).unwrap()];
    assert!(sizes.iter().all(|s| *s > 0.0));
    assert!(
        size("Hips") > size("LeftLowerArm"),
        "hips {} forearm {}",
        size("Hips"),
        size("LeftLowerArm")
    );
    assert!(size("Chest") > size("LeftHand"));
}
