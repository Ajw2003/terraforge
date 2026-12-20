//! The same cases as Drop Motion's Unity tests (`MotionGesturesTests.cs`,
//! `DropMotionPlayerTests.cs`, `StoneThrowTests.cs`), so the same movement
//! gives the same numbers in Unity and in Terra Forge.

use glam::{Quat, Vec2, Vec3};
use tf_motion::feed::{FeedMessage, parse};
use tf_motion::frame::{angle_axis, angle_between, facing, look_rotation, quat_to_phone};
use tf_motion::throw::ThrowDetector;
use tf_motion::{Gestures, PhoneEvent, Phones, Tuning};

const STEP: f32 = 1.0 / 60.0;
const DOWN: Vec3 = Vec3::NEG_Y;

fn hold(pose: Quat, samples: usize) -> Gestures {
    let mut g = Gestures::default();
    for i in 0..samples {
        g.update(pose, DOWN, Vec3::ZERO, i as f32 * STEP, &Tuning::default());
    }
    g
}

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn held_still_every_control_is_quiet() {
    let g = hold(Quat::IDENTITY, 120);
    assert_eq!(g.tilt, Vec2::ZERO);
    assert_eq!(g.pointer, Vec2::splat(0.5));
    assert_eq!(g.turn, 0.0);
    assert!(!g.swing && !g.shake);
}

#[test]
fn nose_up_20_degrees_tilts_up_and_points_higher() {
    let g = hold(angle_axis(-20.0, Vec3::X), 10);
    assert!(g.tilt.y > 0.5);
    assert!(close(g.tilt.x, 0.0, 0.01));
    assert!(g.pointer.y > 0.5);
}

#[test]
fn roll_past_full_tilt_clamps_to_one() {
    let g = hold(angle_axis(60.0, Vec3::Z), 10);
    assert!(close(g.tilt.x, -1.0, 0.001));
}

#[test]
fn small_lean_inside_the_still_zone_reads_zero() {
    let g = hold(angle_axis(-2.0, Vec3::X), 10);
    assert_eq!(g.tilt.y, 0.0);
}

#[test]
fn turn_right_20_degrees_points_right_and_turns() {
    let g = hold(angle_axis(20.0, Vec3::Y), 10);
    assert!(g.pointer.x > 0.9);
    assert!(close(g.turn, 20.0 / 90.0, 0.01));
    assert!(close(g.turn_degrees, 20.0, 0.01));
    assert!(close(g.tilt.x, 0.0, 0.01));
}

#[test]
fn a_flick_is_one_swing_with_its_strength() {
    let mut g = Gestures::default();
    let t = Tuning::default();
    let mut swings = 0;
    let mut was = false;
    for (i, s) in [0.0, 300.0, 600.0, 900.0, 600.0, 300.0, 100.0, 0.0]
        .iter()
        .enumerate()
    {
        g.update(
            Quat::IDENTITY,
            DOWN,
            Vec3::new(0.0, *s, 0.0),
            i as f32 * STEP,
            &t,
        );
        if g.swing && !was {
            swings += 1;
        }
        was = g.swing;
    }
    assert_eq!(swings, 1);
    assert!(!g.swing);
    assert!(close(g.swing_strength, 900.0 / 1200.0, 0.001));
}

#[test]
fn three_jolts_in_half_a_second_is_a_shake_then_it_stops() {
    let mut g = Gestures::default();
    let tuning = Tuning::default();
    let mut t = 0.0;
    for _ in 0..3 {
        g.update(
            Quat::IDENTITY,
            Vec3::new(0.0, -3.0, 0.0),
            Vec3::ZERO,
            t,
            &tuning,
        );
        t += 0.1;
        g.update(Quat::IDENTITY, DOWN, Vec3::ZERO, t, &tuning);
        t += 0.05;
    }
    assert!(g.shake);
    for _ in 0..60 {
        t += STEP;
        g.update(Quat::IDENTITY, DOWN, Vec3::ZERO, t, &tuning);
    }
    assert!(!g.shake);
}

#[test]
fn one_bump_is_not_a_shake() {
    let mut g = Gestures::default();
    let t = Tuning::default();
    g.update(
        Quat::IDENTITY,
        Vec3::new(0.0, -3.0, 0.0),
        Vec3::ZERO,
        0.0,
        &t,
    );
    g.update(Quat::IDENTITY, DOWN, Vec3::ZERO, 0.1, &t);
    assert!(!g.shake);
}

#[test]
fn tuning_changes_the_result() {
    let mut g = Gestures::default();
    let t = Tuning {
        tilt_full_degrees: 13.0,
        tilt_deadzone_degrees: 0.0,
        ..Tuning::default()
    };
    g.update(angle_axis(-13.0, Vec3::X), DOWN, Vec3::ZERO, 0.0, &t);
    assert!(close(g.tilt.y, 1.0, 0.01));
}

// --- Centring, through the hub, as DropMotionPlayerTests does ---

fn motion(q: [f32; 4]) -> FeedMessage {
    FeedMessage::Motion {
        seat: 0,
        accel: [1.0, 2.0, 3.0],
        gyro: [0.0, 0.0, 0.0],
        quat: Some(q),
    }
}

/// A pose in the motion frame, sent as the phone would send it.
fn pose(q: Quat) -> FeedMessage {
    motion(quat_to_phone(q))
}

fn tilt_after(phones: &mut Phones, time: f32) -> Vec2 {
    phones.step(time, STEP).readings[0].tilt
}

#[test]
fn the_feed_reads_every_kind_of_message() {
    assert_eq!(
        parse(r#"{"type":"HELLO","version":1,"maxPlayers":8,"players":[0,3],"names":["Ana",""]}"#),
        Some(FeedMessage::Hello {
            players: vec![0, 3],
            names: vec!["Ana".into(), "".into()]
        })
    );
    assert_eq!(
        parse(r#"{"type":"PLAYER_JOINED","slot":2,"name":"Bo"}"#),
        Some(FeedMessage::Joined {
            seat: 2,
            name: "Bo".into()
        })
    );
    assert_eq!(
        parse(r#"{"type":"PLAYER_LEFT","slot":2}"#),
        Some(FeedMessage::Left { seat: 2 })
    );
    assert_eq!(
        parse(
            r#"{"type":"MOTION","slot":1,"seq":5,"ts":100,"accel":[0,0,-1],"gyro":[1,2,3],"quat":[0,0,0,1]}"#
        ),
        Some(FeedMessage::Motion {
            seat: 1,
            accel: [0.0, 0.0, -1.0],
            gyro: [1.0, 2.0, 3.0],
            quat: Some([0.0, 0.0, 0.0, 1.0])
        })
    );
    assert_eq!(
        parse(r#"{"type":"PAD","slot":1,"seq":9,"buttons":5,"sticks":[0.5,0,0,-1]}"#),
        Some(FeedMessage::Pad {
            seat: 1,
            buttons: 5,
            sticks: [0.5, 0.0, 0.0, -1.0]
        })
    );
    // Out of range or broken: dropped, never a crash.
    assert_eq!(parse(r#"{"type":"PLAYER_LEFT","slot":8}"#), None);
    assert_eq!(
        parse(r#"{"type":"MOTION","slot":0,"accel":[0,0],"gyro":[0,0,0]}"#),
        None
    );
    assert_eq!(parse("not json"), None);
    assert_eq!(
        tf_motion::feed::rumble(3, 2.0, 5.0),
        r#"{"type":"RUMBLE","slot":3,"strength":1,"ms":2000}"#
    );
}

#[test]
fn the_first_reading_is_the_centre() {
    let mut p = Phones::default();
    let s = (std::f32::consts::PI / 4.0).sin();
    p.apply(&motion([s, 0.0, 0.0, s]));
    assert_eq!(tilt_after(&mut p, 0.0), Vec2::ZERO);
}

fn sideways(top_edge: f32, heading: f32) -> Quat {
    angle_axis(heading, Vec3::Y) * look_rotation(Vec3::new(top_edge, 0.0, 0.0), Vec3::NEG_Z)
}

fn lean_and_nose(hold: Quat) {
    let face = facing(hold);
    let forward = face * Vec3::Z;
    let right = face * Vec3::X;

    let mut p = Phones::default();
    p.apply(&pose(hold));
    p.apply(&pose(angle_axis(-20.0, forward) * hold));
    let lean = tilt_after(&mut p, 0.0);
    assert!(lean.x > 0.5, "leaning right: {lean}");
    assert!(close(lean.y, 0.0, 0.01), "leaning right: {lean}");

    let mut p = Phones::default();
    p.apply(&pose(hold));
    p.apply(&pose(angle_axis(-20.0, right) * hold));
    let nose = tilt_after(&mut p, 0.0);
    assert!(nose.y > 0.5, "nose up: {nose}");
    assert!(close(nose.x, 0.0, 0.01), "nose up: {nose}");
}

#[test]
fn sideways_hold_lean_right_is_right_and_nose_up_is_up() {
    for (top, heading) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, 90.0), (1.0, 90.0)] {
        lean_and_nose(sideways(top, heading));
    }
}

#[test]
fn upright_hold_lean_right_is_right_and_nose_up_is_up() {
    for heading in [0.0, 90.0] {
        lean_and_nose(angle_axis(heading, Vec3::Y) * angle_axis(-10.0, Vec3::X));
    }
}

#[test]
fn sideways_hold_top_edge_toward_you_is_up() {
    for top in [-1.0, 1.0] {
        let hold = sideways(top, 0.0);
        let mut p = Phones::default();
        p.apply(&pose(hold));
        p.apply(&pose(angle_axis(-20.0, Vec3::X) * hold));
        assert!(tilt_after(&mut p, 0.0).y > 0.5);
    }
}

#[test]
fn recentre_puts_everything_back_to_the_middle() {
    let mut p = Phones::default();
    let s = (std::f32::consts::PI / 4.0).sin();
    p.apply(&motion([0.0, 0.0, 0.0, 1.0]));
    p.apply(&motion([s, 0.0, 0.0, s]));
    assert_ne!(tilt_after(&mut p, 0.0), Vec2::ZERO);
    p.recentre(0);
    let r = p.step(STEP, STEP).readings[0];
    assert_eq!(r.tilt, Vec2::ZERO);
    assert_eq!(r.pointer, Vec2::splat(0.5));
}

#[test]
fn select_on_the_phone_recentres_it() {
    let mut p = Phones::default();
    p.apply(&pose(Quat::IDENTITY));
    p.apply(&pose(angle_axis(-25.0, Vec3::X)));
    assert!(tilt_after(&mut p, 0.0).y > 0.5);
    p.apply(&FeedMessage::Pad {
        seat: 0,
        buttons: 1 << 6,
        sticks: [0.0; 4],
    });
    assert_eq!(tilt_after(&mut p, STEP), Vec2::ZERO);
}

#[test]
fn the_centre_is_turned_relative_to_the_centre_pose() {
    // As Orientation_AfterRecenter_IsRelativeToTheCentrePose: 90 then 180
    // degrees about the phone's x reads as 90 degrees nose up.
    let mut p = Phones::default();
    let s = (std::f32::consts::PI / 4.0).sin();
    p.apply(&motion([s, 0.0, 0.0, s]));
    p.recentre(0);
    p.apply(&motion([1.0, 0.0, 0.0, 0.0]));
    let r = p.step(0.0, STEP).readings[0];
    assert!(close(r.tilt.y, 1.0, 0.001), "{}", r.tilt);
    assert!(angle_between(Quat::IDENTITY, angle_axis(-90.0, Vec3::X)) > 89.0);
}

// --- The stone sample's throw ---

#[test]
fn a_throw_takes_the_fastest_spin_just_before_letting_go() {
    let mut d = ThrowDetector::default();
    let level = Quat::IDENTITY;
    let mut t = 0.0;
    // A slow wind-up long before, then a hard swing.
    for s in [2000.0, 100.0, 100.0] {
        assert!(d.update(true, Vec3::new(s, 0.0, 0.0), level, t).is_none());
        t += 0.3;
    }
    for s in [600.0, 1200.0, 900.0] {
        d.update(true, Vec3::new(s, 0.0, 0.0), level, t);
        t += STEP;
    }
    let thrown = d
        .update(false, Vec3::ZERO, angle_axis(-20.0, Vec3::X), t)
        .unwrap();
    assert!(close(thrown.power, 1200.0 / 1500.0, 0.001));
    assert!(close(thrown.angle_degrees, 20.0, 0.1));
    assert!(close(thrown.aim_degrees, 0.0, 0.1));
    assert!(
        d.update(false, Vec3::ZERO, level, t).is_none(),
        "one throw per let go"
    );
}

#[test]
fn a_throw_aims_where_the_phone_points_within_30_degrees() {
    let mut d = ThrowDetector::default();
    d.update(true, Vec3::new(800.0, 0.0, 0.0), Quat::IDENTITY, 0.0);
    let thrown = d
        .update(false, Vec3::ZERO, angle_axis(50.0, Vec3::Y), STEP)
        .unwrap();
    assert!(close(thrown.aim_degrees, 30.0, 0.01));
}

// --- Steps, events and pretend phones ---

#[test]
fn a_swing_between_two_steps_still_counts_once() {
    let mut p = Phones::default();
    p.apply(&pose(Quat::IDENTITY));
    p.step(0.0, STEP);
    // Three readings arrive between steps: up and back down again.
    for s in [0.0, 1100.0, 0.0] {
        p.apply(&FeedMessage::Motion {
            seat: 0,
            accel: [0.0, 0.0, -1.0],
            gyro: [s, 0.0, 0.0],
            quat: Some([0.0, 0.0, 0.0, 1.0]),
        });
    }
    let step = p.step(STEP, STEP);
    let swings: Vec<_> = step
        .events
        .iter()
        .filter(|(_, e)| matches!(e, PhoneEvent::Swung { .. }))
        .collect();
    assert_eq!(swings.len(), 1);
    assert!(
        matches!(swings[0].1, PhoneEvent::Swung { strength } if close(strength, 1100.0 / 1200.0, 0.001))
    );
    // Next step the phone is still, so the swing ends and no second one fires.
    let next = p.step(2.0 * STEP, STEP);
    assert!(next.events.is_empty());
    assert!(!next.readings[0].swinging);
}

#[test]
fn joining_leaving_and_buttons_are_events() {
    let mut p = Phones::default();
    p.apply(&FeedMessage::Joined {
        seat: 1,
        name: "Ana".into(),
    });
    p.apply(&FeedMessage::Pad {
        seat: 1,
        buttons: 1,
        sticks: [0.0; 4],
    });
    p.apply(&FeedMessage::Pad {
        seat: 1,
        buttons: 0,
        sticks: [0.0; 4],
    });
    p.apply(&FeedMessage::Left { seat: 1 });
    let e: Vec<PhoneEvent> = p
        .step(0.0, STEP)
        .events
        .into_iter()
        .map(|(_, e)| e)
        .collect();
    assert_eq!(
        e,
        vec![
            PhoneEvent::Joined,
            PhoneEvent::Pressed(0),
            PhoneEvent::Released(0),
            PhoneEvent::Left
        ]
    );
    assert_eq!(p.name(1), "Phone 2");
}

#[test]
fn a_buzz_goes_to_drop_motion() {
    let mut p = Phones::default();
    p.apply(&FeedMessage::Joined {
        seat: 4,
        name: String::new(),
    });
    p.buzz(4, 1.0, 0.2);
    p.buzz(5, 1.0, 0.2); // nobody there: nothing sent
    assert_eq!(
        p.take_outbox(),
        vec![r#"{"type":"RUMBLE","slot":4,"strength":1,"ms":200}"#.to_owned()]
    );
}

#[test]
fn pretend_phone_leans_tips_turns_and_twists() {
    use tf_motion::PretendPose;
    let mut p = Phones::default();
    p.pretend_join(0);
    let read = |p: &mut Phones, pose: PretendPose| {
        p.set_pretend_pose(0, pose);
        p.step(0.0, STEP).readings[0]
    };
    let r = read(
        &mut p,
        PretendPose {
            lean_right: 25.0,
            ..Default::default()
        },
    );
    assert!(r.tilt.x > 0.6 && r.twist > 0.6, "lean right: {r:?}");
    let r = read(
        &mut p,
        PretendPose {
            tip_away: 25.0,
            ..Default::default()
        },
    );
    assert!(r.tilt.y < -0.6, "tipped away reads as nose down: {r:?}");
    let r = read(
        &mut p,
        PretendPose {
            turn_right: 15.0,
            ..Default::default()
        },
    );
    assert!(r.turn > 0.0 && r.pointer.x > 0.8, "turned right: {r:?}");
    let r = read(&mut p, PretendPose::default());
    assert_eq!(r.tilt, Vec2::ZERO);
    assert_eq!(r.pointer, Vec2::splat(0.5));
}

#[test]
fn pretend_phone_swings_shakes_and_throws() {
    use tf_motion::PretendMove;
    let mut p = Phones::default();
    p.pretend_join(2);
    let mut all = Vec::new();
    let mut t = 0.0;
    for m in [PretendMove::Swing, PretendMove::Shake, PretendMove::Throw] {
        p.pretend_move(2, m);
        for _ in 0..90 {
            all.extend(p.step(t, STEP).events.into_iter().map(|(_, e)| e));
            t += STEP;
        }
    }
    assert_eq!(
        all.iter()
            .filter(|e| matches!(e, PhoneEvent::Swung { .. }))
            .count(),
        2,
        "the swing, and the throw's swing: {all:?}"
    );
    assert_eq!(
        all.iter()
            .filter(|e| matches!(e, PhoneEvent::Shaken))
            .count(),
        1,
        "{all:?}"
    );
    let threw: Vec<_> = all
        .iter()
        .filter_map(|e| match e {
            PhoneEvent::Threw(t) => Some(*t),
            _ => None,
        })
        .collect();
    assert_eq!(threw.len(), 1, "{all:?}");
    assert!(threw[0].power > 0.7);
}
