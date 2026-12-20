//! Bounce and Grip do what the Inspector says, against the ground and
//! against each other: Bounce 1 comes back about as high as it fell, Bounce 0
//! lands dead, Grip 0 slides like ice and Grip 1 sticks. docs/PHYSICS.md.

use tf_physics::glam::Vec3;
use tf_physics::{Moves, Pose, Settings, Shape, ThingId, World, resolve};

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

fn pushed(shape: Shape, bounce: f32, grip: f32) -> Settings {
    Settings {
        shape,
        moves: Moves::PushedByPhysics,
        bounce,
        grip,
        ..Settings::default()
    }
}

fn add(w: &mut World, id: u64, s: &Settings, at: Vec3) {
    let shape = resolve(s, &unit_points(), &[]).unwrap();
    w.add(ThingId(id), s, &shape, Pose::at(at), 1.0).unwrap();
}

/// Drop a 1 m thing with its bottom `drop` metres above flat ground and
/// return how high its bottom rises again after the first bounce.
fn rebound(shape: Shape, bounce: f32, drop: f32) -> f32 {
    let mut w = World::new();
    flat(&mut w);
    let s = pushed(shape, bounce, 0.6);
    add(&mut w, 1, &s, Vec3::new(16.0, drop + 0.5, 16.0));
    let mut landed = false;
    let mut highest = 0.0f32;
    for _ in 0..(4.0 * 60.0) as usize {
        w.step();
        let v = w.velocity(ThingId(1)).unwrap();
        let bottom = w.pose(ThingId(1)).unwrap().position.y - 0.5;
        if !landed && v.y > 0.0 {
            landed = true;
        }
        if landed {
            highest = highest.max(bottom);
            if v.y < 0.0 && bottom < highest - 0.05 {
                break;
            }
        }
    }
    highest
}

#[test]
fn bounce_1_comes_back_about_as_high_as_it_fell() {
    for shape in [Shape::Ball, Shape::Box] {
        let up = rebound(shape, 1.0, 3.0);
        assert!(
            up > 2.4,
            "{shape:?} with Bounce 1 dropped from 3 m came back {up:.2} m"
        );
    }
}

#[test]
fn bounce_0_lands_dead_and_bounce_half_is_in_between() {
    let dead = rebound(Shape::Ball, 0.0, 3.0);
    assert!(dead < 0.05, "Bounce 0 came back {dead:.2} m");
    let half = rebound(Shape::Ball, 0.5, 3.0);
    // Restitution 0.5 keeps a quarter of the height.
    assert!(
        (0.45..1.2).contains(&half),
        "Bounce 0.5 from 3 m came back {half:.2} m"
    );
}

#[test]
fn a_bouncy_ball_bounces_off_a_dead_box_too() {
    let mut w = World::new();
    flat(&mut w);
    let still = Settings {
        shape: Shape::Box,
        bounce: 0.0,
        ..Settings::default()
    };
    add(&mut w, 1, &still, Vec3::new(16.0, 0.5, 16.0));
    let ball = pushed(Shape::Ball, 1.0, 0.6);
    // Bottom 3 m above the box's top.
    add(&mut w, 2, &ball, Vec3::new(16.0, 1.0 + 3.0 + 0.5, 16.0));
    let mut landed = false;
    let mut highest = 0.0f32;
    for _ in 0..(3.0 * 60.0) as usize {
        w.step();
        let v = w.velocity(ThingId(2)).unwrap();
        let bottom = w.pose(ThingId(2)).unwrap().position.y - 0.5 - 1.0;
        landed |= v.y > 0.0;
        if landed {
            highest = highest.max(bottom);
        }
    }
    assert!(highest > 2.4, "came back {highest:.2} m off the box");
}

/// Put a 1 m box on a slope and return how far it moved down it in `seconds`.
fn slid_on_slope(degrees: f32, grip: f32, seconds: f32) -> f32 {
    let mut w = World::new();
    slope(&mut w, degrees);
    let s = pushed(Shape::Box, 0.0, grip);
    let x = 12.0;
    let ground = (32.0 - x) * degrees.to_radians().tan();
    add(&mut w, 1, &s, Vec3::new(x, ground + 0.75, 16.0));
    // Let it settle onto the slope first.
    for _ in 0..20 {
        w.step();
    }
    let start = w.pose(ThingId(1)).unwrap().position;
    for _ in 0..(seconds * 60.0) as usize {
        w.step();
    }
    let end = w.pose(ThingId(1)).unwrap().position;
    (end - start).length()
}

#[test]
fn grip_0_slides_like_ice_down_a_gentle_slope() {
    // On ice a 10 degree slope pulls at g sin 10 = 1.7 m/s²: about 3.4 m in 2 s.
    let moved = slid_on_slope(10.0, 0.0, 2.0);
    assert!(moved > 2.5, "Grip 0 slid {moved:.2} m in 2 s");
}

#[test]
fn grip_1_sticks_on_the_same_slope() {
    let moved = slid_on_slope(10.0, 1.0, 2.0);
    assert!(moved < 0.05, "Grip 1 slid {moved:.2} m in 2 s");
}

#[test]
fn grip_0_keeps_sliding_across_flat_ground() {
    let mut w = World::new();
    flat(&mut w);
    let s = pushed(Shape::Box, 0.0, 0.0);
    add(&mut w, 1, &s, Vec3::new(8.0, 0.5, 16.0));
    for _ in 0..10 {
        w.step();
    }
    let mass = s.weight_kg;
    w.push(ThingId(1), Vec3::X * 3.0 * mass);
    for _ in 0..60 {
        w.step();
    }
    let v = w.velocity(ThingId(1)).unwrap().x;
    assert!(
        v > 2.7,
        "Grip 0 box pushed at 3 m/s is going {v:.2} m/s a second later"
    );
}

#[test]
fn grip_is_the_slipperier_of_two_things() {
    // An ice box on a grippy still block slides; the block's grip doesn't stop it.
    let mut w = World::new();
    flat(&mut w);
    let block = Settings {
        shape: Shape::Box,
        grip: 1.0,
        ..Settings::default()
    };
    let shape = resolve(&block, &unit_points(), &[]).unwrap();
    w.add(
        ThingId(1),
        &block,
        &shape,
        Pose::at(Vec3::new(12.0, 0.25, 16.0)),
        8.0,
    )
    .unwrap();
    let ice = pushed(Shape::Box, 0.0, 0.0);
    add(&mut w, 2, &ice, Vec3::new(10.0, 4.0 + 0.5, 16.0));
    for _ in 0..30 {
        w.step();
    }
    w.push(ThingId(2), Vec3::X * 3.0 * ice.weight_kg);
    for _ in 0..60 {
        w.step();
    }
    let v = w.velocity(ThingId(2)).unwrap().x;
    assert!(v > 2.7, "ice on a grippy block is going {v:.2} m/s");
}
