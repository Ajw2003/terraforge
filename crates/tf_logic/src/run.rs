//! Running behaviours in Play mode: every fixed step, each event box that
//! fires starts its chain, and the chain runs to its end or to a Wait.

use std::collections::BTreeMap;
use std::sync::Arc;

use tf_core::glam::{Quat, Vec3};
use tf_graph::{Graph, NodeId, OutPin};
use tf_physics::{Event, STEP};
use tf_play::{Actions, PlayWorld, Problem};

use crate::items::Items;
use crate::names;
use crate::node::{Behaviours, LogicNode, PLAYER, SCENE, ThingRef, Value};
use crate::plan::{Plan, Src};
use crate::rotation;
use crate::scripts::{
    ScriptCommand, ScriptError, ScriptEvent, ScriptInstance, ScriptMade, ScriptMessage,
    ScriptStart, ScriptStep, ScriptThing, Scripts,
};
use crate::types::{Typing, VarRef};
use crate::vocab::{Elem, Op, PinKind};

mod arith;
mod fast;
mod library;

mod phones;

/// More box runs than this in one chain in one step pause play: a Repeat
/// that is far too big can't freeze the editor. Each chain has its own
/// count, so a game with many things each running a small chain never
/// reaches it.
pub const MAX_RUNS_A_STEP: usize = 10_000;

/// How long Show text stays up, in seconds.
pub const TEXT_SECONDS: f32 = 4.0;

/// A key going down or up, by its name as the Key box has it ("E", "Space").
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyChange {
    Pressed(String),
    Released(String),
}

/// A mistake found while playing. Play pauses and the box is named.
#[derive(Clone, Debug, PartialEq)]
pub struct LogicError {
    /// What has the behaviour: [`SCENE`] or a Library or model key.
    pub key: String,
    /// Which of its behaviours.
    pub behaviour: usize,
    pub behaviour_name: String,
    /// The box it happened at, for a Logic graph.
    pub node: Option<NodeId>,
    /// The box's title, or the C# class.
    pub title: String,
    pub message: String,
    /// For a C# script: the file and line, when known.
    pub file: Option<String>,
    pub line: Option<u32>,
}

impl LogicError {
    /// One line for the strip above the view.
    pub fn line(&self) -> String {
        match (&self.file, self.line) {
            (Some(f), Some(l)) => format!(
                "{} stopped at {f} line {l}: {}",
                self.behaviour_name, self.message
            ),
            _ => format!(
                "{} stopped at {}: {}",
                self.behaviour_name, self.title, self.message
            ),
        }
    }
}

/// What came in for one step: events, keys and messages, read once and
/// handed to the graphs and the scripts alike.
#[derive(Default)]
struct Inputs {
    /// A frame's run of Every frame, with its seconds, not a step.
    frame: Option<f32>,
    /// Things shown, hidden or destroyed last step, for the scripts.
    life: Vec<(u64, Op)>,
    first: bool,
    events: Vec<Event>,
    fired: Vec<(Option<u64>, Op, Vec<Value>)>,
    keys: Vec<KeyChange>,
    messages: Vec<ScriptMessage>,
    /// What the phones did since the last step.
    phone_events: Vec<(usize, tf_motion::PhoneEvent)>,
    buttons: Vec<String>,
    values: Vec<(String, f32)>,
    /// The character's clips that ended since the last step.
    clips_ended: Vec<String>,
}

/// A Show screen or Hide screen from a graph or a script, by screen name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenChange {
    Show(String),
    Hide(String),
}

/// A Play a sound from a graph or a script.
#[derive(Clone, Debug, PartialEq)]
pub struct SoundPlay {
    /// The name in the box, as typed: [`find_sound`] matches it to a file.
    pub name: String,
    /// Where it plays from; none for the whole scene's rules.
    pub at: Option<Vec3>,
    /// The thing it plays from, and follows; none for the whole scene's.
    pub from: Option<u64>,
    pub what: SoundDo,
}

/// What an Animation box asks of the character.
#[derive(Clone, Debug, PartialEq)]
pub enum AnimDo {
    /// Play this clip, fading in over these seconds (0: at once).
    Play(String, f32),
    Stop,
    Speed(f32),
}

/// A Play effect or Stop effects box, for the app to show.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectDo {
    /// The effect's name as typed; empty for Stop effects.
    pub name: String,
    /// The thing it plays on and follows; None for the player.
    pub on: Option<u64>,
    pub offset: Vec3,
    /// Stop the effects on the thing instead.
    pub stop: bool,
}

/// What the Colours and light boxes set: Unity's renderer.material.color
/// on things and the sun's Light.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looks {
    /// Each thing's tint (r, g, b, 0 to 1), by play id.
    pub colours: BTreeMap<u64, [f32; 3]>,
    /// The sunlight's colour, in place of the weather's.
    pub sun_colour: Option<[f32; 3]>,
    /// The sunlight's brightness: 1 as the weather has it.
    pub sun_brightness: Option<f32>,
}

/// What a sound box does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SoundDo {
    /// Play it once: Play a sound.
    #[default]
    Once,
    /// Play it until stopped.
    Loop,
    /// Stop it, or every sound from the thing when the name is empty.
    Stop,
    Volume(f32),
    Pitch(f32),
}

/// A sound's name as Play a sound matches it to a file: no ending, and
/// spaces, dashes and underscores the same, in any case.
pub fn sound_key(name: &str) -> String {
    let name = name.trim();
    let stem = std::path::Path::new(name)
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or(name);
    names::key(&stem.replace(['_', '-'], " "))
}

/// The scene sound file a Play a sound box means: the file itself
/// ("coin.wav"), or its name without the ending and with spaces, dashes
/// and underscores the same ("Coin" for "coin.wav", "Big coin" for
/// "big_coin.ogg"), in any case.
pub fn find_sound<'a>(name: &str, files: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let key = |s: &str| names::key(&s.replace(['_', '-'], " "));
    let want = key(name.trim());
    if want.is_empty() {
        return None;
    }
    let files: Vec<&str> = files.into_iter().collect();
    files
        .iter()
        .find(|f| f.eq_ignore_ascii_case(name.trim()))
        .or_else(|| {
            files.iter().find(|f| {
                let stem = std::path::Path::new(f)
                    .file_stem()
                    .and_then(|x| x.to_str())
                    .unwrap_or(f);
                key(stem) == want
            })
        })
        .copied()
}

/// What one frame did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameFrame {
    pub steps: u32,
    pub dropped: bool,
    pub problems: Vec<Problem>,
    /// A mistake in a behaviour paused play this frame.
    pub error: Option<LogicError>,
}

/// One behaviour running on one thing.
struct Instance {
    key: String,
    behaviour: usize,
    name: String,
    /// Its behaviour's C# class name, for Field of and Set field of.
    class: String,
    /// The thing it belongs to; none for the scene's own behaviours.
    me: Option<u64>,
    /// The behaviour's fields on this thing, in [`crate::Behaviour::fields`] order.
    fields: Vec<Value>,
    /// Types and scope of its graph, worked out once when play starts.
    typing: Arc<Typing>,
    /// Its graph's tables, worked out once when play starts.
    plan: Arc<Plan>,
    /// Timer name to the step it ends on.
    timers: BTreeMap<String, u64>,
    /// Repeating timers' steps between ends, by name.
    repeats: BTreeMap<String, u64>,
    /// Turned on (Unity's enabled): off, its When boxes start nothing but
    /// When shown, hidden and destroyed.
    on: bool,
    /// Made while playing (on a copy) and its When play starts hasn't run:
    /// it runs at the start of the next step, as Unity's Start does.
    fresh: bool,
}

/// Each behaviour's types and tables, by owner key and place in its list.
type Typings = BTreeMap<(String, usize), (Arc<Typing>, Arc<Plan>)>;

#[derive(Clone, Copy, Debug)]
enum Item {
    /// Go on along this flow pin.
    Out(OutPin),
    /// Run this box.
    Run(NodeId),
    /// A Repeat's next turn: its i, and how many turns it has. Each turn is
    /// put on the stack as the one before it ends, not all at the start.
    Turn(NodeId, i32, i32),
    /// Where this loop's turns end: Break goes on from below it.
    LoopEnd(NodeId),
    /// Check this While's bool, and run another turn if it is true.
    WhileCheck(NodeId),
    /// Take this For each's next item, and run a turn with it.
    Each(NodeId),
    /// The method a Call box ran ends here: go back to the caller.
    CallEnd,
}

/// A graph with the tables worked out for it when play started. It answers
/// the questions the runner asks of a graph (a box by id, what is linked to
/// a pin) from the tables, without searching.
#[derive(Clone, Copy)]
pub(crate) struct Code<'a> {
    pub g: &'a Graph<LogicNode>,
    pub plan: &'a Plan,
}

impl<'a> Code<'a> {
    pub fn node(&self, id: NodeId) -> Option<&'a tf_graph::Node<LogicNode>> {
        self.plan.node(self.g, id)
    }
}

/// Go on along output `pin` of `node`: the boxes its flow link goes to are
/// run next, in link order.
fn go(stack: &mut Vec<Item>, plan: &Plan, node: NodeId, pin: usize) {
    for &n in plan.next(OutPin { node, pin }).iter().rev() {
        stack.push(Item::Run(n));
    }
}

/// What a Call box puts aside while its method runs, to have it back after:
/// the caller's own values, as each C# method call has its own.
struct Frame {
    call: NodeId,
    event: NodeId,
    event_values: Vec<Value>,
    locals: BTreeMap<NodeId, Value>,
    indices: BTreeMap<NodeId, i32>,
    eaches: BTreeMap<NodeId, Going>,
}

/// Calls inside calls deeper than this stop play, as C# runs out of stack.
const DEEPEST_CALLS: usize = 200;

/// A For each on its way through a list.
struct Going {
    items: Items,
    /// Lists are checked for changes; arrays aren't, as in C#.
    list: bool,
    version: u64,
    next: usize,
    item: Value,
}

/// One chain on its way: started by an event, perhaps waiting.
struct Task {
    instance: usize,
    event: NodeId,
    /// The event's values (Seconds, Other), output pin 1 onwards.
    event_values: Vec<Value>,
    stack: Vec<Item>,
    /// The step it carries on at, while waiting.
    wake: u64,
    /// Local variables, by the Local variable box that made them. They
    /// live as long as the chain, as a C# method's locals do (across a
    /// Wait too, as in an async method).
    locals: BTreeMap<NodeId, Value>,
    /// Each Repeat's i, for the turn running now.
    indices: BTreeMap<NodeId, i32>,
    /// Each For each going now.
    eaches: BTreeMap<NodeId, Going>,
    /// The callers waiting for the methods running now, innermost last.
    frames: Vec<Frame>,
    /// What each Call box's method gave back.
    results: BTreeMap<NodeId, Value>,
    /// Values of a box's other outputs, by box and pin: a Ray's Thing, Point,
    /// Normal and Distance.
    outs: BTreeMap<(NodeId, usize), Value>,
    /// What a Return box is giving back, on its way to the Call.
    returned: Option<Value>,
    /// Started by When hidden or When destroyed: it runs though its thing is away.
    life: bool,
}

/// What a chain did when it stopped running.
enum Ran {
    Done,
    Waiting,
}

/// Play mode with behaviours: the running world and the rules on it.
pub struct Game {
    pub world: PlayWorld,
    /// Shared, so a step can read your own types while it runs the rules.
    behaviours: Arc<Behaviours>,
    instances: Vec<Instance>,
    waiting: Vec<Task>,
    /// Things shown, hidden or destroyed this step, for When shown, When
    /// hidden and When destroyed at the next.
    life: Vec<(u64, Op)>,
    /// Sent this step, delivered next step.
    messages: Vec<ScriptMessage>,
    keys: Vec<KeyChange>,
    /// Keys held, the mouse and the axes, for the Keys and mouse boxes.
    controls: crate::input::InputState,
    /// The controls changed since the scripts last heard.
    controls_changed: bool,
    /// Buttons pressed since the last step.
    buttons: Vec<String>,
    /// Values a screen set since the last step, for the scripts.
    ui_values: Vec<(String, f32)>,
    /// Values C# scripts and screens set, by lower-case name.
    values: BTreeMap<String, f32>,
    /// Show screen and Hide screen, waiting for the UI to take them.
    screens: Vec<ScreenChange>,
    /// Play a sound: the sound's name and where it plays from, waiting for
    /// the editor (or a built game) to play them.
    sounds: Vec<SoundPlay>,
    /// Sounds playing now, by the name they were started with and the
    /// thing they play from, as the app last said.
    playing_sounds: Vec<(String, Option<u64>)>,
    /// Animation boxes since the app last took them.
    animations: Vec<AnimDo>,
    /// Effect boxes since the app last took them.
    effects: Vec<EffectDo>,
    looks: Looks,
    /// The character's clip playing now, and those that ended since the
    /// last step, as the app last said.
    clip_playing: Option<String>,
    clips_ended: Vec<String>,
    started: bool,
    text: Option<(String, u64)>,
    stop: bool,
    /// The scene playing, for Scene name.
    scene_name: String,
    /// A Load scene ran: the scene to play next, when this step ends.
    scene_request: Option<String>,
    /// Lines Write to the log boxes wrote since the last call.
    logged: Vec<String>,
    error: Option<LogicError>,
    seed: u64,
    /// Values kept between plays (PlayerPrefs).
    saved: crate::SavedValues,
    /// Saved values changed since the app last wrote them.
    saved_changed: bool,
    /// The scripts haven't heard the saved values as they are now.
    saved_for_scripts: bool,
    scripts: Option<Box<dyn Scripts>>,
    script_instances: Vec<ScriptInstance>,
    script_names: Vec<(String, usize, String)>,
    /// Phones through Drop Motion, and what they did this step.
    phones: Option<tf_motion::SharedPhones>,
    phone_step: tf_motion::PhoneStep,
    /// Work out number and bool maths on plain numbers (`crate::fast`).
    /// Off only in tests that check it gives the usual answers.
    fast: bool,
    /// Types and tables for every behaviour, for copies made while playing.
    typings: Arc<Typings>,
    /// Copies the boxes made (and copies of what was attached to a script's
    /// copy) that the C# scripts hear about next step, with what each was
    /// copied from.
    made_for_scripts: Vec<(u64, u64)>,
    /// Shared (static) fields, by class and field name: one value for every
    /// thing a behaviour is on, kept here and in each instance's fields.
    statics: BTreeMap<(String, String), Value>,
    /// Call on boxes running inside each other now, for C#'s stack limit.
    calls_on: usize,
    /// The character's animation as Play animation and Set animation
    /// speed boxes left it.
    animation: Animation,
    /// Some rules play the character's animations, so the editor's own
    /// choosing is off.
    animation_driven: bool,
    /// How fast each animation's feet cover the ground, by its name.
    strides: BTreeMap<String, f32>,
}

/// The animations Play animation can play: the ones a walking character has.
pub const ANIMATIONS: [&str; 5] = ["Idle", "Walk", "Run", "Jump", "Fall"];

/// The animation of that name, any case and spaces at the ends.
fn animation_named(name: &str) -> Option<&'static str> {
    ANIMATIONS
        .into_iter()
        .find(|a| a.eq_ignore_ascii_case(name.trim()))
}

/// What game rules asked the character's animation to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    /// One of [`ANIMATIONS`].
    pub name: String,
    /// Seconds to fade into it from the one before.
    pub fade: f32,
    /// How fast it plays: 1 is normal.
    pub speed: f32,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            name: "Idle".into(),
            fade: 0.0,
            speed: 1.0,
        }
    }
}

impl Game {
    /// Start the behaviours on `world`: the scene's once, and a Library
    /// object's on every copy of it in the game.
    pub fn new(world: PlayWorld, behaviours: &Behaviours) -> Self {
        // Every variable a box names is declared, as when a scene opens, so
        // rules made in code run as they always did.
        let mut behaviours = behaviours.clone();
        for b in behaviours.values_mut().flatten() {
            if b.script.is_none() {
                b.declare_missing();
                if b.script.is_none() {
                    b.sync_boxes();
                }
            }
        }
        crate::others::link_scene(&mut behaviours);
        let behaviours = &behaviours;
        let typings: Typings = behaviours
            .iter()
            .flat_map(|(key, list)| {
                list.iter()
                    .enumerate()
                    .filter(|(_, b)| b.script.is_none())
                    .map(|(i, b)| {
                        let typing = Typing::of(b);
                        let plan = Plan::of(&b.graph, &typing);
                        ((key.clone(), i), (Arc::new(typing), Arc::new(plan)))
                    })
            })
            .collect();
        let mut instances = Vec::new();
        for key in behaviours.keys() {
            let owners: Vec<Option<u64>> = if key == SCENE {
                vec![None]
            } else if key == PLAYER {
                vec![Some(PlayWorld::player_id())]
            } else {
                world.things_with_key(key).map(Some).collect()
            };
            for me in owners {
                instances.extend(new_instances(behaviours, &typings, key, me, None));
            }
        }
        Self {
            world,
            behaviours: Arc::new(behaviours.clone()),
            instances,
            waiting: Vec::new(),
            life: Vec::new(),
            messages: Vec::new(),
            keys: Vec::new(),
            controls: Default::default(),
            controls_changed: false,
            buttons: Vec::new(),
            ui_values: Vec::new(),
            values: BTreeMap::new(),
            screens: Vec::new(),
            sounds: Vec::new(),
            playing_sounds: Vec::new(),
            animations: Vec::new(),
            effects: Vec::new(),
            looks: Looks::default(),
            clip_playing: None,
            clips_ended: Vec::new(),
            started: false,
            text: None,
            stop: false,
            scene_name: String::new(),
            scene_request: None,
            logged: Vec::new(),
            error: None,
            seed: 0x9E37_79B9_7F4A_7C15,
            saved: Default::default(),
            saved_changed: false,
            saved_for_scripts: true,
            scripts: None,
            script_instances: Vec::new(),
            script_names: Vec::new(),
            phones: None,
            phone_step: tf_motion::PhoneStep::default(),
            fast: true,
            typings: Arc::new(typings),
            made_for_scripts: Vec::new(),
            statics: BTreeMap::new(),
            calls_on: 0,
            animation: Animation::default(),
            animation_driven: uses_box(behaviours, Op::PlayAnimation),
            strides: BTreeMap::new(),
        }
        .with_shared_fields()
        .with_driven_player(behaviours)
    }

    /// Rules that walk the player turn the built-in walking off.
    fn with_driven_player(mut self, behaviours: &Behaviours) -> Self {
        if uses_box(behaviours, Op::WalkPlayer) {
            self.world.set_player_driven(true);
        }
        self
    }

    /// What game rules asked the character's animation to do, when some
    /// rules play its animations (otherwise the editor picks them itself).
    pub fn animation(&self) -> Option<&Animation> {
        self.animation_driven.then_some(&self.animation)
    }

    /// How fast the feet cover the ground in each animation, metres a
    /// second, for Stride of. Call before the first step.
    pub fn set_strides<'a>(&mut self, strides: impl IntoIterator<Item = (&'a str, f32)>) {
        self.strides = strides
            .into_iter()
            .filter_map(|(n, s)| animation_named(n).map(|n| (n.to_owned(), s)))
            .collect();
    }

    /// Like [`Game::new`], with the C# behaviours run by `scripts`. A script
    /// that can't start (its class is missing, say) is a mistake to fix.
    pub fn with_scripts(
        world: PlayWorld,
        behaviours: &Behaviours,
        mut scripts: Box<dyn Scripts>,
    ) -> Result<Self, LogicError> {
        let mut game = Self::new(world, behaviours);
        let mut names = Vec::new();
        for (key, list) in behaviours {
            let owners: Vec<Option<u64>> = if key == SCENE {
                vec![None]
            } else if key == PLAYER {
                vec![Some(PlayWorld::player_id())]
            } else {
                game.world.things_with_key(key).map(Some).collect()
            };
            for (b, behaviour) in list.iter().enumerate() {
                if behaviour.script.is_none() {
                    continue;
                }
                let class = behaviour.class();
                names.push((key.clone(), b, behaviour.name.clone()));
                for me in &owners {
                    game.script_instances.push(ScriptInstance {
                        class: class.clone(),
                        key: key.clone(),
                        behaviour: b,
                        me: *me,
                        tweaks: behaviour
                            .tweaks
                            .iter()
                            .map(|(k, v)| (k.clone(), *v))
                            .collect(),
                    });
                }
            }
        }
        game.script_names = names;
        let ids: Vec<u64> = game.world.all_things().map(|(id, _)| id).collect();
        let things = ids
            .into_iter()
            .filter_map(|id| game.script_thing(id))
            .collect();
        let start = ScriptStart {
            instances: game.script_instances.clone(),
            player: PlayWorld::player_id(),
            things,
        };
        if let Err(e) = scripts.start(&start) {
            return Err(game.script_error(e));
        }
        game.scripts = Some(scripts);
        Ok(game)
    }

    /// Turn the plain-number maths off or on. It is on unless a test turns
    /// it off to check that it gives the usual answers.
    #[doc(hidden)]
    pub fn set_fast_maths(&mut self, on: bool) {
        self.fast = on;
    }

    /// Lines the C# scripts printed since the last call, oldest first.
    pub fn take_printed(&mut self) -> Vec<String> {
        let mut lines = std::mem::take(&mut self.logged);
        lines.extend(
            self.scripts
                .as_mut()
                .map(|s| s.take_printed())
                .unwrap_or_default(),
        );
        lines
    }

    /// How many C# behaviours are running, one per thing they are on.
    pub fn running_scripts(&self) -> usize {
        self.script_instances.len()
    }

    fn script_error(&self, e: ScriptError) -> LogicError {
        let found = self
            .script_instances
            .iter()
            .find(|i| i.class == e.class)
            .or_else(|| self.script_instances.first());
        let (key, behaviour) =
            found.map_or((SCENE.to_owned(), 0), |i| (i.key.clone(), i.behaviour));
        let name = self
            .script_names
            .iter()
            .find(|(k, b, _)| *k == key && *b == behaviour)
            .map_or_else(|| "A C# script".to_owned(), |(_, _, n)| n.clone());
        LogicError {
            key,
            behaviour,
            behaviour_name: name,
            node: None,
            title: if e.class.is_empty() {
                "C#".into()
            } else {
                e.class
            },
            message: e.message,
            file: e.file,
            line: e.line,
        }
    }

    /// One frame: turn the view, then run the steps the time owes. Key
    /// changes are handed to the first step.
    pub fn frame(&mut self, seconds: f32, actions: &Actions, keys: &[KeyChange]) -> GameFrame {
        self.keys.extend_from_slice(keys);
        self.world.look(actions.look);
        let (steps, dropped) = self.world.clock.advance(seconds);
        let mut out = GameFrame {
            dropped,
            ..Default::default()
        };
        for _ in 0..steps {
            out.steps += 1;
            if let Some(e) = self.step(actions) {
                out.error = Some(e);
                break;
            }
            if self.stop {
                break;
            }
        }
        // Frames start with the first step, which starts the rules.
        if out.error.is_none() && !self.stop && !self.world.clock.paused && self.started {
            out.error = self.run_frame(seconds);
        }
        out.problems = self.world.take_problems();
        out
    }

    /// Every frame's chains and methods, once after this frame's steps, as
    /// Unity's Update. At Game speed 0 no step runs, so the frame takes the
    /// keys and screen buttons: a pause menu still works.
    fn run_frame(&mut self, seconds: f32) -> Option<LogicError> {
        if self.error.is_some() {
            return None;
        }
        let speed = self.world.clock.speed.max(0.0);
        let mut inputs = Inputs {
            frame: Some(seconds.max(0.0) * speed),
            ..Default::default()
        };
        if speed == 0.0 {
            inputs.keys = std::mem::take(&mut self.keys);
            inputs.buttons = std::mem::take(&mut self.buttons);
            // shortcut: axes ease by a step per frame here, as C#'s Input does.
            self.controls.begin_step(&inputs.keys, STEP);
        }
        let now = self.world.clock.steps;
        let behaviours = Arc::clone(&self.behaviours);
        let mut result = self.run_rules(&behaviours, now, &inputs);
        if result.is_ok() && self.scripts.is_some() {
            result = self.run_scripts_frame(now, &inputs);
        }
        // A key goes down once: later frames before the next step don't
        // see it go down again, as Unity's GetKeyDown.
        self.controls.clear_edges();
        self.free_destroyed();
        match result {
            Ok(()) => None,
            Err(e) => {
                self.world.clock.paused = true;
                self.error = Some(e.clone());
                Some(e)
            }
        }
    }

    /// The C# behaviours' EveryFrame, and what they asked for.
    fn run_scripts_frame(&mut self, now: u64, inputs: &Inputs) -> Result<(), LogicError> {
        let frame = crate::scripts::ScriptFrame {
            seconds: inputs.frame.unwrap_or(0.0),
            speed: self.world.clock.speed,
            keys: inputs.keys.clone(),
            buttons: inputs.buttons.clone(),
        };
        let Some(scripts) = self.scripts.as_mut() else {
            return Ok(());
        };
        let world = &self.world;
        let mut ask = |q: crate::ScriptAsk| answer(world, q);
        let commands = match scripts.frame_asking(&frame, &mut ask) {
            Ok(c) => c,
            Err(e) => return Err(self.script_error(e)),
        };
        self.apply_commands(now, commands)
    }

    /// The mouse over the game view this frame, for the Keys and mouse boxes
    /// and `Input` in C#. Call it before `frame`.
    pub fn point(&mut self, p: crate::input::Pointer) {
        self.controls.point(p);
    }

    /// The first gamepad's sticks and triggers this frame. Call it before
    /// `frame`; its buttons come as keys (Pad A and the rest).
    pub fn pad(&mut self, pad: crate::input::Pad) {
        self.controls.set_pad(pad);
    }

    /// The game's own controls (Unity's Input Manager entries). Call it
    /// before the first step; C# scripts get them with the next step.
    pub fn set_controls(&mut self, controls: &[crate::input::Control]) {
        self.controls.set_controls(controls);
        self.controls_changed = true;
    }

    /// The values saved in earlier plays (PlayerPrefs). Call it before the
    /// first step.
    pub fn set_saved(&mut self, saved: crate::SavedValues) {
        self.saved = saved;
        self.saved_for_scripts = true;
    }

    /// Every saved value as it is now.
    pub fn saved(&self) -> &crate::SavedValues {
        &self.saved
    }

    /// True once after the saved values change, so the app writes them.
    pub fn take_saved_changed(&mut self) -> bool {
        std::mem::take(&mut self.saved_changed)
    }

    fn save(&mut self, key: String, value: crate::SavedValue) {
        self.saved.insert(key, value);
        self.saved_changed = true;
    }

    /// Keys held, the mouse and the axes as the last step saw them.
    pub fn controls(&self) -> &crate::input::InputState {
        &self.controls
    }

    /// One step now, even while paused (the Step button).
    pub fn step_once(&mut self, actions: &Actions) -> GameFrame {
        let error = self.step(actions);
        GameFrame {
            steps: 1,
            dropped: false,
            problems: self.world.take_problems(),
            error,
        }
    }

    /// Text from Show text that is still up.
    pub fn shown_text(&self) -> Option<&str> {
        match &self.text {
            Some((t, until)) if *until > self.world.clock.steps => Some(t),
            _ => None,
        }
    }

    /// The playing scene's name, for Scene name and C#'s
    /// `SceneManager.GetActiveScene().name`. Call it before the first step.
    pub fn set_scene_name(&mut self, name: &str) {
        self.scene_name = name.to_owned();
    }

    /// The scene a Load scene asked for, once.
    pub fn take_scene_request(&mut self) -> Option<String> {
        self.scene_request.take()
    }

    /// A Stop play box ran.
    pub fn stop_requested(&self) -> bool {
        self.stop
    }

    /// The mistake that paused play, until play goes on.
    pub fn error(&self) -> Option<&LogicError> {
        self.error.as_ref()
    }

    /// Clear the mistake so play can go on (the person pressed Go on).
    pub fn clear_error(&mut self) {
        self.error = None;
    }

    /// How many behaviours are running, one per thing they are on.
    pub fn running(&self) -> usize {
        self.instances.len()
    }

    /// Buttons the player pressed on a screen. When a button is pressed boxes
    /// and `WhenButtonPressed` hear them on the next step.
    pub fn press_buttons(&mut self, names: &[String]) {
        self.buttons.extend(names.iter().cloned());
    }

    /// A message from a screen's button. When a message arrives boxes and
    /// `WhenMessageArrives` hear it on the next step.
    pub fn send_message(&mut self, name: &str) {
        self.messages.push(ScriptMessage::to_all(name.trim()));
    }

    /// Show screen and Hide screen since the last call, oldest first.
    pub fn take_screen_changes(&mut self) -> Vec<ScreenChange> {
        std::mem::take(&mut self.screens)
    }

    /// Play a sound since the last call, oldest first.
    /// The sounds playing now, by the name each was started with and the
    /// thing it plays from, for Is sound playing. Call it each frame.
    pub fn set_playing_sounds(&mut self, playing: Vec<(String, Option<u64>)>) {
        self.playing_sounds = playing;
    }

    /// The effects the Play effect and Stop effects boxes asked for since
    /// the last call.
    pub fn take_effects(&mut self) -> Vec<EffectDo> {
        std::mem::take(&mut self.effects)
    }

    /// The colours and sunlight the Colours and light boxes have set.
    pub fn looks(&self) -> &Looks {
        &self.looks
    }

    /// What the Animation boxes asked of the character since the last call.
    pub fn take_animations(&mut self) -> Vec<AnimDo> {
        std::mem::take(&mut self.animations)
    }

    /// The character's clip playing now, and the clips that came to their
    /// end, for Is animation playing and When an animation ends. Call it
    /// each frame.
    pub fn set_animation(&mut self, playing: Option<String>, ended: Vec<String>) {
        self.clip_playing = playing;
        self.clips_ended.extend(ended);
    }

    fn sound_playing(&self, name: &str, from: Option<u64>) -> bool {
        let want = sound_key(name);
        self.playing_sounds
            .iter()
            .any(|(n, f)| *f == from && sound_key(n) == want)
    }

    pub fn take_sounds(&mut self) -> Vec<SoundPlay> {
        std::mem::take(&mut self.sounds)
    }

    /// After a step: what destroyed things' rules kept is freed.
    fn free_destroyed(&mut self) {
        for inst in &mut self.instances {
            if let Some(me) = inst.me
                && !inst.fields.is_empty()
                && !self.life.iter().any(|(t, _)| *t == me)
                && !self.world.is_active(me)
                && self.world.pose(me).is_none()
            {
                inst.fields = Vec::new();
            }
        }
    }

    /// Whether `inst`'s thing is hidden or destroyed, so its rules wait.
    fn away(world: &PlayWorld, inst: &Instance) -> bool {
        inst.me.is_some_and(|id| !world.is_active(id))
    }

    /// Destroy, Hide or Show, from a box or a script.
    fn act_on(&mut self, op: Op, id: u64) {
        match op {
            Op::Destroy => {
                if self.world.destroy(id) {
                    self.life.push((id, Op::WhenDestroyed));
                    // Its rules stop for good. Their fields are freed once
                    // this step's chains are done (see free_destroyed).
                    for inst in self.instances.iter_mut().filter(|i| i.me == Some(id)) {
                        inst.timers.clear();
                    }
                    let gone: Vec<usize> = self
                        .instances
                        .iter()
                        .enumerate()
                        .filter(|(_, i)| i.me == Some(id))
                        .map(|(n, _)| n)
                        .collect();
                    self.waiting.retain(|t| !gone.contains(&t.instance));
                }
            }
            Op::Hide | Op::Show => {
                let on = op == Op::Show;
                if self.world.pose(id).is_some() && self.world.is_active(id) != on {
                    self.world.set_active(id, on);
                    self.life
                        .push((id, if on { Op::WhenShown } else { Op::WhenHidden }));
                }
            }
            _ => {}
        }
    }

    /// The public fields of an instance's behaviour, with their places.
    fn public_fields<'a>(&'a self, i: &'a Instance) -> impl Iterator<Item = (usize, &'a str)> + 'a {
        self.behaviours
            .get(&i.key)
            .and_then(|l| l.get(i.behaviour))
            .map(|b| b.fields.as_slice())
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter(|(_, f)| f.public)
            .map(|(n, f)| (n, f.name.as_str()))
    }

    /// The value a screen shows for `name`: the scene's own public field of
    /// that name first, then any behaviour's, then one a C# script or a
    /// screen set. Names match ignoring case, spaces and punctuation, so
    /// "high score" finds `highScore`. None if nothing has it yet.
    pub fn ui_value(&self, name: &str) -> Option<f32> {
        let find = |scene: bool| {
            self.instances
                .iter()
                .filter(|i| (i.key == SCENE) == scene)
                .find_map(|i| {
                    self.public_fields(i)
                        .find(|(_, n)| names::same_name(n, name))
                        .and_then(|(at, _)| i.fields.get(at))
                        .filter(|v| v.kind().is_number() || v.kind() == PinKind::YesNo)
                        .map(Value::number)
                })
        };
        find(true)
            .or_else(|| find(false))
            .or_else(|| self.values.get(&names::key(name)).copied())
    }

    /// A screen's slider, toggle or Set a value action set `name`: every
    /// public field of that name takes it (an int field drops the
    /// fraction, as C#'s cast does), and C# scripts' fields and `Vars` do on
    /// the next step.
    pub fn set_ui_value(&mut self, name: &str, v: f32) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let mut hits = Vec::new();
        for (n, i) in self.instances.iter().enumerate() {
            for (at, field) in self.public_fields(i) {
                if names::same_name(field, name) {
                    hits.push((n, at));
                }
            }
        }
        for (n, at) in hits {
            if let Some(slot) = self.instances[n].fields.get_mut(at)
                && (slot.kind().is_number() || slot.kind() == PinKind::YesNo)
            {
                *slot = Value::Number(v).cast(slot.kind());
                self.share_field(n, at);
            }
        }
        self.values.insert(names::key(name), v);
        self.ui_values
            .retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        self.ui_values.push((name.to_owned(), v));
    }

    /// A field's value, as a float, on the first copy running this behaviour.
    pub fn variable(&self, key: &str, behaviour: usize, name: &str) -> Option<f32> {
        self.field_value(key, behaviour, name).map(|v| v.number())
    }

    /// A field's value on the first copy running this behaviour.
    pub fn field_value(&self, key: &str, behaviour: usize, name: &str) -> Option<Value> {
        let b = self.behaviours.get(key)?.get(behaviour)?;
        let at = b.field(name)?;
        self.instances
            .iter()
            .find(|i| i.key == key && i.behaviour == behaviour)
            .and_then(|i| i.fields.get(at).cloned())
    }

    /// A field's value on one thing, such as a copy made while playing.
    pub fn field_value_on(
        &self,
        key: &str,
        behaviour: usize,
        me: u64,
        name: &str,
    ) -> Option<Value> {
        let b = self.behaviours.get(key)?.get(behaviour)?;
        let at = b.field(name)?;
        self.instances
            .iter()
            .find(|i| i.key == key && i.behaviour == behaviour && i.me == Some(me))
            .and_then(|i| i.fields.get(at).cloned())
    }

    fn step(&mut self, actions: &Actions) -> Option<LogicError> {
        // A mistake holds the game where it happened until it is cleared.
        if let Some(e) = &self.error {
            return Some(e.clone());
        }
        self.world.begin_step();
        let now = self.world.clock.steps;
        let inputs = self.gather();
        let behaviours = Arc::clone(&self.behaviours);
        let mut result = self.run_rules(&behaviours, now, &inputs);
        if result.is_ok() && self.scripts.is_some() {
            result = self.run_scripts(now, &inputs);
        }
        self.free_destroyed();
        self.world.end_step(actions);
        match result {
            Ok(()) => None,
            Err(e) => {
                self.world.clock.paused = true;
                self.error = Some(e.clone());
                Some(e)
            }
        }
    }

    fn graph<'a>(behaviours: &'a Behaviours, i: &Instance) -> Option<&'a Graph<LogicNode>> {
        behaviours
            .get(&i.key)
            .and_then(|l| l.get(i.behaviour))
            .map(|b| &b.graph)
    }

    /// Read this step's events, keys and messages once.
    fn gather(&mut self) -> Inputs {
        let player = PlayWorld::player_id();
        let as_ref = |id: Option<tf_physics::ThingId>| match id {
            None => ThingRef::Nobody,
            Some(t) if t.0 == player => ThingRef::Player,
            Some(t) => ThingRef::Id(t.0),
        };
        let events = self.world.take_events();
        let mut fired: Vec<(Option<u64>, Op, Vec<Value>)> = Vec::new();
        for e in &events {
            match *e {
                Event::Entered { zone, other } => fired.push((
                    Some(zone.0),
                    Op::SomethingEnters,
                    vec![Value::Thing(as_ref(Some(other)))],
                )),
                Event::Left { zone, other } => fired.push((
                    Some(zone.0),
                    Op::SomethingLeaves,
                    vec![Value::Thing(as_ref(Some(other)))],
                )),
                Event::Touched { a, b, touch } => {
                    let values = |other, t: tf_physics::Touch| {
                        vec![
                            Value::Thing(as_ref(other)),
                            Value::Position(t.point.to_array()),
                            Value::Position(t.normal.to_array()),
                            Value::Number(t.speed),
                        ]
                    };
                    if let Some(x) = a {
                        fired.push((Some(x.0), Op::SomethingTouches, values(b, touch)));
                    }
                    if let Some(y) = b {
                        fired.push((Some(y.0), Op::SomethingTouches, values(a, touch.flipped())));
                    }
                }
                Event::Untouched { a, b } => {
                    for (me, other) in [(a, b), (b, a)] {
                        if let Some(me) = me {
                            fired.push((
                                Some(me.0),
                                Op::SomethingStopsTouching,
                                vec![Value::Thing(as_ref(other))],
                            ));
                        }
                    }
                }
            }
        }
        let first = !self.started;
        self.started = true;
        let life = std::mem::take(&mut self.life);
        fired.extend(life.iter().map(|&(id, op)| (Some(id), op, Vec::new())));
        let phone_events = self.read_phones(first);
        let keys = std::mem::take(&mut self.keys);
        self.controls.begin_step(&keys, STEP);
        Inputs {
            first,
            events,
            fired,
            keys,
            messages: std::mem::take(&mut self.messages),
            buttons: std::mem::take(&mut self.buttons),
            values: std::mem::take(&mut self.ui_values),
            clips_ended: std::mem::take(&mut self.clips_ended),
            phone_events,
            frame: None,
            life,
        }
    }

    /// The C# behaviours' step: hand them what came in, then do what they asked.
    fn run_scripts(&mut self, now: u64, inputs: &Inputs) -> Result<(), LogicError> {
        let mut events = Vec::new();
        for e in &inputs.events {
            match *e {
                Event::Entered { zone, other } => events.push(ScriptEvent::Enters {
                    me: zone.0,
                    other: Some(other.0),
                }),
                Event::Left { zone, other } => events.push(ScriptEvent::Leaves {
                    me: zone.0,
                    other: Some(other.0),
                }),
                Event::Touched { a, b, touch } => {
                    for (me, other, touch) in [(a, b, touch), (b, a, touch.flipped())] {
                        if let Some(me) = me {
                            events.push(ScriptEvent::Touches {
                                me: me.0,
                                other: other.map(|t| t.0),
                                touch,
                            });
                        }
                    }
                }
                Event::Untouched { a, b } => {
                    for (me, other) in [(a, b), (b, a)] {
                        if let Some(me) = me {
                            events.push(ScriptEvent::StopsTouching {
                                me: me.0,
                                other: other.map(|t| t.0),
                            });
                        }
                    }
                }
            }
        }
        for &(me, op) in &inputs.life {
            events.push(match op {
                Op::WhenShown => ScriptEvent::Shown { me },
                Op::WhenHidden => ScriptEvent::Hidden { me },
                _ => ScriptEvent::Destroyed { me },
            });
        }
        let moved = self
            .world
            .moved_poses()
            .map(|(id, p, size)| (id, p.position, p.rotation.to_array(), size))
            .collect();
        let gone = self.world.gone().collect();
        let step = ScriptStep {
            step: now,
            first: inputs.first,
            player: self.world.player_position(),
            yaw: self.world.view().yaw,
            moved,
            gone,
            events,
            keys: inputs.keys.clone(),
            messages: inputs.messages.clone(),
            buttons: inputs.buttons.clone(),
            values: inputs.values.clone(),
            phones: self.phones.as_ref().map(|_| self.phone_step.clone()),
            made: std::mem::take(&mut self.made_for_scripts)
                .into_iter()
                .filter_map(|(id, original)| {
                    Some(ScriptMade {
                        thing: self.script_thing(id)?,
                        original,
                    })
                })
                .collect(),
            attached: self.world.attached().collect(),
            controls: std::mem::take(&mut self.controls_changed)
                .then(|| self.controls.controls().to_vec()),
            layers: inputs.first.then(|| self.world.layers().names.clone()),
            speed: self.world.clock.speed,
            saved: std::mem::take(&mut self.saved_for_scripts).then(|| self.saved.clone()),
            scene: inputs.first.then(|| self.scene_name.clone()),
            playing: self.playing_sounds.clone(),
            clip: self.clip_playing.clone(),
            clips_ended: inputs.clips_ended.clone(),
            mouse: (
                Some(self.controls.position.to_array()),
                self.controls.moved.to_array(),
                self.controls.wheel,
            ),
            pad: self.controls.pad.to_array(),
        };
        let Some(scripts) = self.scripts.as_mut() else {
            return Ok(());
        };
        let world = &self.world;
        let mut ask = |q: crate::ScriptAsk| answer(world, q);
        let commands = match scripts.step_asking(&step, &mut ask) {
            Ok(c) => c,
            Err(e) => return Err(self.script_error(e)),
        };
        self.apply_commands(now, commands)
    }

    /// Do what the scripts asked for, in order.
    fn apply_commands(&mut self, now: u64, commands: Vec<ScriptCommand>) -> Result<(), LogicError> {
        for c in commands {
            match c {
                ScriptCommand::Set(id, p) => {
                    self.world.set_position(id, p);
                }
                ScriptCommand::Turn(id, q) => {
                    self.world
                        .set_rotation(id, Quat::from_array(rotation::normalize(q)));
                }
                ScriptCommand::Size(id, s) => {
                    self.world.set_scale(id, s.max(0.0));
                }
                ScriptCommand::Copy {
                    id,
                    original,
                    position,
                    rotation: q,
                } => {
                    let pose = tf_play::Pose {
                        position,
                        rotation: Quat::from_array(rotation::normalize(q)),
                    };
                    match self.world.make_copy_as(original, id, pose) {
                        Ok(made) => {
                            self.add_copies(&made);
                            // The script made the first; it learns its name
                            // and gets the copies of what was attached.
                            self.made_for_scripts.extend(made);
                        }
                        Err(e) => return Err(self.script_error(command_error(&e, "copy"))),
                    }
                }
                ScriptCommand::Attach(id, Some(parent)) => {
                    if let Err(e) = self.world.attach(id, parent) {
                        return Err(self.script_error(command_error(&e, "attach")));
                    }
                }
                ScriptCommand::Attach(id, None) => {
                    self.world.detach(id);
                }
                ScriptCommand::Push(id, v) => {
                    if !self.world.push(id, v) {
                        let e = ScriptError {
                            class: String::new(),
                            file: None,
                            line: None,
                            message: "only things set to Pushed by physics can be pushed. Change its Moves in the Physics section.".into(),
                        };
                        return Err(self.script_error(e));
                    }
                }
                ScriptCommand::Text(t) => self.text = Some((t, now + steps_for(TEXT_SECONDS))),
                ScriptCommand::Message(m) => self.messages.push(ScriptMessage::to_all(m)),
                ScriptCommand::MessageTo(to, name, value) => self.messages.push(ScriptMessage {
                    name,
                    to: Some(to),
                    value,
                }),
                ScriptCommand::Stop => self.stop = true,
                ScriptCommand::LoadScene(name) => self.scene_request = Some(name),
                ScriptCommand::ShowScreen(n) => self.screens.push(ScreenChange::Show(n)),
                ScriptCommand::HideScreen(n) => self.screens.push(ScreenChange::Hide(n)),
                ScriptCommand::Destroy(id) => self.act_on(Op::Destroy, id),
                ScriptCommand::SetActive(id, on) => {
                    self.act_on(if on { Op::Show } else { Op::Hide }, id)
                }
                ScriptCommand::PlaySound(name, from) => {
                    let at = from.and_then(|id| self.world.pose(id)).map(|p| p.position);
                    self.sounds.push(SoundPlay {
                        name,
                        at,
                        from,
                        what: SoundDo::Once,
                    });
                }
                ScriptCommand::Animation(a) => self.animations.push(a),
                ScriptCommand::Effect(e) => self.effects.push(e),
                ScriptCommand::Colour(id, c) => {
                    self.looks.colours.insert(id, c);
                }
                ScriptCommand::SunColour(c) => self.looks.sun_colour = Some(c),
                ScriptCommand::SunBrightness(b) => self.looks.sun_brightness = Some(b.max(0.0)),
                ScriptCommand::Sound(name, from, what) => {
                    let at = from.and_then(|id| self.world.pose(id)).map(|p| p.position);
                    self.sounds.push(SoundPlay {
                        name,
                        at,
                        from,
                        what,
                    });
                }
                ScriptCommand::Value(n, v) => {
                    self.values.insert(names::key(&n), v);
                }
                // A script's Rigidbody checked the thing is pushed by physics
                // before it set these, so a refusal here changes nothing.
                ScriptCommand::Velocity(id, v) => {
                    self.world.set_velocity(id, v);
                }
                ScriptCommand::Spin(id, v) => {
                    self.world.set_angular_velocity(id, v);
                }
                ScriptCommand::Force(id, f, mode) => {
                    self.world.add_force(id, f, mode);
                }
                ScriptCommand::Gravity(id, on) => {
                    self.world.set_gravity(id, on);
                }
                ScriptCommand::Speed(s) => self.world.clock.speed = s.max(0.0),
                ScriptCommand::Save(key, value) => {
                    self.saved.insert(key, value);
                    self.saved_changed = true;
                }
                ScriptCommand::DeleteSaved(key) => {
                    self.saved_changed |= self.saved.remove(&key).is_some();
                }
                ScriptCommand::DeleteAllSaved => {
                    self.saved_changed |= !self.saved.is_empty();
                    self.saved.clear();
                }
                ScriptCommand::Layer(id, layer) => {
                    self.world.set_layer(id, layer);
                }
                ScriptCommand::IgnoreLayers(a, b, ignore) => {
                    self.world.ignore_layers(a, b, ignore);
                }
                ScriptCommand::Buzz(seat, strength, seconds) => {
                    self.buzz(seat, strength, seconds);
                }
                ScriptCommand::Recentre(seat) => self.recentre(seat),
            }
        }
        Ok(())
    }

    /// Every chain that starts or carries on this step, in a fixed order, so
    /// the same input always gives the same game.
    fn run_rules(
        &mut self,
        behaviours: &Behaviours,
        now: u64,
        inputs: &Inputs,
    ) -> Result<(), LogicError> {
        let mut tasks: Vec<Task> = Vec::new();
        // After every step's chains start after all the others.
        let mut late: Vec<Task> = Vec::new();
        // When this is made starts before every When play starts.
        let mut early: Vec<Task> = Vec::new();
        let frame = inputs.frame;
        // Chains that were waiting carry on first, in the order they waited.
        // Waits and timers count steps, so a frame wakes none.
        if frame.is_none() {
            let (ready, still): (Vec<Task>, Vec<Task>) = std::mem::take(&mut self.waiting)
                .into_iter()
                .partition(|t| t.wake <= now);
            self.waiting = still;
            tasks.extend(ready);
        }
        let fired = &inputs.fired;
        let keys = &inputs.keys;
        let messages = &inputs.messages;
        let buttons = &inputs.buttons;
        let first = inputs.first;

        for (idx, inst) in self.instances.iter_mut().enumerate() {
            let Some(graph) = Self::graph(behaviours, inst) else {
                continue;
            };
            // Hidden things' rules wait (their timers too); destroyed
            // things' rules have stopped. Only When hidden and When
            // destroyed start for them.
            let away = Self::away(&self.world, inst);
            let lives = |op: Op| {
                fired
                    .iter()
                    .any(|(w, o, _)| *o == op && w.is_some() && *w == inst.me)
            };
            if away && !lives(Op::WhenHidden) && !lives(Op::WhenDestroyed) {
                continue;
            }
            let ended: Vec<String> = inst
                .timers
                .iter()
                .filter(|(_, end)| frame.is_none() && !away && **end <= now)
                .map(|(n, _)| n.clone())
                .collect();
            for n in &ended {
                match inst.repeats.get(n) {
                    Some(&every) => {
                        inst.timers.insert(n.clone(), now + every.max(1));
                    }
                    None => {
                        inst.timers.remove(n);
                    }
                }
            }
            // Only the event boxes can start a chain.
            let plan = Arc::clone(&inst.plan);
            for &event in &plan.events {
                let Some(node) = plan.node(graph, event) else {
                    continue;
                };
                let k = &node.kind;
                let start = |values: Vec<Value>| Task {
                    instance: idx,
                    event: node.id,
                    event_values: values,
                    stack: vec![Item::Out(OutPin {
                        node: node.id,
                        pin: 0,
                    })],
                    wake: 0,
                    locals: BTreeMap::new(),
                    indices: BTreeMap::new(),
                    eaches: BTreeMap::new(),
                    frames: Vec::new(),
                    results: BTreeMap::new(),
                    outs: BTreeMap::new(),
                    returned: None,
                    life: false,
                };
                let same = |name: &str| k.name.trim().eq_ignore_ascii_case(name.trim());
                let life = matches!(k.op, Op::WhenShown | Op::WhenHidden | Op::WhenDestroyed);
                if (away || !inst.on) && !life {
                    continue;
                }
                match k.op {
                    Op::WhenShown | Op::WhenHidden | Op::WhenDestroyed => {
                        for (who, op, _) in fired {
                            if *op == k.op && who.is_some() && *who == inst.me {
                                let mut t = start(vec![]);
                                t.life = true;
                                tasks.push(t);
                            }
                        }
                    }
                    Op::WhenMade if frame.is_none() && (first || inst.fresh) => {
                        early.push(start(vec![]));
                    }
                    Op::EveryFrame => {
                        if let Some(seconds) = frame {
                            tasks.push(start(vec![Value::Number(seconds)]));
                        }
                    }
                    Op::PlayStarts | Op::EveryStep | Op::AfterEveryStep if frame.is_some() => {}
                    Op::PlayStarts if first || inst.fresh => tasks.push(start(vec![])),
                    Op::EveryStep => tasks.push(start(vec![Value::Number(STEP)])),
                    Op::AfterEveryStep => late.push(start(vec![Value::Number(STEP)])),
                    Op::KeyPressed | Op::KeyReleased => {
                        for c in keys {
                            let hit = match c {
                                KeyChange::Pressed(n) => k.op == Op::KeyPressed && same(n),
                                KeyChange::Released(n) => k.op == Op::KeyReleased && same(n),
                            };
                            if hit {
                                tasks.push(start(vec![]));
                            }
                        }
                    }
                    Op::TimerEnds => {
                        for n in &ended {
                            if same(n) {
                                tasks.push(start(vec![]));
                            }
                        }
                    }
                    Op::MessageArrives => {
                        for m in messages {
                            if same(&m.name) && (m.to.is_none() || m.to == inst.me) {
                                tasks.push(start(vec![Value::Number(m.value)]));
                            }
                        }
                    }
                    Op::ClipEnds => {
                        for n in &inputs.clips_ended {
                            if k.name.trim().is_empty() || same(n) {
                                tasks.push(start(vec![Value::Text(n.clone())]));
                            }
                        }
                    }
                    Op::ButtonPressed => {
                        for n in buttons {
                            if same(n) {
                                tasks.push(start(vec![]));
                            }
                        }
                    }
                    Op::SomethingEnters
                    | Op::SomethingLeaves
                    | Op::SomethingTouches
                    | Op::SomethingStopsTouching => {
                        for (who, op, values) in fired {
                            if *op == k.op && inst.me.is_some() && *who == inst.me {
                                tasks.push(start(values.clone()));
                            }
                        }
                    }
                    op if op.is_phone() && op.is_event() => {
                        for values in phones::fires(k, &inputs.phone_events) {
                            tasks.push(start(values));
                        }
                    }
                    _ => {}
                }
            }
            if frame.is_none() {
                inst.fresh = false;
            }
        }
        tasks.splice(0..0, early);
        tasks.extend(late);

        for mut task in tasks {
            if self.stop {
                break;
            }
            if !task.life && Self::away(&self.world, &self.instances[task.instance]) {
                // Destroyed or hidden by an earlier chain this step: a
                // waiting chain of a hidden thing waits on.
                if self
                    .world
                    .pose(self.instances[task.instance].me.unwrap_or(u64::MAX))
                    .is_some()
                {
                    self.waiting.push(task);
                }
                continue;
            }
            let Some(g) = Self::graph(behaviours, &self.instances[task.instance]) else {
                continue;
            };
            let plan = Arc::clone(&self.instances[task.instance].plan);
            let graph = &Code { g, plan: &plan };
            // Each chain has its own limit: a loop that never stops is in one
            // chain, so a game with many things running small chains never
            // reaches it.
            let mut runs = 0usize;
            match self.run_task(graph, &mut task, now, &mut runs)? {
                Ran::Done => {}
                Ran::Waiting => {
                    // After a Wait, it waits on as its thing's other chains do.
                    task.life = false;
                    self.waiting.push(task);
                }
            }
        }
        Ok(())
    }

    /// The layers a Ray or Things near box looks at: its Layers input, or
    /// Unity's `default` on a box saved before it had one.
    fn mask(
        &mut self,
        graph: &Code,
        task: &Task,
        node: NodeId,
        pin: usize,
        default: u32,
        runs: &mut usize,
    ) -> Result<u32, LogicError> {
        let typed = graph
            .node(node)
            .and_then(|n| n.kind.values.get(pin))
            .is_some_and(Option::is_some);
        if graph.plan.source(node, pin).is_none() && !typed {
            return Ok(default);
        }
        Ok(self.input(graph, task, node, pin, runs)?.int() as u32)
    }

    /// A layer number from a box, checked to be one of the 32.
    fn layer_number(
        &self,
        graph: &Code,
        task: &Task,
        node: NodeId,
        layer: i32,
    ) -> Result<u8, LogicError> {
        u8::try_from(layer)
            .ok()
            .filter(|&l| l < tf_physics::LAYERS)
            .ok_or_else(|| {
                self.error_at(graph, task, node, format!(
                    "there is no layer {layer}: layers go from 0 to 31. A Layer box gives -1 for a name that isn't one of your layers."
                ))
            })
    }

    #[cold]
    #[inline(never)]
    fn error_at(&self, graph: &Code, task: &Task, node: NodeId, message: String) -> LogicError {
        let inst = &self.instances[task.instance];
        LogicError {
            key: inst.key.clone(),
            behaviour: inst.behaviour,
            behaviour_name: if inst.name.is_empty() {
                "A behaviour".into()
            } else {
                inst.name.clone()
            },
            node: Some(node),
            title: graph
                .node(node)
                .map_or_else(|| "a box".into(), |n| n.kind.title()),
            message,
            file: None,
            line: None,
        }
    }

    fn run_task(
        &mut self,
        graph: &Code,
        task: &mut Task,
        now: u64,
        runs: &mut usize,
    ) -> Result<Ran, LogicError> {
        while let Some(item) = task.stack.pop() {
            match item {
                Item::Out(out) => {
                    for &n in graph.plan.next(out).iter().rev() {
                        task.stack.push(Item::Run(n));
                    }
                }
                Item::Turn(id, turn, times) => {
                    if turn < times {
                        task.indices.insert(id, turn);
                        task.stack.push(Item::Turn(id, turn + 1, times));
                        go(&mut task.stack, graph.plan, id, 0);
                    }
                }
                Item::LoopEnd(id) => {
                    task.eaches.remove(&id);
                }
                Item::CallEnd => {
                    let Some(f) = task.frames.pop() else { continue };
                    let back = task.returned.take();
                    let want = graph.node(f.call).and_then(|n| n.kind.returns);
                    task.event = f.event;
                    task.event_values = f.event_values;
                    task.locals = f.locals;
                    task.indices = f.indices;
                    task.eaches = f.eaches;
                    if let Some(k) = want {
                        let v = match back {
                            Some(v) => v,
                            None => self.default_value(task, k),
                        };
                        task.results.insert(f.call, v);
                    }
                }
                Item::WhileCheck(id) => {
                    *runs += 1;
                    if *runs > MAX_RUNS_A_STEP {
                        return Err(self.error_at(graph, task, id, format!(
                            "this While went round more than {MAX_RUNS_A_STEP} times in one step, so play paused. Something in Each time has to make its bool (yes or no) false, or use Break."
                        )));
                    }
                    if self.input(graph, task, id, 1, runs)?.yes() {
                        task.stack.push(Item::WhileCheck(id));
                        go(&mut task.stack, graph.plan, id, 0);
                    }
                }
                Item::Each(id) => {
                    let Some(g) = task.eaches.get_mut(&id) else {
                        continue;
                    };
                    if g.list && g.items.version() != g.version {
                        return Err(self.error_at(graph, task, id,
                            "the list changed while For each was going through it, so play paused. C# stops here too (InvalidOperationException). Change the list after the loop, or go through it with Repeat and Get item.".into()));
                    }
                    if let Some(item) = g.items.get(g.next) {
                        g.next += 1;
                        g.item = item;
                        task.stack.push(Item::Each(id));
                        go(&mut task.stack, graph.plan, id, 0);
                    }
                }
                Item::Run(id) => {
                    *runs += 1;
                    if *runs > MAX_RUNS_A_STEP {
                        return Err(self.error_at(
                            graph,
                            task,
                            id,
                            format!(
                                "more than {MAX_RUNS_A_STEP} boxes ran in this chain in one step, so play paused. A Repeat may be too big."
                            ),
                        ));
                    }
                    let Some(node) = graph.node(id) else { continue };
                    let op = node.kind.op;
                    match op {
                        Op::MoveBy | Op::SetPosition => {
                            let thing = self.input(graph, task, id, 1, runs)?.thing();
                            let v = Vec3::from(self.input(graph, task, id, 2, runs)?.position());
                            let target = match thing {
                                ThingRef::Id(t) => t,
                                ThingRef::Player => {
                                    return Err(self.error_at(
                                        graph,
                                        task,
                                        id,
                                        "game rules can't move the player yet.".into(),
                                    ));
                                }
                                _ => {
                                    return Err(self.error_at(graph, task, id, "there is no thing to move. Link one to Thing, or put this behaviour on a thing.".into()));
                                }
                            };
                            let from = self.world.pose(target).map_or(Vec3::ZERO, |p| p.position);
                            let to = if op == Op::MoveBy { from + v } else { v };
                            self.world.set_position(target, to);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetRotation | Op::Turn | Op::LookAt | Op::SetSize => {
                            self.thing_action(graph, task, id, op, runs)?;
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::CallOn => {
                            self.call_on(graph, task, id, now, runs)?;
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetFieldOf => {
                            let thing = if node.kind.shared {
                                ThingRef::Nobody
                            } else {
                                self.input(graph, task, id, 1, runs)?.thing()
                            };
                            let v = self.input(graph, task, id, 2, runs)?;
                            let (class, name) = (node.kind.name.trim(), node.kind.member.trim());
                            match self.reach(thing, class, name, node.kind.shared) {
                                Ok(Some((i, at))) => {
                                    if let Some(slot) = self.instances[i].fields.get_mut(at) {
                                        *slot = v.cast(slot.kind());
                                    }
                                    self.share_field(i, at);
                                }
                                Ok(None) => {
                                    let kind = node.kind.ty.unwrap_or(PinKind::Number);
                                    self.set_shared(class, name, v.cast(kind));
                                }
                                Err(m) => return Err(self.error_at(graph, task, id, m)),
                            }
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::MakeCopy | Op::AttachTo | Op::Detach => {
                            self.copy_or_attach(graph, task, id, op, runs)?;
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::Push => {
                            let thing = self.input(graph, task, id, 1, runs)?.thing();
                            let dir = Vec3::from(self.input(graph, task, id, 2, runs)?.position());
                            let strength = self.input(graph, task, id, 3, runs)?.number();
                            let ok = match thing {
                                ThingRef::Id(t) => {
                                    self.world.push(t, dir.normalize_or_zero() * strength)
                                }
                                _ => false,
                            };
                            if !ok {
                                return Err(self.error_at(graph, task, id, "only things set to Pushed by physics can be pushed. Change its Moves in the Physics section.".into()));
                            }
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SaveInt | Op::SaveFloat | Op::SaveString => {
                            let key = self.input(graph, task, id, 1, runs)?.text();
                            let v = self.input(graph, task, id, 2, runs)?;
                            let v = match op {
                                Op::SaveInt => crate::SavedValue::Int(v.int()),
                                Op::SaveFloat => crate::SavedValue::Float(v.number()),
                                _ => crate::SavedValue::String(v.text()),
                            };
                            self.save(key, v);
                            self.saved_for_scripts = true;
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::DeleteSaved => {
                            let key = self.input(graph, task, id, 1, runs)?.text();
                            if self.saved.remove(&key).is_some() {
                                self.saved_changed = true;
                                self.saved_for_scripts = true;
                            }
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::DeleteAllSaved => {
                            if !self.saved.is_empty() {
                                self.saved.clear();
                                self.saved_changed = true;
                                self.saved_for_scripts = true;
                            }
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::PlayClip | Op::CrossfadeClip => {
                            let fade = if op == Op::CrossfadeClip {
                                self.input(graph, task, id, 1, runs)?.number().max(0.0)
                            } else {
                                0.0
                            };
                            self.animations
                                .push(AnimDo::Play(node.kind.name.trim().to_owned(), fade));
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::PlayEffect | Op::StopEffects => {
                            let on = match self.input(graph, task, id, 1, runs)?.thing() {
                                ThingRef::Id(t) => Some(t),
                                ThingRef::Player => None,
                                _ => {
                                    return Err(self.error_at(graph, task, id, "there is no thing here. Link one to Thing, or put this behaviour on a thing.".into()));
                                }
                            };
                            let offset = if op == Op::PlayEffect {
                                Vec3::from_array(self.input(graph, task, id, 2, runs)?.position())
                            } else {
                                Vec3::ZERO
                            };
                            self.effects.push(EffectDo {
                                name: node.kind.name.trim().to_owned(),
                                on,
                                offset,
                                stop: op == Op::StopEffects,
                            });
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetColour => {
                            let ThingRef::Id(t) = self.input(graph, task, id, 1, runs)?.thing()
                            else {
                                return Err(self.error_at(graph, task, id, "this can't colour the player or nobody. Link a thing to Thing, or put this behaviour on one.".into()));
                            };
                            let [r, g, b, _] = self.input(graph, task, id, 2, runs)?.color();
                            self.looks.colours.insert(t, [r, g, b]);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetSunColour => {
                            let [r, g, b, _] = self.input(graph, task, id, 1, runs)?.color();
                            self.looks.sun_colour = Some([r, g, b]);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetSunBrightness => {
                            let b = self.input(graph, task, id, 1, runs)?.number().max(0.0);
                            self.looks.sun_brightness = Some(b);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::StopClip => {
                            self.animations.push(AnimDo::Stop);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetClipSpeed => {
                            let s = self.input(graph, task, id, 1, runs)?.number().max(0.0);
                            self.animations.push(AnimDo::Speed(s));
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetGameSpeed => {
                            let speed = self.input(graph, task, id, 1, runs)?.number();
                            self.world.clock.speed = speed.max(0.0);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetLayer => {
                            let thing = self.input(graph, task, id, 1, runs)?.thing();
                            let layer = self.input(graph, task, id, 2, runs)?.int();
                            let layer = self.layer_number(graph, task, id, layer)?;
                            match thing {
                                ThingRef::Id(t) if self.world.set_layer(t, layer) => {}
                                ThingRef::Player => {
                                    return Err(self.error_at(
                                        graph,
                                        task,
                                        id,
                                        "the player stays on Default. Set the layer of a thing."
                                            .into(),
                                    ));
                                }
                                _ => {
                                    return Err(self.error_at(graph, task, id, "there is no thing to move to a layer: the Thing is empty or was destroyed (null in C#, which stops with a NullReferenceException).".into()));
                                }
                            }
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::IgnoreLayers => {
                            let a = self.input(graph, task, id, 1, runs)?.int();
                            let b = self.input(graph, task, id, 2, runs)?.int();
                            let pass = self.input(graph, task, id, 3, runs)?.yes();
                            let a = self.layer_number(graph, task, id, a)?;
                            let b = self.layer_number(graph, task, id, b)?;
                            self.world.ignore_layers(a, b, pass);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetVelocity | Op::SetSpin | Op::AddForce | Op::UseGravity => {
                            let thing = self.input(graph, task, id, 1, runs)?.thing();
                            let v = self.input(graph, task, id, 2, runs)?;
                            let ok = match thing {
                                ThingRef::Id(t) => match node.kind.op {
                                    Op::SetVelocity => {
                                        self.world.set_velocity(t, Vec3::from(v.position()))
                                    }
                                    Op::SetSpin => {
                                        self.world.set_angular_velocity(t, Vec3::from(v.position()))
                                    }
                                    Op::UseGravity => self.world.set_gravity(t, v.yes()),
                                    _ => {
                                        let Some(mode) =
                                            tf_physics::ForceMode::named(&node.kind.name)
                                        else {
                                            return Err(self.error_at(graph, task, id, format!(
                                                "Add force has no way to push called {}. Pick Force (a steady push), Impulse (a quick kick), Acceleration or VelocityChange (the same two, ignoring weight), as Unity's ForceMode.",
                                                node.kind.name.trim()
                                            )));
                                        };
                                        self.world.add_force(t, Vec3::from(v.position()), mode)
                                    }
                                },
                                ThingRef::Player if node.kind.op == Op::SetVelocity => {
                                    if !self.world.set_player_velocity(Vec3::from(v.position())) {
                                        return Err(self.error_at(graph, task, id, "the free camera flies, so it has no velocity to set. Pick First-person or Third-person next to Play.".into()));
                                    }
                                    true
                                }
                                ThingRef::Player => {
                                    return Err(self.error_at(graph, task, id, "the player walks by its own rules, not by physics: set its velocity, or walk it with Walk the player. Use this on a thing whose Moves is Pushed by physics.".into()));
                                }
                                _ => {
                                    return Err(self.error_at(graph, task, id, "there is no thing to move: the Thing is empty: nothing is linked to it (null in C#, which stops with a NullReferenceException).".into()));
                                }
                            };
                            if !ok {
                                return Err(self.error_at(graph, task, id, "only things set to Pushed by physics have a velocity, forces and gravity, as only a Rigidbody does in Unity. Change its Moves in the Physics section.".into()));
                            }
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::WalkPlayer => {
                            let v = self.input(graph, task, id, 1, runs)?.vector2();
                            let jump = self.input(graph, task, id, 2, runs)?.number();
                            let Some(moved) = self.world.walk_player(
                                tf_core::glam::Vec2::from(v),
                                (jump > 0.0).then_some(jump),
                            ) else {
                                return Err(self.error_at(graph, task, id, "the free camera flies, so it can't walk. Pick First-person or Third-person next to Play.".into()));
                            };
                            task.results.insert(id, Value::Vector2(moved.to_array()));
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetPlayerFacing => {
                            let degrees = self.input(graph, task, id, 1, runs)?.number();
                            self.world.set_player_facing(degrees.to_radians());
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::PlayAnimation => {
                            let name = self.input(graph, task, id, 1, runs)?.text();
                            let fade = self.input(graph, task, id, 2, runs)?.number();
                            let Some(found) = animation_named(&name) else {
                                return Err(self.error_at(
                                    graph,
                                    task,
                                    id,
                                    format!(
                                        "there is no animation called {}. Play one of {}.",
                                        if name.trim().is_empty() {
                                            "\"\""
                                        } else {
                                            name.trim()
                                        },
                                        ANIMATIONS.join(", ")
                                    ),
                                ));
                            };
                            if found != self.animation.name {
                                self.animation.name = found.into();
                                self.animation.fade = fade.max(0.0);
                            }
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetAnimationSpeed => {
                            self.animation.speed = self.input(graph, task, id, 1, runs)?.number();
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::CastRay => {
                            let from = Vec3::from(self.input(graph, task, id, 1, runs)?.position());
                            let dir = Vec3::from(self.input(graph, task, id, 2, runs)?.position());
                            let length = self.input(graph, task, id, 3, runs)?.number();
                            let mask =
                                self.mask(graph, task, id, 4, tf_physics::DEFAULT_RAYCAST, runs)?;
                            let hit = self.world.raycast(from, dir, length, mask);
                            let player = PlayWorld::player_id();
                            task.results.insert(id, Value::YesNo(hit.is_some()));
                            let h = hit.unwrap_or(tf_physics::Hit {
                                thing: None,
                                point: Vec3::ZERO,
                                normal: Vec3::ZERO,
                                distance: 0.0,
                            });
                            let thing = match h.thing {
                                _ if hit.is_none() => ThingRef::Nobody,
                                None => ThingRef::Nobody,
                                Some(t) if t.0 == player => ThingRef::Player,
                                Some(t) => ThingRef::Id(t.0),
                            };
                            task.outs.insert((id, 2), Value::Thing(thing));
                            task.outs
                                .insert((id, 3), Value::Position(h.point.to_array()));
                            task.outs
                                .insert((id, 4), Value::Position(h.normal.to_array()));
                            task.outs.insert((id, 5), Value::Number(h.distance));
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::ShowText => {
                            let t = self.input(graph, task, id, 1, runs)?.text();
                            let until = now + steps_for(TEXT_SECONDS);
                            self.text = Some((t, until));
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SendMessage => {
                            self.messages
                                .push(ScriptMessage::to_all(node.kind.name.trim()));
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SendMessageTo => {
                            let to = match self.input(graph, task, id, 1, runs)?.thing() {
                                ThingRef::Id(t) => t,
                                ThingRef::Player => {
                                    return Err(self.error_at(graph, task, id, "the player has no rules to hear a message. Send it to a thing.".into()));
                                }
                                _ => {
                                    return Err(self.error_at(graph, task, id, "there is no thing to send the message to: the Thing is empty: nothing is linked to it (null in C#, which stops with a NullReferenceException).".into()));
                                }
                            };
                            let value = self.input(graph, task, id, 2, runs)?.number();
                            self.messages.push(ScriptMessage {
                                name: node.kind.name.trim().to_owned(),
                                to: Some(to),
                                value,
                            });
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::ShowScreen | Op::HideScreen => {
                            let name = node.kind.name.trim().to_owned();
                            self.screens.push(if op == Op::ShowScreen {
                                ScreenChange::Show(name)
                            } else {
                                ScreenChange::Hide(name)
                            });
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::StartTimer => {
                            let s = self.input(graph, task, id, 1, runs)?.number();
                            let end = now + steps_for(s);
                            let inst = &mut self.instances[task.instance];
                            let name = node.kind.name.trim().to_owned();
                            inst.repeats.remove(&name);
                            inst.timers.insert(name, end);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::StartRepeatingTimer => {
                            let first = self.input(graph, task, id, 1, runs)?.number();
                            let every = self.input(graph, task, id, 2, runs)?.number();
                            let inst = &mut self.instances[task.instance];
                            let name = node.kind.name.trim().to_owned();
                            inst.repeats.insert(name.clone(), steps_for(every));
                            inst.timers.insert(name, now + steps_for(first));
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::StopTimer => {
                            let inst = &mut self.instances[task.instance];
                            let name = node.kind.name.trim();
                            inst.repeats.remove(name);
                            inst.timers.remove(name);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::SetRulesOn => {
                            let on = self.input(graph, task, id, 1, runs)?.yes();
                            self.instances[task.instance].on = on;
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::StopWaiting => {
                            let me = task.instance;
                            self.waiting.retain(|t| t.instance != me);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::WaitUntil => {
                            if self.input(graph, task, id, 1, runs)?.yes() {
                                go(&mut task.stack, graph.plan, id, 0);
                            } else {
                                // Check again at the next step.
                                task.stack.push(Item::Run(id));
                                task.wake = now + 1;
                                return Ok(Ran::Waiting);
                            }
                        }
                        Op::LoadScene => {
                            self.scene_request = Some(node.kind.name.trim().to_owned());
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::StopPlay => {
                            self.stop = true;
                            task.stack.clear();
                        }
                        Op::Destroy | Op::Hide | Op::Show => {
                            let target = match self.input(graph, task, id, 1, runs)?.thing() {
                                ThingRef::Id(t) => t,
                                ThingRef::Player => {
                                    return Err(self.error_at(
                                        graph,
                                        task,
                                        id,
                                        format!(
                                            "the player can't be {}.",
                                            match op {
                                                Op::Destroy => "destroyed",
                                                Op::Hide => "hidden",
                                                _ => "shown",
                                            }
                                        ),
                                    ));
                                }
                                _ => {
                                    return Err(self.error_at(graph, task, id, "there is no thing here. Link one to Thing, or put this behaviour on a thing.".into()));
                                }
                            };
                            // As in Unity, the chain that destroys its own
                            // thing still runs to its end this step.
                            self.act_on(op, target);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::PlaySound
                        | Op::PlaySoundLooping
                        | Op::StopSound
                        | Op::SetSoundVolume
                        | Op::SetSoundPitch => {
                            let from = self.instances[task.instance].me;
                            let at = from.and_then(|me| self.world.pose(me)).map(|p| p.position);
                            let what = match op {
                                Op::PlaySoundLooping => SoundDo::Loop,
                                Op::StopSound => SoundDo::Stop,
                                Op::SetSoundVolume => SoundDo::Volume(
                                    self.input(graph, task, id, 1, runs)?
                                        .number()
                                        .clamp(0.0, 1.0),
                                ),
                                Op::SetSoundPitch => {
                                    SoundDo::Pitch(self.input(graph, task, id, 1, runs)?.number())
                                }
                                _ => SoundDo::Once,
                            };
                            self.sounds.push(SoundPlay {
                                name: node.kind.name.trim().to_owned(),
                                at,
                                from,
                                what,
                            });
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::LocalVariable => {
                            let kind = node.kind.ty.unwrap_or(PinKind::Number);
                            let v = self.input(graph, task, id, 1, runs)?.cast(kind);
                            task.locals.insert(id, v);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        op if op.changes_variable() => {
                            self.change_variable(graph, task, id, runs)?;
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::If => {
                            let yes = self.input(graph, task, id, 1, runs)?.yes();
                            go(&mut task.stack, graph.plan, id, if yes { 0 } else { 1 });
                        }
                        Op::Repeat => {
                            // C#'s `for (int i = 0; i < times; i++)`: 2.5
                            // times is 3 turns (0, 1 and 2 are less than 2.5).
                            let n = self
                                .input(graph, task, id, 1, runs)?
                                .double()
                                .max(0.0)
                                .ceil() as f32;
                            if n > MAX_RUNS_A_STEP as f32 {
                                return Err(self.error_at(graph, task, id, format!("{} is too many times to repeat in one step. Use {MAX_RUNS_A_STEP} or fewer.", crate::node::trim(n))));
                            }
                            // Every turn counts, so repeats inside repeats can't run away.
                            *runs += n as usize;
                            if *runs > MAX_RUNS_A_STEP {
                                return Err(self.error_at(graph, task, id, format!(
                                    "the repeats ran more than {MAX_RUNS_A_STEP} times in one step, so play paused. A Repeat inside another may be too big."
                                )));
                            }
                            go(&mut task.stack, graph.plan, id, 1);
                            task.stack.push(Item::LoopEnd(id));
                            task.stack.push(Item::Turn(id, 0, n as i32));
                        }
                        Op::While => {
                            go(&mut task.stack, graph.plan, id, 1);
                            task.stack.push(Item::LoopEnd(id));
                            task.stack.push(Item::WhileCheck(id));
                        }
                        Op::ForEach => {
                            let v = self.input(graph, task, id, 1, runs)?;
                            let Some(items) = v.as_items().cloned() else {
                                return Err(self.error_at(
                                    graph,
                                    task,
                                    id,
                                    "For each needs a list or an array linked to List or array."
                                        .into(),
                                ));
                            };
                            task.eaches.insert(
                                id,
                                Going {
                                    list: matches!(v, Value::List(_)),
                                    version: items.version(),
                                    items,
                                    next: 0,
                                    item: Value::Number(0.0),
                                },
                            );
                            go(&mut task.stack, graph.plan, id, 1);
                            task.stack.push(Item::LoopEnd(id));
                            task.stack.push(Item::Each(id));
                        }
                        Op::Break => {
                            // Drop the rest of this turn and the turns
                            // after it, down to the loop's end.
                            while let Some(top) = task.stack.pop() {
                                if let Item::LoopEnd(l) = top {
                                    task.eaches.remove(&l);
                                    break;
                                }
                                if matches!(top, Item::CallEnd) {
                                    task.stack.push(top);
                                    break;
                                }
                            }
                        }
                        Op::Continue => {
                            // Drop the rest of this turn only.
                            while let Some(top) = task.stack.last() {
                                if matches!(
                                    top,
                                    Item::Turn(..)
                                        | Item::LoopEnd(_)
                                        | Item::WhileCheck(_)
                                        | Item::Each(_)
                                        | Item::CallEnd
                                ) {
                                    break;
                                }
                                task.stack.pop();
                            }
                        }
                        Op::Call => {
                            let name = node.kind.name.trim().to_owned();
                            let Some(method) = graph.plan.method(id) else {
                                return Err(self.error_at(graph, task, id, format!(
                                    "there is no Method box for {name}, so the Call has nothing to run."
                                )));
                            };
                            if task.frames.len() >= DEEPEST_CALLS {
                                return Err(self.error_at(graph, task, id, format!(
                                    "methods called each other more than {DEEPEST_CALLS} deep, so play paused. C# stops here too (StackOverflowException): check that a method calling itself has a way to stop."
                                )));
                            }
                            let mut args = Vec::new();
                            for p in 1..node.kind.inputs().len() {
                                args.push(self.input(graph, task, id, p, runs)?);
                            }
                            task.frames.push(Frame {
                                call: id,
                                event: std::mem::replace(&mut task.event, method),
                                event_values: std::mem::replace(&mut task.event_values, args),
                                locals: std::mem::take(&mut task.locals),
                                indices: std::mem::take(&mut task.indices),
                                eaches: std::mem::take(&mut task.eaches),
                            });
                            go(&mut task.stack, graph.plan, id, 0);
                            task.stack.push(Item::CallEnd);
                            go(&mut task.stack, graph.plan, method, 0);
                        }
                        Op::Return => {
                            task.returned = if node.kind.returns.is_some() {
                                Some(self.input(graph, task, id, 1, runs)?)
                            } else {
                                None
                            };
                            if task.frames.is_empty() {
                                // A Return in a When chain ends it.
                                task.stack.clear();
                            } else {
                                while let Some(top) = task.stack.last() {
                                    if matches!(top, Item::CallEnd) {
                                        break;
                                    }
                                    task.stack.pop();
                                }
                            }
                        }
                        Op::Switch => {
                            let v = self.input(graph, task, id, 1, runs)?;
                            let at = node
                                .kind
                                .cases
                                .iter()
                                .position(|c| arith::compare(Op::IsEqual, c.kind(), &v, c))
                                .unwrap_or(node.kind.cases.len());
                            go(&mut task.stack, graph.plan, id, at);
                        }
                        Op::DebugLog => {
                            let t = self.input(graph, task, id, 1, runs)?.text();
                            // Keep the log from growing without end if nobody reads it.
                            if self.logged.len() >= 1000 {
                                self.logged.remove(0);
                            }
                            self.logged.push(t);
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::ListAdd
                        | Op::ListInsert
                        | Op::ListRemove
                        | Op::ListRemoveAt
                        | Op::ListClear
                        | Op::ListSort
                        | Op::ListReverse
                        | Op::SetItem => {
                            self.change_list(graph, task, id, runs)?;
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        Op::Wait => {
                            let s = self.input(graph, task, id, 1, runs)?.number();
                            go(&mut task.stack, graph.plan, id, 0);
                            task.wake = now + steps_for(s);
                            return Ok(Ran::Waiting);
                        }
                        Op::BuzzPhone | Op::RecentrePhone => {
                            self.phone_action(graph, task, id, runs)?;
                            go(&mut task.stack, graph.plan, id, 0);
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(Ran::Done)
    }

    /// The value on input `pin` of box `node`: from what is linked to it,
    /// or the value typed into the box.
    fn input(
        &mut self,
        graph: &Code,
        task: &Task,
        node: NodeId,
        pin: usize,
        runs: &mut usize,
    ) -> Result<Value, LogicError> {
        let Some(ip) = graph.plan.input(node, pin).copied() else {
            return Ok(Value::Number(0.0));
        };
        if self.fast
            && ip.src == Src::Box
            && let Some(e) = graph.plan.fast(node, pin)
        {
            return Ok(self.eval(graph, task, e, runs)?.value());
        }
        let want = ip.want;
        let raw =
            match (ip.from, ip.src) {
                // A list typed into a box is a new list each time, like a
                // `new List<int> { 1, 2 }` written there in C#.
                (None, _) => graph
                    .node(node)
                    .and_then(|n| n.kind.values.get(pin))
                    .and_then(Option::as_ref)
                    .map(Value::fresh)
                    .or_else(|| Value::default_for(want)),
                (Some(from), _) if from.node == task.event => {
                    task.event_values.get(from.pin.wrapping_sub(1)).cloned()
                }
                (Some(_), Src::Missing | Src::Typed) => {
                    return Ok(Value::default_for(want).unwrap_or(Value::Number(0.0)));
                }
                (Some(from), Src::Starts) => {
                    let op = graph.node(from.node).map_or(Op::PlayStarts, |s| s.kind.op);
                    let pin_name = op.word().outputs.get(from.pin).map_or("value", |p| p.name);
                    return Err(self.error_at(graph, task, node, format!(
                    "{pin_name} from {} is only known in the chain that starts at that box.",
                    op.word().title
                )));
                }
                (Some(from), Src::Repeat) => Some(Value::Int(
                    task.indices.get(&from.node).copied().unwrap_or(0),
                )),
                (Some(from), Src::Call) if from.pin > 1 => Some(
                    task.outs
                        .get(&(from.node, from.pin))
                        .cloned()
                        .unwrap_or_else(|| Value::default_for(want).unwrap_or(Value::Number(0.0))),
                ),
                (Some(from), Src::Call) => {
                    Some(task.results.get(&from.node).cloned().unwrap_or_else(|| {
                        let source = graph.node(from.node).map(|s| &s.kind);
                        if source.is_some_and(|k| k.op == Op::MakeCopy) {
                            return Value::Thing(ThingRef::Nobody);
                        }
                        if source.is_some_and(|k| k.op == Op::WalkPlayer) {
                            return Value::Vector2([0.0; 2]);
                        }
                        let back = source.and_then(|k| k.returns);
                        self.default_value(task, back.unwrap_or(PinKind::Number))
                    }))
                }
                (Some(from), Src::ForEach) => Some(task.eaches.get(&from.node).map_or_else(
                    || Value::default_for(want).unwrap_or(Value::Number(0.0)),
                    |g| g.item.clone(),
                )),
                (Some(from), Src::Box) => Some(self.value(graph, task, from.node, from.pin, runs)?),
            };
        let v = raw.unwrap_or(Value::Number(0.0));
        let v = match v {
            Value::Thing(ThingRef::Me) => Value::Thing(match self.instances[task.instance].me {
                Some(id) if id == PlayWorld::player_id() => ThingRef::Player,
                Some(id) => ThingRef::Id(id),
                None => ThingRef::Nobody,
            }),
            v => v,
        };
        // As C# would take it (int into float); a link C# would refuse is
        // shown in Things to fix, and turned into the right type here so
        // the game still runs.
        // (`fit` would give the same: the value itself, or its cast.)
        let v = if matches!(want, PinKind::Same | PinKind::Item) || v.kind() == want {
            v
        } else {
            v.cast(want)
        };
        // Your own enums and structs get their names and fields.
        Ok(match v {
            Value::Enum { .. } | Value::Struct { .. } => match self.behaviour_of(task) {
                Some(b) => b.label(v),
                None => v,
            },
            v => v,
        })
    }

    /// Add to list, Remove at, Set item and the rest.
    fn change_list(
        &mut self,
        graph: &Code,
        task: &mut Task,
        id: NodeId,
        runs: &mut usize,
    ) -> Result<(), LogicError> {
        let Some(node) = graph.node(id) else {
            return Ok(());
        };
        let op = node.kind.op;
        let v = self.input(graph, task, id, 1, runs)?;
        let Some(items) = v.as_items().cloned() else {
            return Err(self.error_at(
                graph,
                task,
                id,
                "this box needs a list linked to List.".into(),
            ));
        };
        let array = matches!(v, Value::Array(_));
        let len = items.len() as i64;
        let at = |me: &mut Self, task: &Task, runs: &mut usize| {
            me.input(graph, task, id, 2, runs)
                .map(|v| i64::from(v.int()))
        };
        let out = |at: i64, past: i64| {
            if array {
                format!(
                    "{at} is past the end of the array, which has {len} slots (0 to {}). C# stops here too (IndexOutOfRangeException).",
                    len - 1
                )
            } else if past == len {
                format!(
                    "{at} is past the end of the list, which has {len} items. C# stops here too (ArgumentOutOfRangeException)."
                )
            } else {
                format!(
                    "{at} is past the end of the list, which has {len} items (0 to {}). C# stops here too (ArgumentOutOfRangeException).",
                    len - 1
                )
            }
        };
        let problem = match op {
            Op::ListAdd => {
                let item = self.input(graph, task, id, 2, runs)?;
                items.change(|v| v.push(item));
                None
            }
            Op::ListInsert => {
                let i = at(self, task, runs)?;
                let item = self.input(graph, task, id, 3, runs)?;
                if (0..=len).contains(&i) {
                    items.change(|v| v.insert(i as usize, item));
                    None
                } else {
                    Some(out(i, len))
                }
            }
            Op::ListRemove => {
                let item = self.input(graph, task, id, 2, runs)?;
                if let Some(i) = items.to_vec().iter().position(|x| same_item(x, &item)) {
                    items.change(|v| v.remove(i));
                }
                None
            }
            Op::ListRemoveAt => {
                let i = at(self, task, runs)?;
                if (0..len).contains(&i) {
                    items.change(|v| v.remove(i as usize));
                    None
                } else {
                    Some(out(i, len - 1))
                }
            }
            Op::ListClear => {
                items.change(Vec::clear);
                None
            }
            Op::ListReverse => {
                items.change(|v| v.reverse());
                None
            }
            Op::ListSort => {
                // C#'s default order: numbers and chars by size, text by
                // the current culture (here, ordinal), false before true.
                items.change(|v| {
                    v.sort_by(|a, b| match (a, b) {
                        (Value::Text(x), Value::Text(y)) => x.cmp(y),
                        (Value::YesNo(x), Value::YesNo(y)) => x.cmp(y),
                        _ => a.double().total_cmp(&b.double()),
                    });
                });
                None
            }
            _ => {
                let i = at(self, task, runs)?;
                let item = self.input(graph, task, id, 3, runs)?;
                if (0..len).contains(&i) {
                    // Setting an array's slot isn't a change For each minds.
                    if array {
                        items.set(i as usize, item);
                    } else {
                        items.change(|v| v[i as usize] = item);
                    }
                    None
                } else {
                    Some(out(i, len - 1))
                }
            }
        };
        match problem {
            Some(m) => Err(self.error_at(graph, task, id, m)),
            None => Ok(()),
        }
    }

    /// Set variable, Change variable, Count up and the rest.
    fn change_variable(
        &mut self,
        graph: &Code,
        task: &mut Task,
        id: NodeId,
        runs: &mut usize,
    ) -> Result<(), LogicError> {
        let Some(node) = graph.node(id) else {
            return Ok(());
        };
        let op = node.kind.op;
        let Some(r) = graph.plan.var(id) else {
            let name = node.kind.name.trim();
            return Err(self.error_at(graph, task, id, format!(
                "there is no variable called {name} here. Things to fix in the Inspector says why."
            )));
        };
        let kind = graph.plan.box_kind(id);
        // Numbers and bools are worked out without Values: the same
        // answers, as `arith` gives them for these types.
        if self.fast
            && let Some(k) = crate::fast::Kind::of(kind)
            && (op == Op::SetVariable
                || (k != crate::fast::Kind::Bool
                    && matches!(
                        op,
                        Op::ChangeVariable | Op::TakeFromVariable | Op::CountUp | Op::CountDown
                    )))
        {
            return self.change_number(graph, task, id, op, r, k, runs);
        }
        let name = node.kind.name.trim();
        let by = if matches!(op, Op::CountUp | Op::CountDown) {
            Value::Int(1).cast(kind)
        } else {
            self.input(graph, task, id, 1, runs)?
        };
        let old = match r {
            VarRef::Field(at) => self.instances[task.instance].fields.get(at).cloned(),
            VarRef::Local(d) => task.locals.get(&d).cloned(),
        }
        .unwrap_or_else(|| Value::default_for(kind).unwrap_or(Value::Number(0.0)));
        let new = match op {
            Op::SetStructField => {
                // `boss.health = 40;`: a copy of the struct with that field
                // changed goes back in the variable, as C# does.
                let member = node.kind.member.trim().to_owned();
                let at = match kind {
                    PinKind::Struct(t) => self
                        .behaviour_of(task)
                        .and_then(|b| b.structs.get(usize::from(t)))
                        .and_then(|d| d.fields.iter().position(|f| f.name == member)),
                    _ => None,
                };
                match (old.clone(), at) {
                    (
                        Value::Struct {
                            ty,
                            mut fields,
                            label,
                        },
                        Some(i),
                    ) if i < fields.len() => {
                        fields[i] = by.cast(fields[i].kind());
                        Ok(Value::Struct { ty, fields, label })
                    }
                    _ => Err(format!("{name} has no field called {member} to set.")),
                }
            }
            Op::SetVariable => Ok(by.cast(kind)),
            Op::ChangeVariable | Op::CountUp => arith::arith(Op::Add, kind, &old, &by),
            _ => arith::arith(Op::Subtract, kind, &old, &by),
        };
        let new = match new {
            Ok(v) => v,
            Err(m) => return Err(self.error_at(graph, task, id, m)),
        };
        match r {
            VarRef::Field(at) => {
                if let Some(slot) = self.instances[task.instance].fields.get_mut(at) {
                    *slot = new;
                }
                self.share_field(task.instance, at);
            }
            VarRef::Local(d) => {
                task.locals.insert(d, new);
            }
        }
        Ok(())
    }

    /// Set variable, Change variable, Take from variable, Count up and
    /// Count down on an int, float, double or bool.
    #[allow(clippy::too_many_arguments)]
    fn change_number(
        &mut self,
        graph: &Code,
        task: &mut Task,
        id: NodeId,
        op: Op,
        r: VarRef,
        k: crate::fast::Kind,
        runs: &mut usize,
    ) -> Result<(), LogicError> {
        use crate::fast::N;
        let by = if matches!(op, Op::CountUp | Op::CountDown) {
            N::I(1).to(k)
        } else if let Some(e) = graph.plan.fast(id, 1) {
            self.eval(graph, task, e, runs)?.to(k)
        } else {
            let v = self.input(graph, task, id, 1, runs)?;
            match N::of(&v) {
                Some(n) => n.to(k),
                None => N::of(&v.cast(k.pin())).unwrap_or(N::I(0)).to(k),
            }
        };
        let new = if op == Op::SetVariable {
            by
        } else {
            let old = match r {
                VarRef::Field(at) => self.instances[task.instance].fields.get(at).and_then(N::of),
                VarRef::Local(d) => task.locals.get(&d).and_then(N::of),
            }
            .unwrap_or(N::I(0));
            let add = matches!(op, Op::ChangeVariable | Op::CountUp);
            match fast::arith_n(if add { Op::Add } else { Op::Subtract }, k, old, by) {
                Ok(n) => n,
                Err(m) => return Err(self.error_at(graph, task, id, m)),
            }
        };
        let slot = match r {
            VarRef::Field(at) => self.instances[task.instance].fields.get_mut(at),
            VarRef::Local(d) => Some(task.locals.entry(d).or_insert(Value::Int(0))),
        };
        if let Some(slot) = slot {
            fast::store(slot, new);
        }
        if let VarRef::Field(at) = r {
            self.share_field(task.instance, at);
        }
        Ok(())
    }

    /// What a value box gives on output `pin`.
    fn value(
        &mut self,
        graph: &Code,
        task: &Task,
        node: NodeId,
        pin: usize,
        runs: &mut usize,
    ) -> Result<Value, LogicError> {
        *runs += 1;
        if *runs > MAX_RUNS_A_STEP {
            return Err(self.error_at(
                graph,
                task,
                node,
                "too many boxes ran in this chain in one step, so play paused.".into(),
            ));
        }
        let Some(n) = graph.node(node) else {
            return Ok(Value::Number(0.0));
        };
        let k = &n.kind;
        if graph.plan.phone(node) {
            return self.phone_value(graph, task, node, pin, runs);
        }
        let mut num = |me: &mut Self, p| me.input(graph, task, node, p, runs).map(|v| v.number());
        let v = match k.op {
            op if op.has_constant() => k.constant.clone().unwrap_or(Value::Number(0.0)),
            Op::MakePosition => {
                let x = num(self, 0)?;
                let y = num(self, 1)?;
                let z = num(self, 2)?;
                Value::Position([x, y, z])
            }
            Op::Me => Value::Thing(match self.instances[task.instance].me {
                Some(id) if id == PlayWorld::player_id() => ThingRef::Player,
                Some(id) => ThingRef::Id(id),
                None => ThingRef::Nobody,
            }),
            Op::ThePlayer => Value::Thing(ThingRef::Player),
            Op::PositionOf => {
                let t = self.input(graph, task, node, 0, runs)?.thing();
                match self.position_of(t) {
                    Some(p) => Value::Position(p.to_array()),
                    None => {
                        return Err(self.error_at(
                            graph,
                            task,
                            node,
                            "there is no thing here to find the position of.".into(),
                        ));
                    }
                }
            }
            Op::RotationOf | Op::Directions | Op::SizeOf | Op::NameOf => {
                let t = self.input(graph, task, node, 0, runs)?.thing();
                let what = match k.op {
                    Op::SizeOf => "the size of",
                    Op::NameOf => "the name of",
                    _ => "which way it faces for",
                };
                let found = match k.op {
                    Op::NameOf => Some(Value::Text(match t {
                        ThingRef::Player => "the player".into(),
                        ThingRef::Id(i) => self.world.name_of(i).unwrap_or_default().to_owned(),
                        _ => String::new(),
                    })),
                    Op::SizeOf => match t {
                        ThingRef::Player => Some(Value::Number(1.0)),
                        ThingRef::Id(i) => self.world.scale_of(i).map(Value::Number),
                        _ => None,
                    },
                    // The player's flat directions, worked out as its walking does.
                    Op::Directions if t == ThingRef::Player => {
                        let (s, c) = self.world.view().yaw.sin_cos();
                        let axes = [[-s, 0.0, -c], [c, 0.0, -s], [0.0, 1.0, 0.0]];
                        Some(Value::Position(axes.get(pin).copied().unwrap_or(axes[0])))
                    }
                    _ => self.rotation_of(t).map(|q| {
                        if k.op == Op::RotationOf {
                            Value::Rotation(q)
                        } else {
                            let axes = rotation::axes(q);
                            Value::Position(axes.get(pin).copied().unwrap_or(axes[0]))
                        }
                    }),
                };
                match found {
                    Some(v) => v,
                    None => {
                        return Err(self.error_at(
                            graph,
                            task,
                            node,
                            format!("there is no thing here to find {what}."),
                        ));
                    }
                }
            }
            Op::VelocityOf | Op::SpinOf | Op::MassOf => {
                let what = match k.op {
                    Op::VelocityOf => "velocity",
                    Op::SpinOf => "spin",
                    _ => "mass",
                };
                let found = match self.input(graph, task, node, 0, runs)?.thing() {
                    ThingRef::Id(t) => match k.op {
                        Op::VelocityOf => self
                            .world
                            .velocity(t)
                            .map(|v| Value::Position(v.to_array())),
                        Op::SpinOf => self
                            .world
                            .angular_velocity(t)
                            .map(|v| Value::Position(v.to_array())),
                        _ => self.world.mass(t).map(Value::Number),
                    },
                    ThingRef::Player => match k.op {
                        Op::VelocityOf => self
                            .world
                            .velocity(PlayWorld::player_id())
                            .map(|v| Value::Position(v.to_array())),
                        Op::SpinOf => Some(Value::Position([0.0; 3])),
                        _ => Some(Value::Number(self.world.player_settings().walker.weight_kg)),
                    },
                    _ => None,
                };
                match found {
                    Some(v) => v,
                    None => {
                        return Err(self.error_at(graph, task, node, format!(
                            "there is no thing to read the {what} of: the Thing is empty or was destroyed (null in C#, which stops with a NullReferenceException)."
                        )));
                    }
                }
            }
            Op::LayerOf => match self.input(graph, task, node, 0, runs)?.thing() {
                ThingRef::Player => Value::Int(0),
                ThingRef::Id(t) => match self.world.layer(t) {
                    Some(l) => Value::Int(i32::from(l)),
                    None => {
                        return Err(self.error_at(graph, task, node, "there is no thing to read the layer of: it was destroyed (C# stops with a NullReferenceException).".into()));
                    }
                },
                _ => {
                    return Err(self.error_at(graph, task, node, "there is no thing to read the layer of: the Thing is empty: nothing is linked to it (null in C#, which stops with a NullReferenceException).".into()));
                }
            },
            Op::LayerNamed => Value::Int(self.world.layers().layer(&k.name).map_or(-1, i32::from)),
            Op::LayerMask => Value::Int(self.world.layers().mask(k.name.split(',')) as i32),
            Op::IsOnGround => Value::YesNo(self.world.on_ground()),
            Op::JumpSpeed => Value::Number(self.world.player_jump_speed().unwrap_or(0.0)),
            Op::PlayerFacing => {
                Value::Number(self.world.player_facing().map_or(0.0, |f| f.to_degrees()))
            }
            Op::PlayingAnimation => Value::Text(self.animation.name.clone()),
            Op::StrideOf => {
                let name = self.input(graph, task, node, 0, runs)?.text();
                let Some(found) = animation_named(&name) else {
                    return Err(self.error_at(
                        graph,
                        task,
                        node,
                        format!(
                            "there is no animation called {}. Use one of {}.",
                            if name.trim().is_empty() {
                                "\"\""
                            } else {
                                name.trim()
                            },
                            ANIMATIONS.join(", ")
                        ),
                    ));
                };
                Value::Number(self.strides.get(found).copied().unwrap_or(0.0))
            }
            Op::Atan2 => {
                let y = self.input(graph, task, node, 0, runs)?.number();
                let x = self.input(graph, task, node, 1, runs)?.number();
                Value::Number(y.atan2(x))
            }
            Op::MoveTowardsAngle => {
                let from = self.input(graph, task, node, 0, runs)?.number();
                let to = self.input(graph, task, node, 1, runs)?.number();
                let most = self.input(graph, task, node, 2, runs)?.number();
                Value::Number(library::move_towards_angle(from, to, most))
            }
            Op::Rad2Deg => Value::Number(57.295_78),
            Op::ClampLength => {
                let v =
                    tf_core::glam::Vec2::from(self.input(graph, task, node, 0, runs)?.vector2());
                let most = self.input(graph, task, node, 1, runs)?.number();
                Value::Vector2(v.clamp_length_max(most.max(0.0)).to_array())
            }
            Op::ThingsNear => {
                let centre = Vec3::from(self.input(graph, task, node, 0, runs)?.position());
                let radius = self.input(graph, task, node, 1, runs)?.number();
                let mask = self.mask(graph, task, node, 2, tf_physics::ALL_LAYERS, runs)?;
                let player = PlayWorld::player_id();
                let things: Vec<Value> = self
                    .world
                    .overlap_sphere(centre, radius, mask)
                    .into_iter()
                    .map(|i| {
                        Value::Thing(if i == player {
                            ThingRef::Player
                        } else {
                            ThingRef::Id(i)
                        })
                    })
                    .collect();
                Value::List(Items::new(Elem::Thing, things))
            }
            Op::EveryCopyOf => {
                let things: Vec<Value> = self
                    .world
                    .things_named(&k.name)
                    .map(|i| Value::Thing(ThingRef::Id(i)))
                    .collect();
                Value::List(Items::new(Elem::Thing, things))
            }
            Op::FieldOf => {
                let shared = k.shared;
                let thing = if shared {
                    ThingRef::Nobody
                } else {
                    self.input(graph, task, node, 0, runs)?.thing()
                };
                let (class, name) = (k.name.trim(), k.member.trim());
                match self.reach(thing, class, name, shared) {
                    Ok(Some((i, at))) => self.instances[i]
                        .fields
                        .get(at)
                        .cloned()
                        .unwrap_or(Value::Number(0.0)),
                    // A shared field of a class on nothing: its kept value,
                    // or its starting value.
                    Ok(None) => self
                        .statics
                        .get(&(class.to_owned(), name.to_owned()))
                        .cloned()
                        .or_else(|| {
                            crate::others::field(&self.behaviours, class, name)
                                .ok()
                                .map(|f| f.start.cast(f.kind))
                        })
                        .unwrap_or(Value::Number(0.0)),
                    Err(m) => return Err(self.error_at(graph, task, node, m)),
                }
            }
            Op::ParentOf => {
                let thing = self.input(graph, task, node, 0, runs)?.thing();
                let parent = match thing {
                    ThingRef::Id(t) => self.world.parent_of(t),
                    _ => None,
                };
                Value::Thing(match parent {
                    Some(p) if p == PlayWorld::player_id() => ThingRef::Player,
                    Some(p) => ThingRef::Id(p),
                    None => ThingRef::Nobody,
                })
            }
            Op::FindByName => Value::Thing(
                self.world
                    .find_by_name(&k.name)
                    .map_or(ThingRef::Nobody, ThingRef::Id),
            ),
            Op::MakeRotation => {
                let (x, y, z) = (num(self, 0)?, num(self, 1)?, num(self, 2)?);
                Value::Rotation(rotation::euler(x, y, z))
            }
            Op::RotationAngles => {
                let q = self.input(graph, task, node, 0, runs)?.rotation();
                Value::Position(rotation::angles(q))
            }
            Op::TurnPosition => {
                let q = self.input(graph, task, node, 0, runs)?.rotation();
                let p = self.input(graph, task, node, 1, runs)?.position();
                Value::Position(rotation::rotate(q, p))
            }
            Op::CombineRotations => {
                let a = self.input(graph, task, node, 0, runs)?.rotation();
                let b = self.input(graph, task, node, 1, runs)?.rotation();
                Value::Rotation(rotation::mul(a, b))
            }
            Op::LookRotation => {
                let d = self.input(graph, task, node, 0, runs)?.position();
                Value::Rotation(rotation::look(d))
            }
            Op::Distance => {
                let a = Vec3::from(self.input(graph, task, node, 0, runs)?.position());
                let b = Vec3::from(self.input(graph, task, node, 1, runs)?.position());
                Value::Number(a.distance(b))
            }
            Op::IsPlayer => {
                let t = self.input(graph, task, node, 0, runs)?.thing();
                Value::YesNo(t == ThingRef::Player)
            }
            Op::Add
            | Op::Subtract
            | Op::Multiply
            | Op::Divide
            | Op::Remainder
            | Op::IsMore
            | Op::IsLess
            | Op::IsEqual
            | Op::IsNotEqual
            | Op::AtLeast
            | Op::AtMost => {
                let kind = graph.plan.box_kind(node);
                let a = self.input(graph, task, node, 0, runs)?;
                let b = self.input(graph, task, node, 1, runs)?;
                let done = if let Some(v) = matches!(k.op, Op::Add | Op::Subtract)
                    .then(|| library::add_sub(k.op, kind, &a, &b))
                    .flatten()
                {
                    Ok(v)
                } else if let Some(same) = matches!(k.op, Op::IsEqual | Op::IsNotEqual)
                    .then(|| library::near(kind, &a, &b))
                    .flatten()
                {
                    Ok(Value::YesNo(same == (k.op == Op::IsEqual)))
                } else if matches!(
                    k.op,
                    Op::Add | Op::Subtract | Op::Multiply | Op::Divide | Op::Remainder
                ) {
                    arith::arith(k.op, kind, &a, &b)
                } else {
                    Ok(Value::YesNo(arith::compare(k.op, kind, &a, &b)))
                };
                match done {
                    Ok(v) => v,
                    Err(m) => return Err(self.error_at(graph, task, node, m)),
                }
            }
            Op::Negate => {
                let kind = graph.plan.box_kind(node);
                let a = self.input(graph, task, node, 0, runs)?;
                match arith::arith(Op::Subtract, kind, &Value::Int(0).cast(kind), &a) {
                    Ok(v) => v,
                    Err(m) => return Err(self.error_at(graph, task, node, m)),
                }
            }
            Op::Scale => {
                let p = Vec3::from(self.input(graph, task, node, 0, runs)?.position());
                let by = self.input(graph, task, node, 1, runs)?.number();
                Value::Position((p * by).to_array())
            }
            Op::PositionParts => {
                let p = self.input(graph, task, node, 0, runs)?.position();
                Value::Number(p.get(pin).copied().unwrap_or(0.0))
            }
            Op::Nobody => Value::Thing(ThingRef::Nobody),
            Op::PickOne => {
                let yes = self.input(graph, task, node, 0, runs)?.yes();
                self.input(graph, task, node, if yes { 1 } else { 2 }, runs)?
            }
            Op::Join => {
                let a = self.input(graph, task, node, 0, runs)?.text();
                let b = self.input(graph, task, node, 1, runs)?.text();
                Value::Text(a + &b)
            }
            Op::ToInt | Op::ToFloat | Op::ToDouble | Op::ToText => {
                let want = k.op.word().outputs[0].kind;
                self.input(graph, task, node, 0, runs)?.cast(want)
            }
            Op::ReadInt | Op::ReadFloat => {
                let t = self.input(graph, task, node, 0, runs)?.text();
                match arith::parse(k.op, &t) {
                    Ok(v) => v,
                    Err(m) => return Err(self.error_at(graph, task, node, m)),
                }
            }
            Op::Not => Value::YesNo(!self.input(graph, task, node, 0, runs)?.yes()),
            Op::And | Op::Or => {
                let a = self.input(graph, task, node, 0, runs)?.yes();
                let b = self.input(graph, task, node, 1, runs)?.yes();
                Value::YesNo(if k.op == Op::And { a && b } else { a || b })
            }
            Op::Random => {
                let a = num(self, 0)?;
                let b = num(self, 1)?;
                // xorshift: the same game picks the same numbers.
                self.seed ^= self.seed << 13;
                self.seed ^= self.seed >> 7;
                self.seed ^= self.seed << 17;
                let t = (self.seed >> 40) as f32 / (1u64 << 24) as f32;
                Value::Number(a + (b - a) * t)
            }
            Op::SecondsPlayed => Value::Number(self.world.clock.seconds() as f32),
            Op::GameSpeed => Value::Number(self.world.clock.speed),
            Op::SceneName => Value::Text(self.scene_name.clone()),
            Op::IsClipPlaying => Value::YesNo(
                self.clip_playing
                    .as_deref()
                    .is_some_and(|c| c.trim().eq_ignore_ascii_case(k.name.trim())),
            ),
            Op::IsSoundPlaying => {
                let from = self.instances[task.instance].me;
                Value::YesNo(self.sound_playing(&k.name, from))
            }
            Op::LoadInt | Op::LoadFloat | Op::LoadString => {
                use crate::SavedValue as S;
                let key = self.input(graph, task, node, 0, runs)?.text();
                let default = self.input(graph, task, node, 1, runs)?;
                match (k.op, self.saved.get(&key)) {
                    (Op::LoadInt, Some(S::Int(i))) => Value::Int(*i),
                    (Op::LoadFloat, Some(S::Float(f))) => Value::Number(*f),
                    (Op::LoadString, Some(S::String(t))) => Value::Text(t.clone()),
                    _ => default,
                }
            }
            Op::ToJson => {
                let v = self.input(graph, task, node, 0, runs)?;
                let text = self
                    .behaviour_of(task)
                    .map_or_else(String::new, |b| crate::json::to_json(b, &v));
                Value::Text(text)
            }
            Op::FromJson => {
                let text = self.input(graph, task, node, 0, runs)?.text();
                let kind = k.ty.unwrap_or(PinKind::Number);
                let made = self
                    .behaviour_of(task)
                    .map(|b| crate::json::from_json(b, kind, &text));
                match made {
                    Some(Ok(v)) => v,
                    Some(Err(m)) => return Err(self.error_at(graph, task, node, m)),
                    None => Value::Number(0.0),
                }
            }
            Op::HasSaved => {
                let key = self.input(graph, task, node, 0, runs)?.text();
                Value::YesNo(self.saved.contains_key(&key))
            }
            Op::RulesOn => Value::YesNo(self.instances[task.instance].on),
            Op::IsKeyHeld => Value::YesNo(self.controls.held(&k.name)),
            Op::KeyWentDown => Value::YesNo(self.controls.went_down(&k.name)),
            Op::KeyWentUp => Value::YesNo(self.controls.went_up(&k.name)),
            Op::IsMouseButtonHeld => {
                let b = self.input(graph, task, node, 0, runs)?.int();
                Value::YesNo(self.controls.mouse_held(b))
            }
            Op::MousePosition => Value::Vector2(self.controls.position.to_array()),
            Op::MouseMovement => Value::Vector2(self.controls.moved.to_array()),
            Op::MouseWheel => Value::Number(self.controls.wheel),
            Op::Axis => Value::Number(self.controls.axis(&k.name)),
            Op::AxisRaw => Value::Number(self.controls.axis_raw(&k.name)),
            Op::MoveInput => Value::Vector2(self.controls.move_input().to_array()),
            Op::IsInputButtonHeld => Value::YesNo(self.controls.button(&k.name)),
            Op::InputButtonWentDown => Value::YesNo(self.controls.button_down(&k.name)),
            Op::InputButtonWentUp => Value::YesNo(self.controls.button_up(&k.name)),
            Op::GetVariable => {
                let inst = &self.instances[task.instance];
                let kind = graph.plan.box_kind(node);
                let found = match graph.plan.var(node).as_ref() {
                    Some(VarRef::Field(at)) => inst.fields.get(*at).cloned(),
                    Some(VarRef::Local(d)) => task.locals.get(d).cloned(),
                    None => None,
                };
                found.unwrap_or_else(|| Value::default_for(kind).unwrap_or(Value::Number(0.0)))
            }
            Op::MakeVector2 => Value::Vector2([num(self, 0)?, num(self, 1)?]),
            Op::Vector2Parts => {
                let v = self.input(graph, task, node, 0, runs)?.vector2();
                Value::Number(v.get(pin).copied().unwrap_or(0.0))
            }
            Op::MakeColor => {
                Value::Color([num(self, 0)?, num(self, 1)?, num(self, 2)?, num(self, 3)?])
            }
            Op::ColorParts => {
                let c = self.input(graph, task, node, 0, runs)?.color();
                Value::Number(c.get(pin).copied().unwrap_or(0.0))
            }
            Op::VectorLength | Op::Normalize | Op::Dot => {
                let kind = graph.plan.box_kind(node);
                let a = self.input(graph, task, node, 0, runs)?;
                let b = if k.op == Op::Dot {
                    self.input(graph, task, node, 1, runs)?
                } else {
                    a.clone()
                };
                library::vector(k.op, kind, &a, &b)
            }
            Op::Cross => {
                let a = Vec3::from(self.input(graph, task, node, 0, runs)?.position());
                let b = Vec3::from(self.input(graph, task, node, 1, runs)?.position());
                Value::Position(a.cross(b).to_array())
            }
            Op::Abs | Op::Min | Op::Max | Op::Clamp => {
                let kind = graph.plan.box_kind(node);
                let mut vals = Vec::new();
                for p in 0..k.inputs().len() {
                    vals.push(self.input(graph, task, node, p, runs)?);
                }
                match library::mathf_same(k.op, kind, &vals) {
                    Ok(v) => v,
                    Err(m) => return Err(self.error_at(graph, task, node, m)),
                }
            }
            Op::Round
            | Op::Floor
            | Op::Ceil
            | Op::RoundToInt
            | Op::FloorToInt
            | Op::Sqrt
            | Op::Sin
            | Op::Cos => library::mathf_float(k.op, num(self, 0)?, 0.0),
            Op::Pow => {
                let a = num(self, 0)?;
                let b = num(self, 1)?;
                library::mathf_float(k.op, a, b)
            }
            Op::Pi => library::mathf_float(k.op, 0.0, 0.0),
            Op::Lerp | Op::MoveTowards => {
                let kind = graph.plan.box_kind(node);
                let a = self.input(graph, task, node, 0, runs)?;
                let b = self.input(graph, task, node, 1, runs)?;
                let t = self.input(graph, task, node, 2, runs)?.number();
                if k.op == Op::Lerp {
                    library::lerp(kind, &a, &b, t)
                } else {
                    library::move_towards(kind, &a, &b, t)
                }
            }
            Op::TextLength => {
                let t = self.input(graph, task, node, 0, runs)?.text();
                // .NET counts UTF-16 units.
                Value::Int(t.encode_utf16().count() as i32)
            }
            Op::ToUpper | Op::ToLower => {
                let t = self.input(graph, task, node, 0, runs)?.text();
                Value::Text(if k.op == Op::ToUpper {
                    t.to_uppercase()
                } else {
                    t.to_lowercase()
                })
            }
            Op::TextContains => {
                let t = self.input(graph, task, node, 0, runs)?.text();
                let part = self.input(graph, task, node, 1, runs)?.text();
                Value::YesNo(t.contains(&part))
            }
            Op::Replace => {
                let t = self.input(graph, task, node, 0, runs)?.text();
                let find = self.input(graph, task, node, 1, runs)?.text();
                let with = self.input(graph, task, node, 2, runs)?.text();
                if find.is_empty() {
                    return Err(self.error_at(graph, task, node, "Find is empty, and C# can't replace nothing (ArgumentException). Type the text to find.".into()));
                }
                Value::Text(t.replace(&find, &with))
            }
            Op::Substring => {
                let t = self.input(graph, task, node, 0, runs)?.text();
                let start = self.input(graph, task, node, 1, runs)?.int();
                let len = self.input(graph, task, node, 2, runs)?.int();
                match library::substring(&t, start, len) {
                    Ok(s) => Value::Text(s),
                    Err(m) => return Err(self.error_at(graph, task, node, m)),
                }
            }
            Op::TextWithValues => Value::Text(self.fill_text(task, node, &k.name)),
            Op::EnumValue => k.constant.clone().unwrap_or(Value::Number(0.0)),
            Op::NewStruct => {
                let mut fields = Vec::new();
                for p in 0..k.inputs().len() {
                    fields.push(self.input(graph, task, node, p, runs)?);
                }
                let ty = match k.ty {
                    Some(PinKind::Struct(t)) => t,
                    _ => 0,
                };
                let v = Value::Struct {
                    ty,
                    fields,
                    label: Default::default(),
                };
                self.behaviour_of(task).map_or(v.clone(), |b| b.label(v))
            }
            Op::StructFields => match self.input(graph, task, node, 0, runs)? {
                Value::Struct { fields, .. } => {
                    fields.get(pin).cloned().unwrap_or(Value::Number(0.0))
                }
                _ => Value::Number(0.0),
            },
            Op::NewList => {
                let kind = graph.plan.box_kind(node);
                Value::default_for(kind).unwrap_or(Value::Number(0.0))
            }
            Op::NewArray => {
                let len = self.input(graph, task, node, 0, runs)?.int();
                let kind = graph.plan.box_kind(node);
                if len < 0 {
                    return Err(self.error_at(graph, task, node, format!(
                        "an array can't have {len} slots. C# stops here too (OverflowException)."
                    )));
                }
                if len as usize > MAX_RUNS_A_STEP {
                    return Err(self.error_at(graph, task, node, format!(
                        "{len} slots is too big an array to make in one step. Use {MAX_RUNS_A_STEP} or fewer."
                    )));
                }
                match kind.elem() {
                    Some(e) => Value::array(e, len as usize),
                    None => Value::array(Elem::Float, len as usize),
                }
            }
            Op::ListCount | Op::ArrayLength => {
                let v = self.input(graph, task, node, 0, runs)?;
                Value::Int(v.as_items().map_or(0, |i| i.len() as i32))
            }
            Op::ListContains | Op::ListIndexOf => {
                let v = self.input(graph, task, node, 0, runs)?;
                let item = self.input(graph, task, node, 1, runs)?;
                let at = v
                    .as_items()
                    .and_then(|i| i.to_vec().iter().position(|x| same_item(x, &item)));
                if k.op == Op::ListContains {
                    Value::YesNo(at.is_some())
                } else {
                    Value::Int(at.map_or(-1, |i| i as i32))
                }
            }
            Op::GetItem => {
                let v = self.input(graph, task, node, 0, runs)?;
                let at = self.input(graph, task, node, 1, runs)?.int();
                let array = matches!(v, Value::Array(_));
                let items = v.as_items();
                let len = items.map_or(0, Items::len);
                match items.and_then(|i| usize::try_from(at).ok().and_then(|a| i.get(a))) {
                    Some(item) => item,
                    None => {
                        let (what, ex) = if array {
                            ("array, which has", "IndexOutOfRangeException")
                        } else {
                            ("list, which has", "ArgumentOutOfRangeException")
                        };
                        let unit = if array { "slots" } else { "items" };
                        return Err(self.error_at(graph, task, node, if len == 0 {
                            format!("the {what} no {unit}, so there is nothing at {at}. C# stops here too ({ex}).")
                        } else {
                            format!("{at} is past the end of the {what} {len} {unit} (0 to {}). C# stops here too ({ex}).", len - 1)
                        }));
                    }
                }
            }
            _ => Value::Number(0.0),
        };
        Ok(v)
    }

    /// The behaviour a task's rules come from.
    fn behaviour_of(&self, task: &Task) -> Option<&crate::node::Behaviour> {
        let inst = self.instances.get(task.instance)?;
        self.behaviours.get(&inst.key)?.get(inst.behaviour)
    }

    /// C#'s default for a type, your own enums and structs included.
    fn default_value(&self, task: &Task, kind: PinKind) -> Value {
        match self.behaviour_of(task) {
            Some(b) => b.default_value(kind),
            None => Value::default_for(kind).unwrap_or(Value::Number(0.0)),
        }
    }

    /// A Text with values box's text, with each `{name}` filled in.
    fn fill_text(&self, task: &Task, node: NodeId, template: &str) -> String {
        let inst = &self.instances[task.instance];
        let Ok(parts) = crate::fill::parts(template) else {
            return template.to_owned();
        };
        let fills = inst.typing.fills.get(&node);
        let behaviour = self
            .behaviours
            .get(&inst.key)
            .and_then(|b| b.get(inst.behaviour));
        let mut out = String::new();
        for p in parts {
            match p {
                crate::fill::Part::Text(t) => out.push_str(&t),
                crate::fill::Part::Name(n) => {
                    let r = fills
                        .and_then(|f| f.iter().find(|(name, _)| *name == n).map(|(_, r)| *r))
                        .or_else(|| behaviour.and_then(|b| b.field(&n)).map(VarRef::Field));
                    let v = match r {
                        Some(VarRef::Field(at)) => inst.fields.get(at).cloned(),
                        Some(VarRef::Local(d)) => task.locals.get(&d).cloned(),
                        None => None,
                    };
                    out.push_str(&v.map(|v| v.text()).unwrap_or_default());
                }
            }
        }
        out
    }

    /// Which way a thing faces: the player faces the way it looks.
    fn rotation_of(&self, t: ThingRef) -> Option<[f32; 4]> {
        match t {
            ThingRef::Player => Some(rotation::euler(
                0.0,
                self.world.view().yaw.to_degrees(),
                0.0,
            )),
            ThingRef::Id(id) => self.world.pose(id).map(|p| p.rotation.to_array()),
            _ => None,
        }
    }

    /// Set rotation, Turn, Look at and Set size.
    fn thing_action(
        &mut self,
        graph: &Code,
        task: &mut Task,
        id: NodeId,
        op: Op,
        runs: &mut usize,
    ) -> Result<(), LogicError> {
        let thing = self.input(graph, task, id, 1, runs)?.thing();
        let verb = if op == Op::SetSize { "resize" } else { "turn" };
        let target = match thing {
            ThingRef::Id(t) => t,
            ThingRef::Player => {
                return Err(self.error_at(
                    graph,
                    task,
                    id,
                    format!("game rules can't {verb} the player yet."),
                ));
            }
            _ => {
                return Err(self.error_at(graph, task, id, format!(
                    "there is no thing to {verb}. Link one to Thing, or put this behaviour on a thing."
                )));
            }
        };
        let now = self
            .world
            .pose(target)
            .unwrap_or(tf_play::Pose::at(Vec3::ZERO));
        match op {
            Op::SetRotation => {
                let q = self.input(graph, task, id, 2, runs)?.rotation();
                let q = rotation::normalize(q);
                self.world.set_rotation(target, Quat::from_array(q));
            }
            Op::Turn => {
                let x = self.input(graph, task, id, 2, runs)?.number();
                let y = self.input(graph, task, id, 3, runs)?.number();
                let z = self.input(graph, task, id, 4, runs)?.number();
                // Around its own axes, as Unity's transform.Rotate.
                let q = rotation::mul(now.rotation.to_array(), rotation::euler(x, y, z));
                self.world
                    .set_rotation(target, Quat::from_array(rotation::normalize(q)));
            }
            Op::LookAt => {
                let to = Vec3::from(self.input(graph, task, id, 2, runs)?.position());
                let d = to - now.position;
                // Looking at where it already is leaves it as it faces.
                if d.length_squared() > 1e-12 {
                    let q = rotation::look(d.to_array());
                    self.world.set_rotation(target, Quat::from_array(q));
                }
            }
            _ => {
                let size = self.input(graph, task, id, 2, runs)?.number();
                if size.is_nan() || size < 0.0 || !size.is_finite() {
                    return Err(self.error_at(
                        graph,
                        task,
                        id,
                        format!(
                            "a size of {} can't be used. Use 0 or more: 1 is the model's own size.",
                            crate::node::trim(size)
                        ),
                    ));
                }
                self.world.set_scale(target, size);
            }
        }
        Ok(())
    }

    /// Make a copy, Attach to and Let go.
    fn copy_or_attach(
        &mut self,
        graph: &Code,
        task: &mut Task,
        id: NodeId,
        op: Op,
        runs: &mut usize,
    ) -> Result<(), LogicError> {
        let thing = self.input(graph, task, id, 1, runs)?.thing();
        let verb = match op {
            Op::MakeCopy => "copy",
            Op::AttachTo => "attach",
            _ => "let go of",
        };
        let target = match thing {
            ThingRef::Id(t) => t,
            ThingRef::Player => {
                return Err(self.error_at(
                    graph,
                    task,
                    id,
                    format!("game rules can't {verb} the player."),
                ));
            }
            _ => {
                return Err(self.error_at(graph, task, id, format!(
                    "there is no thing to {verb}. Link one to Thing, or put this behaviour on a thing."
                )));
            }
        };
        let done = match op {
            Op::MakeCopy => {
                let at = Vec3::from(self.input(graph, task, id, 2, runs)?.position());
                let q = rotation::normalize(self.input(graph, task, id, 3, runs)?.rotation());
                let pose = tf_play::Pose {
                    position: at,
                    rotation: Quat::from_array(q),
                };
                self.world.make_copy(target, pose).map(|made| {
                    task.results
                        .insert(id, Value::Thing(ThingRef::Id(made[0].0)));
                    self.add_copies(&made);
                    if self.scripts.is_some() {
                        self.made_for_scripts.extend(made);
                    }
                })
            }
            Op::AttachTo => match self.input(graph, task, id, 2, runs)?.thing() {
                ThingRef::Id(p) => self.world.attach(target, p),
                ThingRef::Player => self.world.attach(target, PlayWorld::player_id()),
                // Attaching to nobody lets go, as SetParent(null).
                _ => {
                    self.world.detach(target);
                    Ok(())
                }
            },
            _ => {
                self.world.detach(target);
                Ok(())
            }
        };
        done.map_err(|e| self.error_at(graph, task, id, thing_problem(&e, verb)))
    }

    /// A thing as the scripts know it.
    fn script_thing(&self, id: u64) -> Option<ScriptThing> {
        let p = self.world.pose(id)?;
        Some(ScriptThing {
            id,
            position: p.position,
            rotation: p.rotation.to_array(),
            size: self.world.scale_of(id).unwrap_or(1.0),
            name: self.world.name_of(id).unwrap_or_default().to_owned(),
            kind: self.world.kind_name_of(id).unwrap_or_default().to_owned(),
        })
    }

    /// The instance and field place that `thing`'s `class.name` is: a shared
    /// field is on any instance of the class, or on none (Ok(None)) when no
    /// thing has it.
    fn reach(
        &self,
        thing: ThingRef,
        class: &str,
        name: &str,
        shared: bool,
    ) -> Result<Option<(usize, usize)>, String> {
        if let Err(m) = crate::others::field(&self.behaviours, class, name) {
            // Mistakes read on from the box's name: "Field of: there is...".
            let mut c = m.chars();
            return Err(c
                .next()
                .map(|f| f.to_lowercase().chain(c).collect())
                .unwrap_or(m));
        }
        let at_in = |i: &Instance| {
            self.behaviours
                .get(&i.key)
                .and_then(|l| l.get(i.behaviour))
                .and_then(|b| b.field(name))
        };
        if shared {
            return Ok(self
                .instances
                .iter()
                .enumerate()
                .filter(|(_, i)| i.class == class)
                .find_map(|(n, i)| at_in(i).map(|at| (n, at))));
        }
        let id = match thing {
            ThingRef::Id(id) => id,
            // The player's own rules are on The player.
            ThingRef::Player => PlayWorld::player_id(),
            _ => {
                return Err(format!(
                    "there is no thing to reach {name} on: the Thing is empty: nothing is linked to it (null in C#, which stops with a NullReferenceException)."
                ));
            }
        };
        self.instances
            .iter()
            .enumerate()
            .filter(|(_, i)| i.me == Some(id) && i.class == class)
            .find_map(|(n, i)| at_in(i).map(|at| (n, at)))
            .map(Some)
            .ok_or_else(|| {
                let who = self.world.name_of(id).unwrap_or(if id == PlayWorld::player_id() {
                    "The player"
                } else {
                    "That thing"
                });
                format!(
                    "{who} has no {class} rules, so it has no {name}. In C# Get<{class}>() gives null there."
                )
            })
    }

    /// Call on: run another behaviour's public method on a thing, as its
    /// own chain on its own fields, and keep what it gives back. A method
    /// that waits goes on by itself later, as a C# async method does.
    fn call_on(
        &mut self,
        graph: &Code,
        task: &mut Task,
        id: NodeId,
        now: u64,
        runs: &mut usize,
    ) -> Result<(), LogicError> {
        let Some(node) = graph.node(id) else {
            return Ok(());
        };
        let k = node.kind.clone();
        let (class, name) = (k.name.trim().to_owned(), k.member.trim().to_owned());
        let fail = |game: &Self, m: String| Err(game.error_at(graph, task, id, m));
        if let Err(m) = crate::others::method(&self.behaviours, &class, &name) {
            let mut c = m.chars();
            let m = c
                .next()
                .map(|f| f.to_lowercase().chain(c).collect())
                .unwrap_or(m);
            return fail(self, m);
        }
        let thing = self.input(graph, task, id, 1, runs)?.thing();
        let thing = match thing {
            ThingRef::Player => ThingRef::Id(PlayWorld::player_id()),
            t => t,
        };
        let target = match thing {
            ThingRef::Id(t) => self
                .instances
                .iter()
                .position(|i| i.me == Some(t) && i.class == class)
                .ok_or_else(|| {
                    let who = self.world.name_of(t).unwrap_or(if t == PlayWorld::player_id() {
                        "The player"
                    } else {
                        "That thing"
                    });
                    format!("{who} has no {class} rules, so it has no {name} to call. In C# Get<{class}>() gives null there.")
                }),
            _ => Err(format!(
                "there is no thing to call {name} on: the Thing is empty: nothing is linked to it (null in C#, which stops with a NullReferenceException)."
            )),
        };
        let target = match target {
            Ok(t) => t,
            Err(m) => return fail(self, m),
        };
        if self.calls_on + task.frames.len() >= DEEPEST_CALLS {
            return fail(
                self,
                format!(
                    "methods called each other more than {DEEPEST_CALLS} deep, so play paused. C# stops here too (StackOverflowException): check that a method calling itself has a way to stop."
                ),
            );
        }
        let mut args = Vec::new();
        for p in 2..k.inputs().len() {
            args.push(self.input(graph, task, id, p, runs)?);
        }
        let behaviours = Arc::clone(&self.behaviours);
        let Some(g) = Self::graph(&behaviours, &self.instances[target]) else {
            return Ok(());
        };
        let Some(method) = g
            .nodes()
            .iter()
            .find(|n| n.kind.op == Op::Method && n.kind.name.trim() == name)
            .map(|n| n.id)
        else {
            return fail(
                self,
                format!("{class} has no Method box for {name}, so there is nothing to run."),
            );
        };
        let plan = Arc::clone(&self.instances[target].plan);
        let there = Code { g, plan: &plan };
        let mut sub = Task {
            instance: target,
            event: method,
            event_values: args,
            stack: vec![Item::Out(OutPin {
                node: method,
                pin: 0,
            })],
            wake: 0,
            locals: BTreeMap::new(),
            indices: BTreeMap::new(),
            eaches: BTreeMap::new(),
            frames: Vec::new(),
            results: BTreeMap::new(),
            outs: BTreeMap::new(),
            returned: None,
            life: false,
        };
        self.calls_on += 1;
        let ran = self.run_task(&there, &mut sub, now, runs);
        self.calls_on -= 1;
        let back = sub.returned.take();
        if matches!(ran?, Ran::Waiting) {
            self.waiting.push(sub);
        }
        if let Some(want) = k.returns {
            let v = back.unwrap_or_else(|| self.default_value(task, want));
            task.results.insert(id, v);
        }
        Ok(())
    }

    /// Start the box behaviours on copies the world just made.
    fn add_copies(&mut self, made: &[(u64, u64)]) {
        let behaviours = Arc::clone(&self.behaviours);
        let typings = Arc::clone(&self.typings);
        for &(copy, from) in made {
            let Some(key) = self.world.key_of(copy).map(str::to_owned) else {
                continue;
            };
            let new = new_instances(
                &behaviours,
                &typings,
                &key,
                Some(copy),
                Some((&self.instances, from)),
            );
            let first = self.instances.len();
            self.instances.extend(new);
            for i in first..self.instances.len() {
                self.take_shared(i);
            }
        }
    }

    /// Give every instance the shared fields' one value: at the start, each
    /// shared field starts as its starting value, the same list for all.
    fn with_shared_fields(mut self) -> Self {
        for i in 0..self.instances.len() {
            self.take_shared(i);
        }
        self
    }

    /// The shared fields of an instance, set to the value its class shares.
    fn take_shared(&mut self, i: usize) {
        let Some(b) = self
            .behaviours
            .get(&self.instances[i].key)
            .and_then(|l| l.get(self.instances[i].behaviour))
        else {
            return;
        };
        let shared: Vec<(usize, String)> = b
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.shared && !f.constant)
            .map(|(at, f)| (at, f.name.trim().to_owned()))
            .collect();
        for (at, name) in shared {
            let key = (self.instances[i].class.clone(), name);
            let v = match self.statics.get(&key) {
                // Not fresh: a shared list is the one list.
                Some(v) => v.clone(),
                None => {
                    let v = self.instances[i].fields.get(at).cloned();
                    if let Some(v) = &v {
                        self.statics.insert(key, v.clone());
                    }
                    continue;
                }
            };
            if let Some(slot) = self.instances[i].fields.get_mut(at) {
                *slot = v;
            }
        }
    }

    /// After a field of instance `i` changed: if it is shared, every thing
    /// with the same class sees the new value.
    fn share_field(&mut self, i: usize, at: usize) {
        let inst = &self.instances[i];
        let Some(f) = self
            .behaviours
            .get(&inst.key)
            .and_then(|l| l.get(inst.behaviour))
            .and_then(|b| b.fields.get(at))
        else {
            return;
        };
        if !f.shared {
            return;
        }
        let name = f.name.trim().to_owned();
        let Some(v) = inst.fields.get(at).cloned() else {
            return;
        };
        let class = inst.class.clone();
        self.set_shared(&class, &name, v);
    }

    /// Set a shared field on every instance of `class`, and its kept value.
    fn set_shared(&mut self, class: &str, name: &str, v: Value) {
        let behaviours = Arc::clone(&self.behaviours);
        for inst in self.instances.iter_mut().filter(|i| i.class == class) {
            let at = behaviours
                .get(&inst.key)
                .and_then(|l| l.get(inst.behaviour))
                .and_then(|b| b.field(name));
            if let Some(slot) = at.and_then(|at| inst.fields.get_mut(at)) {
                *slot = v.clone();
            }
        }
        self.statics.insert((class.to_owned(), name.to_owned()), v);
    }

    fn position_of(&self, t: ThingRef) -> Option<Vec3> {
        match t {
            ThingRef::Player => Some(self.world.player_position()),
            ThingRef::Id(id) => self.world.pose(id).map(|p| p.position),
            _ => None,
        }
    }
}

/// C#'s `Equals` for list items: numbers and text by value, a list by
/// being the same list.
fn same_item(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::List(x), Value::List(y)) | (Value::Array(x), Value::Array(y)) => x.same(y),
        _ => a == b,
    }
}

/// Whole steps for a number of seconds, at least one.
fn steps_for(seconds: f32) -> u64 {
    ((seconds.max(0.0) / STEP).round() as u64).max(1)
}

/// The instances of `key`'s box behaviours on `me`. For a copy, `from` is
/// the instance list to copy fields from and the thing copied: a copy's
/// fields start as the original's are now, as Unity's Instantiate copies
/// them. Each list is its own, not the original's.
fn new_instances(
    behaviours: &Behaviours,
    typings: &Typings,
    key: &str,
    me: Option<u64>,
    from: Option<(&[Instance], u64)>,
) -> Vec<Instance> {
    let Some(list) = behaviours.get(key) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (b, behaviour) in list.iter().enumerate() {
        if behaviour.script.is_some() {
            continue;
        }
        let copied = from.and_then(|(all, original)| {
            all.iter()
                .find(|i| i.key == key && i.behaviour == b && i.me == Some(original))
        });
        let fields = match copied {
            Some(i) => i.fields.iter().map(Value::fresh).collect(),
            None => behaviour
                .fields
                .iter()
                .map(|f| {
                    if f.kind == PinKind::Thing {
                        Value::Thing(ThingRef::Nobody)
                    } else {
                        // Each thing gets its own list, as each C# object
                        // gets its own `new List<int>()`.
                        f.start.cast(f.kind).fresh()
                    }
                })
                .collect(),
        };
        let t = typings.get(&(key.to_owned(), b));
        out.push(Instance {
            key: key.to_owned(),
            behaviour: b,
            name: behaviour.name.clone(),
            class: behaviour.class(),
            me,
            fields,
            typing: t.map(|t| t.0.clone()).unwrap_or_default(),
            plan: t.map(|t| t.1.clone()).unwrap_or_default(),
            timers: BTreeMap::new(),
            repeats: BTreeMap::new(),
            on: true,
            fresh: from.is_some(),
        });
    }
    out
}

/// What went wrong making a copy or attaching, as the end of a sentence
/// that starts with the box's name.
fn thing_problem(e: &tf_play::ThingError, verb: &str) -> String {
    match e {
        tf_play::ThingError::Missing => {
            format!("there is no thing to {verb}: it may have fallen out of the world.")
        }
        tf_play::ThingError::Player => format!("game rules can't {verb} the player."),
        // MAX_COPIES, written for reading.
        tf_play::ThingError::TooManyCopies => "10,000 copies are in play, so play paused. Make copies when something happens, like a key or a timer, rather than every step.".into(),
        tf_play::ThingError::Ring => {
            "a thing can't be attached to itself, or to something attached to it.".into()
        }
    }
}

/// A script's copy or attach that the world refused, as a script mistake.
fn command_error(e: &tf_play::ThingError, verb: &str) -> ScriptError {
    let mut message = thing_problem(e, verb);
    if let Some(first) = message.get(..1) {
        message = first.to_uppercase() + &message[1..];
    }
    ScriptError {
        class: String::new(),
        file: None,
        line: None,
        message,
    }
}

/// Answer a C# script's question about physics, from the world as it is now.
fn answer(world: &PlayWorld, q: crate::ScriptAsk) -> crate::ScriptAnswer {
    use crate::{ScriptAnswer, ScriptAsk, ScriptBody};
    match q {
        ScriptAsk::Ray {
            from,
            dir,
            max,
            mask,
        } => ScriptAnswer::Ray(
            world
                .raycast(from, dir, max, mask)
                .map(|h| (h.thing.map(|t| t.0), h.point, h.normal, h.distance)),
        ),
        ScriptAsk::Near {
            centre,
            radius,
            mask,
        } => ScriptAnswer::Near(world.overlap_sphere(centre, radius, mask)),
        ScriptAsk::Layer(id) => ScriptAnswer::Layer(world.layer(id)),
        ScriptAsk::Body(id) => ScriptAnswer::Body(world.velocity(id).map(|velocity| {
            let player = id == PlayWorld::player_id();
            ScriptBody {
                velocity,
                spin: world.angular_velocity(id).unwrap_or(Vec3::ZERO),
                mass: if player {
                    world.player_settings().walker.weight_kg
                } else {
                    world.mass(id).unwrap_or(0.0)
                },
                pushed: !player && world.is_pushed(id),
                gravity: player || world.gravity(id).unwrap_or(true),
            }
        })),
    }
}

/// Some graph behaviour has a box of this kind.
fn uses_box(behaviours: &Behaviours, op: Op) -> bool {
    behaviours
        .values()
        .flatten()
        .filter(|b| b.script.is_none())
        .any(|b| b.graph.nodes().iter().any(|n| n.kind.op == op))
}
