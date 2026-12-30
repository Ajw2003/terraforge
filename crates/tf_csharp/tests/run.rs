//! Building and running real C# scripts. These need the .NET 10 SDK; on a
//! computer without it they say so and pass, since Logic graphs don't need it.

use std::path::PathBuf;
use std::time::Duration;

use tf_core::glam::{Quat, Vec3};
use tf_csharp::{PrepareError, ScriptHost, find_dotnet, prepare};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{Behaviour, Behaviours, Game, LogicNode, Op, Value, csharp};
use tf_physics::{Moves, Settings, resolve};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose, SceneThing,
};

/// Each test builds in its own folder. Tests run side by side, and two
/// builds sharing one folder could read each other's scripts.
fn work() -> PathBuf {
    let test = std::thread::current()
        .name()
        .unwrap_or("main")
        .replace("::", "-");
    std::env::temp_dir()
        .join("terraforge-csharp-tests")
        .join(test)
}

fn have_dotnet() -> bool {
    match find_dotnet() {
        Ok(_) => true,
        Err(e) => {
            eprintln!("Skipping: {}", e.message());
            false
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

const DOOR: &str = "builtin:door";

fn world() -> PlayWorld {
    let settings = Settings {
        moves: Moves::MovedByLogic,
        ..Settings::default()
    };
    let door = SceneThing {
        id: 7,
        name: "door".into(),
        key: DOOR.into(),
        shape: resolve(&settings, &cube(), &[]).ok(),
        settings,
        pose: Pose {
            position: Vec3::new(10.0, 0.0, 10.0),
            rotation: Quat::IDENTITY,
        },
        scale: 1.0,
    };
    PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(65, 65, 1.0, 0.0),
            things: vec![door],
            start: Vec3::new(32.0, 1.7, 40.0),
            yaw: 0.0,
            pitch: 0.0,
            character: None,
        },
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    )
}

fn on_door(b: Behaviour) -> Behaviours {
    Behaviours::from([(DOOR.to_string(), vec![b])])
}

fn play(behaviours: &Behaviours, steps: usize) -> (Game, Vec<Vec3>) {
    let game = if behaviours.values().flatten().any(|b| b.script.is_some()) {
        let ready = prepare(behaviours, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
        let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
        Game::with_scripts(world(), behaviours, Box::new(host))
            .unwrap_or_else(|e| panic!("{}", e.line()))
    } else {
        Game::new(world(), behaviours)
    };
    let mut game = game;
    let mut path = Vec::new();
    for _ in 0..steps {
        game.step_once(&Actions::default());
        path.push(game.world.pose(7).unwrap().position);
    }
    (game, path)
}

/// A graph that lifts the door 3 m when play starts, then waits and shows text.
fn lift_graph() -> Behaviour {
    let mut g: Graph<LogicNode> = Graph::new();
    let start = g.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
    let mut mv = LogicNode::new(Op::MoveBy);
    mv.values[2] = Some(Value::Position([0.0, 3.0, 0.0]));
    let mv = g.add(mv, [0.0, 0.0]);
    let mut wait = LogicNode::new(Op::Wait);
    wait.values[1] = Some(Value::Number(0.5));
    let wait = g.add(wait, [0.0, 0.0]);
    let mut show = LogicNode::new(Op::ShowText);
    show.values[1] = Some(Value::Text("Up".into()));
    let show = g.add(show, [0.0, 0.0]);
    let link = |g: &mut Graph<LogicNode>, a, b| {
        g.connect(OutPin { node: a, pin: 0 }, InPin { node: b, pin: 0 })
            .unwrap();
    };
    link(&mut g, start, mv);
    link(&mut g, mv, wait);
    link(&mut g, wait, show);
    Behaviour {
        name: "Lift".into(),
        graph: g,
        ..Behaviour::default()
    }
}

#[test]
fn a_graph_shown_as_csharp_runs_the_same() {
    if !have_dotnet() {
        return;
    }
    let graph = lift_graph();
    let source = csharp::text(&graph);
    let script = Behaviour::script("Lift", source.clone());
    let (graph_game, graph_path) = play(&on_door(graph), 90);
    let (script_game, script_path) = play(&on_door(script), 90);
    for (i, (a, b)) in graph_path.iter().zip(&script_path).enumerate() {
        assert!(
            a.distance(*b) < 1e-3,
            "step {i}: graph {a} but C# {b}\n{source}"
        );
    }
    assert!((graph_path[89].y - 3.0).abs() < 0.2, "{}", graph_path[89]);
    assert_eq!(graph_game.shown_text(), Some("Up"));
    assert_eq!(script_game.shown_text(), Some("Up"), "{source}");
}

#[test]
fn tweaks_are_listed_and_set() {
    if !have_dotnet() {
        return;
    }
    let src = "using TerraForge;
public class Riser : Behaviour
{
    [Tweak] public float height = 2f;
    [Tweak] public bool loud = true;
    void WhenPlayStarts() { SetPosition(Me, Position + new Position(0, height, 0)); }
}
";
    let mut b = Behaviour::script("Riser", src);
    let behaviours = on_door(b.clone());
    let ready = prepare(&behaviours, &work()).unwrap();
    let riser = ready.classes.iter().find(|c| c.class == "Riser").unwrap();
    assert_eq!(riser.tweaks.len(), 2);
    assert_eq!(riser.tweaks[0].name, "height");
    assert_eq!(riser.tweaks[0].value, 2.0);
    assert_eq!(riser.tweaks[1].kind, "yesno");

    b.tweaks.insert("height".into(), 5.0);
    let (_, path) = play(&on_door(b), 30);
    assert!(
        (path[29].y - 5.0).abs() < 0.2,
        "the tweak moved it: {}",
        path[29]
    );
}

#[test]
fn mistakes_name_the_file_and_line() {
    if !have_dotnet() {
        return;
    }
    // A missing ; is found when building.
    let broken = "using TerraForge;
public class Broken : Behaviour
{
    void WhenPlayStarts()
    {
        ShowText(\"hi\")
    }
}
";
    match prepare(&on_door(Behaviour::script("Broken", broken)), &work()) {
        Err(PrepareError::Build(errors)) => {
            assert_eq!(errors[0].file.as_deref(), Some("Broken.cs"));
            assert_eq!(errors[0].line, Some(6), "{errors:?}");
            assert!(
                errors[0].line().contains("A ; is missing"),
                "{}",
                errors[0].line()
            );
        }
        other => panic!("expected a build mistake, got {other:?}"),
    }

    // A mistake while playing pauses the game and names the line.
    let throws = "using TerraForge;
public class Thrower : Behaviour
{
    int steps;
    void EveryStep(float seconds)
    {
        steps++;
        if (steps == 10)
            throw new System.Exception(\"ten steps\");
    }
}
";
    let behaviours = on_door(Behaviour::script("Thrower", throws));
    let ready = prepare(&behaviours, &work()).unwrap();
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let mut game = Game::with_scripts(world(), &behaviours, Box::new(host)).unwrap();
    for _ in 0..20 {
        game.step_once(&Actions::default());
    }
    let e = game.error().expect("the throw stops the game");
    assert_eq!(e.file.as_deref(), Some("Thrower.cs"));
    assert_eq!(e.line, Some(9), "{e:?}");
    assert_eq!(e.message, "ten steps");
    assert_eq!(e.behaviour_name, "Thrower");
}

#[test]
fn a_loop_that_never_ends_is_stopped() {
    if !have_dotnet() {
        return;
    }
    let src = "using TerraForge;
public class Forever : Behaviour
{
    int steps;
    void EveryStep(float seconds) { steps++; if (steps > 3) while (true) { } }
}
";
    let behaviours = on_door(Behaviour::script("Forever", src));
    let ready = prepare(&behaviours, &work()).unwrap();
    let mut host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    host.step_timeout = Duration::from_millis(500);
    let mut game = Game::with_scripts(world(), &behaviours, Box::new(host)).unwrap();
    for _ in 0..10 {
        game.step_once(&Actions::default());
    }
    let e = game.error().expect("the loop is stopped");
    assert!(e.message.contains("loop that never ends"), "{}", e.message);
}

#[test]
fn printing_doesnt_break_the_step_lines() {
    if !have_dotnet() {
        return;
    }
    let src = "using TerraForge;
public class Chatty : Behaviour
{
    void EveryStep(float seconds) { System.Console.WriteLine(\"hello\"); MoveBy(Me, new Position(0, 0.01f, 0)); }
}
";
    let (game, path) = play(&on_door(Behaviour::script("Chatty", src)), 20);
    assert!(game.error().is_none(), "{:?}", game.error());
    assert!(path[19].y > 0.1, "{}", path[19]);
}

/// Fields, a local variable, int maths, Repeat's i and joined text: the
/// graph and its Show as C# give the same answers.
#[test]
fn typed_fields_and_locals_run_the_same_in_csharp() {
    use tf_logic::{Field, PinKind};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        if !name.is_empty() {
            n.name = name.into();
        }
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // int step = 7 / 2;  for (int i = 0; i < 4; i++) { total += i * step; }
    // label = "Total " + total; ShowText(label);
    let start = add(&mut g, Op::PlayStarts, "");
    let step = add(&mut g, Op::LocalVariable, "step");
    g.node_mut(step).unwrap().kind.ty = Some(PinKind::Int);
    let seven = add(&mut g, Op::Int, "");
    g.node_mut(seven).unwrap().kind.constant = Some(Value::Int(7));
    let two = add(&mut g, Op::Int, "");
    g.node_mut(two).unwrap().kind.constant = Some(Value::Int(2));
    let div = add(&mut g, Op::Divide, "");
    let rep = add(&mut g, Op::Repeat, "");
    g.node_mut(rep).unwrap().kind.values[1] = Some(Value::Int(4));
    let get_step = add(&mut g, Op::GetVariable, "step");
    let times = add(&mut g, Op::Multiply, "");
    let change = add(&mut g, Op::ChangeVariable, "total");
    let join = add(&mut g, Op::Join, "");
    g.node_mut(join).unwrap().kind.values[0] = Some(Value::Text("Total ".into()));
    let get_total = add(&mut g, Op::GetVariable, "total");
    let set_label = add(&mut g, Op::SetVariable, "label");
    let get_label = add(&mut g, Op::GetVariable, "label");
    let show = add(&mut g, Op::ShowText, "");
    link(&mut g, seven, 0, div, 0);
    link(&mut g, two, 0, div, 1);
    link(&mut g, div, 0, step, 1);
    link(&mut g, start, 0, step, 0);
    link(&mut g, step, 0, rep, 0);
    link(&mut g, rep, 2, times, 0);
    link(&mut g, get_step, 0, times, 1);
    link(&mut g, times, 0, change, 1);
    link(&mut g, rep, 0, change, 0);
    link(&mut g, get_total, 0, join, 1);
    link(&mut g, join, 0, set_label, 1);
    link(&mut g, rep, 1, set_label, 0);
    link(&mut g, get_label, 0, show, 1);
    link(&mut g, set_label, 0, show, 0);
    let mut total = Field::new("total", PinKind::Int);
    total.public = true;
    let graph = Behaviour {
        name: "Counter".into(),
        graph: g,
        fields: vec![total, Field::new("label", PinKind::Text)],
        ..Behaviour::default()
    };
    assert!(
        tf_logic::check(&graph).is_empty(),
        "{:?}",
        tf_logic::check(&graph)
    );
    let source = csharp::text(&graph);
    let script = Behaviour::script("Counter", source.clone());
    let (graph_game, _) = play(&on_door(graph), 3);
    // step is 3 (int division), so total is 3 * (0 + 1 + 2 + 3) = 18.
    assert_eq!(graph_game.shown_text(), Some("Total 18"), "{source}");
    // Screens read the public field.
    assert_eq!(graph_game.ui_value("total"), Some(18.0));
    if !have_dotnet() {
        return;
    }
    let (script_game, _) = play(&on_door(script), 3);
    assert_eq!(script_game.shown_text(), Some("Total 18"), "{source}");
    assert_eq!(script_game.ui_value("Total"), Some(18.0), "{source}");
}

#[test]
fn lists_and_for_each_run_the_same_in_csharp() {
    use tf_logic::{Elem, Field, PinKind};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // scores.Add(3); scores.Add(4);
    // foreach (int item in scores) { total += item; }
    // ShowText("Sum " + total);
    let start = add(&mut g, Op::PlayStarts, "");
    let scores = add(&mut g, Op::GetVariable, "scores");
    let add3 = add(&mut g, Op::ListAdd, "");
    let add4 = add(&mut g, Op::ListAdd, "");
    g.node_mut(add3).unwrap().kind.values[2] = Some(Value::Int(3));
    g.node_mut(add4).unwrap().kind.values[2] = Some(Value::Int(4));
    let each = add(&mut g, Op::ForEach, "");
    let change = add(&mut g, Op::ChangeVariable, "total");
    let join = add(&mut g, Op::Join, "");
    g.node_mut(join).unwrap().kind.values[0] = Some(Value::Text("Sum ".into()));
    let get_total = add(&mut g, Op::GetVariable, "total");
    let show = add(&mut g, Op::ShowText, "");
    link(&mut g, start, 0, add3, 0);
    link(&mut g, add3, 0, add4, 0);
    link(&mut g, add4, 0, each, 0);
    for (to, pin) in [(add3, 1), (add4, 1), (each, 1)] {
        link(&mut g, scores, 0, to, pin);
    }
    link(&mut g, each, 0, change, 0);
    link(&mut g, each, 2, change, 1);
    link(&mut g, each, 1, show, 0);
    link(&mut g, get_total, 0, join, 1);
    link(&mut g, join, 0, show, 1);
    let mut total = Field::new("total", PinKind::Int);
    total.public = true;
    let graph = Behaviour {
        name: "Scores".into(),
        graph: g,
        fields: vec![Field::new("scores", PinKind::List(Elem::Int)), total],
        ..Behaviour::default()
    };
    assert!(
        tf_logic::check(&graph).is_empty(),
        "{:?}",
        tf_logic::check(&graph)
    );
    let source = csharp::text(&graph);
    let script = Behaviour::script("Scores", source.clone());
    let (graph_game, _) = play(&on_door(graph), 3);
    assert_eq!(graph_game.shown_text(), Some("Sum 7"), "{source}");
    assert_eq!(graph_game.ui_value("total"), Some(7.0));
    if !have_dotnet() {
        return;
    }
    let (script_game, _) = play(&on_door(script), 3);
    assert_eq!(script_game.shown_text(), Some("Sum 7"), "{source}");
    assert_eq!(script_game.ui_value("total"), Some(7.0), "{source}");
}

#[test]
fn unitys_library_runs_the_same_in_csharp() {
    use tf_logic::{Elem, Field, Items, PinKind};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set_pin = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    // scores.Sort();
    // total = Mathf.RoundToInt(Mathf.Lerp(0f, 10f, 0.25f));   (2.5 rounds to 2)
    // Debug.Log(total);
    // first = scores[0];
    // len = (new Vector2(3f, 0f) + new Vector2(0f, 4f)).magnitude;
    // tint = Color.Lerp(new Color(1f, 0f, 0f, 1f), new Color(0f, 0f, 0f, 0f), 0.5f);
    // word = "Hello".ToUpper().Substring(1, 3);
    // ShowText($"Total {total}, first {first}, length {len}, {word}, {tint}");
    let start = add(&mut g, Op::PlayStarts, "");
    let scores = add(&mut g, Op::GetVariable, "scores");
    let sort = add(&mut g, Op::ListSort, "");
    link(&mut g, start, 0, sort, 0);
    link(&mut g, scores, 0, sort, 1);

    let set_total = add(&mut g, Op::SetVariable, "total");
    let lerp = add(&mut g, Op::Lerp, "");
    set_pin(&mut g, lerp, 1, Value::Number(10.0));
    set_pin(&mut g, lerp, 2, Value::Number(0.25));
    let round = add(&mut g, Op::RoundToInt, "");
    link(&mut g, lerp, 0, round, 0);
    link(&mut g, round, 0, set_total, 1);
    link(&mut g, sort, 0, set_total, 0);

    let log = add(&mut g, Op::DebugLog, "");
    let get_total = add(&mut g, Op::GetVariable, "total");
    link(&mut g, get_total, 0, log, 1);
    link(&mut g, set_total, 0, log, 0);

    let set_first = add(&mut g, Op::SetVariable, "first");
    let get_item = add(&mut g, Op::GetItem, "");
    let scores2 = add(&mut g, Op::GetVariable, "scores");
    link(&mut g, scores2, 0, get_item, 0);
    link(&mut g, get_item, 0, set_first, 1);
    link(&mut g, log, 0, set_first, 0);

    let set_len = add(&mut g, Op::SetVariable, "len");
    let a = add(&mut g, Op::MakeVector2, "");
    set_pin(&mut g, a, 0, Value::Number(3.0));
    let b = add(&mut g, Op::MakeVector2, "");
    set_pin(&mut g, b, 1, Value::Number(4.0));
    let plus = add(&mut g, Op::Add, "");
    link(&mut g, a, 0, plus, 0);
    link(&mut g, b, 0, plus, 1);
    let mag = add(&mut g, Op::VectorLength, "");
    link(&mut g, plus, 0, mag, 0);
    link(&mut g, mag, 0, set_len, 1);
    link(&mut g, set_first, 0, set_len, 0);

    let set_tint = add(&mut g, Op::SetVariable, "tint");
    let fade = add(&mut g, Op::Lerp, "");
    let red = add(&mut g, Op::MakeColor, "");
    let clear = add(&mut g, Op::MakeColor, "");
    set_pin(&mut g, clear, 0, Value::Number(0.0));
    set_pin(&mut g, clear, 3, Value::Number(0.0));
    link(&mut g, red, 0, fade, 0);
    link(&mut g, clear, 0, fade, 1);
    link(&mut g, fade, 0, set_tint, 1);
    link(&mut g, set_len, 0, set_tint, 0);

    let set_word = add(&mut g, Op::SetVariable, "word");
    let up = add(&mut g, Op::ToUpper, "");
    let part = add(&mut g, Op::Substring, "");
    set_pin(&mut g, part, 1, Value::Int(1));
    set_pin(&mut g, part, 2, Value::Int(3));
    link(&mut g, up, 0, part, 0);
    link(&mut g, part, 0, set_word, 1);
    link(&mut g, set_tint, 0, set_word, 0);

    let show = add(&mut g, Op::ShowText, "");
    let text = add(
        &mut g,
        Op::TextWithValues,
        "Total {total}, first {first}, length {len}, {word}, {tint}",
    );
    link(&mut g, text, 0, show, 1);
    link(&mut g, set_word, 0, show, 0);

    let mut list = Field::new("scores", PinKind::List(Elem::Int));
    list.start = Value::List(Items::new(
        Elem::Int,
        vec![Value::Int(5), Value::Int(1), Value::Int(3)],
    ));
    let graph = Behaviour {
        name: "Library".into(),
        graph: g,
        fields: vec![
            list,
            Field::new("total", PinKind::Int),
            Field::new("first", PinKind::Int),
            Field::new("len", PinKind::Number),
            Field::new("tint", PinKind::Color),
            Field::new("word", PinKind::Text),
        ],
        ..Behaviour::default()
    };
    assert!(
        tf_logic::check(&graph).is_empty(),
        "{:?}",
        tf_logic::check(&graph)
    );
    let source = csharp::text(&graph);
    let script = Behaviour::script("Library", source.clone());
    let want = "Total 2, first 1, length 5, ELL, RGBA(0.500, 0.000, 0.000, 0.500)";
    let (mut graph_game, _) = play(&on_door(graph), 3);
    assert_eq!(graph_game.shown_text(), Some(want), "{source}");
    assert_eq!(graph_game.take_printed(), vec!["2".to_string()]);
    if !have_dotnet() {
        return;
    }
    let (mut script_game, _) = play(&on_door(script), 3);
    assert_eq!(script_game.shown_text(), Some(want), "{source}");
    assert!(
        script_game.take_printed().contains(&"2".to_string()),
        "{source}"
    );
}

#[test]
fn your_own_methods_enums_and_structs_run_the_same_in_csharp() {
    use tf_logic::{EnumDef, Field, MethodDef, Param, PinKind, StructDef};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    // int Fact(int n) { if ((n <= 1)) { return 1; } else { int factResult = Fact((n - 1)); return (n * factResult); } }
    let m = add(&mut g, Op::Method, "Fact");
    let iff = add(&mut g, Op::If, "");
    let at_most = add(&mut g, Op::AtMost, "");
    let one = add(&mut g, Op::Int, "");
    g.node_mut(one).unwrap().kind.constant = Some(Value::Int(1));
    let ret1 = add(&mut g, Op::Return, "Fact");
    let call = add(&mut g, Op::Call, "Fact");
    let minus = add(&mut g, Op::Subtract, "");
    let times = add(&mut g, Op::Multiply, "");
    let ret2 = add(&mut g, Op::Return, "Fact");
    // When play starts: total = Fact(5); boss = new Enemy { name = "Ogre", health = 50 };
    // boss.health = (boss.health - 8); switch (weapon) { case Weapon.Bow: damage = 2; ... }
    let start = add(&mut g, Op::PlayStarts, "");
    let first = add(&mut g, Op::Call, "Fact");
    let set_total = add(&mut g, Op::SetVariable, "total");
    let set_boss = add(&mut g, Op::SetVariable, "boss");
    let make = add(&mut g, Op::NewStruct, "");
    let hit = add(&mut g, Op::SetStructField, "boss");
    let get_boss = add(&mut g, Op::GetVariable, "boss");
    let parts = add(&mut g, Op::StructFields, "");
    let eight = add(&mut g, Op::Int, "");
    g.node_mut(eight).unwrap().kind.constant = Some(Value::Int(8));
    let hurt = add(&mut g, Op::Subtract, "");
    let get_weapon = add(&mut g, Op::GetVariable, "weapon");
    let sw = add(&mut g, Op::Switch, "");
    let sets: Vec<_> = (0..4)
        .map(|_| add(&mut g, Op::SetVariable, "damage"))
        .collect();
    // Every step: ShowText($"{total} {weapon} {damage} {boss.health}") through a left field.
    let every = add(&mut g, Op::EveryStep, "");
    let set_left = add(&mut g, Op::SetVariable, "left");
    let get_boss2 = add(&mut g, Op::GetVariable, "boss");
    let parts2 = add(&mut g, Op::StructFields, "");
    let show = add(&mut g, Op::ShowText, "");
    let text = add(
        &mut g,
        Op::TextWithValues,
        "Total {total}, {weapon}, damage {damage}, health {left}",
    );
    let mut weapon = Field::new("weapon", PinKind::Enum(0));
    weapon.start = Value::Enum {
        ty: 0,
        index: 1,
        label: Default::default(),
    };
    let mut b = Behaviour {
        name: "Methods".into(),
        graph: g,
        fields: vec![
            Field::new("total", PinKind::Int),
            weapon,
            Field::new("damage", PinKind::Int),
            Field::new("left", PinKind::Int),
            Field::new("boss", PinKind::Struct(0)),
        ],
        methods: vec![MethodDef {
            public: false,
            name: "Fact".into(),
            params: vec![Param {
                name: "n".into(),
                kind: PinKind::Int,
            }],
            returns: Some(PinKind::Int),
        }],
        enums: vec![EnumDef {
            name: "Weapon".into(),
            values: vec!["Sword".into(), "Bow".into(), "Wand".into()],
        }],
        structs: vec![StructDef {
            name: "Enemy".into(),
            fields: vec![
                Param {
                    name: "name".into(),
                    kind: PinKind::Text,
                },
                Param {
                    name: "health".into(),
                    kind: PinKind::Int,
                },
            ],
        }],
        ..Behaviour::default()
    };
    b.sync_boxes();
    let link = |b: &mut Behaviour, a, ap, c, cp| {
        b.graph
            .connect(OutPin { node: a, pin: ap }, InPin { node: c, pin: cp })
            .unwrap();
    };
    link(&mut b, m, 0, iff, 0);
    link(&mut b, m, 1, at_most, 0);
    link(&mut b, one, 0, at_most, 1);
    link(&mut b, at_most, 0, iff, 1);
    link(&mut b, iff, 0, ret1, 0);
    link(&mut b, one, 0, ret1, 1);
    link(&mut b, iff, 1, call, 0);
    link(&mut b, m, 1, minus, 0);
    link(&mut b, one, 0, minus, 1);
    link(&mut b, minus, 0, call, 1);
    link(&mut b, call, 0, ret2, 0);
    link(&mut b, m, 1, times, 0);
    link(&mut b, call, 1, times, 1);
    link(&mut b, times, 0, ret2, 1);
    link(&mut b, start, 0, first, 0);
    b.graph.node_mut(first).unwrap().kind.values[1] = Some(Value::Int(5));
    link(&mut b, first, 0, set_total, 0);
    link(&mut b, first, 1, set_total, 1);
    link(&mut b, set_total, 0, set_boss, 0);
    link(&mut b, make, 0, set_boss, 1);
    b.graph.node_mut(make).unwrap().kind.values[0] = Some(Value::Text("Ogre".into()));
    b.graph.node_mut(make).unwrap().kind.values[1] = Some(Value::Int(50));
    link(&mut b, get_boss, 0, parts, 0);
    link(&mut b, get_boss2, 0, parts2, 0);
    link(&mut b, get_weapon, 0, sw, 1);
    b.sync_boxes();
    b.graph.node_mut(hit).unwrap().kind.member = "health".into();
    b.sync_boxes();
    link(&mut b, set_boss, 0, hit, 0);
    link(&mut b, parts, 1, hurt, 0);
    link(&mut b, eight, 0, hurt, 1);
    link(&mut b, hurt, 0, hit, 1);
    link(&mut b, hit, 0, sw, 0);
    for (i, s) in sets.iter().enumerate() {
        link(&mut b, sw, i, *s, 0);
        b.graph.node_mut(*s).unwrap().kind.values[1] = Some(Value::Int(i as i32 + 1));
    }
    link(&mut b, every, 0, set_left, 0);
    link(&mut b, parts2, 1, set_left, 1);
    link(&mut b, set_left, 0, show, 0);
    link(&mut b, text, 0, show, 1);
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let source = csharp::text(&b);
    let script = Behaviour::script("Methods", source.clone());
    let want = "Total 120, Bow, damage 2, health 42";
    let (graph_game, _) = play(&on_door(b), 3);
    assert_eq!(graph_game.shown_text(), Some(want), "{source}");
    if !have_dotnet() {
        return;
    }
    let (script_game, _) = play(&on_door(script), 3);
    assert_eq!(script_game.shown_text(), Some(want), "{source}");
}

#[test]
fn turning_sizing_and_finding_things_run_the_same_in_csharp() {
    use tf_logic::{Field, PinKind};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set_pin = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    // Turn(Me, 0f, 90f, 0f); Turn(Me, 30f, 0f, 0f); SetSize(Me, 2f);
    // ax = Mathf.RoundToInt(RotationOf(Me).EulerAngles.X); (and Y)
    // fx = Mathf.RoundToInt((ForwardOf(Me).X * 1000f)); (and Y)
    // size = SizeOf(Me); n = FindAll("door").Count; nm = NameOf(Find("door"));
    // same = (RotationOf(Me) == (Rotation.Euler(0f, 90f, 0f) * Rotation.Euler(30f, 0f, 0f)));
    // sx = Mathf.RoundToInt((Rotation.LookRotation(new Position(1f, 0f, 0f)) * new Position(0f, 0f, -2f)).X);
    let start = add(&mut g, Op::PlayStarts, "");
    let turn1 = add(&mut g, Op::Turn, "");
    set_pin(&mut g, turn1, 3, Value::Number(90.0));
    let turn2 = add(&mut g, Op::Turn, "");
    set_pin(&mut g, turn2, 2, Value::Number(30.0));
    let grow = add(&mut g, Op::SetSize, "");
    set_pin(&mut g, grow, 2, Value::Number(2.0));
    link(&mut g, start, 0, turn1, 0);
    link(&mut g, turn1, 0, turn2, 0);
    link(&mut g, turn2, 0, grow, 0);
    let mut last = grow;
    let mut then = |g: &mut Graph<LogicNode>, name: &str, from: NodeId, pin: usize| {
        let set = add(g, Op::SetVariable, name);
        link(g, last, 0, set, 0);
        link(g, from, pin, set, 1);
        last = set;
    };
    let rot = add(&mut g, Op::RotationOf, "");
    let angles = add(&mut g, Op::RotationAngles, "");
    link(&mut g, rot, 0, angles, 0);
    let parts = add(&mut g, Op::PositionParts, "");
    link(&mut g, angles, 0, parts, 0);
    for (name, pin) in [("ax", 0), ("ay", 1)] {
        let r = add(&mut g, Op::RoundToInt, "");
        link(&mut g, parts, pin, r, 0);
        then(&mut g, name, r, 0);
    }
    let dirs = add(&mut g, Op::Directions, "");
    let fparts = add(&mut g, Op::PositionParts, "");
    link(&mut g, dirs, 0, fparts, 0);
    for (name, pin) in [("fx", 0), ("fy", 1)] {
        let times = add(&mut g, Op::Multiply, "");
        set_pin(&mut g, times, 1, Value::Number(1000.0));
        link(&mut g, fparts, pin, times, 0);
        let r = add(&mut g, Op::RoundToInt, "");
        link(&mut g, times, 0, r, 0);
        then(&mut g, name, r, 0);
    }
    let size = add(&mut g, Op::SizeOf, "");
    then(&mut g, "size", size, 0);
    let all = add(&mut g, Op::EveryCopyOf, "door");
    let count = add(&mut g, Op::ListCount, "");
    link(&mut g, all, 0, count, 0);
    then(&mut g, "n", count, 0);
    let found = add(&mut g, Op::FindByName, "door");
    let name = add(&mut g, Op::NameOf, "");
    link(&mut g, found, 0, name, 0);
    then(&mut g, "nm", name, 0);
    let rot2 = add(&mut g, Op::RotationOf, "");
    let yaw = add(&mut g, Op::MakeRotation, "");
    set_pin(&mut g, yaw, 1, Value::Number(90.0));
    let tilt = add(&mut g, Op::MakeRotation, "");
    set_pin(&mut g, tilt, 0, Value::Number(30.0));
    let both = add(&mut g, Op::CombineRotations, "");
    link(&mut g, yaw, 0, both, 0);
    link(&mut g, tilt, 0, both, 1);
    let same = add(&mut g, Op::IsEqual, "");
    link(&mut g, rot2, 0, same, 0);
    link(&mut g, both, 0, same, 1);
    then(&mut g, "same", same, 0);
    let face = add(&mut g, Op::LookRotation, "");
    set_pin(&mut g, face, 0, Value::Position([1.0, 0.0, 0.0]));
    let spot = add(&mut g, Op::TurnPosition, "");
    set_pin(&mut g, spot, 1, Value::Position([0.0, 0.0, -2.0]));
    link(&mut g, face, 0, spot, 0);
    let sparts = add(&mut g, Op::PositionParts, "");
    link(&mut g, spot, 0, sparts, 0);
    let sr = add(&mut g, Op::RoundToInt, "");
    link(&mut g, sparts, 0, sr, 0);
    then(&mut g, "sx", sr, 0);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(
        &mut g,
        Op::TextWithValues,
        "{ax} {ay} {fx} {fy} {size} {n} {nm} {same} {sx}",
    );
    link(&mut g, text, 0, show, 1);
    link(&mut g, last, 0, show, 0);
    let mut fields: Vec<Field> = ["ax", "ay", "fx", "fy", "n", "sx"]
        .into_iter()
        .map(|n| Field::new(n, PinKind::Int))
        .collect();
    fields.push(Field::new("size", PinKind::Number));
    fields.push(Field::new("nm", PinKind::Text));
    fields.push(Field::new("same", PinKind::YesNo));
    let graph = Behaviour {
        name: "Turning".into(),
        graph: g,
        fields,
        ..Behaviour::default()
    };
    assert!(
        tf_logic::check(&graph).is_empty(),
        "{:?}",
        tf_logic::check(&graph)
    );
    let source = csharp::text(&graph);
    let script = Behaviour::script("Turning", source.clone());
    let want = "30 90 -866 500 2 1 door True 2";
    let (graph_game, _) = play(&on_door(graph), 3);
    assert_eq!(graph_game.shown_text(), Some(want), "{source}");
    if !have_dotnet() {
        return;
    }
    let (script_game, _) = play(&on_door(script), 3);
    assert_eq!(script_game.shown_text(), Some(want), "{source}");
}

#[test]
fn copies_and_attaching_run_the_same_in_csharp() {
    use tf_logic::{Field, PinKind};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set_pin = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    // if (!copied) { copied = true; Thing copy = Instantiate(Me, new Position(20, 0, 10), Rotation.Identity);
    //   made = copy; AttachTo(made, Me); Turn(Me, 0, 90, 0); await Wait(0.1f);
    //   ShowText($"{FindAll("door").Count} {NameOf(made)} {NameOf(ParentOf(made))} {x} {z}"); }
    // The copy has copied = true too, as fields are copied, so it makes no copy of its own.
    let start = add(&mut g, Op::PlayStarts, "");
    let copied = add(&mut g, Op::GetVariable, "copied");
    let not = add(&mut g, Op::Not, "");
    link(&mut g, copied, 0, not, 0);
    let branch = add(&mut g, Op::If, "");
    link(&mut g, start, 0, branch, 0);
    link(&mut g, not, 0, branch, 1);
    let mark = add(&mut g, Op::SetVariable, "copied");
    set_pin(&mut g, mark, 1, Value::YesNo(true));
    link(&mut g, branch, 0, mark, 0);
    let copy = add(&mut g, Op::MakeCopy, "");
    set_pin(&mut g, copy, 2, Value::Position([20.0, 0.0, 10.0]));
    link(&mut g, mark, 0, copy, 0);
    let keep = add(&mut g, Op::SetVariable, "made");
    link(&mut g, copy, 0, keep, 0);
    link(&mut g, copy, 1, keep, 1);
    let made = add(&mut g, Op::GetVariable, "made");
    let attach = add(&mut g, Op::AttachTo, "");
    link(&mut g, keep, 0, attach, 0);
    link(&mut g, made, 0, attach, 1);
    let me = add(&mut g, Op::Me, "");
    link(&mut g, me, 0, attach, 2);
    let turn = add(&mut g, Op::Turn, "");
    set_pin(&mut g, turn, 3, Value::Number(90.0));
    link(&mut g, attach, 0, turn, 0);
    let wait = add(&mut g, Op::Wait, "");
    set_pin(&mut g, wait, 1, Value::Number(0.1));
    link(&mut g, turn, 0, wait, 0);
    let mut last = wait;
    let mut then = |g: &mut Graph<LogicNode>, name: &str, from: NodeId, pin: usize| {
        let set = add(g, Op::SetVariable, name);
        link(g, last, 0, set, 0);
        link(g, from, pin, set, 1);
        last = set;
    };
    let all = add(&mut g, Op::EveryCopyOf, "door");
    let count = add(&mut g, Op::ListCount, "");
    link(&mut g, all, 0, count, 0);
    then(&mut g, "n", count, 0);
    let name = add(&mut g, Op::NameOf, "");
    link(&mut g, made, 0, name, 0);
    then(&mut g, "nm", name, 0);
    let parent = add(&mut g, Op::ParentOf, "");
    link(&mut g, made, 0, parent, 0);
    let pname = add(&mut g, Op::NameOf, "");
    link(&mut g, parent, 0, pname, 0);
    then(&mut g, "pn", pname, 0);
    let at = add(&mut g, Op::PositionOf, "");
    link(&mut g, made, 0, at, 0);
    let parts = add(&mut g, Op::PositionParts, "");
    link(&mut g, at, 0, parts, 0);
    for (name, pin) in [("x", 0), ("z", 2)] {
        let r = add(&mut g, Op::RoundToInt, "");
        link(&mut g, parts, pin, r, 0);
        then(&mut g, name, r, 0);
    }
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{n} {nm} {pn} {x} {z}");
    link(&mut g, text, 0, show, 1);
    link(&mut g, last, 0, show, 0);
    let graph = Behaviour {
        name: "Copier".into(),
        graph: g,
        fields: vec![
            Field::new("copied", PinKind::YesNo),
            Field::new("made", PinKind::Thing),
            Field::new("n", PinKind::Int),
            Field::new("nm", PinKind::Text),
            Field::new("pn", PinKind::Text),
            Field::new("x", PinKind::Int),
            Field::new("z", PinKind::Int),
        ],
        ..Behaviour::default()
    };
    assert!(
        tf_logic::check(&graph).is_empty(),
        "{:?}",
        tf_logic::check(&graph)
    );
    let source = csharp::text(&graph);
    let script = Behaviour::script("Copier", source.clone());
    // The copy sat 10 m along X from the door; the door turned a quarter
    // turn to the left, so the copy went round to 10 m along -Z.
    let want = "2 door copy 1 door 10 0";
    let (graph_game, _) = play(&on_door(graph), 12);
    assert_eq!(graph_game.shown_text(), Some(want), "{source}");
    if !have_dotnet() {
        return;
    }
    let (script_game, _) = play(&on_door(script), 12);
    assert_eq!(script_game.shown_text(), Some(want), "{source}");
}

#[test]
fn reaching_another_behaviours_fields_runs_the_same_in_csharp() {
    use tf_logic::{Field, PinKind, SCENE};
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set_pin = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    let reach = |g: &mut Graph<LogicNode>, op: Op, field: &str| {
        let mut n = LogicNode::new(op);
        n.name = "Enemy".into();
        n.member = field.into();
        g.add(n, [0.0, 0.0])
    };
    // On the door: public int health = 10; public static int alive = 0;
    // void WhenPlayStarts() { alive += 1; }
    let mut g: Graph<LogicNode> = Graph::new();
    let start = add(&mut g, Op::PlayStarts, "");
    let up = add(&mut g, Op::ChangeVariable, "alive");
    set_pin(&mut g, up, 1, Value::Int(1));
    link(&mut g, start, 0, up, 0);
    let mut health = Field::new("health", PinKind::Int);
    health.start = Value::Int(10);
    health.public = true;
    let mut alive = Field::new("alive", PinKind::Int);
    alive.public = true;
    alive.shared = true;
    let enemy = Behaviour {
        name: "Enemy".into(),
        graph: g,
        fields: vec![health, alive],
        ..Behaviour::default()
    };
    // The scene: await Wait(0.1f);
    // Find("door").Get<Enemy>().health = Find("door").Get<Enemy>().health - 3;
    // ShowText($"{Find("door").Get<Enemy>().health} {Enemy.alive}");
    let mut g: Graph<LogicNode> = Graph::new();
    let start = add(&mut g, Op::PlayStarts, "");
    let wait = add(&mut g, Op::Wait, "");
    set_pin(&mut g, wait, 1, Value::Number(0.1));
    link(&mut g, start, 0, wait, 0);
    let door = add(&mut g, Op::FindByName, "door");
    let read = reach(&mut g, Op::FieldOf, "health");
    link(&mut g, door, 0, read, 0);
    let less = add(&mut g, Op::Subtract, "");
    set_pin(&mut g, less, 1, Value::Int(3));
    link(&mut g, read, 0, less, 0);
    let set = reach(&mut g, Op::SetFieldOf, "health");
    link(&mut g, wait, 0, set, 0);
    link(&mut g, door, 0, set, 1);
    link(&mut g, less, 0, set, 2);
    let mut last = set;
    for (field, from) in [("seen", "health"), ("count", "alive")] {
        let r = reach(&mut g, Op::FieldOf, from);
        if from == "health" {
            link(&mut g, door, 0, r, 0);
        }
        let keep = add(&mut g, Op::SetVariable, field);
        link(&mut g, last, 0, keep, 0);
        link(&mut g, r, 0, keep, 1);
        last = keep;
    }
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{seen} {count}");
    link(&mut g, text, 0, show, 1);
    link(&mut g, last, 0, show, 0);
    let hitter = Behaviour {
        name: "Hitter".into(),
        graph: g,
        fields: vec![
            Field::new("seen", PinKind::Int),
            Field::new("count", PinKind::Int),
        ],
        ..Behaviour::default()
    };
    let mut graphs = Behaviours::from([
        (DOOR.to_string(), vec![enemy]),
        (SCENE.to_string(), vec![hitter]),
    ]);
    tf_logic::link_scene(&mut graphs);
    for b in graphs.values().flatten() {
        assert!(tf_logic::check(b).is_empty(), "{:?}", tf_logic::check(b));
        assert!(tf_logic::scene_issues(&graphs, b).is_empty());
    }
    let want = "7 1";
    let (graph_game, _) = play(&graphs, 12);
    assert_eq!(graph_game.shown_text(), Some(want));
    if !have_dotnet() {
        return;
    }
    let scripts: Behaviours = graphs
        .iter()
        .map(|(k, l)| {
            (
                k.clone(),
                l.iter()
                    .map(|b| Behaviour::script(&b.name, csharp::text(b)))
                    .collect(),
            )
        })
        .collect();
    let (script_game, _) = play(&scripts, 12);
    let sources: Vec<String> = graphs.values().flatten().map(csharp::text).collect();
    assert_eq!(script_game.shown_text(), Some(want), "{sources:#?}");
}

#[test]
fn calling_another_behaviours_method_and_messaging_one_thing_runs_the_same_in_csharp() {
    use tf_logic::{Field, MethodDef, Param, PinKind, SCENE};
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set_pin = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    let amount = || Param {
        name: "amount".into(),
        kind: PinKind::Int,
    };
    // On the door: public int health = 10; public float hits;
    // public int TakeDamage(int amount) { health += (0 - amount); return health; }
    // When the message Hit arrives: hits += value;
    let mut g: Graph<LogicNode> = Graph::new();
    let m = add(&mut g, Op::Method, "TakeDamage");
    let less = add(&mut g, Op::Subtract, "");
    let down = add(&mut g, Op::ChangeVariable, "health");
    let health = add(&mut g, Op::GetVariable, "health");
    let ret = add(&mut g, Op::Return, "TakeDamage");
    let hit = add(&mut g, Op::MessageArrives, "Hit");
    let more = add(&mut g, Op::ChangeVariable, "hits");
    let mut hp = Field::new("health", PinKind::Int);
    hp.start = Value::Int(10);
    hp.public = true;
    let mut hits = Field::new("hits", PinKind::Number);
    hits.public = true;
    let mut enemy = Behaviour {
        name: "Enemy".into(),
        graph: g,
        fields: vec![hp, hits],
        methods: vec![MethodDef {
            public: true,
            name: "TakeDamage".into(),
            params: vec![amount()],
            returns: Some(PinKind::Int),
        }],
        ..Behaviour::default()
    };
    enemy.sync_boxes();
    let g = &mut enemy.graph;
    set_pin(g, less, 0, Value::Int(0));
    link(g, m, 0, down, 0);
    link(g, m, 1, less, 1);
    link(g, less, 0, down, 1);
    link(g, down, 0, ret, 0);
    link(g, health, 0, ret, 1);
    link(g, hit, 0, more, 0);
    link(g, hit, 1, more, 1);
    // The scene: left = Find("door").Get<Enemy>().TakeDamage(3);
    // Find("door").SendMessage("Hit", 2.5f); await Wait(0.1f);
    // seen = Find("door").Get<Enemy>().hits; ShowText($"{left} {seen}");
    let mut g: Graph<LogicNode> = Graph::new();
    let start = add(&mut g, Op::PlayStarts, "");
    let door = add(&mut g, Op::FindByName, "door");
    let mut c = LogicNode::new(Op::CallOn);
    c.name = "Enemy".into();
    c.member = "TakeDamage".into();
    let call = g.add(c, [0.0, 0.0]);
    let left = add(&mut g, Op::SetVariable, "left");
    let send = add(&mut g, Op::SendMessageTo, "Hit");
    let wait = add(&mut g, Op::Wait, "");
    let mut r = LogicNode::new(Op::FieldOf);
    r.name = "Enemy".into();
    r.member = "hits".into();
    let read = g.add(r, [0.0, 0.0]);
    let seen = add(&mut g, Op::SetVariable, "seen");
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{left} {seen}");
    let hitter = Behaviour {
        name: "Hitter".into(),
        graph: g,
        fields: vec![
            Field::new("left", PinKind::Int),
            Field::new("seen", PinKind::Number),
        ],
        ..Behaviour::default()
    };
    let mut graphs = Behaviours::from([
        (DOOR.to_string(), vec![enemy]),
        (SCENE.to_string(), vec![hitter]),
    ]);
    // Call on takes its pins (amount, Result) from TakeDamage.
    tf_logic::link_scene(&mut graphs);
    let g = &mut graphs.get_mut(SCENE).unwrap()[0].graph;
    set_pin(g, call, 2, Value::Int(3));
    set_pin(g, send, 2, Value::Number(2.5));
    set_pin(g, wait, 1, Value::Number(0.1));
    link(g, start, 0, call, 0);
    link(g, door, 0, call, 1);
    link(g, call, 0, left, 0);
    link(g, call, 1, left, 1);
    link(g, left, 0, send, 0);
    link(g, door, 0, send, 1);
    link(g, send, 0, wait, 0);
    link(g, wait, 0, seen, 0);
    link(g, door, 0, read, 0);
    link(g, read, 0, seen, 1);
    link(g, seen, 0, show, 0);
    link(g, text, 0, show, 1);
    for b in graphs.values().flatten() {
        assert!(tf_logic::check(b).is_empty(), "{:?}", tf_logic::check(b));
        assert!(tf_logic::scene_issues(&graphs, b).is_empty());
    }
    let want = "7 2.5";
    let (graph_game, _) = play(&graphs, 12);
    assert_eq!(graph_game.shown_text(), Some(want));
    if !have_dotnet() {
        return;
    }
    let scripts: Behaviours = graphs
        .iter()
        .map(|(k, l)| {
            (
                k.clone(),
                l.iter()
                    .map(|b| Behaviour::script(&b.name, csharp::text(b)))
                    .collect(),
            )
        })
        .collect();
    let (script_game, _) = play(&scripts, 12);
    let sources: Vec<String> = graphs.values().flatten().map(csharp::text).collect();
    assert_eq!(script_game.shown_text(), Some(want), "{sources:#?}");
}

#[test]
fn keys_the_mouse_and_axes_read_the_same_in_csharp() {
    use tf_logic::input::Pointer;
    use tf_logic::{Field, KeyChange, PinKind, SCENE};
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // void EveryStep(float seconds) {
    //   h = Input.GetAxis("Horizontal"); held = Input.GetKey(KeyCode.D);
    //   mx += Input.GetAxis("Mouse X"); presses += Input.GetKeyDown(KeyCode.Space) ? 1 : 0;
    //   fire = Input.GetButton("Fire1"); at = (Vector2)Input.mousePosition;
    //   ShowText($"{h} {easing} {held} {mx} {presses} {fire} {at}");
    // }
    let mut g: Graph<LogicNode> = Graph::new();
    let every = add(&mut g, Op::EveryStep, "");
    let mut last = every;
    let mut then = |g: &mut Graph<LogicNode>, op: Op, field: &str, value: NodeId| {
        let set = add(g, op, field);
        link(g, last, 0, set, 0);
        link(g, value, 0, set, 1);
        last = set;
    };
    let h = add(&mut g, Op::Axis, "Horizontal");
    then(&mut g, Op::SetVariable, "h", h);
    // easing += h < 1 ? 1 : 0: how many steps Horizontal took to reach 1.
    let less = add(&mut g, Op::IsLess, "");
    g.node_mut(less).unwrap().kind.values[1] = Some(Value::Number(1.0));
    link(&mut g, h, 0, less, 0);
    let count = add(&mut g, Op::PickOne, "");
    g.node_mut(count).unwrap().kind.ty = Some(PinKind::Int);
    g.node_mut(count).unwrap().kind.values[1] = Some(Value::Int(1));
    g.node_mut(count).unwrap().kind.values[2] = Some(Value::Int(0));
    link(&mut g, less, 0, count, 0);
    then(&mut g, Op::ChangeVariable, "easing", count);
    let held = add(&mut g, Op::IsKeyHeld, "D");
    then(&mut g, Op::SetVariable, "held", held);
    let mx = add(&mut g, Op::Axis, "Mouse X");
    then(&mut g, Op::ChangeVariable, "mx", mx);
    let down = add(&mut g, Op::KeyWentDown, "Space");
    let pick = add(&mut g, Op::PickOne, "");
    g.node_mut(pick).unwrap().kind.ty = Some(PinKind::Int);
    g.node_mut(pick).unwrap().kind.values[1] = Some(Value::Int(1));
    g.node_mut(pick).unwrap().kind.values[2] = Some(Value::Int(0));
    link(&mut g, down, 0, pick, 0);
    then(&mut g, Op::ChangeVariable, "presses", pick);
    let fire = add(&mut g, Op::IsInputButtonHeld, "Fire1");
    then(&mut g, Op::SetVariable, "fire", fire);
    let at = add(&mut g, Op::MousePosition, "");
    then(&mut g, Op::SetVariable, "at", at);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(
        &mut g,
        Op::TextWithValues,
        "{h} {easing} {held} {mx} {presses} {fire} {at}",
    );
    link(&mut g, last, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let player = Behaviour {
        name: "Controls".into(),
        graph: g,
        fields: vec![
            Field::new("h", PinKind::Number),
            Field::new("easing", PinKind::Int),
            Field::new("held", PinKind::YesNo),
            Field::new("mx", PinKind::Number),
            Field::new("presses", PinKind::Int),
            Field::new("fire", PinKind::YesNo),
            Field::new("at", PinKind::Vector2),
        ],
        ..Behaviour::default()
    };
    assert!(
        tf_logic::check(&player).is_empty(),
        "{:?}",
        tf_logic::check(&player)
    );
    let cs = csharp::text(&player);
    for want in [
        "Input.GetAxis(\"Horizontal\")",
        "Input.GetKey(KeyCode.D)",
        "Input.GetKeyDown(KeyCode.Space)",
        "Input.GetButton(\"Fire1\")",
        "((Vector2)Input.mousePosition)",
    ] {
        assert!(cs.contains(want), "missing {want} in\n{cs}");
    }
    // 24 steps: D, Space and the left mouse button go down on the first, with
    // the mouse at (100, 50) moved 4 pixels right; Space comes up on the fifth.
    let run = |mut game: Game| {
        for n in 0..24 {
            let keys: Vec<KeyChange> = match n {
                0 => ["D", "Space", "Mouse0"]
                    .map(|k| KeyChange::Pressed(k.into()))
                    .to_vec(),
                4 => vec![KeyChange::Released("Space".into())],
                _ => Vec::new(),
            };
            if n == 0 {
                game.point(Pointer {
                    position: Some(tf_core::glam::Vec2::new(100.0, 50.0)),
                    moved: tf_core::glam::Vec2::new(4.0, 0.0),
                    wheel: 0.0,
                });
            }
            game.frame(1.0 / 60.0, &Actions::default(), &keys);
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        game.shown_text().map(str::to_owned)
    };
    let graphs = Behaviours::from([(SCENE.to_string(), vec![player.clone()])]);
    // Horizontal eases 0.05 a step, so it is below 1 for 19 steps.
    let want = "1 19 True 0.4 1 True (100.00, 50.00)";
    assert_eq!(run(Game::new(world(), &graphs)).as_deref(), Some(want));
    if !have_dotnet() {
        return;
    }
    let scripts = Behaviours::from([(
        SCENE.to_string(),
        vec![Behaviour::script(&player.name, cs.clone())],
    )]);
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game).as_deref(), Some(want), "{cs}");
}

#[test]
fn your_own_controls_read_the_same_in_csharp() {
    use tf_logic::input::Control;
    use tf_logic::{Field, KeyChange, PinKind, SCENE};
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // void EveryStep(float seconds) {
    //   shots += Input.GetButtonDown("Shoot") ? 1 : 0;
    //   easing += Input.GetAxis("Throttle") > -1 ? 1 : 0;
    //   jump = Input.GetButton("Jump");
    //   ShowText($"{shots} {easing} {jump}");
    // }
    let mut g: Graph<LogicNode> = Graph::new();
    let every = add(&mut g, Op::EveryStep, "");
    let count = |g: &mut Graph<LogicNode>, yes: NodeId| {
        let pick = add(g, Op::PickOne, "");
        let k = &mut g.node_mut(pick).unwrap().kind;
        k.ty = Some(PinKind::Int);
        k.values[1] = Some(Value::Int(1));
        k.values[2] = Some(Value::Int(0));
        link(g, yes, 0, pick, 0);
        pick
    };
    let shot = add(&mut g, Op::InputButtonWentDown, "Shoot");
    let shots = count(&mut g, shot);
    let more = add(&mut g, Op::ChangeVariable, "shots");
    link(&mut g, every, 0, more, 0);
    link(&mut g, shots, 0, more, 1);
    let axis = add(&mut g, Op::Axis, "Throttle");
    let above = add(&mut g, Op::IsMore, "");
    g.node_mut(above).unwrap().kind.values[1] = Some(Value::Number(-1.0));
    link(&mut g, axis, 0, above, 0);
    let steps = count(&mut g, above);
    let ease = add(&mut g, Op::ChangeVariable, "easing");
    link(&mut g, more, 0, ease, 0);
    link(&mut g, steps, 0, ease, 1);
    let jump = add(&mut g, Op::IsInputButtonHeld, "Jump");
    let set = add(&mut g, Op::SetVariable, "jump");
    link(&mut g, ease, 0, set, 0);
    link(&mut g, jump, 0, set, 1);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{shots} {easing} {jump}");
    link(&mut g, set, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let b = Behaviour {
        name: "Ship".into(),
        graph: g,
        fields: vec![
            Field::new("shots", PinKind::Int),
            Field::new("easing", PinKind::Int),
            Field::new("jump", PinKind::YesNo),
        ],
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    // Shoot is F or the left mouse button; Throttle is an axis on W and S;
    // Jump is moved to J, so Space no longer presses it.
    let controls = vec![
        Control {
            name: "Shoot".into(),
            keys: vec!["F".into(), "Mouse0".into()],
            negative: vec![],
        },
        Control {
            name: "Throttle".into(),
            keys: vec!["W".into()],
            negative: vec!["S".into()],
        },
        Control {
            name: "Jump".into(),
            keys: vec!["J".into()],
            negative: vec![],
        },
    ];
    assert!(tf_logic::input::control_issues(&b, &controls).is_empty());
    let cs = csharp::text(&b);
    // 30 steps: S and Space held from the first; F pressed on 1 and 10,
    // the mouse on 20.
    let run = |mut game: Game| {
        game.set_controls(&controls);
        for n in 0..30 {
            let keys: Vec<KeyChange> = match n {
                0 => ["S", "Space", "F"]
                    .map(|k| KeyChange::Pressed(k.into()))
                    .to_vec(),
                5 => vec![KeyChange::Released("F".into())],
                9 => vec![KeyChange::Pressed("F".into())],
                19 => vec![KeyChange::Pressed("Mouse0".into())],
                _ => Vec::new(),
            };
            game.frame(1.0 / 60.0, &Actions::default(), &keys);
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        game.shown_text().map(str::to_owned)
    };
    let graphs = Behaviours::from([(SCENE.to_string(), vec![b.clone()])]);
    // Throttle eases to -1 in 20 steps, above -1 for the first 19.
    let want = "3 19 False";
    assert_eq!(run(Game::new(world(), &graphs)).as_deref(), Some(want));
    if !have_dotnet() {
        return;
    }
    let scripts = Behaviours::from([(
        SCENE.to_string(),
        vec![Behaviour::script(&b.name, cs.clone())],
    )]);
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game).as_deref(), Some(want), "{cs}");
}

#[test]
fn physics_boxes_run_the_same_in_csharp() {
    use tf_logic::{Field, PinKind, SCENE};
    // A 2 kg ball physics pushes, floating at (20, 10, 20), and a wall from
    // (40, 0, 30) to (41, 1, 31).
    let ball = Settings {
        moves: Moves::PushedByPhysics,
        weight_kg: 2.0,
        ..Settings::default()
    };
    let thing = |id: u64, name: &str, settings: Settings, at: Vec3| SceneThing {
        id,
        name: name.into(),
        key: format!("test:{name}"),
        shape: resolve(&settings, &cube(), &[]).ok(),
        settings,
        pose: Pose {
            position: at,
            rotation: Quat::IDENTITY,
        },
        scale: 1.0,
    };
    let world = || {
        PlayWorld::new(
            &PlayScene {
                ground: Ground::flat(65, 65, 1.0, 0.0),
                things: vec![
                    thing(1, "ball", ball, Vec3::new(20.0, 10.0, 20.0)),
                    thing(2, "wall", Settings::default(), Vec3::new(40.5, 0.0, 30.5)),
                ],
                start: Vec3::new(32.0, 1.7, 40.0),
                yaw: 0.0,
                pitch: 0.0,
                character: None,
            },
            PlayerKind::FreeCamera,
            PlayerSettings::default(),
        )
    };
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    // void WhenPlayStarts() {
    //   ball.Rigidbody.useGravity = false; ball.Rigidbody.AddForce((3, 0, 0), ForceMode.VelocityChange);
    //   bool rayHit = Physics.Raycast((40.5, 5, 30.5), (0, -1, 0), out RaycastHit rayInfo, 10f);
    //   far = rayInfo.distance; near = Physics.OverlapSphere((30, 5, 25), 15f).Count;
    //   await Wait(0.5f); fast = (int)ball.Rigidbody.linearVelocity.X;
    //   ShowText($"{far} {near} {fast}");
    // }
    let mut g: Graph<LogicNode> = Graph::new();
    let start = add(&mut g, Op::PlayStarts, "");
    let ball = add(&mut g, Op::FindByName, "ball");
    let off = add(&mut g, Op::UseGravity, "");
    set(&mut g, off, 2, Value::YesNo(false));
    let push = add(&mut g, Op::AddForce, "VelocityChange");
    set(&mut g, push, 2, Value::Position([3.0, 0.0, 0.0]));
    link(&mut g, start, 0, off, 0);
    link(&mut g, ball, 0, off, 1);
    link(&mut g, off, 0, push, 0);
    link(&mut g, ball, 0, push, 1);
    let ray = add(&mut g, Op::CastRay, "");
    set(&mut g, ray, 1, Value::Position([40.5, 5.0, 30.5]));
    set(&mut g, ray, 2, Value::Position([0.0, -1.0, 0.0]));
    set(&mut g, ray, 3, Value::Number(10.0));
    link(&mut g, push, 0, ray, 0);
    let far = add(&mut g, Op::SetVariable, "far");
    link(&mut g, ray, 0, far, 0);
    link(&mut g, ray, 5, far, 1);
    let near = add(&mut g, Op::ThingsNear, "");
    set(&mut g, near, 0, Value::Position([30.0, 5.0, 25.0]));
    set(&mut g, near, 1, Value::Number(15.0));
    let count = add(&mut g, Op::ListCount, "");
    link(&mut g, near, 0, count, 0);
    let keep = add(&mut g, Op::SetVariable, "near");
    link(&mut g, far, 0, keep, 0);
    link(&mut g, count, 0, keep, 1);
    let wait = add(&mut g, Op::Wait, "");
    set(&mut g, wait, 1, Value::Number(0.5));
    link(&mut g, keep, 0, wait, 0);
    let v = add(&mut g, Op::VelocityOf, "");
    link(&mut g, ball, 0, v, 0);
    let parts = add(&mut g, Op::PositionParts, "");
    link(&mut g, v, 0, parts, 0);
    let int = add(&mut g, Op::ToInt, "");
    link(&mut g, parts, 0, int, 0);
    let fast = add(&mut g, Op::SetVariable, "fast");
    link(&mut g, wait, 0, fast, 0);
    link(&mut g, int, 0, fast, 1);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{far} {near} {fast}");
    link(&mut g, fast, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let b = Behaviour {
        name: "Physicist".into(),
        graph: g,
        fields: vec![
            Field::new("far", PinKind::Number),
            Field::new("near", PinKind::Int),
            Field::new("fast", PinKind::Int),
        ],
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let graphs = Behaviours::from([(SCENE.to_string(), vec![b.clone()])]);
    let run = |mut game: Game| {
        for _ in 0..40 {
            game.step_once(&Actions::default());
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        game.shown_text().map(str::to_owned)
    };
    let want = "4 2 3";
    assert_eq!(run(Game::new(world(), &graphs)).as_deref(), Some(want));
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    let scripts = Behaviours::from([(
        SCENE.to_string(),
        vec![Behaviour::script(&b.name, cs.clone())],
    )]);
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game).as_deref(), Some(want), "{cs}");
}

/// A ball bounced off the ground by its own rules: how hard it landed,
/// which way the ground faced and how often it left, alike in C#.
#[test]
fn touches_and_stopping_touching_run_the_same_in_csharp() {
    use tf_logic::{Field, PinKind};
    let ball = Settings {
        moves: Moves::PushedByPhysics,
        bounce: 0.0,
        ..Settings::default()
    };
    let world = || {
        PlayWorld::new(
            &PlayScene {
                ground: Ground::flat(65, 65, 1.0, 0.0),
                things: vec![SceneThing {
                    id: 1,
                    name: "ball".into(),
                    key: "test:ball".into(),
                    shape: resolve(&ball, &cube(), &[]).ok(),
                    settings: ball,
                    pose: Pose {
                        position: Vec3::new(20.0, 3.0, 20.0),
                        rotation: Quat::IDENTITY,
                    },
                    scale: 1.0,
                }],
                start: Vec3::new(32.0, 1.7, 40.0),
                yaw: 0.0,
                pitch: 0.0,
                character: None,
            },
            PlayerKind::FreeCamera,
            PlayerSettings::default(),
        )
    };
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // void WhenSomethingTouches(Thing other, Touch touch) {
    //   hard = (int)touch.speed; up = (int)touch.normal.Y;
    //   Me.Rigidbody.linearVelocity = (0, 5, 0); ShowText(...);
    // }
    // void WhenSomethingStopsTouching(Thing other) { lifts += 1; }
    let mut g: Graph<LogicNode> = Graph::new();
    let touches = add(&mut g, Op::SomethingTouches, "");
    let speed = add(&mut g, Op::ToInt, "");
    link(&mut g, touches, 4, speed, 0);
    let hard = add(&mut g, Op::SetVariable, "hard");
    link(&mut g, touches, 0, hard, 0);
    link(&mut g, speed, 0, hard, 1);
    let parts = add(&mut g, Op::PositionParts, "");
    link(&mut g, touches, 3, parts, 0);
    let normal_y = add(&mut g, Op::ToInt, "");
    link(&mut g, parts, 1, normal_y, 0);
    let up = add(&mut g, Op::SetVariable, "up");
    link(&mut g, hard, 0, up, 0);
    link(&mut g, normal_y, 0, up, 1);
    let me = add(&mut g, Op::Me, "");
    let throw = add(&mut g, Op::SetVelocity, "");
    g.node_mut(throw).unwrap().kind.values[2] = Some(Value::Position([0.0, 5.0, 0.0]));
    link(&mut g, up, 0, throw, 0);
    link(&mut g, me, 0, throw, 1);
    let leaves = add(&mut g, Op::SomethingStopsTouching, "");
    let lifts = add(&mut g, Op::ChangeVariable, "lifts");
    g.node_mut(lifts).unwrap().kind.values[1] = Some(Value::Int(1));
    link(&mut g, leaves, 0, lifts, 0);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{hard} {up} {lifts}");
    link(&mut g, lifts, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let b = Behaviour {
        name: "Bouncer".into(),
        graph: g,
        fields: vec![
            Field::new("hard", PinKind::Int),
            Field::new("up", PinKind::Int),
            Field::new("lifts", PinKind::Int),
        ],
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        for _ in 0..200 {
            game.step_once(&Actions::default());
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        game.shown_text().map(str::to_owned)
    };
    let graphs = Behaviours::from([("test:ball".to_string(), vec![b.clone()])]);
    let got = run(Game::new(world(), &graphs));
    // Dropped 2.5 m it lands at about 7 m/s, then each throw brings it
    // back at 5; the ground faces straight up; it left more than once.
    let got = got.expect("text shown");
    let n: Vec<i32> = got.split(' ').map(|w| w.parse().unwrap()).collect();
    assert!((4..=5).contains(&n[0]) && n[1] == 1 && n[2] >= 2, "{got}");
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    assert!(
        cs.contains("WhenSomethingTouches(Thing other, Touch touch)"),
        "{cs}"
    );
    let scripts = Behaviours::from([(
        "test:ball".to_string(),
        vec![Behaviour::script(&b.name, cs.clone())],
    )]);
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game), Some(got), "{cs}");
}

/// Layers: a crate on its own layer that a ray told to look at Default
/// passes, then moved to Default and hit; alike in C#.
#[test]
fn layers_run_the_same_in_csharp() {
    use tf_logic::{Field, Layers, PinKind, SCENE};
    let crate_settings = Settings {
        layer: 8,
        ..Settings::default()
    };
    let world = || {
        let mut w = PlayWorld::new(
            &PlayScene {
                ground: Ground::flat(65, 65, 1.0, 0.0),
                things: vec![SceneThing {
                    id: 1,
                    name: "crate".into(),
                    key: "test:crate".into(),
                    shape: resolve(&crate_settings, &cube(), &[]).ok(),
                    settings: crate_settings,
                    pose: Pose {
                        position: Vec3::new(20.0, 0.0, 20.0),
                        rotation: Quat::IDENTITY,
                    },
                    scale: 1.0,
                }],
                start: Vec3::new(32.0, 1.7, 40.0),
                yaw: 0.0,
                pitch: 0.0,
                character: None,
            },
            PlayerKind::FreeCamera,
            PlayerSettings::default(),
        );
        let mut layers = Layers::default();
        layers.names[8] = "Crate".into();
        w.set_layers(&layers);
        w
    };
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    // void WhenPlayStarts() {
    //   was = crate.layer;
    //   bool rayHit = Physics.Raycast((20, 5, 20), (0, -1, 0), out RaycastHit rayInfo, 10f, LayerMask.GetMask("Default"));
    //   first = (int)rayInfo.distance;
    //   crate.layer = LayerMask.NameToLayer("Default"); await Wait(0.1f);
    //   bool ray2Hit = Physics.Raycast(..., 10f); second = (int)ray2Info.distance;
    //   ShowText($"{was} {first} {second}");
    // }
    let mut g: Graph<LogicNode> = Graph::new();
    let start = add(&mut g, Op::PlayStarts, "");
    let crate_ = add(&mut g, Op::FindByName, "crate");
    let layer_of = add(&mut g, Op::LayerOf, "");
    link(&mut g, crate_, 0, layer_of, 0);
    let was = add(&mut g, Op::SetVariable, "was");
    link(&mut g, start, 0, was, 0);
    link(&mut g, layer_of, 0, was, 1);
    let mask = add(&mut g, Op::LayerMask, "Default");
    let ray = add(&mut g, Op::CastRay, "");
    set(&mut g, ray, 1, Value::Position([20.0, 5.0, 20.0]));
    set(&mut g, ray, 2, Value::Position([0.0, -1.0, 0.0]));
    set(&mut g, ray, 3, Value::Number(10.0));
    link(&mut g, was, 0, ray, 0);
    link(&mut g, mask, 0, ray, 4);
    let d1 = add(&mut g, Op::ToInt, "");
    link(&mut g, ray, 5, d1, 0);
    let first = add(&mut g, Op::SetVariable, "first");
    link(&mut g, ray, 0, first, 0);
    link(&mut g, d1, 0, first, 1);
    let default = add(&mut g, Op::LayerNamed, "Default");
    let move_it = add(&mut g, Op::SetLayer, "");
    link(&mut g, first, 0, move_it, 0);
    link(&mut g, crate_, 0, move_it, 1);
    link(&mut g, default, 0, move_it, 2);
    let wait = add(&mut g, Op::Wait, "");
    set(&mut g, wait, 1, Value::Number(0.1));
    link(&mut g, move_it, 0, wait, 0);
    let ray2 = add(&mut g, Op::CastRay, "");
    set(&mut g, ray2, 1, Value::Position([20.0, 5.0, 20.0]));
    set(&mut g, ray2, 2, Value::Position([0.0, -1.0, 0.0]));
    set(&mut g, ray2, 3, Value::Number(10.0));
    link(&mut g, wait, 0, ray2, 0);
    let d2 = add(&mut g, Op::ToInt, "");
    link(&mut g, ray2, 5, d2, 0);
    let second = add(&mut g, Op::SetVariable, "second");
    link(&mut g, ray2, 0, second, 0);
    link(&mut g, d2, 0, second, 1);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{was} {first} {second}");
    link(&mut g, second, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let b = Behaviour {
        name: "Layered".into(),
        graph: g,
        fields: vec![
            Field::new("was", PinKind::Int),
            Field::new("first", PinKind::Int),
            Field::new("second", PinKind::Int),
        ],
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        for _ in 0..30 {
            game.step_once(&Actions::default());
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        game.shown_text().map(str::to_owned)
    };
    let graphs = Behaviours::from([(SCENE.to_string(), vec![b.clone()])]);
    // On Crate it is passed: the ground, 5 m down. On Default: its top, 4 m.
    let want = "8 5 4";
    assert_eq!(run(Game::new(world(), &graphs)).as_deref(), Some(want));
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    assert!(cs.contains("LayerMask.GetMask(\"Default\")"), "{cs}");
    let scripts = Behaviours::from([(
        SCENE.to_string(),
        vec![Behaviour::script(&b.name, cs.clone())],
    )]);
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game).as_deref(), Some(want), "{cs}");
}

/// Every frame, After every step and Game speed: a pause on P that a key
/// read in Every frame lifts; alike in C#.
#[test]
fn frames_late_steps_and_game_speed_run_the_same_in_csharp() {
    use tf_logic::{Field, KeyChange, PinKind, SCENE};
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    // void EveryStep(float seconds) { steps += 1; }
    // void AfterEveryStep(float seconds) { seen = steps; ShowText(...); }
    // void EveryFrame(float seconds) { frames += 1; if (Input.GetKeyDown(KeyCode.R)) { Time.timeScale = 1f; resumed += 1; } }
    // void WhenKeyPressed(string key) { if (key == "P") Time.timeScale = 0f; }
    let mut g: Graph<LogicNode> = Graph::new();
    let every = add(&mut g, Op::EveryStep, "");
    let steps = add(&mut g, Op::ChangeVariable, "steps");
    set(&mut g, steps, 1, Value::Int(1));
    link(&mut g, every, 0, steps, 0);
    let late = add(&mut g, Op::AfterEveryStep, "");
    let read = add(&mut g, Op::GetVariable, "steps");
    let seen = add(&mut g, Op::SetVariable, "seen");
    link(&mut g, late, 0, seen, 0);
    link(&mut g, read, 0, seen, 1);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(
        &mut g,
        Op::TextWithValues,
        "{frames} {steps} {seen} {resumed}",
    );
    link(&mut g, seen, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let frame = add(&mut g, Op::EveryFrame, "");
    let frames = add(&mut g, Op::ChangeVariable, "frames");
    set(&mut g, frames, 1, Value::Int(1));
    link(&mut g, frame, 0, frames, 0);
    let r = add(&mut g, Op::KeyWentDown, "R");
    let iff = add(&mut g, Op::If, "");
    link(&mut g, frames, 0, iff, 0);
    link(&mut g, r, 0, iff, 1);
    let go = add(&mut g, Op::SetGameSpeed, "");
    set(&mut g, go, 1, Value::Number(1.0));
    link(&mut g, iff, 0, go, 0);
    let resumed = add(&mut g, Op::ChangeVariable, "resumed");
    set(&mut g, resumed, 1, Value::Int(1));
    link(&mut g, go, 0, resumed, 0);
    let p = add(&mut g, Op::KeyPressed, "P");
    let stop = add(&mut g, Op::SetGameSpeed, "");
    set(&mut g, stop, 1, Value::Number(0.0));
    link(&mut g, p, 0, stop, 0);
    let b = Behaviour {
        name: "Pauser".into(),
        graph: g,
        fields: ["steps", "seen", "frames", "resumed"]
            .into_iter()
            .map(|n| Field::new(n, PinKind::Int))
            .collect(),
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    // 120 frames a second for one second: P on frame 20, R on frame 80.
    let run = |mut game: Game| {
        for f in 0..120 {
            let keys = match f {
                20 => vec![KeyChange::Pressed("P".into())],
                21 => vec![KeyChange::Released("P".into())],
                80 => vec![KeyChange::Pressed("R".into())],
                81 => vec![KeyChange::Released("R".into())],
                _ => Vec::new(),
            };
            let out = game.frame(1.0 / 120.0, &Actions::default(), &keys);
            assert!(out.error.is_none(), "{:?}", out.error);
        }
        game.shown_text().map(str::to_owned)
    };
    let graphs = Behaviours::from([(SCENE.to_string(), vec![b.clone()])]);
    let got = run(Game::new(world(), &graphs)).expect("text shown");
    let n: Vec<i32> = got.split(' ').map(|w| w.parse().unwrap()).collect();
    // Every frame ran each frame (the text is from the last step, a frame
    // or two before the end); the pause from frame 20 to 80 held the steps
    // at about 10, leaving about 30 of the 60; After every step saw each
    // step's count; R resumed once.
    assert!((116..=120).contains(&n[0]), "{got}");
    assert!((28..=32).contains(&n[1]), "{got}");
    assert_eq!((n[2], n[3]), (n[1], 1), "{got}");
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    let scripts = Behaviours::from([(
        SCENE.to_string(),
        vec![Behaviour::script(&b.name, cs.clone())],
    )]);
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game), Some(got), "{cs}");
}

/// A thing's life: When this is made, a repeating timer, Wait until, Stop
/// timer, Hide, When hidden and Stop waiting chains; alike in C#.
#[test]
fn a_things_life_runs_the_same_in_csharp() {
    use tf_logic::{Field, PinKind};
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    // void WhenMade() { made += 1; await Wait(1f); late += 1; }
    // void WhenPlayStarts() { StartRepeatingTimer("tick", 0.1f, 0.1f); await WaitUntil(() => ticks >= 3);
    //                         StopTimer("tick"); Hide(this thing); }
    // void WhenTimerEnds(string timer) { if (timer == "tick") ticks += 1; }
    // void WhenHidden() { StopAllCoroutines(); hidden += 1; ShowText(...); }
    let mut g: Graph<LogicNode> = Graph::new();
    let made_box = add(&mut g, Op::WhenMade, "");
    let made = add(&mut g, Op::ChangeVariable, "made");
    set(&mut g, made, 1, Value::Int(1));
    link(&mut g, made_box, 0, made, 0);
    let wait = add(&mut g, Op::Wait, "");
    set(&mut g, wait, 1, Value::Number(1.0));
    link(&mut g, made, 0, wait, 0);
    let late = add(&mut g, Op::ChangeVariable, "late");
    set(&mut g, late, 1, Value::Int(1));
    link(&mut g, wait, 0, late, 0);
    let start = add(&mut g, Op::PlayStarts, "");
    let repeat = add(&mut g, Op::StartRepeatingTimer, "tick");
    set(&mut g, repeat, 1, Value::Number(0.1));
    set(&mut g, repeat, 2, Value::Number(0.1));
    link(&mut g, start, 0, repeat, 0);
    let ticks_now = add(&mut g, Op::GetVariable, "ticks");
    let three = add(&mut g, Op::AtLeast, "");
    link(&mut g, ticks_now, 0, three, 0);
    set(&mut g, three, 1, Value::Int(3));
    let until = add(&mut g, Op::WaitUntil, "");
    link(&mut g, repeat, 0, until, 0);
    link(&mut g, three, 0, until, 1);
    let stop = add(&mut g, Op::StopTimer, "tick");
    link(&mut g, until, 0, stop, 0);
    let me = add(&mut g, Op::Me, "");
    let hide = add(&mut g, Op::Hide, "");
    link(&mut g, stop, 0, hide, 0);
    link(&mut g, me, 0, hide, 1);
    let ends = add(&mut g, Op::TimerEnds, "tick");
    let ticks = add(&mut g, Op::ChangeVariable, "ticks");
    set(&mut g, ticks, 1, Value::Int(1));
    link(&mut g, ends, 0, ticks, 0);
    let hidden_box = add(&mut g, Op::WhenHidden, "");
    let calm = add(&mut g, Op::StopWaiting, "");
    link(&mut g, hidden_box, 0, calm, 0);
    let hidden = add(&mut g, Op::ChangeVariable, "hidden");
    set(&mut g, hidden, 1, Value::Int(1));
    link(&mut g, calm, 0, hidden, 0);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{made} {ticks} {hidden} {late}");
    link(&mut g, hidden, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let b = Behaviour {
        name: "Lifer".into(),
        graph: g,
        fields: ["made", "ticks", "hidden", "late"]
            .into_iter()
            .map(|n| Field::new(n, PinKind::Int))
            .collect(),
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        for _ in 0..120 {
            game.step_once(&Actions::default());
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        game.shown_text().map(str::to_owned)
    };
    let want = "1 3 1 0";
    assert_eq!(
        run(Game::new(world(), &on_door(b.clone()))).as_deref(),
        Some(want)
    );
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    let scripts = on_door(Behaviour::script(&b.name, cs.clone()));
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game).as_deref(), Some(want), "{cs}");
}

/// Saved values (PlayerPrefs): loading what an earlier play saved, saving,
/// a load of the wrong type and a delete, alike in the graph and in C#.
#[test]
fn saved_values_run_the_same_in_csharp() {
    use tf_logic::{Field, PinKind, SavedValue, SavedValues};
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    let set = |g: &mut Graph<LogicNode>, n, pin: usize, v: Value| {
        g.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    let text = |s: &str| Value::Text(s.into());
    // void WhenPlayStarts() {
    //     best = PlayerPrefs.GetInt("best", 0) + 1; PlayerPrefs.SetInt("best", best);
    //     PlayerPrefs.SetFloat("volume", 0.5f); wrong = PlayerPrefs.GetInt("volume", -1);
    //     name = PlayerPrefs.GetString("name", "") + "!"; PlayerPrefs.SetString("name", name);
    //     PlayerPrefs.DeleteKey("gone"); ShowText($"{best} {wrong} {name}"); }
    let mut g: Graph<LogicNode> = Graph::new();
    let start = add(&mut g, Op::PlayStarts, "");
    let load_best = add(&mut g, Op::LoadInt, "");
    set(&mut g, load_best, 0, text("best"));
    set(&mut g, load_best, 1, Value::Int(0));
    let plus = add(&mut g, Op::Add, "");
    link(&mut g, load_best, 0, plus, 0);
    set(&mut g, plus, 1, Value::Int(1));
    let set_best = add(&mut g, Op::SetVariable, "best");
    link(&mut g, start, 0, set_best, 0);
    link(&mut g, plus, 0, set_best, 1);
    let best = add(&mut g, Op::GetVariable, "best");
    let save_best = add(&mut g, Op::SaveInt, "");
    set(&mut g, save_best, 1, text("best"));
    link(&mut g, set_best, 0, save_best, 0);
    link(&mut g, best, 0, save_best, 2);
    let volume = add(&mut g, Op::SaveFloat, "");
    set(&mut g, volume, 1, text("volume"));
    set(&mut g, volume, 2, Value::Number(0.5));
    link(&mut g, save_best, 0, volume, 0);
    let load_wrong = add(&mut g, Op::LoadInt, "");
    set(&mut g, load_wrong, 0, text("volume"));
    set(&mut g, load_wrong, 1, Value::Int(-1));
    let set_wrong = add(&mut g, Op::SetVariable, "wrong");
    link(&mut g, volume, 0, set_wrong, 0);
    link(&mut g, load_wrong, 0, set_wrong, 1);
    let load_name = add(&mut g, Op::LoadString, "");
    set(&mut g, load_name, 0, text("name"));
    set(&mut g, load_name, 1, text(""));
    let join = add(&mut g, Op::Join, "");
    link(&mut g, load_name, 0, join, 0);
    set(&mut g, join, 1, text("!"));
    let set_name = add(&mut g, Op::SetVariable, "name");
    link(&mut g, set_wrong, 0, set_name, 0);
    link(&mut g, join, 0, set_name, 1);
    let name = add(&mut g, Op::GetVariable, "name");
    let save_name = add(&mut g, Op::SaveString, "");
    set(&mut g, save_name, 1, text("name"));
    link(&mut g, set_name, 0, save_name, 0);
    link(&mut g, name, 0, save_name, 2);
    let delete = add(&mut g, Op::DeleteSaved, "");
    set(&mut g, delete, 1, text("gone"));
    link(&mut g, save_name, 0, delete, 0);
    let has = add(&mut g, Op::HasSaved, "");
    set(&mut g, has, 0, text("gone"));
    let set_has = add(&mut g, Op::SetVariable, "has");
    link(&mut g, delete, 0, set_has, 0);
    link(&mut g, has, 0, set_has, 1);
    let show = add(&mut g, Op::ShowText, "");
    let line = add(&mut g, Op::TextWithValues, "{best} {wrong} {name} {has}");
    link(&mut g, set_has, 0, show, 0);
    link(&mut g, line, 0, show, 1);
    let b = Behaviour {
        name: "Saver".into(),
        graph: g,
        fields: vec![
            Field::new("best", PinKind::Int),
            Field::new("wrong", PinKind::Int),
            Field::new("name", PinKind::Text),
            Field::new("has", PinKind::YesNo),
        ],
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let before: SavedValues = [
        ("best".to_owned(), SavedValue::Int(7)),
        ("name".to_owned(), SavedValue::String("Eden".into())),
        ("gone".to_owned(), SavedValue::Float(2.0)),
    ]
    .into();
    let after: SavedValues = [
        ("best".to_owned(), SavedValue::Int(8)),
        ("name".to_owned(), SavedValue::String("Eden!".into())),
        ("volume".to_owned(), SavedValue::Float(0.5)),
    ]
    .into();
    let run = |mut game: Game| {
        game.set_saved(before.clone());
        for _ in 0..3 {
            game.step_once(&Actions::default());
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        assert!(game.take_saved_changed());
        assert_eq!(game.saved(), &after);
        game.shown_text().map(str::to_owned)
    };
    let want = "8 -1 Eden! False";
    assert_eq!(
        run(Game::new(world(), &on_door(b.clone()))).as_deref(),
        Some(want)
    );
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    assert!(cs.contains("PlayerPrefs.SetInt(\"best\", best);"), "{cs}");
    let scripts = on_door(Behaviour::script(&b.name, cs.clone()));
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game).as_deref(), Some(want), "{cs}");
}

/// A save slot: a struct written as JSON, saved, loaded and read back, the
/// same text in the graph and in C#.
#[test]
fn a_struct_saved_as_json_runs_the_same_in_csharp() {
    use tf_logic::{Field, Param, PinKind, StructDef};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    // void WhenPlayStarts() {
    //     json = JsonUtility.ToJson(new Slot { level = 3, health = 0.1f, name = "Eden \"E\"", at = new Position(1f, 2.5f, -3f) });
    //     PlayerPrefs.SetString("slot", json);
    //     again = JsonUtility.ToJson(JsonUtility.FromJson<Slot>(PlayerPrefs.GetString("slot", "")));
    //     ShowText($"{json} {again}"); }
    let start = add(&mut g, Op::PlayStarts, "");
    let make = add(&mut g, Op::NewStruct, "");
    let to = add(&mut g, Op::ToJson, "");
    let set_json = add(&mut g, Op::SetVariable, "json");
    let get_json = add(&mut g, Op::GetVariable, "json");
    let save = add(&mut g, Op::SaveString, "");
    let load = add(&mut g, Op::LoadString, "");
    let from = add(&mut g, Op::FromJson, "");
    let to2 = add(&mut g, Op::ToJson, "");
    let set_again = add(&mut g, Op::SetVariable, "again");
    let show = add(&mut g, Op::ShowText, "");
    let line = add(&mut g, Op::TextWithValues, "{json} {again}");
    let mut b = Behaviour {
        name: "Slots".into(),
        graph: g,
        fields: vec![
            Field::new("json", PinKind::Text),
            Field::new("again", PinKind::Text),
        ],
        structs: vec![StructDef {
            name: "Slot".into(),
            fields: [
                ("level", PinKind::Int),
                ("health", PinKind::Number),
                ("name", PinKind::Text),
                ("at", PinKind::Position),
            ]
            .into_iter()
            .map(|(n, kind)| Param {
                name: n.into(),
                kind,
            })
            .collect(),
        }],
        ..Behaviour::default()
    };
    b.sync_boxes();
    let link = |b: &mut Behaviour, a, ap, c, cp| {
        b.graph
            .connect(OutPin { node: a, pin: ap }, InPin { node: c, pin: cp })
            .unwrap();
    };
    let set = |b: &mut Behaviour, n, pin: usize, v: Value| {
        b.graph.node_mut(n).unwrap().kind.values[pin] = Some(v);
    };
    set(&mut b, make, 0, Value::Int(3));
    set(&mut b, make, 1, Value::Number(0.1));
    set(&mut b, make, 2, Value::Text("Eden \"E\"".into()));
    set(&mut b, make, 3, Value::Position([1.0, 2.5, -3.0]));
    link(&mut b, make, 0, to, 0);
    link(&mut b, start, 0, set_json, 0);
    link(&mut b, to, 0, set_json, 1);
    link(&mut b, set_json, 0, save, 0);
    set(&mut b, save, 1, Value::Text("slot".into()));
    link(&mut b, get_json, 0, save, 2);
    set(&mut b, load, 0, Value::Text("slot".into()));
    set(&mut b, load, 1, Value::Text(String::new()));
    link(&mut b, load, 0, from, 0);
    link(&mut b, from, 0, to2, 0);
    link(&mut b, save, 0, set_again, 0);
    link(&mut b, to2, 0, set_again, 1);
    link(&mut b, set_again, 0, show, 0);
    link(&mut b, line, 0, show, 1);
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        for _ in 0..2 {
            game.step_once(&Actions::default());
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        game.shown_text().map(str::to_owned)
    };
    let slot = r#"{"level":3,"health":0.1,"name":"Eden \"E\"","at":{"X":1,"Y":2.5,"Z":-3}}"#;
    let want = format!("{slot} {slot}");
    assert_eq!(
        run(Game::new(world(), &on_door(b.clone()))).as_deref(),
        Some(want.as_str())
    );
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    assert!(cs.contains("JsonUtility.FromJson<Slot>("), "{cs}");
    let scripts = on_door(Behaviour::script(&b.name, cs.clone()));
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game).as_deref(), Some(want.as_str()), "{cs}");
}

/// Scene name and Load scene: the graph and C# say which scene plays and
/// ask for the same next one.
#[test]
fn scene_name_and_load_scene_run_the_same_in_csharp() {
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // void WhenPlayStarts() { ShowText("in " + SceneManager.GetActiveScene().name); SceneManager.LoadScene("Level2"); }
    let start = add(&mut g, Op::PlayStarts, "");
    let name = add(&mut g, Op::SceneName, "");
    let join = add(&mut g, Op::Join, "");
    g.node_mut(join).unwrap().kind.values[0] = Some(Value::Text("in ".into()));
    link(&mut g, name, 0, join, 1);
    let show = add(&mut g, Op::ShowText, "");
    link(&mut g, start, 0, show, 0);
    link(&mut g, join, 0, show, 1);
    let next = add(&mut g, Op::LoadScene, "Level2");
    link(&mut g, show, 0, next, 0);
    let b = Behaviour {
        name: "Levels".into(),
        graph: g,
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        game.set_scene_name("Level1");
        game.step_once(&Actions::default());
        assert!(game.error().is_none(), "{:?}", game.error());
        (
            game.shown_text().map(str::to_owned),
            game.take_scene_request(),
        )
    };
    let want = (Some("in Level1".to_owned()), Some("Level2".to_owned()));
    assert_eq!(run(Game::new(world(), &on_door(b.clone()))), want);
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    assert!(cs.contains("SceneManager.LoadScene(\"Level2\");"), "{cs}");
    let scripts = on_door(Behaviour::script(&b.name, cs.clone()));
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game), want, "{cs}");
}

/// Sounds that loop, change and stop, and Is sound playing: the graph and
/// C# ask for the same sounds and hear the same answer.
#[test]
fn looping_sounds_run_the_same_in_csharp() {
    use tf_logic::{Field, PinKind, SoundDo};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // void WhenPlayStarts() { PlaySoundLooping("Engine"); SetSoundVolume("Engine", 0.5f);
    //     SetSoundPitch("Engine", 2f); StopSound("Horn"); }
    // void EveryStep(float seconds) { on = IsSoundPlaying("Engine"); ShowText($"{on}"); }
    let start = add(&mut g, Op::PlayStarts, "");
    let looped = add(&mut g, Op::PlaySoundLooping, "Engine");
    let volume = add(&mut g, Op::SetSoundVolume, "Engine");
    g.node_mut(volume).unwrap().kind.values[1] = Some(Value::Number(0.5));
    let pitch = add(&mut g, Op::SetSoundPitch, "Engine");
    g.node_mut(pitch).unwrap().kind.values[1] = Some(Value::Number(2.0));
    let stop = add(&mut g, Op::StopSound, "Horn");
    link(&mut g, start, 0, looped, 0);
    link(&mut g, looped, 0, volume, 0);
    link(&mut g, volume, 0, pitch, 0);
    link(&mut g, pitch, 0, stop, 0);
    let every = add(&mut g, Op::EveryStep, "");
    let playing = add(&mut g, Op::IsSoundPlaying, "Engine");
    let set_on = add(&mut g, Op::SetVariable, "on");
    link(&mut g, every, 0, set_on, 0);
    link(&mut g, playing, 0, set_on, 1);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{on}");
    link(&mut g, set_on, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let b = Behaviour {
        name: "Engine".into(),
        graph: g,
        fields: vec![Field::new("on", PinKind::YesNo)],
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        game.step_once(&Actions::default());
        let sounds = game.take_sounds();
        let what: Vec<(String, SoundDo)> =
            sounds.iter().map(|s| (s.name.clone(), s.what)).collect();
        let door = sounds[0].from;
        assert!(door.is_some() && sounds.iter().all(|s| s.from == door));
        game.set_playing_sounds(vec![("engine.wav".into(), door)]);
        game.step_once(&Actions::default());
        assert!(game.error().is_none(), "{:?}", game.error());
        (what, game.shown_text().map(str::to_owned))
    };
    let want = (
        vec![
            ("Engine".to_owned(), SoundDo::Loop),
            ("Engine".to_owned(), SoundDo::Volume(0.5)),
            ("Engine".to_owned(), SoundDo::Pitch(2.0)),
            ("Horn".to_owned(), SoundDo::Stop),
        ],
        Some("True".to_owned()),
    );
    assert_eq!(run(Game::new(world(), &on_door(b.clone()))), want);
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    let scripts = on_door(Behaviour::script(&b.name, cs.clone()));
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game), want, "{cs}");
}

/// The character's clips: the graph and C# ask for the same animations,
/// hear the same clip end and see the same clip playing.
#[test]
fn animations_run_the_same_in_csharp() {
    use tf_logic::{AnimDo, Field, PinKind};
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // void WhenClipEnds(string clip) { if (clip == "Wave") { last = clip; } }
    // void WhenPlayStarts() { PlayClip("Wave"); SetClipSpeed(2f);
    //     CrossFadeClip("Bow", 0.5f); StopClip(); }
    // void EveryStep(float seconds) { on = IsClipPlaying("Wave"); ShowText($"{last} {on}"); }
    let ends = add(&mut g, Op::ClipEnds, "Wave");
    let set_last = add(&mut g, Op::SetVariable, "last");
    link(&mut g, ends, 0, set_last, 0);
    link(&mut g, ends, 1, set_last, 1);
    let start = add(&mut g, Op::PlayStarts, "");
    let play = add(&mut g, Op::PlayClip, "Wave");
    let speed = add(&mut g, Op::SetClipSpeed, "");
    g.node_mut(speed).unwrap().kind.values[1] = Some(Value::Number(2.0));
    let fade = add(&mut g, Op::CrossfadeClip, "Bow");
    g.node_mut(fade).unwrap().kind.values[1] = Some(Value::Number(0.5));
    let stop = add(&mut g, Op::StopClip, "");
    link(&mut g, start, 0, play, 0);
    link(&mut g, play, 0, speed, 0);
    link(&mut g, speed, 0, fade, 0);
    link(&mut g, fade, 0, stop, 0);
    let every = add(&mut g, Op::EveryStep, "");
    let playing = add(&mut g, Op::IsClipPlaying, "Wave");
    let set_on = add(&mut g, Op::SetVariable, "on");
    link(&mut g, every, 0, set_on, 0);
    link(&mut g, playing, 0, set_on, 1);
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{last} {on}");
    link(&mut g, set_on, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let b = Behaviour {
        name: "Dancer".into(),
        graph: g,
        fields: vec![
            Field::new("last", PinKind::Text),
            Field::new("on", PinKind::YesNo),
        ],
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        game.step_once(&Actions::default());
        let asked = game.take_animations();
        game.set_animation(Some("Wave".into()), vec!["Wave".into()]);
        game.step_once(&Actions::default());
        assert!(game.error().is_none(), "{:?}", game.error());
        (asked, game.shown_text().map(str::to_owned))
    };
    let want = (
        vec![
            AnimDo::Play("Wave".into(), 0.0),
            AnimDo::Speed(2.0),
            AnimDo::Play("Bow".into(), 0.5),
            AnimDo::Stop,
        ],
        Some("Wave True".to_owned()),
    );
    assert_eq!(run(Game::new(world(), &on_door(b.clone()))), want);
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    let scripts = on_door(Behaviour::script(&b.name, cs.clone()));
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game), want, "{cs}");
}

/// Effects started and stopped on a thing and on the player: the graph and
/// C# ask for the same.
#[test]
fn effects_run_the_same_in_csharp() {
    use tf_core::glam::Vec3;
    use tf_logic::EffectDo;
    let mut g: Graph<LogicNode> = Graph::new();
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // void WhenPlayStarts() { PlayEffect("Sparks", Me, new Position(0f, 1f, 0f)); StopEffects(Me);
    //     PlayEffect("Smoke", Player, new Position(0f, 0f, 0f)); }
    let start = add(&mut g, Op::PlayStarts, "");
    let sparks = add(&mut g, Op::PlayEffect, "Sparks");
    g.node_mut(sparks).unwrap().kind.values[2] = Some(Value::Position([0.0, 1.0, 0.0]));
    let stop = add(&mut g, Op::StopEffects, "");
    let smoke = add(&mut g, Op::PlayEffect, "Smoke");
    let player = add(&mut g, Op::ThePlayer, "");
    link(&mut g, start, 0, sparks, 0);
    link(&mut g, sparks, 0, stop, 0);
    link(&mut g, stop, 0, smoke, 0);
    link(&mut g, player, 0, smoke, 1);
    let b = Behaviour {
        name: "Sparker".into(),
        graph: g,
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        game.step_once(&Actions::default());
        assert!(game.error().is_none(), "{:?}", game.error());
        game.take_effects()
    };
    let got = run(Game::new(world(), &on_door(b.clone())));
    let door = got[0].on;
    assert!(door.is_some());
    let want = vec![
        EffectDo {
            name: "Sparks".into(),
            on: door,
            offset: Vec3::Y,
            stop: false,
        },
        EffectDo {
            name: String::new(),
            on: door,
            offset: Vec3::ZERO,
            stop: true,
        },
        EffectDo {
            name: "Smoke".into(),
            on: None,
            offset: Vec3::ZERO,
            stop: false,
        },
    ];
    assert_eq!(got, want);
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    let scripts = on_door(Behaviour::script(&b.name, cs.clone()));
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game), want, "{cs}");
}

/// Set colour, Set sun colour and Set sun brightness give the same looks
/// from boxes and from the C# they turn into.
#[test]
fn colours_and_sunlight_run_the_same_in_csharp() {
    let mut g: Graph<LogicNode> = Graph::new();
    // void WhenPlayStarts() { SetColor(Me, new Color(1f, 0.2f, 0.2f, 1f));
    //     SetSunColor(new Color(1f, 0.6f, 0.35f, 1f)); SetSunBrightness(0.5f); }
    let start = g.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
    let colour = g.add(LogicNode::new(Op::SetColour), [0.0, 0.0]);
    let sun = g.add(LogicNode::new(Op::SetSunColour), [0.0, 0.0]);
    let bright = g.add(LogicNode::new(Op::SetSunBrightness), [0.0, 0.0]);
    g.node_mut(bright).unwrap().kind.values[1] = Some(Value::Number(0.5));
    for (a, b) in [(start, colour), (colour, sun), (sun, bright)] {
        g.connect(OutPin { node: a, pin: 0 }, InPin { node: b, pin: 0 })
            .unwrap();
    }
    let b = Behaviour {
        name: "Painter".into(),
        graph: g,
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let run = |mut game: Game| {
        game.step_once(&Actions::default());
        assert!(game.error().is_none(), "{:?}", game.error());
        game.looks().clone()
    };
    let got = run(Game::new(world(), &on_door(b.clone())));
    assert_eq!(got.colours.len(), 1);
    assert_eq!(got.colours.values().next(), Some(&[1.0, 0.2, 0.2]));
    assert_eq!(got.sun_colour, Some([1.0, 0.6, 0.35]));
    assert_eq!(got.sun_brightness, Some(0.5));
    if !have_dotnet() {
        return;
    }
    let cs = csharp::text(&b);
    let scripts = on_door(Behaviour::script(&b.name, cs.clone()));
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game), got, "{cs}");
}

/// Coins that play a sound, tell the scene and destroy themselves: the
/// graphs and the same rules in C# play alike.
#[test]
fn destroy_and_play_a_sound_run_the_same_in_csharp() {
    use tf_core::glam::Vec2;
    use tf_logic::SCENE;
    if !have_dotnet() {
        return;
    }
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, o, b, i| {
        g.connect(OutPin { node: a, pin: o }, InPin { node: b, pin: i })
            .unwrap();
    };
    let mut coin: Graph<LogicNode> = Graph::new();
    let enters = add(&mut coin, Op::SomethingEnters, "");
    let is_player = add(&mut coin, Op::IsPlayer, "");
    let iff = add(&mut coin, Op::If, "");
    let sound = add(&mut coin, Op::PlaySound, "Coin");
    let send = add(&mut coin, Op::SendMessage, "Coin");
    let destroy = add(&mut coin, Op::Destroy, "");
    link(&mut coin, enters, 1, is_player, 0);
    link(&mut coin, enters, 0, iff, 0);
    link(&mut coin, is_player, 0, iff, 1);
    link(&mut coin, iff, 0, sound, 0);
    link(&mut coin, sound, 0, send, 0);
    link(&mut coin, send, 0, destroy, 0);
    let mut scene: Graph<LogicNode> = Graph::new();
    let got = add(&mut scene, Op::MessageArrives, "Coin");
    let count = add(&mut scene, Op::ChangeVariable, "Score");
    scene.node_mut(count).unwrap().kind.values[1] = Some(Value::Number(1.0));
    link(&mut scene, got, 0, count, 0);
    let mut coin = Behaviour {
        name: "Coin".into(),
        graph: coin,
        ..Behaviour::default()
    };
    let mut scene = Behaviour {
        name: "CountCoins".into(),
        graph: scene,
        ..Behaviour::default()
    };
    coin.declare_missing();
    scene.declare_missing();
    for f in &mut scene.fields {
        f.public = true;
    }

    let zone = Settings {
        trigger_zone: true,
        ..Settings::default()
    };
    let world = || {
        let things = (0..3)
            .map(|i| SceneThing {
                id: 20 + i,
                name: format!("coin {i}"),
                key: "test:coin".into(),
                shape: resolve(&zone, &cube(), &[]).ok(),
                settings: zone,
                pose: Pose {
                    position: Vec3::new(32.0, 0.0, 36.0 - 3.0 * i as f32),
                    rotation: Quat::IDENTITY,
                },
                scale: 1.0,
            })
            .collect();
        PlayWorld::new(
            &PlayScene {
                ground: Ground::flat(65, 65, 1.0, 0.0),
                things,
                start: Vec3::new(32.0, 1.7, 40.0),
                yaw: 0.0,
                pitch: 0.0,
                character: None,
            },
            PlayerKind::FirstPerson,
            PlayerSettings::default(),
        )
    };
    let rules = |c: Behaviour, s: Behaviour| {
        Behaviours::from([
            ("test:coin".to_string(), vec![c]),
            (SCENE.to_string(), vec![s]),
        ])
    };
    let as_script = |b: &Behaviour| Behaviour::script(&b.name, csharp::text(b));
    let graphs = rules(coin.clone(), scene.clone());
    let scripts = rules(as_script(&coin), as_script(&scene));
    let walk = Actions {
        moving: Vec2::Y,
        ..Default::default()
    };
    let mut results = Vec::new();
    for b in [&graphs, &scripts] {
        let mut game = if b.values().flatten().any(|x| x.script.is_some()) {
            let ready = prepare(b, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
            let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
            Game::with_scripts(world(), b, Box::new(host))
                .unwrap_or_else(|e| panic!("{}", e.line()))
        } else {
            Game::new(world(), b)
        };
        for _ in 0..300 {
            game.step_once(&walk);
        }
        assert!(
            game.error().is_none(),
            "{:?}",
            game.error().map(|e| e.line())
        );
        let sounds: Vec<String> = game.take_sounds().into_iter().map(|s| s.name).collect();
        let gone: Vec<u64> = (20..23)
            .filter(|id| game.world.pose(*id).is_none())
            .collect();
        results.push((game.ui_value("Score"), sounds, gone));
    }
    assert_eq!(results[0].0, Some(3.0));
    assert_eq!(results[0], results[1], "graph and C# play alike");
}

/// A built game's scripts: built into a program with .NET inside, which
/// runs the same as Play's scripts with no `dotnet` command.
#[test]
fn published_scripts_run_without_the_dotnet_command() {
    if !have_dotnet() {
        return;
    }
    let script = Behaviour::script("Lift", csharp::text(&lift_graph()));
    let behaviours = on_door(script);
    let out = work().join("published");
    let _ = std::fs::remove_dir_all(&out);
    let program = tf_csharp::publish(&behaviours, &work(), &out)
        .unwrap_or_else(|e| panic!("{}", e.message()));
    assert!(program.is_file());
    let host = ScriptHost::start_program(&program).unwrap();
    let mut game = Game::with_scripts(world(), &behaviours, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    for _ in 0..90 {
        game.step_once(&Actions::default());
    }
    assert!(
        game.error().is_none(),
        "{:?}",
        game.error().map(|e| e.line())
    );
    assert!((game.world.pose(7).unwrap().position.y - 3.0).abs() < 0.2);
    assert_eq!(game.shown_text(), Some("Up"));
}

#[test]
fn a_gamepad_reads_the_same_in_csharp() {
    use tf_logic::input::Pad;
    use tf_logic::{Field, KeyChange, PinKind, SCENE};
    let add = |g: &mut Graph<LogicNode>, op: Op, name: &str| {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        g.add(n, [0.0, 0.0])
    };
    let link = |g: &mut Graph<LogicNode>, a, ap, b, bp| {
        g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
            .unwrap();
    };
    // void EveryStep(float seconds) {
    //   fire = Input.GetButton("Fire1"); a = Input.GetKey(KeyCode.JoystickButton0);
    //   h = Input.GetAxis("Horizontal"); rt = Input.GetAxis("Pad Right Trigger");
    //   go = Vector2.ClampMagnitude(new Vector2(GetAxisRaw("Horizontal"), GetAxisRaw("Vertical")), 1f);
    //   ShowText($"{fire} {a} {h} {rt} {go}");
    // }
    let mut g: Graph<LogicNode> = Graph::new();
    let mut last = add(&mut g, Op::EveryStep, "");
    let mut fields = Vec::new();
    for (field, op, name, kind) in [
        ("fire", Op::IsInputButtonHeld, "Fire1", PinKind::YesNo),
        ("a", Op::IsKeyHeld, "JoystickButton0", PinKind::YesNo),
        ("h", Op::Axis, "Horizontal", PinKind::Number),
        ("rt", Op::Axis, "Pad Right Trigger", PinKind::Number),
        ("go", Op::MoveInput, "", PinKind::Vector2),
    ] {
        let v = add(&mut g, op, name);
        let set = add(&mut g, Op::SetVariable, field);
        link(&mut g, last, 0, set, 0);
        link(&mut g, v, 0, set, 1);
        last = set;
        fields.push(Field::new(field, kind));
    }
    let show = add(&mut g, Op::ShowText, "");
    let text = add(&mut g, Op::TextWithValues, "{fire} {a} {h} {rt} {go}");
    link(&mut g, last, 0, show, 0);
    link(&mut g, text, 0, show, 1);
    let b = Behaviour {
        name: "Pad".into(),
        graph: g,
        fields,
        ..Behaviour::default()
    };
    assert!(tf_logic::check(&b).is_empty(), "{:?}", tf_logic::check(&b));
    let cs = csharp::text(&b);
    assert!(cs.contains("Input.GetKey(KeyCode.JoystickButton0)"), "{cs}");
    // The A button and the left stick pushed fully up and right: Move input
    // is no longer than 1.
    let run = |mut game: Game| {
        game.pad(Pad {
            left: tf_core::glam::Vec2::new(1.0, 1.0),
            right: tf_core::glam::Vec2::ZERO,
            left_trigger: 0.0,
            right_trigger: 0.5,
        });
        game.frame(
            1.0 / 60.0,
            &Actions::default(),
            &[KeyChange::Pressed("Pad A".into())],
        );
        assert!(game.error().is_none(), "{:?}", game.error());
        game.shown_text().map(str::to_owned)
    };
    let graphs = Behaviours::from([(SCENE.to_string(), vec![b.clone()])]);
    let want = "True True 1 0.5 (0.71, 0.71)";
    assert_eq!(run(Game::new(world(), &graphs)).as_deref(), Some(want));
    if !have_dotnet() {
        return;
    }
    let scripts = Behaviours::from([(
        SCENE.to_string(),
        vec![Behaviour::script(&b.name, cs.clone())],
    )]);
    let ready = prepare(&scripts, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
    let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
    let game = Game::with_scripts(world(), &scripts, Box::new(host))
        .unwrap_or_else(|e| panic!("{}", e.line()));
    assert_eq!(run(game).as_deref(), Some(want), "{cs}");
}
