//! Building and running real C# scripts. These need the .NET 10 SDK; on a
//! computer without it they say so and pass, since Logic graphs don't need it.

use std::path::PathBuf;
use std::time::Duration;

use tf_core::glam::{Quat, Vec3};
use tf_csharp::{PrepareError, ScriptHost, find_dotnet, prepare};
use tf_graph::{Graph, InPin, OutPin};
use tf_logic::{Behaviour, Behaviours, Game, LogicNode, Op, Value, csharp};
use tf_physics::{Moves, Settings, resolve};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose, SceneThing,
};

fn work() -> PathBuf {
    std::env::temp_dir().join("terraforge-csharp-tests")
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
