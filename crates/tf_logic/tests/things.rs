//! Things while playing: turning them (Rotation, Unity's Quaternion), their
//! size, and finding them by name, with what Show as C# writes and the
//! mistakes that pause play. docs/LOGIC.md, "Things and turning".

use tf_core::glam::{Quat, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{
    Behaviour, Behaviours, Field, Game, LogicNode, Op, PinKind, SCENE, Value, check, csharp,
    rotation,
};
use tf_physics::{Moves, Shape, resolve};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose, SceneThing, Settings,
};

/// A small graph builder for tests.
struct G(Graph<LogicNode>);

impl G {
    fn new() -> Self {
        Self(Graph::new())
    }
    fn add(&mut self, op: Op) -> NodeId {
        self.0.add(LogicNode::new(op), [0.0, 0.0])
    }
    fn named(&mut self, op: Op, name: &str) -> NodeId {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        self.0.add(n, [0.0, 0.0])
    }
    fn set(&mut self, node: NodeId, pin: usize, v: Value) {
        self.0.node_mut(node).unwrap().kind.values[pin] = Some(v);
    }
    fn link(&mut self, from: NodeId, out: usize, to: NodeId, inp: usize) {
        self.0
            .connect(
                OutPin {
                    node: from,
                    pin: out,
                },
                InPin { node: to, pin: inp },
            )
            .unwrap();
    }
    fn behaviour(self, name: &str) -> Behaviour {
        Behaviour {
            name: name.into(),
            graph: self.0,
            ..Default::default()
        }
    }
}

fn cube() -> Vec<Vec3> {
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

fn thing(id: u64, key: &str, settings: Settings, at: Vec3, scale: f32) -> SceneThing {
    SceneThing {
        id,
        name: format!("{key} {id}"),
        key: key.into(),
        shape: resolve(&settings, &cube(), &[]).ok(),
        settings,
        pose: Pose {
            position: at,
            rotation: Quat::IDENTITY,
        },
        scale,
    }
}

fn world(things: Vec<SceneThing>, kind: PlayerKind) -> PlayWorld {
    PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(65, 65, 1.0, 0.0),
            things,
            start: Vec3::new(32.0, 1.7, 40.0),
            yaw: 0.0,
            pitch: 0.0,
            character: None,
        },
        kind,
        PlayerSettings::default(),
    )
}

fn scene_rules(b: Behaviour) -> Behaviours {
    Behaviours::from([(SCENE.to_string(), vec![b])])
}

fn run(g: &mut Game, steps: usize, a: &Actions) {
    for _ in 0..steps {
        g.frame(1.0 / 60.0, a, &[]);
    }
}

fn named(id: u64, name: &str, key: &str, settings: Settings, at: Vec3) -> SceneThing {
    let mut t = thing(id, key, settings, at, 1.0);
    t.name = name.into();
    t
}

fn moved_by_logic() -> Settings {
    Settings {
        moves: Moves::MovedByLogic,
        shape: Shape::Box,
        ..Settings::default()
    }
}

fn error(game: &Game) -> String {
    game.error().map(|e| e.message.clone()).unwrap_or_default()
}

fn facing(game: &Game, id: u64) -> [f32; 3] {
    rotation::angles(game.world.pose(id).unwrap().rotation.to_array())
}

#[test]
fn turn_spins_a_thing_steadily_from_every_step() {
    // Turn(Me, 0f, (90f * seconds), 0f); a quarter turn a second.
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let turn = g.add(Op::Turn);
    let times = g.add(Op::Multiply);
    g.set(times, 1, Value::Number(90.0));
    g.link(every, 0, turn, 0);
    g.link(every, 1, times, 0);
    g.link(times, 0, turn, 3);
    let b = g.behaviour("Spin");
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    let mut game = Game::new(
        world(
            vec![named(
                5,
                "Coin 5",
                "test:coin",
                moved_by_logic(),
                Vec3::new(30.0, 0.0, 30.0),
            )],
            PlayerKind::FreeCamera,
        ),
        &Behaviours::from([("test:coin".to_string(), vec![b.clone()])]),
    );
    run(&mut game, 60, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    let [x, y, z] = facing(&game, 5);
    assert!(
        (y - 90.0).abs() < 0.05 && x.abs() < 0.01 && z.abs() < 0.01,
        "{x} {y} {z}"
    );
    assert!(
        game.world.moving().any(|(id, _, _)| id == 5),
        "it is drawn turned"
    );
    assert!(
        csharp::text(&b).contains("Turn(Me, 0f, (seconds * 90f), 0f);"),
        "{}",
        csharp::text(&b)
    );
}

#[test]
fn two_turns_in_one_chain_both_count() {
    // Turn(Me, 0f, 90f, 0f); Turn(Me, 0f, 90f, 0f); is half a turn, as in C#.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let a = g.add(Op::Turn);
    let b2 = g.add(Op::Turn);
    g.set(a, 3, Value::Number(90.0));
    g.set(b2, 3, Value::Number(90.0));
    g.link(start, 0, a, 0);
    g.link(a, 0, b2, 0);
    let mut game = Game::new(
        world(
            vec![named(
                5,
                "Door",
                "test:door",
                moved_by_logic(),
                Vec3::new(30.0, 0.0, 30.0),
            )],
            PlayerKind::FreeCamera,
        ),
        &Behaviours::from([("test:door".to_string(), vec![g.behaviour("Half")])]),
    );
    run(&mut game, 2, &Actions::default());
    let [_, y, _] = facing(&game, 5);
    assert!((y - 180.0).abs() < 0.05, "{y}");
}

#[test]
fn move_then_turn_in_one_step_keeps_both() {
    // MoveBy(Me, (0.1, 0, 0)); Turn(Me, 0, 1, 0); every step, as a car drives.
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let mv = g.add(Op::MoveBy);
    g.set(mv, 2, Value::Position([0.1, 0.0, 0.0]));
    let turn = g.add(Op::Turn);
    g.set(turn, 3, Value::Number(1.0));
    g.link(every, 0, mv, 0);
    g.link(mv, 0, turn, 0);
    let mut game = Game::new(
        world(
            vec![named(
                5,
                "Car",
                "test:car",
                moved_by_logic(),
                Vec3::new(20.0, 0.0, 30.0),
            )],
            PlayerKind::FreeCamera,
        ),
        &Behaviours::from([("test:car".to_string(), vec![g.behaviour("Drive")])]),
    );
    run(&mut game, 30, &Actions::default());
    let p = game.world.pose(5).unwrap().position;
    assert!((p.x - 23.0).abs() < 0.01, "{p}");
    let [_, y, _] = facing(&game, 5);
    assert!((y - 30.0).abs() < 0.05, "{y}");
}

#[test]
fn look_at_points_the_front_at_the_target() {
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let look = g.add(Op::LookAt);
    g.set(look, 2, Value::Position([34.0, 0.0, 30.0]));
    g.link(every, 0, look, 0);
    let dirs = g.add(Op::Directions);
    let set = g.named(Op::SetVariable, "ahead");
    g.link(look, 0, set, 0);
    g.link(dirs, 0, set, 1);
    let mut b = g.behaviour("Guard");
    b.fields = vec![Field::new("ahead", PinKind::Position)];
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    let mut game = Game::new(
        world(
            vec![named(
                5,
                "Guard",
                "test:guard",
                moved_by_logic(),
                Vec3::new(30.0, 0.0, 30.0),
            )],
            PlayerKind::FreeCamera,
        ),
        &Behaviours::from([("test:guard".to_string(), vec![b])]),
    );
    run(&mut game, 3, &Actions::default());
    let Some(Value::Position(f)) = game.field_value("test:guard", 0, "ahead") else {
        panic!("no ahead");
    };
    assert!(
        (f[0] - 1.0).abs() < 1e-4 && f[1].abs() < 1e-4 && f[2].abs() < 1e-4,
        "{f:?}"
    );
}

#[test]
fn set_size_grows_the_thing_and_its_body() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let grow = g.add(Op::SetSize);
    g.set(grow, 2, Value::Number(2.5));
    let size = g.add(Op::SizeOf);
    let set = g.named(Op::SetVariable, "now");
    g.link(start, 0, grow, 0);
    g.link(grow, 0, set, 0);
    g.link(size, 0, set, 1);
    let mut b = g.behaviour("Grow");
    b.fields = vec![Field::new("now", PinKind::Number)];
    let ball = Settings {
        moves: Moves::PushedByPhysics,
        shape: Shape::Box,
        ..Settings::default()
    };
    let mut game = Game::new(
        world(
            vec![named(
                5,
                "Ball",
                "test:ball",
                ball,
                Vec3::new(30.0, 0.0, 30.0),
            )],
            PlayerKind::FreeCamera,
        ),
        &Behaviours::from([("test:ball".to_string(), vec![b])]),
    );
    run(&mut game, 30, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    assert_eq!(game.world.scale_of(5), Some(2.5));
    assert_eq!(
        game.field_value("test:ball", 0, "now"),
        Some(Value::Number(2.5))
    );
    // It still rests on the ground by its base (tf_physics checks the
    // body itself grew).
    let y = game.world.pose(5).unwrap().position.y;
    assert!(y.abs() < 0.05, "{y}");
}

#[test]
fn every_copy_of_and_find_by_name_reach_things_by_their_names() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let all = g.named(Op::EveryCopyOf, "coin");
    let count = g.add(Op::ListCount);
    g.link(all, 0, count, 0);
    let set_n = g.named(Op::SetVariable, "n");
    g.link(start, 0, set_n, 0);
    g.link(count, 0, set_n, 1);
    let mut last = set_n;
    for (field, find) in [("two", "Coin 2"), ("first", "Coin"), ("none", "Nothing")] {
        let f = g.named(Op::FindByName, find);
        let name = g.add(Op::NameOf);
        g.link(f, 0, name, 0);
        let set = g.named(Op::SetVariable, field);
        g.link(last, 0, set, 0);
        g.link(name, 0, set, 1);
        last = set;
    }
    let mut b = g.behaviour("Counter");
    b.fields = vec![
        Field::new("n", PinKind::Int),
        Field::new("two", PinKind::Text),
        Field::new("first", PinKind::Text),
        Field::new("none", PinKind::Text),
    ];
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    let still = Settings {
        solid: false,
        ..Settings::default()
    };
    let coins = (1..=3)
        .map(|i| {
            named(
                i,
                &format!("Coin {i}"),
                "test:coin",
                still,
                Vec3::new(30.0 + i as f32, 0.0, 30.0),
            )
        })
        .collect();
    let coin_rules = G::new().behaviour("Nothing yet");
    let mut rules = scene_rules(b.clone());
    rules.insert("test:coin".into(), vec![coin_rules]);
    let mut game = Game::new(world(coins, PlayerKind::FreeCamera), &rules);
    run(&mut game, 1, &Actions::default());
    let text = |n| match game.field_value(SCENE, 0, n) {
        Some(Value::Text(t)) => t,
        other => panic!("{other:?}"),
    };
    assert_eq!(game.field_value(SCENE, 0, "n"), Some(Value::Int(3)));
    assert_eq!(text("two"), "Coin 2");
    assert_eq!(text("first"), "Coin 1");
    assert_eq!(text("none"), "");
    let cs = csharp::text(&b);
    for want in ["FindAll(\"coin\").Count", "NameOf(Find(\"Coin 2\"))"] {
        assert!(cs.contains(want), "missing {want} in\n{cs}");
    }
}

#[test]
fn rotation_fields_and_maths_follow_unity() {
    // facing = Rotation.Euler(0f, 90f, 0f) * Rotation.Euler(30f, 0f, 0f);
    // spot = Rotation.LookRotation(new Position(1f, 0f, 0f)) * new Position(0f, 0f, -2f);
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let yaw = g.add(Op::MakeRotation);
    g.set(yaw, 1, Value::Number(90.0));
    let tilt = g.add(Op::MakeRotation);
    g.set(tilt, 0, Value::Number(30.0));
    let both = g.add(Op::CombineRotations);
    g.link(yaw, 0, both, 0);
    g.link(tilt, 0, both, 1);
    let set = g.named(Op::SetVariable, "facing");
    g.link(start, 0, set, 0);
    g.link(both, 0, set, 1);
    let look = g.add(Op::LookRotation);
    g.set(look, 0, Value::Position([1.0, 0.0, 0.0]));
    let turn = g.add(Op::TurnPosition);
    g.link(look, 0, turn, 0);
    g.set(turn, 1, Value::Position([0.0, 0.0, -2.0]));
    let set2 = g.named(Op::SetVariable, "spot");
    g.link(set, 0, set2, 0);
    g.link(turn, 0, set2, 1);
    let mut b = g.behaviour("Maths");
    b.fields = vec![
        Field::new("facing", PinKind::Rotation),
        Field::new("spot", PinKind::Position),
        Field::new("facings", PinKind::List(tf_logic::Elem::Rotation)),
    ];
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(b.clone()),
    );
    run(&mut game, 1, &Actions::default());
    let Some(Value::Rotation(q)) = game.field_value(SCENE, 0, "facing") else {
        panic!("no facing");
    };
    let a = rotation::angles(q);
    assert!(
        (a[0] - 30.0).abs() < 1e-3 && (a[1] - 90.0).abs() < 1e-3,
        "{a:?}"
    );
    let Some(Value::Position(p)) = game.field_value(SCENE, 0, "spot") else {
        panic!("no spot");
    };
    assert!((p[0] - 2.0).abs() < 1e-4 && p[2].abs() < 1e-4, "{p:?}");
    assert_eq!(
        Value::Rotation(rotation::IDENTITY).text(),
        "(0.00000, 0.00000, 0.00000, 1.00000)",
        "Unity's Quaternion ToString"
    );
    let cs = csharp::text(&b);
    for want in [
        "Rotation facing = Rotation.Identity;",
        "List<Rotation> facings",
        "(Rotation.Euler(0f, 90f, 0f) * Rotation.Euler(30f, 0f, 0f))",
        "(Rotation.LookRotation(new Position(1f, 0f, 0f)) * new Position(0f, 0f, -2f))",
    ] {
        assert!(cs.contains(want), "missing {want} in\n{cs}");
    }
}

#[test]
fn turning_nobody_or_the_player_and_a_negative_size_pause_play() {
    let try_it = |op: Op, thing: Option<Value>, size: f32| {
        let mut g = G::new();
        let start = g.add(Op::PlayStarts);
        let act = g.add(op);
        if let Some(t) = thing {
            g.set(act, 1, t);
        }
        if op == Op::SetSize {
            g.set(act, 2, Value::Number(size));
        }
        g.link(start, 0, act, 0);
        let mut game = Game::new(
            world(
                vec![named(
                    5,
                    "Door",
                    "test:door",
                    moved_by_logic(),
                    Vec3::new(30.0, 0.0, 30.0),
                )],
                PlayerKind::FreeCamera,
            ),
            &scene_rules(g.behaviour("Oops")),
        );
        run(&mut game, 1, &Actions::default());
        error(&game)
    };
    assert!(try_it(Op::Turn, None, 1.0).contains("no thing to turn"));
    assert!(
        try_it(
            Op::LookAt,
            Some(Value::Thing(tf_logic::ThingRef::Player)),
            1.0
        )
        .contains("can't turn the player")
    );
    assert!(
        try_it(
            Op::SetSize,
            Some(Value::Thing(tf_logic::ThingRef::Id(5))),
            -1.0
        )
        .contains("Use 0 or more")
    );
    assert!(
        try_it(
            Op::SetSize,
            Some(Value::Thing(tf_logic::ThingRef::Id(5))),
            3.0
        )
        .is_empty()
    );
}
