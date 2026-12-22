//! The physics world: falling, rolling, coming to rest, rays, trigger zones,
//! touches and the same result every time. docs/engine/physics.md.

use tf_physics::glam::{Quat, Vec3};
use tf_physics::{Event, Moves, Pose, Settings, Shape, ThingId, World, resolve};

fn flat(world: &mut World) {
    world.set_ground(&vec![0.0; 33 * 33], 33, 33, 1.0);
}

/// A slope rising along -X: height = (32 - x) * tan(angle).
fn slope(world: &mut World, degrees: f32) {
    let t = degrees.to_radians().tan();
    let mut h = vec![0.0; 33 * 33];
    for z in 0..33 {
        for x in 0..33 {
            h[z * 33 + x] = (32 - x) as f32 * t;
        }
    }
    world.set_ground(&h, 33, 33, 1.0);
}

fn ball_settings() -> Settings {
    Settings {
        shape: Shape::Ball,
        moves: Moves::PushedByPhysics,
        ..Settings::default()
    }
}

fn unit_points() -> Vec<Vec3> {
    let mut p = Vec::new();
    for x in [-0.5, 0.5] {
        for y in [-0.5, 0.5] {
            for z in [-0.5, 0.5] {
                p.push(Vec3::new(x, y, z));
            }
        }
    }
    p
}

fn run(world: &mut World, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        world.step();
    }
}

#[test]
fn a_dropped_ball_lands_on_flat_ground() {
    let mut w = World::new();
    flat(&mut w);
    let s = ball_settings();
    let shape = resolve(&s, &unit_points(), &[]).unwrap();
    w.add(
        ThingId(1),
        &s,
        &shape,
        Pose::at(Vec3::new(16.0, 5.0, 16.0)),
        1.0,
    )
    .unwrap();
    run(&mut w, 3.0);
    let y = w.pose(ThingId(1)).unwrap().position.y;
    assert!((y - 0.5).abs() < 0.02, "ball rests at its radius, got {y}");
}

#[test]
fn a_ball_rolls_downhill() {
    let mut w = World::new();
    slope(&mut w, 20.0);
    let s = ball_settings();
    let shape = resolve(&s, &unit_points(), &[]).unwrap();
    let start = Vec3::new(8.0, 32.0, 16.0);
    let start = Vec3::new(
        start.x,
        (32.0 - start.x) * 20f32.to_radians().tan() + 1.0,
        start.z,
    );
    w.add(ThingId(1), &s, &shape, Pose::at(start), 1.0).unwrap();
    run(&mut w, 1.5);
    let p = w.pose(ThingId(1)).unwrap().position;
    assert!(
        p.x > start.x + 1.0,
        "rolled downhill: {} -> {}",
        start.x,
        p.x
    );
}

#[test]
fn a_box_comes_to_rest_and_a_still_box_never_moves() {
    let mut w = World::new();
    flat(&mut w);
    let moving = Settings {
        shape: Shape::Box,
        moves: Moves::PushedByPhysics,
        ..Settings::default()
    };
    let still = Settings {
        shape: Shape::Box,
        ..Settings::default()
    };
    let shape = resolve(&moving, &unit_points(), &[]).unwrap();
    let tilted = Pose {
        position: Vec3::new(10.0, 3.0, 10.0),
        rotation: Quat::from_rotation_z(0.3),
    };
    w.add(ThingId(1), &moving, &shape, tilted, 1.0).unwrap();
    let still_at = Pose::at(Vec3::new(20.0, 0.5, 20.0));
    w.add(ThingId(2), &still, &shape, still_at, 1.0).unwrap();
    run(&mut w, 4.0);
    let v = w.velocity(ThingId(1)).unwrap().length();
    assert!(v < 0.01, "box at rest, speed {v}");
    assert_eq!(w.pose(ThingId(2)).unwrap().position, still_at.position);
}

#[test]
fn rays_find_the_ground_at_the_heightmap_heights() {
    let mut w = World::new();
    let mut h = vec![0.0; 5 * 4];
    for z in 0..4 {
        for x in 0..5 {
            h[z * 5 + x] = x as f32 * 0.5 + z as f32 * 2.0;
        }
    }
    w.set_ground(&h, 5, 4, 2.0);
    w.step();
    for (x, z) in [(0usize, 0usize), (4, 0), (0, 3), (4, 3), (2, 1)] {
        let wx = x as f32 * 2.0;
        let wz = z as f32 * 2.0;
        // Nudge corner rays inside the ground.
        let (wx, wz) = (wx.clamp(0.01, 7.99), wz.clamp(0.01, 5.99));
        let hit = w.ray(Vec3::new(wx, 50.0, wz), Vec3::NEG_Y, 100.0).unwrap();
        let want = h[z * 5 + x];
        assert!(hit.thing.is_none());
        assert!(
            (hit.point.y - want).abs() < 0.05,
            "({x},{z}): {} vs {want}",
            hit.point.y
        );
    }
}

#[test]
fn a_trigger_zone_reports_one_enter_and_one_leave() {
    let mut w = World::new();
    flat(&mut w);
    let zone = Settings {
        solid: false,
        shape: Shape::Box,
        trigger_zone: true,
        ..Settings::default()
    };
    let cube = unit_points();
    let zone_shape = resolve(&zone, &cube, &[]).unwrap();
    w.add(
        ThingId(10),
        &zone,
        &zone_shape,
        Pose::at(Vec3::new(16.0, 2.0, 16.0)),
        2.0,
    )
    .unwrap();
    let mover = Settings {
        shape: Shape::Ball,
        moves: Moves::MovedByLogic,
        ..Settings::default()
    };
    let ball = resolve(&mover, &cube, &[]).unwrap();
    w.add(
        ThingId(1),
        &mover,
        &ball,
        Pose::at(Vec3::new(10.0, 2.0, 16.0)),
        0.5,
    )
    .unwrap();
    let mut events = Vec::new();
    for i in 0..240 {
        let x = 10.0 + i as f32 * 0.05;
        w.set_target(ThingId(1), Pose::at(Vec3::new(x, 2.0, 16.0)));
        w.step();
        events.extend(w.events());
    }
    let entered = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                Event::Entered {
                    zone: ThingId(10),
                    other: ThingId(1)
                }
            )
        })
        .count();
    let left = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                Event::Left {
                    zone: ThingId(10),
                    other: ThingId(1)
                }
            )
        })
        .count();
    assert_eq!((entered, left), (1, 1), "{events:?}");
}

#[test]
fn a_falling_box_touches_the_ground_once() {
    let mut w = World::new();
    flat(&mut w);
    let s = Settings {
        shape: Shape::Box,
        moves: Moves::PushedByPhysics,
        bounce: 0.0,
        ..Settings::default()
    };
    let shape = resolve(&s, &unit_points(), &[]).unwrap();
    w.add(
        ThingId(3),
        &s,
        &shape,
        Pose::at(Vec3::new(16.0, 2.0, 16.0)),
        1.0,
    )
    .unwrap();
    let mut touches = 0;
    for _ in 0..180 {
        w.step();
        touches += w
            .events()
            .iter()
            .filter(|e| matches!(e, Event::Touched { .. }))
            .count();
    }
    assert_eq!(touches, 1);
}

#[test]
fn a_touch_says_where_and_how_hard_and_lifting_off_untouches() {
    let mut w = World::new();
    flat(&mut w);
    let s = Settings {
        shape: Shape::Box,
        moves: Moves::PushedByPhysics,
        bounce: 0.0,
        ..Settings::default()
    };
    let shape = resolve(&s, &unit_points(), &[]).unwrap();
    let id = ThingId(3);
    w.add(id, &s, &shape, Pose::at(Vec3::new(16.0, 2.0, 16.0)), 1.0)
        .unwrap();
    let mut events = Vec::new();
    for _ in 0..120 {
        w.step();
        events.extend(w.events());
    }
    // Seen from the box: the ground is below, so the normal points up.
    let touch = events
        .iter()
        .find_map(|e| match *e {
            Event::Touched { a, touch, .. } => Some(if a == Some(id) {
                touch
            } else {
                touch.flipped()
            }),
            _ => None,
        })
        .expect("a touch");
    assert!(touch.normal.y > 0.9, "{touch:?}");
    assert!(touch.point.y.abs() < 0.1, "{touch:?}");
    // It fell about 1.5 m: about 5.4 m/s.
    assert!((4.0..7.0).contains(&touch.speed), "{touch:?}");
    // Thrown up, it leaves the ground: one untouch.
    w.set_velocity(id, Vec3::Y * 8.0);
    let mut events = Vec::new();
    for _ in 0..30 {
        w.step();
        events.extend(w.events());
    }
    let untouched = events
        .iter()
        .filter(|e| matches!(e, Event::Untouched { .. }))
        .count();
    assert_eq!(untouched, 1, "{events:?}");
}

#[test]
fn the_same_setup_gives_the_same_result_twice() {
    let poses = || {
        let mut w = World::new();
        slope(&mut w, 15.0);
        let s = ball_settings();
        let shape = resolve(&s, &unit_points(), &[]).unwrap();
        for i in 0..5 {
            w.add(
                ThingId(i),
                &s,
                &shape,
                Pose::at(Vec3::new(4.0 + i as f32, 12.0, 16.0)),
                1.0,
            )
            .unwrap();
        }
        run(&mut w, 10.0);
        (0..5)
            .map(|i| w.pose(ThingId(i)).unwrap().position)
            .collect::<Vec<_>>()
    };
    assert_eq!(poses(), poses());
}

#[test]
fn walk_through_things_are_not_added() {
    let mut w = World::new();
    let s = Settings::for_plant(false);
    let shape = resolve(&s, &unit_points(), &[]).unwrap();
    assert!(
        w.add(ThingId(1), &s, &shape, Pose::at(Vec3::ZERO), 1.0)
            .is_err()
    );
    assert!(!w.contains(ThingId(1)));
}

#[test]
fn set_scale_grows_the_body_and_keeps_it_moving() {
    // A still box 1 m across, then 3 m across: a ray from above hits its
    // top 1.5 m higher, as its middle stays where it was.
    let mut w = World::new();
    flat(&mut w);
    let s = Settings {
        shape: Shape::Box,
        moves: Moves::StaysStill,
        ..Settings::default()
    };
    let shape = resolve(&s, &unit_points(), &[]).unwrap();
    w.add(
        ThingId(1),
        &s,
        &shape,
        Pose::at(Vec3::new(16.0, 5.0, 16.0)),
        1.0,
    )
    .unwrap();
    w.step();
    let top = |w: &World| {
        w.ray(Vec3::new(16.0, 20.0, 16.0), Vec3::NEG_Y, 40.0)
            .unwrap()
            .point
            .y
    };
    assert!((top(&w) - 5.5).abs() < 0.01, "{}", top(&w));
    assert!(w.set_scale(ThingId(1), &s, &shape, 3.0));
    w.step();
    assert!((top(&w) - 6.5).abs() < 0.01, "{}", top(&w));
    assert!(!w.set_scale(ThingId(9), &s, &shape, 3.0), "no such thing");
    // A falling ball keeps falling as it grows.
    let b = ball_settings();
    let ball = resolve(&b, &unit_points(), &[]).unwrap();
    w.add(
        ThingId(2),
        &b,
        &ball,
        Pose::at(Vec3::new(8.0, 10.0, 8.0)),
        1.0,
    )
    .unwrap();
    run(&mut w, 0.5);
    let before = w.velocity(ThingId(2)).unwrap().y;
    assert!(w.set_scale(ThingId(2), &b, &ball, 2.0));
    assert_eq!(w.velocity(ThingId(2)).unwrap().y, before);
}

#[test]
fn layers_pass_through_and_rays_see_some_layers_only() {
    use tf_physics::{ALL_LAYERS, DEFAULT_RAYCAST, IGNORE_RAYCAST, Layers};
    let mut w = World::new();
    flat(&mut w);
    let mut layers = Layers::default();
    layers.names[8] = "Ghost".into();
    layers.set_ignore(8, 0, true);
    w.set_layers(&layers);
    let shape = resolve(&ball_settings(), &unit_points(), &[]).unwrap();
    let ghost = Settings {
        layer: 8,
        ..ball_settings()
    };
    // A ball on Default lands on the ground; one on Ghost falls through it.
    w.add(
        ThingId(1),
        &ball_settings(),
        &shape,
        Pose::at(Vec3::new(10.0, 2.0, 10.0)),
        1.0,
    )
    .unwrap();
    w.add(
        ThingId(2),
        &ghost,
        &shape,
        Pose::at(Vec3::new(20.0, 2.0, 20.0)),
        1.0,
    )
    .unwrap();
    // A still box on Ignore Raycast.
    let hidden = Settings {
        layer: IGNORE_RAYCAST,
        ..Settings::default()
    };
    w.add(
        ThingId(3),
        &hidden,
        &shape,
        Pose::at(Vec3::new(5.0, 0.5, 5.0)),
        1.0,
    )
    .unwrap();
    for _ in 0..120 {
        w.step();
    }
    assert!(w.pose(ThingId(1)).unwrap().position.y > 0.0);
    assert!(w.pose(ThingId(2)).unwrap().position.y < -1.0);
    assert_eq!(w.layer(ThingId(2)), Some(8));
    // Rays pass the Ignore Raycast box unless asked to see every layer.
    let down = |mask| {
        w.raycast(Vec3::new(5.0, 5.0, 5.0), Vec3::NEG_Y, 10.0, mask)
            .unwrap()
            .thing
    };
    assert_eq!(down(DEFAULT_RAYCAST), None, "the ground");
    assert_eq!(down(ALL_LAYERS), Some(ThingId(3)));
    assert!(
        w.overlap_sphere(Vec3::new(5.0, 0.5, 5.0), 1.0, 1)
            .is_empty()
    );
    assert_eq!(
        w.overlap_sphere(Vec3::new(5.0, 0.5, 5.0), 1.0, ALL_LAYERS),
        vec![ThingId(3)]
    );
    // Moved to Default, the ghost no longer passes through the ground.
    w.set_layer(ThingId(2), 0);
    w.add(
        ThingId(4),
        &ghost,
        &shape,
        Pose::at(Vec3::new(25.0, 2.0, 25.0)),
        1.0,
    )
    .unwrap();
    w.ignore_layers(8, 0, false);
    for _ in 0..120 {
        w.step();
    }
    assert!(w.pose(ThingId(4)).unwrap().position.y > 0.0, "bumps again");
}
