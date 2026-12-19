//! The walker: ramps it can and can't climb, ledges, jumping and walking
//! downhill. docs/engine/physics.md.

use tf_physics::glam::{Quat, Vec2, Vec3};
use tf_physics::{Pose, Resolved, Settings, ThingId, Walker, WalkerSettings, World};

fn world() -> World {
    let mut w = World::new();
    w.set_ground(&vec![0.0; 65 * 65], 65, 65, 1.0);
    w
}

/// A still box with its bottom-left-front corner logic kept simple: centred at `center`.
fn add_box(w: &mut World, id: u64, center: Vec3, half: Vec3, rotation: Quat) {
    let shape = Resolved::Box {
        center: Vec3::ZERO,
        half,
    };
    w.add(
        ThingId(id),
        &Settings::default(),
        &shape,
        Pose {
            position: center,
            rotation,
        },
        1.0,
    )
    .unwrap();
}

/// A ramp rising along +X from x = 10 at `degrees`, 20 m long.
fn ramp(w: &mut World, degrees: f32) {
    let a = degrees.to_radians();
    let len = 20.0;
    let half = Vec3::new(len * 0.5, 0.2, 3.0);
    // Centre of the top surface's middle sits at (10 + cos a * len/2, sin a * len/2).
    let up = Vec3::new(-a.sin(), a.cos(), 0.0);
    let mid = Vec3::new(10.0 + a.cos() * len * 0.5, a.sin() * len * 0.5, 32.0) - up * 0.2;
    add_box(w, 100, mid, half, Quat::from_rotation_z(a));
}

fn walk(w: &mut World, walker: &mut Walker, dir: Vec2, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        walker.step(w, dir, false);
        w.step();
    }
}

#[test]
fn walks_up_a_gentle_ramp() {
    let mut w = world();
    ramp(&mut w, 30.0);
    w.step();
    let mut p = Walker::new(
        &mut w,
        ThingId(1),
        Vec3::new(6.0, 0.0, 32.0),
        WalkerSettings::default(),
    );
    walk(&mut w, &mut p, Vec2::X, 4.0);
    assert!(p.feet().y > 3.0, "climbed: {:?}", p.feet());
}

#[test]
fn stops_at_a_steep_ramp() {
    let mut w = world();
    ramp(&mut w, 60.0);
    w.step();
    let mut p = Walker::new(
        &mut w,
        ThingId(1),
        Vec3::new(6.0, 0.0, 32.0),
        WalkerSettings::default(),
    );
    walk(&mut w, &mut p, Vec2::X, 4.0);
    assert!(p.feet().y < 1.0, "should not climb: {:?}", p.feet());
}

#[test]
fn steps_up_a_low_ledge_but_not_a_high_one() {
    for (height, climbs) in [(0.25, true), (0.5, false)] {
        let mut w = world();
        add_box(
            &mut w,
            100,
            Vec3::new(20.0, height * 0.5, 32.0),
            Vec3::new(5.0, height * 0.5, 5.0),
            Quat::IDENTITY,
        );
        w.step();
        let mut p = Walker::new(
            &mut w,
            ThingId(1),
            Vec3::new(10.0, 0.0, 32.0),
            WalkerSettings::default(),
        );
        walk(&mut w, &mut p, Vec2::X, 3.0);
        let on_top = p.feet().y > height - 0.05;
        assert_eq!(on_top, climbs, "ledge {height}: feet {:?}", p.feet());
    }
}

#[test]
fn a_jump_rises_about_the_jump_height() {
    let mut w = world();
    w.step();
    let s = WalkerSettings::default();
    let mut p = Walker::new(&mut w, ThingId(1), Vec3::new(32.0, 0.0, 32.0), s);
    walk(&mut w, &mut p, Vec2::ZERO, 0.5);
    assert!(p.on_ground());
    let start = p.feet().y;
    let mut top = start;
    p.step(&mut w, Vec2::ZERO, true);
    w.step();
    for _ in 0..120 {
        p.step(&mut w, Vec2::ZERO, false);
        w.step();
        top = top.max(p.feet().y);
    }
    let rise = top - start;
    assert!(
        (rise - s.jump_height).abs() < 0.12 * s.jump_height,
        "rose {rise}"
    );
    assert!(p.on_ground());
}

#[test]
fn stays_on_the_ground_walking_downhill() {
    let mut w = World::new();
    let t = 20f32.to_radians().tan();
    let mut h = vec![0.0; 65 * 65];
    for z in 0..65 {
        for x in 0..65 {
            h[z * 65 + x] = (64 - x) as f32 * t;
        }
    }
    w.set_ground(&h, 65, 65, 1.0);
    w.step();
    let mut p = Walker::new(
        &mut w,
        ThingId(1),
        Vec3::new(10.0, (64.0 - 10.0) * t, 32.0),
        WalkerSettings::default(),
    );
    walk(&mut w, &mut p, Vec2::ZERO, 0.5);
    let mut airborne = 0;
    for _ in 0..180 {
        p.step(&mut w, Vec2::X, false);
        w.step();
        if !p.on_ground() {
            airborne += 1;
        }
    }
    assert!(airborne <= 2, "left the ground {airborne} steps");
}

/// Ground rising along -X at `degrees`, 65 x 65 points one metre apart.
fn slope(degrees: f32) -> (World, impl Fn(f32) -> f32) {
    let t = degrees.to_radians().tan();
    let mut heights = vec![0.0; 65 * 65];
    for z in 0..65 {
        for x in 0..65 {
            heights[z * 65 + x] = (64 - x) as f32 * t;
        }
    }
    let mut w = World::new();
    w.set_ground(&heights, 65, 65, 1.0);
    (w, move |x: f32| (64.0 - x) * t)
}

#[test]
fn stands_still_on_a_slope_it_could_climb() {
    for degrees in [10.0, 25.0, 40.0] {
        let (mut w, height) = slope(degrees);
        w.step();
        let mut p = Walker::new(
            &mut w,
            ThingId(1),
            Vec3::new(32.0, height(32.0), 32.0),
            WalkerSettings::default(),
        );
        // Let it settle onto the ground first.
        walk(&mut w, &mut p, Vec2::ZERO, 5.0);
        assert!(p.on_ground(), "{degrees} degrees: standing");
        let start = p.feet();
        walk(&mut w, &mut p, Vec2::ZERO, 30.0);
        let crept = p.feet() - start;
        assert!(
            crept.length() < 0.01,
            "{degrees} degrees: crept {crept} in 30 s of standing still"
        );
    }
}
