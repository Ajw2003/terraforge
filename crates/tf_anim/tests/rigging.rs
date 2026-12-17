//! End-to-end checks: practice models go through auto-rig, posing, reaching
//! and clips, the same way the editor uses them.

use glam::{Quat, Vec3};
use tf_anim::ik;
use tf_anim::library;
use tf_anim::rig::{self, BodyType, FitOptions, MarkerId};
use tf_anim::samples::Sample;
use tf_anim::weights::WeightOptions;
use tf_anim::{Character, Pose};

fn rigged(sample: Sample, body: BodyType) -> Character {
    let mut c = sample.build();
    let markers = rig::fit_markers(&c.mesh, body, FitOptions::default());
    c.rig(&markers, WeightOptions::default());
    assert!(c.is_rigged());
    c
}

fn joint(c: &Character, pose: &Pose, name: &str) -> Vec3 {
    let sk = c.skeleton.as_ref().unwrap();
    pose.joint_positions(sk)[sk.find(name).unwrap_or_else(|| panic!("no bone {name}"))]
}

#[test]
fn person_markers_land_on_the_body() {
    let c = Sample::Person.build();
    let m = rig::fit_markers(&c.mesh, BodyType::TwoLegs, FitOptions::default());
    let at = |name: &str| m.heads[m.bones.iter().position(|b| b.name == name).unwrap()];
    // The practice person: crotch at 0.85 m, hands reach 0.86 m out, feet point +Z.
    let hips = at("Hips");
    assert!((hips.y - 0.89).abs() < 0.08, "hips {hips}");
    assert!(hips.x.abs() < 0.01);
    let left_hand = at("LeftHand");
    assert!(
        left_hand.x > 0.6 && (left_hand.y - 1.44).abs() < 0.08,
        "left hand {left_hand}"
    );
    let right_hand = at("RightHand");
    assert!(right_hand.x < -0.6, "right hand {right_hand}");
    let left_thigh = at("LeftUpperLeg");
    assert!((left_thigh.x - 0.1).abs() < 0.05, "left thigh {left_thigh}");
    let toes = m.tips[m.bones.iter().position(|b| b.name == "LeftToes").unwrap()];
    assert!(toes.z > 0.1, "toes should point forward: {toes}");
    assert!(at("Head").y > 1.55);
}

#[test]
fn rest_pose_leaves_the_mesh_alone() {
    let c = rigged(Sample::Person, BodyType::TwoLegs);
    let (pos, _) = c.deformed(c.rest_pose().as_ref());
    for (a, b) in pos.iter().zip(&c.mesh.positions) {
        assert!(a.distance(*b) < 1e-4);
    }
}

#[test]
fn weights_add_up_and_stay_on_their_side() {
    let c = rigged(Sample::Person, BodyType::TwoLegs);
    let skin = c.skin.as_ref().unwrap();
    let sk = c.skeleton.as_ref().unwrap();
    for w in &skin.weights {
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-4);
    }
    let left_arm = sk.find("LeftLowerArm").unwrap();
    let influence = skin.influence_of(left_arm);
    for (p, w) in c.mesh.positions.iter().zip(&influence) {
        if p.x < -0.05 {
            assert_eq!(*w, 0.0, "left forearm pulls on the right side at {p}");
        }
    }
    // A point on the left forearm follows it.
    let strongest = skin.strongest_bone();
    let (i, _) = c
        .mesh
        .positions
        .iter()
        .enumerate()
        .min_by(|a, b| {
            a.1.distance(Vec3::new(0.6, 1.44, 0.0))
                .total_cmp(&b.1.distance(Vec3::new(0.6, 1.44, 0.0)))
        })
        .unwrap();
    let name = &sk.bones[strongest[i]].name;
    assert!(
        name.starts_with("Left") && name.contains("Arm"),
        "got {name}"
    );
}

#[test]
fn arms_down_pose_lowers_the_hands() {
    let c = rigged(Sample::Person, BodyType::TwoLegs);
    let sk = c.skeleton.as_ref().unwrap();
    let rest = Pose::rest(sk);
    let recipe = library::poses(BodyType::TwoLegs)
        .into_iter()
        .find(|p| p.name == "Arms down")
        .unwrap();
    let pose = library::apply_pose(sk, &rest, BodyType::TwoLegs, &recipe);
    let hand = joint(&c, &pose, "LeftHand");
    assert!(hand.y < 1.0, "hand still up: {hand}");
    assert!(hand.x > 0.15, "hand went through the body: {hand}");
    let rhand = joint(&c, &pose, "RightHand");
    assert!(rhand.y < 1.0 && rhand.x < -0.15, "right hand {rhand}");
    // The skin follows.
    let (pos, _) = c.deformed(Some(&pose));
    let lowest_left_arm = pos
        .iter()
        .zip(&c.mesh.positions)
        .filter(|(_, orig)| orig.x > 0.7)
        .map(|(p, _)| p.y)
        .fold(f32::MAX, f32::min);
    assert!(lowest_left_arm < 1.0);
}

#[test]
fn reaching_moves_the_hand_to_the_target() {
    let c = rigged(Sample::Person, BodyType::TwoLegs);
    let sk = c.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    let hand = sk.find("LeftHand").unwrap();
    let target = Vec3::new(0.45, 1.75, 0.25);
    assert!(ik::reach_two_bone(&mut pose, sk, hand, target, None));
    let got = pose.joint_positions(sk)[hand];
    assert!(
        got.distance(target) < 0.01,
        "hand at {got}, wanted {target}"
    );
    // Bone lengths stay the same.
    let rest = Pose::rest(sk).joint_positions(sk);
    let now = pose.joint_positions(sk);
    let fore = sk.find("LeftLowerArm").unwrap();
    assert!((rest[hand].distance(rest[fore]) - now[hand].distance(now[fore])).abs() < 1e-4);
}

#[test]
fn reaching_too_far_stretches_toward_it() {
    let c = rigged(Sample::Person, BodyType::TwoLegs);
    let sk = c.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    let foot = sk.find("LeftFoot").unwrap();
    let hip = pose.joint_positions(sk)[sk.find("LeftUpperLeg").unwrap()];
    let far = hip + Vec3::new(0.0, -0.3, 5.0);
    ik::reach_two_bone(&mut pose, sk, foot, far, None);
    let got = pose.joint_positions(sk)[foot];
    assert!((got - hip).normalize().dot((far - hip).normalize()) > 0.99);
}

#[test]
fn walk_clip_swings_the_left_leg_forward() {
    let c = rigged(Sample::Person, BodyType::TwoLegs);
    let sk = c.skeleton.as_ref().unwrap();
    let walk = c.clips.iter().find(|k| k.name == "Walk in place").unwrap();
    let rest = Pose::rest(sk);
    let rest_foot = joint(&c, &rest, "LeftFoot");
    let quarter = walk.sample(sk, &rest, 0.25);
    assert!(joint(&c, &quarter, "LeftFoot").z > rest_foot.z + 0.1);
    let three_quarter = walk.sample(sk, &rest, 0.75);
    assert!(joint(&c, &three_quarter, "LeftFoot").z < rest_foot.z - 0.1);
    // Looping: one full cycle later it is the same.
    let again = walk.sample(sk, &rest, 1.25);
    assert!(joint(&c, &again, "LeftFoot").distance(joint(&c, &quarter, "LeftFoot")) < 1e-4);
}

#[test]
fn every_starter_clip_plays_on_every_body() {
    for (sample, body) in [
        (Sample::Person, BodyType::TwoLegs),
        (Sample::Animal, BodyType::FourLegs),
        (Sample::Snake, BodyType::Chain),
        (Sample::Lantern, BodyType::OnePiece),
    ] {
        let c = rigged(sample, body);
        let sk = c.skeleton.as_ref().unwrap();
        assert!(c.clips.len() >= 2, "{body:?} has {} clips", c.clips.len());
        for clip in &c.clips {
            assert!(
                clip.length > 0.0 && !clip.tracks.is_empty(),
                "{}",
                clip.name
            );
            let rest = Pose::rest(sk);
            let moved = (0..10).any(|k| {
                let p = clip.sample(sk, &rest, clip.length * k as f32 / 10.0);
                let (a, _) = c.deformed(Some(&p));
                a.iter()
                    .zip(&c.mesh.positions)
                    .any(|(x, y)| x.distance(*y) > 0.01)
            });
            assert!(moved, "{body:?} clip {} does not move", clip.name);
            for k in 0..10 {
                let p = clip.sample(sk, &rest, clip.length * k as f32 / 10.0);
                let (a, _) = c.deformed(Some(&p));
                assert!(a.iter().all(|v| v.is_finite()));
            }
        }
        for recipe in library::poses(body) {
            let p = library::apply_pose(sk, &Pose::rest(sk), body, &recipe);
            assert!(
                p.local.iter().all(|t| t.rotation.is_finite()),
                "{}",
                recipe.name
            );
        }
    }
}

#[test]
fn animal_gets_four_legs_and_a_tail() {
    let c = Sample::Animal.build();
    let m = rig::fit_markers(&c.mesh, BodyType::FourLegs, FitOptions::default());
    let at = |name: &str| {
        m.heads[m
            .bones
            .iter()
            .position(|b| b.name == name)
            .unwrap_or_else(|| panic!("{name}"))]
    };
    assert!(at("LeftFrontUpperLeg").x > 0.0 && at("LeftFrontUpperLeg").z > 0.0);
    assert!(at("RightBackUpperLeg").x < 0.0 && at("RightBackUpperLeg").z < 0.0);
    assert!(at("Tail1").z < at("Hips").z);
    assert!(at("Head").z > at("Chest").z);
    assert!(m.bones.iter().any(|b| b.name == "Tail3"));
}

#[test]
fn snake_chain_runs_head_to_tail() {
    let c = rigged(Sample::Snake, BodyType::Chain);
    let sk = c.skeleton.as_ref().unwrap();
    assert_eq!(sk.len(), 8);
    let joints = Pose::rest(sk).joint_positions(sk);
    assert!(joints[0].z > joints[7].z, "starts at the head (+Z)");
    // Reaching the tail end sideways bends the chain.
    let mut pose = Pose::rest(sk);
    let chain: Vec<usize> = (0..8).collect();
    let target = Vec3::new(0.8, 0.06, -0.5);
    ik::reach_chain(&mut pose, sk, &chain, target, 20);
    let end = pose.bone_segments(sk)[7].1;
    assert!(end.distance(target) < 0.05, "end {end}");
}

#[test]
fn swapping_chain_ends_reverses_it() {
    let c = Sample::Snake.build();
    let mut m = rig::fit_markers(&c.mesh, BodyType::Chain, FitOptions { chain_bones: 4 });
    let first = m.heads[0];
    let last_tip = m.tips[3];
    m.swap_chain_ends();
    assert!(m.heads[0].distance(last_tip) < 1e-5);
    assert!(m.tips[3].distance(first) < 1e-5);
}

#[test]
fn moving_a_marker_mirrors_it() {
    let c = Sample::Person.build();
    let mut m = rig::fit_markers(&c.mesh, BodyType::TwoLegs, FitOptions::default());
    let left = m
        .bones
        .iter()
        .position(|b| b.name == "LeftLowerArm")
        .unwrap();
    let right = m
        .bones
        .iter()
        .position(|b| b.name == "RightLowerArm")
        .unwrap();
    m.set(
        MarkerId {
            bone: left,
            tip: false,
        },
        Vec3::new(0.5, 1.3, 0.05),
        true,
    );
    let r = m.heads[right];
    assert!((r - Vec3::new(-0.5, 1.3, 0.05)).length() < 1e-5, "{r}");
    // Middle markers stay on the middle line.
    let neck = m.bones.iter().position(|b| b.name == "Neck").unwrap();
    m.set(
        MarkerId {
            bone: neck,
            tip: false,
        },
        Vec3::new(0.2, 1.5, 0.0),
        true,
    );
    assert_eq!(m.heads[neck].x, m.center_x);
}

#[test]
fn mirrored_pose_swaps_sides() {
    let c = rigged(Sample::Person, BodyType::TwoLegs);
    let sk = c.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    let l = sk.find("LeftUpperArm").unwrap();
    pose.rotate_world(sk, l, Quat::from_rotation_z(-1.0));
    let m = pose.mirrored(sk);
    let lh = pose.joint_positions(sk)[sk.find("LeftHand").unwrap()];
    let rh = m.joint_positions(sk)[sk.find("RightHand").unwrap()];
    assert!(
        (lh.x + rh.x).abs() < 1e-3 && (lh.y - rh.y).abs() < 1e-3,
        "{lh} {rh}"
    );
}

#[test]
fn characters_save_and_load_as_text() {
    let c = rigged(Sample::Animal, BodyType::FourLegs);
    let text = serde_json::to_string(&c).unwrap();
    let back: Character = serde_json::from_str(&text).unwrap();
    assert_eq!(back.skeleton, c.skeleton);
    assert_eq!(back.clips.len(), c.clips.len());
    assert!(back.is_rigged());
}

#[test]
fn one_piece_spins() {
    let c = rigged(Sample::Lantern, BodyType::OnePiece);
    let sk = c.skeleton.as_ref().unwrap();
    let spin = c.clips.iter().find(|k| k.name == "Spin slowly").unwrap();
    let p = spin.sample(sk, &Pose::rest(sk), 1.0);
    let angle = p.local[0].rotation.angle_between(Quat::IDENTITY);
    assert!((angle - std::f32::consts::FRAC_PI_2).abs() < 0.01);
}

#[test]
fn guesses_body_type_from_names() {
    let c = rigged(Sample::Person, BodyType::TwoLegs);
    assert_eq!(
        library::guess_body(c.skeleton.as_ref().unwrap()),
        BodyType::TwoLegs
    );
    let a = rigged(Sample::Animal, BodyType::FourLegs);
    assert_eq!(
        library::guess_body(a.skeleton.as_ref().unwrap()),
        BodyType::FourLegs
    );
}
