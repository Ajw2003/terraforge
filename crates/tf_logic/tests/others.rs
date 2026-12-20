//! Reaching other behaviours: Field of and Set field of (C#'s
//! `other.Get<Enemy>().health`) and shared (static) fields, with what Show
//! as C# writes and the mistakes found before and during play.
//! docs/LOGIC.md, "Other things' fields".

use tf_core::glam::{Quat, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{
    Behaviour, Behaviours, Field, Game, LogicNode, Op, PinKind, SCENE, Value, check, csharp,
};
use tf_physics::resolve;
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

fn error(game: &Game) -> String {
    game.error().map(|e| e.message.clone()).unwrap_or_default()
}

fn still() -> Settings {
    Settings {
        solid: false,
        ..Settings::default()
    }
}

/// A Field of or Set field of box on `class.field`.
fn reach(g: &mut G, op: Op, class: &str, field: &str) -> NodeId {
    let mut n = LogicNode::new(op);
    n.name = class.into();
    n.member = field.into();
    g.0.add(n, [0.0, 0.0])
}

/// Enemy: public int health = 10; public static int alive = 0;
/// When play starts: alive += 1.
fn enemy() -> Behaviour {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let up = g.named(Op::ChangeVariable, "alive");
    g.set(up, 1, Value::Int(1));
    g.link(start, 0, up, 0);
    let mut b = g.behaviour("Enemy");
    let mut health = Field::new("health", PinKind::Int);
    health.start = Value::Int(10);
    health.public = true;
    let mut alive = Field::new("alive", PinKind::Int);
    alive.public = true;
    alive.shared = true;
    let mut secret = Field::new("secret", PinKind::Int);
    secret.public = false;
    let mut most = Field::new("MostHealth", PinKind::Int);
    most.start = Value::Int(20);
    most.public = true;
    most.constant = true;
    b.fields = vec![health, alive, secret, most];
    b
}

fn enemies(n: u64) -> Vec<SceneThing> {
    (1..=n)
        .map(|i| {
            named(
                i,
                &format!("Enemy {i}"),
                "test:enemy",
                still(),
                Vec3::new(20.0 + i as f32 * 2.0, 0.0, 20.0),
            )
        })
        .collect()
}

#[test]
fn field_of_reads_and_set_field_of_changes_one_things_field() {
    // Find("Enemy 2").Get<Enemy>().health = Find("Enemy 2").Get<Enemy>().health - 3;
    // seen = Find("Enemy 2").Get<Enemy>().health; count = Enemy.alive; most = Enemy.MostHealth;
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let wait = g.add(Op::Wait);
    g.set(wait, 1, Value::Number(0.1));
    g.link(start, 0, wait, 0);
    let two = g.named(Op::FindByName, "Enemy 2");
    let read = reach(&mut g, Op::FieldOf, "Enemy", "health");
    g.link(two, 0, read, 0);
    let less = g.add(Op::Subtract);
    g.set(less, 1, Value::Int(3));
    g.link(read, 0, less, 0);
    let set = reach(&mut g, Op::SetFieldOf, "Enemy", "health");
    g.link(wait, 0, set, 0);
    g.link(two, 0, set, 1);
    g.link(less, 0, set, 2);
    let mut last = set;
    for (field, from) in [
        ("seen", ("Enemy", "health")),
        ("count", ("Enemy", "alive")),
        ("most", ("Enemy", "MostHealth")),
    ] {
        let r = reach(&mut g, Op::FieldOf, from.0, from.1);
        if from.1 == "health" {
            g.link(two, 0, r, 0);
        }
        let keep = g.named(Op::SetVariable, field);
        g.link(last, 0, keep, 0);
        g.link(r, 0, keep, 1);
        last = keep;
    }
    let mut b = g.behaviour("Hitter");
    b.fields = vec![
        Field::new("seen", PinKind::Int),
        Field::new("count", PinKind::Int),
        Field::new("most", PinKind::Int),
    ];
    let mut rules = scene_rules(b);
    rules.insert("test:enemy".into(), vec![enemy()]);
    tf_logic::link_scene(&mut rules);
    for list in rules.values() {
        for b in list {
            assert!(check(b).is_empty(), "{}: {:?}", b.name, check(b));
            assert!(
                tf_logic::scene_issues(&rules, b).is_empty(),
                "{:?}",
                tf_logic::scene_issues(&rules, b)
            );
        }
    }
    let cs = csharp::text(&rules[SCENE][0]);
    for want in [
        "Find(\"Enemy 2\").Get<Enemy>().health = (Find(\"Enemy 2\").Get<Enemy>().health - 3);",
        "count = Enemy.alive;",
        "most = Enemy.MostHealth;",
    ] {
        assert!(cs.contains(want), "missing {want} in\n{cs}");
    }
    let enemy_cs = csharp::text(&rules["test:enemy"][0]);
    assert!(
        enemy_cs.contains("public static int alive = 0;"),
        "{enemy_cs}"
    );

    let mut game = Game::new(world(enemies(3), PlayerKind::FreeCamera), &rules);
    run(&mut game, 12, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    assert_eq!(game.field_value(SCENE, 0, "seen"), Some(Value::Int(7)));
    // Every enemy counted itself into the one shared field.
    assert_eq!(game.field_value(SCENE, 0, "count"), Some(Value::Int(3)));
    assert_eq!(game.field_value(SCENE, 0, "most"), Some(Value::Int(20)));
    let health = |id| game.field_value_on("test:enemy", 0, id, "health");
    assert_eq!(health(2), Some(Value::Int(7)));
    assert_eq!(health(1), Some(Value::Int(10)));
    assert_eq!(health(3), Some(Value::Int(10)));
    for id in 1..=3 {
        assert_eq!(
            game.field_value_on("test:enemy", 0, id, "alive"),
            Some(Value::Int(3))
        );
    }
}

#[test]
fn a_copy_shares_the_shared_field_and_keeps_its_own_health() {
    // Make a copy of Enemy 1; the copy's When play starts adds 1 to alive.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let one = g.named(Op::FindByName, "Enemy 1");
    let copy = g.add(Op::MakeCopy);
    g.link(start, 0, copy, 0);
    g.link(one, 0, copy, 1);
    let mut rules = scene_rules(g.behaviour("Spawn"));
    rules.insert("test:enemy".into(), vec![enemy()]);
    let mut game = Game::new(world(enemies(2), PlayerKind::FreeCamera), &rules);
    run(&mut game, 3, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    let copy = game.world.things_named("enemy").last().unwrap();
    assert_ne!(copy, 2);
    for id in [1, 2, copy] {
        assert_eq!(
            game.field_value_on("test:enemy", 0, id, "alive"),
            Some(Value::Int(3)),
            "{id}"
        );
    }
}

#[test]
fn reaching_a_field_says_what_is_wrong() {
    let issue = |class: &str, field: &str, op: Op| {
        let mut g = G::new();
        let start = g.add(Op::PlayStarts);
        let r = reach(&mut g, op, class, field);
        if op == Op::SetFieldOf {
            g.link(start, 0, r, 0);
        }
        let mut rules = scene_rules(g.behaviour("Reader"));
        rules.insert("test:enemy".into(), vec![enemy()]);
        tf_logic::link_scene(&mut rules);
        let issues = tf_logic::scene_issues(&rules, &rules[SCENE][0]);
        issues
            .first()
            .map(|i| i.message.clone())
            .unwrap_or_default()
    };
    assert!(issue("Enemy", "secret", Op::FieldOf).contains("secret is private in Enemy"));
    assert!(issue("Boss", "health", Op::FieldOf).contains("no behaviour called Boss"));
    assert!(issue("Enemy", "speed", Op::FieldOf).contains("Enemy has no field called speed"));
    assert!(issue("", "", Op::FieldOf).contains("Pick a behaviour"));
    assert!(issue("Enemy", "MostHealth", Op::SetFieldOf).contains("MostHealth is a constant"));
    assert!(issue("Enemy", "health", Op::FieldOf).is_empty());

    // While playing: a thing without Enemy rules, and nobody.
    for (find, want) in [
        ("Rock", "Rock has no Enemy rules, so it has no health"),
        ("Nothing", "NullReferenceException"),
    ] {
        let mut g = G::new();
        let start = g.add(Op::PlayStarts);
        let who = g.named(Op::FindByName, find);
        let set = reach(&mut g, Op::SetFieldOf, "Enemy", "health");
        g.link(start, 0, set, 0);
        g.link(who, 0, set, 1);
        let mut rules = scene_rules(g.behaviour("Hitter"));
        rules.insert("test:enemy".into(), vec![enemy()]);
        let mut things = enemies(1);
        things.push(named(
            9,
            "Rock",
            "test:rock",
            still(),
            Vec3::new(30.0, 0.0, 30.0),
        ));
        let mut game = Game::new(world(things, PlayerKind::FreeCamera), &rules);
        run(&mut game, 2, &Actions::default());
        let e = error(&game);
        assert!(e.contains(want), "{e}");
    }
}
