//! Animation editing: key shapes, the dope sheet and curve editor, pins,
//! mirroring, layers, retargeting, root motion, loop tools and export.

use glam::{Quat, Vec3};
use tf_anim::export::to_glb;
use tf_anim::import::from_gltf_bytes;
use tf_anim::keys::{self, Channel, KeySel, Part};
use tf_anim::motion::{self, RootMotion};
use tf_anim::posing::{self, ClipPin, Pin};
use tf_anim::retarget::{self, RetargetOptions};
use tf_anim::rig::{FitOptions, fit_markers};
use tf_anim::samples::Sample;
use tf_anim::skeleton::Side;
use tf_anim::weights::WeightOptions;
use tf_anim::{
    BodyType, Character, Clip, Interpolation, Key, Layer, LayerBlend, Pose, Skeleton, Track,
};

fn person_sized(scale: f32) -> Character {
    let mut ch = Sample::Person.build();
    for p in &mut ch.mesh.positions {
        *p *= scale;
    }
    let markers = fit_markers(&ch.mesh, BodyType::TwoLegs, FitOptions::default());
    ch.rig(&markers, WeightOptions::default());
    assert!(ch.is_rigged());
    ch
}

fn person() -> Character {
    person_sized(1.0)
}

fn walk(ch: &Character) -> Clip {
    ch.clips
        .iter()
        .find(|c| c.name == "Walk in place")
        .unwrap()
        .clone()
}

fn joint(sk: &Skeleton, pose: &Pose, name: &str) -> Vec3 {
    pose.joint_positions(sk)[sk.find(name).unwrap()]
}

fn one_track(keys: &[(f32, f32)], shape: Interpolation) -> Track {
    Track {
        bone: "Hips".into(),
        translation: keys
            .iter()
            .map(|&(t, v)| Key::new(t, Vec3::new(v, 0.0, 0.0)))
            .collect(),
        interpolation: shape,
        ..Default::default()
    }
}

// ------------------------------------------------------------ Key shapes

#[test]
fn key_shapes_move_between_keys_as_named() {
    let keys = [(0.0, 0.0), (1.0, 1.0)];
    let at = |shape, t| one_track(&keys, shape).sample_translation(t).unwrap().x;
    assert!((at(Interpolation::Linear, 0.5) - 0.5).abs() < 1e-5);
    assert_eq!(at(Interpolation::Step, 0.99), 0.0);
    assert!((at(Interpolation::Ease, 0.5) - 0.5).abs() < 1e-5);
    assert!(
        at(Interpolation::Ease, 0.1) < 0.05,
        "eases out of the first key"
    );
    // Smooth goes through every key and bends between them.
    let three = [(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)];
    let smooth = one_track(&three, Interpolation::Smooth);
    let linear = one_track(&three, Interpolation::Linear);
    for &(t, v) in &three {
        assert!((smooth.sample_translation(t).unwrap().x - v).abs() < 1e-5);
    }
    assert!(smooth.sample_translation(0.8).unwrap().x > linear.sample_translation(0.8).unwrap().x);
}

#[test]
fn a_key_can_override_its_track_shape() {
    let mut track = one_track(&[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)], Interpolation::Linear);
    track.translation[1].shape = Some(Interpolation::Step);
    assert!((track.sample_translation(0.5).unwrap().x - 0.5).abs() < 1e-5);
    assert_eq!(track.sample_translation(1.5).unwrap().x, 1.0);
}

#[test]
fn smooth_turns_stay_unit_length() {
    let track = Track {
        bone: "Head".into(),
        rotation: [0.0f32, 90.0, -40.0, 170.0]
            .iter()
            .enumerate()
            .map(|(i, d)| Key::new(i as f32, Quat::from_rotation_y(d.to_radians())))
            .collect(),
        interpolation: Interpolation::Smooth,
        ..Default::default()
    };
    for i in 0..=30 {
        let q = track.sample_rotation(i as f32 * 0.1).unwrap();
        assert!((q.length() - 1.0).abs() < 1e-4);
    }
}

#[test]
fn clips_saved_before_key_shapes_still_load() {
    let old = r#"{"name":"Old","length":1.0,"looping":true,"tracks":[{"bone":"Hips",
        "translation":[{"time":0.0,"value":[0.0,1.0,0.0]}],"rotation":[],"scale":[],
        "interpolation":"Linear"}]}"#;
    let clip: Clip = serde_json::from_str(old).unwrap();
    assert_eq!(clip.tracks[0].translation[0].shape, None);
    assert!(clip.layers.is_empty());
}

// ------------------------------------------------------------ Dope sheet

#[test]
fn record_from_pose_then_move_copy_and_delete_keys() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut clip = Clip {
        name: "New".into(),
        length: 1.0,
        looping: true,
        ..Default::default()
    };
    let mut pose = Pose::rest(sk);
    let arm = sk.find("LeftUpperArm").unwrap();
    pose.rotate_world(sk, arm, Quat::from_rotation_z(-1.0));
    let bones = keys::bones_to_key(&clip, None, sk, &pose);
    assert_eq!(bones, vec![arm], "only the moved bone is worth keying");
    assert_eq!(keys::key_pose(&mut clip, None, sk, &pose, 0.5, &bones), 1);
    let rows = keys::rows(&clip, None);
    assert_eq!(rows, vec![("LeftUpperArm".to_string(), vec![0.5])]);
    let sampled = clip.sample(sk, &Pose::rest(sk), 0.5);
    assert!(
        sampled.local[arm]
            .rotation
            .angle_between(pose.local[arm].rotation)
            < 1e-4
    );

    // Move it later, past the end: the clip grows.
    let moved = keys::move_keys(&mut clip, None, &[KeySel::new("LeftUpperArm", 0.5)], 0.75);
    assert!((moved[0].time - 1.25).abs() < 1e-5);
    assert!((clip.length - 1.25).abs() < 1e-5);

    // Copy and paste onto the other side, mirrored.
    let copied = keys::copy_keys(&clip, None, &moved);
    assert_eq!(copied.count(), 1);
    let pasted = keys::paste_keys(&mut clip, None, &copied, 0.25, Some(sk));
    assert_eq!(pasted, vec![KeySel::new("RightUpperArm", 0.25)]);
    let p = clip.sample(sk, &Pose::rest(sk), 0.25);
    let l = joint(sk, &clip.sample(sk, &Pose::rest(sk), 1.25), "LeftHand");
    let r = joint(sk, &p, "RightHand");
    assert!(
        (l.x + r.x).abs() < 0.02 && (l.y - r.y).abs() < 0.02,
        "{l} vs {r}"
    );

    // Shapes and delete.
    keys::set_shape(&mut clip, None, &pasted, Interpolation::Step);
    assert_eq!(
        clip.track("RightUpperArm").unwrap().rotation[0].shape,
        Some(Interpolation::Step)
    );
    assert_eq!(keys::delete_keys(&mut clip, None, &pasted), 1);
    assert!(clip.track("RightUpperArm").is_none());
}

#[test]
fn box_select_picks_keys_in_range() {
    let ch = person();
    let w = walk(&ch);
    let bones = vec!["LeftUpperLeg".to_string()];
    let sel = keys::select_range(&w, None, &bones, 0.2, 0.55);
    let times: Vec<f32> = sel.iter().map(|s| s.time).collect();
    assert_eq!(times, vec![0.25, 0.375, 0.5]);
}

// ------------------------------------------------------------ Curves

#[test]
fn curve_editor_reads_and_sets_turns_in_degrees() {
    let ch = person();
    let mut w = walk(&ch);
    let ch_x = Channel {
        bone: "LeftUpperLeg".into(),
        part: Part::Turn,
        axis: 0,
    };
    let track = w.track("LeftUpperLeg").unwrap();
    assert!(keys::channels(track).contains(&ch_x));
    let curve = keys::curve_keys(&w, None, &ch_x);
    assert_eq!(curve.len(), 9);
    let swing = curve.iter().map(|k| k.value).fold(f32::MIN, f32::max)
        - curve.iter().map(|k| k.value).fold(f32::MAX, f32::min);
    assert!(swing > 20.0, "the thigh swings {swing} degrees");

    assert!(keys::set_curve_value(&mut w, None, &ch_x, 0.25, 30.0));
    let after = keys::curve_keys(&w, None, &ch_x);
    assert!((after[2].value - 30.0).abs() < 0.01, "{}", after[2].value);
    // The line has no jumps of a whole turn.
    let line = keys::curve_line(&w, None, &ch_x, 0.0, 1.0, 100);
    assert!(line.windows(2).all(|p| (p[1].1 - p[0].1).abs() < 30.0));
}

#[test]
fn smoothing_calms_jitter_but_keeps_the_ends() {
    let jitter: Vec<(f32, f32)> = (0..20)
        .map(|i| (i as f32 * 0.1, if i % 2 == 0 { 0.1 } else { -0.1 }))
        .collect();
    let mut clip = Clip {
        name: "Jitter".into(),
        length: 1.9,
        tracks: vec![one_track(&jitter, Interpolation::Linear)],
        ..Default::default()
    };
    keys::smooth_keys(&mut clip, None, &[], 1.0, 3);
    let xs: Vec<f32> = clip.tracks[0]
        .translation
        .iter()
        .map(|k| k.value.x)
        .collect();
    assert_eq!(xs[0], 0.1);
    assert_eq!(*xs.last().unwrap(), -0.1);
    assert!(xs[5..15].iter().all(|x| x.abs() < 0.02), "{xs:?}");
}

// ------------------------------------------------------------ Pins and mirror

#[test]
fn pinned_feet_stay_put_when_the_hips_drop() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    let foot = sk.find("LeftFoot").unwrap();
    let pins = [Pin::here(&pose, sk, foot)];
    let before = joint(sk, &pose, "LeftFoot");
    let hips = sk.find("Hips").unwrap();
    pose.local[hips].translation.y -= 0.2;
    posing::hold_pins(&mut pose, sk, &pins);
    assert!(joint(sk, &pose, "LeftFoot").distance(before) < 0.005);
    // The knee bent to make room.
    let knee = joint(sk, &pose, "LeftLowerLeg");
    assert!(knee.z > 0.02 || knee.z < -0.02, "knee {knee}");
}

#[test]
fn foot_lock_holds_a_foot_through_part_of_a_clip() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut w = walk(&ch);
    let rest = Pose::rest(sk);
    let slide_before = joint(sk, &w.sample(sk, &rest, 0.6), "LeftFoot").distance(joint(
        sk,
        &w.sample(sk, &rest, 0.4),
        "LeftFoot",
    ));
    assert!(slide_before > 0.1);
    let pin = ClipPin {
        bone: "LeftFoot".into(),
        from: 0.4,
        to: 0.6,
        blend: 0.1,
    };
    assert!(posing::lock_in_clip(&mut w, sk, &pin, 30.0) > 0);
    let held = joint(sk, &w.sample(sk, &rest, 0.4), "LeftFoot");
    for t in [0.45, 0.5, 0.55, 0.6] {
        let at = joint(sk, &w.sample(sk, &rest, t), "LeftFoot");
        assert!(at.distance(held) < 0.03, "at {t}: {at} vs {held}");
    }
}

#[test]
fn mirrored_walk_leads_with_the_other_leg() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let w = walk(&ch);
    let m = posing::mirror_clip(&w, sk);
    let rest = Pose::rest(sk);
    let a = joint(sk, &w.sample(sk, &rest, 0.25), "LeftFoot");
    let b = joint(sk, &m.sample(sk, &rest, 0.25), "RightFoot");
    assert!(
        (a.x + b.x).abs() < 0.01 && (a.z - b.z).abs() < 0.01,
        "{a} vs {b}"
    );
}

#[test]
fn copy_side_puts_the_left_arm_on_the_right() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(sk);
    pose.rotate_world(
        sk,
        sk.find("LeftUpperArm").unwrap(),
        Quat::from_rotation_z(-1.0),
    );
    let both = pose.copy_side(sk, Side::Left);
    let l = joint(sk, &both, "LeftHand");
    let r = joint(sk, &both, "RightHand");
    assert!((l.x + r.x).abs() < 0.01 && (l.y - r.y).abs() < 0.01);
}

// ------------------------------------------------------------ Layers

#[test]
fn additive_layer_nods_on_top_of_the_walk() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut w = walk(&ch);
    let rest = Pose::rest(sk);
    let plain = w.sample(sk, &rest, 0.25);

    let head = sk.find("Head").unwrap();
    let mut layer = Layer::new("Nod", LayerBlend::Add);
    let nod = sk.bones[head].rest.rotation * Quat::from_rotation_x(0.4);
    layer.track_mut("Head").rotation = vec![Key::new(0.0, nod), Key::new(1.0, nod)];
    w.layers.push(layer);

    let layered = w.sample(sk, &rest, 0.25);
    let turned = plain.local[head]
        .rotation
        .angle_between(layered.local[head].rotation);
    assert!((turned - 0.4).abs() < 1e-3, "head turned {turned}");
    // The legs still walk.
    let leg = sk.find("LeftUpperLeg").unwrap();
    assert!(
        plain.local[leg]
            .rotation
            .angle_between(layered.local[leg].rotation)
            < 1e-5
    );

    w.layers[0].muted = true;
    assert_eq!(w.sample(sk, &rest, 0.25), plain);
    w.layers[0].muted = false;
    w.layers[0].weight = 0.5;
    let half = w.sample(sk, &rest, 0.25);
    let turned = plain.local[head]
        .rotation
        .angle_between(half.local[head].rotation);
    assert!((turned - 0.2).abs() < 1e-3);
}

#[test]
fn keying_a_pose_into_a_layer_gives_that_pose() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut w = walk(&ch);
    w.layers.push(Layer::new("Fix arm", LayerBlend::Add));
    let rest = Pose::rest(sk);
    let mut wanted = w.sample(sk, &rest, 0.5);
    let arm = sk.find("LeftUpperArm").unwrap();
    wanted.rotate_world(sk, arm, Quat::from_rotation_x(0.7));
    keys::key_pose(&mut w, Some(0), sk, &wanted, 0.5, &[arm]);
    let got = w.sample(sk, &rest, 0.5);
    assert!(
        got.local[arm]
            .rotation
            .angle_between(wanted.local[arm].rotation)
            < 1e-3
    );
    // Merging the layer in plays the same.
    let merged = tf_anim::bake::merge_layers(&w, sk, 30.0);
    assert!(merged.layers.is_empty());
    for t in [0.0, 0.33, 0.5, 0.9] {
        let a = w.sample(sk, &rest, t);
        let b = merged.sample(sk, &rest, t);
        for (x, y) in a.local.iter().zip(&b.local) {
            assert!(x.rotation.angle_between(y.rotation) < 0.02, "at {t}");
        }
    }
}

// ------------------------------------------------------------ Retargeting

#[test]
fn humanoid_clip_plays_on_a_smaller_humanoid() {
    let big = person();
    let small = person_sized(0.6);
    let (bs, ss) = (
        big.skeleton.as_ref().unwrap(),
        small.skeleton.as_ref().unwrap(),
    );
    let map = retarget::auto_map(bs, ss);
    assert_eq!(map.len(), ss.len(), "every bone pairs by name");

    let mut w = walk(&big);
    motion::add_travel(&mut w, bs, 1.0);
    let out = retarget::retarget_clip(&w, bs, ss, &map, &RetargetOptions::default());
    assert_eq!(out.name, w.name);
    let speed = motion::ground_speed(&out, ss);
    assert!((speed - 0.6).abs() < 0.05, "steps scale with size: {speed}");
    // Same joint angles.
    let thigh = (
        bs.find("LeftUpperLeg").unwrap(),
        ss.find("LeftUpperLeg").unwrap(),
    );
    let a = w.sample(bs, &Pose::rest(bs), 0.25).world(bs)[thigh.0];
    let b = out.sample(ss, &Pose::rest(ss), 0.25).world(ss)[thigh.1];
    let (_, ra, _) = a.to_scale_rotation_translation();
    let (_, rb, _) = b.to_scale_rotation_translation();
    assert!(ra.angle_between(rb) < 0.02);
}

#[test]
fn mixamo_names_pair_with_terraforge_names() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut mixamo = sk.clone();
    for b in &mut mixamo.bones {
        b.unity = None;
        b.name = match b.name.as_str() {
            "LeftUpperArm" => "mixamorig:LeftArm".into(),
            "LeftLowerArm" => "mixamorig:LeftForeArm".into(),
            "LeftUpperLeg" => "mixamorig:LeftUpLeg".into(),
            "LeftLowerLeg" => "mixamorig:LeftLeg".into(),
            other => format!("mixamorig:{other}"),
        };
    }
    let map = retarget::auto_map(&mixamo, sk);
    assert!(
        map.len() >= sk.len() - 2,
        "paired {} of {}",
        map.len(),
        sk.len()
    );
    let fore = sk.find("LeftLowerArm").unwrap();
    let src = map.source_of(fore).unwrap();
    assert_eq!(mixamo.bones[src].name, "mixamorig:LeftForeArm");
}

#[test]
fn a_pose_rig_plays_a_t_pose_clip_with_arms_where_meant() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    // The same body with its arms resting 45 degrees down (an A-pose rig).
    let mut a_pose = sk.clone();
    for (name, sign) in [("LeftUpperArm", -1.0f32), ("RightUpperArm", 1.0)] {
        let i = a_pose.find(name).unwrap();
        a_pose.bones[i].rest.rotation =
            Quat::from_rotation_z(sign * 45f32.to_radians()) * a_pose.bones[i].rest.rotation;
    }
    let map = retarget::auto_map(sk, &a_pose);
    let opts = RetargetOptions::default();
    let out = retarget::retarget_pose(sk, &Pose::rest(sk), &a_pose, &map, &opts);
    let dir = |s: &Skeleton, p: &Pose| {
        let seg = p.bone_segments(s)[s.find("LeftUpperArm").unwrap()];
        (seg.1 - seg.0).normalize()
    };
    assert!(dir(&a_pose, &out).dot(dir(sk, &Pose::rest(sk))) > 0.999);
    // Without matching rest poses the arm stays down.
    let plain = RetargetOptions {
        match_rest: false,
        ..opts
    };
    let out = retarget::retarget_pose(sk, &Pose::rest(sk), &a_pose, &map, &plain);
    assert!(dir(&a_pose, &out).dot(dir(sk, &Pose::rest(sk))) < 0.8);
}

// ------------------------------------------------------------ Root motion and loops

#[test]
fn travel_can_be_added_and_taken_out() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut w = walk(&ch);
    assert_eq!(RootMotion::of(&w, sk), RootMotion::InPlace);
    motion::add_travel(&mut w, sk, 1.4);
    assert!((motion::ground_speed(&w, sk) - 1.4).abs() < 0.01);
    assert_eq!(RootMotion::of(&w, sk), RootMotion::Travels);
    let removed = motion::remove_travel(&mut w, sk);
    assert!((removed.z - 1.4).abs() < 0.02, "{removed}");
    assert!(motion::ground_speed(&w, sk) < 0.01);
}

#[test]
fn closing_a_loop_makes_the_end_meet_the_start() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let mut w = walk(&ch);
    // Spoil the last key of the head.
    let head = sk.find("Head").unwrap();
    let start = w.sample(sk, &Pose::rest(sk), 0.0);
    keys::key_pose(&mut w, None, sk, &start, 0.0, &[head]);
    let mut pose = w.sample(sk, &Pose::rest(sk), 1.0);
    pose.rotate_world(sk, head, Quat::from_rotation_y(0.5));
    keys::key_pose(&mut w, None, sk, &pose, 1.0, &[head]);
    let gap = motion::loop_gap(&w, sk);
    assert!(!gap.is_seamless());
    assert_eq!(gap.bone.as_deref(), Some(sk.bones[head].label.as_str()));

    motion::close_loop(&mut w, sk, 0.3);
    assert!(
        motion::loop_gap(&w, sk).is_seamless(),
        "{:?}",
        motion::loop_gap(&w, sk)
    );
    // The start is untouched.
    let a = walk(&ch).sample(sk, &Pose::rest(sk), 0.1);
    let b = w.sample(sk, &Pose::rest(sk), 0.1);
    assert!(a.local[head].rotation.angle_between(b.local[head].rotation) < 1e-4);
}

#[test]
fn shifting_the_loop_start_and_trimming() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let w = walk(&ch);
    let rest = Pose::rest(sk);
    let mut shifted = w.clone();
    motion::shift_start(&mut shifted, 0.5);
    for t in [0.0, 0.1, 0.3, 0.6] {
        let a = joint(sk, &w.sample(sk, &rest, t + 0.5), "LeftFoot");
        let b = joint(sk, &shifted.sample(sk, &rest, t), "LeftFoot");
        assert!(a.distance(b) < 0.01, "at {t}: {a} vs {b}");
    }
    assert!(motion::loop_gap(&shifted, sk).is_seamless());

    let mut cut = w.clone();
    motion::trim(&mut cut, 0.25, 0.75);
    assert!((cut.length - 0.5).abs() < 1e-5);
    let a = joint(sk, &w.sample(sk, &rest, 0.4), "LeftFoot");
    let b = joint(sk, &cut.sample(sk, &rest, 0.15), "LeftFoot");
    assert!(a.distance(b) < 1e-3);
}

// ------------------------------------------------------------ Export

#[test]
fn smooth_keys_and_layers_export_as_plain_keys_that_play_the_same() {
    let mut ch = person();
    let sk = ch.skeleton.clone().unwrap();
    let mut w = walk(&ch);
    keys::set_shape_all(&mut w, None, Interpolation::Smooth);
    let mut layer = Layer::new("Look", LayerBlend::Add);
    let head = sk.find("Head").unwrap();
    let turn = sk.bones[head].rest.rotation * Quat::from_rotation_y(0.5);
    layer.track_mut("Head").rotation = vec![
        Key::new(0.0, sk.bones[head].rest.rotation),
        Key::new(1.0, turn),
    ];
    w.layers.push(layer);
    w.name = "Smooth walk".into();
    ch.clips.push(w.clone());

    let bytes = to_glb(&ch, None);
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json = std::str::from_utf8(&bytes[20..20 + json_len]).unwrap();
    assert!(!json.contains("CUBICSPLINE"));

    let back = from_gltf_bytes(&bytes, "Person").unwrap().character;
    let got = back.clips.iter().find(|c| c.name == "Smooth walk").unwrap();
    assert!(got.layers.is_empty());
    let rest = Pose::rest(&sk);
    let bsk = back.skeleton.as_ref().unwrap();
    for t in [0.05, 0.3, 0.52, 0.8] {
        let a = joint(&sk, &w.sample(&sk, &rest, t), "LeftFoot");
        let b = joint(bsk, &got.sample(bsk, &Pose::rest(bsk), t), "LeftFoot");
        assert!(a.distance(b) < 0.01, "foot at {t}: {a} vs {b}");
        let ha = w.sample(&sk, &rest, t).world(&sk)[head];
        let hb = got.sample(bsk, &Pose::rest(bsk), t).world(bsk)[bsk.find("Head").unwrap()];
        let (_, qa, _) = ha.to_scale_rotation_translation();
        let (_, qb, _) = hb.to_scale_rotation_translation();
        assert!(qa.angle_between(qb) < 0.02, "head at {t}");
    }
}

#[test]
fn every_starter_clip_loops_without_a_hitch() {
    use tf_anim::rig::{BodyType as B, FitOptions as F};
    for (sample, body) in [
        (Sample::Person, B::TwoLegs),
        (Sample::Animal, B::FourLegs),
        (Sample::Snake, B::Chain),
        (Sample::Lantern, B::OnePiece),
    ] {
        let mut c = sample.build();
        let m = fit_markers(&c.mesh, body, F::default());
        c.rig(&m, WeightOptions::default());
        let sk = c.skeleton.as_ref().unwrap();
        for clip in c.clips.iter().filter(|c| c.looping) {
            let gap = motion::loop_gap(clip, sk);
            assert!(gap.degrees < 1.0, "{body:?} {}: {gap:?}", clip.name);
        }
    }
}

// ------------------------------------------- Keys from Eden's Blender keymap

#[test]
fn keys_at_a_time_and_jumping_between_keys() {
    let ch = person();
    let clip = walk(&ch);
    let rows = keys::rows(&clip, None);
    let (bone, times) = &rows[0];
    let t = times[1];

    // Alt+I: every bone keyed at that time, or only the named ones.
    let at = keys::keys_at(&clip, None, t, None);
    assert!(at.len() > 1 && at.iter().all(|k| (k.time - t).abs() < keys::SAME_TIME));
    let only = keys::keys_at(&clip, None, t, Some(std::slice::from_ref(bone)));
    assert_eq!(only, vec![KeySel::new(bone, t)]);
    assert!(keys::keys_at(&clip, None, t + 0.0123, None).is_empty());

    // A: every diamond.
    let all = keys::all_keys(&clip, None);
    let count: usize = rows.iter().map(|(_, t)| t.len()).sum();
    assert_eq!(all.len(), count);

    // Jumping from key to key.
    assert_eq!(keys::next_key_time(&clip, None, t, true), Some(times[2]));
    assert_eq!(keys::next_key_time(&clip, None, t, false), Some(times[0]));
    assert_eq!(keys::next_key_time(&clip, None, clip.length, true), None);
    assert_eq!(keys::next_key_time(&clip, None, 0.0, false), None);
}

#[test]
fn clearing_a_bone_puts_only_that_part_back_to_rest() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let arm = sk.find("LeftUpperArm").unwrap();
    let mut pose = Pose::rest(sk);
    let rest = pose.local[arm];
    pose.local[arm].rotation = Quat::from_rotation_z(0.8) * rest.rotation;
    pose.local[arm].translation += Vec3::new(0.0, 0.1, 0.0);
    pose.local[arm].scale = Vec3::splat(1.5);

    // Alt+R puts the turn back and leaves the rest.
    posing::clear_part(&mut pose, sk, &[arm], Part::Turn);
    assert!(pose.local[arm].rotation.angle_between(rest.rotation) < 1e-5);
    assert!((pose.local[arm].scale - Vec3::splat(1.5)).length() < 1e-6);

    posing::clear_part(&mut pose, sk, &[arm], Part::Position);
    posing::clear_part(&mut pose, sk, &[arm], Part::Size);
    assert_eq!(pose.local[arm], rest);
}

#[test]
fn f5_and_shift_f5_add_and_take_out_a_frame() {
    let ch = person();
    let mut clip = walk(&ch);
    let mut slump = Layer::new("Slump", LayerBlend::Add);
    slump.tracks = vec![one_track(&[(0.2, 0.0), (0.8, 1.0)], Interpolation::Linear)];
    clip.layers.push(slump);
    let frame = 1.0 / 30.0;
    let length = clip.length;
    let (bone, times) = keys::rows(&clip, None)[0].clone();
    let at = times[1];

    // F5 at a key: that key stays, later ones move one frame on.
    let mut more = clip.clone();
    keys::insert_time(&mut more, at, frame);
    assert!((more.length - (length + frame)).abs() < 1e-5);
    let moved = &keys::rows(&more, None)[0];
    assert_eq!(moved.0, bone);
    assert!((moved.1[1] - at).abs() < 1e-5);
    assert!((moved.1[2] - (times[2] + frame)).abs() < 1e-5);
    let layer_times = keys::rows(&more, Some(0))[0].1.clone();
    assert!((layer_times[1] - (0.8 + frame)).abs() < 1e-5);

    // Shift+F5 on the added (empty) frame takes it back out.
    let gone = keys::remove_time(&mut more, at + frame, frame);
    assert_eq!(gone, 0, "no key sits in the added frame");
    for ((_, a), (_, b)) in keys::rows(&more, None)
        .iter()
        .zip(keys::rows(&clip, None).iter())
    {
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4));
    }

    // Shift+F5 on a key's frame removes that column of keys.
    let mut less = clip.clone();
    assert!(keys::remove_time(&mut less, at, frame) > 0);
    assert!(
        keys::keys_at(&less, None, at, None).len() < keys::keys_at(&clip, None, at, None).len()
            || times[2] - at <= frame + 1e-4
    );
    assert!((less.length - (length - frame)).abs() < 1e-5);
}

#[test]
fn shift_w_e_r_key_one_part_only() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let arm = sk.find("LeftUpperArm").unwrap();
    let mut clip = Clip {
        name: "Test".into(),
        length: 1.0,
        ..Default::default()
    };
    let pose = Pose::rest(sk);
    keys::key_part(&mut clip, None, sk, &pose, 0.5, &[arm], Part::Size);
    let track = &clip.tracks[0];
    assert_eq!(track.scale.len(), 1);
    assert!(track.rotation.is_empty() && track.translation.is_empty());
}

#[test]
fn pose_copy_and_mirrored_paste_go_by_bone_name() {
    let ch = person();
    let sk = ch.skeleton.as_ref().unwrap();
    let left = sk.find("LeftUpperArm").unwrap();
    let right = sk.find("RightUpperArm").unwrap();
    let mut pose = Pose::rest(sk);
    pose.local[left].rotation = Quat::from_rotation_z(0.9) * pose.local[left].rotation;
    let copied = posing::copy_pose(&pose, sk, &[left]);

    // Ctrl+V onto a fresh pose puts the same turn on the same bone.
    let mut other = Pose::rest(sk);
    assert_eq!(
        posing::paste_pose(&mut other, sk, &copied, false),
        vec![left]
    );
    assert_eq!(other.local[left], pose.local[left]);

    // Ctrl+Shift+V puts it on the right arm, flipped: the joints mirror.
    let mut other = Pose::rest(sk);
    assert_eq!(
        posing::paste_pose(&mut other, sk, &copied, true),
        vec![right]
    );
    let l = joint(sk, &pose, "LeftHand");
    let r = joint(sk, &other, "RightHand");
    assert!((Vec3::new(-l.x, l.y, l.z) - r).length() < 1e-3, "{l} {r}");
}
