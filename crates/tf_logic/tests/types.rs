//! C# types, fields, locals and scope in the Logic graph: what runs, what
//! Show as C# writes, and what Things to fix says, side by side, so the
//! graph and C# can't drift apart. docs/LOGIC.md, "Types and variables".

use tf_core::glam::Vec3;
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{
    Behaviour, Behaviours, Field, Game, LogicNode, Op, PinKind, SCENE, Value, check, csharp,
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
    fn local(&mut self, name: &str, ty: PinKind, v: Value) -> NodeId {
        let mut n = LogicNode::new(Op::LocalVariable);
        n.name = name.into();
        n.ty = Some(ty);
        n.values[1] = Some(v);
        self.0.add(n, [0.0, 0.0])
    }
    fn constant(&mut self, op: Op, v: Value) -> NodeId {
        let mut n = LogicNode::new(op);
        n.constant = Some(v);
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

#[test]
fn a_local_variable_lives_inside_its_chain() {
    // int temp = 4; result = (temp * 2);
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let temp = g.local("temp", PinKind::Int, Value::Int(4));
    let get = g.named(Op::GetVariable, "temp");
    let two = g.constant(Op::Int, Value::Int(2));
    let times = g.add(Op::Multiply);
    let set = g.named(Op::SetVariable, "result");
    g.link(start, 0, temp, 0);
    g.link(temp, 0, set, 0);
    g.link(get, 0, times, 0);
    g.link(two, 0, times, 1);
    g.link(times, 0, set, 1);
    let b = g.behaviour(vec![field("result", PinKind::Int)]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "result"), Some(Value::Int(8)));
    let text = csharp::text(&b);
    for want in [
        "public int result = 0;",
        "int temp = 4;",
        "result = (temp * 2);",
    ] {
        assert!(text.contains(want), "missing {want} in\n{text}");
    }
}

#[test]
fn a_local_used_after_its_block_is_a_mistake_as_in_csharp() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let rep = g.add(Op::Repeat);
    let inside = g.local("step", PinKind::Number, Value::Number(1.0));
    let use_inside = g.named(Op::ChangeVariable, "step");
    let use_after = g.named(Op::ChangeVariable, "step");
    g.link(start, 0, rep, 0);
    g.link(rep, 0, inside, 0);
    g.link(inside, 0, use_inside, 0);
    g.link(rep, 1, use_after, 0);
    let b = g.behaviour(vec![]);
    let issues = check(&b);
    assert!(
        issues
            .iter()
            .any(|i| i.node == Some(use_after) && i.message.contains("only exists inside")),
        "{issues:?}"
    );
    assert!(
        !issues.iter().any(|i| i.node == Some(use_inside)),
        "used inside its block is fine: {issues:?}"
    );
}

#[test]
fn repeat_counts_with_i_like_a_for_loop() {
    // for (int i = 0; i < 4; i++) { total += i; }
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let rep = g.add(Op::Repeat);
    g.set(rep, 1, Value::Int(4));
    let add = g.named(Op::ChangeVariable, "total");
    g.link(start, 0, rep, 0);
    g.link(rep, 0, add, 0);
    g.link(rep, 2, add, 1);
    let b = g.behaviour(vec![field("total", PinKind::Int)]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "total"), Some(Value::Int(6)));
    let text = csharp::text(&b);
    assert!(text.contains("total += i;"), "{text}");

    // i after the loop doesn't exist.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let rep = g.add(Op::Repeat);
    let after = g.named(Op::SetVariable, "total");
    g.link(start, 0, rep, 0);
    g.link(rep, 1, after, 0);
    g.link(rep, 2, after, 1);
    let b = g.behaviour(vec![field("total", PinKind::Int)]);
    assert!(
        messages(&b)
            .iter()
            .any(|m| m.contains("i from Repeat only exists"))
    );
}

#[test]
fn division_follows_csharp() {
    let make = |a: Value, b: Value, kind: PinKind| {
        let mut g = G::new();
        let start = g.add(Op::PlayStarts);
        let lit = |v: &Value| match v {
            Value::Int(_) => Op::Int,
            _ => Op::Number,
        };
        let x = g.constant(lit(&a), a.clone());
        let y = g.constant(lit(&b), b.clone());
        let div = g.add(Op::Divide);
        let set = g.named(Op::SetVariable, "answer");
        g.link(start, 0, set, 0);
        g.link(x, 0, div, 0);
        g.link(y, 0, div, 1);
        g.link(div, 0, set, 1);
        g.behaviour(vec![field("answer", kind)])
    };
    // int / int drops the fraction.
    let b = make(Value::Int(7), Value::Int(2), PinKind::Int);
    assert_eq!(
        play(&b, 1).field_value(SCENE, 0, "answer"),
        Some(Value::Int(3))
    );
    assert!(csharp::text(&b).contains("answer = (7 / 2);"));
    // int / float is a float.
    let b = make(Value::Int(7), Value::Number(2.0), PinKind::Number);
    assert_eq!(
        play(&b, 1).field_value(SCENE, 0, "answer"),
        Some(Value::Number(3.5))
    );
    // A float divided by 0 is Infinity.
    let b = make(Value::Number(1.0), Value::Number(0.0), PinKind::Number);
    assert_eq!(
        play(&b, 1).field_value(SCENE, 0, "answer"),
        Some(Value::Number(f32::INFINITY))
    );
    // An int divided by 0 stops play, as C#'s DivideByZeroException does.
    let b = make(Value::Int(1), Value::Int(0), PinKind::Int);
    let game = play(&b, 1);
    let e = game.error().expect("play pauses");
    assert!(e.message.contains("DivideByZeroException"), "{}", e.message);
}

#[test]
fn a_link_csharp_would_refuse_says_which_cast_to_add() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let f = g.constant(Op::Number, Value::Number(2.7));
    let set = g.named(Op::SetVariable, "lives");
    g.link(start, 0, set, 0);
    g.link(f, 0, set, 1);
    let b = g.behaviour(vec![field("lives", PinKind::Int)]);
    let m = messages(&b);
    assert!(
        m.iter()
            .any(|m| m.contains("gives a float") && m.contains("Round down to int")),
        "{m:?}"
    );
    // An int into a float field is fine, as in C#.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let i = g.constant(Op::Int, Value::Int(3));
    let set = g.named(Op::SetVariable, "speed");
    g.link(start, 0, set, 0);
    g.link(i, 0, set, 1);
    let b = g.behaviour(vec![field("speed", PinKind::Number)]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    assert_eq!(
        play(&b, 1).field_value(SCENE, 0, "speed"),
        Some(Value::Number(3.0))
    );
}

#[test]
fn text_joins_and_converts_like_csharp() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let join = g.add(Op::Join);
    g.set(join, 0, Value::Text("Ring ".into()));
    let three = g.constant(Op::Int, Value::Int(3));
    let set = g.named(Op::SetVariable, "label");
    let yes = g.constant(Op::YesNo, Value::YesNo(true));
    let to_text = g.add(Op::ToText);
    let set2 = g.named(Op::SetVariable, "flag");
    g.link(start, 0, set, 0);
    g.link(three, 0, join, 1);
    g.link(join, 0, set, 1);
    g.link(set, 0, set2, 0);
    g.link(yes, 0, to_text, 0);
    g.link(to_text, 0, set2, 1);
    let b = g.behaviour(vec![
        field("label", PinKind::Text),
        field("flag", PinKind::Text),
    ]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(
        game.field_value(SCENE, 0, "label"),
        Some(Value::Text("Ring 3".into()))
    );
    assert_eq!(
        game.field_value(SCENE, 0, "flag"),
        Some(Value::Text("True".into()))
    );
    let text = csharp::text(&b);
    assert!(text.contains("label = (\"Ring \" + 3);"), "{text}");
    assert!(text.contains("flag = true.ToString();"), "{text}");
}

#[test]
fn a_constant_cant_be_changed() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let set = g.named(Op::CountUp, "Reach");
    g.link(start, 0, set, 0);
    let mut reach = Field::new("Reach", PinKind::Number);
    reach.constant = true;
    reach.start = Value::Number(3.0);
    let b = g.behaviour(vec![reach]);
    assert!(messages(&b).iter().any(|m| m.contains("is a constant")));
    assert!(csharp::text(&b).contains("private const float Reach = 3f;"));
}

#[test]
fn an_old_scene_carries_over() {
    // A v0.8.0 behaviour: named variables, no fields, no types.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let add = g.named(Op::ChangeVariable, "high score");
    g.set(add, 1, Value::Number(5.0));
    let rep = g.add(Op::Repeat);
    g.set(rep, 1, Value::Number(2.0));
    g.link(start, 0, rep, 0);
    g.link(rep, 0, add, 0);
    let b = g.behaviour(vec![]);
    let mut json: serde_json::Value = serde_json::to_value(&b).unwrap();
    json.as_object_mut().unwrap().remove("fields");
    for n in json["graph"]["nodes"].as_array_mut().unwrap() {
        n["kind"].as_object_mut().unwrap().remove("ty");
    }
    let mut old: Behaviour = serde_json::from_value(json).unwrap();
    old.repair();
    assert_eq!(old.fields.len(), 1);
    assert_eq!(old.fields[0].name, "highScore");
    assert!(old.fields[0].public);
    assert_eq!(old.fields[0].kind, PinKind::Number);
    assert!(messages(&old).is_empty(), "{:?}", messages(&old));
    let game = play(&old, 1);
    assert_eq!(game.variable(SCENE, 0, "highScore"), Some(10.0));
    // A HUD bound to the old name still finds it.
    assert_eq!(game.ui_value("high score"), Some(10.0));
    // The Repeat's 2.0 times became the int 2.
    let rep_node = old.graph.node(rep).unwrap();
    assert_eq!(rep_node.kind.values[1], Some(Value::Int(2)));
}

#[test]
fn every_box_says_what_it_does_where_to_use_it_and_its_csharp() {
    for op in Op::ALL {
        let w = op.word();
        assert!(!w.title.is_empty(), "{op:?}");
        assert!(!w.help.is_empty(), "{op:?} help");
        assert!(op.use_when().len() > 10, "{op:?} use_when");
        let ex = csharp::example(op);
        assert!(!ex.is_empty(), "{op:?} has no C# example");
        assert!(!ex.contains("default /*"), "{op:?}: {ex}");
    }
    assert_eq!(csharp::example(Op::LocalVariable), "float temp = 0f;");
    assert_eq!(csharp::example(Op::ChangeVariable), "score += 1f;");
    assert_eq!(csharp::example(Op::CountUp), "score++;");
    assert_eq!(csharp::example(Op::Remainder), "(0f % 0f)");
}

/// Things to fix is where a beginner decides whether they broke it, so its
/// messages keep the C# word and add what it means and what to press.
#[test]
fn things_to_fix_say_it_in_plain_words() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let f = g.constant(Op::Number, Value::Number(2.7));
    let set = g.named(Op::SetVariable, "lives");
    g.link(start, 0, set, 0);
    g.link(f, 0, set, 1);
    // A box nothing starts.
    g.named(Op::SetVariable, "lives");
    let b = g.behaviour(vec![field("lives", PinKind::Int)]);
    let m = messages(&b).join("\n");
    assert!(m.contains("gives a float (a number) but"), "{m}");
    assert!(m.contains("wants an int (a whole number)"), "{m}");
    assert!(m.contains("Nothing tells Set variable when to run"), "{m}");
    for jargon in ["cast", "flow pin", "value pin"] {
        assert!(!m.contains(jargon), "{jargon}: {m}");
    }
}
