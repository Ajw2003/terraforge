//! Number and bool maths worked out on plain numbers gives exactly the
//! answers, the errors and the box counts of working it out on values:
//! hundreds of made-up graphs run both ways must end the same.
//! docs/LOGIC.md, "While playing".

use tf_core::glam::Vec3;
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{Behaviour, Behaviours, Field, Game, LogicNode, Op, PinKind, SCENE, Value};
use tf_play::{Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings};

/// A small, fixed random number maker, so every run makes the same graphs.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> usize {
        (self.next() % n) as usize
    }
    fn int(&mut self) -> i32 {
        // Small numbers, with 0 often, so dividing by 0 comes up.
        [0, 1, -1, 2, 3, -7, 100, i32::MAX, i32::MIN][self.below(9)]
    }
    fn float(&mut self) -> f32 {
        [0.0, 0.5, -1.5, 2.25, 1.0e30, -0.0, 7.0][self.below(7)]
    }
}

const FIELDS: [(&str, PinKind); 9] = [
    ("a", PinKind::Int),
    ("b", PinKind::Number),
    ("c", PinKind::Double),
    ("d", PinKind::YesNo),
    ("oi", PinKind::Int),
    ("of", PinKind::Number),
    ("od", PinKind::Double),
    ("ob", PinKind::YesNo),
    ("acc", PinKind::Int),
];

struct Maker {
    g: Graph<LogicNode>,
    dice: Dice,
}

impl Maker {
    fn add(&mut self, n: LogicNode) -> NodeId {
        self.g.add(n, [0.0, 0.0])
    }
    fn link(&mut self, from: NodeId, out: usize, to: NodeId, inp: usize) {
        self.g
            .connect(
                OutPin {
                    node: from,
                    pin: out,
                },
                InPin { node: to, pin: inp },
            )
            .unwrap();
    }

    /// Fill input `pin` of `to` with something: a typed value, a box, or
    /// (inside a Repeat) its i.
    fn feed(&mut self, to: NodeId, pin: usize, depth: usize, repeat: Option<NodeId>) {
        let roll = self.dice.below(if depth == 0 { 8 } else { 22 });
        let leaf = |m: &mut Self, op: Op, v: Value| {
            let mut n = LogicNode::new(op);
            n.constant = Some(v);
            m.add(n)
        };
        let from = match roll {
            0 => {
                // Typed into the pin.
                let v = match self.dice.below(4) {
                    0 => Value::Int(self.dice.int()),
                    1 => Value::Number(self.dice.float()),
                    2 => Value::Double(f64::from(self.dice.float())),
                    _ => Value::YesNo(self.dice.below(2) == 0),
                };
                self.g.node_mut(to).unwrap().kind.values[pin] = Some(v);
                return;
            }
            1 => {
                let v = Value::Int(self.dice.int());
                leaf(self, Op::Int, v)
            }
            2 => {
                let v = Value::Number(self.dice.float());
                leaf(self, Op::Number, v)
            }
            3 => {
                let v = Value::Double(f64::from(self.dice.float()) / 3.0);
                leaf(self, Op::Double, v)
            }
            4 => {
                let v = Value::YesNo(self.dice.below(2) == 0);
                leaf(self, Op::YesNo, v)
            }
            5 | 6 => {
                let mut n = LogicNode::new(Op::GetVariable);
                n.name = FIELDS[self.dice.below(4)].0.into();
                self.add(n)
            }
            7 => match repeat {
                Some(r) => {
                    self.link(r, 2, to, pin);
                    return;
                }
                None => {
                    let v = Value::Int(self.dice.int());
                    leaf(self, Op::Int, v)
                }
            },
            _ => {
                let ops = [
                    Op::Add,
                    Op::Subtract,
                    Op::Multiply,
                    Op::Divide,
                    Op::Remainder,
                    Op::Negate,
                    Op::IsMore,
                    Op::IsLess,
                    Op::IsEqual,
                    Op::IsNotEqual,
                    Op::AtLeast,
                    Op::AtMost,
                    Op::Not,
                    Op::And,
                    Op::Or,
                    Op::ToInt,
                    Op::ToFloat,
                    Op::ToDouble,
                    Op::Abs,
                ];
                let op = ops[self.dice.below(ops.len() as u64)];
                let n = self.add(LogicNode::new(op));
                let ins = self.g.node(n).unwrap().kind.inputs().len();
                for p in 0..ins {
                    self.feed(n, p, depth - 1, repeat);
                }
                n
            }
        };
        self.link(from, 0, to, pin);
    }
}

fn graph(seed: u64) -> Behaviour {
    let mut m = Maker {
        g: Graph::new(),
        dice: Dice(seed * 2_654_435_761 + 17),
    };
    let start = m.add(LogicNode::new(Op::PlayStarts));
    let mut last = (start, 0);
    for out in ["oi", "of", "od", "ob"] {
        let mut n = LogicNode::new(Op::SetVariable);
        n.name = out.into();
        let set = m.add(n);
        m.link(last.0, last.1, set, 0);
        m.feed(set, 1, 4, None);
        last = (set, 0);
    }
    let rep = m.add(LogicNode::new(Op::Repeat));
    m.g.node_mut(rep).unwrap().kind.values[1] = Some(Value::Int(3));
    m.link(last.0, last.1, rep, 0);
    let mut n = LogicNode::new(if m.dice.below(2) == 0 {
        Op::ChangeVariable
    } else {
        Op::TakeFromVariable
    });
    n.name = "acc".into();
    let change = m.add(n);
    m.link(rep, 0, change, 0);
    m.feed(change, 1, 3, Some(rep));
    let up = {
        let mut n = LogicNode::new(Op::CountUp);
        n.name = "oi".into();
        m.add(n)
    };
    m.link(rep, 1, up, 0);
    let mut fields = Vec::new();
    for (name, kind) in FIELDS {
        let mut f = Field::new(name, kind);
        f.public = true;
        f.start = match kind {
            PinKind::Int => Value::Int(m.dice.int()),
            PinKind::Number => Value::Number(m.dice.float()),
            PinKind::Double => Value::Double(f64::from(m.dice.float())),
            _ => Value::YesNo(m.dice.below(2) == 0),
        };
        fields.push(f);
    }
    Behaviour {
        name: "Maths".into(),
        graph: m.g,
        fields,
        ..Default::default()
    }
}

/// Every field's value and the mistake, if any, after two steps.
fn outcome(b: &Behaviour, fast: bool) -> String {
    let world = PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(9, 9, 1.0, 0.0),
            things: vec![],
            start: Vec3::new(4.0, 1.7, 4.0),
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
    game.set_fast_maths(fast);
    for _ in 0..2 {
        game.frame(1.0 / 60.0, &Actions::default(), &[]);
    }
    let mut out = String::new();
    for (name, _) in FIELDS {
        // Debug text, so NaN matches NaN and -0 differs from 0.
        out += &format!("{name}={:?} ", game.field_value(SCENE, 0, name));
    }
    if let Some(e) = game.error() {
        out += &format!("error at {:?}: {}", e.node, e.message);
    }
    out
}

#[test]
fn plain_number_maths_gives_the_usual_answers() {
    let mut errors = 0;
    for seed in 0..600 {
        let b = graph(seed);
        let slow = outcome(&b, false);
        let fast = outcome(&b, true);
        assert_eq!(fast, slow, "graph {seed} differs");
        errors += usize::from(slow.contains("error"));
    }
    // Some graphs divide an int by 0, so errors are checked too.
    assert!(errors > 10, "only {errors} graphs stopped with a mistake");
}

#[test]
fn too_many_boxes_stops_at_the_same_box_both_ways() {
    // 20 turns of a box tree bigger than 500 boxes reaches the limit.
    let mut m = Maker {
        g: Graph::new(),
        dice: Dice(99),
    };
    let start = m.add(LogicNode::new(Op::PlayStarts));
    let rep = m.add(LogicNode::new(Op::Repeat));
    m.g.node_mut(rep).unwrap().kind.values[1] = Some(Value::Int(9_000));
    m.link(start, 0, rep, 0);
    let mut n = LogicNode::new(Op::ChangeVariable);
    n.name = "acc".into();
    let change = m.add(n);
    m.link(rep, 0, change, 0);
    let add = m.add(LogicNode::new(Op::Add));
    m.link(rep, 2, add, 0);
    m.link(rep, 2, add, 1);
    m.link(add, 0, change, 1);
    let mut f = Field::new("acc", PinKind::Int);
    f.public = true;
    let b = Behaviour {
        name: "Busy".into(),
        graph: m.g,
        fields: vec![f],
        ..Default::default()
    };
    let slow = outcome(&b, false);
    assert!(slow.contains("error"), "{slow}");
    assert_eq!(outcome(&b, true), slow);
}
