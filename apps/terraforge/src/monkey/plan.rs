//! What the app tester needs to know about TerraForge that it can't find
//! by looking at the screen. **A new feature adds itself here:**
//!
//! - [`SETUPS`]: a ready-made state that would take many exact clicks to
//!   reach (a rigged character, a model being painted, a timeline with
//!   tracks). Runs start from each `start: true` setup in turn, so every
//!   mode gets tested, and any setup can also happen in the middle of a run.
//! - [`CHECKS`]: things that must be true after every step, such as "the
//!   picked clip is in the clip list". A check that fails is reported like
//!   a crash, with the shortest steps that break it.
//! - [`KEYS`]: keyboard shortcuts to press.
//! - [`SKIP`]: controls never to press, with the reason (the network, a
//!   web page...). Keep this short: every control here goes untested.
//!
//! The buttons, sliders, text boxes and menus themselves need no entry:
//! the tester finds them on screen.

use super::Target;
use crate::app::{EditorApp, SceneItem, Tool};
use crate::characters::{CharacterDoc, RigStep};
use crate::layout::{LayoutState, Mode};
use eframe::egui;
use std::sync::Arc;
use tf_core::glam::Vec2;

/// A ready-made state.
pub struct Setup<A> {
    pub name: &'static str,
    /// Runs begin from this state (each `start` setup in turn).
    pub start: bool,
    pub run: fn(&mut A),
}

/// Something that must hold after every step.
pub struct Check<A> {
    pub name: &'static str,
    pub run: fn(&A) -> Result<(), String>,
}

/// Everything the tester is told about an app.
pub struct Plan<A: 'static> {
    pub setups: &'static [Setup<A>],
    pub checks: &'static [Check<A>],
    pub keys: &'static [&'static str],
    /// Labels never pressed; `Words*` matches labels that start with Words.
    pub skip: &'static [&'static str],
    /// The window size the app is tested at.
    pub screen: egui::Vec2,
}

impl Target for EditorApp {
    fn start(dir: &std::path::Path) -> Self {
        EditorApp::start(
            dir.to_path_buf(),
            crate::settings::Settings::default(),
            crate::left_off::LeftOff::default(),
            LayoutState::default(),
            None,
        )
    }

    fn plan() -> &'static Plan<Self> {
        &PLAN
    }

    /// Setups change the scene the way clicks would, and clicks can't edit
    /// while playing, so a setup in the middle of a run stops play first.
    fn before_setup(&mut self) {
        self.stop_play(None);
    }
}

static PLAN: Plan<EditorApp> = Plan {
    setups: SETUPS,
    checks: CHECKS,
    keys: KEYS,
    skip: SKIP,
    screen: egui::vec2(1600.0, 900.0),
};

// ---- Starting states --------------------------------------------------------

/// Terrain mode's Terrain graph tool, with a Mountain linked into Ground.
fn terrain_graph_mountain(a: &mut EditorApp) {
    use tf_terrain_graph::{ShapeKind, TerrainOp};
    a.set_mode(Mode::Terrain);
    a.tool = Tool::TerrainGraph;
    let g = &mut a.terrain_graph.doc;
    let ground = g.ground().expect("a graph has Ground");
    let m = g
        .graph
        .add(TerrainOp::shape(ShapeKind::Mountain), [-260.0, 220.0]);
    let _ = g.graph.connect(
        tf_graph::OutPin { node: m, pin: 0 },
        tf_graph::InPin {
            node: ground,
            pin: 0,
        },
    );
    a.flush_terrain_graph_edits();
}

pub static SETUPS: &[Setup<EditorApp>] = &[
    Setup {
        name: "Terrain mode",
        start: true,
        run: |a| a.set_mode(Mode::Terrain),
    },
    Setup {
        name: "Terrain graph with a mountain",
        start: true,
        run: terrain_graph_mountain,
    },
    Setup {
        name: "Scene mode",
        start: true,
        run: |a| a.set_mode(Mode::Scene),
    },
    Setup {
        name: "Model mode with a cube and a sphere",
        start: true,
        run: model_shapes,
    },
    Setup {
        name: "Paint and Scatter mode",
        start: true,
        run: |a| a.set_mode(Mode::PaintScatter),
    },
    Setup {
        name: "Materials mode",
        start: true,
        run: |a| a.set_mode(Mode::Materials),
    },
    Setup {
        name: "Materials mode, every node picked",
        start: true,
        run: |a| {
            a.set_mode(Mode::Materials);
            a.textures.open = false;
            let ids = a
                .materials
                .material()
                .graph
                .nodes()
                .iter()
                .map(|n| n.id)
                .collect();
            a.materials.view.selected = ids;
        },
    },
    Setup {
        name: "Textures page, every node picked",
        start: false,
        run: |a| {
            a.set_mode(Mode::Materials);
            a.textures.open = true;
            let ids = a
                .textures
                .doc()
                .graph
                .nodes()
                .iter()
                .map(|n| n.id)
                .collect();
            a.textures.view.selected = ids;
        },
    },
    Setup {
        name: "Sky and Weather mode",
        start: true,
        run: |a| a.set_mode(Mode::SkyWeather),
    },
    Setup {
        name: "Characters mode, nothing brought in",
        start: true,
        run: |a| {
            a.restore_characters(CharacterDoc::default());
            a.set_mode(Mode::Characters);
        },
    },
    Setup {
        name: "Characters mode, practice person rigged, Pose step",
        start: true,
        run: |a| rigged_person(a, RigStep::Pose, false),
    },
    Setup {
        name: "Characters mode, practice person with starter clips, Play step",
        start: true,
        run: |a| rigged_person(a, RigStep::Play, true),
    },
    Setup {
        name: "Effects mode",
        start: true,
        run: |a| a.set_mode(Mode::Effects),
    },
    Setup {
        name: "Animate mode with a character and tracks",
        start: true,
        run: animate_tracks,
    },
    Setup {
        name: "A lake and a river, the lake picked",
        start: true,
        run: water,
    },
    Setup {
        name: "Texture painting on a cube",
        start: true,
        run: texture_painting,
    },
    Setup {
        name: "Sound mode",
        start: true,
        run: |a| a.set_mode(Mode::Sound),
    },
    Setup {
        name: "Model mode with a placed sound picked and a Sound track",
        start: true,
        run: placed_sound,
    },
    Setup {
        name: "Menus and HUD mode, no screens",
        start: true,
        run: |a| a.set_mode(Mode::GameUi),
    },
    Setup {
        name: "Menus and HUD with every ready-made screen, a button picked",
        start: true,
        run: game_screens,
    },
    Setup {
        name: "Play: a ball up in the air pushed by physics, a box moved by game rules",
        start: true,
        run: play_things,
    },
    Setup {
        name: "Playing that, first-person",
        start: true,
        run: |a| {
            play_things(a);
            a.start_play();
        },
    },
];

/// Every ready-made screen, with the main menu open and its Play button picked.
fn game_screens(a: &mut EditorApp) {
    a.set_mode(Mode::GameUi);
    for n in tf_ui::ready::NAMES {
        a.game_ui.add_ready(n);
    }
    a.game_ui.screen = a.game_ui.doc.screen_index("Main menu").unwrap_or(0);
    a.game_ui.picked = a
        .game_ui
        .current()
        .and_then(|s| {
            tf_ui::model::walk(&s.elements)
                .into_iter()
                .find(|e| e.name == "Play")
        })
        .map(|e| e.id);
}

/// Things to play with: a ball 3 m up set to Pushed by physics, a box moved
/// by game rules every step, and a placed boulder that stays still. Runs
/// from here change their settings with the Inspector and press Play; the
/// play checks below then compare the game with the Inspector.
fn play_things(a: &mut EditorApp) {
    use tf_logic::{Behaviour, LogicNode, Op, Value};
    a.set_mode(Mode::Model);
    a.add_shape(
        "Ball",
        tf_model::Primitive::IcoSphere {
            radius: 0.5,
            subdivisions: 1,
        },
    );
    let ball = a.models.doc.active.unwrap();
    if let Some(m) = a.models.doc.list.get_mut(ball) {
        m.transform.translation.y += 3.0;
    }
    a.models.generation += 1;
    a.physics.by_key.insert(
        crate::physics_ui::model_key(ball),
        tf_physics::Settings {
            moves: tf_physics::Moves::PushedByPhysics,
            ..Default::default()
        },
    );
    a.add_shape("Box", tf_model::Primitive::Cube { size: 1.0 });
    let cube = a.models.doc.active.unwrap();
    a.physics.by_key.insert(
        crate::physics_ui::model_key(cube),
        tf_physics::Settings {
            moves: tf_physics::Moves::MovedByLogic,
            ..Default::default()
        },
    );
    let mut rules = Behaviour::new("Slide");
    let every = rules.graph.add(LogicNode::new(Op::EveryStep), [0.0, 0.0]);
    let mut mv = LogicNode::new(Op::MoveBy);
    mv.values[2] = Some(Value::Position([0.02, 0.0, 0.0]));
    let mv = rules.graph.add(mv, [200.0, 0.0]);
    let _ = rules.graph.connect(
        tf_graph::OutPin {
            node: every,
            pin: 0,
        },
        tf_graph::InPin { node: mv, pin: 0 },
    );
    a.logic
        .behaviours
        .insert(crate::physics_ui::model_key(cube), vec![rules]);
    if let Some(rock) = a.scatter.library.by_key("builtin:boulder").map(|o| o.id.0) {
        let c = a.camera.position;
        a.scatter.placements.extend([tf_scatter::Instance {
            id: 0,
            object: rock,
            x: c.x,
            z: c.z - 6.0,
            sink: 0.0,
            yaw: 0.0,
            follow_slope: 0.0,
            scale: 1.0,
        }]);
        a.scatter.objects_dirty = true;
    }
    a.tool = Tool::Move;
}

/// A short tone in the scene's sounds, placed and picked, and on a Sound
/// track of the Timeline.
fn placed_sound(a: &mut EditorApp) {
    let tone: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.06).sin() * 0.4).collect();
    let data = tf_sound::SoundData::from_mono(&tone);
    let name = a.sound.store.insert(
        "tone.wav",
        tf_sound::wav_bytes(&data.frames, tf_sound::Channels::Mono),
    );
    a.set_mode(Mode::Animate);
    a.add_sound_track();
    if let Some(id) = a.tl.seq.tracks.last().map(|t| t.id) {
        a.add_sound_strip(id, &name, 0.5);
    }
    a.set_mode(Mode::Model);
    a.add_placed_sound(&name);
    a.tool = Tool::Move;
}

fn model_shapes(a: &mut EditorApp) {
    a.set_mode(Mode::Model);
    a.add_shape("Cube", tf_model::Primitive::Cube { size: 2.0 });
    a.add_shape(
        "Sphere",
        tf_model::Primitive::UvSphere {
            radius: 1.0,
            segments: 16,
            rings: 8,
        },
    );
    a.tool = Tool::Move;
}

/// The practice person, rigged, at `step`; with starter clips if `clips`.
fn rigged_person(a: &mut EditorApp, step: RigStep, clips: bool) {
    let mut ch = tf_anim::samples::Sample::Person.build();
    let markers = tf_anim::rig::fit_markers(
        &ch.mesh,
        tf_anim::BodyType::TwoLegs,
        tf_anim::rig::FitOptions::default(),
    );
    ch.rig(&markers, tf_anim::weights::WeightOptions::default());
    if clips && let Some(skel) = ch.skeleton.clone() {
        ch.clips = tf_anim::library::starter_clips(&skel, tf_anim::BodyType::TwoLegs);
    }
    let pose = ch.rest_pose();
    a.restore_characters(CharacterDoc {
        character: Some(Arc::new(ch)),
        pose,
        step,
        ..Default::default()
    });
    a.set_mode(Mode::Characters);
    a.tool = Tool::Pose;
}

fn animate_tracks(a: &mut EditorApp) {
    rigged_person(a, RigStep::Play, true);
    a.set_mode(Mode::Animate);
    a.add_camera_track();
    a.add_place_track();
    a.add_clips_track();
    a.add_scene_track();
}

fn water(a: &mut EditorApp) {
    let mut doc = tf_water::WaterDoc::default();
    let size = a.terrain.size();
    let look = |name| tf_water::preset(name).map(|p| p.look()).unwrap_or_default();
    let lake = doc.add(
        tf_water::WaterShape::Lake(tf_water::Lake {
            level: 3.0,
            seed: size * 0.5,
        }),
        look("Calm lake"),
    );
    let river = tf_water::River::fit(
        &[
            Vec2::new(size.x * 0.8, size.y * 0.2),
            Vec2::new(size.x * 0.5, size.y * 0.25),
            Vec2::new(size.x * 0.2, size.y * 0.2),
        ],
        4.0,
        0.8,
        &a.terrain,
    );
    doc.add(tf_water::WaterShape::River(river), look("River"));
    a.water.doc = doc;
    a.water.after_history_step();
    a.set_mode(Mode::Scene);
    a.selected = SceneItem::Water(lake);
}

fn texture_painting(a: &mut EditorApp) {
    a.set_mode(Mode::Model);
    a.add_shape("Cube", tf_model::Primitive::Cube { size: 2.0 });
    if let Some(id) = a.models.doc.active {
        a.start_painting(id);
    }
    a.tool = Tool::PaintTexture;
}

// ---- Checks after every step ------------------------------------------------

/// Every link joins pins that exist, and every picked node is in the graph.
fn graph_holds<K: tf_material::tf_graph::NodeKind>(
    graph: &tf_material::tf_graph::Graph<K>,
    picked: &std::collections::BTreeSet<tf_material::tf_graph::NodeId>,
) -> Result<(), String> {
    for l in graph.links() {
        let ok = |id, pin, input: bool| {
            graph.node(id).is_some_and(|n| {
                pin < if input {
                    n.kind.input_count()
                } else {
                    n.kind.output_count()
                }
            })
        };
        if !ok(l.from.node, l.from.pin, false) || !ok(l.to.node, l.to.pin, true) {
            return Err(format!("a link joins a missing node or pin: {l:?}"));
        }
    }
    match picked.iter().find(|id| graph.node(**id).is_none()) {
        Some(id) => Err(format!("node {id:?} is picked but not in the graph")),
        None => Ok(()),
    }
}

pub static CHECKS: &[Check<EditorApp>] = &[
    Check {
        name: "the open game screen and the picked element exist",
        run: |a| {
            let g = &a.game_ui;
            if !g.doc.screens.is_empty() && g.screen >= g.doc.screens.len() {
                return Err(format!(
                    "screen {} is open, there are {}",
                    g.screen,
                    g.doc.screens.len()
                ));
            }
            match g.picked {
                Some(id) if g.picked_element().is_none() => Err(format!(
                    "element {id} is picked, but it isn't on the open screen"
                )),
                _ => Ok(()),
            }
        },
    },
    Check {
        name: "the material graph's links and picked nodes exist",
        run: |a| graph_holds(&a.materials.material().graph, &a.materials.view.selected),
    },
    Check {
        name: "the texture graph's links and picked nodes exist",
        run: |a| graph_holds(&a.textures.doc().graph, &a.textures.view.selected),
    },
    Check {
        name: "ground paint covers the terrain",
        run: |a| {
            let (pw, pd) = (a.paint.width(), a.paint.depth());
            let (tw, td) = (a.terrain.width(), a.terrain.depth());
            if (pw, pd) == (tw, td) {
                Ok(())
            } else {
                Err(format!("paint is {pw}x{pd}, terrain is {tw}x{td}"))
            }
        },
    },
    Check {
        name: "the ground paint brush's layer exists",
        run: |a| {
            let n = a.paint.layers().len();
            if a.paint_brush.layer < n {
                Ok(())
            } else {
                Err(format!(
                    "the brush paints layer {}, there are {n} layers",
                    a.paint_brush.layer
                ))
            }
        },
    },
    Check {
        name: "the picked water exists",
        run: |a| match a.selected {
            SceneItem::Water(id) if a.water.doc.get(id).is_none() => {
                Err(format!("the Scene list picks water {id}, which is gone"))
            }
            _ => Ok(()),
        },
    },
    Check {
        name: "picked sounds are in the scene",
        run: |a| {
            for id in &a.models.doc.picked_sounds {
                if a.sound.doc.source(*id).is_none() {
                    return Err(format!("sound {id} is picked, but it is gone"));
                }
            }
            Ok(())
        },
    },
    Check {
        name: "the picked bone is in the skeleton",
        run: |a| {
            let Some(b) = a.chars.selected_bone else {
                return Ok(());
            };
            match a.chars.doc.skeleton() {
                Some(s) if b >= s.len() => Err(format!(
                    "bone {b} is picked, the skeleton has {} bones",
                    s.len()
                )),
                _ => Ok(()),
            }
        },
    },
    Check {
        name: "play was given the physics settings the Inspector shows",
        run: play_got_the_inspectors_settings,
    },
    Check {
        name: "things set to Stays still don't move while playing",
        run: still_things_stay_still,
    },
];

/// While playing, every thing in the game has the physics settings its
/// Inspector shows. (Play copies them when it starts; nothing should swap
/// them for others on the way, as 0.7.0 did with Moves for models.)
fn play_got_the_inspectors_settings(a: &EditorApp) -> Result<(), String> {
    let Some(s) = &a.play.session else {
        return Ok(());
    };
    let world = &s.game.world;
    for i in a.scatter.placements.iter() {
        let Some(asset) = a.scatter.library.get(tf_assets::AssetId(i.object)) else {
            continue;
        };
        let shown = a.physics.get(&asset.key, Some(asset.category));
        if let Some(got) = world.settings_of(i.id)
            && got != shown
        {
            return Err(format!(
                "{} {}: the Inspector shows {shown:?}, play has {got:?}",
                asset.name, i.id
            ));
        }
    }
    for m in &a.models.doc.list.models {
        let shown = a.physics.get(&crate::physics_ui::model_key(m.id), None);
        if let Some(got) = world.settings_of((1 << 62) | m.id)
            && got != shown
        {
            return Err(format!(
                "model {}: the Inspector shows {shown:?}, play has {got:?}",
                m.name
            ));
        }
    }
    Ok(())
}

/// While playing, a thing set to Stays still is where it started, unless
/// game rules may have moved it.
fn still_things_stay_still(a: &EditorApp) -> Result<(), String> {
    let Some(s) = &a.play.session else {
        return Ok(());
    };
    if a.logic.behaviours.values().any(|b| !b.is_empty()) {
        return Ok(());
    }
    let world = &s.game.world;
    for (id, now) in world.all_things() {
        let Some(settings) = world.settings_of(id) else {
            continue;
        };
        if settings.moves != tf_physics::Moves::StaysStill || !world.in_physics(id) {
            continue;
        }
        if let Some(start) = world.start_pose(id)
            && start.position.distance(now.position) > 1e-3
        {
            return Err(format!(
                "{} is set to Stays still but moved from {} to {}",
                world.name_of(id).unwrap_or("a thing"),
                start.position,
                now.position
            ));
        }
    }
    Ok(())
}

// ---- Keys -------------------------------------------------------------------

/// Keyboard shortcuts from help/keys.rs, and the keys each mode reads.
pub static KEYS: &[&str] = &[
    "ctrl+Z",
    "ctrl+Y",
    "ctrl+shift+Z",
    "ctrl+S",
    "ctrl+shift+S",
    "ctrl+O",
    "ctrl+N",
    "ctrl+E",
    "ctrl+D",
    "ctrl+A",
    "ctrl+/",
    "ctrl+shift+M",
    "ctrl+G",
    "ctrl+shift+G",
    "copy",
    "cut",
    "paste",
    "shift+copy",
    "shift+paste",
    "F1",
    "F11",
    "Escape",
    "Enter",
    "Delete",
    "Backspace",
    "Space",
    // Play and stop.
    "F5",
    "ctrl+P",
    "Tab",
    "F",
    "G",
    "K",
    "Q",
    "W",
    "E",
    "R",
    "T",
    "X",
    "Z",
    "S",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "[",
    "]",
    "Home",
    "End",
    "ArrowLeft",
    "ArrowRight",
    "ArrowUp",
    "ArrowDown",
    "shift+ArrowLeft",
    "shift+ArrowDown",
];

// ---- Controls never pressed ---------------------------------------------------

/// Controls the tester leaves alone, and why.
pub static SKIP: &[&str] = &[
    // The updater reads GitHub over the network and can run an installer.
    "Check for updates",
    "Check again",
    "Try again",
    "Install and restart",
    "Open the releases page",
];
