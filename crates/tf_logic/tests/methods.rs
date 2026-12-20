//! Your own methods, enums and structs, and Switch: what runs, what Show as
//! C# writes and what Things to fix says, side by side. docs/LOGIC.md,
//! "Your own methods, enums and structs".

use tf_core::glam::Vec3;
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{
    Behaviour, Behaviours, EnumDef, Field, Game, LogicNode, MethodDef, Op, Param, PinKind, SCENE,
    StructDef, Value, check, csharp,
};
use tf_play::{Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings};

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
    fn behaviour(self, fields: Vec<Field>) -> Behaviour {
        Behaviour {
            name: "Rules".into(),
            graph: self.0,
            fields,
            ..Default::default()
        }
    }
}

fn field(name: &str, kind: PinKind) -> Field {
    let mut f = Field::new(name, kind);
    f.public = true;
    f
}

fn play(b: &Behaviour, steps: usize) -> Game {
    let world = PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(33, 33, 1.0, 0.0),
            things: vec![],
            start: Vec3::new(16.0, 1.7, 16.0),
            yaw: 0.0,
            pitch: 0.0,
            character: None,
        },
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    );
    let mut game = Game::new(
        world,
        &Behaviours::from([(SCENE.to_string(), vec![b.clone()])]),
    );
    for _ in 0..steps {
        game.frame(1.0 / 60.0, &Actions::default(), &[]);
    }
    game
}

fn messages(b: &Behaviour) -> Vec<String> {
    check(b).into_iter().map(|i| i.message).collect()
}

fn has(text: &str, wants: &[&str]) {
    for want in wants {
        assert!(text.contains(want), "missing {want} in\n{text}");
    }
}

fn error(game: &Game) -> String {
    game.error().map(|e| e.message.clone()).unwrap_or_default()
}

fn param(name: &str, kind: PinKind) -> Param {
    Param {
        name: name.into(),
        kind,
    }
}

fn int(g: &mut G, n: i32) -> NodeId {
    let id = g.add(Op::Int);
    g.0.node_mut(id).unwrap().kind.constant = Some(Value::Int(n));
    id
}

/// A behaviour with its boxes in step with its methods, enums and structs.
fn ready(g: G, fields: Vec<Field>, f: impl FnOnce(&mut Behaviour)) -> Behaviour {
    let mut b = g.behaviour(fields);
    f(&mut b);
    b.sync_boxes();
    b
}

#[test]
fn a_method_takes_parameters_and_gives_back_a_value() {
    // int Bonus(int score, int times) { return (score * times); }
    // void WhenPlayStarts() { int bonusResult = Bonus(10, 3); total = bonusResult; }
    let mut g = G::new();
    let m = g.named(Op::Method, "Bonus");
    let times = g.add(Op::Multiply);
    let ret = g.named(Op::Return, "Bonus");
    let start = g.add(Op::PlayStarts);
    let call = g.named(Op::Call, "Bonus");
    let set = g.named(Op::SetVariable, "total");
    let b = {
        let mut b = ready(g, vec![field("total", PinKind::Int)], |b| {
            b.methods.push(MethodDef {
                public: false,
                name: "Bonus".into(),
                params: vec![param("score", PinKind::Int), param("times", PinKind::Int)],
                returns: Some(PinKind::Int),
            });
        });
        let link = |b: &mut Behaviour, a, ap, c, cp| {
            b.graph
                .connect(OutPin { node: a, pin: ap }, InPin { node: c, pin: cp })
                .unwrap();
        };
        link(&mut b, m, 0, ret, 0);
        link(&mut b, m, 1, times, 0);
        link(&mut b, m, 2, times, 1);
        link(&mut b, times, 0, ret, 1);
        link(&mut b, start, 0, call, 0);
        link(&mut b, call, 0, set, 0);
        link(&mut b, call, 1, set, 1);
        b.graph.node_mut(call).unwrap().kind.values[1] = Some(Value::Int(10));
        b.graph.node_mut(call).unwrap().kind.values[2] = Some(Value::Int(3));
        b
    };
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "total"), Some(Value::Int(30)));
    has(
        &csharp::text(&b),
        &[
            "int Bonus(int score, int times)",
            "return (score * times);",
            "int bonusResult = Bonus(10, 3);",
            "total = bonusResult;",
        ],
    );
}

/// int Fact(int n) { if ((n <= 1)) { return 1; } else { int factResult = Fact((n - 1)); return (n * factResult); } }
fn factorial(start_at: i32) -> Behaviour {
    let mut g = G::new();
    let m = g.named(Op::Method, "Fact");
    let iff = g.add(Op::If);
    let at_most = g.add(Op::AtMost);
    let one = int(&mut g, 1);
    let ret1 = g.named(Op::Return, "Fact");
    let call = g.named(Op::Call, "Fact");
    let minus = g.add(Op::Subtract);
    let times = g.add(Op::Multiply);
    let ret2 = g.named(Op::Return, "Fact");
    let start = g.add(Op::PlayStarts);
    let first = g.named(Op::Call, "Fact");
    let set = g.named(Op::SetVariable, "total");
    let mut b = ready(g, vec![field("total", PinKind::Int)], |b| {
        b.methods.push(MethodDef {
            public: false,
            name: "Fact".into(),
            params: vec![param("n", PinKind::Int)],
            returns: Some(PinKind::Int),
        });
    });
    let mut link = |a, ap, c, cp| {
        b.graph
            .connect(OutPin { node: a, pin: ap }, InPin { node: c, pin: cp })
            .unwrap();
    };
    link(m, 0, iff, 0);
    link(m, 1, at_most, 0);
    link(one, 0, at_most, 1);
    link(at_most, 0, iff, 1);
    link(iff, 0, ret1, 0);
    link(one, 0, ret1, 1);
    link(iff, 1, call, 0);
    link(m, 1, minus, 0);
    link(one, 0, minus, 1);
    link(minus, 0, call, 1);
    link(call, 0, ret2, 0);
    link(m, 1, times, 0);
    link(call, 1, times, 1);
    link(times, 0, ret2, 1);
    link(start, 0, first, 0);
    link(first, 0, set, 0);
    link(first, 1, set, 1);
    b.graph.node_mut(first).unwrap().kind.values[1] = Some(Value::Int(start_at));
    b
}

#[test]
fn a_method_can_call_itself_with_its_own_values() {
    let b = factorial(5);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert!(game.error().is_none(), "{}", error(&game));
    assert_eq!(game.field_value(SCENE, 0, "total"), Some(Value::Int(120)));
    has(
        &csharp::text(&b),
        &[
            "int Fact(int n)",
            "if ((n <= 1))",
            "return 1;",
            "int factResult = Fact((n - 1));",
            "return (n * factResult);",
        ],
    );
}

#[test]
fn calls_too_deep_stop_play_as_csharp_runs_out_of_stack() {
    let b = factorial(100_000);
    let game = play(&b, 1);
    assert!(
        error(&game).contains("StackOverflowException"),
        "{}",
        error(&game)
    );
}

#[test]
fn a_method_that_gives_back_a_value_must_return_on_every_path() {
    let mut g = G::new();
    let m = g.named(Op::Method, "Half");
    let iff = g.add(Op::If);
    let ret = g.named(Op::Return, "Half");
    let mut b = ready(g, vec![], |b| {
        b.methods.push(MethodDef {
            public: false,
            name: "Half".into(),
            params: vec![],
            returns: Some(PinKind::Number),
        });
    });
    b.graph
        .connect(OutPin { node: m, pin: 0 }, InPin { node: iff, pin: 0 })
        .unwrap();
    b.graph
        .connect(OutPin { node: iff, pin: 0 }, InPin { node: ret, pin: 0 })
        .unwrap();
    assert!(
        messages(&b).iter().any(|m| m.contains("on every path")),
        "{:?}",
        messages(&b)
    );
}

#[test]
fn a_method_cant_take_a_name_every_behaviour_has() {
    let b = ready(G::new(), vec![], |b| {
        b.methods.push(MethodDef {
            public: false,
            name: "ShowText".into(),
            ..Default::default()
        });
    });
    assert!(
        messages(&b).iter().any(|m| m.contains("ShowText")),
        "{:?}",
        messages(&b)
    );
}

fn weapons(b: &mut Behaviour) {
    b.enums.push(EnumDef {
        name: "Weapon".into(),
        values: vec!["Sword".into(), "Bow".into(), "Wand".into()],
    });
}

#[test]
fn switch_on_an_enum_takes_the_matching_case() {
    // switch (weapon) { case Weapon.Sword: damage = 1; break; case Weapon.Bow: damage = 2; break; ... }
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let get = g.named(Op::GetVariable, "weapon");
    let sw = g.add(Op::Switch);
    let sets: Vec<NodeId> = (0..4).map(|_| g.named(Op::SetVariable, "damage")).collect();
    let mut weapon = Field::new("weapon", PinKind::Enum(0));
    weapon.public = true;
    weapon.start = Value::Enum {
        ty: 0,
        index: 1,
        label: Default::default(),
    };
    let mut b = ready(g, vec![weapon, field("damage", PinKind::Int)], weapons);
    b.graph
        .connect(
            OutPin {
                node: start,
                pin: 0,
            },
            InPin { node: sw, pin: 0 },
        )
        .unwrap();
    b.graph
        .connect(OutPin { node: get, pin: 0 }, InPin { node: sw, pin: 1 })
        .unwrap();
    b.sync_boxes();
    for (i, s) in sets.iter().enumerate() {
        b.graph
            .connect(OutPin { node: sw, pin: i }, InPin { node: *s, pin: 0 })
            .unwrap();
        b.graph.node_mut(*s).unwrap().kind.values[1] = Some(Value::Int(i as i32 + 1));
    }
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "damage"), Some(Value::Int(2)));
    assert_eq!(
        game.field_value(SCENE, 0, "weapon").map(|v| v.text()),
        Some("Bow".into())
    );
    has(
        &csharp::text(&b),
        &[
            "public enum Weapon { Sword, Bow, Wand }",
            "public Weapon weapon = Weapon.Bow;",
            "switch (weapon)",
            "case Weapon.Bow:",
            "damage = 2;",
            "default:",
            "break;",
        ],
    );
}

#[test]
fn switch_on_an_int_falls_to_default() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let sw = g.add(Op::Switch);
    g.set(sw, 1, Value::Int(7));
    let one = g.named(Op::SetVariable, "result");
    let other = g.named(Op::SetVariable, "result");
    g.set(one, 1, Value::Int(1));
    g.set(other, 1, Value::Int(99));
    g.link(start, 0, sw, 0);
    g.link(sw, 0, one, 0);
    g.link(sw, 2, other, 0);
    let b = ready(g, vec![field("result", PinKind::Int)], |_| {});
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "result"), Some(Value::Int(99)));
    has(
        &csharp::text(&b),
        &["switch (7)", "case 1:", "case 2:", "default:"],
    );
}

#[test]
fn break_inside_a_switch_is_a_mistake_as_in_csharp() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let rep = g.add(Op::Repeat);
    let sw = g.add(Op::Switch);
    let brk = g.add(Op::Break);
    g.link(start, 0, rep, 0);
    g.link(rep, 0, sw, 0);
    g.link(sw, 0, brk, 0);
    let b = ready(g, vec![], |_| {});
    assert!(
        messages(&b).iter().any(|m| m.contains("leave the Switch")),
        "{:?}",
        messages(&b)
    );
}

fn enemies(b: &mut Behaviour) {
    b.structs.push(StructDef {
        name: "Enemy".into(),
        fields: vec![param("name", PinKind::Text), param("health", PinKind::Int)],
    });
}

#[test]
fn a_struct_is_made_read_and_set_field_by_field() {
    // boss = new Enemy { name = "Ogre", health = 50 };
    // boss.health = (boss.health - 10);  left = boss.health;
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let set_boss = g.named(Op::SetVariable, "boss");
    let make = g.add(Op::NewStruct);
    let hit = g.named(Op::SetStructField, "boss");
    let get = g.named(Op::GetVariable, "boss");
    let parts = g.add(Op::StructFields);
    let minus = g.add(Op::Subtract);
    let ten = int(&mut g, 10);
    let set_left = g.named(Op::SetVariable, "left");
    let get2 = g.named(Op::GetVariable, "boss");
    let parts2 = g.add(Op::StructFields);
    let fields = vec![
        Field::new("boss", PinKind::Struct(0)),
        field("left", PinKind::Int),
    ];
    let mut b = ready(g, fields, enemies);
    let link = |b: &mut Behaviour, a, ap, c, cp| {
        b.graph
            .connect(OutPin { node: a, pin: ap }, InPin { node: c, pin: cp })
            .unwrap();
    };
    link(&mut b, get, 0, parts, 0);
    link(&mut b, get2, 0, parts2, 0);
    b.sync_boxes();
    b.graph.node_mut(hit).unwrap().kind.member = "health".into();
    b.sync_boxes();
    b.graph.node_mut(make).unwrap().kind.values[0] = Some(Value::Text("Ogre".into()));
    b.graph.node_mut(make).unwrap().kind.values[1] = Some(Value::Int(50));
    link(&mut b, start, 0, set_boss, 0);
    link(&mut b, make, 0, set_boss, 1);
    link(&mut b, set_boss, 0, hit, 0);
    link(&mut b, parts, 1, minus, 0);
    link(&mut b, ten, 0, minus, 1);
    link(&mut b, minus, 0, hit, 1);
    link(&mut b, hit, 0, set_left, 0);
    link(&mut b, parts2, 1, set_left, 1);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert!(game.error().is_none(), "{}", error(&game));
    assert_eq!(game.field_value(SCENE, 0, "left"), Some(Value::Int(40)));
    has(
        &csharp::text(&b),
        &[
            "public struct Enemy",
            "public string name;",
            "public int health;",
            r#"private Enemy boss = new Enemy { name = "", health = 0 };"#,
            r#"boss = new Enemy { name = "Ogre", health = 50 };"#,
            "boss.health = (boss.health - 10);",
            "left = boss.health;",
        ],
    );
}

#[test]
fn a_struct_is_copied_when_set_and_its_text_is_its_type() {
    // Enemy copy = boss; copy.health = 1;  boss keeps its own health.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let get = g.named(Op::GetVariable, "boss");
    let mut local = LogicNode::new(Op::LocalVariable);
    local.name = "copy".into();
    local.ty = Some(PinKind::Struct(0));
    let copy = g.0.add(local, [0.0, 0.0]);
    let hit = g.named(Op::SetStructField, "copy");
    let log = g.add(Op::DebugLog);
    let get2 = g.named(Op::GetVariable, "boss");
    let mut boss = Field::new("boss", PinKind::Struct(0));
    boss.start = Value::Struct {
        ty: 0,
        fields: vec![Value::Text("Ogre".into()), Value::Int(50)],
        label: Default::default(),
    };
    let mut b = ready(g, vec![boss], enemies);
    let link = |b: &mut Behaviour, a, ap, c, cp| {
        b.graph
            .connect(OutPin { node: a, pin: ap }, InPin { node: c, pin: cp })
            .unwrap();
    };
    link(&mut b, start, 0, copy, 0);
    link(&mut b, get, 0, copy, 1);
    link(&mut b, copy, 0, hit, 0);
    link(&mut b, hit, 0, log, 0);
    link(&mut b, get2, 0, log, 1);
    b.graph.node_mut(hit).unwrap().kind.member = "health".into();
    b.sync_boxes();
    b.graph.node_mut(hit).unwrap().kind.values[1] = Some(Value::Int(1));
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let mut game = play(&b, 1);
    assert!(game.error().is_none(), "{}", error(&game));
    let Some(Value::Struct { fields, .. }) = game.field_value(SCENE, 0, "boss") else {
        panic!("boss is a struct");
    };
    assert_eq!(fields[1], Value::Int(50));
    assert_eq!(game.take_printed(), vec!["Rules+Enemy".to_string()]);
    has(
        &csharp::text(&b),
        &["Enemy copy = boss;", "copy.health = 1;"],
    );
}

#[test]
fn a_struct_holding_itself_is_a_mistake_as_in_csharp() {
    let b = ready(G::new(), vec![], |b| {
        b.structs.push(StructDef {
            name: "Node".into(),
            fields: vec![param("next", PinKind::Struct(0))],
        });
    });
    assert!(
        messages(&b).iter().any(|m| m.contains("CS0523")),
        "{:?}",
        messages(&b)
    );
}

#[test]
fn a_behaviour_saved_with_methods_enums_and_structs_comes_back() {
    let mut b = factorial(3);
    weapons(&mut b);
    enemies(&mut b);
    let json = serde_json::to_string(&b).unwrap();
    let mut back: Behaviour = serde_json::from_str(&json).unwrap();
    back.repair();
    assert_eq!(back.methods, b.methods);
    assert_eq!(back.enums, b.enums);
    assert_eq!(back.structs, b.structs);
    let game = play(&back, 1);
    assert_eq!(game.field_value(SCENE, 0, "total"), Some(Value::Int(6)));
}

#[test]
fn taking_out_an_unused_enum_keeps_the_types_after_it() {
    let mut b = ready(G::new(), vec![], |b| {
        b.enums.push(EnumDef {
            name: "Unused".into(),
            values: vec!["A".into()],
        });
        weapons(b);
    });
    let mut weapon = Field::new("weapon", PinKind::Enum(1));
    weapon.start = Value::Enum {
        ty: 1,
        index: 2,
        label: Default::default(),
    };
    b.fields.push(weapon);
    assert_eq!(b.uses_of(PinKind::Enum(1)), 1);
    assert!(!b.remove_type(PinKind::Enum(1)), "Weapon is still used");
    assert!(b.remove_type(PinKind::Enum(0)));
    assert_eq!(b.fields[0].kind, PinKind::Enum(0));
    assert_eq!(b.type_name(b.fields[0].kind), "Weapon");
    assert_eq!(b.fields[0].start.text(), "Wand");
}
