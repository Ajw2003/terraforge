//! How fast rules run, and that a big game doesn't trip the limit meant
//! for loops that never stop. docs/LOGIC.md, "While playing".
//!
//! The time check only counts in an optimised build (`cargo test --release
//! -p tf_logic --test speed`, which the Checks workflow runs); a debug build
//! only checks the answers.

use std::time::Instant;

use tf_core::glam::{Quat, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{Behaviour, Behaviours, Field, Game, LogicNode, Op, PinKind, SCENE, Value};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose, SceneThing, Settings,
};

struct G(Graph<LogicNode>);

impl G {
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
}

fn field(name: &str, kind: PinKind) -> Field {
    let mut f = Field::new(name, kind);
    f.public = true;
    f
}

/// Every step: `for (int i = 0; i < turns; i++) { sum += i * 2; }`, then
/// `if (sum > 100) MoveBy(Me, ...)` on a thing. About two box runs a turn.
fn busy(turns: i32, on_thing: bool) -> Behaviour {
    let mut g = G(Graph::new());
    let every = g.add(Op::EveryStep);
    let rep = g.add(Op::Repeat);
    g.set(rep, 1, Value::Int(turns));
    let times = g.add(Op::Multiply);
    g.set(times, 1, Value::Int(2));
    let add = g.named(Op::ChangeVariable, "sum");
    g.link(every, 0, rep, 0);
    g.link(rep, 0, add, 0);
    g.link(rep, 2, times, 0);
    g.link(times, 0, add, 1);
    let sum = g.named(Op::GetVariable, "sum");
    let more = g.add(Op::IsMore);
    g.set(more, 1, Value::Int(100));
    g.link(sum, 0, more, 0);
    let iff = g.add(Op::If);
    g.link(rep, 1, iff, 0);
    g.link(more, 0, iff, 1);
    if on_thing {
        let mv = g.add(Op::MoveBy);
        g.set(mv, 2, Value::Position([0.0, 0.0, 0.0]));
        g.link(iff, 0, mv, 0);
    }
    Behaviour {
        name: "Busy".into(),
        graph: g.0,
        fields: vec![field("sum", PinKind::Int)],
        ..Default::default()
    }
}

fn world(copies: u64) -> PlayWorld {
    let things = (0..copies)
        .map(|i| SceneThing {
            id: 100 + i,
            name: format!("Enemy {i}"),
            key: "test:enemy".into(),
            settings: Settings {
                solid: false,
                ..Settings::default()
            },
            shape: None,
            pose: Pose {
                position: Vec3::new((i % 30) as f32, 0.0, (i / 30) as f32),
                rotation: Quat::IDENTITY,
            },
            scale: 1.0,
        })
        .collect();
    PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(33, 33, 1.0, 0.0),
            things,
            start: Vec3::new(16.0, 1.7, 16.0),
            yaw: 0.0,
            pitch: 0.0,
            character: None,
        },
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    )
}

#[test]
fn three_hundred_things_with_their_own_rules_play_without_pausing() {
    // 300 copies each running about 100 boxes a step is 30,000 box runs a
    // step: more than the 10,000 limit, which is for each chain, not for
    // the whole game.
    let mut game = Game::new(
        world(300),
        &Behaviours::from([("test:enemy".to_string(), vec![busy(50, true)])]),
    );
    for _ in 0..10 {
        let f = game.frame(1.0 / 60.0, &Actions::default(), &[]);
        assert!(f.error.is_none(), "{:?}", f.error.map(|e| e.line()));
    }
    // 0 + 2 + ... + 98 each step, for 10 steps.
    assert_eq!(
        game.field_value("test:enemy", 0, "sum"),
        Some(Value::Int(24_500))
    );
}

#[test]
fn number_rules_stay_fast() {
    let mut game = Game::new(
        world(0),
        &Behaviours::from([(SCENE.to_string(), vec![busy(1500, false)])]),
    );
    game.frame(1.0 / 60.0, &Actions::default(), &[]);
    let steps = 300;
    let start = Instant::now();
    for _ in 0..steps {
        game.frame(1.0 / 60.0, &Actions::default(), &[]);
    }
    let turn = start.elapsed().as_nanos() as f64 / f64::from(steps * 1500);
    assert!(
        game.error().is_none(),
        "{:?}",
        game.error().map(|e| e.line())
    );
    if cfg!(debug_assertions) {
        return;
    }
    // About 70 ns a turn on the computer this was written on; before the
    // runner worked out its tables at Play it was about 420.
    assert!(
        turn < 250.0,
        "a Repeat turn of sum += i * 2 took {turn:.0} ns; it should be well under 250"
    );
    println!("{turn:.0} ns a turn");
}
