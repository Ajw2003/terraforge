//! Making copies while playing (Unity's Instantiate) and attaching things
//! to each other (SetParent), with what Show as C# writes and the mistakes
//! that pause play. docs/LOGIC.md, "Things and turning".

use tf_core::glam::{Quat, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{
    Behaviour, Behaviours, Field, Game, KeyChange, LogicNode, Op, PinKind, SCENE, ThingRef, Value,
    check, csharp, rotation,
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

fn still() -> Settings {
    Settings {
        solid: false,
        ..Settings::default()
    }
}

fn pushed() -> Settings {
    Settings {
        moves: Moves::PushedByPhysics,
        shape: Shape::Box,
        ..Settings::default()
    }
}

fn press(g: &mut Game, key: &str) {
    g.frame(
        1.0 / 60.0,
        &Actions::default(),
        &[KeyChange::Pressed(key.into())],
    );
}

/// Every step adds 1 to `steps`; When play starts sets `started`.
fn counting_rules() -> Behaviour {
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let add = g.named(Op::ChangeVariable, "steps");
    g.set(add, 1, Value::Int(1));
    g.link(every, 0, add, 0);
    let start = g.add(Op::PlayStarts);
    let set = g.named(Op::SetVariable, "started");
    g.set(set, 1, Value::YesNo(true));
    g.link(start, 0, set, 0);
    let mut b = g.behaviour("Count");
    b.fields = vec![
        Field::new("steps", PinKind::Int),
        Field::new("started", PinKind::YesNo),
    ];
    b
}

fn int(v: Option<Value>) -> i64 {
    match v {
        Some(Value::Int(i)) => i as i64,
        other => panic!("{other:?}"),
    }
}

#[test]
fn make_a_copy_places_it_and_starts_its_rules_with_the_fields_it_had() {
    // Wait(0.5f); Thing copy = Instantiate(Find("Coin"), new Position(10, 0, 12), Rotation.Euler(0, 90, 0)); made = copy;
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let wait = g.add(Op::Wait);
    g.set(wait, 1, Value::Number(0.5));
    let find = g.named(Op::FindByName, "Coin");
    let turn = g.add(Op::MakeRotation);
    g.set(turn, 1, Value::Number(90.0));
    let copy = g.add(Op::MakeCopy);
    g.set(copy, 2, Value::Position([10.0, 0.0, 12.0]));
    let keep = g.named(Op::SetVariable, "made");
    g.link(start, 0, wait, 0);
    g.link(wait, 0, copy, 0);
    g.link(find, 0, copy, 1);
    g.link(turn, 0, copy, 3);
    g.link(copy, 0, keep, 0);
    g.link(copy, 1, keep, 1);
    let mut b = g.behaviour("Spawner");
    b.fields = vec![Field::new("made", PinKind::Thing)];
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    let cs = csharp::text(&b);
    assert!(
        cs.contains("Thing copy = Instantiate(Find(\"Coin\"), ") && cs.contains("made = copy;"),
        "{cs}"
    );

    let mut rules = scene_rules(b);
    rules.insert("test:coin".into(), vec![counting_rules()]);
    let coin = named(
        1,
        "Coin 1",
        "test:coin",
        moved_by_logic(),
        Vec3::new(30.0, 0.0, 30.0),
    );
    let mut game = Game::new(world(vec![coin], PlayerKind::FreeCamera), &rules);
    run(&mut game, 60, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));

    let Some(Value::Thing(ThingRef::Id(made))) = game.field_value(SCENE, 0, "made") else {
        panic!("{:?}", game.field_value(SCENE, 0, "made"));
    };
    assert_ne!(made, 1);
    let pose = game.world.pose(made).unwrap();
    assert!(
        pose.position.distance(Vec3::new(10.0, 0.0, 12.0)) < 1e-3,
        "{pose:?}"
    );
    let [_, y, _] = rotation::angles(pose.rotation.to_array());
    assert!((y - 90.0).abs() < 0.01, "{y}");
    assert_eq!(game.world.name_of(made), Some("Coin copy 1"));
    assert_eq!(game.world.kind_name_of(made), Some("Coin"));
    assert_eq!(game.world.things_named("coin").count(), 2);
    // Its own rules run: When play starts, and Every step from where the
    // coin's count was when it was copied, about 30 steps in.
    assert_eq!(
        game.field_value_on("test:coin", 0, made, "started"),
        Some(Value::YesNo(true))
    );
    let coin_steps = int(game.field_value_on("test:coin", 0, 1, "steps"));
    let copy_steps = int(game.field_value_on("test:coin", 0, made, "steps"));
    assert_eq!(coin_steps, 60);
    assert!((58..=60).contains(&copy_steps), "{copy_steps}");
}

#[test]
fn attach_carries_a_thing_and_let_go_drops_it() {
    // AttachTo(Find("Crate"), Find("Cart")); Every step: MoveBy(Find("Cart"), -0.05 m along X); Turn it 1 degree.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let crate_ = g.named(Op::FindByName, "Crate");
    let cart = g.named(Op::FindByName, "Cart");
    let attach = g.add(Op::AttachTo);
    g.link(start, 0, attach, 0);
    g.link(crate_, 0, attach, 1);
    g.link(cart, 0, attach, 2);
    let parent = g.add(Op::ParentOf);
    g.link(crate_, 0, parent, 0);
    let name = g.add(Op::NameOf);
    g.link(parent, 0, name, 0);
    let keep = g.named(Op::SetVariable, "carrier");
    g.link(attach, 0, keep, 0);
    g.link(name, 0, keep, 1);

    let every = g.add(Op::EveryStep);
    let mv = g.add(Op::MoveBy);
    g.set(mv, 2, Value::Position([-0.05, 0.0, 0.0]));
    g.link(every, 0, mv, 0);
    g.link(cart, 0, mv, 1);
    let spin = g.add(Op::Turn);
    g.set(spin, 3, Value::Number(1.0));
    g.link(mv, 0, spin, 0);
    g.link(cart, 0, spin, 1);

    let key = g.named(Op::KeyPressed, "G");
    let drop = g.add(Op::Detach);
    g.link(key, 0, drop, 0);
    g.link(crate_, 0, drop, 1);

    let mut b = g.behaviour("Carry");
    b.fields = vec![Field::new("carrier", PinKind::Text)];
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    let cs = csharp::text(&b);
    for want in [
        "AttachTo(Find(\"Crate\"), Find(\"Cart\"));",
        "NameOf(ParentOf(Find(\"Crate\")))",
        "Detach(Find(\"Crate\"));",
    ] {
        assert!(cs.contains(want), "missing {want} in\n{cs}");
    }

    let things = vec![
        named(
            1,
            "Cart",
            "test:cart",
            moved_by_logic(),
            Vec3::new(20.0, 0.0, 30.0),
        ),
        named(
            2,
            "Crate",
            "test:crate",
            pushed(),
            Vec3::new(20.0, 1.0, 32.0),
        ),
    ];
    let mut game = Game::new(world(things, PlayerKind::FreeCamera), &scene_rules(b));
    run(&mut game, 90, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    assert_eq!(
        game.field_value(SCENE, 0, "carrier"),
        Some(Value::Text("Cart".into()))
    );
    assert_eq!(game.world.parent_of(2), Some(1));
    // The crate sat 1 m up and 2 m behind the cart; the cart has since
    // gone 4.5 m back along X and turned 90 degrees, and the crate with it,
    // held up off the ground.
    let cart_pose = game.world.pose(1).unwrap();
    let want = cart_pose.position + cart_pose.rotation * Vec3::new(0.0, 1.0, 2.0);
    let crate_pose = game.world.pose(2).unwrap();
    assert!(
        crate_pose.position.distance(want) < 0.01,
        "{crate_pose:?} {want}"
    );
    assert!((crate_pose.position.y - 1.0).abs() < 0.01);
    let [_, y, _] = rotation::angles(crate_pose.rotation.to_array());
    assert!((y - 90.0).abs() < 0.5, "{y}");

    // Let go: the cart drives on, the crate falls to the ground and stays.
    let held = crate_pose.position;
    press(&mut game, "G");
    run(&mut game, 120, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    assert_eq!(game.world.parent_of(2), None);
    let dropped = game.world.pose(2).unwrap().position;
    assert!(dropped.y < 0.6, "it fell: {dropped}");
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    assert!(
        flat(dropped).distance(flat(held)) < 0.5,
        "it fell where it was let go: {held} to {dropped}"
    );
    let cart = game.world.pose(1).unwrap().position;
    assert!(
        flat(cart).distance(flat(held)) > 4.0,
        "the cart went on: {cart}"
    );
}

#[test]
fn a_spinning_thing_on_a_spinning_parent_still_goes_round_with_it() {
    // The moon is attached to the planet; both Turn 1 degree every step,
    // as a child's transform.Rotate turns it where it sits.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let moon = g.named(Op::FindByName, "Moon");
    let planet = g.named(Op::FindByName, "Planet");
    let attach = g.add(Op::AttachTo);
    g.link(start, 0, attach, 0);
    g.link(moon, 0, attach, 1);
    g.link(planet, 0, attach, 2);
    let b = g.behaviour("Sky");
    let mut spin = G::new();
    let every = spin.add(Op::EveryStep);
    let turn = spin.add(Op::Turn);
    spin.set(turn, 3, Value::Number(1.0));
    spin.link(every, 0, turn, 0);
    let spin = spin.behaviour("Spin");
    let things = vec![
        named(
            1,
            "Planet",
            "test:ball",
            moved_by_logic(),
            Vec3::new(30.0, 0.0, 30.0),
        ),
        named(
            2,
            "Moon",
            "test:ball",
            moved_by_logic(),
            Vec3::new(33.0, 0.0, 30.0),
        ),
    ];
    let mut rules = scene_rules(b);
    rules.insert("test:ball".into(), vec![spin]);
    let mut game = Game::new(world(things, PlayerKind::FreeCamera), &rules);
    run(&mut game, 91, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    // 90 degrees of the planet's turn carried the moon from +X round to -Z.
    let p = game.world.pose(2).unwrap().position;
    assert!(p.distance(Vec3::new(30.0, 0.0, 27.0)) < 0.1, "{p}");
}

#[test]
fn copying_a_carrier_copies_what_it_carries() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let rider = g.named(Op::FindByName, "Rider");
    let horse = g.named(Op::FindByName, "Horse");
    let attach = g.add(Op::AttachTo);
    g.link(start, 0, attach, 0);
    g.link(rider, 0, attach, 1);
    g.link(horse, 0, attach, 2);
    let copy = g.add(Op::MakeCopy);
    g.set(copy, 2, Value::Position([40.0, 0.0, 40.0]));
    g.link(attach, 0, copy, 0);
    g.link(horse, 0, copy, 1);
    let keep = g.named(Op::SetVariable, "second");
    g.link(copy, 0, keep, 0);
    g.link(copy, 1, keep, 1);
    let mut b = g.behaviour("Herd");
    b.fields = vec![Field::new("second", PinKind::Thing)];
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    let things = vec![
        named(
            1,
            "Horse",
            "test:horse",
            still(),
            Vec3::new(20.0, 0.0, 20.0),
        ),
        named(
            2,
            "Rider",
            "test:rider",
            still(),
            Vec3::new(20.0, 2.0, 20.0),
        ),
    ];
    let mut game = Game::new(world(things, PlayerKind::FreeCamera), &scene_rules(b));
    run(&mut game, 2, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    let Some(Value::Thing(ThingRef::Id(second))) = game.field_value(SCENE, 0, "second") else {
        panic!()
    };
    let riders: Vec<u64> = game.world.things_named("rider").collect();
    assert_eq!(riders.len(), 2);
    let new_rider = riders[1];
    assert_eq!(game.world.parent_of(new_rider), Some(second));
    let p = game.world.pose(new_rider).unwrap().position;
    assert!(p.distance(Vec3::new(40.0, 2.0, 40.0)) < 1e-3, "{p}");
}

#[test]
fn copies_and_attaching_say_what_went_wrong() {
    fn first_error(b: Behaviour, things: Vec<SceneThing>) -> String {
        let mut game = Game::new(world(things, PlayerKind::FirstPerson), &scene_rules(b));
        run(&mut game, 80, &Actions::default());
        error(&game)
    }
    // Copying the player.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let player = g.add(Op::ThePlayer);
    let copy = g.add(Op::MakeCopy);
    g.link(start, 0, copy, 0);
    g.link(player, 0, copy, 1);
    let e = first_error(g.behaviour("Copy player"), vec![]);
    assert!(e.contains("can't copy the player"), "{e}");

    // A ring: the box onto the ball, then the ball onto the box.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let a = g.named(Op::FindByName, "Box");
    let b = g.named(Op::FindByName, "Ball");
    let one = g.add(Op::AttachTo);
    let two = g.add(Op::AttachTo);
    g.link(start, 0, one, 0);
    g.link(a, 0, one, 1);
    g.link(b, 0, one, 2);
    g.link(one, 0, two, 0);
    g.link(b, 0, two, 1);
    g.link(a, 0, two, 2);
    let things = vec![
        named(1, "Box", "test:box", still(), Vec3::new(20.0, 0.0, 20.0)),
        named(2, "Ball", "test:ball", still(), Vec3::new(22.0, 0.0, 20.0)),
    ];
    let e = first_error(g.behaviour("Ring"), things.clone());
    assert!(e.contains("can't be attached to itself"), "{e}");

    // Copies made every step without end stop at 10,000.
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let many = g.add(Op::Repeat);
    g.set(many, 1, Value::Int(200));
    let find = g.named(Op::FindByName, "Box");
    let copy = g.add(Op::MakeCopy);
    g.link(every, 0, many, 0);
    g.link(many, 0, copy, 0);
    g.link(find, 0, copy, 1);
    let e = first_error(g.behaviour("Flood"), things);
    assert!(e.contains("10,000 copies are in play"), "{e}");

    // Copy is only known after its box, as a C# local.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let copy = g.add(Op::MakeCopy);
    g.link(start, 0, copy, 0);
    let every = g.add(Op::EveryStep);
    let spin = g.add(Op::Turn);
    g.link(every, 0, spin, 0);
    g.link(copy, 1, spin, 1);
    let issues = check(&g.behaviour("Out of reach"));
    assert!(
        issues.iter().any(|i| i
            .message
            .contains("Copy from Make a copy only exists after")),
        "{issues:?}"
    );
}
