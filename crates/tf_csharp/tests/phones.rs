//! A graph with Phones boxes runs the same as its Show as C#, with a
//! pretend phone: tilt, a swing and its strength, through the real C# host.
//! Skipped without the .NET 10 SDK.

use std::path::PathBuf;

use tf_core::glam::{Quat, Vec3};
use tf_csharp::{ScriptHost, find_dotnet, prepare};
use tf_graph::{Graph, InPin, OutPin};
use tf_logic::{Behaviour, Behaviours, Game, LogicNode, Op, csharp};
use tf_motion::{PretendMove, PretendPose};
use tf_physics::{Moves, Settings, resolve};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose, SceneThing,
};

fn work() -> PathBuf {
    std::env::temp_dir().join("terraforge-csharp-phone-tests")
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
    let phones = tf_motion::shared();
    phones.lock().unwrap().pretend_join(0);
    phones.lock().unwrap().set_pretend_pose(
        0,
        PretendPose {
            lean_right: 20.0,
            tip_away: 10.0,
            ..Default::default()
        },
    );
    let game = if behaviours.values().flatten().any(|b| b.script.is_some()) {
        let ready = prepare(behaviours, &work()).unwrap_or_else(|e| panic!("{}", e.message()));
        let host = ScriptHost::start(&ready.dotnet, &ready.dll).unwrap();
        Game::with_scripts(world(), behaviours, Box::new(host))
            .unwrap_or_else(|e| panic!("{}", e.line()))
    } else {
        Game::new(world(), behaviours)
    };
    let mut game = game;
    game.set_phones(phones.clone());
    let mut path = Vec::new();
    for i in 0..steps {
        if i == 20 {
            phones.lock().unwrap().pretend_move(0, PretendMove::Swing);
        }
        game.step_once(&Actions::default());
        path.push(game.world.pose(7).unwrap().position);
    }
    (game, path)
}

/// Every step the door rolls with the phone's tilt.
fn tilt_graph() -> Behaviour {
    let mut g: Graph<LogicNode> = Graph::new();
    let every = g.add(LogicNode::new(Op::EveryStep), [0.0, 0.0]);
    let tilt = g.add(LogicNode::new(Op::PhoneTilt), [0.0, 0.0]);
    let mv = g.add(LogicNode::new(Op::MoveBy), [0.0, 0.0]);
    link(&mut g, every, 0, mv, 0);
    link(&mut g, tilt, 0, mv, 2);
    Behaviour {
        name: "Phone roll".into(),
        graph: g,
        ..Behaviour::default()
    }
}

/// A swing lifts the door by its strength, and buzzes the phone that swung.
fn swing_graph() -> Behaviour {
    let mut g: Graph<LogicNode> = Graph::new();
    let swung = g.add(LogicNode::new(Op::PhoneSwung), [0.0, 0.0]);
    let up = g.add(LogicNode::new(Op::MakePosition), [0.0, 0.0]);
    let lift = g.add(LogicNode::new(Op::MoveBy), [0.0, 0.0]);
    let buzz = g.add(LogicNode::new(Op::BuzzPhone), [0.0, 0.0]);
    link(&mut g, swung, 0, lift, 0);
    link(&mut g, swung, 2, up, 1);
    link(&mut g, up, 0, lift, 2);
    link(&mut g, lift, 0, buzz, 0);
    link(&mut g, swung, 1, buzz, 1);
    Behaviour {
        name: "Phone lift".into(),
        graph: g,
        ..Behaviour::default()
    }
}

fn link(g: &mut Graph<LogicNode>, a: tf_graph::NodeId, ap: usize, b: tf_graph::NodeId, bp: usize) {
    g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
        .unwrap();
}

fn same(graph: Behaviour, class: &str) -> Vec<Vec3> {
    let source = csharp::text(&graph);
    let script = Behaviour::script(class, source.clone());
    let (_, graph_path) = play(&on_door(graph), 60);
    let (_, script_path) = play(&on_door(script), 60);
    for (i, (a, b)) in graph_path.iter().zip(&script_path).enumerate() {
        assert!(
            a.distance(*b) < 1e-3,
            "step {i}: graph {a} but C# {b}\n{source}"
        );
    }
    graph_path
}

#[test]
fn a_phone_graph_shown_as_csharp_runs_the_same() {
    if !have_dotnet() {
        return;
    }
    let end = same(tilt_graph(), "PhoneRoll")[59];
    assert!(end.x > 11.0, "rolled right: {end}");
    assert!(end.z < 10.0, "rolled ahead: {end}");
    let end = same(swing_graph(), "PhoneLift")[59];
    assert!(end.y > 0.5, "lifted by the swing: {end}");
}
