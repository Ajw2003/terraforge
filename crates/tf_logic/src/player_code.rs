//! The player's own rules, as boxes: how it walks and jumps, and which
//! animation it plays. A new project starts with them on The player, so
//! the code the game runs can be read and changed like any other rules;
//! an older project gets them with Show as boxes. They do exactly what the
//! built-in controller (`tf_play::player`) and animation choosing
//! (`tf_anim::locomotion`) do, and tests check that they match.

use tf_graph::{ArrangeSpacing, Graph, InPin, NodeId, NodeKind, OutPin, auto_arrange};
use tf_play::PlayerSettings;

use crate::defs::{MethodDef, Param};
use crate::node::{Behaviour, Behaviours, Field, LogicNode, PLAYER, ThingRef, Value};
use crate::vocab::{Op, PinKind};

/// The names of the two behaviours, so Show as boxes can tell they are there.
pub const MOVEMENT: &str = "Player movement";
pub const ANIMATION: &str = "Player animation";

/// Both behaviours, for a new project or Show as boxes.
pub fn behaviours() -> Vec<Behaviour> {
    vec![movement(), animation()]
}

/// Put the player's rules on The player, unless it has rules already.
/// True when they were added.
pub fn add_to(behaviours: &mut Behaviours) -> bool {
    let list = behaviours.entry(PLAYER.to_owned()).or_default();
    if !list.is_empty() {
        return false;
    }
    *list = self::behaviours();
    true
}

/// Boxes of one chain (an event or a method), laid out on their own and
/// then put under the chains before them.
struct Chain {
    g: Graph<LogicNode>,
    links: Vec<(NodeId, usize, NodeId, usize)>,
    /// Values typed into pins, put in once Calls and Returns have their pins.
    values: Vec<(NodeId, usize, Value)>,
}

impl Chain {
    fn new() -> Self {
        Self {
            g: Graph::new(),
            links: Vec::new(),
            values: Vec::new(),
        }
    }
    fn add(&mut self, op: Op) -> NodeId {
        self.g.add(LogicNode::new(op), [0.0, 0.0])
    }
    fn named(&mut self, op: Op, name: &str) -> NodeId {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        self.g.add(n, [0.0, 0.0])
    }
    fn var(&mut self, name: &str) -> NodeId {
        self.named(Op::GetVariable, name)
    }
    fn set(&mut self, node: NodeId, pin: usize, v: Value) {
        self.values.push((node, pin, v));
    }
    fn link(&mut self, from: NodeId, out: usize, to: NodeId, inp: usize) {
        self.links.push((from, out, to, inp));
    }
    /// A box of `op` with its inputs linked from `ins`, in order.
    fn of(&mut self, op: Op, ins: &[(NodeId, usize)]) -> NodeId {
        let id = self.add(op);
        for (pin, &(from, out)) in ins.iter().enumerate() {
            self.link(from, out, id, pin);
        }
        id
    }
    /// A box of `op` reading the player: Velocity of, Forward and right of.
    fn of_player(&mut self, op: Op) -> NodeId {
        let id = self.add(op);
        self.set(id, 0, Value::Thing(ThingRef::Player));
        id
    }
}

fn field(name: &str, kind: PinKind, start: Value, public: bool) -> Field {
    let mut f = Field::new(name, kind);
    f.start = start;
    f.public = public;
    f
}

fn method(name: &str, params: &[(&str, PinKind)], returns: Option<PinKind>) -> MethodDef {
    MethodDef {
        name: name.into(),
        params: params
            .iter()
            .map(|(n, k)| Param {
                name: (*n).into(),
                kind: *k,
            })
            .collect(),
        returns,
        public: false,
    }
}

/// Size of a box on the canvas, as the app draws it (`graph_view::node_size`).
fn size(n: &LogicNode) -> [f32; 2] {
    let rows = n.input_count().max(n.output_count()) as f32;
    [184.0, 30.0 + 72.0 + 8.0 + rows * 24.0 + 6.0]
}

/// The behaviour made of `chains`, each laid out tidily, one under another.
fn build(name: &str, fields: Vec<Field>, methods: Vec<MethodDef>, chains: Vec<Chain>) -> Behaviour {
    let mut b = Behaviour {
        name: name.into(),
        fields: fields.clone(),
        methods: methods.clone(),
        ..Default::default()
    };
    let mut top = 0.0f32;
    for chain in chains {
        let mut part = Behaviour {
            graph: chain.g,
            fields: fields.clone(),
            methods: methods.clone(),
            ..Default::default()
        };
        // Calls, Methods and Returns get their pins from the methods first.
        part.sync_boxes();
        for (node, pin, v) in chain.values {
            let n = part.graph.node_mut(node).expect("the player's box");
            n.kind.values[pin] = Some(v);
        }
        for (from, out, to, inp) in chain.links {
            part.graph
                .connect(
                    OutPin {
                        node: from,
                        pin: out,
                    },
                    InPin { node: to, pin: inp },
                )
                .expect("the player's boxes link");
        }
        auto_arrange(&mut part.graph, size, ArrangeSpacing::default(), None);
        let left = part
            .graph
            .nodes()
            .iter()
            .map(|n| n.pos[0])
            .fold(f32::MAX, f32::min);
        let high = part
            .graph
            .nodes()
            .iter()
            .map(|n| n.pos[1])
            .fold(f32::MAX, f32::min);
        let low = part
            .graph
            .nodes()
            .iter()
            .map(|n| n.pos[1] + size(&n.kind)[1])
            .fold(f32::MIN, f32::max);
        let mut ids = std::collections::BTreeMap::new();
        for n in part.graph.nodes() {
            let at = [n.pos[0] - left, n.pos[1] - high + top];
            ids.insert(n.id, b.graph.add(n.kind.clone(), at));
        }
        for l in part.graph.links() {
            b.graph
                .connect(
                    OutPin {
                        node: ids[&l.from.node],
                        pin: l.from.pin,
                    },
                    InPin {
                        node: ids[&l.to.node],
                        pin: l.to.pin,
                    },
                )
                .expect("the player's boxes link");
        }
        top += low - high + 120.0;
    }
    b.sync_boxes();
    b
}

fn num(v: f32) -> Value {
    Value::Number(v)
}

/// Player movement: Every step works out a velocity from the keys, counts
/// the jump timers, jumps, walks, slows at walls and turns to face the way
/// it walks. The same as `tf_play::player`'s walking controller.
pub fn movement() -> Behaviour {
    let s = PlayerSettings::default();
    let v2 = PinKind::Vector2;
    let f = PinKind::Number;
    let fields = vec![
        field("walkSpeed", f, num(s.walker.speed), true),
        field("runTimes", f, num(s.run_times), true),
        field("acceleration", f, num(s.acceleration), true),
        field("airControl", f, num(s.air_control), true),
        field("coyoteSeconds", f, num(s.coyote_seconds), true),
        field("jumpBufferSeconds", f, num(s.jump_buffer_seconds), true),
        field("turnDegrees", f, num(s.turn_degrees), true),
        field("velocity", v2, Value::Vector2([0.0; 2]), false),
        field("jumpWanted", f, num(0.0), false),
        field("jumpHeld", PinKind::YesNo, Value::YesNo(false), false),
        field("sinceGround", f, num(0.0), false),
        field("jumped", PinKind::YesNo, Value::YesNo(false), false),
        field("cut", PinKind::YesNo, Value::YesNo(false), false),
    ];
    let methods = vec![
        method("Accelerate", &[("seconds", f)], None),
        method("CountJumpPress", &[("seconds", f)], None),
        method("CountTimeOffGround", &[("seconds", f)], None),
        method("TryToJump", &[], Some(f)),
        method("SlowAtWalls", &[("moved", v2)], None),
        method("FaceWhereItWalks", &[("seconds", f)], None),
    ];

    // Every step: each part, in order, then the walk itself.
    let mut c = Chain::new();
    let step = c.add(Op::EveryStep);
    let accelerate = c.named(Op::Call, "Accelerate");
    let press = c.named(Op::Call, "CountJumpPress");
    let ground = c.named(Op::Call, "CountTimeOffGround");
    let jump = c.named(Op::Call, "TryToJump");
    let walk = c.add(Op::WalkPlayer);
    let walls = c.named(Op::Call, "SlowAtWalls");
    let face = c.named(Op::Call, "FaceWhereItWalks");
    let velocity = c.var("velocity");
    c.link(step, 0, accelerate, 0);
    c.link(step, 1, accelerate, 1);
    c.link(accelerate, 0, press, 0);
    c.link(step, 1, press, 1);
    c.link(press, 0, ground, 0);
    c.link(step, 1, ground, 1);
    c.link(ground, 0, jump, 0);
    c.link(jump, 0, walk, 0);
    c.link(velocity, 0, walk, 1);
    c.link(jump, 1, walk, 2);
    c.link(walk, 0, walls, 0);
    c.link(walk, 1, walls, 1);
    c.link(walls, 0, face, 0);
    c.link(step, 1, face, 1);
    let every_step = c;

    // Accelerate: speed up towards the keys' speed, less in the air.
    let mut c = Chain::new();
    let m = c.named(Op::Method, "Accelerate");
    let local = |c: &mut Chain, name: &str, kind: PinKind, after: NodeId, value: NodeId| {
        let id = c.named(Op::LocalVariable, name);
        if let Some(n) = c.g.node_mut(id) {
            n.kind.ty = Some(kind);
        }
        c.link(after, 0, id, 0);
        c.link(value, 0, id, 1);
        id
    };
    // The keys, no longer than 1 so walking diagonally isn't faster.
    let h = c.named(Op::AxisRaw, "Horizontal");
    let v = c.named(Op::AxisRaw, "Vertical");
    let keys = c.of(Op::MakeVector2, &[(h, 0), (v, 0)]);
    let clamp = c.of(Op::ClampLength, &[(keys, 0)]);
    c.set(clamp, 1, num(1.0));
    let input = local(&mut c, "input", v2, m, clamp);
    // Turned the way the camera looks, across the ground.
    let get_input = c.var("input");
    let parts = c.of(Op::Vector2Parts, &[(get_input, 0)]);
    let dirs = c.of_player(Op::Directions);
    let right = c.of(Op::Scale, &[(dirs, 1), (parts, 0)]);
    let ahead = c.of(Op::Scale, &[(dirs, 0), (parts, 1)]);
    let sum = c.of(Op::Add, &[(right, 0), (ahead, 0)]);
    let along = local(&mut c, "along", PinKind::Position, input, sum);
    // Times the walking speed, and more while Shift is held.
    let get_along = c.var("along");
    let walk_speed = c.var("walkSpeed");
    let at_walk = c.of(Op::Scale, &[(get_along, 0), (walk_speed, 0)]);
    let shift = c.named(Op::IsKeyHeld, "Shift");
    let run_times = c.var("runTimes");
    let run = c.of(Op::PickOne, &[(shift, 0), (run_times, 0)]);
    c.set(run, 2, num(1.0));
    let at_speed = c.of(Op::Scale, &[(at_walk, 0), (run, 0)]);
    let xyz = c.of(Op::PositionParts, &[(at_speed, 0)]);
    let flat = c.of(Op::MakeVector2, &[(xyz, 0), (xyz, 2)]);
    let wanted = local(&mut c, "wanted", v2, along, flat);
    // How much the speed can change this step: less in the air.
    let on_ground = c.add(Op::IsOnGround);
    let air = c.var("airControl");
    let grip = c.of(Op::PickOne, &[(on_ground, 0)]);
    c.set(grip, 1, num(1.0));
    c.link(air, 0, grip, 2);
    let acceleration = c.var("acceleration");
    let accel = c.of(Op::Multiply, &[(acceleration, 0), (grip, 0)]);
    let times = c.of(Op::Multiply, &[(accel, 0), (m, 1)]);
    let most = local(&mut c, "most", f, wanted, times);
    let now = c.var("velocity");
    let get_wanted = c.var("wanted");
    let get_most = c.var("most");
    let towards = c.of(Op::MoveTowards, &[(now, 0), (get_wanted, 0), (get_most, 0)]);
    let set = c.named(Op::SetVariable, "velocity");
    c.link(most, 0, set, 0);
    c.link(towards, 0, set, 1);
    let accelerate = c;

    // CountJumpPress: a jump pressed now still counts for a moment.
    let mut c = Chain::new();
    let m = c.named(Op::Method, "CountJumpPress");
    let held = c.named(Op::IsInputButtonHeld, "Jump");
    let was = c.var("jumpHeld");
    let not_was = c.of(Op::Not, &[(was, 0)]);
    let pressed = c.of(Op::And, &[(held, 0), (not_was, 0)]);
    let local = c.named(Op::LocalVariable, "pressed");
    if let Some(n) = c.g.node_mut(local) {
        n.kind.ty = Some(PinKind::YesNo);
    }
    c.link(m, 0, local, 0);
    c.link(pressed, 0, local, 1);
    let held_now = c.named(Op::IsInputButtonHeld, "Jump");
    let keep = c.named(Op::SetVariable, "jumpHeld");
    c.link(local, 0, keep, 0);
    c.link(held_now, 0, keep, 1);
    let get_pressed = c.var("pressed");
    let if_pressed = c.add(Op::If);
    c.link(keep, 0, if_pressed, 0);
    c.link(get_pressed, 0, if_pressed, 1);
    let buffer = c.var("jumpBufferSeconds");
    let at_least_a_step = c.of(Op::Max, &[(buffer, 0), (m, 1)]);
    let want = c.named(Op::SetVariable, "jumpWanted");
    c.link(if_pressed, 0, want, 0);
    c.link(at_least_a_step, 0, want, 1);
    let fade = c.named(Op::TakeFromVariable, "jumpWanted");
    c.link(if_pressed, 1, fade, 0);
    c.link(m, 1, fade, 1);
    let count_press = c;

    // CountTimeOffGround: how long since the feet were on the ground.
    let mut c = Chain::new();
    let m = c.named(Op::Method, "CountTimeOffGround");
    let on_ground = c.add(Op::IsOnGround);
    let vel = c.of_player(Op::VelocityOf);
    let xyz = c.of(Op::PositionParts, &[(vel, 0)]);
    let not_rising = c.of(Op::AtMost, &[(xyz, 1)]);
    c.set(not_rising, 1, num(0.0));
    let landed = c.of(Op::And, &[(on_ground, 0), (not_rising, 0)]);
    let if_landed = c.add(Op::If);
    c.link(m, 0, if_landed, 0);
    c.link(landed, 0, if_landed, 1);
    let zero = c.named(Op::SetVariable, "sinceGround");
    c.set(zero, 1, num(0.0));
    c.link(if_landed, 0, zero, 0);
    let not_jumped = c.named(Op::SetVariable, "jumped");
    c.set(not_jumped, 1, Value::YesNo(false));
    c.link(zero, 0, not_jumped, 0);
    let count = c.named(Op::ChangeVariable, "sinceGround");
    c.link(if_landed, 1, count, 0);
    c.link(m, 1, count, 1);
    let count_ground = c;

    // TryToJump: jump when a press is waiting and the feet were on the
    // ground a moment ago; letting go early cuts a jump short.
    let mut c = Chain::new();
    let m = c.named(Op::Method, "TryToJump");
    let wanted = c.var("jumpWanted");
    let waiting = c.of(Op::IsMore, &[(wanted, 0)]);
    c.set(waiting, 1, num(0.0));
    let jumped = c.var("jumped");
    let not_jumped = c.of(Op::Not, &[(jumped, 0)]);
    let since = c.var("sinceGround");
    let coyote = c.var("coyoteSeconds");
    let lately = c.of(Op::AtMost, &[(since, 0), (coyote, 0)]);
    let can = c.of(Op::And, &[(not_jumped, 0), (lately, 0)]);
    let go = c.of(Op::And, &[(waiting, 0), (can, 0)]);
    let if_jump = c.add(Op::If);
    c.link(m, 0, if_jump, 0);
    c.link(go, 0, if_jump, 1);
    let used = c.named(Op::SetVariable, "jumpWanted");
    c.set(used, 1, num(0.0));
    c.link(if_jump, 0, used, 0);
    let now_jumped = c.named(Op::SetVariable, "jumped");
    c.set(now_jumped, 1, Value::YesNo(true));
    c.link(used, 0, now_jumped, 0);
    let not_cut = c.named(Op::SetVariable, "cut");
    c.set(not_cut, 1, Value::YesNo(false));
    c.link(now_jumped, 0, not_cut, 0);
    let speed = c.add(Op::JumpSpeed);
    let give = c.named(Op::Return, "TryToJump");
    c.link(not_cut, 0, give, 0);
    c.link(speed, 0, give, 1);
    // Let go while rising: half the up speed, once a jump.
    let jumped2 = c.var("jumped");
    let held = c.named(Op::IsInputButtonHeld, "Jump");
    let let_go = c.of(Op::Not, &[(held, 0)]);
    let cut = c.var("cut");
    let not_yet = c.of(Op::Not, &[(cut, 0)]);
    let vel = c.of_player(Op::VelocityOf);
    let xyz = c.of(Op::PositionParts, &[(vel, 0)]);
    let rising = c.of(Op::IsMore, &[(xyz, 1)]);
    c.set(rising, 1, num(0.0));
    let a = c.of(Op::And, &[(jumped2, 0), (let_go, 0)]);
    let b = c.of(Op::And, &[(not_yet, 0), (rising, 0)]);
    let cut_now = c.of(Op::And, &[(a, 0), (b, 0)]);
    let if_cut = c.add(Op::If);
    c.link(if_jump, 1, if_cut, 0);
    c.link(cut_now, 0, if_cut, 1);
    let half = c.of(Op::Multiply, &[(xyz, 1)]);
    c.set(half, 1, num(0.5));
    let lower = c.of(Op::MakePosition, &[(xyz, 0), (half, 0), (xyz, 2)]);
    let slow = c.add(Op::SetVelocity);
    c.link(if_cut, 0, slow, 0);
    c.set(slow, 1, Value::Thing(ThingRef::Player));
    c.link(lower, 0, slow, 2);
    let mark = c.named(Op::SetVariable, "cut");
    c.set(mark, 1, Value::YesNo(true));
    c.link(slow, 0, mark, 0);
    let none = c.named(Op::Return, "TryToJump");
    c.set(none, 1, num(0.0));
    c.link(mark, 0, none, 0);
    let none2 = c.named(Op::Return, "TryToJump");
    c.set(none2, 1, num(0.0));
    c.link(if_cut, 1, none2, 0);
    let try_jump = c;

    // SlowAtWalls: something in the way, so don't keep pushing at full speed.
    let mut c = Chain::new();
    let m = c.named(Op::Method, "SlowAtWalls");
    let moved_len = c.of(Op::VectorLength, &[(m, 1)]);
    let velocity = c.var("velocity");
    let len = c.of(Op::VectorLength, &[(velocity, 0)]);
    let half = c.of(Op::Multiply, &[(len, 0)]);
    c.set(half, 1, num(0.5));
    let blocked = c.of(Op::IsLess, &[(moved_len, 0), (half, 0)]);
    let if_blocked = c.add(Op::If);
    c.link(m, 0, if_blocked, 0);
    c.link(blocked, 0, if_blocked, 1);
    let set = c.named(Op::SetVariable, "velocity");
    c.link(if_blocked, 0, set, 0);
    c.link(m, 1, set, 1);
    let moved = c.of(Op::Vector2Parts, &[(m, 1)]);
    let vel = c.of_player(Op::VelocityOf);
    let xyz = c.of(Op::PositionParts, &[(vel, 0)]);
    let back = c.of(Op::MakePosition, &[(moved, 0), (xyz, 1), (moved, 1)]);
    let tell = c.add(Op::SetVelocity);
    c.set(tell, 1, Value::Thing(ThingRef::Player));
    c.link(set, 0, tell, 0);
    c.link(back, 0, tell, 2);
    let walls = c;

    // FaceWhereItWalks: turn a little each step towards where it walks.
    let mut c = Chain::new();
    let m = c.named(Op::Method, "FaceWhereItWalks");
    let velocity = c.var("velocity");
    let len = c.of(Op::VectorLength, &[(velocity, 0)]);
    let moving = c.of(Op::IsMore, &[(len, 0)]);
    c.set(moving, 1, num(0.1));
    let if_moving = c.add(Op::If);
    c.link(m, 0, if_moving, 0);
    c.link(moving, 0, if_moving, 1);
    let parts = c.of(Op::Vector2Parts, &[(velocity, 0)]);
    let way = c.of(Op::Atan2, &[(parts, 0), (parts, 1)]);
    let deg = c.add(Op::Rad2Deg);
    let way_deg = c.of(Op::Multiply, &[(way, 0), (deg, 0)]);
    let facing = c.add(Op::PlayerFacing);
    let turn = c.var("turnDegrees");
    let most = c.of(Op::Multiply, &[(turn, 0), (m, 1)]);
    let towards = c.of(
        Op::MoveTowardsAngle,
        &[(facing, 0), (way_deg, 0), (most, 0)],
    );
    let set = c.add(Op::SetPlayerFacing);
    c.link(if_moving, 0, set, 0);
    c.link(towards, 0, set, 1);
    let face = c;

    build(
        MOVEMENT,
        fields,
        methods,
        vec![
            every_step,
            accelerate,
            count_press,
            count_ground,
            try_jump,
            walls,
            face,
        ],
    )
}

/// Player animation: Every step picks Idle, Walk, Run, Jump or Fall from
/// how the player moves, and plays it as fast as the feet move. The same as
/// `tf_anim::locomotion::Animator`'s choosing.
pub fn animation() -> Behaviour {
    let s = PlayerSettings::default();
    let f = PinKind::Number;
    let t = PinKind::Text;
    let fields = vec![
        field("walkSpeed", f, num(s.walker.speed), true),
        field("fadeSeconds", f, num(0.15), true),
        field("inAir", f, num(0.0), false),
    ];
    let methods = vec![
        method("CountTimeInAir", &[("seconds", f)], None),
        method("PickAnimation", &[], Some(t)),
        method("AnimationSpeed", &[("animation", t)], Some(f)),
    ];

    let mut c = Chain::new();
    let step = c.add(Op::EveryStep);
    let count = c.named(Op::Call, "CountTimeInAir");
    let pick = c.named(Op::Call, "PickAnimation");
    let play = c.add(Op::PlayAnimation);
    let fade = c.var("fadeSeconds");
    let playing = c.add(Op::PlayingAnimation);
    let speed = c.named(Op::Call, "AnimationSpeed");
    let set_speed = c.add(Op::SetAnimationSpeed);
    c.link(step, 0, count, 0);
    c.link(step, 1, count, 1);
    c.link(count, 0, pick, 0);
    c.link(pick, 0, play, 0);
    c.link(pick, 1, play, 1);
    c.link(fade, 0, play, 2);
    c.link(play, 0, speed, 0);
    c.link(playing, 0, speed, 1);
    c.link(speed, 0, set_speed, 0);
    c.link(speed, 1, set_speed, 1);
    let every_step = c;

    let mut c = Chain::new();
    let m = c.named(Op::Method, "CountTimeInAir");
    let on_ground = c.add(Op::IsOnGround);
    let if_ground = c.add(Op::If);
    c.link(m, 0, if_ground, 0);
    c.link(on_ground, 0, if_ground, 1);
    let zero = c.named(Op::SetVariable, "inAir");
    c.set(zero, 1, num(0.0));
    c.link(if_ground, 0, zero, 0);
    let add = c.named(Op::ChangeVariable, "inAir");
    c.link(if_ground, 1, add, 0);
    c.link(m, 1, add, 1);
    let count = c;

    // PickAnimation: rising is Jump, a while in the air is Fall, a moment
    // in the air keeps what plays, and on the ground the speed decides.
    let mut c = Chain::new();
    let m = c.named(Op::Method, "PickAnimation");
    let on_ground = c.add(Op::IsOnGround);
    let in_air = c.of(Op::Not, &[(on_ground, 0)]);
    let vel = c.of_player(Op::VelocityOf);
    let xyz = c.of(Op::PositionParts, &[(vel, 0)]);
    let flat = c.of(Op::MakeVector2, &[(xyz, 0), (xyz, 2)]);
    let speed = c.of(Op::VectorLength, &[(flat, 0)]);
    let ret = |c: &mut Chain, from: NodeId, pin: usize, what: Option<&str>| {
        let r = c.named(Op::Return, "PickAnimation");
        c.link(from, pin, r, 0);
        if let Some(w) = what {
            c.set(r, 1, Value::Text(w.into()));
        }
        r
    };
    let rising = c.of(Op::IsMore, &[(xyz, 1)]);
    c.set(rising, 1, num(0.5));
    let jumping = c.of(Op::And, &[(in_air, 0), (rising, 0)]);
    let if_jump = c.add(Op::If);
    c.link(m, 0, if_jump, 0);
    c.link(jumping, 0, if_jump, 1);
    ret(&mut c, if_jump, 0, Some("Jump"));
    let seconds = c.var("inAir");
    let long = c.of(Op::IsMore, &[(seconds, 0)]);
    c.set(long, 1, num(0.2));
    let falling = c.of(Op::And, &[(in_air, 0), (long, 0)]);
    let if_fall = c.add(Op::If);
    c.link(if_jump, 1, if_fall, 0);
    c.link(falling, 0, if_fall, 1);
    ret(&mut c, if_fall, 0, Some("Fall"));
    let if_air = c.add(Op::If);
    c.link(if_fall, 1, if_air, 0);
    c.link(in_air, 0, if_air, 1);
    let playing = c.add(Op::PlayingAnimation);
    let keep = ret(&mut c, if_air, 0, None);
    c.link(playing, 0, keep, 1);
    let still = c.of(Op::IsLess, &[(speed, 0)]);
    c.set(still, 1, num(0.2));
    let if_still = c.add(Op::If);
    c.link(if_air, 1, if_still, 0);
    c.link(still, 0, if_still, 1);
    ret(&mut c, if_still, 0, Some("Idle"));
    let walk_speed = c.var("walkSpeed");
    let at_least = c.of(Op::Max, &[(walk_speed, 0)]);
    c.set(at_least, 1, num(0.5));
    let run_from = c.of(Op::Multiply, &[(at_least, 0)]);
    c.set(run_from, 1, num(1.2));
    let fast = c.of(Op::IsMore, &[(speed, 0), (run_from, 0)]);
    let if_fast = c.add(Op::If);
    c.link(if_still, 1, if_fast, 0);
    c.link(fast, 0, if_fast, 1);
    ret(&mut c, if_fast, 0, Some("Run"));
    ret(&mut c, if_fast, 1, Some("Walk"));
    let pick = c;

    // AnimationSpeed: as fast as the feet move, from half to twice normal.
    let mut c = Chain::new();
    let m = c.named(Op::Method, "AnimationSpeed");
    let stride = c.of(Op::StrideOf, &[(m, 1)]);
    let steps = c.of(Op::IsMore, &[(stride, 0)]);
    c.set(steps, 1, num(0.0));
    let if_steps = c.add(Op::If);
    c.link(m, 0, if_steps, 0);
    c.link(steps, 0, if_steps, 1);
    let vel = c.of_player(Op::VelocityOf);
    let xyz = c.of(Op::PositionParts, &[(vel, 0)]);
    let flat = c.of(Op::MakeVector2, &[(xyz, 0), (xyz, 2)]);
    let speed = c.of(Op::VectorLength, &[(flat, 0)]);
    let rate = c.of(Op::Divide, &[(speed, 0), (stride, 0)]);
    let clamped = c.of(Op::Clamp, &[(rate, 0)]);
    c.set(clamped, 1, num(0.5));
    c.set(clamped, 2, num(2.0));
    let give = c.named(Op::Return, "AnimationSpeed");
    c.link(if_steps, 0, give, 0);
    c.link(clamped, 0, give, 1);
    let normal = c.named(Op::Return, "AnimationSpeed");
    c.set(normal, 1, num(1.0));
    c.link(if_steps, 1, normal, 0);
    let rate = c;

    build(
        ANIMATION,
        fields,
        methods,
        vec![every_step, count, pick, rate],
    )
}
