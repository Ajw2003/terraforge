//! End-to-end checks of sequences: cuts, clip strips, character poses,
//! playback, saving, and the Unity file.

use glam::Vec3;
use tf_anim::rig::{self, BodyType, FitOptions};
use tf_anim::samples::Sample;
use tf_anim::weights::WeightOptions;
use tf_anim::{Character, library};
use tf_timeline::sequence::strip_weights;
use tf_timeline::*;

fn cam(x: f32, turn: f32) -> CameraPose {
    CameraPose {
        position: Vec3::new(x, 2.0, 0.0),
        turn,
        tilt: 0.0,
        fov: 50.0,
    }
}

fn camera_track(seq: &mut Sequence, name: &str, keys: &[(f32, CameraPose, Ease)]) -> u32 {
    let mut ch = Channel::default();
    for (t, v, e) in keys {
        ch.set(*t, *v, *e);
    }
    seq.add_track(name, TrackKind::Camera { keys: ch })
}

#[test]
fn cuts_pick_the_shot_camera() {
    let mut seq = Sequence::default();
    let a = camera_track(&mut seq, "Wide", &[(0.0, cam(0.0, 0.0), Ease::Steady)]);
    let b = camera_track(&mut seq, "Close", &[(0.0, cam(5.0, 90.0), Ease::Steady)]);
    assert_eq!(seq.shot_camera(3.0), Some(a), "no cuts: the first camera");
    seq.set_cut(4.0, b);
    seq.set_cut(0.0, a);
    assert_eq!(seq.shot_camera(3.99), Some(a));
    assert_eq!(seq.shot_camera(4.0), Some(b));
    assert_eq!(seq.shots(), vec![(a, 0.0, 4.0), (b, 4.0, 10.0)]);
    let s = seq.sample(5.0, |_, _| None);
    assert_eq!(s.shot.map(|c| c.0), Some(b));
    assert_eq!(s.shot.unwrap().1.position.x, 5.0);
    // Removing a camera removes its cuts.
    seq.remove_track(b);
    assert_eq!(seq.shots(), vec![(a, 0.0, 10.0)]);
}

#[test]
fn camera_moves_with_its_ease() {
    let mut seq = Sequence::default();
    camera_track(
        &mut seq,
        "Dolly",
        &[
            (0.0, cam(0.0, 0.0), Ease::Smooth),
            (2.0, cam(10.0, 40.0), Ease::Smooth),
        ],
    );
    let mid = seq.sample(1.0, |_, _| None).shot.unwrap().1;
    assert!((mid.position.x - 5.0).abs() < 1e-4);
    let early = seq.sample(0.2, |_, _| None).shot.unwrap().1;
    assert!(
        early.position.x < 1.0,
        "smooth start moves slowly at first: {}",
        early.position.x
    );
}

#[test]
fn overlapping_strips_cross_fade() {
    let mut a = Strip::new("Walk", 0.0, 4.0, true);
    a.blend_out = 0.5; // ignored: the next strip overlaps
    let b = Strip::new("Wave", 3.0, 3.0, false);
    let len = |_: &str| Some(1.0);
    let w = strip_weights(&[b.clone(), a.clone()], 3.5, len);
    assert_eq!(w.len(), 2);
    assert_eq!((w[0].clip.as_str(), w[0].weight), ("Walk", 1.0));
    assert_eq!(w[1].clip, "Wave");
    assert!(
        (w[1].weight - 0.5).abs() < 1e-5,
        "half way through the 1 s overlap"
    );
    // Looping wraps clip time; a non-looping strip holds its last frame.
    assert!((w[0].time - 0.5).abs() < 1e-5);
    let late = strip_weights(&[b], 5.9, len);
    assert!(late[0].time > 0.99 && late[0].time < 1.0);
}

#[test]
fn strip_fades_in_and_out_on_its_own() {
    let mut s = Strip::new("Wave", 1.0, 2.0, false);
    s.blend_in = 0.5;
    s.blend_out = 1.0;
    let at = |t| {
        strip_weights(std::slice::from_ref(&s), t, |_| Some(2.0))
            .first()
            .map(|w| w.weight)
    };
    assert_eq!(at(0.5), None, "before the strip");
    assert!((at(1.25).unwrap() - 0.5).abs() < 1e-5);
    assert_eq!(at(1.75), Some(1.0));
    assert!((at(2.5).unwrap() - 0.5).abs() < 1e-5);
    assert_eq!(at(3.0), None, "after the strip");
}

#[test]
fn speed_and_trim_change_clip_time() {
    let mut s = Strip::new("Walk", 2.0, 4.0, false);
    s.clip_in = 0.5;
    s.speed = 2.0;
    assert!((s.clip_time(2.25, 10.0) - 1.0).abs() < 1e-5);
}

fn rigged_person() -> Character {
    let mut c = Sample::Person.build();
    let m = rig::fit_markers(&c.mesh, BodyType::TwoLegs, FitOptions::default());
    c.rig(&m, WeightOptions::default());
    let skel = c.skeleton.clone().unwrap();
    c.clips = library::starter_clips(&skel, BodyType::TwoLegs);
    c
}

#[test]
fn character_track_poses_the_character() {
    let ch = rigged_person();
    let skel = ch.skeleton.as_ref().unwrap();
    let wave = ch
        .clips
        .iter()
        .find(|c| c.name.starts_with("Wave"))
        .expect("a wave clip")
        .clone();
    let mut seq = Sequence::default();
    let target = Target::Character(0);
    seq.add_track(
        "Person: clips",
        TrackKind::Clips {
            target: target.clone(),
            strips: vec![Strip::new(&wave.name, 1.0, wave.length, false)],
        },
    );
    let rest = ch.rest_pose().unwrap();
    let len = |_: &Target, n: &str| pose::clip_length(&ch, n);
    // Before the strip: rest pose.
    let s = seq.sample(0.5, len);
    assert_eq!(
        pose::character_pose(&ch, &rest, &s.clips[0].1).unwrap(),
        rest
    );
    // During: the same pose as the clip itself.
    let t = 1.0 + wave.length * 0.4;
    let s = seq.sample(t, len);
    let got = pose::character_pose(&ch, &rest, &s.clips[0].1).unwrap();
    let want = wave.sample(skel, &rest, wave.length * 0.4);
    for (a, b) in got.local.iter().zip(&want.local) {
        assert!(a.rotation.angle_between(b.rotation) < 1e-4);
    }
    assert_ne!(got, rest);
}

#[test]
fn place_track_moves_a_character() {
    let mut seq = Sequence::default();
    let mut keys = Channel::default();
    keys.set(0.0, Place::default(), Ease::Steady);
    keys.set(
        4.0,
        Place {
            position: Vec3::new(8.0, 0.0, 0.0),
            turn: 90.0,
            size: 1.0,
        },
        Ease::Steady,
    );
    seq.add_track(
        "Person: place",
        TrackKind::Place {
            target: Target::Character(0),
            keys,
        },
    );
    let s = seq.sample(1.0, |_, _| None);
    assert_eq!(s.places[0].0, Target::Character(0));
    assert!((s.places[0].1.position.x - 2.0).abs() < 1e-5);
    assert!((s.places[0].1.turn - 22.5).abs() < 1e-4);
}

#[test]
fn playback_loops_or_stops() {
    let mut p = Playback {
        time: 9.5,
        playing: true,
        looping: false,
    };
    p.advance(1.0, 10.0);
    assert_eq!((p.time, p.playing), (10.0, false));
    let mut p = Playback {
        time: 9.5,
        playing: true,
        looping: true,
    };
    p.advance(1.0, 10.0);
    assert!((p.time - 0.5).abs() < 1e-5 && p.playing);
    let mut p = Playback::default();
    assert!(!p.advance(1.0, 10.0), "paused does not move");
}

#[test]
fn frames_and_snapping() {
    let mut seq = Sequence::default();
    seq.length = 2.0;
    seq.fps = 24;
    assert_eq!(seq.frame_count(), 49);
    assert!((seq.snap(0.51) - 12.0 / 24.0).abs() < 1e-6);
    assert_eq!(seq.snap(5.0), 2.0);
}

#[test]
fn sequence_saves_and_loads() {
    let mut seq = Sequence::default();
    let a = camera_track(&mut seq, "Wide", &[(0.0, cam(1.0, 2.0), Ease::Hold)]);
    seq.set_cut(0.0, a);
    let mut keys = Channel::default();
    keys.set(
        1.0,
        Settings::new(vec![Setting {
            name: "haze".into(),
            value: 0.3,
            wrap: 0.0,
        }]),
        Ease::Smooth,
    );
    seq.add_track("Scene", TrackKind::Scene { keys });
    let text = serde_json::to_string(&seq).unwrap();
    let back: Sequence = serde_json::from_str(&text).unwrap();
    assert_eq!(back, seq);
    // Ids are never reused after loading.
    let mut back = back;
    let id = back.add_track(
        "New",
        TrackKind::Camera {
            keys: Channel::default(),
        },
    );
    assert!(seq.tracks.iter().all(|t| t.id != id));
}

/// Unity's AnimationCurve between two keys: cubic Hermite with the out
/// slope of the first key and the in slope of the second.
fn unity_eval(keys: &[serde_json::Value], t: f32) -> f32 {
    let f = |k: &serde_json::Value, n: &str| k[n].as_f64().unwrap() as f32;
    if t <= f(&keys[0], "t") {
        return f(&keys[0], "v");
    }
    for w in keys.windows(2) {
        let (t0, t1) = (f(&w[0], "t"), f(&w[1], "t"));
        if t >= t0 && t <= t1 {
            if w[0]["ease"] == "hold" {
                return if t < t1 { f(&w[0], "v") } else { f(&w[1], "v") };
            }
            let dt = t1 - t0;
            let u = (t - t0) / dt;
            let (u2, u3) = (u * u, u * u * u);
            return (2.0 * u3 - 3.0 * u2 + 1.0) * f(&w[0], "v")
                + (u3 - 2.0 * u2 + u) * dt * f(&w[0], "out")
                + (-2.0 * u3 + 3.0 * u2) * f(&w[1], "v")
                + (u3 - u2) * dt * f(&w[1], "in");
        }
    }
    f(keys.last().unwrap(), "v")
}

#[test]
fn unity_curves_play_the_same_motion() {
    let mut seq = Sequence::default();
    let id = camera_track(
        &mut seq,
        "Crane",
        &[
            (0.0, cam(0.0, 0.0), Ease::SmoothStart),
            (1.5, cam(4.0, 30.0), Ease::Steady),
            (3.0, cam(5.0, -10.0), Ease::SmoothStop),
            (4.0, cam(9.0, 0.0), Ease::Hold),
            (5.0, cam(-2.0, 5.0), Ease::Smooth),
            (7.0, cam(3.0, 5.0), Ease::Smooth),
        ],
    );
    let json = unity::to_json(&seq, |_| unity::TargetInfo::default());
    assert_eq!(json["format"], "terraforge-timeline");
    let cams = json["cameras"].as_array().unwrap();
    assert_eq!(cams[0]["id"], id);
    let xs = cams[0]["curves"]["position.x"].as_array().unwrap();
    let turns = cams[0]["curves"]["turn"].as_array().unwrap();
    let TrackKind::Camera { keys } = &seq.tracks[0].kind else {
        unreachable!()
    };
    for i in 0..=80 {
        let t = i as f32 * 0.1;
        let want = keys.sample(t).unwrap();
        assert!(
            (unity_eval(xs, t) - want.position.x).abs() < 1e-3,
            "x at {t}"
        );
        assert!(
            (unity_eval(turns, t) - want.turn).abs() < 1e-3,
            "turn at {t}"
        );
    }
}

#[test]
fn unity_settings_unwrap_hours() {
    let mut seq = Sequence::default();
    let mut keys = Channel::default();
    let at = |h: f32| {
        Settings::new(vec![Setting {
            name: "time_of_day".into(),
            value: h,
            wrap: 24.0,
        }])
    };
    keys.set(0.0, at(22.0), Ease::Steady);
    keys.set(2.0, at(2.0), Ease::Steady);
    seq.add_track("Scene", TrackKind::Scene { keys });
    let json = unity::to_json(&seq, |_| unity::TargetInfo::default());
    let k = json["settings"]["curves"]["time_of_day"]
        .as_array()
        .unwrap();
    assert_eq!(
        k[1]["v"].as_f64().unwrap(),
        26.0,
        "goes forward through midnight"
    );
    assert_eq!(
        json["settings"]["wrap"]["time_of_day"].as_f64().unwrap(),
        24.0
    );
}

#[test]
fn unity_lists_character_clips() {
    let mut seq = Sequence::default();
    let mut s = Strip::new("Walk in place", 0.0, 3.0, true);
    s.blend_in = 0.25;
    seq.add_track(
        "Person: clips",
        TrackKind::Clips {
            target: Target::Character(0),
            strips: vec![s],
        },
    );
    let json = unity::to_json(&seq, |_| unity::TargetInfo {
        name: "Practice person".into(),
        file: Some("characters/Practice_person.glb".into()),
    });
    let c = &json["characters"][0];
    assert_eq!(c["file"], "characters/Practice_person.glb");
    assert_eq!(c["target"]["kind"], "character");
    assert_eq!(c["clips"][0]["clip"], "Walk in place");
    assert_eq!(c["clips"][0]["ease_in"].as_f64().unwrap(), 0.25);
    assert_eq!(c["clips"][0]["loop"], true);
}

/// A pose key that turns the bone `name` by `degrees` about X.
fn pose_key(name: &str, degrees: f32, root: Option<Vec3>) -> PoseKey {
    let mut key = PoseKey::default();
    key.bones.insert(
        name.into(),
        BoneKey {
            rotation: glam::Quat::from_rotation_x(degrees.to_radians()),
            translation: root,
        },
    );
    key
}

fn pose_track(seq: &mut Sequence, keys: &[(f32, PoseKey)]) -> u32 {
    let mut ch = Channel::default();
    for (t, k) in keys {
        ch.set(*t, k.clone(), Ease::Steady);
    }
    seq.add_track(
        "Person: pose",
        TrackKind::Pose {
            target: Target::Character(0),
            keys: ch,
        },
    )
}

#[test]
fn pose_track_key_operations() {
    let mut seq = Sequence::default();
    let id = pose_track(
        &mut seq,
        &[
            (0.0, pose_key("Hips", 0.0, Some(Vec3::ZERO))),
            (2.0, pose_key("Hips", 90.0, Some(Vec3::X))),
        ],
    );
    assert_eq!(
        seq.pose_track_for(&Target::Character(0)).map(|t| t.id),
        Some(id)
    );
    assert!(seq.track_for(&Target::Character(0), false).is_none());
    let track = seq.track_mut(id).unwrap();
    assert_eq!(track.key_times(), vec![0.0, 2.0]);
    assert_eq!(track.key_count(), 2);
    assert_eq!(track.move_item(1, 3.0), Some(1));
    assert_eq!(track.key_times(), vec![0.0, 3.0]);
    assert!(track.set_ease(0, Ease::Hold));
    assert_eq!(track.ease_of(0), Some(Ease::Hold));
    assert!(track.remove_item(0));
    assert_eq!(track.key_count(), 1);
    assert!(!track.remove_item(5));
}

#[test]
fn pose_track_samples_into_poses() {
    let mut seq = Sequence::default();
    pose_track(
        &mut seq,
        &[
            (0.0, pose_key("Hips", 0.0, Some(Vec3::ZERO))),
            (2.0, pose_key("Hips", 90.0, Some(Vec3::new(2.0, 0.0, 0.0)))),
        ],
    );
    let s = seq.sample(1.0, |_, _| None);
    assert_eq!(s.poses.len(), 1);
    assert_eq!(s.poses[0].0, Target::Character(0));
    let hips = s.poses[0].1.bones["Hips"];
    assert!(
        hips.rotation
            .abs_diff_eq(glam::Quat::from_rotation_x(45f32.to_radians()), 1e-5)
    );
    assert!(
        hips.translation
            .unwrap()
            .abs_diff_eq(Vec3::new(1.0, 0.0, 0.0), 1e-5)
    );
}

/// The sequence `OLD_SEQUENCE` was written from.
fn old_sequence() -> Sequence {
    let mut seq = Sequence::default();
    let a = camera_track(&mut seq, "Wide", &[(0.0, cam(1.0, 2.0), Ease::Hold)]);
    seq.set_cut(0.0, a);
    let mut place = Channel::default();
    place.set(
        0.5,
        Place {
            position: Vec3::new(1.0, 2.0, 3.0),
            turn: 45.0,
            size: 1.5,
        },
        Ease::Steady,
    );
    seq.add_track(
        "Person: position",
        TrackKind::Place {
            target: Target::Character(0),
            keys: place,
        },
    );
    seq.add_track(
        "Person: clips",
        TrackKind::Clips {
            target: Target::Character(0),
            strips: vec![Strip::new("Walk", 1.0, 2.0, true)],
        },
    );
    let mut settings = Channel::default();
    settings.set(
        1.0,
        Settings::new(vec![Setting {
            name: "fog".into(),
            value: 0.25,
            wrap: 0.0,
        }]),
        Ease::Smooth,
    );
    seq.add_track("Weather", TrackKind::Scene { keys: settings });
    seq
}

/// A sequence saved before Pose tracks existed.
const OLD_SEQUENCE: &str = r#"{"name":"Shot 1","length":10.0,"fps":30,"tracks":[{"id":1,"name":"Wide","kind":{"Camera":{"keys":{"keys":[{"time":0.0,"value":{"position":[1.0,2.0,0.0],"turn":2.0,"tilt":0.0,"fov":50.0},"ease":"Hold"}]}}}},{"id":2,"name":"Person: position","kind":{"Place":{"target":{"Character":0},"keys":{"keys":[{"time":0.5,"value":{"position":[1.0,2.0,3.0],"turn":45.0,"size":1.5},"ease":"Steady"}]}}}},{"id":3,"name":"Person: clips","kind":{"Clips":{"target":{"Character":0},"strips":[{"clip":"Walk","start":1.0,"length":2.0,"clip_in":0.0,"speed":1.0,"looping":true,"blend_in":0.0,"blend_out":0.0}]}}},{"id":4,"name":"Weather","kind":{"Scene":{"keys":{"keys":[{"time":1.0,"value":[{"name":"fog","value":0.25,"wrap":0.0}],"ease":"Smooth"}]}}}}],"cuts":[{"time":0.0,"camera":1}],"next_id":5}"#;

#[test]
fn old_sequences_still_load() {
    let back: Sequence = serde_json::from_str(OLD_SEQUENCE).unwrap();
    assert_eq!(back, old_sequence());
}

#[test]
fn pose_tracks_round_trip_json() {
    let mut seq = old_sequence();
    pose_track(
        &mut seq,
        &[
            (0.0, pose_key("Hips", 10.0, Some(Vec3::new(0.0, 1.0, 0.0)))),
            (1.0, pose_key("Spine", -20.0, None)),
        ],
    );
    let text = serde_json::to_string(&seq).unwrap();
    assert!(!text.contains("\"translation\":null"), "{text}");
    let back: Sequence = serde_json::from_str(&text).unwrap();
    assert_eq!(back, seq);
}

#[test]
fn unity_skips_pose_tracks() {
    let mut seq = Sequence::default();
    pose_track(&mut seq, &[(0.0, pose_key("Hips", 30.0, None))]);
    let json = unity::to_json(&seq, |_| unity::TargetInfo {
        name: "Practice person".into(),
        file: None,
    });
    assert_eq!(json["objects"].as_array().map(Vec::len), Some(0));
    assert_eq!(json["characters"].as_array().map(Vec::len), Some(0));
}

fn sound_track(seq: &mut Sequence, strips: Vec<SoundStrip>) -> u32 {
    seq.add_track("Sound", TrackKind::Sound { strips })
}

#[test]
fn sound_strips_trim_fade_and_loop() {
    let mut s = SoundStrip::new("music.ogg", 2.0, 4.0);
    s.trim = 0.5;
    s.fade_in = 1.0;
    s.fade_out = 2.0;
    assert_eq!(s.fade_gain(1.9), 0.0);
    assert!((s.fade_gain(2.5) - 0.5).abs() < 1e-5);
    assert_eq!(s.fade_gain(3.5), 1.0);
    assert!((s.fade_gain(5.0) - 0.5).abs() < 1e-5);
    assert_eq!(s.fade_gain(6.0), 0.0);
    // A 2 s sound, trimmed by 0.5 s: it runs out 1.5 s into the strip.
    assert_eq!(s.sound_time(2.0, 2.0), Some(0.5));
    assert_eq!(
        s.sound_time(3.4, 2.0).map(|t| (t * 10.0).round()),
        Some(19.0)
    );
    assert_eq!(s.sound_time(4.0, 2.0), None);
    s.looping = true;
    // Looping goes back to the trim point, not the file's start.
    let t = s.sound_time(4.0, 2.0).unwrap();
    assert!((t - 1.0).abs() < 1e-4, "{t}");
}

#[test]
fn sound_tracks_edit_save_and_load() {
    let mut seq = Sequence::default();
    let id = sound_track(
        &mut seq,
        vec![
            SoundStrip::new("door.wav", 1.0, 0.5),
            SoundStrip::new("music.ogg", 0.0, 8.0),
        ],
    );
    let t = seq.track_mut(id).unwrap();
    assert_eq!(t.key_count(), 2);
    assert_eq!(t.move_item(0, 3.0), Some(1));
    assert!(t.key_times().contains(&3.5));
    assert_eq!(t.ease_of(0), None);
    let back: Sequence = serde_json::from_str(&serde_json::to_string(&seq).unwrap()).unwrap();
    assert_eq!(back, seq);
    // Sound tracks add nothing to a picture sample.
    assert_eq!(seq.sample(1.0, |_, _| None), tf_timeline::Sample::default());
    let t = seq.track_mut(id).unwrap();
    assert!(t.remove_item(1));
    assert_eq!(t.key_count(), 1);
}

#[test]
fn unity_lists_sound_tracks_under_audio() {
    let mut seq = Sequence::default();
    let mut s = SoundStrip::new("door.wav", 1.0, 0.5);
    s.from = Some(7);
    sound_track(&mut seq, vec![s]);
    let json = unity::to_json(&seq, |_| unity::TargetInfo::default());
    assert_eq!(json["version"], 1);
    let clip = &json["audio"][0]["clips"][0];
    assert_eq!(clip["file"], "sounds/door.wav");
    assert_eq!(clip["from"], 7);
    assert_eq!(clip["duration"], 0.5);
}
