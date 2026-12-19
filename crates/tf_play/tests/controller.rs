//! The walking controller: speeding up and slowing down, forgiving jumps,
//! and the third-person character and camera.

use tf_core::glam::{Quat, Vec2, Vec3};
use tf_physics::{Moves, Shape, resolve};
use tf_play::{
    Actions, Ground, PlayCharacter, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose,
    SceneThing, Settings,
};

fn cube_points() -> Vec<Vec3> {
    let mut p = Vec::new();
    for x in [-0.5, 0.5] {
        for y in [0.0, 1.0] {
            for z in [-0.5, 0.5] {
                p.push(Vec3::new(x, y, z));
            }
        }
    }
    p
}

/// A solid box `size` metres across and high, its base centred at `at`.
fn block(id: u64, at: Vec3, size: f32) -> SceneThing {
    let settings = Settings {
        shape: Shape::Box,
        moves: Moves::StaysStill,
        ..Settings::default()
    };
    SceneThing {
        id,
        name: format!("Block {id}"),
        key: "test:block".into(),
        shape: resolve(&settings, &cube_points(), &[]).ok(),
        settings,
        pose: Pose {
            position: at,
            rotation: Quat::IDENTITY,
        },
        scale: size,
    }
}

fn scene(things: Vec<SceneThing>, start: Vec3, character: Option<PlayCharacter>) -> PlayScene {
    PlayScene {
        ground: Ground::flat(65, 65, 1.0, 0.0),
        things,
        start,
        yaw: 0.0,
        pitch: 0.0,
        character,
    }
}

fn step(w: &mut PlayWorld, a: &Actions) {
    w.frame(1.0 / 60.0, a);
}

fn forward() -> Actions {
    Actions {
        moving: Vec2::new(0.0, 1.0),
        ..Default::default()
    }
}

fn speed(w: &PlayWorld) -> f32 {
    w.player_motion().unwrap().speed
}

#[test]
fn walking_speeds_up_and_slows_down_smoothly() {
    let mut w = PlayWorld::new(
        &scene(vec![], Vec3::new(32.0, 5.0, 40.0), None),
        PlayerKind::FirstPerson,
        PlayerSettings::default(),
    );
    for _ in 0..10 {
        step(&mut w, &Actions::default());
    }
    step(&mut w, &forward());
    let full = PlayerSettings::default().walker.speed;
    let first = speed(&w);
    assert!(first > 0.0 && first < full * 0.25, "starts gently: {first}");
    for _ in 0..30 {
        step(&mut w, &forward());
    }
    assert!(
        (speed(&w) - full).abs() < 0.05,
        "full speed in half a second: {}",
        speed(&w)
    );
    step(&mut w, &Actions::default());
    assert!(speed(&w) > full * 0.5, "doesn't stop dead");
    for _ in 0..20 {
        step(&mut w, &Actions::default());
    }
    assert!(speed(&w) < 0.01, "stopped: {}", speed(&w));
}

/// Walk off a 3 m block and press jump `late` steps after leaving it.
fn jump_after_leaving(late: usize) -> bool {
    let mut w = PlayWorld::new(
        &scene(
            vec![block(1, Vec3::new(32.0, 0.0, 32.0), 3.0)],
            Vec3::new(32.0, 10.0, 32.0),
            None,
        ),
        PlayerKind::FirstPerson,
        PlayerSettings::default(),
    );
    for _ in 0..10 {
        step(&mut w, &Actions::default());
    }
    assert!(w.on_ground() && w.feet().unwrap().y > 2.9, "starts on top");
    let mut left = None;
    for i in 0..200 {
        step(&mut w, &forward());
        if !w.on_ground() {
            left = Some(i);
            break;
        }
    }
    assert!(left.is_some(), "walked off");
    for _ in 0..late {
        step(&mut w, &forward());
    }
    step(
        &mut w,
        &Actions {
            jump: true,
            ..forward()
        },
    );
    w.player_motion().unwrap().vertical_speed > 1.0
}

#[test]
fn a_jump_just_after_walking_off_a_ledge_still_works() {
    assert!(jump_after_leaving(2), "a moment after leaving the ledge");
    assert!(!jump_after_leaving(30), "but not half a second later");
}

#[test]
fn a_jump_pressed_just_before_landing_happens_on_landing() {
    let mut w = PlayWorld::new(
        &scene(vec![], Vec3::new(32.0, 5.0, 40.0), None),
        PlayerKind::FirstPerson,
        PlayerSettings::default(),
    );
    for _ in 0..10 {
        step(&mut w, &Actions::default());
    }
    let jump = Actions {
        jump: true,
        ..Default::default()
    };
    // A full jump: held while rising.
    step(&mut w, &jump);
    assert!(w.player_motion().unwrap().vertical_speed > 0.0, "jumped");
    while w.player_motion().unwrap().vertical_speed > 0.0 {
        step(&mut w, &jump);
    }
    // Coming down: press jump just above the ground, for one step only.
    let mut pressed = false;
    for _ in 0..200 {
        let m = w.player_motion().unwrap();
        let press = !pressed && m.vertical_speed < 0.0 && m.feet.y < 0.4 && !m.on_ground;
        pressed |= press;
        let none = Actions::default();
        step(&mut w, if press { &jump } else { &none });
        if pressed && w.player_motion().unwrap().vertical_speed > 1.0 {
            return;
        }
    }
    panic!("the early press didn't jump on landing (pressed: {pressed})");
}

fn highest_jump(hold_steps: usize) -> f32 {
    let mut w = PlayWorld::new(
        &scene(vec![], Vec3::new(32.0, 5.0, 40.0), None),
        PlayerKind::FirstPerson,
        PlayerSettings::default(),
    );
    for _ in 0..10 {
        step(&mut w, &Actions::default());
    }
    let mut top = 0.0f32;
    for i in 0..120 {
        step(
            &mut w,
            &Actions {
                jump: i < hold_steps,
                ..Default::default()
            },
        );
        top = top.max(w.feet().unwrap().y);
    }
    top
}

#[test]
fn letting_go_of_jump_early_makes_a_lower_jump() {
    let full = highest_jump(120);
    let short = highest_jump(3);
    let wanted = PlayerSettings::default().walker.jump_height;
    assert!(
        (full - wanted).abs() < 0.15,
        "a held jump rises its height: {full}"
    );
    assert!(
        short < full * 0.6,
        "a tap jumps lower: {short} against {full}"
    );
}

fn crusader_sized(at: Vec3, turn: f32) -> PlayCharacter {
    PlayCharacter {
        feet: at,
        turn,
        height: 3.0,
    }
}

#[test]
fn third_person_starts_at_the_character_sized_to_it() {
    let w = PlayWorld::new(
        &scene(
            vec![],
            Vec3::new(5.0, 30.0, 5.0),
            Some(crusader_sized(Vec3::new(20.0, 0.0, 30.0), 1.0)),
        ),
        PlayerKind::ThirdPerson,
        PlayerSettings::default(),
    );
    let m = w.player_motion().unwrap();
    assert!(
        m.feet.distance(Vec3::new(20.0, 0.0, 30.0)) < 0.05,
        "{}",
        m.feet
    );
    assert!((m.facing - 1.0).abs() < 1e-5);
    assert_eq!(w.player_settings().walker.height, 3.0);
    // The camera is behind the character: on the far side from where it faces.
    let v = w.view();
    let ahead = Vec3::new(1.0f32.sin(), 0.0, 1.0f32.cos());
    assert!((v.eye - m.feet).dot(ahead) < -2.0, "behind: {}", v.eye);
    assert!(v.eye.y > m.feet.y + 2.0, "above, looking a little down");
}

#[test]
fn third_person_turns_to_face_where_it_walks() {
    let mut w = PlayWorld::new(
        &scene(
            vec![],
            Vec3::ZERO,
            Some(crusader_sized(Vec3::new(32.0, 0.0, 32.0), 0.0)),
        ),
        PlayerKind::ThirdPerson,
        PlayerSettings::default(),
    );
    // The camera looks along +Z (behind a character facing +Z); right is -X.
    let right = Actions {
        moving: Vec2::new(1.0, 0.0),
        ..Default::default()
    };
    let start = w.player_motion().unwrap().feet;
    for _ in 0..60 {
        step(&mut w, &right);
    }
    let m = w.player_motion().unwrap();
    assert!(
        m.feet.x < start.x - 2.0,
        "walked to the camera's right: {}",
        m.feet
    );
    let faces = Vec3::new(m.facing.sin(), 0.0, m.facing.cos());
    assert!(
        faces.dot(Vec3::NEG_X) > 0.99,
        "faces where it walks: {faces}"
    );
}

#[test]
fn the_third_person_camera_never_goes_into_a_wall() {
    // A tall wall 2 m behind the character.
    // Three 2 m blocks side by side make it wide.
    let things: Vec<SceneThing> = [(1, 30.0), (2, 32.0), (3, 34.0)]
        .into_iter()
        .map(|(id, x)| block(id, Vec3::new(x, 0.0, 28.0), 2.0))
        .collect();
    let mut w = PlayWorld::new(
        &scene(
            things,
            Vec3::ZERO,
            Some(PlayCharacter {
                feet: Vec3::new(32.0, 0.0, 31.0),
                turn: 0.0,
                height: 1.8,
            }),
        ),
        PlayerKind::ThirdPerson,
        PlayerSettings::default(),
    );
    // Look level, so the camera points straight back into the wall.
    w.look(Vec2::new(0.0, -0.3));
    for _ in 0..30 {
        step(&mut w, &Actions::default());
    }
    let d = w.camera_distance().unwrap();
    assert!(d < 2.0, "pulled in front of the wall: {d}");
    let v = w.view();
    assert!(
        v.eye.z > 29.0,
        "in front of the wall's face at z 29: {}",
        v.eye
    );
    // Zooming changes how far it wants to be, within limits.
    w.zoom(-100.0);
    w.look(Vec2::new(0.0, 1.0));
    for _ in 0..240 {
        step(&mut w, &Actions::default());
    }
    assert!(w.camera_distance().unwrap() <= tf_play::CAMERA_FURTHEST + 1e-3);
}
