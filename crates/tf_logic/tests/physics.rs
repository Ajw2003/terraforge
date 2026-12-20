//! The Physics boxes: Unity's Rigidbody (velocity, spin, forces, gravity,
//! mass) and Physics (Raycast, OverlapSphere), with what Show as C# writes
//! and the mistakes found while playing. docs/LOGIC.md, "Physics".

use tf_core::glam::{Quat, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{
    Behaviour, Behaviours, Field, Game, LogicNode, Op, PinKind, SCENE, ThingRef, Value, check,
    csharp,
};
use tf_physics::{Moves, resolve};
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

/// A 2 kg ball pushed by physics at 1 (floating 10 m up), and a wall that
/// stays still at 2, from (40, 0, 30) to (41, 1, 31).
fn things() -> Vec<SceneThing> {
    let ball = Settings {
        moves: Moves::PushedByPhysics,
        weight_kg: 2.0,
        ..Settings::default()
    };
    let mut b = thing(1, "test:ball", ball, Vec3::new(20.0, 10.0, 20.0), 1.0);
    b.name = "Ball".into();
    let mut w = thing(
        2,
        "test:wall",
        Settings::default(),
        Vec3::new(40.5, 0.0, 30.5),
        1.0,
    );
    w.name = "Wall".into();
    vec![b, w]
}

fn game(b: Behaviour) -> Game {
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    Game::new(
        world(things(), PlayerKind::FreeCamera),
        &Behaviours::from([(SCENE.to_string(), vec![b])]),
    )
}

fn run(g: &mut Game, steps: usize) {
    for _ in 0..steps {
        g.frame(1.0 / 60.0, &Actions::default(), &[]);
    }
}

fn error(game: &Game) -> String {
    game.error().map(|e| e.message.clone()).unwrap_or_default()
}

fn pos(v: [f32; 3]) -> Value {
    Value::Position(v)
}

#[test]
fn velocity_forces_and_gravity_move_a_thing_physics_pushes() {
    // ball.Rigidbody.useGravity = false; ball.Rigidbody.AddForce((3, 0, 0), ForceMode.VelocityChange);
    // ball.Rigidbody.AddForce((0, 0, 4), ForceMode.Impulse); spin = (0, 2, 0); then read them back.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let ball = g.named(Op::FindByName, "Ball");
    let off = g.add(Op::UseGravity);
    g.set(off, 2, Value::YesNo(false));
    let push = g.named(Op::AddForce, "VelocityChange");
    g.set(push, 2, pos([3.0, 0.0, 0.0]));
    let hit = g.named(Op::AddForce, "Impulse");
    g.set(hit, 2, pos([0.0, 0.0, 4.0]));
    let spin = g.add(Op::SetSpin);
    g.set(spin, 2, pos([0.0, 2.0, 0.0]));
    let mut last = start;
    for b in [off, push, hit, spin] {
        g.link(last, 0, b, 0);
        g.link(ball, 0, b, 1);
        last = b;
    }
    let every = g.add(Op::EveryStep);
    let mut last = every;
    for (field, op) in [("v", Op::VelocityOf), ("s", Op::SpinOf), ("m", Op::MassOf)] {
        let read = g.add(op);
        g.link(ball, 0, read, 0);
        let keep = g.named(Op::SetVariable, field);
        g.link(last, 0, keep, 0);
        g.link(read, 0, keep, 1);
        last = keep;
    }
    let mut b = g.behaviour("Pusher");
    b.fields = vec![
        Field::new("v", PinKind::Position),
        Field::new("s", PinKind::Position),
        Field::new("m", PinKind::Number),
    ];
    let cs = csharp::text(&b);
    for want in [
        "Find(\"Ball\").Rigidbody.useGravity = false;",
        "Find(\"Ball\").Rigidbody.AddForce(new Position(3f, 0f, 0f), ForceMode.VelocityChange);",
        "Find(\"Ball\").Rigidbody.AddForce(new Position(0f, 0f, 4f), ForceMode.Impulse);",
        "Find(\"Ball\").Rigidbody.angularVelocity = new Position(0f, 2f, 0f);",
        "v = Find(\"Ball\").Rigidbody.linearVelocity;",
        "m = Find(\"Ball\").Rigidbody.mass;",
    ] {
        assert!(cs.contains(want), "missing {want} in\n{cs}");
    }
    let mut game = game(b);
    run(&mut game, 30);
    assert!(game.error().is_none(), "{}", error(&game));
    let Some(Value::Position(v)) = game.field_value(SCENE, 0, "v") else {
        panic!("no velocity");
    };
    // 3 m/s across, 4 kg m/s on 2 kg is 2 m/s along, and no fall.
    assert!(
        (v[0] - 3.0).abs() < 0.05 && (v[2] - 2.0).abs() < 0.05,
        "{v:?}"
    );
    // Play starts after one settling step of physics, so the ball kept that
    // step's fall (9.81 / 60) and no more: 30 steps of gravity would be 4.9.
    assert!(v[1] > -0.2, "gravity is off: {v:?}");
    let Some(Value::Position(s)) = game.field_value(SCENE, 0, "s") else {
        panic!("no spin");
    };
    assert!(s[1] > 1.5, "{s:?}");
    assert_eq!(game.field_value(SCENE, 0, "m"), Some(Value::Number(2.0)));
    let p = game.world.pose(1).unwrap().position;
    assert!(p.x > 21.0 && p.z > 20.5 && (p.y - 10.0).abs() < 0.2, "{p}");
}

#[test]
fn a_ray_finds_the_first_thing_and_things_near_finds_them_all() {
    // bool rayHit = Physics.Raycast((40.5, 5, 30.5), (0, -1, 0), out RaycastHit rayInfo, 10f);
    // what = rayInfo.thing; at = rayInfo.point; up = rayInfo.normal; far = rayInfo.distance;
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let ray = g.add(Op::CastRay);
    g.set(ray, 1, pos([40.5, 5.0, 30.5]));
    g.set(ray, 2, pos([0.0, -1.0, 0.0]));
    g.set(ray, 3, Value::Number(10.0));
    g.link(every, 0, ray, 0);
    let mut last = ray;
    for (field, pin) in [("hit", 1), ("what", 2), ("at", 3), ("up", 4), ("far", 5)] {
        let keep = g.named(Op::SetVariable, field);
        g.link(last, 0, keep, 0);
        g.link(ray, pin, keep, 1);
        last = keep;
    }
    // A ray from inside the ball passes out of it; one too short hits nothing.
    let inside = g.add(Op::CastRay);
    g.set(inside, 1, pos([20.0, 10.0, 20.0]));
    g.set(inside, 2, pos([1.0, 0.0, 0.0]));
    g.set(inside, 3, Value::Number(5.0));
    g.link(last, 0, inside, 0);
    let keep = g.named(Op::SetVariable, "fromInside");
    g.link(inside, 0, keep, 0);
    g.link(inside, 1, keep, 1);
    let near = g.add(Op::ThingsNear);
    g.set(near, 0, pos([30.0, 5.0, 25.0]));
    g.set(near, 1, Value::Number(15.0));
    let all = g.named(Op::SetVariable, "near");
    g.link(keep, 0, all, 0);
    g.link(near, 0, all, 1);
    let mut b = g.behaviour("Looker");
    b.fields = vec![
        Field::new("hit", PinKind::YesNo),
        Field::new("what", PinKind::Thing),
        Field::new("at", PinKind::Position),
        Field::new("up", PinKind::Position),
        Field::new("far", PinKind::Number),
        Field::new("fromInside", PinKind::YesNo),
        Field::new("near", PinKind::List(tf_logic::Elem::Thing)),
    ];
    let cs = csharp::text(&b);
    for want in [
        "bool rayHit = Physics.Raycast(new Position(40.5f, 5f, 30.5f), new Position(0f, -1f, 0f), out RaycastHit rayInfo, 10f);",
        "what = rayInfo.thing;",
        "far = rayInfo.distance;",
        "bool ray2Hit = Physics.Raycast(",
        "near = Physics.OverlapSphere(new Position(30f, 5f, 25f), 15f);",
    ] {
        assert!(cs.contains(want), "missing {want} in\n{cs}");
    }
    let mut game = game(b);
    run(&mut game, 3);
    assert!(game.error().is_none(), "{}", error(&game));
    let get = |f: &str| game.field_value(SCENE, 0, f).unwrap();
    assert_eq!(get("hit"), Value::YesNo(true));
    assert_eq!(get("what"), Value::Thing(ThingRef::Id(2)));
    let Value::Position(at) = get("at") else {
        panic!()
    };
    assert!((at[1] - 1.0).abs() < 0.01, "the wall's top: {at:?}");
    assert_eq!(get("up"), Value::Position([0.0, 1.0, 0.0]));
    let Value::Number(far) = get("far") else {
        panic!()
    };
    assert!((far - 4.0).abs() < 0.01, "{far}");
    assert_eq!(get("fromInside"), Value::YesNo(false));
    let Value::List(near) = get("near") else {
        panic!()
    };
    // The ball (12.2 m away) and the wall (12.7 m), nearest first.
    assert_eq!(near.len(), 2);
    assert_eq!(near.get(0), Some(Value::Thing(ThingRef::Id(1))));
    assert_eq!(near.get(1), Some(Value::Thing(ThingRef::Id(2))));
}

#[test]
fn physics_boxes_say_what_is_wrong() {
    for (op, find, want) in [
        (
            Op::SetVelocity,
            "Wall",
            "only things set to Pushed by physics",
        ),
        (Op::AddForce, "Nothing", "NullReferenceException"),
        (Op::UseGravity, "Wall", "Change its Moves"),
    ] {
        let mut g = G::new();
        let start = g.add(Op::PlayStarts);
        let who = g.named(Op::FindByName, find);
        let b = g.add(op);
        g.link(start, 0, b, 0);
        g.link(who, 0, b, 1);
        let mut game = game(g.behaviour("Mover"));
        run(&mut game, 2);
        let e = error(&game);
        assert!(e.contains(want), "{op:?} on {find}: {e}");
    }
    let mut g = G::new();
    g.named(Op::AddForce, "Shove");
    let b = g.behaviour("Mover");
    assert!(
        check(&b)
            .iter()
            .any(|i| i.message.contains("no force mode called Shove")),
        "{:?}",
        check(&b)
    );
}

#[test]
fn what_a_ray_found_only_exists_after_it() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let ray = g.add(Op::CastRay);
    let keep = g.named(Op::SetVariable, "hit");
    // Linked before the Ray runs: the value isn't there yet, as C#'s out isn't.
    g.link(start, 0, keep, 0);
    g.link(ray, 1, keep, 1);
    let mut b = g.behaviour("Looker");
    b.fields = vec![Field::new("hit", PinKind::YesNo)];
    assert!(
        check(&b)
            .iter()
            .any(|i| i.message.contains("only exists after that Ray box")),
        "{:?}",
        check(&b)
    );
}
