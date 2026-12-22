//! The player's own rules as boxes (`tf_logic::player_code`): they have
//! nothing to fix, Show as C# reads like a Unity controller, and they move
//! and animate the player just as the built-in code does, step by step
//! (the walk to the bit: the same feet and speed on every step).

use tf_anim::locomotion::{Animator, Locomotion, Moving};
use tf_core::glam::{Quat, Vec2, Vec3};
use tf_logic::{Behaviours, Game, KeyChange, PLAYER, check, csharp, player_code};
use tf_physics::{Moves, Shape, resolve};
use tf_play::{
    Actions, Ground, PlayCharacter, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose,
    SceneThing, Settings,
};

fn block(id: u64, at: Vec3, size: f32) -> SceneThing {
    let settings = Settings {
        shape: Shape::Box,
        moves: Moves::StaysStill,
        ..Settings::default()
    };
    let mut points = Vec::new();
    for x in [-0.5, 0.5] {
        for y in [0.0, 1.0] {
            for z in [-0.5, 0.5] {
                points.push(Vec3::new(x, y, z));
            }
        }
    }
    SceneThing {
        id,
        name: format!("Block {id}"),
        key: "test:block".into(),
        shape: resolve(&settings, &points, &[]).ok(),
        settings,
        pose: Pose {
            position: at,
            rotation: Quat::IDENTITY,
        },
        scale: size,
    }
}

/// Flat ground with a wall ahead and a low step to the side.
fn world(kind: PlayerKind) -> PlayWorld {
    let character = (kind == PlayerKind::ThirdPerson).then_some(PlayCharacter {
        feet: Vec3::new(32.0, 0.0, 40.0),
        turn: 0.5,
        height: 1.8,
    });
    PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(65, 65, 1.0, 0.0),
            things: vec![
                block(1, Vec3::new(32.0, 0.0, 30.0), 3.0),
                block(2, Vec3::new(37.0, 0.0, 40.0), 0.25),
            ],
            start: Vec3::new(32.0, 1.7, 40.0),
            yaw: 0.0,
            pitch: 0.0,
            character,
        },
        kind,
        PlayerSettings::default(),
    )
}

/// What is held on each frame of the run, and how far the view turns.
struct Frame {
    keys: &'static [&'static str],
    look: f32,
}

/// Ten seconds: walk, run diagonally while turning, jump (tapped and held),
/// walk into the wall, stop, walk back and stand still.
fn script() -> Vec<Frame> {
    let mut out = Vec::new();
    let mut add = |n: usize, keys: &'static [&'static str], look: f32| {
        for _ in 0..n {
            out.push(Frame { keys, look });
        }
    };
    add(40, &["W"], 0.0);
    add(40, &["W", "D", "Shift"], 0.01);
    add(4, &["W", "Space"], 0.0);
    add(60, &["W"], 0.0);
    add(30, &["W", "Space"], 0.0);
    add(50, &["W"], -0.01);
    add(120, &["W", "Shift"], 0.0);
    add(30, &[], 0.0);
    add(60, &["S", "A"], 0.0);
    add(40, &["Space"], 0.0);
    add(40, &[], 0.0);
    out
}

/// The key changes from one frame's held keys to the next.
fn changes(before: &[&str], now: &[&str]) -> Vec<KeyChange> {
    let mut out: Vec<KeyChange> = before
        .iter()
        .filter(|k| !now.contains(k))
        .map(|k| KeyChange::Released((*k).into()))
        .collect();
    out.extend(
        now.iter()
            .filter(|k| !before.contains(k))
            .map(|k| KeyChange::Pressed((*k).into())),
    );
    out
}

/// What the built-in code reads from the same keys.
fn actions(f: &Frame) -> Actions {
    let held = |k: &str| if f.keys.contains(&k) { 1.0 } else { 0.0 };
    Actions {
        moving: Vec2::new(held("D") - held("A"), held("W") - held("S")),
        jump: f.keys.contains(&"Space"),
        run: f.keys.contains(&"Shift"),
        look: Vec2::new(f.look, 0.0),
        ..Default::default()
    }
}

fn person() -> tf_anim::Character {
    let mut ch = tf_anim::samples::Sample::Person.build();
    let markers = tf_anim::rig::fit_markers(
        &ch.mesh,
        tf_anim::rig::BodyType::TwoLegs,
        Default::default(),
    );
    ch.rig(&markers, tf_anim::weights::WeightOptions::default());
    ch
}

#[test]
fn the_players_rules_have_nothing_to_fix() {
    for b in player_code::behaviours() {
        assert!(check(&b).is_empty(), "{}: {:?}", b.name, check(&b));
        let text = csharp::text(&b);
        assert!(!text.contains("default /*"), "{text}");
    }
    let movement = csharp::text(&player_code::movement());
    for want in [
        "void EveryStep(float seconds)",
        "Vector2 moved = Player.Move(velocity, tryToJumpResult);",
        "Vector2 input = Vector2.ClampMagnitude(",
        "velocity = Vector2.MoveTowards(velocity, wanted, most);",
        "Input.GetAxisRaw(\"Horizontal\")",
        "Mathf.MoveTowardsAngle(Player.facing",
        "Player.jumpSpeed",
    ] {
        assert!(movement.contains(want), "missing {want} in\n{movement}");
    }
    let animation = csharp::text(&player_code::animation());
    assert!(animation.contains("Animator.CrossFade("), "{animation}");
}

#[test]
fn the_boxes_walk_the_player_as_the_built_in_code_does() {
    for kind in [PlayerKind::FirstPerson, PlayerKind::ThirdPerson] {
        let mut built_in = Game::new(world(kind), &Behaviours::new());
        let mut rules: Behaviours = Behaviours::new();
        assert!(player_code::add_to(&mut rules));
        assert!(!player_code::add_to(&mut rules), "added once");
        let mut boxes = Game::new(world(kind), &rules);
        assert!(boxes.world.player_driven());
        assert!(!built_in.world.player_driven());
        let mut before: &[&str] = &[];
        let mut jumped = false;
        let mut furthest: f32 = 0.0;
        for (i, f) in script().iter().enumerate() {
            let a = actions(f);
            built_in.frame(1.0 / 60.0, &a, &changes(before, f.keys));
            let out = boxes.frame(1.0 / 60.0, &a, &changes(before, f.keys));
            assert!(out.error.is_none(), "{:?}", out.error);
            before = f.keys;
            let (p, q) = (built_in.world.feet().unwrap(), boxes.world.feet().unwrap());
            assert!(p == q, "{kind:?} step {i}: built-in {p}, boxes {q}");
            let (vp, vq) = (
                built_in.world.player_motion().unwrap(),
                boxes.world.player_motion().unwrap(),
            );
            assert_eq!(vp.speed, vq.speed, "{kind:?} step {i}: speed");
            assert_eq!(vp.on_ground, vq.on_ground, "{kind:?} step {i}: ground");
            if kind == PlayerKind::ThirdPerson {
                let turn = (vp.facing - vq.facing + std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                assert!(turn.abs() < 1e-3, "{kind:?} step {i}: facing");
            }
            jumped |= p.y > 0.5;
            furthest = furthest.max(p.distance(Vec3::new(32.0, 0.0, 40.0)));
        }
        assert!(jumped && furthest > 5.0, "the run went somewhere");
    }
}

#[test]
fn the_boxes_pick_animations_as_the_built_in_code_does() {
    let ch = person();
    let skel = ch.skeleton.clone().unwrap();
    let loco = Locomotion::for_character(&ch).unwrap();
    let mut animator = Animator::new(loco.clone());
    let mut rules = Behaviours::new();
    player_code::add_to(&mut rules);
    let mut game = Game::new(world(PlayerKind::ThirdPerson), &rules);
    game.set_strides(
        tf_anim::locomotion::Gait::ALL
            .iter()
            .map(|g| (g.word(), loco.stride(*g))),
    );
    let walk_speed = PlayerSettings::default().walker.speed;
    let mut before: &[&str] = &[];
    let mut seen = std::collections::BTreeSet::new();
    for (i, f) in script().iter().enumerate() {
        let out = game.frame(1.0 / 60.0, &actions(f), &changes(before, f.keys));
        assert!(out.error.is_none(), "{:?}", out.error);
        before = f.keys;
        let m = game.world.player_motion().unwrap();
        let moving = Moving {
            speed: m.speed,
            vertical_speed: m.vertical_speed,
            on_ground: m.on_ground,
            walk_speed,
        };
        animator.update(&skel, 1.0 / 60.0, &moving);
        let asked = game.animation().expect("the rules play animations");
        assert_eq!(asked.name, animator.gait().word(), "step {i}");
        let rate = animator.rate(animator.gait(), &moving);
        assert!(
            (asked.speed - rate).abs() < 1e-4,
            "step {i}: {} vs {rate}",
            asked.speed
        );
        seen.insert(asked.name.clone());
    }
    for g in ["Idle", "Walk", "Run", "Jump", "Fall"] {
        assert!(seen.contains(g), "never played {g}: {seen:?}");
    }
}

#[test]
fn old_scenes_keep_the_built_in_code() {
    let game = Game::new(world(PlayerKind::FirstPerson), &Behaviours::new());
    assert!(!game.world.player_driven());
    assert!(game.animation().is_none());
    let mut rules = Behaviours::new();
    rules.insert(PLAYER.into(), vec![player_code::movement()]);
    let game = Game::new(world(PlayerKind::FirstPerson), &rules);
    assert!(game.world.player_driven());
    assert!(
        game.animation().is_none(),
        "no animation rules, so it picks its own"
    );
}

#[test]
fn other_rules_reach_the_players_fields() {
    use tf_graph::{Graph, InPin, OutPin};
    use tf_logic::{Behaviour, Field, LogicNode, Op, PinKind, SCENE, ThingRef, Value};
    // walkSpeed = 2 from the scene's rules, then read back: The player has
    // PlayerMovement, so Get<PlayerMovement>() finds it.
    let mut g: Graph<LogicNode> = Graph::new();
    let start = g.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
    let mut set = LogicNode::new(Op::SetFieldOf);
    set.name = "PlayerMovement".into();
    set.member = "walkSpeed".into();
    set.values[1] = Some(Value::Thing(ThingRef::Player));
    set.values[2] = Some(Value::Number(2.0));
    let set = g.add(set, [0.0, 0.0]);
    let mut read = LogicNode::new(Op::FieldOf);
    read.name = "PlayerMovement".into();
    read.member = "walkSpeed".into();
    read.values[0] = Some(Value::Thing(ThingRef::Player));
    let read = g.add(read, [0.0, 0.0]);
    let mut keep = LogicNode::new(Op::SetVariable);
    keep.name = "seen".into();
    let keep = g.add(keep, [0.0, 0.0]);
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    link(&mut g, start, 0, set, 0);
    link(&mut g, set, 0, keep, 0);
    link(&mut g, read, 0, keep, 1);
    let mut seen = Field::new("seen", PinKind::Number);
    seen.public = true;
    let scene = Behaviour {
        name: "Rules".into(),
        graph: g,
        fields: vec![seen],
        ..Default::default()
    };
    let mut rules = Behaviours::from([(SCENE.to_string(), vec![scene])]);
    player_code::add_to(&mut rules);
    let mut game = Game::new(world(PlayerKind::FirstPerson), &rules);
    let out = game.frame(1.0 / 60.0, &Actions::default(), &[]);
    assert!(out.error.is_none(), "{:?}", out.error);
    assert_eq!(game.variable(SCENE, 0, "seen"), Some(2.0));
    assert_eq!(game.variable(PLAYER, 0, "walkSpeed"), Some(2.0));
}
