//! Running behaviours in Play mode: every fixed step, each event box that
//! fires starts its chain, and the chain runs to its end or to a Wait.

use std::collections::BTreeMap;

use tf_core::glam::Vec3;
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_physics::{Event, STEP};
use tf_play::{Actions, PlayWorld, Problem};

use crate::node::{Behaviours, LogicNode, SCENE, ThingRef, Value};
use crate::scripts::{
    ScriptCommand, ScriptError, ScriptEvent, ScriptInstance, ScriptStart, ScriptStep, Scripts,
};
use crate::vocab::{Op, PinKind};

mod phones;

/// More box runs than this in one step pause play: a Repeat that is far too
/// big can't freeze the editor.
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
struct Inputs {
    first: bool,
    events: Vec<Event>,
    fired: Vec<(Option<u64>, Op, Vec<Value>)>,
    keys: Vec<KeyChange>,
    messages: Vec<String>,
    /// What the phones did since the last step.
    phone_events: Vec<(usize, tf_motion::PhoneEvent)>,
    buttons: Vec<String>,
    values: Vec<(String, f32)>,
}

/// A Show screen or Hide screen from a graph or a script, by screen name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenChange {
    Show(String),
    Hide(String),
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
    /// The thing it belongs to; none for the scene's own behaviours.
    me: Option<u64>,
    vars: BTreeMap<String, f32>,
    /// Timer name to the step it ends on.
    timers: BTreeMap<String, u64>,
}

#[derive(Clone, Copy, Debug)]
enum Item {
    /// Go on along this flow pin.
    Out(OutPin),
    /// Run this box.
    Run(NodeId),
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
}

/// What a chain did when it stopped running.
enum Ran {
    Done,
    Waiting,
}

/// Play mode with behaviours: the running world and the rules on it.
pub struct Game {
    pub world: PlayWorld,
    behaviours: Behaviours,
    instances: Vec<Instance>,
    waiting: Vec<Task>,
    /// Sent this step, delivered next step.
    messages: Vec<String>,
    keys: Vec<KeyChange>,
    /// Buttons pressed since the last step.
    buttons: Vec<String>,
    /// Values a screen set since the last step, for the scripts.
    ui_values: Vec<(String, f32)>,
    /// Values C# scripts and screens set, by lower-case name.
    values: BTreeMap<String, f32>,
    /// Show screen and Hide screen, waiting for the UI to take them.
    screens: Vec<ScreenChange>,
    started: bool,
    text: Option<(String, u64)>,
    stop: bool,
    error: Option<LogicError>,
    seed: u64,
    scripts: Option<Box<dyn Scripts>>,
    script_instances: Vec<ScriptInstance>,
    script_names: Vec<(String, usize, String)>,
    /// Phones through Drop Motion, and what they did this step.
    phones: Option<tf_motion::SharedPhones>,
    phone_step: tf_motion::PhoneStep,
}

impl Game {
    /// Start the behaviours on `world`: the scene's once, and a Library
    /// object's on every copy of it in the game.
    pub fn new(world: PlayWorld, behaviours: &Behaviours) -> Self {
        let mut instances = Vec::new();
        for (key, list) in behaviours {
            let owners: Vec<Option<u64>> = if key == SCENE {
                vec![None]
            } else {
                world.things_with_key(key).map(Some).collect()
            };
            for me in owners {
                for (b, behaviour) in list.iter().enumerate() {
                    if behaviour.script.is_some() {
                        continue;
                    }
                    instances.push(Instance {
                        key: key.clone(),
                        behaviour: b,
                        name: behaviour.name.clone(),
                        me,
                        vars: BTreeMap::new(),
                        timers: BTreeMap::new(),
                    });
                }
            }
        }
        Self {
            world,
            behaviours: behaviours.clone(),
            instances,
            waiting: Vec::new(),
            messages: Vec::new(),
            keys: Vec::new(),
            buttons: Vec::new(),
            ui_values: Vec::new(),
            values: BTreeMap::new(),
            screens: Vec::new(),
            started: false,
            text: None,
            stop: false,
            error: None,
            seed: 0x9E37_79B9_7F4A_7C15,
            scripts: None,
            script_instances: Vec::new(),
            script_names: Vec::new(),
            phones: None,
            phone_step: tf_motion::PhoneStep::default(),
        }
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
        let things = game
            .world
            .all_things()
            .map(|(id, p)| (id, p.position))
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

    /// Lines the C# scripts printed since the last call, oldest first.
    pub fn take_printed(&mut self) -> Vec<String> {
        self.scripts
            .as_mut()
            .map(|s| s.take_printed())
            .unwrap_or_default()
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
        out.problems = self.world.take_problems();
        out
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
        self.messages.push(name.trim().to_owned());
    }

    /// Show screen and Hide screen since the last call, oldest first.
    pub fn take_screen_changes(&mut self) -> Vec<ScreenChange> {
        std::mem::take(&mut self.screens)
    }

    /// The value a screen shows for `name`: the scene's own variable of that
    /// name first, then any behaviour's, then one a C# script or a screen
    /// set. None if nothing has it yet.
    pub fn ui_value(&self, name: &str) -> Option<f32> {
        let name = name.trim();
        let find = |scene: bool| {
            self.instances
                .iter()
                .filter(|i| (i.key == SCENE) == scene)
                .find_map(|i| {
                    i.vars
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(name))
                        .map(|(_, v)| *v)
                })
        };
        find(true)
            .or_else(|| find(false))
            .or_else(|| self.values.get(&name.to_lowercase()).copied())
    }

    /// A screen's slider, toggle or Set a value action set `name`: every
    /// variable of that name takes it, and C# `Vars` do on the next step.
    pub fn set_ui_value(&mut self, name: &str, v: f32) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let mut found = false;
        for i in &mut self.instances {
            for (k, slot) in i.vars.iter_mut() {
                if k.eq_ignore_ascii_case(name) {
                    *slot = v;
                    found = true;
                }
            }
        }
        if !found && let Some(i) = self.instances.iter_mut().find(|i| i.key == SCENE) {
            i.vars.insert(name.to_owned(), v);
        }
        self.values.insert(name.to_lowercase(), v);
        self.ui_values
            .retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        self.ui_values.push((name.to_owned(), v));
    }

    /// A variable's value on the first copy running this behaviour.
    pub fn variable(&self, key: &str, behaviour: usize, name: &str) -> Option<f32> {
        self.instances
            .iter()
            .find(|i| i.key == key && i.behaviour == behaviour)
            .and_then(|i| i.vars.get(name).copied())
    }

    fn step(&mut self, actions: &Actions) -> Option<LogicError> {
        // A mistake holds the game where it happened until it is cleared.
        if let Some(e) = &self.error {
            return Some(e.clone());
        }
        self.world.begin_step();
        let now = self.world.clock.steps;
        let inputs = self.gather();
        let behaviours = std::mem::take(&mut self.behaviours);
        let mut result = self.run_rules(&behaviours, now, &inputs);
        self.behaviours = behaviours;
        if result.is_ok() && self.scripts.is_some() {
            result = self.run_scripts(now, &inputs);
        }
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
                Event::Touched { a, b } => {
                    if let Some(x) = a {
                        fired.push((
                            Some(x.0),
                            Op::SomethingTouches,
                            vec![Value::Thing(as_ref(b))],
                        ));
                    }
                    if let Some(y) = b {
                        fired.push((
                            Some(y.0),
                            Op::SomethingTouches,
                            vec![Value::Thing(as_ref(a))],
                        ));
                    }
                }
            }
        }
        let first = !self.started;
        self.started = true;
        let phone_events = self.read_phones(first);
        Inputs {
            first,
            events,
            fired,
            keys: std::mem::take(&mut self.keys),
            messages: std::mem::take(&mut self.messages),
            buttons: std::mem::take(&mut self.buttons),
            values: std::mem::take(&mut self.ui_values),
            phone_events,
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
                Event::Touched { a, b } => {
                    if let Some(x) = a {
                        events.push(ScriptEvent::Touches {
                            me: x.0,
                            other: b.map(|t| t.0),
                        });
                    }
                    if let Some(y) = b {
                        events.push(ScriptEvent::Touches {
                            me: y.0,
                            other: a.map(|t| t.0),
                        });
                    }
                }
            }
        }
        let moved = self.world.moved_things().collect();
        let step = ScriptStep {
            step: now,
            first: inputs.first,
            player: self.world.player_position(),
            moved,
            events,
            keys: inputs.keys.clone(),
            messages: inputs.messages.clone(),
            buttons: inputs.buttons.clone(),
            values: inputs.values.clone(),
            phones: self.phones.as_ref().map(|_| self.phone_step.clone()),
        };
        let Some(scripts) = self.scripts.as_mut() else {
            return Ok(());
        };
        let commands = match scripts.step(&step) {
            Ok(c) => c,
            Err(e) => return Err(self.script_error(e)),
        };
        for c in commands {
            match c {
                ScriptCommand::Set(id, p) => {
                    self.world.set_position(id, p);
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
                ScriptCommand::Message(m) => self.messages.push(m),
                ScriptCommand::Stop => self.stop = true,
                ScriptCommand::ShowScreen(n) => self.screens.push(ScreenChange::Show(n)),
                ScriptCommand::HideScreen(n) => self.screens.push(ScreenChange::Hide(n)),
                ScriptCommand::Value(n, v) => {
                    self.values.insert(n.trim().to_lowercase(), v);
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
        // Chains that were waiting carry on first, in the order they waited.
        let (ready, still): (Vec<Task>, Vec<Task>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|t| t.wake <= now);
        self.waiting = still;
        tasks.extend(ready);
        let fired = &inputs.fired;
        let keys = &inputs.keys;
        let messages = &inputs.messages;
        let buttons = &inputs.buttons;
        let first = inputs.first;

        for (idx, inst) in self.instances.iter_mut().enumerate() {
            let Some(graph) = Self::graph(behaviours, inst) else {
                continue;
            };
            let ended: Vec<String> = inst
                .timers
                .iter()
                .filter(|(_, end)| **end <= now)
                .map(|(n, _)| n.clone())
                .collect();
            for n in &ended {
                inst.timers.remove(n);
            }
            for node in graph.nodes() {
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
                };
                let same = |name: &str| k.name.trim().eq_ignore_ascii_case(name.trim());
                match k.op {
                    Op::PlayStarts if first => tasks.push(start(vec![])),
                    Op::EveryStep => tasks.push(start(vec![Value::Number(STEP)])),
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
                        for n in messages {
                            if same(n) {
                                tasks.push(start(vec![]));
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
                    Op::SomethingEnters | Op::SomethingLeaves | Op::SomethingTouches => {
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
        }

        let mut runs = 0usize;
        for mut task in tasks {
            if self.stop {
                break;
            }
            let Some(graph) = Self::graph(behaviours, &self.instances[task.instance]) else {
                continue;
            };
            match self.run_task(graph, &mut task, now, &mut runs)? {
                Ran::Done => {}
                Ran::Waiting => self.waiting.push(task),
            }
        }
        Ok(())
    }

    fn error_at(
        &self,
        graph: &Graph<LogicNode>,
        task: &Task,
        node: NodeId,
        message: String,
    ) -> LogicError {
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
        graph: &Graph<LogicNode>,
        task: &mut Task,
        now: u64,
        runs: &mut usize,
    ) -> Result<Ran, LogicError> {
        while let Some(item) = task.stack.pop() {
            match item {
                Item::Out(out) => {
                    let next: Vec<NodeId> = graph
                        .links()
                        .iter()
                        .filter(|l| l.from == out && l.to.pin == 0)
                        .map(|l| l.to.node)
                        .filter(|n| graph.node(*n).is_some_and(|n| n.kind.op.takes_flow()))
                        .collect();
                    for n in next.into_iter().rev() {
                        task.stack.push(Item::Run(n));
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
                                "more than {MAX_RUNS_A_STEP} boxes ran in one step, so play paused. A Repeat may be too big."
                            ),
                        ));
                    }
                    let Some(node) = graph.node(id) else { continue };
                    let then = |pin| Item::Out(OutPin { node: id, pin });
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
                            task.stack.push(then(0));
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
                            task.stack.push(then(0));
                        }
                        Op::ShowText => {
                            let t = self.input(graph, task, id, 1, runs)?.text();
                            let until = now + steps_for(TEXT_SECONDS);
                            self.text = Some((t, until));
                            task.stack.push(then(0));
                        }
                        Op::SendMessage => {
                            self.messages.push(node.kind.name.clone());
                            task.stack.push(then(0));
                        }
                        Op::ShowScreen | Op::HideScreen => {
                            let name = node.kind.name.trim().to_owned();
                            self.screens.push(if op == Op::ShowScreen {
                                ScreenChange::Show(name)
                            } else {
                                ScreenChange::Hide(name)
                            });
                            task.stack.push(then(0));
                        }
                        Op::StartTimer => {
                            let s = self.input(graph, task, id, 1, runs)?.number();
                            let end = now + steps_for(s);
                            self.instances[task.instance]
                                .timers
                                .insert(node.kind.name.trim().to_owned(), end);
                            task.stack.push(then(0));
                        }
                        Op::StopPlay => {
                            self.stop = true;
                            task.stack.clear();
                        }
                        Op::SetVariable | Op::ChangeVariable => {
                            let v = self.input(graph, task, id, 1, runs)?.number();
                            let vars = &mut self.instances[task.instance].vars;
                            let slot = vars.entry(node.kind.name.trim().to_owned()).or_insert(0.0);
                            if op == Op::SetVariable {
                                *slot = v;
                            } else {
                                *slot += v;
                            }
                            task.stack.push(then(0));
                        }
                        Op::If => {
                            let yes = self.input(graph, task, id, 1, runs)?.yes();
                            task.stack.push(then(if yes { 0 } else { 1 }));
                        }
                        Op::Repeat => {
                            let n = self
                                .input(graph, task, id, 1, runs)?
                                .number()
                                .max(0.0)
                                .floor();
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
                            task.stack.push(then(1));
                            for _ in 0..n as usize {
                                task.stack.push(then(0));
                            }
                        }
                        Op::Wait => {
                            let s = self.input(graph, task, id, 1, runs)?.number();
                            task.stack.push(then(0));
                            task.wake = now + steps_for(s);
                            return Ok(Ran::Waiting);
                        }
                        Op::BuzzPhone | Op::RecentrePhone => {
                            self.phone_action(graph, task, id, runs)?;
                            task.stack.push(then(0));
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
        graph: &Graph<LogicNode>,
        task: &Task,
        node: NodeId,
        pin: usize,
        runs: &mut usize,
    ) -> Result<Value, LogicError> {
        let Some(n) = graph.node(node) else {
            return Ok(Value::Number(0.0));
        };
        let want = n
            .kind
            .op
            .word()
            .inputs
            .get(pin)
            .map_or(PinKind::Number, |p| p.kind);
        let raw = match graph.source(InPin { node, pin }) {
            None => n
                .kind
                .values
                .get(pin)
                .cloned()
                .flatten()
                .or_else(|| Value::default_for(want)),
            Some(from) if from.node == task.event => {
                task.event_values.get(from.pin.wrapping_sub(1)).cloned()
            }
            Some(from) => {
                let Some(src) = graph.node(from.node) else {
                    return Ok(Value::default_for(want).unwrap_or(Value::Number(0.0)));
                };
                if src.kind.op.is_event() {
                    let pin_name = src
                        .kind
                        .op
                        .word()
                        .outputs
                        .get(from.pin)
                        .map_or("value", |p| p.name);
                    return Err(self.error_at(graph, task, node, format!(
                        "{pin_name} from {} is only known in the chain that starts at that box.",
                        src.kind.op.word().title
                    )));
                }
                Some(self.value(graph, task, from.node, from.pin, runs)?)
            }
        };
        let v = raw.unwrap_or(Value::Number(0.0));
        let v = match v {
            Value::Thing(ThingRef::Me) => Value::Thing(match self.instances[task.instance].me {
                Some(id) => ThingRef::Id(id),
                None => ThingRef::Nobody,
            }),
            v => v,
        };
        if v.kind() == want {
            Ok(v)
        } else {
            Ok(Value::default_for(want).unwrap_or(v))
        }
    }

    /// What a value box gives on output `pin`.
    fn value(
        &mut self,
        graph: &Graph<LogicNode>,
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
                "too many boxes ran in one step, so play paused.".into(),
            ));
        }
        let Some(n) = graph.node(node) else {
            return Ok(Value::Number(0.0));
        };
        let k = n.kind.clone();
        if k.op.is_phone() {
            return self.phone_value(graph, task, node, pin, runs);
        }
        let mut num = |me: &mut Self, p| me.input(graph, task, node, p, runs).map(|v| v.number());
        let v = match k.op {
            Op::Number | Op::YesNo | Op::Text => k.constant.clone().unwrap_or(Value::Number(0.0)),
            Op::MakePosition => {
                let x = num(self, 0)?;
                let y = num(self, 1)?;
                let z = num(self, 2)?;
                Value::Position([x, y, z])
            }
            Op::Me => Value::Thing(match self.instances[task.instance].me {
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
            | Op::IsMore
            | Op::IsLess
            | Op::IsEqual => {
                let a = num(self, 0)?;
                let b = num(self, 1)?;
                match k.op {
                    Op::Add => Value::Number(a + b),
                    Op::Subtract => Value::Number(a - b),
                    Op::Multiply => Value::Number(a * b),
                    Op::Divide => Value::Number(if b == 0.0 { 0.0 } else { a / b }),
                    Op::IsMore => Value::YesNo(a > b),
                    Op::IsLess => Value::YesNo(a < b),
                    _ => Value::YesNo((a - b).abs() < 1e-4),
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
            Op::GetVariable => Value::Number(
                self.instances[task.instance]
                    .vars
                    .get(k.name.trim())
                    .copied()
                    .unwrap_or(0.0),
            ),
            _ => Value::Number(0.0),
        };
        Ok(v)
    }

    fn position_of(&self, t: ThingRef) -> Option<Vec3> {
        match t {
            ThingRef::Player => Some(self.world.player_position()),
            ThingRef::Id(id) => self.world.pose(id).map(|p| p.position),
            _ => None,
        }
    }
}

/// Whole steps for a number of seconds, at least one.
fn steps_for(seconds: f32) -> u64 {
    ((seconds.max(0.0) / STEP).round() as u64).max(1)
}
