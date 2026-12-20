//! Lists, arrays and the loops that go through them: what runs, what Show
//! as C# writes, and what Things to fix says, side by side, so the graph
//! and C# can't drift apart. docs/LOGIC.md, "Lists and arrays".

use tf_core::glam::Vec3;
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{
    Behaviour, Behaviours, Elem, Field, Game, Items, LogicNode, Op, PinKind, SCENE, Value, check,
    csharp,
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

fn ints(v: &[i32]) -> Vec<Value> {
    v.iter().map(|n| Value::Int(*n)).collect()
}

fn has(text: &str, wants: &[&str]) {
    for want in wants {
        assert!(text.contains(want), "missing {want} in\n{text}");
    }
}

fn error(game: &Game) -> String {
    game.error().map(|e| e.message.clone()).unwrap_or_default()
}

#[test]
fn add_count_and_get_item_work_as_list_does() {
    // scores.Add(5); scores.Add(7); total = (scores[1] + scores.Count);
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let add5 = g.add(Op::ListAdd);
    let add7 = g.add(Op::ListAdd);
    let list = g.named(Op::GetVariable, "scores");
    let get = g.add(Op::GetItem);
    let count = g.add(Op::ListCount);
    let plus = g.add(Op::Add);
    let set = g.named(Op::SetVariable, "total");
    g.link(start, 0, add5, 0);
    g.link(add5, 0, add7, 0);
    g.link(add7, 0, set, 0);
    for b in [add5, add7, get, count] {
        g.link(list, 0, b, if b == get || b == count { 0 } else { 1 });
    }
    g.set(add5, 2, Value::Int(5));
    g.set(add7, 2, Value::Int(7));
    g.set(get, 1, Value::Int(1));
    g.link(get, 0, plus, 0);
    g.link(count, 0, plus, 1);
    g.link(plus, 0, set, 1);
    let b = g.behaviour(vec![
        field("scores", PinKind::List(Elem::Int)),
        field("total", PinKind::Int),
    ]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "total"), Some(Value::Int(9)));
    has(
        &csharp::text(&b),
        &[
            "using System.Collections.Generic;",
            "public List<int> scores = new List<int>();",
            "scores.Add(5);",
            "total = (scores[1] + scores.Count);",
        ],
    );
}

#[test]
fn for_each_goes_through_an_array_in_order() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let each = g.add(Op::ForEach);
    let nums = g.named(Op::GetVariable, "nums");
    let add = g.named(Op::ChangeVariable, "sum");
    g.link(start, 0, each, 0);
    g.link(nums, 0, each, 1);
    g.link(each, 0, add, 0);
    g.link(each, 2, add, 1);
    let mut nums_field = field("nums", PinKind::Array(Elem::Int));
    nums_field.start = Value::Array(Items::new(Elem::Int, ints(&[1, 2, 3])));
    let b = g.behaviour(vec![nums_field, field("sum", PinKind::Int)]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "sum"), Some(Value::Int(6)));
    has(
        &csharp::text(&b),
        &[
            "public int[] nums = new int[] { 1, 2, 3 };",
            "foreach (int item in nums)",
            "sum += item;",
        ],
    );
    assert!(!csharp::text(&b).contains("using System.Collections.Generic;"));
}

#[test]
fn while_runs_until_break() {
    // int n = 0; while (true) { n++; if ((n >= 5)) { break; } } result = n;
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let n = g.local("n", PinKind::Int, Value::Int(0));
    let wh = g.add(Op::While);
    g.set(wh, 1, Value::YesNo(true));
    let up = g.named(Op::CountUp, "n");
    let iff = g.add(Op::If);
    let at_least = g.add(Op::AtLeast);
    let get = g.named(Op::GetVariable, "n");
    let brk = g.add(Op::Break);
    let set = g.named(Op::SetVariable, "result");
    let get2 = g.named(Op::GetVariable, "n");
    g.link(start, 0, n, 0);
    g.link(n, 0, wh, 0);
    g.link(wh, 0, up, 0);
    g.link(up, 0, iff, 0);
    g.link(get, 0, at_least, 0);
    g.set(at_least, 1, Value::Int(5));
    g.link(at_least, 0, iff, 1);
    g.link(iff, 0, brk, 0);
    g.link(wh, 1, set, 0);
    g.link(get2, 0, set, 1);
    let b = g.behaviour(vec![field("result", PinKind::Int)]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert!(game.error().is_none(), "{}", error(&game));
    assert_eq!(game.field_value(SCENE, 0, "result"), Some(Value::Int(5)));
    has(
        &csharp::text(&b),
        &[
            "while (true)",
            "n++;",
            "if ((n >= 5))",
            "break;",
            "result = n;",
        ],
    );
}

#[test]
fn a_while_that_never_stops_pauses_play() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let wh = g.add(Op::While);
    g.set(wh, 1, Value::YesNo(true));
    g.link(start, 0, wh, 0);
    let b = g.behaviour(vec![]);
    let game = play(&b, 1);
    assert!(
        error(&game).contains("While went round"),
        "{}",
        error(&game)
    );
}

#[test]
fn continue_skips_the_rest_of_the_turn() {
    // for (int i = 0; i < 5; i++) { if (((i % 2) == 1)) { continue; } sum += i; }
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let rep = g.add(Op::Repeat);
    g.set(rep, 1, Value::Int(5));
    let iff = g.add(Op::If);
    let rem = g.add(Op::Remainder);
    let is = g.add(Op::IsEqual);
    let cont = g.add(Op::Continue);
    let add = g.named(Op::ChangeVariable, "sum");
    g.link(start, 0, rep, 0);
    g.link(rep, 0, iff, 0);
    g.link(rep, 0, add, 0);
    g.link(rep, 2, rem, 0);
    g.set(rem, 1, Value::Int(2));
    g.link(rem, 0, is, 0);
    g.set(is, 1, Value::Int(1));
    g.link(is, 0, iff, 1);
    g.link(iff, 0, cont, 0);
    g.link(rep, 2, add, 1);
    let b = g.behaviour(vec![field("sum", PinKind::Int)]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "sum"), Some(Value::Int(6)));
    let text = csharp::text(&b);
    has(&text, &["continue;", "sum += i;"]);
    assert!(text.find("continue;") < text.find("sum += i;"), "{text}");
}

#[test]
fn an_item_past_the_end_stops_play_as_in_csharp() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let nums = g.named(Op::GetVariable, "nums");
    let get = g.add(Op::GetItem);
    g.set(get, 1, Value::Int(3));
    let set = g.named(Op::SetVariable, "x");
    g.link(start, 0, set, 0);
    g.link(nums, 0, get, 0);
    g.link(get, 0, set, 1);
    let b = g.behaviour(vec![
        field("nums", PinKind::Array(Elem::Int)),
        field("x", PinKind::Int),
    ]);
    let game = play(&b, 1);
    let e = error(&game);
    assert!(
        e.contains("IndexOutOfRangeException") && e.contains("3 slots"),
        "{e}"
    );
}

#[test]
fn changing_a_list_inside_its_for_each_stops_play() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let each = g.add(Op::ForEach);
    let list = g.named(Op::GetVariable, "items");
    let add = g.add(Op::ListAdd);
    g.set(add, 2, Value::Int(1));
    g.link(start, 0, each, 0);
    g.link(list, 0, each, 1);
    g.link(each, 0, add, 0);
    g.link(list, 0, add, 1);
    let mut items = field("items", PinKind::List(Elem::Int));
    items.start = Value::List(Items::new(Elem::Int, ints(&[1])));
    let b = g.behaviour(vec![items]);
    let game = play(&b, 1);
    assert!(
        error(&game).contains("InvalidOperationException"),
        "{}",
        error(&game)
    );
}

#[test]
fn two_variables_can_hold_the_same_list() {
    // List<int> other = scores; other.Add(9); count = scores.Count;
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let scores = g.named(Op::GetVariable, "scores");
    let mut local = LogicNode::new(Op::LocalVariable);
    local.name = "other".into();
    local.ty = Some(PinKind::List(Elem::Int));
    let other = g.0.add(local, [0.0, 0.0]);
    let get_other = g.named(Op::GetVariable, "other");
    let add = g.add(Op::ListAdd);
    g.set(add, 2, Value::Int(9));
    let count = g.add(Op::ListCount);
    let scores2 = g.named(Op::GetVariable, "scores");
    let set = g.named(Op::SetVariable, "count");
    g.link(start, 0, other, 0);
    g.link(scores, 0, other, 1);
    g.link(other, 0, add, 0);
    g.link(get_other, 0, add, 1);
    g.link(add, 0, set, 0);
    g.link(scores2, 0, count, 0);
    g.link(count, 0, set, 1);
    let b = g.behaviour(vec![
        field("scores", PinKind::List(Elem::Int)),
        field("count", PinKind::Int),
    ]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(game.field_value(SCENE, 0, "count"), Some(Value::Int(1)));
    has(
        &csharp::text(&b),
        &["List<int> other = scores;", "other.Add(9);"],
    );
}

#[test]
fn break_outside_a_loop_is_a_mistake_as_in_csharp() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let brk = g.add(Op::Break);
    g.link(start, 0, brk, 0);
    let b = g.behaviour(vec![]);
    assert!(
        messages(&b).iter().any(|m| m.contains("Break")),
        "{:?}",
        messages(&b)
    );
}

#[test]
fn an_if_in_no_is_written_as_else_if() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let a = g.add(Op::If);
    let b2 = g.add(Op::If);
    let s1 = g.add(Op::ShowText);
    let s2 = g.add(Op::ShowText);
    g.link(start, 0, a, 0);
    g.link(a, 0, s1, 0);
    g.link(a, 1, b2, 0);
    g.link(b2, 0, s2, 0);
    let b = g.behaviour(vec![]);
    let text = csharp::text(&b);
    has(&text, &["else if (false)"]);
    println!("{text}");
}

#[test]
fn every_thing_gets_its_own_list() {
    let f = Field::new("bag", PinKind::List(Elem::Int));
    let a = f.start.fresh();
    let b = f.start.fresh();
    if let (Value::List(a), Value::List(b)) = (a, b) {
        a.change(|v| v.push(Value::Int(1)));
        assert_eq!(b.len(), 0);
    } else {
        panic!("a List field starts as a list");
    }
}

#[test]
fn list_boxes_show_their_csharp_on_a_named_list() {
    assert_eq!(csharp::example(Op::ListAdd), "scores.Add(0);");
    assert_eq!(csharp::example(Op::ForEach), "foreach (int item in scores)");
    assert_eq!(csharp::example(Op::ArrayLength), "scores.Length");
    assert_eq!(csharp::example(Op::GetItem), "scores[0]");
    assert_eq!(csharp::example(Op::NewList), "new List<float>()");
}
