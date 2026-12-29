//! The stage promise checks play on: the whole app with no window, driven
//! through the app tester's harness, so settings are changed by clicking the
//! Inspector's own controls and Play is started with the Play button, as a
//! person does it. Nothing here is built into the app.

use crate::app::EditorApp;
use crate::monkey::{Harness, Seen};
use crate::physics_ui::model_key;
use crate::things::{Thing, ThingPlace};
use std::sync::atomic::{AtomicU32, Ordering};
use tf_core::glam::Vec3;
use tf_logic::{Behaviour, LogicNode, Op, Value};
use tf_play::Pose;

/// Model-mode models are told apart from placed objects in play by this bit
/// (as in play.rs).
pub const MODEL_BIT: u64 = 1 << 62;

/// What a physics setting is set on: a Model-mode model, or a copy of a
/// Library object placed in Paint and Scatter. Settings reach play by two
/// different roads for these, so every physics promise is kept by both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Model,
    Placed,
}

impl Owner {
    pub const ALL: [Owner; 2] = [Owner::Model, Owner::Placed];

    pub fn words(self) -> &'static str {
        match self {
            Owner::Model => "a Model-mode model",
            Owner::Placed => "a placed Library object",
        }
    }
}

/// One thing on the stage, as play knows it.
#[derive(Clone, Debug)]
pub struct Prop {
    pub owner: Owner,
    /// The id in play.
    pub play_id: u64,
    /// The key its settings and game rules are kept under.
    pub key: String,
    /// Where its base stood when play started.
    pub start: Vec3,
}

pub struct Stage {
    pub h: Harness<EditorApp>,
    dir: std::path::PathBuf,
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub type R = Result<(), String>;

/// Fail with a sentence when `ok` is false.
pub fn want(ok: bool, why: impl FnOnce() -> String) -> R {
    if ok { Ok(()) } else { Err(why()) }
}

impl Stage {
    /// The app in Model mode, with every Inspector row shown, on flat
    /// ground 10 m up, so what happens depends on the setting being checked
    /// and not on the hills of the starter terrain.
    pub fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_promise_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = Harness::<EditorApp>::new(&dir);
        // Saved values (PlayerPrefs) stay in this stage's folder.
        h.app.play.saved_dir = Some(dir.join("saved"));
        h.app.settings.detail = crate::settings::Detail::Full;
        let n = h.app.terrain.heights().len();
        h.app.terrain.set_heights(vec![10.0; n]);
        h.app.terrain_changed_shape();
        h.app.set_mode(crate::layout::Mode::Model);
        // The Move tool shows the picked thing's Inspector.
        h.app.tool = crate::app::Tool::Move;
        h.frames(2);
        Self { h, dir }
    }

    /// The folder this stage's files are kept in.
    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    pub fn app(&mut self) -> &mut EditorApp {
        &mut self.h.app
    }

    /// Where the ground is under a point, in the editor.
    pub fn ground(&self, x: f32, z: f32) -> f32 {
        self.h.app.terrain.sample(x, z)
    }

    /// A spot on open ground in the middle of the map, `ahead` metres along
    /// -Z (the way the player looks first) from where the player starts.
    pub fn spot(&self, ahead: f32) -> Vec3 {
        let t = &self.h.app.terrain;
        let x = (t.width() - 1) as f32 * t.spacing() * 0.5;
        let z = (t.depth() - 1) as f32 * t.spacing() * 0.5 - ahead;
        Vec3::new(x, self.ground(x, z), z)
    }

    /// Put the player's start `back` metres behind `spot(0)`, looking at it,
    /// `up` metres above the ground.
    pub fn start_player(&mut self, up: f32) {
        let p = self.spot(0.0);
        let a = self.app();
        a.camera.position = p + Vec3::Y * up;
        a.camera.yaw = 0.0;
        a.camera.pitch = 0.0;
        a.play.player.from_camera = true;
    }

    /// Add a thing of `owner` kind made from `shape`, with its base `lift`
    /// metres above the ground at `at`, and pick it so the Inspector shows
    /// its Physics section. Placed objects are the Library's boulder.
    pub fn add(&mut self, owner: Owner, shape: tf_model::Primitive, at: Vec3, lift: f32) -> Prop {
        let ground = self.ground(at.x, at.z);
        match owner {
            Owner::Model => {
                let a = self.app();
                a.add_shape("Prop", shape);
                let id = a.models.doc.active.expect("the new model is picked");
                let m = a.models.doc.list.get_mut(id).unwrap();
                let lo = m.mesh.bounds().map_or(0.0, |(lo, _)| lo.y);
                m.transform.translation = Vec3::new(at.x, ground + lift - lo, at.z);
                a.models.generation += 1;
                self.h.frames(2);
                Prop {
                    owner,
                    play_id: MODEL_BIT | id,
                    key: model_key(id),
                    start: Vec3::new(at.x, ground + lift, at.z),
                }
            }
            Owner::Placed => {
                let a = self.app();
                let key = "builtin:boulder";
                let object = a
                    .scatter
                    .library
                    .by_key(key)
                    .unwrap_or_else(|| panic!("the Library has {key}"))
                    .id
                    .0;
                let id = a.scatter.placements.extend([tf_scatter::Instance {
                    id: 0,
                    object,
                    x: at.x,
                    z: at.z,
                    sink: 0.0,
                    yaw: 0.0,
                    follow_slope: 0.0,
                    scale: 1.0,
                }])[0];
                a.scatter.objects_dirty = true;
                let place = a.thing_place(Thing::Object(id)).expect("placed");
                a.set_thing_place(
                    Thing::Object(id),
                    ThingPlace {
                        position: place.position + Vec3::Y * lift,
                        ..place
                    },
                );
                a.pick_thing(Some(Thing::Object(id)), false, false);
                self.h.frames(2);
                let (start, _, _) = self
                    .h
                    .app
                    .scatter
                    .placements
                    .get(id)
                    .unwrap()
                    .placement(&self.h.app.terrain);
                Prop {
                    owner,
                    play_id: id,
                    key: key.into(),
                    start,
                }
            }
        }
    }

    /// The thing picked again, so the Inspector shows it.
    pub fn pick(&mut self, p: &Prop) {
        let t = match p.owner {
            Owner::Model => Thing::Model(p.play_id & !MODEL_BIT),
            Owner::Placed => Thing::Object(p.play_id),
        };
        self.app().pick_thing(Some(t), false, false);
        self.h.frames(2);
    }

    /// The controls on screen whose words are `label`.
    pub fn find(&self, label: &str) -> Vec<Seen> {
        self.h
            .seen()
            .iter()
            .filter(|s| s.widget.label == label)
            .cloned()
            .collect()
    }

    /// Click the control with these words; it must be on screen.
    pub fn click(&mut self, label: &str) -> R {
        let Some(s) = self.find(label).into_iter().find(|s| s.click) else {
            return Err(format!(
                "there is no \"{label}\" control to click on screen{}",
                self.near(label)
            ));
        };
        let ok = self.h.step(&crate::monkey::Step::Click(s.widget));
        want(ok, || format!("clicking \"{label}\" did nothing"))
    }

    /// Set a slider or number box with these words.
    pub fn set(&mut self, label: &str, v: f64) -> R {
        let Some(s) = self.find(label).into_iter().find(|s| s.number.is_some()) else {
            return Err(format!(
                "there is no \"{label}\" slider on screen{}",
                self.near(label)
            ));
        };
        let ok = self.h.step(&crate::monkey::Step::Set(s.widget, v));
        want(ok, || format!("setting \"{label}\" did nothing"))
    }

    /// Words of controls that look like `label`, for a failure message.
    fn near(&self, label: &str) -> String {
        let first = label
            .split_whitespace()
            .next()
            .unwrap_or(label)
            .to_lowercase();
        let near: Vec<String> = self
            .h
            .seen()
            .iter()
            .filter(|s| s.widget.label.to_lowercase().contains(&first))
            .map(|s| format!("\"{}\"", s.widget.label))
            .take(6)
            .collect();
        if near.is_empty() {
            String::new()
        } else {
            format!(" (there is {})", near.join(", "))
        }
    }

    /// Open the Physics section of the picked thing's Inspector.
    pub fn open_physics(&mut self) -> R {
        if !self.find("Solid").is_empty() {
            return Ok(());
        }
        let header = self
            .h
            .seen()
            .iter()
            .find(|s| s.click && s.widget.label.starts_with("Physics"))
            .map(|s| s.widget.label.clone());
        match header {
            Some(l) => self.click(&l),
            None => Err("the Inspector has no Physics section for it".into()),
        }
    }

    /// Change a physics setting with the Inspector's own controls.
    pub fn physics(&mut self, p: &Prop, clicks: &[&str]) -> R {
        self.pick(p);
        self.open_physics()?;
        for c in clicks {
            self.click(c)?;
        }
        Ok(())
    }

    /// Put game rules on a thing (or on the scene, with `tf_logic::SCENE`),
    /// as the Logic mode canvas keeps them.
    pub fn rules(&mut self, key: &str, rules: Behaviour) {
        self.app()
            .logic
            .behaviours
            .entry(key.to_owned())
            .or_default()
            .push(rules);
    }

    /// Press Play in the top bar.
    pub fn play(&mut self) -> R {
        self.click("Play")?;
        want(self.h.app.playing(), || {
            format!("Play didn't start: {}", self.h.app.message)
        })?;
        if let Some(e) = self.game().error() {
            return Err(format!("the game rules stopped: {}", e.line()));
        }
        Ok(())
    }

    pub fn game(&self) -> &tf_logic::Game {
        &self.h.app.play.session.as_ref().expect("playing").game
    }

    /// Let play run for this many seconds (at 60 frames a second).
    pub fn wait(&mut self, seconds: f32) {
        self.h.frames((seconds * 60.0).round() as u32);
    }

    /// Where a thing's base is in play now.
    pub fn pose(&self, p: &Prop) -> Result<Pose, String> {
        self.game()
            .world
            .pose(p.play_id)
            .ok_or_else(|| format!("{} isn't in the game", p.owner.words()))
    }

    pub fn eye(&self) -> Vec3 {
        self.game().world.view().eye
    }

    /// A variable the game rules on `key` keep (behaviour 0).
    pub fn variable(&self, key: &str, name: &str) -> Option<f32> {
        self.game().variable(key, 0, name)
    }
}

// ---- Game rules, built box by box ------------------------------------------

/// A small builder for game rules, as Logic mode builds them.
pub struct Rules(pub tf_graph::Graph<LogicNode>);

pub type Box = tf_graph::NodeId;

impl Rules {
    pub fn new() -> Self {
        Self(tf_graph::Graph::new())
    }
    pub fn add(&mut self, op: Op) -> Box {
        self.0.add(LogicNode::new(op), [0.0, 0.0])
    }
    /// A box with a name: a key, timer, message or variable.
    pub fn named(&mut self, op: Op, name: &str) -> Box {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        self.0.add(n, [0.0, 0.0])
    }
    /// A value box (Number, Yes or no, Text) holding `v`.
    pub fn value(&mut self, op: Op, v: Value) -> Box {
        let mut n = LogicNode::new(op);
        n.constant = Some(v);
        self.0.add(n, [0.0, 0.0])
    }
    pub fn number(&mut self, v: f32) -> Box {
        self.value(Op::Number, Value::Number(v))
    }
    /// Type a value into an input that has no link.
    pub fn set(&mut self, b: Box, pin: usize, v: Value) {
        self.0.node_mut(b).unwrap().kind.values[pin] = Some(v);
    }
    pub fn link(&mut self, from: Box, out: usize, to: Box, inp: usize) {
        self.0
            .connect(
                tf_graph::OutPin {
                    node: from,
                    pin: out,
                },
                tf_graph::InPin { node: to, pin: inp },
            )
            .unwrap_or_else(|e| panic!("can't link: {e:?}"));
    }
    /// After `event`'s flow, put the number from `value` (out pin `out`)
    /// in variable `name`. Returns the Set variable box.
    pub fn keep(&mut self, flow: (Box, usize), name: &str, value: Option<(Box, usize)>) -> Box {
        let set = self.named(Op::SetVariable, name);
        self.link(flow.0, flow.1, set, 0);
        match value {
            Some((b, out)) => self.link(b, out, set, 1),
            None => self.set(set, 1, Value::Number(1.0)),
        }
        set
    }
    pub fn done(self, name: &str) -> Behaviour {
        Behaviour {
            name: name.into(),
            graph: self.0,
            ..Default::default()
        }
    }
}

/// A unit-ish shape for props.
pub fn cube() -> tf_model::Primitive {
    tf_model::Primitive::Cube { size: 1.0 }
}
