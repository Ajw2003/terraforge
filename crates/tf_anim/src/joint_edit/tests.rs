use super::*;
use crate::library;
use crate::pose::Pose;
use crate::rig::{FitOptions, build_skeleton, fit_markers};
use crate::samples::Sample;
use crate::weights::WeightOptions;
use glam::Quat;

const W: f32 = 1.0;

fn tip(bone: usize) -> MarkerId {
    MarkerId { bone, tip: true }
}

fn start(bone: usize) -> MarkerId {
    MarkerId { bone, tip: false }
}

fn bone(m: &Markers, name: &str) -> usize {
    m.bones
        .iter()
        .position(|b| b.name == name)
        .unwrap_or_else(|| panic!("no bone {name}: {:?}", names(m)))
}

fn names(m: &Markers) -> Vec<String> {
    m.bones.iter().map(|b| b.name.clone()).collect()
}

/// One bone up the middle, from (0, 1, 0) to (0, 1.25, 0).
fn empty() -> Markers {
    fit_markers(
        &Sample::Lantern.build().mesh,
        BodyType::Custom,
        FitOptions::default(),
    )
}

/// Body from y 0 to 1, then Chest from 1 to 2, both in the middle.
fn body_and_chest() -> Markers {
    let mut m = empty();
    m.heads[0] = Vec3::ZERO;
    m.tips[0] = Vec3::Y;
    m.center_x = 0.0;
    m.add_after(tip(0), Vec3::new(0.0, 2.0, 0.0), W, true);
    m.rename(1, "Chest");
    m
}

#[test]
fn custom_starts_with_one_bone_up_the_middle() {
    let m = empty();
    assert_eq!(m.body, BodyType::Custom);
    assert_eq!(m.bones.len(), 1);
    assert_eq!(m.handles().len(), 2, "a start dot and an end dot");
    assert!(m.tips[0].y > m.heads[0].y);
}

#[test]
fn adding_after_an_end_makes_a_chain() {
    let mut m = body_and_chest();
    let a = m.add_after(tip(1), Vec3::new(0.0, 3.0, 0.0), W, true);
    let b = m.add_after(a, Vec3::new(0.0, 4.0, 0.0), W, true);
    assert_eq!(m.bones.len(), 4);
    // Each new joint is the end of a new bone, joined after the one before.
    assert_eq!(m.bones[1].tip, TipFrom::Child(2));
    assert_eq!(m.bones[2].tip, TipFrom::Child(3));
    assert_eq!(b, tip(3));
    assert_eq!(m.get(b), Vec3::new(0.0, 4.0, 0.0));
    assert_eq!(m.handles().len(), 5, "4 starts and 1 end");
    assert!(
        m.bones[2..]
            .iter()
            .all(|b| b.added && b.start == Start::Own)
    );
    let sk = build_skeleton(&m);
    assert_eq!(sk.len(), 4);
}

#[test]
fn names_count_up_and_say_the_side() {
    let mut m = body_and_chest();
    let n1 = m.add_after(tip(1), Vec3::new(0.3, 3.0, 0.0), W, false);
    assert_eq!(m.bones[n1.bone].label, "Left joint 1");
    let n2 = m.add_after(n1, Vec3::new(0.5, 4.0, 0.0), W, false);
    assert_eq!(m.bones[n2.bone].label, "Left joint 2");
    m.rename(n2.bone, "Left neck 2");
    let n3 = m.add_after(n2, Vec3::new(0.6, 5.0, 0.0), W, false);
    assert_eq!(m.bones[n3.bone].label, "Left neck 3");
    let mid = m.add_after(start(n1.bone), Vec3::new(0.0, 3.0, 0.5), W, false);
    assert_eq!(m.bones[mid.bone].label, "Joint 1");
}

#[test]
fn side_comes_from_where_the_joint_is() {
    let m = body_and_chest();
    assert_eq!(m.side_at(0.01, 1.0), Side::Middle);
    assert_eq!(m.side_at(0.3, 1.0), Side::Left, "+X is the model's left");
    assert_eq!(m.side_at(-0.3, 1.0), Side::Right);
}

#[test]
fn three_necks_grow_from_one_chest() {
    let mut m = body_and_chest();
    // Middle neck carries on from the chest's end.
    let mid = m.add_after(tip(1), Vec3::new(0.0, 3.0, 0.0), W, true);
    // Side necks branch from that same dot, mirrored.
    let left = m.add_after(start(mid.bone), Vec3::new(0.6, 2.8, 0.0), W, true);
    let lb = left.bone;
    let rb = bone(&m, "Right joint 1");
    assert_eq!(m.bones[lb].label, "Left joint 1");
    for b in [lb, rb] {
        assert_eq!(
            m.bones[b].parent,
            Some(1),
            "joined to the chest, not the middle neck"
        );
        assert_eq!(m.bones[b].start, Start::ParentEnd);
        assert_eq!(m.heads[b], Vec3::new(0.0, 2.0, 0.0));
    }
    assert_eq!(m.bones[lb].side, Side::Left);
    assert_eq!(m.bones[rb].side, Side::Right);
    assert_eq!(m.tips[rb], Vec3::new(-0.6, 2.8, 0.0));
    // The shared dot is shown once.
    let at_dot = m
        .handles()
        .iter()
        .filter(|(_, p, _)| *p == Vec3::new(0.0, 2.0, 0.0))
        .count();
    assert_eq!(at_dot, 1);

    // Turning the middle neck leaves the side necks where they are.
    let sk = build_skeleton(&m);
    let mut pose = Pose::rest(&sk);
    let before = pose.joint_positions(&sk);
    pose.rotate_world(&sk, mid.bone, Quat::from_rotation_z(0.8));
    let after = pose.joint_positions(&sk);
    assert_eq!(before[lb], after[lb]);
    assert_eq!(before[rb], after[rb]);
}

#[test]
fn moving_the_shared_dot_moves_every_branch() {
    let mut m = body_and_chest();
    let mid = m.add_after(tip(1), Vec3::new(0.0, 3.0, 0.0), W, true);
    let left = m.add_after(start(mid.bone), Vec3::new(0.6, 2.8, 0.0), W, false);
    m.set(start(mid.bone), Vec3::new(0.0, 2.2, 0.1), false);
    assert_eq!(m.heads[left.bone], Vec3::new(0.0, 2.2, 0.1));
    assert_eq!(m.tip_of(1), Vec3::new(0.0, 2.2, 0.1));
}

#[test]
fn branch_from_a_free_start_hangs_from_that_bone() {
    let mut m = body_and_chest();
    // The body's start has nothing ending at it: the branch starts there too.
    let tail = m.add_after(start(0), Vec3::new(0.0, -0.5, -0.8), W, true);
    assert_eq!(m.bones[tail.bone].parent, Some(0));
    assert_eq!(m.bones[tail.bone].start, Start::ParentStart);
    assert_eq!(m.heads[tail.bone], Vec3::ZERO);
}

#[test]
fn mirror_from_a_middle_end_makes_two_branches_off_it() {
    let mut m = body_and_chest();
    let left = m.add_after(tip(1), Vec3::new(0.5, 2.5, 0.0), W, true);
    let rb = bone(&m, "Right joint 1");
    assert_eq!(m.bones[left.bone].parent, Some(1));
    assert_eq!(m.bones[rb].parent, Some(1));
    assert_eq!(m.heads[rb], m.heads[left.bone]);
    assert_eq!(m.tips[rb], Vec3::new(-0.5, 2.5, 0.0));
}

#[test]
fn mirror_keeps_middle_joints_on_the_middle_line() {
    let mut m = body_and_chest();
    let a = m.add_after(tip(1), Vec3::new(0.01, 3.0, 0.0), W, true);
    assert_eq!(m.get(a).x, 0.0);
    assert_eq!(m.bones.len(), 3, "no twin for a middle joint");
}

#[test]
fn removing_a_dot_joins_the_rest_to_the_one_before() {
    let mut m = body_and_chest();
    let a = m.add_after(tip(1), Vec3::new(0.0, 3.0, 0.0), W, true);
    m.add_after(a, Vec3::new(0.0, 4.0, 0.0), W, true);
    // Chain: Body, Chest, Joint 1, Joint 2. Remove the start of Joint 1 (y = 2).
    let j1 = bone(&m, "Joint 1");
    m.remove(start(j1), true).unwrap();
    assert_eq!(names(&m), ["Body", "Chest", "Joint 2"]);
    let j2 = bone(&m, "Joint 2");
    assert_eq!(m.bones[j2].parent, Some(1));
    assert_eq!(m.bones[1].tip, TipFrom::Child(j2));
    assert_eq!(
        m.tip_of(1),
        Vec3::new(0.0, 3.0, 0.0),
        "chest now reaches the next dot"
    );
    build_skeleton(&m);
}

#[test]
fn removing_an_end_shortens_the_chain() {
    let mut m = body_and_chest();
    let a = m.add_after(tip(1), Vec3::new(0.0, 3.0, 0.0), W, true);
    m.remove(a, true).unwrap();
    assert_eq!(names(&m), ["Body", "Chest"]);
    assert_eq!(m.bones[1].tip, TipFrom::Own);
    assert_eq!(m.tips[1], Vec3::new(0.0, 2.0, 0.0));
}

#[test]
fn removing_where_branches_start_moves_them_to_the_dot_before() {
    let mut m = body_and_chest();
    let mid = m.add_after(tip(1), Vec3::new(0.0, 3.0, 0.0), W, true);
    let left = m.add_after(start(mid.bone), Vec3::new(0.6, 2.8, 0.0), W, true);
    let left_name = m.bones[left.bone].name.clone();
    m.remove(start(mid.bone), true).unwrap();
    let lb = bone(&m, &left_name);
    let rb = bone(&m, "Right joint 1");
    for b in [lb, rb] {
        assert_eq!(m.bones[b].parent, Some(1));
        assert_eq!(m.heads[b], Vec3::Y, "now start at the chest's start");
    }
    build_skeleton(&m);
}

#[test]
fn mirror_removes_both_sides() {
    let mut m = body_and_chest();
    let left = m.add_after(tip(1), Vec3::new(0.5, 2.5, 0.0), W, true);
    let left2 = m.add_after(left, Vec3::new(0.7, 3.0, 0.0), W, true);
    assert_eq!(m.bones.len(), 6);
    m.remove(left2, true).unwrap();
    assert_eq!(
        names(&m),
        ["Body", "Chest", "Left joint 1", "Right joint 1"]
    );
}

#[test]
fn the_first_joint_goes_only_when_one_chain_follows() {
    let mut m = body_and_chest();
    m.remove(start(0), true).unwrap();
    assert_eq!(names(&m), ["Chest"]);
    assert_eq!(m.bones[0].parent, None);
    assert_eq!(m.remove(start(0), true), Err(EditError::FirstJoint));
    assert_eq!(m.remove(tip(0), true), Err(EditError::FirstJoint));
}

#[test]
fn an_end_with_branches_at_its_start_stays() {
    let mut m = body_and_chest();
    m.add_after(start(1), Vec3::new(0.5, 1.5, 0.0), W, false);
    // Chest's start is the body's end, so that branch hangs from the body.
    assert_eq!(m.bones[2].parent, Some(0));
    // A branch from the first joint's start hangs from the first bone.
    let mut m = body_and_chest();
    m.add_after(start(0), Vec3::new(0.5, -0.5, 0.0), W, false);
    let n = m.bones.len();
    m.remove(tip(1), false).unwrap();
    assert_eq!(m.bones.len(), n - 1);
}

#[test]
fn rejoining_keeps_the_start_and_refuses_loops() {
    let mut m = body_and_chest();
    let a = m.add_after(tip(1), Vec3::new(0.0, 3.0, 0.0), W, true);
    let b = m.add_after(a, Vec3::new(0.0, 4.0, 0.0), W, true);
    let j1 = bone(&m, "Joint 1");
    assert_eq!(m.rejoin(j1, b.bone), Err(EditError::Loop));
    assert_eq!(m.rejoin(j1, j1), Err(EditError::Loop));
    assert!(!m.join_choices(j1).contains(&b.bone));
    let head = m.heads[j1];
    m.rejoin(j1, 0).unwrap();
    assert_eq!(m.bones[j1].parent, Some(0));
    assert_eq!(m.heads[j1], head);
    assert_eq!(m.bones[1].tip, TipFrom::Own, "chest keeps its end");
    assert_eq!(m.tips[1], head);
    assert!(
        m.joined_from(j1).is_some(),
        "a thin line shows what it hangs from"
    );
    assert_eq!(m.rejoin(0, 1), Err(EditError::FirstJoint));
}

#[test]
fn names_stay_unique() {
    let mut m = body_and_chest();
    assert_eq!(m.rename(1, "Body"), "Body 2");
    assert_eq!(m.rename(1, "  "), "Joint");
    assert_eq!(m.rename(1, "Chest"), "Chest");
    assert_eq!(m.rename(1, "Chest"), "Chest", "its own name isn't taken");
}

#[test]
fn edited_person_keeps_its_type_until_a_template_bone_changes() {
    let c = Sample::Person.build();
    let mut m = fit_markers(&c.mesh, BodyType::TwoLegs, FitOptions::default());
    let head = bone(&m, "Head");
    m.add_after(tip(head), m.tips[head] + Vec3::Y * 0.1, 0.5, true);
    assert_eq!(m.body, BodyType::TwoLegs, "adding keeps the walk and poses");
    assert_eq!(
        m.bones[bone(&m, "LeftUpperArm")].unity.as_deref(),
        Some("LeftUpperArm")
    );
    let hand = bone(&m, "LeftHand");
    m.remove(start(hand), true).unwrap();
    assert_eq!(m.body, BodyType::Custom);
    assert!(
        m.bones.iter().all(|b| b.name != "RightHand"),
        "mirror took both hands"
    );
    assert!(
        m.bones
            .iter()
            .any(|b| b.unity.as_deref() == Some("LeftUpperArm")),
        "kept bones keep their Unity names"
    );
}

#[test]
fn three_headed_creature_rigs_and_sways() {
    let mut c = Sample::Person.build();
    let mut m = fit_markers(&c.mesh, BodyType::TwoLegs, FitOptions::default());
    // Two more necks from the end of the chest, left and right.
    let neck = bone(&m, "Neck");
    let at = m.heads[neck];
    let w = 1.0;
    let side = m.add_after(start(neck), at + Vec3::new(0.25, 0.2, 0.0), w, true);
    m.add_after(side, at + Vec3::new(0.35, 0.4, 0.0), w, true);
    m.rename(bone(&m, "Head"), "Middle head");
    assert_eq!(m.body, BodyType::Custom);
    let chest = bone(&m, "Chest");
    let side_necks: Vec<usize> = (0..m.bones.len())
        .filter(|&i| m.bones[i].added && m.bones[i].parent == Some(chest))
        .collect();
    assert_eq!(side_necks.len(), 2);

    c.rig(&m, WeightOptions::default());
    assert!(c.is_rigged());
    let sk = c.skeleton.as_ref().unwrap();
    assert_eq!(sk.len(), m.bones.len());
    let clips = library::starter_clips(sk, BodyType::Custom);
    assert_eq!(clips.len(), 1);
    assert_eq!(clips[0].name, "Sway");
    let rest = Pose::rest(sk);
    let a = clips[0].sample(sk, &rest, 0.0);
    let b = clips[0].sample(sk, &rest, 0.6);
    let moved = a
        .joint_positions(sk)
        .iter()
        .zip(b.joint_positions(sk))
        .filter(|(p, q)| p.distance(*q) > 1e-4)
        .count();
    assert!(moved > sk.len() / 2, "most joints sway, moved {moved}");
}

#[test]
fn old_layouts_without_the_new_fields_still_load() {
    let m = body_and_chest();
    let mut json: serde_json::Value = serde_json::to_value(&m).unwrap();
    for b in json["bones"].as_array_mut().unwrap() {
        let o = b.as_object_mut().unwrap();
        o.remove("added");
        o.remove("start");
    }
    let back: Markers = serde_json::from_value(json).unwrap();
    assert!(back.bones.iter().all(|b| !b.added && b.start == Start::Own));
}

/// A closed box from -0.5 to 0.5 on every axis.
fn cube() -> Mesh {
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) - Vec3::splat(0.5);
    let positions = vec![
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(1., 1., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(1., 0., 1.),
        p(1., 1., 1.),
        p(0., 1., 1.),
    ];
    let indices = vec![
        0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 7, 6, 3, 6, 2, 0, 4, 7, 0, 7, 3,
        1, 2, 6, 1, 6, 5,
    ];
    Mesh {
        positions,
        indices,
        ..Mesh::default()
    }
}

#[test]
fn a_click_lands_half_way_through_the_model() {
    let mesh = cube();
    let hit = inside_point(&mesh, Vec3::new(0.1, 0.2, 5.0), -Vec3::Z).unwrap();
    assert!(hit.distance(Vec3::new(0.1, 0.2, 0.0)) < 1e-5, "{hit}");
    assert_eq!(
        inside_point(&mesh, Vec3::new(3.0, 0.0, 5.0), -Vec3::Z),
        None
    );
}
