//! The Phones shelf in Play mode, with pretend phones: tilt to roll, swings,
//! throws, buttons, joining, buzzing, a wrong phone number, and Show as C#.
//! docs/MOTION.md.

use tf_core::glam::{Quat, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{Behaviour, Behaviours, Game, LogicNode, Op, SCENE, Value, csharp};
use tf_motion::{FeedMessage, PretendMove, PretendPose, SharedPhones};
use tf_physics::{Moves, Settings, Shape, resolve};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose, SceneThing,
};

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
    /// `event`'s Then sets variable `name` to `from`'s output `pin`.
    fn keep(&mut self, event: NodeId, from: NodeId, pin: usize, name: &str) {
        let set = self.named(Op::SetVariable, name);
        self.link(event, 0, set, 0);
        self.link(from, pin, set, 1);
    }
    fn behaviour(self, name: &str) -> Behaviour {
        Behaviour {
            name: name.into(),
            graph: self.0,
            ..Default::default()
        }
    }
}

const BALL: &str = "test:ball";

fn world() -> PlayWorld {
    let mut cube = Vec::new();
    for x in [-0.5, 0.5] {
        for y in [0.0, 1.0] {
            for z in [-0.5, 0.5] {
                cube.push(Vec3::new(x, y, z));
            }
        }
    }
    let settings = Settings {
        shape: Shape::Box,
        moves: Moves::MovedByLogic,
        ..Settings::default()
    };
    let ball = SceneThing {
        id: 1,
        name: "ball".into(),
        key: BALL.into(),
        shape: resolve(&settings, &cube, &[]).ok(),
        settings,
        pose: Pose {
            position: Vec3::new(32.0, 0.0, 32.0),
            rotation: Quat::IDENTITY,
        },
        scale: 1.0,
    };
    PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(65, 65, 1.0, 0.0),
            things: vec![ball],
            start: Vec3::new(32.0, 1.7, 50.0),
            yaw: 0.0,
            pitch: 0.0,
            character: None,
        },
        PlayerKind::FreeCamera,
        PlayerSettings::default(),
    )
}

fn game(rules: Behaviours, phones: &SharedPhones) -> Game {
    let mut g = Game::new(world(), &rules);
    g.set_phones(phones.clone());
    g
}

fn on_scene(b: Behaviour) -> Behaviours {
    Behaviours::from([(SCENE.to_string(), vec![b])])
}

fn steps(g: &mut Game, n: usize) {
    for _ in 0..n {
        g.step_once(&Actions::default());
        assert!(g.error().is_none(), "{:?}", g.error().map(|e| e.line()));
    }
}

fn var(g: &Game, name: &str) -> f32 {
    g.variable(SCENE, 0, name).unwrap_or(f32::NAN)
}

fn pretend(seat: usize) -> SharedPhones {
    let phones = tf_motion::shared();
    phones.lock().unwrap().pretend_join(seat);
    phones
}

fn pose(phones: &SharedPhones, seat: usize, pose: PretendPose) {
    phones.lock().unwrap().set_pretend_pose(seat, pose);
}

/// Every step, Move this ball by Phone tilt's Move: the diagram's example.
fn tilt_to_roll() -> Behaviour {
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let tilt = g.add(Op::PhoneTilt);
    let mv = g.add(Op::MoveBy);
    g.link(every, 0, mv, 0);
    g.link(tilt, 0, mv, 2);
    g.behaviour("Tilt to roll")
}

#[test]
fn tilting_a_phone_rolls_the_ball_that_way() {
    let phones = pretend(0);
    let rules = Behaviours::from([(BALL.to_string(), vec![tilt_to_roll()])]);
    let mut g = game(rules, &phones);
    let at = |g: &Game| g.world.pose(1).unwrap().position;

    steps(&mut g, 30);
    assert_eq!(at(&g), Vec3::new(32.0, 0.0, 32.0), "held level: still");

    pose(
        &phones,
        0,
        PretendPose {
            lean_right: 33.0,
            ..Default::default()
        },
    );
    steps(&mut g, 60);
    let p = at(&g);
    assert!(
        (p.x - 37.0).abs() < 0.1,
        "a full lean right goes 5 m in a second: {p}"
    );
    assert!((p.z - 32.0).abs() < 1e-3, "{p}");

    pose(
        &phones,
        0,
        PretendPose {
            tip_away: 33.0,
            ..Default::default()
        },
    );
    steps(&mut g, 60);
    let q = at(&g);
    assert!(
        (q.z - 27.0).abs() < 0.1,
        "tipped away goes ahead, which is -z: {q}"
    );
}

#[test]
fn a_swing_starts_its_chain_once_with_its_strength() {
    let phones = pretend(0);
    let mut b = G::new();
    let swung = b.add(Op::PhoneSwung);
    let count = b.named(Op::ChangeVariable, "swings");
    b.set(count, 1, Value::Number(1.0));
    b.link(swung, 0, count, 0);
    b.keep(swung, swung, 2, "strength");
    b.keep(swung, swung, 1, "phone");
    let mut g = game(on_scene(b.behaviour("Swing")), &phones);
    steps(&mut g, 5);
    phones.lock().unwrap().pretend_move(0, PretendMove::Swing);
    steps(&mut g, 30);
    assert_eq!(var(&g, "swings"), 1.0);
    assert!(var(&g, "strength") > 0.5, "{}", var(&g, "strength"));
    assert_eq!(var(&g, "phone"), 1.0);
}

#[test]
fn a_throw_gives_its_power_angle_and_aim() {
    let phones = pretend(0);
    pose(
        &phones,
        0,
        PretendPose {
            turn_right: 20.0,
            ..Default::default()
        },
    );
    let mut b = G::new();
    let threw = b.add(Op::PhoneThrows);
    b.keep(threw, threw, 2, "power");
    b.keep(threw, threw, 4, "aim");
    let mut g = game(on_scene(b.behaviour("Throw")), &phones);
    steps(&mut g, 2);
    phones.lock().unwrap().pretend_move(0, PretendMove::Throw);
    steps(&mut g, 20);
    assert!(var(&g, "power") > 0.7, "{}", var(&g, "power"));
    assert!((var(&g, "aim") - 20.0).abs() < 0.5, "{}", var(&g, "aim"));
}

#[test]
fn phones_already_in_join_on_the_first_step_and_buttons_start_chains() {
    let phones = pretend(2);
    let mut b = G::new();
    let joins = b.add(Op::PhoneJoins);
    b.keep(joins, joins, 1, "joined");
    let pressed = b.named(Op::PhoneButtonPressed, "a");
    let count = b.named(Op::ChangeVariable, "presses");
    b.set(count, 1, Value::Number(1.0));
    b.link(pressed, 0, count, 0);
    let held = b.named(Op::PhoneButtonHeld, "A");
    b.set(held, 0, Value::Number(3.0));
    // Yes or no goes through an If, because a variable holds a number.
    let every = b.add(Op::EveryStep);
    let iff = b.add(Op::If);
    b.link(every, 0, iff, 0);
    b.link(held, 0, iff, 1);
    let yes = b.named(Op::SetVariable, "held");
    b.set(yes, 1, Value::Number(1.0));
    let no = b.named(Op::SetVariable, "held");
    b.set(no, 1, Value::Number(0.0));
    b.link(iff, 0, yes, 0);
    b.link(iff, 1, no, 0);
    let mut g = game(on_scene(b.behaviour("Buttons")), &phones);
    steps(&mut g, 1);
    assert_eq!(var(&g, "joined"), 3.0, "seat 2 is phone 3");

    phones.lock().unwrap().pretend_button(2, 1, true);
    steps(&mut g, 3);
    assert_eq!(
        var(&g, "presses"),
        1.0,
        "one press, however long it is held"
    );
    assert_eq!(var(&g, "held"), 1.0);
    phones.lock().unwrap().pretend_button(2, 1, false);
    steps(&mut g, 1);
    assert_eq!(var(&g, "held"), 0.0);
}

#[test]
fn pointer_twist_turn_and_count_are_values() {
    let phones = pretend(0);
    pose(
        &phones,
        0,
        PretendPose {
            lean_right: 20.0,
            turn_right: 10.0,
            ..Default::default()
        },
    );
    let mut b = G::new();
    let every = b.add(Op::EveryStep);
    let pointer = b.add(Op::PhonePointer);
    let twist = b.add(Op::PhoneTwist);
    let turn = b.add(Op::PhoneTurn);
    let count = b.add(Op::PhonesJoined);
    let joined = b.add(Op::PhoneJoined);
    b.set(joined, 0, Value::Number(2.0));
    b.keep(every, pointer, 0, "x");
    b.keep(every, twist, 0, "twist");
    b.keep(every, turn, 1, "degrees");
    b.keep(every, count, 0, "count");
    b.keep(every, joined, 0, "two");
    let mut g = game(on_scene(b.behaviour("Values")), &phones);
    steps(&mut g, 2);
    assert!(
        (var(&g, "x") - (0.5 + 10.0 / 40.0)).abs() < 0.02,
        "{}",
        var(&g, "x")
    );
    assert!(var(&g, "twist") > 0.5, "{}", var(&g, "twist"));
    assert!(
        (var(&g, "degrees") - 10.0).abs() < 1.0,
        "{}",
        var(&g, "degrees")
    );
    assert_eq!(var(&g, "count"), 1.0);
    assert_eq!(var(&g, "two"), 0.0, "no phone 2");
}

#[test]
fn buzz_phone_goes_to_drop_motion() {
    let phones = tf_motion::shared();
    phones.lock().unwrap().apply(&FeedMessage::Joined {
        seat: 0,
        name: "Ana".into(),
    });
    let mut b = G::new();
    let start = b.add(Op::PlayStarts);
    let buzz = b.add(Op::BuzzPhone);
    b.link(start, 0, buzz, 0);
    let mut g = game(on_scene(b.behaviour("Buzz")), &phones);
    steps(&mut g, 1);
    assert_eq!(
        phones.lock().unwrap().take_outbox(),
        vec![r#"{"type":"RUMBLE","slot":0,"strength":1,"ms":200}"#.to_owned()]
    );
}

#[test]
fn a_phone_number_out_of_range_pauses_play_and_says_why() {
    let phones = pretend(0);
    let mut b = G::new();
    let every = b.add(Op::EveryStep);
    let twist = b.add(Op::PhoneTwist);
    b.set(twist, 0, Value::Number(9.0));
    b.keep(every, twist, 0, "twist");
    let mut g = game(on_scene(b.behaviour("Nine")), &phones);
    g.step_once(&Actions::default());
    let e = g.error().expect("play pauses");
    assert!(e.message.contains("there is no phone 9"), "{}", e.message);
    assert_eq!(e.title, "Phone twist");
}

#[test]
fn phone_boxes_show_as_csharp() {
    let mut b = G::new();
    let every = b.add(Op::EveryStep);
    let tilt = b.add(Op::PhoneTilt);
    let mv = b.add(Op::MoveBy);
    b.link(every, 0, mv, 0);
    b.link(tilt, 0, mv, 2);
    let swung = b.add(Op::PhoneSwung);
    let buzz = b.add(Op::BuzzPhone);
    b.link(swung, 0, buzz, 0);
    b.link(swung, 1, buzz, 1);
    b.link(swung, 2, buzz, 2);
    let pressed = b.named(Op::PhoneButtonPressed, "B");
    let recentre = b.add(Op::RecentrePhone);
    b.link(pressed, 0, recentre, 0);
    b.link(pressed, 1, recentre, 1);
    let text = csharp::text(&b.behaviour("Phone fun"));
    for want in [
        "void EveryStep(float seconds)",
        "MoveBy(Me, Phone(1f).TiltMove(5f));",
        "void WhenPhoneSwung(int phone, float strength)",
        "BuzzPhone(phone, strength, 0.2f);",
        "void WhenPhoneButtonPressed(int phone, string button)",
        "if (button == \"B\")",
        "RecentrePhone(phone);",
    ] {
        assert!(text.contains(want), "missing {want}\n{text}");
    }
}
