//! Unity's library in the Logic graph (Mathf, Vector2, Color, vector maths,
//! string methods, Text with values, Sort, Reverse and Debug.Log): what
//! runs, what Show as C# writes and what Things to fix says, side by side.
//! docs/LOGIC.md, "Unity's library".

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

fn has(text: &str, wants: &[&str]) {
    for want in wants {
        assert!(text.contains(want), "missing {want} in\n{text}");
    }
}

fn error(game: &Game) -> String {
    game.error().map(|e| e.message.clone()).unwrap_or_default()
}

/// Play starts, sets `out` to what `value` gives, and plays one step.
fn set_from(mut g: G, value: NodeId, out: Field) -> (Behaviour, Game) {
    let start = g.add(Op::PlayStarts);
    let set = g.named(Op::SetVariable, &out.name);
    g.link(start, 0, set, 0);
    g.link(value, 0, set, 1);
    let b = g.behaviour(vec![out]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    (b, game)
}

fn out(game: &Game) -> Option<Value> {
    game.field_value(SCENE, 0, "result")
}

#[test]
fn mathf_rounds_a_half_to_the_even_number() {
    let mut g = G::new();
    let r = g.add(Op::RoundToInt);
    g.set(r, 0, Value::Number(2.5));
    let (b, game) = set_from(g, r, field("result", PinKind::Int));
    assert_eq!(out(&game), Some(Value::Int(2)));
    has(&csharp::text(&b), &["result = Mathf.RoundToInt(2.5f);"]);
}

#[test]
fn clamp_works_in_the_type_linked_in() {
    // result = Mathf.Clamp(12, 0, 10);
    let mut g = G::new();
    let c = g.add(Op::Clamp);
    let twelve = g.add(Op::Int);
    g.0.node_mut(twelve).unwrap().kind.constant = Some(Value::Int(12));
    let lo = g.add(Op::Int);
    let hi = g.add(Op::Int);
    g.0.node_mut(hi).unwrap().kind.constant = Some(Value::Int(10));
    g.link(twelve, 0, c, 0);
    g.link(lo, 0, c, 1);
    g.link(hi, 0, c, 2);
    let (b, game) = set_from(g, c, field("result", PinKind::Int));
    assert_eq!(out(&game), Some(Value::Int(10)));
    has(&csharp::text(&b), &["result = Mathf.Clamp(12, 0, 10);"]);
}

#[test]
fn mathf_on_a_double_is_a_mistake_as_in_csharp() {
    let mut g = G::new();
    let d = g.add(Op::Double);
    let abs = g.add(Op::Abs);
    g.link(d, 0, abs, 0);
    let start = g.add(Op::PlayStarts);
    let set = g.named(Op::SetVariable, "result");
    g.link(start, 0, set, 0);
    g.link(abs, 0, set, 1);
    let b = g.behaviour(vec![field("result", PinKind::Double)]);
    assert!(
        messages(&b)
            .iter()
            .any(|m| m.contains("Mathf works on int and float")),
        "{:?}",
        messages(&b)
    );
}

#[test]
fn lerp_follows_its_type_position_and_color() {
    let mut g = G::new();
    let lerp = g.add(Op::Lerp);
    let a = g.add(Op::MakePosition);
    let b2 = g.add(Op::MakePosition);
    g.set(b2, 2, Value::Number(10.0));
    g.link(a, 0, lerp, 0);
    g.link(b2, 0, lerp, 1);
    g.set(lerp, 2, Value::Number(0.25));
    let (b, game) = set_from(g, lerp, field("result", PinKind::Position));
    assert_eq!(out(&game), Some(Value::Position([0.0, 0.0, 2.5])));
    has(
        &csharp::text(&b),
        &["result = Position.Lerp(new Position(0f, 0f, 0f), new Position(0f, 0f, 10f), 0.25f);"],
    );

    let mut g = G::new();
    let lerp = g.add(Op::Lerp);
    let red = g.add(Op::MakeColor);
    let clear = g.add(Op::MakeColor);
    g.set(clear, 0, Value::Number(0.0));
    g.set(clear, 3, Value::Number(0.0));
    g.link(red, 0, lerp, 0);
    g.link(clear, 0, lerp, 1);
    let (b, game) = set_from(g, lerp, field("result", PinKind::Color));
    assert_eq!(out(&game), Some(Value::Color([0.5, 0.0, 0.0, 0.5])));
    assert_eq!(
        out(&game).unwrap().text(),
        "RGBA(0.500, 0.000, 0.000, 0.500)"
    );
    has(
        &csharp::text(&b),
        &["Color.Lerp(new Color(1f, 0f, 0f, 1f), new Color(0f, 0f, 0f, 0f), 0.5f)"],
    );
}

#[test]
fn vector2_adds_and_has_unitys_names() {
    // result = (new Vector2(3f, 0f) + new Vector2(0f, 4f)).magnitude;
    let mut g = G::new();
    let a = g.add(Op::MakeVector2);
    g.set(a, 0, Value::Number(3.0));
    let b2 = g.add(Op::MakeVector2);
    g.set(b2, 1, Value::Number(4.0));
    let add = g.add(Op::Add);
    g.link(a, 0, add, 0);
    g.link(b2, 0, add, 1);
    let len = g.add(Op::VectorLength);
    g.link(add, 0, len, 0);
    let (b, game) = set_from(g, len, field("result", PinKind::Number));
    assert_eq!(out(&game), Some(Value::Number(5.0)));
    has(
        &csharp::text(&b),
        &["result = (new Vector2(3f, 0f) + new Vector2(0f, 4f)).magnitude;"],
    );
}

#[test]
fn direction_of_a_position_has_length_one() {
    let mut g = G::new();
    let p = g.add(Op::MakePosition);
    g.set(p, 0, Value::Number(3.0));
    g.set(p, 2, Value::Number(4.0));
    let n = g.add(Op::Normalize);
    g.link(p, 0, n, 0);
    let (b, game) = set_from(g, n, field("result", PinKind::Position));
    assert_eq!(out(&game), Some(Value::Position([0.6, 0.0, 0.8])));
    has(&csharp::text(&b), &[".Normalized"]);
}

#[test]
fn string_methods_give_dotnets_answers() {
    // result = "Hello".Replace("l", "L").ToUpper().Substring(1, 3);
    let mut g = G::new();
    let rep = g.add(Op::Replace);
    let up = g.add(Op::ToUpper);
    let part = g.add(Op::Substring);
    g.link(rep, 0, up, 0);
    g.link(up, 0, part, 0);
    g.set(part, 1, Value::Int(1));
    g.set(part, 2, Value::Int(3));
    let (b, game) = set_from(g, part, field("result", PinKind::Text));
    assert_eq!(out(&game), Some(Value::Text("ELL".into())));
    has(
        &csharp::text(&b),
        &[r#"result = "Hello".Replace("l", "L").ToUpper().Substring(1, 3);"#],
    );
}

#[test]
fn part_of_text_past_the_end_stops_play() {
    let mut g = G::new();
    let part = g.add(Op::Substring);
    g.set(part, 1, Value::Int(3));
    g.set(part, 2, Value::Int(5));
    let (_, game) = set_from(g, part, field("result", PinKind::Text));
    assert!(
        error(&game).contains("ArgumentOutOfRangeException"),
        "{}",
        error(&game)
    );
}

#[test]
fn text_with_values_fills_in_fields_and_locals() {
    // int lives = 3; result = $"Score: {score}  Lives: {lives}";
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let lives = g.local("lives", PinKind::Int, Value::Int(3));
    let t = g.named(Op::TextWithValues, "Score: {score}  Lives: {lives} {{ok}}");
    let set = g.named(Op::SetVariable, "result");
    g.link(start, 0, lives, 0);
    g.link(lives, 0, set, 0);
    g.link(t, 0, set, 1);
    let mut score = field("score", PinKind::Int);
    score.start = Value::Int(7);
    let b = g.behaviour(vec![score, field("result", PinKind::Text)]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    assert_eq!(
        game.field_value(SCENE, 0, "result"),
        Some(Value::Text("Score: 7  Lives: 3 {ok}".into()))
    );
    has(
        &csharp::text(&b),
        &[r#"result = $"Score: {score}  Lives: {lives} {{ok}}";"#],
    );
}

#[test]
fn text_with_values_naming_nothing_is_a_mistake() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let t = g.named(Op::TextWithValues, "Hi {nobody}");
    let show = g.add(Op::ShowText);
    g.link(start, 0, show, 0);
    g.link(t, 0, show, 1);
    let b = g.behaviour(vec![]);
    assert!(
        messages(&b).iter().any(|m| m.contains("{nobody}")),
        "{:?}",
        messages(&b)
    );
}

#[test]
fn sort_and_reverse_put_a_list_in_order() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let list = g.named(Op::GetVariable, "scores");
    let sort = g.add(Op::ListSort);
    let rev = g.add(Op::ListReverse);
    g.link(start, 0, sort, 0);
    g.link(sort, 0, rev, 0);
    g.link(list, 0, sort, 1);
    g.link(list, 0, rev, 1);
    let mut scores = field("scores", PinKind::List(Elem::Int));
    scores.start = Value::List(Items::new(
        Elem::Int,
        [5, 1, 3].iter().map(|n| Value::Int(*n)).collect(),
    ));
    let b = g.behaviour(vec![scores]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let game = play(&b, 1);
    let Some(Value::List(items)) = game.field_value(SCENE, 0, "scores") else {
        panic!("scores is a list");
    };
    assert_eq!(
        items.to_vec(),
        vec![Value::Int(5), Value::Int(3), Value::Int(1)]
    );
    has(&csharp::text(&b), &["scores.Sort();", "scores.Reverse();"]);
}

#[test]
fn sorting_positions_is_a_mistake_as_in_csharp() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let list = g.named(Op::GetVariable, "spots");
    let sort = g.add(Op::ListSort);
    g.link(start, 0, sort, 0);
    g.link(list, 0, sort, 1);
    let b = g.behaviour(vec![field("spots", PinKind::List(Elem::Position))]);
    assert!(
        messages(&b).iter().any(|m| m.contains("can't put")),
        "{:?}",
        messages(&b)
    );
}

#[test]
fn write_to_the_log_gives_lines_to_read() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let log = g.add(Op::DebugLog);
    let pi = g.add(Op::Pi);
    g.link(start, 0, log, 0);
    g.link(pi, 0, log, 1);
    let b = g.behaviour(vec![]);
    assert!(messages(&b).is_empty(), "{:?}", messages(&b));
    let mut game = play(&b, 1);
    assert_eq!(game.take_printed(), vec!["3.142".to_string()]);
    assert!(game.take_printed().is_empty());
    has(&csharp::text(&b), &["Debug.Log(Mathf.PI);"]);
}

#[test]
fn new_boxes_have_csharp_lines() {
    assert_eq!(csharp::example(Op::Sqrt), "Mathf.Sqrt(9f)");
    assert_eq!(csharp::example(Op::ListSort), "scores.Sort();");
    assert_eq!(csharp::example(Op::TextWithValues), r#"$"Score: {score}""#);
    assert_eq!(csharp::example(Op::MakeColor), "new Color(1f, 0f, 0f, 1f)");
}
