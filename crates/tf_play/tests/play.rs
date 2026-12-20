//! Play mode's running game: rolling, walking, jumping, flying, problems,
//! pause and step, and the same input giving the same game.
//! docs/engine/play.md.

use tf_core::glam::{Quat, Vec2, Vec3};
use tf_physics::{Moves, Shape, resolve};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose, Problem, SceneThing,
    Settings,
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

fn thing(id: u64, shape: Shape, moves: Moves, at: Vec3) -> SceneThing {
    let settings = Settings {
        shape,
        moves,
        ..Settings::default()
    };
    SceneThing {
        id,
        name: format!("Thing {id}"),
        key: "test:box".into(),
        shape: resolve(&settings, &cube_points(), &[]).ok(),
        settings,
        pose: Pose {
            position: at,
            rotation: Quat::IDENTITY,
        },
        scale: 1.0,
    }
}

/// 65 x 65 points one metre apart: flat, or rising along -X.
fn ground(slope_degrees: f32) -> Ground {
    let t = slope_degrees.to_radians().tan();
    let mut g = Ground::flat(65, 65, 1.0, 0.0);
    for z in 0..65 {
        for x in 0..65 {
            g.heights[z * 65 + x] = (64 - x) as f32 * t;
        }
    }
    g
}

fn scene(ground: Ground, things: Vec<SceneThing>) -> PlayScene {
    PlayScene {
        ground,
        things,
        start: Vec3::new(32.0, 50.0, 32.0),
        yaw: 0.0,
        pitch: 0.0,
        character: None,
    }
}

fn run(w: &mut PlayWorld, seconds: f32, a: &Actions) {
    for _ in 0..(seconds * 60.0).round() as usize {
        w.frame(1.0 / 60.0, a);
    }
}

#[test]
fn a_ball_rolls_downhill_and_a_box_comes_to_rest() {
    let ball = thing(
        1,
        Shape::Ball,
        Moves::PushedByPhysics,
        Vec3::new(32.0, 40.0, 20.0),
    );
    let mut w = PlayWorld::new(
        &scene(ground(20.0), vec![ball]),
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    );
    run(&mut w, 4.0, &Actions::default());
    let p = w.pose(1).unwrap().position;
    assert!(
        p.x > 36.0,
        "the ground falls toward +X, so the ball rolls there: {p}"
    );

    let b = thing(
        2,
        Shape::Box,
        Moves::PushedByPhysics,
        Vec3::new(32.0, 3.0, 32.0),
    );
    let mut w = PlayWorld::new(
        &scene(ground(0.0), vec![b]),
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    );
    run(&mut w, 4.0, &Actions::default());
    let a = w.pose(2).unwrap().position;
    run(&mut w, 1.0, &Actions::default());
    let b = w.pose(2).unwrap().position;
    assert!(a.y.abs() < 0.05, "resting on the ground: {a}");
    assert!(a.distance(b) < 0.01, "and still: {a} then {b}");
}

#[test]
fn the_walker_walks_where_it_looks_and_jumps() {
    let mut w = PlayWorld::new(
        &scene(ground(0.0), vec![]),
        PlayerKind::FirstPerson,
        PlayerSettings::default(),
    );
    run(&mut w, 0.5, &Actions::default());
    let start = w.feet().unwrap();
    assert!(start.y.abs() < 0.1, "stands on the ground: {start}");
    assert!(w.on_ground());
    let forward = Actions {
        moving: Vec2::Y,
        ..Default::default()
    };
    run(&mut w, 1.0, &forward);
    let walked = w.feet().unwrap();
    // Yaw 0 looks down -Z; walking speed is 4 m a second.
    assert!(
        (start.z - walked.z - 4.0).abs() < 0.3,
        "{start} to {walked}"
    );
    // Turn right a quarter and walk: now along +X.
    w.frame(
        0.0,
        &Actions {
            look: Vec2::new(std::f32::consts::FRAC_PI_2, 0.0),
            ..Default::default()
        },
    );
    run(&mut w, 1.0, &forward);
    let turned = w.feet().unwrap();
    assert!(turned.x - walked.x > 3.5, "{walked} to {turned}");
    // Jump, holding Space as a person does: up, then back down.
    run(
        &mut w,
        0.3,
        &Actions {
            jump: true,
            ..Default::default()
        },
    );
    assert!(w.feet().unwrap().y > 0.6, "in the air");
    run(&mut w, 1.5, &Actions::default());
    assert!(w.on_ground());
    // The eye is at eye height above the feet.
    let v = w.view();
    assert!((v.eye.y - w.feet().unwrap().y - 1.65).abs() < 0.05);
}

#[test]
fn the_free_camera_flies_through_everything() {
    let wall = thing(
        3,
        Shape::Box,
        Moves::StaysStill,
        Vec3::new(32.0, 49.0, 30.0),
    );
    let mut w = PlayWorld::new(
        &scene(ground(0.0), vec![wall]),
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    );
    run(
        &mut w,
        1.0,
        &Actions {
            moving: Vec2::Y,
            ..Default::default()
        },
    );
    let eye = w.view().eye;
    assert!(
        (32.0 - eye.z - 20.0).abs() < 0.5,
        "20 m a second, through the box: {eye}"
    );
}

#[test]
fn the_same_input_gives_the_same_game() {
    let things = || {
        (0..6)
            .map(|i| {
                thing(
                    10 + i,
                    if i % 2 == 0 { Shape::Ball } else { Shape::Box },
                    Moves::PushedByPhysics,
                    Vec3::new(20.0 + i as f32 * 2.0, 30.0 + i as f32, 30.0),
                )
            })
            .collect::<Vec<_>>()
    };
    let play = || {
        let mut w = PlayWorld::new(
            &scene(ground(15.0), things()),
            PlayerKind::FirstPerson,
            PlayerSettings::default(),
        );
        for k in 0..600 {
            let a = Actions {
                moving: Vec2::new((k as f32 * 0.05).sin(), 1.0),
                jump: k % 90 == 0,
                ..Default::default()
            };
            w.frame(1.0 / 60.0, &a);
        }
        let mut out: Vec<_> = w.moving().map(|(id, p, _)| (id, p.position)).collect();
        out.push((0, w.feet().unwrap()));
        out
    };
    assert_eq!(play(), play());
}

#[test]
fn a_thing_with_no_shape_is_left_out_and_play_starts() {
    let mut empty = thing(4, Shape::Automatic, Moves::StaysStill, Vec3::ZERO);
    empty.shape = None;
    let w = PlayWorld::new(
        &scene(ground(0.0), vec![empty]),
        PlayerKind::FirstPerson,
        PlayerSettings::default(),
    );
    assert_eq!(
        w.problems,
        vec![Problem::LeftOut {
            id: 4,
            name: "Thing 4".into()
        }]
    );
    assert!(w.problems[0].message().contains("Thing 4"));
}

#[test]
fn a_thing_that_falls_out_of_the_world_is_stopped_once() {
    // Off the edge of the ground.
    let lost = thing(
        5,
        Shape::Ball,
        Moves::PushedByPhysics,
        Vec3::new(-20.0, 5.0, -20.0),
    );
    let mut w = PlayWorld::new(
        &scene(ground(0.0), vec![lost]),
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    );
    let mut fell = Vec::new();
    for _ in 0..(10 * 60) {
        fell.extend(w.frame(1.0 / 60.0, &Actions::default()).problems);
    }
    assert_eq!(
        fell,
        vec![Problem::FellOut {
            id: 5,
            name: "Thing 5".into()
        }]
    );
}

#[test]
fn a_start_off_the_ground_moves_to_the_middle() {
    let mut s = scene(ground(0.0), vec![]);
    s.start = Vec3::new(500.0, 50.0, 500.0);
    let w = PlayWorld::new(&s, PlayerKind::FirstPerson, PlayerSettings::default());
    assert_eq!(w.problems, vec![Problem::StartMoved]);
    let feet = w.feet().unwrap();
    assert!(
        (feet.x - 32.0).abs() < 0.1 && (feet.z - 32.0).abs() < 0.1,
        "{feet}"
    );
}

#[test]
fn pause_and_step() {
    let ball = thing(
        6,
        Shape::Ball,
        Moves::PushedByPhysics,
        Vec3::new(32.0, 10.0, 32.0),
    );
    let mut w = PlayWorld::new(
        &scene(ground(0.0), vec![ball]),
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    );
    w.clock.paused = true;
    run(&mut w, 1.0, &Actions::default());
    assert_eq!(w.pose(6).unwrap().position.y, 10.0, "paused: nothing moves");
    let f = w.step_once(&Actions::default());
    assert_eq!(f.steps, 1);
    assert!(
        w.pose(6).unwrap().position.y < 10.0,
        "one step falls a little"
    );
    assert_eq!(w.clock.steps, 1);
}

#[test]
fn game_rules_can_move_and_push_things() {
    let door = thing(
        7,
        Shape::Box,
        Moves::MovedByLogic,
        Vec3::new(30.0, 0.0, 30.0),
    );
    let mut sign = thing(8, Shape::Box, Moves::StaysStill, Vec3::new(10.0, 0.0, 10.0));
    sign.settings.solid = false;
    let ball = thing(
        9,
        Shape::Ball,
        Moves::PushedByPhysics,
        Vec3::new(40.0, 0.0, 40.0),
    );
    let mut w = PlayWorld::new(
        &scene(ground(0.0), vec![door, sign, ball]),
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    );
    assert_eq!(w.things_with_key("test:box").count(), 3);
    run(&mut w, 0.5, &Actions::default());
    w.begin_step();
    assert!(w.set_position(7, Vec3::new(30.0, 2.0, 30.0)));
    assert!(
        w.set_position(8, Vec3::new(10.0, 5.0, 10.0)),
        "not solid, still moved"
    );
    assert!(w.push(9, Vec3::new(50.0, 0.0, 0.0)));
    assert!(!w.push(8, Vec3::X), "only physics things are pushed");
    w.end_step(&Actions::default());
    assert!((w.pose(7).unwrap().position.y - 2.0).abs() < 1e-3);
    assert_eq!(w.pose(8).unwrap().position.y, 5.0);
    run(&mut w, 0.5, &Actions::default());
    assert!(w.pose(9).unwrap().position.x > 41.0, "the push rolled it");
    let drawn: Vec<u64> = w.moving().map(|(id, _, _)| id).collect();
    assert!(drawn.contains(&7) && drawn.contains(&8) && drawn.contains(&9));
}

#[test]
fn walking_into_a_ball_pushes_it() {
    // A 1 m ball resting on flat ground 3 m ahead of the player.
    let ball = thing(
        1,
        Shape::Ball,
        Moves::PushedByPhysics,
        Vec3::new(32.0, 0.0, 37.0),
    );
    let mut s = scene(ground(0.0), vec![ball]);
    s.start = Vec3::new(32.0, 5.0, 40.0);
    let mut w = PlayWorld::new(&s, PlayerKind::FirstPerson, PlayerSettings::default());
    run(&mut w, 1.0, &Actions::default());
    let before = w.pose(1).unwrap().position;
    // Yaw 0 walks towards -Z, into the ball.
    run(
        &mut w,
        2.0,
        &Actions {
            moving: Vec2::Y,
            ..Default::default()
        },
    );
    let after = w.pose(1).unwrap().position;
    assert!(
        before.z - after.z > 1.0,
        "the ball rolls ahead of the player: {before} to {after}"
    );
}

#[test]
fn destroy_frees_a_thing_for_good_and_hide_and_show_put_it_back() {
    let rock = thing(
        3,
        Shape::Box,
        Moves::PushedByPhysics,
        Vec3::new(20.0, 0.0, 20.0),
    );
    let mut coin = thing(4, Shape::Box, Moves::StaysStill, Vec3::new(32.0, 0.0, 32.0));
    coin.settings.trigger_zone = true;
    let ball = thing(
        5,
        Shape::Ball,
        Moves::PushedByPhysics,
        Vec3::new(40.0, 0.0, 40.0),
    );
    let mut w = PlayWorld::new(
        &scene(ground(0.0), vec![rock, coin, ball]),
        PlayerKind::FirstPerson,
        PlayerSettings::default(),
    );
    run(&mut w, 0.2, &Actions::default());

    // Destroy: gone for good, and nothing about it is kept but its id.
    assert!(w.destroy(4));
    assert!(!w.destroy(4), "already gone");
    assert!(w.pose(4).is_none());
    assert!(!w.is_active(4));
    assert!(!w.set_active(4, true), "a destroyed thing can't come back");
    assert!(!w.set_position(4, Vec3::ONE));
    assert_eq!(w.things_with_key("test:box").count(), 2);
    assert!(w.gone().any(|id| id == 4));
    // The player stands where the coin's zone was and nothing comes in.
    run(&mut w, 0.5, &Actions::default());
    assert!(
        w.take_events()
            .iter()
            .all(|e| !format!("{e:?}").contains("ThingId(4)"))
    );

    // Hide: not drawn, not pushed, not moved; Show puts it back where it was.
    let before = w.pose(5).unwrap().position;
    assert!(w.set_active(5, false));
    assert!(!w.is_active(5));
    assert!(w.moving().all(|(id, _, _)| id != 5));
    assert!(!w.push(5, Vec3::X * 50.0));
    assert!(w.gone().any(|id| id == 5));
    run(&mut w, 0.5, &Actions::default());
    assert!(w.set_active(5, true));
    assert!(w.is_active(5));
    assert!(w.gone().all(|id| id != 5));
    assert!((w.pose(5).unwrap().position - before).length() < 1e-3);
    assert!(w.push(5, Vec3::X * 50.0), "back in physics");
    run(&mut w, 0.5, &Actions::default());
    assert!(w.pose(5).unwrap().position.x > before.x + 1.0);
}

#[test]
fn the_walker_slides_off_a_hill_too_steep_to_climb() {
    // 60 degrees: steeper than the walker's 45. The start is on the hill.
    let mut w = PlayWorld::new(
        &scene(ground(60.0), vec![]),
        PlayerKind::FirstPerson,
        PlayerSettings::default(),
    );
    let start = w.feet().unwrap();
    // Face uphill (-X), walk and press jump all the way.
    w.frame(
        0.0,
        &Actions {
            look: Vec2::new(-std::f32::consts::FRAC_PI_2, 0.0),
            ..Default::default()
        },
    );
    let climb = Actions {
        moving: Vec2::Y,
        jump: true,
        ..Default::default()
    };
    // One jump from where play starts is allowed, as on any ground; after
    // that it can't get any higher.
    let mut highest = start.y;
    for _ in 0..120 {
        w.frame(1.0 / 60.0, &climb);
        highest = highest.max(w.feet().unwrap().y);
    }
    let after = w.feet().unwrap();
    assert!(highest < start.y + 1.3, "climbed to {highest} from {start}");
    assert!(
        start.y - after.y > 2.0,
        "slid down: from {start} to {after}"
    );
    assert!(after.x > start.x, "went downhill: from {start} to {after}");
    assert!(!w.on_ground(), "sliding isn't standing");
}
