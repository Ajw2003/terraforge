//! Show as C#: small graphs written as C#, checked against the lines they
//! should give. docs/engine/logic.md.

use tf_graph::{Graph, InPin, OutPin};
use tf_logic::{Behaviour, LogicNode, Op, Value, csharp};

fn link(g: &mut Graph<LogicNode>, a: tf_graph::NodeId, o: usize, b: tf_graph::NodeId, i: usize) {
    g.connect(OutPin { node: a, pin: o }, InPin { node: b, pin: i })
        .unwrap();
}

#[test]
fn the_door_as_csharp() {
    let mut g = Graph::new();
    let got = g.add(
        LogicNode {
            name: "Open".into(),
            ..LogicNode::new(Op::MessageArrives)
        },
        [0.0, 0.0],
    );
    let mut mv = LogicNode::new(Op::MoveBy);
    mv.values[2] = Some(Value::Position([0.0, 3.0, 0.0]));
    let mv = g.add(mv, [0.0, 0.0]);
    let wait = g.add(LogicNode::new(Op::Wait), [0.0, 0.0]);
    g.node_mut(wait).unwrap().kind.values[1] = Some(Value::Number(3.0));
    let mut back = LogicNode::new(Op::MoveBy);
    back.values[2] = Some(Value::Position([0.0, -3.0, 0.0]));
    let back = g.add(back, [0.0, 0.0]);
    link(&mut g, got, 0, mv, 0);
    link(&mut g, mv, 0, wait, 0);
    link(&mut g, wait, 0, back, 0);
    let b = Behaviour {
        name: "door opener".into(),
        graph: g,
        ..Default::default()
    };
    let text = csharp::text(&b);
    for want in [
        "using TerraForge;",
        "public class DoorOpener : Behaviour",
        "async void WhenMessageArrives(string message, float value)",
        "if (message == \"Open\")",
        "MoveBy(Me, new Position(0f, 3f, 0f));",
        "await Wait(3f);",
        "MoveBy(Me, new Position(0f, -3f, 0f));",
    ] {
        assert!(text.contains(want), "missing {want} in\n{text}");
    }
    assert_eq!(
        text.matches('{').count(),
        text.matches('}').count(),
        "{text}"
    );
    // Each statement line points at its box.
    let lines = csharp::lines(&b);
    assert!(
        lines
            .iter()
            .any(|l| l.node == Some(wait) && l.text.contains("Wait"))
    );
}

#[test]
fn values_ifs_and_repeats() {
    let mut g = Graph::new();
    let enters = g.add(LogicNode::new(Op::SomethingEnters), [0.0, 0.0]);
    let is = g.add(LogicNode::new(Op::IsPlayer), [0.0, 0.0]);
    let iff = g.add(LogicNode::new(Op::If), [0.0, 0.0]);
    let rep = g.add(LogicNode::new(Op::Repeat), [0.0, 0.0]);
    g.node_mut(rep).unwrap().kind.values[1] = Some(Value::Number(3.0));
    let add = g.add(
        LogicNode {
            name: "coins".into(),
            ..LogicNode::new(Op::ChangeVariable)
        },
        [0.0, 0.0],
    );
    g.node_mut(add).unwrap().kind.values[1] = Some(Value::Number(1.0));
    let show = g.add(LogicNode::new(Op::ShowText), [0.0, 0.0]);
    g.node_mut(show).unwrap().kind.values[1] = Some(Value::Text("Say \"hi\"".into()));
    link(&mut g, enters, 0, iff, 0);
    link(&mut g, enters, 1, is, 0);
    link(&mut g, is, 0, iff, 1);
    link(&mut g, iff, 0, rep, 0);
    link(&mut g, rep, 0, add, 0);
    link(&mut g, iff, 1, show, 0);
    let mut b = Behaviour {
        name: "3 coins".into(),
        graph: g,
        ..Default::default()
    };
    // As when a scene opens: the named variable becomes a public float field.
    b.repair();
    let text = csharp::text(&b);
    for want in [
        "public class Rules3Coins : Behaviour",
        "public float coins = 0f;",
        "void WhenSomethingEnters(Thing other)",
        "if (IsPlayer(other))",
        "for (int i = 0; i < 3; i++)",
        "coins += 1f;",
        "else",
        "ShowText(\"Say \\\"hi\\\"\");",
    ] {
        assert!(text.contains(want), "missing {want} in\n{text}");
    }
    assert!(!text.contains("async"), "no Wait, so not async");
}

#[test]
fn finds_the_script_class() {
    use tf_logic::script_class;
    let src = "using TerraForge;\n// class Old : Behaviour\npublic class Door : Behaviour\n{\n}\n";
    assert_eq!(script_class(src).as_deref(), Some("Door"));
    assert_eq!(
        script_class("class Helper {}\nclass Spin:TerraForge.Behaviour{}").as_deref(),
        Some("Spin")
    );
    assert_eq!(script_class("class Helper {}"), None);
}

#[test]
fn buttons_and_screens_as_csharp() {
    let mut g = Graph::new();
    let pressed = g.add(
        LogicNode {
            name: "Pause".into(),
            ..LogicNode::new(Op::ButtonPressed)
        },
        [0.0, 0.0],
    );
    let show = g.add(
        LogicNode {
            name: "Pause".into(),
            ..LogicNode::new(Op::ShowScreen)
        },
        [0.0, 0.0],
    );
    let hide = g.add(
        LogicNode {
            name: "HUD".into(),
            ..LogicNode::new(Op::HideScreen)
        },
        [0.0, 0.0],
    );
    link(&mut g, pressed, 0, show, 0);
    link(&mut g, show, 0, hide, 0);
    let b = Behaviour {
        name: "pause menu".into(),
        graph: g,
        ..Default::default()
    };
    let text = csharp::text(&b);
    for want in [
        "void WhenButtonPressed(string button)",
        "if (button == \"Pause\")",
        "ShowScreen(\"Pause\");",
        "HideScreen(\"HUD\");",
    ] {
        assert!(text.contains(want), "missing {want} in\n{text}");
    }
}
