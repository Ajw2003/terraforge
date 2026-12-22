//! The Keys and mouse boxes: Unity's Input class read in a graph, with what
//! Show as C# writes and the names Things to fix knows. docs/LOGIC.md,
//! "Keys and the mouse".

use tf_core::glam::{Vec2, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::input::{Control, Pointer};
use tf_logic::{
    Behaviour, Behaviours, Field, Game, KeyChange, LogicNode, Op, PinKind, SCENE, Value, check,
    csharp,
};
use tf_play::{Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings};

fn world() -> PlayWorld {
    PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(33, 33, 1.0, 0.0),
            things: Vec::new(),
            start: Vec3::new(16.0, 1.7, 16.0),
            yaw: 0.0,
            pitch: 0.0,
            character: None,
        },
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    )
}

fn add(g: &mut Graph<LogicNode>, op: Op, name: &str) -> NodeId {
    let mut n = LogicNode::new(op);
    n.name = name.into();
    g.add(n, [0.0, 0.0])
}

fn link(g: &mut Graph<LogicNode>, a: NodeId, ap: usize, b: NodeId, bp: usize) {
    g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
        .unwrap();
}

/// Every step: each (field, box) pair is read into its field.
fn reader(boxes: &[(&str, Op, &str, PinKind)]) -> Behaviour {
    let mut g: Graph<LogicNode> = Graph::new();
    let mut last = add(&mut g, Op::EveryStep, "");
    let mut fields = Vec::new();
    for (field, op, name, kind) in boxes {
        let v = add(&mut g, *op, name);
        let set = add(&mut g, Op::SetVariable, field);
        link(&mut g, last, 0, set, 0);
        link(&mut g, v, 0, set, 1);
        last = set;
        fields.push(Field::new(*field, *kind));
    }
    Behaviour {
        name: "Controls".into(),
        graph: g,
        fields,
        ..Behaviour::default()
    }
}

fn step(game: &mut Game, keys: &[KeyChange]) {
    game.frame(1.0 / 60.0, &Actions::default(), keys);
    assert!(game.error().is_none(), "{:?}", game.error());
}

fn get(game: &Game, field: &str) -> Value {
    game.field_value(SCENE, 0, field).unwrap()
}

#[test]
fn keys_mouse_axes_and_buttons_read_as_unitys_input() {
    use PinKind::*;
    let b = reader(
        &[
            ("held", Op::IsKeyHeld, "Space"),
            ("down", Op::KeyWentDown, "Space"),
            ("up", Op::KeyWentUp, "Space"),
            ("h", Op::Axis, "Horizontal"),
            ("raw", Op::AxisRaw, "Horizontal"),
            ("go", Op::MoveInput, ""),
            ("jump", Op::IsInputButtonHeld, "Jump"),
            ("fire", Op::InputButtonWentDown, "Fire1"),
            ("at", Op::MousePosition, ""),
            ("moved", Op::MouseMovement, ""),
            ("wheel", Op::MouseWheel, ""),
        ]
        .map(|(f, op, n)| {
            let kind = match op {
                Op::Axis | Op::AxisRaw | Op::MouseWheel => Number,
                Op::MoveInput | Op::MousePosition | Op::MouseMovement => Vector2,
                _ => YesNo,
            };
            (f, op, n, kind)
        }),
    );
    assert!(check(&b).is_empty(), "{:?}", check(&b));
    let rules = Behaviours::from([(SCENE.to_string(), vec![b])]);
    let mut game = Game::new(world(), &rules);
    game.point(Pointer {
        position: Some(Vec2::new(320.0, 200.0)),
        moved: Vec2::new(5.0, -3.0),
        wheel: 2.0,
    });
    let press = |k: &str| KeyChange::Pressed(k.into());
    let let_go = |k: &str| KeyChange::Released(k.into());
    step(
        &mut game,
        &[press("Space"), press("D"), press("W"), press("Mouse0")],
    );
    assert_eq!(get(&game, "held"), Value::YesNo(true));
    assert_eq!(get(&game, "down"), Value::YesNo(true));
    assert_eq!(get(&game, "jump"), Value::YesNo(true));
    assert_eq!(get(&game, "fire"), Value::YesNo(true));
    assert_eq!(get(&game, "raw"), Value::Number(1.0));
    assert_eq!(get(&game, "h"), Value::Number(3.0 * (1.0 / 60.0)));
    let d = std::f32::consts::FRAC_1_SQRT_2;
    assert_eq!(get(&game, "go"), Value::Vector2([d, d]));
    assert_eq!(get(&game, "at"), Value::Vector2([320.0, 200.0]));
    assert_eq!(get(&game, "moved"), Value::Vector2([5.0, -3.0]));
    assert_eq!(get(&game, "wheel"), Value::Number(2.0));
    // The next step: still held, no longer down, the mouse still.
    step(&mut game, &[]);
    assert_eq!(get(&game, "down"), Value::YesNo(false));
    assert_eq!(get(&game, "fire"), Value::YesNo(false));
    assert_eq!(get(&game, "held"), Value::YesNo(true));
    assert_eq!(get(&game, "moved"), Value::Vector2([0.0, 0.0]));
    assert_eq!(get(&game, "at"), Value::Vector2([320.0, 200.0]));
    step(&mut game, &[let_go("Space")]);
    assert_eq!(get(&game, "up"), Value::YesNo(true));
    assert_eq!(get(&game, "held"), Value::YesNo(false));
    assert_eq!(get(&game, "jump"), Value::YesNo(false));
}

#[test]
fn show_as_csharp_writes_unitys_input_lines() {
    let b = reader(&[
        ("a", Op::IsKeyHeld, "Enter", PinKind::YesNo),
        ("b", Op::KeyWentDown, "7", PinKind::YesNo),
        ("c", Op::KeyWentUp, "Semicolon", PinKind::YesNo),
        ("d", Op::AxisRaw, "Mouse X", PinKind::Number),
        ("e", Op::MouseWheel, "", PinKind::Number),
        ("f", Op::MoveInput, "", PinKind::Vector2),
        ("g", Op::InputButtonWentUp, "Fire2", PinKind::YesNo),
    ]);
    let cs = csharp::text(&b);
    for want in [
        "a = Input.GetKey(KeyCode.Return);",
        "b = Input.GetKeyDown(KeyCode.Alpha7);",
        "c = Input.GetKeyUp(\"Semicolon\");",
        "d = Input.GetAxisRaw(\"Mouse X\");",
        "e = Input.mouseScrollDelta.y;",
        "f = Vector2.ClampMagnitude(new Vector2(Input.GetAxisRaw(\"Horizontal\"), Input.GetAxisRaw(\"Vertical\")), 1f);",
        "g = Input.GetButtonUp(\"Fire2\");",
    ] {
        assert!(cs.contains(want), "missing {want} in\n{cs}");
    }
}

#[test]
fn an_axis_or_button_name_unity_lacks_is_a_thing_to_fix() {
    let issues = |op: Op, name: &str| {
        let kind = if op == Op::Axis {
            PinKind::Number
        } else {
            PinKind::YesNo
        };
        let own = [Control {
            name: "Shoot".into(),
            keys: vec!["F".into()],
            negative: vec![],
        }];
        tf_logic::input::control_issues(&reader(&[("x", op, name, kind)]), &own)
            .into_iter()
            .map(|i| i.message)
            .collect::<Vec<_>>()
    };
    assert!(issues(Op::Axis, "Sideways")[0].contains("no axis called \"Sideways\""));
    assert!(issues(Op::IsInputButtonHeld, "Fire9")[0].contains("no input button called \"Fire9\""));
    assert!(issues(Op::IsInputButtonHeld, "shoot").is_empty());
    assert!(issues(Op::Axis, "mouse x").is_empty());
    assert!(issues(Op::IsInputButtonHeld, "fire1").is_empty());
}
