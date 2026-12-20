//! Reaching other behaviours' methods: Call on (C#'s
//! `other.Get<Enemy>().TakeDamage(3)`) and Send message to (C#'s
//! `other.SendMessage("Hit", 2.5f)`), with what Show as C# writes and the
//! mistakes found before and during play. docs/LOGIC.md, "Calling other things".

use tf_core::glam::{Quat, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{
    Behaviour, Behaviours, Field, Game, LogicNode, MethodDef, Op, Param, PinKind, SCENE, Value,
    check, csharp,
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

/// A Call on box for `class.method(amount: int) -> int`, its pins as
/// link_scene would set them.
fn call_on(g: &mut G, class: &str, method: &str) -> NodeId {
    let mut n = LogicNode::new(Op::CallOn);
    n.name = class.into();
    n.member = method.into();
    n.pins = vec![Param {
        name: "amount".into(),
        kind: PinKind::Int,
    }];
    n.returns = Some(PinKind::Int);
    n.repair();
    g.0.add(n, [0.0, 0.0])
}

/// Enemy: public int health = 10; public float hits;
/// public int TakeDamage(int amount) { health -= amount; return health; }
/// int Secret(int amount) { return amount; }
/// When the message Hit arrives: hits += value.
fn enemy() -> Behaviour {
    let mut g = G::new();
    let m = g.named(Op::Method, "TakeDamage");
    let less = g.add(Op::Subtract);
    g.set(less, 0, Value::Int(0));
    let down = g.named(Op::ChangeVariable, "health");
    let health = g.named(Op::GetVariable, "health");
    let ret = g.named(Op::Return, "TakeDamage");
    let secret = g.named(Op::Method, "Secret");
    let back = g.named(Op::Return, "Secret");
    let hit = g.named(Op::MessageArrives, "Hit");
    let add = g.named(Op::ChangeVariable, "hits");
    let mut b = g.behaviour("Enemy");
    b.methods = vec![
        MethodDef {
            public: true,
            name: "TakeDamage".into(),
            params: vec![Param {
                name: "amount".into(),
                kind: PinKind::Int,
            }],
            returns: Some(PinKind::Int),
        },
        MethodDef {
            public: false,
            name: "Secret".into(),
            params: vec![Param {
                name: "amount".into(),
                kind: PinKind::Int,
            }],
            returns: Some(PinKind::Int),
        },
    ];
    let mut health_field = Field::new("health", PinKind::Int);
    health_field.start = Value::Int(10);
    health_field.public = true;
    let mut hits = Field::new("hits", PinKind::Number);
    hits.public = true;
    b.fields = vec![health_field, hits];
    b.sync_boxes();
    let mut link = |a, ap, c, cp| {
        b.graph
            .connect(OutPin { node: a, pin: ap }, InPin { node: c, pin: cp })
            .unwrap();
    };
    link(m, 0, down, 0);
    link(m, 1, less, 1);
    link(less, 0, down, 1);
    link(down, 0, ret, 0);
    link(health, 0, ret, 1);
    link(secret, 0, back, 0);
    link(secret, 1, back, 1);
    link(hit, 0, add, 0);
    link(hit, 1, add, 1);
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

fn rules_with(b: Behaviour) -> Behaviours {
    let mut rules = scene_rules(b);
    rules.insert("test:enemy".into(), vec![enemy()]);
    tf_logic::link_scene(&mut rules);
    rules
}

#[test]
fn call_on_runs_another_things_method_on_its_own_fields() {
    // int left = Find("Enemy 2").Get<Enemy>().TakeDamage(3);
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let two = g.named(Op::FindByName, "Enemy 2");
    let call = call_on(&mut g, "Enemy", "TakeDamage");
    g.set(call, 2, Value::Int(3));
    g.link(start, 0, call, 0);
    g.link(two, 0, call, 1);
    let keep = g.named(Op::SetVariable, "left");
    g.link(call, 0, keep, 0);
    g.link(call, 1, keep, 1);
    let mut b = g.behaviour("Hitter");
    b.fields = vec![Field::new("left", PinKind::Int)];
    let rules = rules_with(b);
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
    assert!(
        cs.contains("Find(\"Enemy 2\").Get<Enemy>().TakeDamage(3)"),
        "{cs}"
    );
    let enemy_cs = csharp::text(&rules["test:enemy"][0]);
    assert!(
        enemy_cs.contains("public int TakeDamage(int amount)"),
        "{enemy_cs}"
    );

    let mut game = Game::new(world(enemies(3), PlayerKind::FreeCamera), &rules);
    run(&mut game, 3, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    assert_eq!(game.field_value(SCENE, 0, "left"), Some(Value::Int(7)));
    let health = |id| game.field_value_on("test:enemy", 0, id, "health");
    assert_eq!(health(2), Some(Value::Int(7)));
    assert_eq!(health(1), Some(Value::Int(10)));
    assert_eq!(health(3), Some(Value::Int(10)));
}

#[test]
fn send_message_to_reaches_only_that_thing_with_its_value() {
    // Find("Enemy 2").SendMessage("Hit", 2.5f);
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let two = g.named(Op::FindByName, "Enemy 2");
    let send = g.named(Op::SendMessageTo, "Hit");
    g.set(send, 2, Value::Number(2.5));
    g.link(start, 0, send, 0);
    g.link(two, 0, send, 1);
    let rules = rules_with(g.behaviour("Hitter"));
    let cs = csharp::text(&rules[SCENE][0]);
    assert!(
        cs.contains("Find(\"Enemy 2\").SendMessage(\"Hit\", 2.5f);"),
        "{cs}"
    );
    let enemy_cs = csharp::text(&rules["test:enemy"][0]);
    assert!(
        enemy_cs.contains("WhenMessageArrives(string message, float value)"),
        "{enemy_cs}"
    );

    let mut game = Game::new(world(enemies(3), PlayerKind::FreeCamera), &rules);
    run(&mut game, 4, &Actions::default());
    assert!(game.error().is_none(), "{}", error(&game));
    let hits = |id| game.field_value_on("test:enemy", 0, id, "hits");
    assert_eq!(hits(2), Some(Value::Number(2.5)));
    assert_eq!(hits(1), Some(Value::Number(0.0)));
    assert_eq!(hits(3), Some(Value::Number(0.0)));
}

#[test]
fn calling_and_messaging_say_what_is_wrong() {
    let issue = |class: &str, method: &str| {
        let mut g = G::new();
        let start = g.add(Op::PlayStarts);
        let c = call_on(&mut g, class, method);
        g.link(start, 0, c, 0);
        let rules = rules_with(g.behaviour("Caller"));
        let issues = tf_logic::scene_issues(&rules, &rules[SCENE][0]);
        issues
            .first()
            .map(|i| i.message.clone())
            .unwrap_or_default()
    };
    assert!(issue("Enemy", "Secret").contains("Secret is private in Enemy"));
    assert!(issue("Boss", "TakeDamage").contains("no behaviour called Boss"));
    assert!(issue("Enemy", "Heal").contains("Enemy has no method called Heal"));
    assert!(issue("", "").contains("Pick a behaviour"));
    assert!(issue("Enemy", "TakeDamage").is_empty());

    // While playing: a thing without Enemy rules, and nobody.
    for (op, find, want) in [
        (Op::CallOn, "Rock", "Rock has no Enemy rules"),
        (Op::CallOn, "Nothing", "NullReferenceException"),
        (Op::SendMessageTo, "Nothing", "NullReferenceException"),
    ] {
        let mut g = G::new();
        let start = g.add(Op::PlayStarts);
        let who = g.named(Op::FindByName, find);
        let act = if op == Op::CallOn {
            call_on(&mut g, "Enemy", "TakeDamage")
        } else {
            g.named(Op::SendMessageTo, "Hit")
        };
        g.link(start, 0, act, 0);
        g.link(who, 0, act, 1);
        let rules = rules_with(g.behaviour("Hitter"));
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
        assert!(e.contains(want), "{op:?} {find}: {e}");
    }
}
