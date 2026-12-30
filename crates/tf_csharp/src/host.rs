//! Running built scripts: one program, one line of JSON each way per step.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value as Json, json};
use tf_core::glam::Vec3;
use tf_logic::{
    KeyChange, ScriptAnswer, ScriptAsk, ScriptCommand, ScriptError, ScriptEvent, ScriptFrame,
    ScriptStart, ScriptStep, Scripts,
};

use crate::dotnet::{Dotnet, command};

/// A `[Tweak]` value of a class, with the value the class starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct TweakInfo {
    pub name: String,
    /// `number`, `yesno` or `text`.
    pub kind: String,
    pub value: f32,
}

/// A behaviour class in the built scripts.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassInfo {
    pub class: String,
    pub tweaks: Vec<TweakInfo>,
    /// `[Action]` methods.
    pub actions: Vec<String>,
}

/// Lines a script printed with `Console.WriteLine`, kept for showing.
const MAX_PRINTED: usize = 200;

/// The classes in a built program, with their tweaks.
pub fn describe(dotnet: &Dotnet, dll: &Path) -> Result<Vec<ClassInfo>, String> {
    let out = command(&dotnet.path)
        .arg(dll)
        .arg("--describe")
        .output()
        .map_err(|e| format!("Couldn't start the C# scripts: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.starts_with('{')).ok_or_else(|| {
        format!(
            "The C# scripts didn't start. .NET said: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })?;
    let v: Json = serde_json::from_str(line)
        .map_err(|e| format!("The C# scripts sent something odd: {e}"))?;
    let mut classes = Vec::new();
    for c in v["classes"].as_array().into_iter().flatten() {
        classes.push(ClassInfo {
            class: c["class"].as_str().unwrap_or_default().to_owned(),
            tweaks: c["tweaks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| TweakInfo {
                    name: t["name"].as_str().unwrap_or_default().to_owned(),
                    kind: t["kind"].as_str().unwrap_or("number").to_owned(),
                    value: t["value"].as_f64().unwrap_or(0.0) as f32,
                })
                .collect(),
            actions: c["actions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|a| a.as_str().map(str::to_owned))
                .collect(),
        });
    }
    Ok(classes)
}

/// The C# scripts' program, running. Stopped when dropped.
pub struct ScriptHost {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    printed: Arc<Mutex<Vec<String>>>,
    /// The longest a step may take before the scripts are stopped.
    pub step_timeout: Duration,
    /// The longest starting may take; the first step also gets this long.
    pub start_timeout: Duration,
    steps: u64,
}

fn host_error(message: impl Into<String>) -> ScriptError {
    ScriptError {
        class: String::new(),
        file: None,
        line: None,
        message: message.into(),
    }
}

fn pos(p: Vec3) -> Json {
    json!([p.x, p.y, p.z])
}

impl ScriptHost {
    /// Start the built scripts in `dll`.
    pub fn start(dotnet: &Dotnet, dll: &Path) -> Result<Self, String> {
        let mut c = command(&dotnet.path);
        c.arg(dll);
        Self::spawn(c, dll)
    }

    /// Run the scripts program a built game carries (see
    /// [`crate::publish`]), which needs no .NET on this computer.
    pub fn start_program(program: &Path) -> Result<Self, String> {
        Self::spawn(command(program), program)
    }

    fn spawn(mut c: std::process::Command, file: &Path) -> Result<Self, String> {
        let mut child = c
            .current_dir(file.parent().unwrap_or(Path::new(".")))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Couldn't start the C# scripts: {e}"))?;
        let stdout = child.stdout.take().ok_or("The C# scripts have no output")?;
        let stderr = child.stderr.take().ok_or("The C# scripts have no output")?;
        let (tx, lines) = channel();
        std::thread::Builder::new()
            .name("csharp-out".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let printed = Arc::new(Mutex::new(Vec::new()));
        let keep = printed.clone();
        std::thread::Builder::new()
            .name("csharp-print".into())
            .spawn(move || {
                for line in BufReader::new(stderr).lines() {
                    let Ok(line) = line else { break };
                    if let Ok(mut p) = keep.lock() {
                        p.push(line);
                        let n = p.len();
                        if n > MAX_PRINTED {
                            p.drain(..n - MAX_PRINTED);
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            stdin: child.stdin.take(),
            child,
            lines,
            printed,
            step_timeout: Duration::from_secs(2),
            start_timeout: Duration::from_secs(15),
            steps: 0,
        })
    }

    fn printed_lines(&mut self) -> Vec<String> {
        self.printed
            .lock()
            .map(|mut p| std::mem::take(&mut *p))
            .unwrap_or_default()
    }

    fn ask(&mut self, line: &Json, timeout: Duration) -> Result<Json, ScriptError> {
        self.send(line)?;
        self.receive(timeout)
    }

    fn send(&mut self, line: &Json) -> Result<(), ScriptError> {
        let Some(stdin) = self.stdin.as_mut() else {
            return Err(host_error("The C# scripts have stopped."));
        };
        let sent = writeln!(stdin, "{line}").and_then(|()| stdin.flush());
        if sent.is_err() {
            return Err(self.ended());
        }
        Ok(())
    }

    fn receive(&mut self, timeout: Duration) -> Result<Json, ScriptError> {
        match self.lines.recv_timeout(timeout) {
            Ok(reply) => serde_json::from_str(&reply)
                .map_err(|_| host_error(format!("The C# scripts sent something odd: {reply}"))),
            Err(RecvTimeoutError::Timeout) => {
                self.kill();
                Err(host_error(format!(
                    "A C# script took more than {} seconds in one step, so it was stopped. \
                     Look for a loop that never ends, or a Wait inside a loop that's missing.",
                    timeout.as_secs()
                )))
            }
            Err(RecvTimeoutError::Disconnected) => Err(self.ended()),
        }
    }

    /// The scripts' program ended by itself: say why if it printed why.
    fn ended(&mut self) -> ScriptError {
        self.kill();
        let printed = self.printed_lines();
        let why = printed
            .iter()
            .rev()
            .find(|l| l.contains("Exception") || l.contains("rror"))
            .or(printed.last());
        host_error(match why {
            Some(w) => format!("The C# scripts stopped: {}", w.trim()),
            None => "The C# scripts stopped unexpectedly.".into(),
        })
    }

    fn kill(&mut self) {
        self.stdin = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn error_from(v: &Json) -> Option<ScriptError> {
        let e = v.get("error")?;
        Some(ScriptError {
            class: e["class"].as_str().unwrap_or_default().to_owned(),
            file: e["file"].as_str().map(str::to_owned),
            line: e["line"].as_u64().map(|l| l as u32),
            message: e["message"]
                .as_str()
                .unwrap_or("A C# script went wrong.")
                .to_owned(),
        })
    }
}

fn vec3(v: &Json, at: usize) -> Option<Vec3> {
    let n = |i: usize| v.get(i).and_then(Json::as_f64).map(|f| f as f32);
    Some(Vec3::new(n(at)?, n(at + 1)?, n(at + 2)?))
}

impl Scripts for ScriptHost {
    /// What the scripts printed since the last call, oldest first.
    fn take_printed(&mut self) -> Vec<String> {
        self.printed_lines()
    }

    fn start(&mut self, start: &ScriptStart) -> Result<(), ScriptError> {
        let behaviours: Vec<Json> = start
            .instances
            .iter()
            .map(|i| {
                let tweaks: serde_json::Map<String, Json> = i
                    .tweaks
                    .iter()
                    .map(|(k, v)| (k.clone(), json!(v)))
                    .collect();
                json!({ "class": i.class, "me": i.me, "tweaks": tweaks })
            })
            .collect();
        let things: Vec<Json> = start
            .things
            .iter()
            .map(|t| {
                let [qx, qy, qz, qw] = t.rotation;
                let p = t.position;
                json!([t.id, p.x, p.y, p.z, qx, qy, qz, qw, t.size, t.name, t.kind])
            })
            .collect();
        let line = json!({ "start": {
            "player": start.player,
            "things": things,
            "behaviours": behaviours,
        }});
        let reply = self.ask(&line, self.start_timeout)?;
        match Self::error_from(&reply) {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn step(&mut self, step: &ScriptStep) -> Result<Vec<ScriptCommand>, ScriptError> {
        // With no world to ask, physics answers that nothing is there.
        self.step_asking(step, &mut |q| match q {
            ScriptAsk::Ray { .. } => ScriptAnswer::Ray(None),
            ScriptAsk::Near { .. } => ScriptAnswer::Near(Vec::new()),
            ScriptAsk::Body(_) => ScriptAnswer::Body(None),
            ScriptAsk::Layer(_) => ScriptAnswer::Layer(None),
        })
    }

    fn step_asking(
        &mut self,
        step: &ScriptStep,
        ask: &mut dyn FnMut(ScriptAsk) -> ScriptAnswer,
    ) -> Result<Vec<ScriptCommand>, ScriptError> {
        let events: Vec<Json> = step
            .events
            .iter()
            .map(|e| {
                let (kind, me, other) = match *e {
                    ScriptEvent::Enters { me, other } => ("enters", me, other),
                    ScriptEvent::Leaves { me, other } => ("leaves", me, other),
                    ScriptEvent::Touches { me, other, touch } => {
                        let (p, n) = (touch.point, touch.normal);
                        return json!({ "kind": "touches", "me": me, "other": other,
                            "touch": [p.x, p.y, p.z, n.x, n.y, n.z, touch.speed] });
                    }
                    ScriptEvent::StopsTouching { me, other } => ("untouches", me, other),
                    ScriptEvent::Shown { me } => ("shown", me, None),
                    ScriptEvent::Hidden { me } => ("hidden", me, None),
                    ScriptEvent::Destroyed { me } => ("destroyed", me, None),
                };
                json!({ "kind": kind, "me": me, "other": other })
            })
            .collect();
        let keys: Vec<Json> = step.keys.iter().map(key_json).collect();
        let moved: Vec<Json> = step
            .moved
            .iter()
            .map(|(id, p, [qx, qy, qz, qw], size)| json!([id, p.x, p.y, p.z, qx, qy, qz, qw, size]))
            .collect();
        let made: Vec<Json> = step
            .made
            .iter()
            .map(|m| {
                let t = &m.thing;
                let [qx, qy, qz, qw] = t.rotation;
                let p = t.position;
                json!([
                    t.id, m.original, p.x, p.y, p.z, qx, qy, qz, qw, t.size, t.name, t.kind
                ])
            })
            .collect();
        let line = json!({ "step": {
            "n": step.step,
            "first": step.first,
            "player": pos(step.player),
            "yaw": step.yaw,
            "moved": moved,
            "gone": step.gone,
            "events": events,
            "keys": keys,
            // The layers' 32 names, on the first step.
            "layers": step.layers,
            "speed": step.speed,
            // {key: {"int": 3}}, on the first step and after the boxes change one.
            "saved": step.saved,
            // The scene's name, on the first step.
            "scene": step.scene,
            // [[name, thing or null]]: sounds playing now.
            "playing": step.playing.iter().map(|(n, f)| json!([n, f])).collect::<Vec<_>>(),
            // The character's clip playing, and those that ended.
            "clip": step.clip,
            "clips_ended": step.clips_ended,
            // [[name, [keys], [negative keys]]], when they changed.
            "controls": step.controls.as_ref().map(|cs| {
                cs.iter()
                    .map(|c| json!([c.name, c.keys, c.negative]))
                    .collect::<Vec<_>>()
            }),
            // [left x, left y, right x, right y, left trigger, right trigger]
            "pad": step.pad,
            // [x, y, moved x, moved y, wheel]
            "mouse": [
                step.mouse.0.map(|p| p[0]),
                step.mouse.0.map(|p| p[1]),
                step.mouse.1[0],
                step.mouse.1[1],
                step.mouse.2,
            ],
            // [name, the thing it is for or null, number]
            "messages": step
                .messages
                .iter()
                .map(|m| json!([m.name, m.to, m.value]))
                .collect::<Vec<_>>(),
            "buttons": step.buttons,
            "values": step.values.iter().map(|(n, v)| json!([n, v])).collect::<Vec<_>>(),
            "phones": step.phones.as_ref().map(phones_json),
            "made": made,
            "attached": step.attached.iter().map(|(c, p)| json!([c, p])).collect::<Vec<_>>(),
        }});
        // The first steps also load and get ready the scripts' code.
        let timeout = if self.steps < 2 {
            self.start_timeout
        } else {
            self.step_timeout
        };
        self.steps += 1;
        self.exchange(&line, timeout, ask)
    }

    fn frame_asking(
        &mut self,
        frame: &ScriptFrame,
        ask: &mut dyn FnMut(ScriptAsk) -> ScriptAnswer,
    ) -> Result<Vec<ScriptCommand>, ScriptError> {
        // Before the first step, the scripts haven't started.
        if self.steps == 0 {
            return Ok(Vec::new());
        }
        let keys: Vec<Json> = frame.keys.iter().map(key_json).collect();
        let line = json!({ "frame": {
            "seconds": frame.seconds,
            "speed": frame.speed,
            "keys": keys,
            "buttons": frame.buttons,
        }});
        let timeout = self.step_timeout;
        self.exchange(&line, timeout, ask)
    }
}

impl ScriptHost {
    /// Send a line and wait for its commands, answering the scripts'
    /// physics questions meanwhile.
    fn exchange(
        &mut self,
        line: &Json,
        timeout: Duration,
        ask: &mut dyn FnMut(ScriptAsk) -> ScriptAnswer,
    ) -> Result<Vec<ScriptCommand>, ScriptError> {
        self.send(line)?;
        let reply = loop {
            let reply = self.receive(timeout)?;
            match reply.get("ask") {
                Some(q) => {
                    let answer = question(q).map_or(Json::Null, |q| answer_json(&ask(q)));
                    self.send(&json!({ "answer": answer }))?;
                }
                None => break reply,
            }
        };
        if let Some(e) = Self::error_from(&reply) {
            return Err(e);
        }
        Ok(commands(&reply))
    }
}

/// A key change as the step and frame lines carry it: `["down", "Space"]`.
fn key_json(k: &KeyChange) -> Json {
    match k {
        KeyChange::Pressed(n) => json!(["down", n]),
        KeyChange::Released(n) => json!(["up", n]),
    }
}

/// A script's question: `{"ray": [x, y, z, dx, dy, dz, max, mask]}`,
/// `{"near": [x, y, z, radius, mask]}`, `{"body": id}` or `{"layer": id}`.
fn question(q: &Json) -> Option<ScriptAsk> {
    let n = |a: &Json, i: usize| a.get(i).and_then(Json::as_f64).map(|f| f as f32);
    // The mask comes as a C# int: -1 is every layer.
    let mask = |a: &Json, i: usize, default: u32| {
        a.get(i)
            .and_then(Json::as_i64)
            .map_or(default, |m| m as i32 as u32)
    };
    if let Some(a) = q.get("ray") {
        return Some(ScriptAsk::Ray {
            from: vec3(a, 0)?,
            dir: vec3(a, 3)?,
            max: n(a, 6).unwrap_or(f32::INFINITY),
            mask: mask(a, 7, tf_logic::DEFAULT_RAYCAST),
        });
    }
    if let Some(a) = q.get("near") {
        return Some(ScriptAsk::Near {
            centre: vec3(a, 0)?,
            radius: n(a, 3)?,
            mask: mask(a, 4, tf_logic::ALL_LAYERS),
        });
    }
    if let Some(id) = q.get("layer").and_then(Json::as_u64) {
        return Some(ScriptAsk::Layer(id));
    }
    q.get("body").and_then(Json::as_u64).map(ScriptAsk::Body)
}

/// An answer as JSON: a ray's `[thing, px, py, pz, nx, ny, nz, distance]` or
/// null, the near things' ids, a body's `[vx, vy, vz, sx, sy, sz, mass,
/// pushed, gravity]` or null.
fn answer_json(a: &ScriptAnswer) -> Json {
    match a {
        ScriptAnswer::Ray(None) | ScriptAnswer::Body(None) | ScriptAnswer::Layer(None) => {
            Json::Null
        }
        ScriptAnswer::Layer(Some(l)) => json!(l),
        ScriptAnswer::Ray(Some((thing, p, n, d))) => {
            json!([thing, p.x, p.y, p.z, n.x, n.y, n.z, d])
        }
        ScriptAnswer::Near(ids) => json!(ids),
        ScriptAnswer::Body(Some(b)) => json!([
            b.velocity.x,
            b.velocity.y,
            b.velocity.z,
            b.spin.x,
            b.spin.y,
            b.spin.z,
            b.mass,
            b.pushed,
            b.gravity
        ]),
    }
}

/// The commands in a step's reply, in the order the scripts gave them.
pub fn commands(reply: &Json) -> Vec<ScriptCommand> {
    let mut out = Vec::new();
    for c in reply["commands"].as_array().into_iter().flatten() {
        let id = |a: &Json| a.get(0).and_then(Json::as_u64);
        if let Some(a) = c.get("set") {
            if let (Some(id), Some(p)) = (id(a), vec3(a, 1)) {
                out.push(ScriptCommand::Set(id, p));
            }
        } else if let Some(a) = c.get("turn") {
            let n = |i: usize| a.get(i).and_then(Json::as_f64).unwrap_or(0.0) as f32;
            if let Some(id) = id(a) {
                out.push(ScriptCommand::Turn(id, [n(1), n(2), n(3), n(4)]));
            }
        } else if let Some(a) = c.get("size") {
            if let (Some(id), Some(s)) = (id(a), a.get(1).and_then(Json::as_f64)) {
                out.push(ScriptCommand::Size(id, s as f32));
            }
        } else if let Some(a) = c.get("copy") {
            let n = |i: usize| a.get(i).and_then(Json::as_f64).unwrap_or(0.0) as f32;
            if let (Some(id), Some(original), Some(p)) =
                (id(a), a.get(1).and_then(Json::as_u64), vec3(a, 2))
            {
                out.push(ScriptCommand::Copy {
                    id,
                    original,
                    position: p,
                    rotation: [n(5), n(6), n(7), n(8)],
                });
            }
        } else if let Some(a) = c.get("attach") {
            if let Some(id) = id(a) {
                out.push(ScriptCommand::Attach(id, a.get(1).and_then(Json::as_u64)));
            }
        } else if let Some(a) = c.get("push") {
            if let (Some(id), Some(p)) = (id(a), vec3(a, 1)) {
                out.push(ScriptCommand::Push(id, p));
            }
        } else if let Some(t) = c.get("text").and_then(Json::as_str) {
            out.push(ScriptCommand::Text(t.to_owned()));
        } else if let Some(a) = c.get("velocity") {
            if let (Some(id), Some(v)) = (id(a), vec3(a, 1)) {
                out.push(ScriptCommand::Velocity(id, v));
            }
        } else if let Some(a) = c.get("spin") {
            if let (Some(id), Some(v)) = (id(a), vec3(a, 1)) {
                out.push(ScriptCommand::Spin(id, v));
            }
        } else if let Some(a) = c.get("force") {
            let mode = a
                .get(4)
                .and_then(Json::as_str)
                .and_then(tf_logic::ForceMode::named);
            if let (Some(id), Some(f), Some(mode)) = (id(a), vec3(a, 1), mode) {
                out.push(ScriptCommand::Force(id, f, mode));
            }
        } else if let Some(a) = c.get("save") {
            let key = a.get(0).and_then(Json::as_str);
            let value = a
                .get(1)
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            if let (Some(key), Some(value)) = (key, value) {
                out.push(ScriptCommand::Save(key.to_owned(), value));
            }
        } else if let Some(key) = c.get("delete_saved").and_then(Json::as_str) {
            out.push(ScriptCommand::DeleteSaved(key.to_owned()));
        } else if let Some(name) = c.get("load_scene").and_then(Json::as_str) {
            out.push(ScriptCommand::LoadScene(name.to_owned()));
        } else if c.get("delete_all_saved").is_some() {
            out.push(ScriptCommand::DeleteAllSaved);
        } else if let Some(s) = c.get("speed").and_then(Json::as_f64) {
            out.push(ScriptCommand::Speed(s as f32));
        } else if let Some(a) = c.get("layer") {
            let layer = a
                .get(1)
                .and_then(Json::as_u64)
                .and_then(|l| u8::try_from(l).ok());
            if let (Some(id), Some(layer)) = (id(a), layer) {
                out.push(ScriptCommand::Layer(id, layer));
            }
        } else if let Some(a) = c.get("ignore_layers") {
            let l = |i: usize| {
                a.get(i)
                    .and_then(Json::as_u64)
                    .and_then(|l| u8::try_from(l).ok())
            };
            if let (Some(x), Some(y), Some(on)) = (l(0), l(1), a.get(2).and_then(Json::as_bool)) {
                out.push(ScriptCommand::IgnoreLayers(x, y, on));
            }
        } else if let Some(a) = c.get("gravity") {
            if let (Some(id), Some(on)) = (id(a), a.get(1).and_then(Json::as_bool)) {
                out.push(ScriptCommand::Gravity(id, on));
            }
        } else if let Some(a) = c.get("message_to") {
            if let (Some(to), Some(name)) = (id(a), a.get(1).and_then(Json::as_str)) {
                let value = a.get(2).and_then(Json::as_f64).unwrap_or(0.0) as f32;
                out.push(ScriptCommand::MessageTo(to, name.to_owned(), value));
            }
        } else if let Some(m) = c.get("message").and_then(Json::as_str) {
            out.push(ScriptCommand::Message(m.to_owned()));
        } else if c.get("stop").is_some() {
            out.push(ScriptCommand::Stop);
        } else if let Some(id) = c.get("destroy").and_then(Json::as_u64) {
            out.push(ScriptCommand::Destroy(id));
        } else if let Some(a) = c.get("active")
            && let (Some(id), Some(on)) = (id(a), a.get(1).and_then(Json::as_bool))
        {
            out.push(ScriptCommand::SetActive(id, on));
        } else if let Some(a) = c.get("sound")
            && let Some(name) = a.get(0).and_then(Json::as_str)
        {
            out.push(ScriptCommand::PlaySound(
                name.to_owned(),
                a.get(1).and_then(Json::as_u64),
            ));
        } else if let Some(a) = c.get("effect") {
            // [name, thing or null for the player, x, y, z, stop]
            let n = |i: usize| a.get(i).and_then(Json::as_f64).unwrap_or(0.0) as f32;
            out.push(ScriptCommand::Effect(tf_logic::EffectDo {
                name: a
                    .get(0)
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                on: a.get(1).and_then(Json::as_u64),
                offset: Vec3::new(n(2), n(3), n(4)),
                stop: a.get(5).and_then(Json::as_bool).unwrap_or(false),
            }));
        } else if let Some(a) = c.get("color")
            && let Some(thing) = a.get(0).and_then(Json::as_u64)
        {
            // [thing, r, g, b]
            let n = |i: usize| a.get(i).and_then(Json::as_f64).unwrap_or(0.0) as f32;
            out.push(ScriptCommand::Colour(thing, [n(1), n(2), n(3)]));
        } else if let Some(a) = c.get("sun_color") {
            let n = |i: usize| a.get(i).and_then(Json::as_f64).unwrap_or(0.0) as f32;
            out.push(ScriptCommand::SunColour([n(0), n(1), n(2)]));
        } else if let Some(b) = c.get("sun_brightness").and_then(Json::as_f64) {
            out.push(ScriptCommand::SunBrightness(b as f32));
        } else if let Some(a) = c.get("animation") {
            use tf_logic::AnimDo as A;
            let n = |i: usize| a.get(i).and_then(Json::as_f64).unwrap_or(0.0) as f32;
            let anim = match a.get(0).and_then(Json::as_str) {
                Some("play") => a
                    .get(1)
                    .and_then(Json::as_str)
                    .map(|c| A::Play(c.to_owned(), n(2).max(0.0))),
                Some("stop") => Some(A::Stop),
                Some("speed") => Some(A::Speed(n(1).max(0.0))),
                _ => None,
            };
            out.extend(anim.map(ScriptCommand::Animation));
        } else if let Some(a) = c.get("sound_do")
            && let Some(name) = a.get(0).and_then(Json::as_str)
        {
            use tf_logic::SoundDo as D;
            let n = a.get(3).and_then(Json::as_f64).unwrap_or(1.0) as f32;
            let what = match a.get(2).and_then(Json::as_str) {
                Some("loop") => Some(D::Loop),
                Some("stop") => Some(D::Stop),
                Some("volume") => Some(D::Volume(n.clamp(0.0, 1.0))),
                Some("pitch") => Some(D::Pitch(n)),
                _ => None,
            };
            if let Some(what) = what {
                out.push(ScriptCommand::Sound(
                    name.to_owned(),
                    a.get(1).and_then(Json::as_u64),
                    what,
                ));
            }
        } else if let Some(n) = c.get("show_screen").and_then(Json::as_str) {
            out.push(ScriptCommand::ShowScreen(n.to_owned()));
        } else if let Some(n) = c.get("hide_screen").and_then(Json::as_str) {
            out.push(ScriptCommand::HideScreen(n.to_owned()));
        } else if let Some(a) = c.get("value")
            && let (Some(n), Some(v)) = (
                a.get(0).and_then(Json::as_str),
                a.get(1).and_then(Json::as_f64),
            )
        {
            out.push(ScriptCommand::Value(n.to_owned(), v as f32));
        } else if let Some((what, a)) = c
            .get("buzz")
            .map(|a| ("buzz", a))
            .or_else(|| c.get("recentre").map(|a| ("recentre", a)))
        {
            let n = |i: usize| a.get(i).and_then(Json::as_f64).unwrap_or(0.0) as f32;
            let seat = n(0) as usize;
            if seat < tf_motion::SEATS {
                out.push(if what == "buzz" {
                    ScriptCommand::Buzz(seat, n(1), n(2))
                } else {
                    ScriptCommand::Recentre(seat)
                });
            }
        }
    }
    out
}

/// The phones for one step, as `Phones.cs` reads them: each joined seat's
/// values, and what the phones did.
fn phones_json(step: &tf_motion::PhoneStep) -> Json {
    use tf_motion::PhoneEvent as E;
    let seats: Vec<Json> = step
        .readings
        .iter()
        .enumerate()
        .filter(|(_, r)| r.joined)
        .map(|(seat, r)| {
            json!({
                "seat": seat,
                "leftRight": r.tilt.x,
                "awayToward": -r.tilt.y,
                "twist": r.twist,
                "turn": r.turn,
                "turnDegrees": r.turn_degrees,
                "pointerX": r.pointer.x,
                "pointerY": r.pointer.y,
                "swingSpeed": r.swing_speed,
                "swinging": r.swinging,
                "stickX": r.sticks[0],
                "stickY": r.sticks[1],
                "buttons": r.buttons,
            })
        })
        .collect();
    let button = |i: usize| tf_motion::BUTTONS.get(i).copied().unwrap_or("");
    let events: Vec<Json> = step
        .events
        .iter()
        .map(|(seat, e)| match *e {
            E::Joined => json!(["joined", seat]),
            E::Left => json!(["left", seat]),
            E::Pressed(i) => json!(["pressed", seat, button(i)]),
            E::Released(i) => json!(["released", seat, button(i)]),
            E::Swung { strength } => json!(["swung", seat, strength]),
            E::Shaken => json!(["shaken", seat]),
            E::Threw(t) => json!(["threw", seat, t.power, t.angle_degrees, t.aim_degrees]),
        })
        .collect();
    json!({ "seats": seats, "events": events })
}

impl Drop for ScriptHost {
    fn drop(&mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = writeln!(stdin, "{{\"quit\":true}}");
        }
        // Give it a moment to end by itself, then make sure.
        for _ in 0..20 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_screen_and_value_commands() {
        let reply = json!({ "commands": [
            { "show_screen": "Pause" },
            { "hide_screen": "HUD" },
            { "value": ["Score", 12.5] },
            { "message": "Open" },
            { "value": ["Broken"] },
        ]});
        assert_eq!(
            commands(&reply),
            [
                ScriptCommand::ShowScreen("Pause".into()),
                ScriptCommand::HideScreen("HUD".into()),
                ScriptCommand::Value("Score".into(), 12.5),
                ScriptCommand::Message("Open".into()),
            ]
        );
    }
}
