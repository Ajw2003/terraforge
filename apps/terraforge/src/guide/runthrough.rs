//! Run-throughs: every guide done end to end by the app tester, pressing
//! TerraForge's real buttons by the names the guide uses, then checking
//! that each step ticked by itself. A renamed button, or a sign that no
//! longer fires, fails here with the step, what is on screen and what the
//! bottom bar said.
//!
//! What a test can't do without a window, it does the way the 3D view or a
//! box canvas does (a sculpt stroke, a click on low ground, a link between
//! two boxes), through the same functions. A few steps need the graphics
//! card, the .NET SDK or a file you pick, and are only pressed past
//! ([`Act::CantRunHere`]); docs/GUIDES.md lists them.
//!
//! Like the app tester's own sessions, the run-throughs run in a child copy
//! of this test program, in a folder of its own, because TerraForge saves
//! exports next to where it runs.

use super::paths;
use super::{GuideDef, Sign, list::*};
use crate::app::EditorApp;
use crate::monkey::{Harness, Step as Press};
use std::path::Path;
use std::process::Command;
use tf_core::glam::Vec2;

/// One thing done during a step.
enum Act {
    /// An app tester line, such as `click Button "Add a lake"`.
    P(&'static str),
    /// What the 3D view or a box canvas would do.
    Do(fn(&mut EditorApp)),
    /// The step needs the graphics card, the .NET SDK or a file you pick;
    /// the run-through presses Next step and doesn't check its sign.
    CantRunHere,
    /// Press the first of these that is on screen, for a button whose name
    /// says what it will do, such as Save over the Library sound.
    Any(&'static [&'static str]),
    /// Let frames pass until this is true, for work done in the
    /// background (a texture bake), for at most a minute.
    Until(fn(&EditorApp) -> bool),
}
use Act::*;

struct Run {
    guide: &'static GuideDef,
    /// Press Open the practice scene first.
    practice: bool,
    /// The acts of each step, in order.
    steps: &'static [&'static [Act]],
}

// ---- What the 3D view and the canvases do ----------------------------------

fn middle(a: &EditorApp) -> Vec2 {
    a.terrain.size() * 0.5
}

/// A short stroke with the current terrain tool (sculpt or paint).
fn stroke(a: &mut EditorApp) {
    let c = middle(a);
    let y = a.terrain.sample(c.x, c.y);
    for i in 0..5 {
        a.stroke_frame(c + Vec2::new(i as f32, 0.0), y, false, 0.1);
    }
    a.finish_stroke();
}

fn plant_stroke(a: &mut EditorApp) {
    let c = middle(a);
    a.plant_stroke = Some(crate::app::PlantStroke {
        record: Default::default(),
        remove: false,
        mix_name: a.plant_brush.mix_name(),
    });
    let dab = a.plant_brush.dab(c, false);
    if let Some(stroke) = &mut a.plant_stroke {
        tf_foliage::paint(&mut a.foliage, &a.terrain, &dab, 0.5, &mut stroke.record);
    }
    a.end_plant_stroke();
}

fn scatter(a: &mut EditorApp, erase: bool) {
    let c = middle(a);
    for i in 0..4 {
        a.scatter_dab(c + Vec2::new(i as f32 * 4.0, 0.0), erase);
    }
    a.finish_scatter_stroke();
}

/// Click the lowest point of the practice valley with Add a lake.
fn click_lake(a: &mut EditorApp) {
    let c = middle(a);
    let y = a.terrain.sample(c.x, c.y);
    a.preview_lake(c, y);
}

/// Click from the valley's rim down into the lake with Draw a river.
fn click_river(a: &mut EditorApp) {
    let c = middle(a);
    let w = a.terrain.size().x;
    a.water.river_points = vec![c + Vec2::new(w * 0.35, 0.0), c + Vec2::new(w * 0.05, 0.0)];
    a.preview_river();
}

/// Drag a box over the middle of the ground with Select.
fn drag_box(a: &mut EditorApp) {
    let (w, d) = (a.terrain.width(), a.terrain.depth());
    let spacing = a.terrain.spacing();
    let sel = tf_select::Selection {
        ground: Some(tf_select::GroundArea::rect(
            w / 2 - 10,
            d / 2 - 10,
            20,
            20,
            spacing,
        )),
        ..Default::default()
    };
    a.set_selection(sel, "Selected a ground area of 20 x 20 m".into());
}

fn click_paste(a: &mut EditorApp) {
    let c = middle(a);
    a.place_paste(c + Vec2::new(30.0, 30.0));
}

/// The newest box on the open rules with this title, as the canvas shows it.
fn box_id(a: &mut EditorApp, title: &str) -> Option<tf_graph::NodeId> {
    let b = a.logic.current_mut()?;
    b.graph
        .nodes()
        .iter()
        .rev()
        .find(|n| n.kind.op.word().title == title)
        .map(|n| n.id)
}

/// Drag from `from`'s right dot number `out` to `to`'s left dot number
/// `inp`, as on the Logic canvas.
fn wire(a: &mut EditorApp, from: &str, out: usize, to: &str, inp: usize) {
    use tf_graph::{InPin, OutPin};
    let (Some(f), Some(t)) = (box_id(a, from), box_id(a, to)) else {
        eprintln!("  (no {from} or {to} box to link)");
        return;
    };
    let b = a.logic.current_mut().unwrap();
    if let Err(e) = b
        .graph
        .connect(OutPin { node: f, pin: out }, InPin { node: t, pin: inp })
    {
        eprintln!("  ({from} doesn't link to {to}: {e:?})");
    }
}

/// Type a name into the picked box's name, as in the Inspector.
fn name_box(a: &mut EditorApp, title: &str, name: &str) {
    let Some(id) = box_id(a, title) else {
        eprintln!("  (no {title} box to name)");
        return;
    };
    let b = a.logic.current_mut().unwrap();
    b.graph.node_mut(id).unwrap().kind.name = name.into();
    a.logic.declare_and_tidy();
}

/// Type a number into a box's input `pin`, as in the Inspector.
fn number_box(a: &mut EditorApp, title: &str, pin: usize, v: f32) {
    let Some(id) = box_id(a, title) else {
        eprintln!("  (no {title} box to type in)");
        return;
    };
    let b = a.logic.current_mut().unwrap();
    b.graph.node_mut(id).unwrap().kind.values[pin] = Some(tf_logic::Value::Number(v));
}

/// Notice the player: enters -> If <- Is the player.
fn link_player(a: &mut EditorApp) {
    wire(a, "When something enters", 0, "If", 0);
    wire(a, "When something enters", 1, "Is the player", 0);
    wire(a, "Is the player", 0, "If", 1);
}

fn link_sound(a: &mut EditorApp) {
    wire(a, "If", 0, "Play a sound", 0);
    name_box(a, "Play a sound", "Coin");
    // The sound picker's "From the Library" choice, when Make a sound
    // saved Coin to the Library and the scene doesn't have it yet.
    if a.sound.store.bytes("Coin.wav").is_none() {
        // Make a sound saves its file name in small letters.
        if let Err(e) = a.library_sound_to_scene("coin.wav") {
            eprintln!("  (no Coin sound in the Library: {e})");
        }
    }
}

/// Pick The whole scene under Game rules on and open its rules, or add
/// them when it has none, as Make a main menu and a HUD says.
fn open_scene_rules(a: &mut EditorApp) {
    let scene = tf_logic::SCENE.to_string();
    if a.logic
        .behaviours
        .get(&scene)
        .is_some_and(|l| !l.is_empty())
    {
        a.logic.owner = Some(scene);
        a.logic.open = 0;
    } else {
        a.add_behaviour(&scene);
    }
}

fn link_send_and_destroy(a: &mut EditorApp) {
    name_box(a, "Send message", "Coin");
    wire(a, "Play a sound", 0, "Send message", 0);
    wire(a, "Send message", 0, "Destroy", 0);
}

fn link_count(a: &mut EditorApp) {
    name_box(a, "When a message arrives", "Coin");
    name_box(a, "Change variable", "Score");
    number_box(a, "Change variable", 1, 1.0);
    wire(a, "When a message arrives", 0, "Change variable", 0);
}

fn link_start(a: &mut EditorApp) {
    name_box(a, "When a button is pressed", "Play");
    name_box(a, "Set variable", "Score");
    number_box(a, "Set variable", 1, 0.0);
    wire(a, "When a button is pressed", 0, "Set variable", 0);
}

fn link_at_least(a: &mut EditorApp) {
    number_box(a, "Is at least", 1, 5.0);
    wire(a, "Variable", 0, "Is at least", 0);
    wire(a, "Is at least", 0, "If", 1);
}

fn link_win(a: &mut EditorApp) {
    name_box(a, "Show screen", "You win");
    wire(a, "If", 0, "Show screen", 0);
}

fn link_clock(a: &mut EditorApp) {
    number_box(a, "Start timer", 1, 60.0);
    wire(a, "Set variable", 0, "Start timer", 0);
}

fn link_lose(a: &mut EditorApp) {
    name_box(a, "Show screen", "Time's up");
    wire(a, "When a timer ends", 0, "Show screen", 0);
}

/// Rename the open screen, as in the Inspector.
fn name_screen(a: &mut EditorApp, name: &str) {
    let i = a.game_ui.screen;
    a.game_ui.doc.screens[i].name = name.into();
    a.game_ui.label(format!("Changed the {name} screen"));
}

/// Type Coins: {Score} under What it says for the picked text, as Make a
/// main menu and a HUD says.
fn type_coins(a: &mut EditorApp) {
    if let Some((t, _)) = a.game_ui.picked_mut().and_then(|e| e.kind.text_mut()) {
        *t = "Coins: {Score}".into();
    }
}

/// Change the picked model, as the Inspector does.
fn the_model(a: &mut EditorApp, f: impl FnOnce(&mut tf_model::Model)) {
    match a
        .models
        .doc
        .active
        .and_then(|id| a.models.doc.list.get_mut(id))
    {
        Some(m) => f(m),
        None => eprintln!("  (no model is picked)"),
    }
}

/// Pick the first face of the model being edited, as a click on it with
/// Select does.
fn pick_a_face(a: &mut EditorApp) {
    a.set_element_mode(tf_model::ElementMode::Face);
    let doc = &mut a.models.doc;
    if let Some(sel) = doc
        .active_model()
        .map(|m| tf_model::MeshSelection::from_faces(&m.mesh, [0]))
    {
        doc.sel = sel;
    }
}

/// Pick a new colour for the material's Colour box, as in the Inspector.
fn pick_colour(a: &mut EditorApp) {
    use tf_material::nodes::Op;
    let i = a.materials.current;
    let Some(e) = a.materials.library.get_mut(i) else {
        eprintln!("  (no material is open)");
        return;
    };
    let ids: Vec<_> = e.material.graph.nodes().iter().map(|n| n.id).collect();
    for id in ids {
        if let Some(n) = e.material.graph.node_mut(id)
            && let Op::Colour { rgb, .. } = &mut n.kind.op
        {
            *rgb = [0.2, 0.5, 0.9];
        }
    }
}

/// Duplicate the coin three more times, moving each copy along.
fn spread_coins(a: &mut EditorApp) {
    for i in 0..3 {
        a.duplicate_models();
        the_model(a, |m| m.transform.translation.x += 3.0 * (i + 2) as f32);
        a.flush_model_edits();
    }
    the_model(a, |m| m.transform.translation.x += 3.0);
    a.flush_model_edits();
}

/// Drag a number in Change the budgets: raise the picked target's
/// triangle budget.
fn change_budget(a: &mut EditorApp) {
    let i = a.perf.budgets.picked;
    if let Some(t) = a.perf.budgets.targets.get_mut(i) {
        t.triangles += 100_000;
    }
}

// ---- The run-throughs ---------------------------------------------------------

const MODE_TERRAIN: Act = P(r#"click Button "Terrain""#);
const APPLY: Act = P("key enter");
const NEXT: Act = P(r#"click Button "Next step""#);
const FINISH: Act = P(r#"click Button "Finish""#);
const PLAY: Act = P(r#"click Button "Play""#);

static RUNS: &[Run] = &[
    Run {
        guide: &NEW_TERRAIN,
        practice: false,
        steps: &[
            &[MODE_TERRAIN],
            &[P(r#"click Button "New hilly terrain""#), APPLY],
            &[P(r#"click Button "Sculpt ground""#), Do(stroke)],
            &[
                P(r#"click Button "File""#),
                P(r#"click Button "Save scene  (Ctrl+S)""#),
            ],
        ],
    },
    Run {
        guide: &PAINT_GROUND,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Paint""#),
                P(r#"click Button "Paint ground""#),
            ],
            &[P(r#"click Button "Dirt""#), Do(stroke)],
            &[
                P(r#"click DisclosureTriangle "New layer""#),
                P(r#"type TextInput "Name, like Moss" "Moss""#),
                P(r#"click Button "Add layer""#),
            ],
            &[
                P(r#"click DisclosureTriangle "Chosen layer: Moss""#),
                P(
                    r#"click ComboBox "Draw this layer in its flat colour, a material from Materials mode, a texture from the Textures page or a picture file. The Unity export carries the choice.""#,
                ),
                P(r#"click Button "First material""#),
            ],
            &[
                P(r#"click DisclosureTriangle "Whole terrain""#),
                P(r#"click Button "Auto paint by slope""#),
                APPLY,
            ],
        ],
    },
    Run {
        guide: &BRING_IN_HEIGHTMAP,
        practice: true,
        steps: &[
            &[MODE_TERRAIN],
            &[P(r#"click DisclosureTriangle "Heightmap files""#), NEXT],
            &[
                P(r#"click Button "Import heightmap (.raw or .png)""#),
                APPLY,
            ],
            &[NEXT],
            &[PLAY],
        ],
    },
    Run {
        guide: &LAKE_AND_RIVER,
        practice: true,
        steps: &[
            &[MODE_TERRAIN, P(r#"click Button "Add a lake""#)],
            &[Do(click_lake), APPLY],
            &[P(r#"click Button "Draw a river""#), Do(click_river), APPLY],
            &[
                P(r#"click Button "Lake 1""#),
                P(r#"click Button "Clear pond""#),
            ],
            &[P(r#"click Button "Test ripples""#), CantRunHere],
        ],
    },
    Run {
        guide: &SKY_AND_WEATHER,
        practice: true,
        steps: &[
            &[P(r#"click Button "Sky""#)],
            &[P(r#"click Button "Light rain""#)],
            &[
                P(r#"click DisclosureTriangle "Time presets""#),
                P(r#"click Button "Sunset""#),
            ],
            &[
                P(r#"click DisclosureTriangle "Wind""#),
                Do(|a| a.weather.wind_speed = 9.0),
            ],
        ],
    },
    Run {
        guide: &PLANT_A_FOREST,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Paint""#),
                P(r#"click Button "Paint plants""#),
            ],
            &[P(r#"click Button "Pine forest""#), Do(plant_stroke)],
            &[
                P(r#"click Button "Scatter objects""#),
                P(r#"click Button "Pine tree""#),
                Do(|a| scatter(a, false)),
            ],
            &[
                P(r#"click Button "Erase objects""#),
                Do(|a| scatter(a, true)),
            ],
        ],
    },
    Run {
        guide: &BIOMES,
        practice: true,
        steps: &[
            &[P(r#"click Button "Paint""#), P(r#"click Button "Biomes""#)],
            &[P(r#"click Button "Add Meadow valley""#)],
            &[NEXT],
            &[
                P(r#"click Button "Preview the biomes""#),
                P("wait 30"),
                APPLY,
            ],
            &[FINISH],
        ],
    },
    Run {
        guide: &COPY_THE_WORLD,
        practice: true,
        steps: &[
            &[P(r#"click Button "Scene""#), P(r#"click Button "Select""#)],
            &[Do(drag_box)],
            &[P(r#"click Button "Copy""#)],
            &[P(r#"click Button "Paste""#), Do(click_paste)],
        ],
    },
    Run {
        guide: &GAME_PROP,
        practice: false,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click Button "Add""#),
            ],
            &[
                P(r#"click Button "Edit shape""#),
                Do(pick_a_face),
                P(r#"click Button "Extrude""#),
                APPLY,
            ],
            &[
                P(r#"click Button "Whole models""#),
                P("wait 2"),
                P(r#"click DisclosureTriangle "Modifiers""#),
                P("wait 2"),
                P(r#"click ComboBox "" #2"#),
                P(r#"click Button "Mirror""#),
            ],
            &[
                P(r#"click DisclosureTriangle "Materials""#),
                P(r#"click Button "Add a material slot""#),
                P(r#"click Button "Edit shape""#),
                Do(pick_a_face),
                // The press lands beside the button in the test window, so do
                // what it does.
                Do(|a| {
                    a.model_edit("Set the material of faces", |m, s| {
                        tf_model::ops::set_material(m, &s.faces, 1);
                        Ok(s.clone())
                    })
                }),
            ],
            &[
                P(r#"click Button "Edit shape""#),
                P(r#"click DisclosureTriangle "UV map""#),
                P(r#"click Button "Smart project""#),
            ],
            &[
                P(r#"click Button "Whole models""#),
                P(r#"click DisclosureTriangle "Check for problems""#),
                P(r#"click Button "Check this model""#),
            ],
        ],
    },
    Run {
        guide: &GAME_READY,
        practice: false,
        steps: &[
            &[
                P(r#"click Button "Scene""#),
                P(r#"click Button "Prepare models""#),
            ],
            &[P(r#"click Button "Boulder""#)],
            &[P(r#"click Button "Far scenery""#)],
            &[
                P(r#"click DisclosureTriangle "Clean up the mesh""#),
                P(r#"click Button "Merge close points""#),
                P("wait 30"),
                NEXT,
            ],
            &[
                P(r#"click Button "Paint""#),
                P(r#"click Button "Scatter objects""#),
                P(r#"click Button "Boulder""#),
                Do(|a| scatter(a, false)),
            ],
        ],
    },
    Run {
        guide: &PAINT_A_TEXTURE,
        practice: true,
        steps: &[
            &[P(r#"click Button "Paint texture""#)],
            &[P(r#"click Button "Start painting Cube""#)],
            &[CantRunHere],
            &[P(r#"click Button "Add smart material""#)],
            &[
                P(r#"click Button "File""#),
                P(r#"click Button "Save scene  (Ctrl+S)""#),
            ],
        ],
    },
    Run {
        guide: &TEXTURE_FROM_BOXES,
        practice: false,
        steps: &[
            &[
                P(r#"click Button "Materials""#),
                P(r#"click Button "Textures""#),
            ],
            &[P(r#"click Button "Stone""#), P("wait 5")],
            &[P(r#"click Button "Noise""#), P("wait 5")],
            &[CantRunHere],
            &[
                P(r#"click DisclosureTriangle "Use it""#),
                P(r#"click Button "Make a material from this""#),
                Until(|a| !a.textures.baking()),
                P("wait 3"),
            ],
        ],
    },
    Run {
        guide: &MAKE_A_MATERIAL,
        practice: false,
        steps: &[
            &[P(r#"click Button "Materials""#)],
            &[P(r#"click Button "New material""#), P("wait 5")],
            &[Do(pick_colour), P("wait 5")],
            &[
                P(r#"click DisclosureTriangle "Use this material on""#),
                P(r#"click CheckBox "Boulder""#),
            ],
        ],
    },
    Run {
        guide: &RIG_A_CHARACTER,
        practice: false,
        steps: &[
            &[P(r#"click Button "Characters""#)],
            &[P(r#"click Button "Practice person""#), NEXT],
            &[
                P(r#"click Button "Place joint markers""#),
                P(r#"click Button "Place these markers""#),
            ],
            &[
                NEXT,
                P(r#"click Button "Make skeleton and skin""#),
                P(r#"click Button "Make this skeleton""#),
            ],
            &[
                NEXT,
                P(r#"click Button "Waving""#),
                P(r#"click Button "Use this pose""#),
            ],
            &[NEXT, P(r#"click Button "New clip from the pose""#)],
        ],
    },
    Run {
        guide: &SHORT_SHOT,
        practice: true,
        steps: &[
            &[P(r#"click Button "Animate""#)],
            &[P(r#"click Button "Slow push in""#)],
            &[P("key space")],
            &[
                P("key space"),
                P(r#"click Button "Next frame""#),
                P(r#"click Button "Key camera from this view""#),
            ],
            &[CantRunHere],
        ],
    },
    Run {
        guide: &WALK_AROUND,
        practice: true,
        steps: &[&[NEXT], &[P(r#"click Button "Play""#)], &[P("key escape")]],
    },
    Run {
        guide: &FALL_AND_ROLL,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click Button "Add""#),
            ],
            &[P(r#"click Button "Move""#), CantRunHere],
            &[
                P(r#"click DisclosureTriangle "Physics""#),
                P(r#"click Button "Pushed by physics""#),
            ],
            &[P(r#"click Button "Play""#)],
        ],
    },
    Run {
        guide: &CHOOSE_PLAYER,
        practice: true,
        steps: &[
            &[
                P(
                    r#"click ComboBox "How you play: First-person walks on the ground at a person's height; Third-person walks as the scene's character with the camera behind it; Free camera flies through everything.""#,
                ),
                P(r#"click Button "Third-person""#),
            ],
            &[
                P(r#"click Button "Characters""#),
                P(r#"click Button "Practice person""#),
            ],
            &[
                NEXT,
                P(r#"click Button "Place joint markers""#),
                P(r#"click Button "Place these markers""#),
                NEXT,
                P(r#"click Button "Make skeleton and skin""#),
                P(r#"click Button "Make this skeleton""#),
            ],
            &[CantRunHere],
            &[PLAY],
            &[P("key escape")],
        ],
    },
    Run {
        guide: &MAKE_A_COIN,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                P(r#"click Button "Cylinder""#),
                P(r#"click Button "Add""#),
            ],
            &[
                P(r#"click Button "Resize""#),
                Do(|a| the_model(a, |m| m.transform.scale.y = 0.15)),
                P("wait 3"),
            ],
            &[
                P(r#"click DisclosureTriangle "Materials""#),
                Do(|a| {
                    the_model(a, |m| {
                        for slot in &mut m.mesh.materials {
                            slot.color = crate::sample_game::GOLD;
                        }
                    })
                }),
                P("wait 3"),
            ],
            &[
                Do(|a| the_model(a, |m| m.name = "Coin".into())),
                P("wait 3"),
            ],
            &[
                P(r#"click DisclosureTriangle "Physics""#),
                P(r#"click CheckBox "Trigger zone""#),
            ],
        ],
    },
    Run {
        guide: &COIN_AND_SCORE,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Logic""#),
                P(
                    r#"click ComboBox "Rules on a Library object run on every copy of it. Rules on the whole scene run once.""#,
                ),
                P(r#"click Button "Model: Coin""#),
                // A click through the screen reader leaves the list open.
                P("key escape"),
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                P(r#"click Button "Boxes""#),
                P(r#"click Button "When something enters""#),
                P(r#"click DisclosureTriangle "Decide and wait""#),
                P(r#"click Button "If""#),
                P(r#"click DisclosureTriangle "Values""#),
                P(r#"click Button "Is the player""#),
                Do(link_player),
                P("wait 3"),
            ],
            &[
                P(r#"click DisclosureTriangle "Do""#),
                P(r#"click Button "Play a sound""#),
                Do(link_sound),
                P("wait 3"),
            ],
            &[
                P(r#"click Button "Send message""#),
                P(r#"click Button "Destroy""#),
                Do(link_send_and_destroy),
                P("wait 3"),
            ],
            &[
                P(r#"click Button "Logic list""#),
                P(
                    r#"click ComboBox "Rules on a Library object run on every copy of it. Rules on the whole scene run once.""#,
                ),
                P(r#"click Button "The whole scene""#),
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                P(r#"click Button "Boxes""#),
                P(r#"click Button "When a message arrives""#),
                P(r#"click DisclosureTriangle "Variables""#),
                P(r#"click Button "Change variable""#),
                Do(link_count),
                P("wait 3"),
            ],
            &[PLAY],
        ],
    },
    Run {
        guide: &RULE_IN_CSHARP,
        practice: true,
        steps: &[
            &[P(r#"click Button "Logic""#)],
            &[P(r#"click Button "Add a C# script""#)],
            &[CantRunHere],
            &[NEXT],
            &[CantRunHere],
        ],
    },
    Run {
        guide: &GAME_UI,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Menus""#),
                P(r#"click Button "Add a ready-made screen""#),
                P(r#"click Button "Main menu""#),
                P(r#"click Button "Add a ready-made screen""#),
                P(r#"click Button "HUD""#),
            ],
            &[CantRunHere],
            &[P(r#"click Button "Text: Score""#), Do(type_coins)],
            &[NEXT],
            &[
                P(r#"click Button "Logic""#),
                Do(open_scene_rules),
                P(r#"click Button "Boxes""#),
                P(r#"click Button "When a button is pressed""#),
                P(r#"click DisclosureTriangle "Variables""#),
                P(r#"click Button "Set variable""#),
                Do(link_start),
                P("wait 3"),
            ],
            &[PLAY],
        ],
    },
    Run {
        guide: &WIN_AND_LOSE,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Menus""#),
                P(r#"click Button "Add a ready-made screen""#),
                P(r#"click Button "Message""#),
                Do(|a| name_screen(a, "You win")),
            ],
            &[
                P(r#"click Button "Add a ready-made screen""#),
                P(r#"click Button "Message""#),
                Do(|a| name_screen(a, "Time's up")),
            ],
            &[
                P(r#"click Button "Logic""#),
                Do(open_scene_rules),
                P(r#"click Button "Boxes""#),
                P(r#"click DisclosureTriangle "Decide and wait""#),
                P(r#"click Button "If""#),
                Do(|a| wire(a, "Change variable", 0, "If", 0)),
                P("wait 3"),
            ],
            &[
                P(r#"click DisclosureTriangle "Variables""#),
                P(r#"click Button "Variable""#),
                P(r#"click DisclosureTriangle "Compare and logic""#),
                P(r#"click Button "Is at least""#),
                Do(link_at_least),
                P("wait 3"),
            ],
            &[
                P(r#"click DisclosureTriangle "Do""#),
                P(r#"click Button "Show screen""#),
                Do(link_win),
                P("wait 3"),
            ],
            &[
                P(r#"click Button "Start timer""#),
                Do(link_clock),
                P("wait 3"),
            ],
            &[
                P(r#"click Button "When a timer ends""#),
                P(r#"click Button "Show screen""#),
                Do(link_lose),
                P("wait 3"),
            ],
            &[PLAY],
        ],
    },
    Run {
        guide: &PLACE_COINS,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click Button "Coin""#),
            ],
            &[P(r#"click Button "Duplicate""#)],
            &[Do(spread_coins)],
            &[PLAY],
        ],
    },
    Run {
        guide: &PAINTED_LOOK,
        practice: true,
        steps: &[
            &[P(r#"click Button "Scene""#), P(r#"click Button "Look""#)],
            &[P(r#"click Button "Ink on paper""#)],
            &[NEXT],
            &[CantRunHere],
            &[PLAY],
        ],
    },
    Run {
        guide: &MAKE_AN_EFFECT,
        practice: false,
        steps: &[
            &[P(r#"click Button "Effects""#)],
            &[P(r#"click Button "Sparks""#), P("key enter")],
            &[CantRunHere],
            &[FINISH],
        ],
    },
    Run {
        guide: &SCENE_SOUND,
        practice: true,
        steps: &[
            &[P(r#"click Button "Model""#), CantRunHere],
            &[NEXT],
            &[NEXT],
            &[P(r#"click Button "Sky""#)],
            &[P(r#"click Button "Animate""#), CantRunHere],
        ],
    },
    Run {
        guide: &MAKE_A_SOUND,
        practice: false,
        steps: &[
            &[P(r#"click Button "Sound""#), P(r#"click Button "Pickup""#)],
            &[P(r#"click Button "Vary""#)],
            &[P(r#"click Button "Randomise""#)],
            &[
                Do(|a| a.sound.doc.maker_name = "Coin".into()),
                Any(&[
                    r#"click Button "Save to Library""#,
                    r#"click Button "Save over the Library sound""#,
                ]),
            ],
            &[FINISH],
        ],
    },
    Run {
        guide: &RENDER_PICTURES,
        practice: false,
        steps: &[
            &[
                P(r#"click Button "Scene""#),
                P(r#"click Button "Render images""#),
            ],
            &[P(r#"click Button "Boulder""#), NEXT],
            &[P(r#"click Button "Item icons""#), NEXT],
            &[P(r#"click Button "Preview""#)],
            &[
                // Stop a preview still being made; with a graphics card it
                // is already done.
                Any(&[r#"click Button "Stop""#, "wait 1"]),
                P(r#"click Button "Save pictures""#),
            ],
        ],
    },
    Run {
        guide: &SAVE_AND_OPEN,
        practice: false,
        steps: &[
            &[
                P(r#"click Button "File""#),
                P(r#"click Button "Save scene  (Ctrl+S)""#),
            ],
            &[P(r#"click Button "Sky""#), P(r#"click Button "Storm""#)],
            &[
                P("wait 2"),
                P(r#"click Button "File""#),
                P(r#"click Button "Open scene...  (Ctrl+O)""#),
            ],
            &[
                P(r#"click Button "View""#),
                P(r#"click Button "Where you left off""#),
            ],
        ],
    },
    Run {
        guide: &SEND_TO_ENGINE,
        practice: true,
        steps: &[
            &[P(r#"click Button "Scene""#)],
            &[
                P(r#"click Button "File""#),
                P(r#"click Button "Export whole scene (.glb)""#),
            ],
            &[
                P("wait 2"),
                P(r#"click Button "File""#),
                P(r#"click Button "Export scene for Godot""#),
            ],
            &[FINISH],
        ],
    },
    Run {
        guide: &CHECK_PERFORMANCE,
        practice: false,
        steps: &[
            &[
                P(r#"click Button "Help""#),
                P(r#"click Button "Performance   Ctrl+Shift+P""#),
            ],
            &[P(r#"click Button "Phone""#)],
            &[P(r#"click Button "Guide""#), NEXT],
            &[NEXT],
            &[Do(change_budget)],
        ],
    },
    Run {
        guide: &PLAYTEST,
        practice: false,
        steps: &[
            &[P(r#"click Button "Logic""#)],
            &[PLAY],
            &[
                P(r#"click Button "Help""#),
                P(r#"click Button "Performance   Ctrl+Shift+P""#),
            ],
            &[
                P(r#"click Button "File""#),
                P(r#"click Button "Save scene  (Ctrl+S)""#),
            ],
        ],
    },
    Run {
        guide: &BUILD_GAME,
        practice: false,
        steps: &[
            &[
                P(r#"click Button "File""#),
                P(r#"click Button "Build your game...""#),
            ],
            &[
                Do(|a| a.build.settings.name = "Coin hunt".into()),
                P("wait 3"),
            ],
            &[P(r#"click Button "Guide""#), NEXT],
            &[CantRunHere],
            &[CantRunHere],
        ],
    },
    Run {
        guide: &SEND_TERRAIN_UNITY,
        practice: true,
        steps: &[
            &[MODE_TERRAIN],
            &[
                P(r#"click DisclosureTriangle "Heightmap files""#),
                P(r#"click Button "Export terrain for Unity""#),
            ],
            &[FINISH],
        ],
    },
    Run {
        guide: &SEND_MODEL_UNITY,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click Button "Cube""#),
            ],
            &[
                P(r#"click DisclosureTriangle "Export""#),
                P(r#"click Button "Export for Unity (.fbx)""#),
            ],
            &[
                P(r#"click Button "Scene""#),
                P(r#"click Button "Prepare models""#),
            ],
            &[FINISH],
        ],
    },
    Run {
        guide: &SEND_LOOKS_UNITY,
        practice: false,
        steps: &[
            &[P(r#"click Button "Materials""#)],
            &[P(r#"click Button "New material""#), P("wait 5")],
            &[NEXT],
            &[P(r#"click Button "Textures""#)],
        ],
    },
    Run {
        guide: &SEND_LOOK_AND_EFFECT_UNITY,
        practice: true,
        steps: &[
            &[P(r#"click Button "Scene""#), P(r#"click Button "Look""#)],
            &[P(r#"click Button "Ink on paper""#)],
            &[NEXT],
            &[P(r#"click Button "Effects""#)],
            &[FINISH],
        ],
    },
    Run {
        guide: &SEND_SHOT_UNITY,
        practice: true,
        steps: &[
            &[P(r#"click Button "Animate""#)],
            &[P(r#"click Button "Slow push in""#)],
            &[
                P(r#"click DisclosureTriangle "Unity""#),
                P(r#"click Button "Export timeline for Unity""#),
            ],
            &[FINISH],
        ],
    },
    Run {
        guide: &SEND_SCREENS,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Menus""#),
                P(r#"click Button "Add a ready-made screen""#),
                P(r#"click Button "Main menu""#),
            ],
            &[
                P(r#"click Button "File""#),
                P(r#"click Button "Export game UI for Godot and Unity""#),
            ],
            &[FINISH],
        ],
    },
];

/// Short names for what is on screen, to show beside a control not found.
fn on_screen(h: &Harness<EditorApp>) -> String {
    let mut names: Vec<String> = h
        .seen()
        .iter()
        .filter(|s| !s.widget.label.is_empty() || s.widget.role != "Button")
        .map(|s| {
            format!(
                "{} \"{}\"",
                s.widget.role,
                s.widget.label.replace('\n', " ")
            )
        })
        .collect();
    names.dedup();
    names.join(", ")
}

/// Do one guide end to end. Returns what went wrong, or nothing.
fn run_one(run: &Run, dir: &Path) -> Vec<String> {
    let def = run.guide;
    let mut problems = Vec::new();
    if run.steps.len() != def.steps.len() {
        return vec![format!(
            "{}: the run-through has {} steps, the guide {}",
            def.title,
            run.steps.len(),
            def.steps.len()
        )];
    }
    let work = dir.join(def.id);
    let dialogs = work.join("dialogs");
    std::fs::create_dir_all(&dialogs).unwrap();
    crate::file_dialog::answer_from(Some(dialogs.clone()));
    let mut h = Harness::<EditorApp>::new(&work);
    h.app.start_guide(def);
    h.step(&Press::Wait(2));
    if run.practice {
        let press = r#"click Button "Open the practice scene""#.parse().unwrap();
        if !h.step(&press) {
            problems.push(format!(
                "{}: no Open the practice scene button. On screen: {}",
                def.title,
                on_screen(&h)
            ));
        }
        // The heightmap guide's file is picked from the dialog folder.
        let sample = work.join("practice/sample-heightmap.png");
        if sample.exists() {
            let _ = std::fs::copy(&sample, dialogs.join("sample-heightmap.png"));
        }
    }
    problems.extend(run_steps(&mut h, run));
    if h.app.guide.as_ref().is_some_and(|g| g.id == def.id) {
        problems.push(format!("{}: still running after its last step", def.title));
    }
    crate::file_dialog::answer_from(None);
    problems
}

/// Do a guide's steps in `h`, where the guide is running. Returns what
/// went wrong.
fn run_steps(h: &mut Harness<EditorApp>, run: &Run) -> Vec<String> {
    let def = run.guide;
    let mut problems = Vec::new();
    for (i, acts) in run.steps.iter().enumerate() {
        let step = &def.steps[i];
        let gone_past = |a: &EditorApp| {
            a.guide
                .as_ref()
                .is_none_or(|g| g.id != def.id || g.step > i)
        };
        if gone_past(&h.app) {
            continue;
        }
        let mut gpu = false;
        let mut menu: Option<Press> = None;
        for act in *acts {
            match act {
                P(line) => {
                    let press: Press = line.parse().unwrap();
                    let mut done = h.step(&press);
                    // The guide says "open" a section or menu, which may
                    // already be open (so the press closed it), or a menu
                    // may need a second press right after another menu's
                    // item: press it once more and try again.
                    if !done && let Some(m) = &menu {
                        h.step(m);
                        done = h.step(&press);
                    }
                    let opens = line.starts_with("click DisclosureTriangle")
                        || ["File", "Edit", "View", "Help"]
                            .iter()
                            .any(|m| *line == format!("click Button \"{m}\""));
                    if !line.starts_with("wait") {
                        menu = opens.then_some(press.clone());
                    }
                    if !done {
                        problems.push(format!(
                            "{} / step {} \"{}\": can't find {line}. On screen: {}",
                            def.title,
                            i + 1,
                            step.name,
                            on_screen(h)
                        ));
                        break;
                    }
                }
                Any(lines) => {
                    let pressed = lines.iter().any(|line| {
                        let press: Press = line.parse().unwrap();
                        h.step(&press)
                    });
                    if !pressed {
                        problems.push(format!(
                            "{} / step {} \"{}\": can't find any of {lines:?}. On screen: {}",
                            def.title,
                            i + 1,
                            step.name,
                            on_screen(h)
                        ));
                        break;
                    }
                }
                Do(f) => {
                    f(&mut h.app);
                    h.step(&Press::Wait(2));
                }
                CantRunHere => {
                    gpu = true;
                    h.app.guide_next();
                }
                Until(done) => {
                    let begun = std::time::Instant::now();
                    while !done(&h.app) && begun.elapsed().as_secs() < 60 {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        h.step(&Press::Wait(1));
                    }
                }
            }
        }
        h.step(&Press::Wait(3));
        let seen = h
            .app
            .guide
            .as_ref()
            .is_none_or(|g| g.id != def.id || g.seen.contains(&i));
        if !gone_past(&h.app) {
            problems.push(format!(
                "{} / step {} \"{}\" did not tick. Bottom bar: \"{}\". Newest History: {:?}",
                def.title,
                i + 1,
                step.name,
                h.app.message,
                h.app.history.recent().take(3).collect::<Vec<_>>()
            ));
            h.app.guide_next();
        } else if !gpu && !matches!(step.sign, Sign::You) && !seen {
            problems.push(format!(
                "{} / step {} \"{}\" went on, but TerraForge didn't see it done",
                def.title,
                i + 1,
                step.name
            ));
        }
        // Play holds the panels; stop it unless the next step is to stop it.
        let next_stops = def
            .steps
            .get(i + 1)
            .is_some_and(|s| matches!(s.sign, Sign::When(..)));
        if h.app.playing() && !next_stops {
            h.app.stop_play(None);
            h.step(&Press::Wait(2));
        }
    }
    problems
}

/// Help > Guides starts a guide, and a path goes on to its next guide.
fn run_menus(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let mut h = Harness::<EditorApp>::new(&dir.join("menus"));
    for line in [
        r#"click Button "Help""#,
        r#"click Button "Guides""#,
        r#"click DisclosureTriangle "Save, check and build your game""#,
        r#"click Button "Save, open and get work back""#,
    ] {
        if !h.step(&line.parse().unwrap()) {
            problems.push(format!(
                "Help > Guides: can't find {line}. On screen: {}",
                on_screen(&h)
            ));
            return problems;
        }
    }
    if h.app.guide.as_ref().map(|g| g.id.as_str()) != Some(SAVE_AND_OPEN.id) {
        problems.push("Help > Guides didn't start the guide".into());
    }
    h.app.guide = None;
    h.app.guides.picker_open = true;
    h.step(&Press::Key("escape".into()));
    let line = format!("click Button \"Start: {}\"", paths::WORLD.title);
    if !h.step(&line.parse().unwrap()) {
        problems.push(format!(
            "What do you want to make?: can't find {line}. On screen: {}",
            on_screen(&h)
        ));
        return problems;
    }
    for _ in 0..NEW_TERRAIN.steps.len() {
        h.app.guide_next();
    }
    match &h.app.guide {
        Some(g) if g.id == PAINT_GROUND.id && g.path.as_deref() == Some(paths::WORLD.id) => {}
        other => problems.push(format!(
            "after the first guide of a path, expected {}, got {other:?}",
            PAINT_GROUND.title
        )),
    }
    problems
}

/// A small game, every guide in turn in one scene, from What do you want
/// to make? as a new user does it, with no practice scenes; then Coin hunt
/// is played to check the guides make a game that can be won and lost.
fn run_small_game(dir: &Path) -> Vec<String> {
    let work = dir.join("small_game");
    let dialogs = work.join("dialogs");
    std::fs::create_dir_all(&dialogs).unwrap();
    crate::file_dialog::answer_from(Some(dialogs));
    let mut h = Harness::<EditorApp>::new(&work);
    h.app.start_path(&paths::SMALL_GAME);
    h.step(&Press::Wait(2));
    let mut problems = Vec::new();
    for def in paths::SMALL_GAME.guides {
        let on = h.app.guide.as_ref().map(|g| g.id.clone());
        if on.as_deref() != Some(def.id) {
            problems.push(format!(
                "A small game: expected {} next, but the guide running is {on:?}",
                def.title
            ));
            break;
        }
        let run = RUNS.iter().find(|r| r.guide.id == def.id).unwrap();
        problems.extend(
            run_steps(&mut h, run)
                .into_iter()
                .map(|p| format!("A small game: {p}")),
        );
    }
    if h.app.guide.is_some() {
        problems.push(format!("A small game: still running {:?}", h.app.guide));
    }
    let played = crate::sample_game::play_coin_hunt(&mut h.app);
    if !played.is_empty() {
        eprintln!("  (Notices: {:?})", h.app.notices);
        for (key, list) in &h.app.logic.behaviours {
            for b in list {
                eprintln!("  ({key}:\n{})", tf_logic::csharp::text(b));
            }
        }
    }
    problems.extend(
        played
            .into_iter()
            .map(|p| format!("A small game, played: {p}")),
    );
    crate::file_dialog::answer_from(None);
    problems
}

const CHILD: &str = "guide::runthrough::child";

/// Every guide, done end to end. Runs in a child test program in a fresh
/// folder (see the module notes). `GUIDE=<id>` runs one guide only.
#[test]
fn every_guide_runs_through() {
    let work = std::env::temp_dir().join(format!("terraforge-guides-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            CHILD,
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .current_dir(&work)
        .env("RUST_BACKTRACE", "0")
        .status()
        .expect("start the run-throughs");
    let _ = std::fs::remove_dir_all(&work);
    assert!(
        status.success(),
        "a guide's run-through failed; the report is above"
    );
}

#[test]
#[ignore = "run by every_guide_runs_through, in a folder of its own"]
fn child() {
    let dir = std::env::current_dir().unwrap();
    let only = std::env::var("GUIDE").ok().filter(|g| !g.is_empty());
    let mut problems = Vec::new();
    for run in RUNS {
        if only.as_deref().is_some_and(|o| o != run.guide.id) {
            continue;
        }
        problems.extend(run_one(run, &dir));
    }
    if only.is_none() {
        problems.extend(run_menus(&dir));
    }
    if only.as_deref().is_none_or(|o| o == paths::SMALL_GAME.id) {
        problems.extend(run_small_game(&dir));
    }
    for p in &problems {
        eprintln!("- {p}");
    }
    assert!(
        problems.is_empty(),
        "{} problem(s) in the guides",
        problems.len()
    );
}

/// Every guide has a run-through.
#[test]
fn every_guide_has_a_run_through() {
    for g in super::ALL {
        assert!(
            RUNS.iter().any(|r| r.guide.id == g.id),
            "{} has no run-through in guide/runthrough.rs",
            g.title
        );
    }
}

/// A step ticks when its last act is done, not its first: opening Edit
/// shape is not the extrude, and adding the boxes is not linking them. A
/// done step folds to its name, so an early tick hides the rest of its
/// words.
#[test]
fn steps_wait_until_they_are_done() {
    let dir = std::env::temp_dir().join(format!("tf_guide_wait_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Harness::<EditorApp>::new(&dir);
    let press = |h: &mut Harness<EditorApp>, line: &str| {
        let p: Press = line.parse().unwrap();
        assert!(h.step(&p), "can't find {line}");
        h.step(&Press::Wait(3));
    };
    let step = |h: &Harness<EditorApp>| h.app.guide.as_ref().map(|g| g.step);

    // Make a game prop, Edit the shape.
    h.app.start_guide(&GAME_PROP);
    press(&mut h, r#"click Button "Model""#);
    press(&mut h, r#"click Button "Look around""#);
    press(&mut h, r#"click Button "Add""#);
    assert_eq!(step(&h), Some(1));
    press(&mut h, r#"click Button "Edit shape""#);
    assert_eq!(step(&h), Some(1), "Edit the shape ticked on Edit shape");
    pick_a_face(&mut h.app);
    press(&mut h, r#"click Button "Extrude""#);
    press(&mut h, "key enter");
    assert_eq!(step(&h), Some(2), "Edit the shape didn't tick on Extrude");

    // Make the coin count, Notice the player, on the scene's rules.
    h.app.start_guide(&COIN_AND_SCORE);
    h.app.guide_next();
    press(&mut h, r#"click Button "Logic""#);
    open_scene_rules(&mut h.app);
    h.step(&Press::Wait(3));
    press(&mut h, r#"click Button "Boxes""#);
    press(&mut h, r#"click Button "When something enters""#);
    press(&mut h, r#"click DisclosureTriangle "Decide and wait""#);
    press(&mut h, r#"click Button "If""#);
    press(&mut h, r#"click DisclosureTriangle "Values""#);
    press(&mut h, r#"click Button "Is the player""#);
    assert_eq!(
        step(&h),
        Some(1),
        "Notice the player ticked before its links"
    );
    link_player(&mut h.app);
    h.step(&Press::Wait(3));
    assert_eq!(
        step(&h),
        Some(2),
        "Notice the player didn't tick on its links"
    );
}
