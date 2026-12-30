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
use crate::app::{EditorApp, Tool};
use crate::layout::Mode;
use crate::monkey::{Harness, Step as Press};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::Ordering;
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
    /// Drag with the mouse from the dot named `.1` on the newest box titled
    /// `.0` to the dot named `.3` on the newest box titled `.2`, as a person
    /// links two boxes on the Logic canvas.
    Link(&'static str, &'static str, &'static str, &'static str),
    /// Click the newest box with this title on the Logic canvas with the
    /// mouse, so the Inspector shows it.
    PickBox(&'static str),
    /// Type in Search boxes, above the boxes on the left in Logic mode.
    Search(&'static str),
    /// Type in the text box whose name (its note's first line) is the
    /// first words, such as "Message name".
    TypeIn(&'static str, &'static str),
    /// Type in a picked text's What it says box in Menus and HUD, opening
    /// What it says first when it is closed, as the step's words say.
    Says(&'static str),
    /// Set the slider whose name or note has these words to a value.
    Slide(&'static str, f64),
    /// Picture the act after this one for the step's real pictures, with
    /// what it presses or drags ringed (TF_STEP_PICTURES=1). A step's
    /// shots go with its picture's numbered lines, in order.
    Shot,
    /// Open the list whose name starts with `.0` (its note follows on the
    /// next line) and pick `.1` in it.
    Pick(&'static str, &'static str),
}
use Act::*;

/// What Search boxes is called on screen: its name and note.
const SEARCH_BOXES: &str = "Search boxes\nShows only boxes whose name, C# words, note or group has every word you type, as the Library's search does. Try float, += or timer. Esc empties it.";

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

/// The newest box titled `title` on the open rules, and its place on the
/// canvas and size.
fn box_at(a: &EditorApp, title: &str) -> Option<(tf_graph::NodeId, [f32; 2], [f32; 2])> {
    let b = a.logic.current()?;
    b.graph
        .nodes()
        .iter()
        .rev()
        .find(|n| n.kind.op.word().title == title)
        .map(|n| (n.id, n.pos, crate::graph_view::node_size(&n.kind)))
}

/// Which of the box's dots has this name: its right (output) dots, or its
/// left (input) ones.
fn dot_named(a: &EditorApp, id: tf_graph::NodeId, output: bool, name: &str) -> Option<usize> {
    let n = a.logic.current()?.graph.node(id)?;
    (0..32).find(|&i| {
        let p = if output {
            n.kind.output(i)
        } else {
            n.kind.input(i)
        };
        p.is_some_and(|p| p.name == name)
    })
}

/// Drag from one box's dot to another's with real mouse events. Says what
/// went wrong when a box or dot isn't there, is off the canvas, or the drag
/// made no link. Gives the two dots' places, to ring in a step picture.
fn drag_link(
    h: &mut Harness<EditorApp>,
    from: &str,
    out: &str,
    to: &str,
    inp: &str,
) -> Result<(egui::Pos2, egui::Pos2), String> {
    let (f, fpos, _) = box_at(&h.app, from).ok_or(format!("no {from} box"))?;
    let (t, tpos, _) = box_at(&h.app, to).ok_or(format!("no {to} box"))?;
    let fp =
        dot_named(&h.app, f, true, out).ok_or(format!("{from} has no {out} dot on its right"))?;
    let tp =
        dot_named(&h.app, t, false, inp).ok_or(format!("{to} has no {inp} dot on its left"))?;
    let view = &h.app.logic.view;
    let (a, z) = (
        view.pin_screen(fpos, true, fp),
        view.pin_screen(tpos, false, tp),
    );
    let canvas = view.canvas_rect();
    for (p, what) in [
        (a, format!("{out} on {from}")),
        (z, format!("{inp} on {to}")),
    ] {
        if !canvas.contains(p) {
            return Err(format!(
                "{what} is off the canvas, so a person can't drag it (dot at {p:?}, canvas {canvas:?})"
            ));
        }
    }
    h.mouse_drag(a, z);
    let linked = h.app.logic.current().is_some_and(|b| {
        b.graph
            .links()
            .iter()
            .any(|l| l.from.node == f && l.from.pin == fp && l.to.node == t && l.to.pin == tp)
    });
    if linked {
        Ok((a, z))
    } else {
        let made: Vec<String> = h.app.logic.current().map_or_else(Vec::new, |b| {
            b.graph
                .links()
                .iter()
                .filter(|l| l.from.node == f || l.to.node == t)
                .map(|l| {
                    format!(
                        "{:?}:{} -> {:?}:{}",
                        l.from.node, l.from.pin, l.to.node, l.to.pin
                    )
                })
                .collect()
        });
        Err(format!(
            "dragging {out} on {from} to {inp} on {to} made no link (wanted {f:?}:{fp} to {t:?}:{tp}, dots at {a:?} and {z:?}; links now {made:?})"
        ))
    }
}

/// Click a box's title on the canvas with the mouse. Gives where it clicked.
fn click_box(h: &mut Harness<EditorApp>, title: &str) -> Result<egui::Rect, String> {
    let (_, pos, size) = box_at(&h.app, title).ok_or(format!("no {title} box"))?;
    let r = h.app.logic.view.screen_rect(pos, size);
    let at = r.center_top() + egui::vec2(0.0, 10.0 * h.app.logic.view.zoom());
    if !h.app.logic.view.canvas_rect().contains(at) {
        return Err(format!("{title} is off the canvas"));
    }
    h.mouse_click(at, egui::PointerButton::Primary);
    Ok(r)
}

/// Notice the player: enters -> If <- Is the player.
fn link_player(a: &mut EditorApp) {
    wire(a, "When something enters", 0, "If", 0);
    wire(a, "When something enters", 1, "Is the player", 0);
    wire(a, "Is the player", 0, "If", 1);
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
        // As picking it in the list does.
        a.logic.search.clear();
    } else {
        a.add_behaviour(&scene);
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
        Some(m) => {
            f(m);
            // As the Inspector and a drag with Move do: the shapes play
            // uses are made again.
            a.models.touch();
        }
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

// ---- Phone mini games ------------------------------------------------------

/// How the rules list's picker is called on screen.
const RULES_ON: &str = r#"click ComboBox "Rules on a Library object run on every copy of it. Rules on the whole scene run once.""#;

/// Where each game is built in the path's one scene, as a person flies to
/// an empty patch first: games sit 20 m apart along -z.
fn patch(game: usize) -> tf_core::glam::Vec3 {
    tf_core::glam::Vec3::new(0.0, 0.0, -20.0 * game as f32)
}

fn model<'a>(a: &'a EditorApp, name: &str) -> Option<&'a tf_model::Model> {
    a.models.doc.list.models.iter().find(|m| m.name == name)
}

/// Drag the picked model with Move's arrows to `x` and `z` metres from the
/// Marble, as a person does in the 3D view.
fn beside_marble(a: &mut EditorApp, name: &str, x: f32, z: f32) {
    beside(a, name, "Marble", x, z);
}

/// Drag the picked model with Move's arrows to `x` and `z` metres from the
/// model called `other`, as a person does in the 3D view.
fn beside(a: &mut EditorApp, name: &str, other: &str, x: f32, z: f32) {
    let Some(at) = model(a, other).map(|m| m.transform.translation) else {
        eprintln!("  (no {other} to move {name} beside)");
        return;
    };
    the_model(a, |m| {
        m.transform.translation.x = at.x + x;
        m.transform.translation.z = at.z + z;
    });
    a.flush_model_edits();
}

const MODE_TERRAIN: Act = P(r#"click Button "Terrain""#);
// The Apply button over the 3D view, or Enter where there is none.
const APPLY: Act = Any(&[r#"click Button "Apply""#, "key enter"]);
/// The What it says box of a picked text in Menus and HUD, by its note.
const SAYS_BOX: &str = "Type {Score} to show the variable Score while playing. {{ shows a brace.";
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
                P(r#"click Button "Paint and Scatter""#),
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
            &[P(r#"click Button "Sky and Weather""#)],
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
                P(r#"click Button "Paint and Scatter""#),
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
            &[
                P(r#"click Button "Paint and Scatter""#),
                P(r#"click Button "Biomes""#),
            ],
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
                P(r#"click Button "Paint and Scatter""#),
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
            &[P(r#"click Button "Characters and Rigging""#)],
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
                P(r#"click Button "Characters and Rigging""#),
                P(r#"click Button "Ready-to-walk person""#),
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
        guide: &COIN_NOTICE,
        practice: true,
        steps: &[
            &[
                Shot,
                P(r#"click Button "Logic""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Coin""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                P(r#"click Button "When something enters""#),
            ],
            &[Shot, Search("if"), Shot, P(r#"click Button "If""#)],
            &[
                Shot,
                Search("is the player"),
                Shot,
                P(r#"click Button "Is the player""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("When something enters", "Then", "If", "Go"),
            ],
            &[
                Shot,
                Link("When something enters", "Other", "Is the player", "Thing"),
                Shot,
                Link("Is the player", "Yes or no", "If", "Is it so"),
            ],
        ],
    },
    Run {
        guide: &COIN_GOES,
        practice: true,
        steps: &[
            &[
                Shot,
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Coin (1)""#,
                    r#"click Button "Model: Coin""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("play a sound"),
                Shot,
                P(r#"click Button "Play a sound""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("If", "Yes", "Play a sound", "Go"),
            ],
            &[Shot, PickBox("Play a sound"), Shot, Pick("Sound", "Coin")],
            &[
                Shot,
                Search("send message"),
                Shot,
                P(r#"click Button "Send message""#),
            ],
            &[
                Shot,
                Search("destroy"),
                Shot,
                P(r#"click Button "Destroy""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("Play a sound", "Then", "Send message", "Go"),
                Shot,
                Link("Send message", "Then", "Destroy", "Go"),
            ],
            &[
                Shot,
                PickBox("Send message"),
                Shot,
                Pick("Message", "New message..."),
                Shot,
                TypeIn("Message name", "Coin"),
            ],
        ],
    },
    Run {
        guide: &COIN_COUNT,
        practice: true,
        steps: &[
            &[
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "The whole scene""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                P(r#"click Button "When a message arrives""#),
            ],
            &[
                Shot,
                PickBox("When a message arrives"),
                Shot,
                Pick("Message", "Coin"),
            ],
            &[
                Shot,
                Search("change variable"),
                Shot,
                P(r#"click Button "Change variable""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("When a message arrives", "Then", "Change variable", "Go"),
            ],
            &[Shot, PLAY],
        ],
    },
    Run {
        guide: &PHONE_READY,
        practice: false,
        steps: &[
            &[
                P(r#"click Button "File""#),
                Shot,
                P(r#"click Button "New scene  (Ctrl+N)""#),
            ],
            &[Shot, MODE_TERRAIN, Shot, P(r#"click Button "Look around""#)],
            &[
                Shot,
                P(r#"click Button "New flat terrain""#),
                Shot,
                Any(&[r#"click Button "Apply""#, r#"click Button "Apply (Enter)""#]),
            ],
            &[
                P(
                    r#"click ComboBox "How you play: First-person walks on the ground at a person's height; Third-person walks as the scene's character with the camera behind it; Free camera flies through everything.""#,
                ),
                Shot,
                P(r#"click Button "Free camera""#),
            ],
            &[
                Shot,
                P(r#"click Button "Logic""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "The player (2)""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Delete""#),
                P(r#"click Button "Delete""#),
            ],
            &[
                P(r#"click Button "Window""#),
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                P(r#"click Button "Add a pretend phone""#),
                Shot,
                P(r#"click Button "Inspector""#),
            ],
        ],
    },
    Run {
        guide: &PHONE_MARBLE,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Ball (rings)""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Marble""#),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Physics""#),
                Shot,
                P(r#"click Button "Pushed by physics""#),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Marble""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                P(r#"click Button "Every step""#),
            ],
            &[
                Shot,
                Search("add force"),
                Shot,
                P(r#"click Button "Add force""#),
            ],
            &[
                Shot,
                Search("phone tilt"),
                Shot,
                P(r#"click Button "Phone tilt""#),
            ],
            &[
                Shot,
                Link("Every step", "Then", "Add force", "Go"),
                Shot,
                Link("Phone tilt", "Move", "Add force", "Force"),
            ],
            &[
                Shot,
                PickBox("Add force"),
                Shot,
                Pick("Mode", "VelocityChange"),
            ],
        ],
    },
    Run {
        guide: &PHONE_MARBLE_GOAL,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Cylinder""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Goal""#),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Place, turn and size""#),
                Shot,
                P(r#"set SpinButton "Size x" 2"#),
                Shot,
                P(r#"set SpinButton "Size z" 2"#),
            ],
            &[
                P(r#"click Button "Move""#),
                Do(|a| beside_marble(a, "Goal", 5.0, 0.0)),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Physics""#),
                Shot,
                P(r#"click CheckBox "Trigger zone""#),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Goal""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                P(r#"click Button "Boxes""#),
                Shot,
                P(r#"click Button "When something enters""#),
                Shot,
                Search("show text"),
                Shot,
                P(r#"click Button "Show text""#),
            ],
            &[
                Shot,
                Link("When something enters", "Then", "Show text", "Go"),
            ],
            &[
                Shot,
                PickBox("Show text"),
                Shot,
                P(r#"type TextInput "Text" "You win!""#),
            ],
        ],
    },
    Run {
        guide: &PHONE_MARBLE_WALL,
        practice: true,
        steps: &[
            &[
                Shot,
                PLAY,
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                Slide("Leans the pretend phone right", 30.0),
                P("wait 30"),
                P(r#"click Button "Stop""#),
                NEXT,
            ],
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Cube""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Wall""#),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Place, turn and size""#),
                Shot,
                P(r#"set SpinButton "Size x" 4"#),
                Shot,
                P(r#"set SpinButton "Size z" 0.3"#),
            ],
            &[
                P(r#"click Button "Move""#),
                Do(|a| beside_marble(a, "Wall", 2.5, -2.5)),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Goal (1)""#,
                    r#"click Button "Model: Goal""#,
                ]),
                P("key escape"),
            ],
            &[
                P(r#"click Button "Boxes""#),
                Shot,
                Search("buzz phone"),
                Shot,
                P(r#"click Button "Buzz phone""#),
            ],
            &[Shot, Link("Show text", "Then", "Buzz phone", "Go")],
            &[
                Shot,
                PLAY,
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                Slide("Leans the pretend phone right", 30.0),
            ],
        ],
    },
    Run {
        guide: &PHONE_SAFE,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Cube""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Needle""#),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Place, turn and size""#),
                Shot,
                P(r#"set SpinButton "Size x" 3"#),
                Shot,
                P(r#"set SpinButton "Size y" 0.2"#),
            ],
            &[
                P(r#"click Button "Move""#),
                Do(|a| {
                    the_model(a, |m| m.transform.translation += patch(1));
                    a.flush_model_edits();
                }),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Needle""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                P(r#"click Button "Every step""#),
            ],
            &[
                Shot,
                Search("set rotation"),
                Shot,
                P(r#"click Button "Set rotation""#),
            ],
            &[
                Shot,
                Search("rotation from angles"),
                Shot,
                P(r#"click Button "Rotation from angles""#),
            ],
            &[
                Shot,
                Link("Every step", "Then", "Set rotation", "Go"),
                Shot,
                Link("Rotation from angles", "Rotation", "Set rotation", "To"),
            ],
        ],
    },
    Run {
        guide: &PHONE_SAFE_TWIST,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Needle (1)""#,
                    r#"click Button "Model: Needle""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("phone twist"),
                Shot,
                P(r#"click Button "Phone twist""#),
            ],
            &[Shot, Search("times"), Shot, P(r#"click Button "Times""#)],
            &[
                Shot,
                Link("Phone twist", "Twist", "Times", "A"),
                Shot,
                Link("Times", "Result", "Rotation from angles", "Y"),
            ],
            &[Shot, PickBox("Times"), Shot, P(r#"set SpinButton "B" -90"#)],
            &[
                Shot,
                PLAY,
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                Slide("Leans the pretend phone right", 30.0),
                P("wait 20"),
            ],
        ],
    },
    Run {
        guide: &PHONE_SAFE_DOOR,
        practice: true,
        steps: &[
            &[
                Any(&[r#"click Button "Stop""#, "wait 1"]),
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Cube""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Door""#),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Place, turn and size""#),
                Shot,
                P(r#"set SpinButton "Size x" 2"#),
                Shot,
                P(r#"set SpinButton "Size y" 3"#),
            ],
            &[
                P(r#"click Button "Move""#),
                Do(|a| beside(a, "Door", "Needle", 3.0, 0.0)),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Door""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("phone button"),
                Shot,
                P(r#"click Button "When a phone button is pressed""#),
            ],
            &[Shot, Search("if"), Shot, P(r#"click Button "If""#)],
            &[Shot, Search("hide"), Shot, P(r#"click Button "Hide""#)],
            &[
                Shot,
                Search("buzz phone"),
                Shot,
                P(r#"click Button "Buzz phone""#),
            ],
        ],
    },
    Run {
        guide: &PHONE_SAFE_OPEN,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Door (1)""#,
                    r#"click Button "Model: Door""#,
                ]),
                P("key escape"),
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
            ],
            &[
                Shot,
                Link("When a phone button is pressed", "Then", "If", "Go"),
                Shot,
                Link("If", "Yes", "Hide", "Go"),
                Shot,
                Link("If", "No", "Buzz phone", "Go"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("phone twist"),
                Shot,
                P(r#"click Button "Phone twist""#),
            ],
            &[
                Shot,
                Search("take away"),
                Shot,
                P(r#"click Button "Take away""#),
            ],
            &[Shot, Search("abs"), Shot, P(r#"click Button "Abs""#)],
            &[
                Shot,
                Search("is less than"),
                Shot,
                P(r#"click Button "Is less than""#),
            ],
            &[
                Shot,
                Link("Phone twist", "Twist", "Take away", "A"),
                Shot,
                Link("Take away", "Left", "Abs", "A"),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("Abs", "Result", "Is less than", "A"),
                Shot,
                Link("Is less than", "Result", "If", "Is it so"),
            ],
        ],
    },
    Run {
        guide: &PHONE_SAFE_SPOT,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Door (1)""#,
                    r#"click Button "Model: Door""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                PickBox("Take away"),
                Shot,
                P(r#"set SpinButton "B" 0.5"#),
            ],
            &[
                Shot,
                PickBox("Is less than"),
                Shot,
                P(r#"set SpinButton "B" 0.15"#),
            ],
            &[
                Shot,
                PLAY,
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                Slide("Leans the pretend phone right", 15.0),
                P("wait 20"),
            ],
            &[
                Shot,
                P(r#"click Button "Hold A""#),
                P("wait 10"),
                // Let go of A again, once the step has seen it held.
                Any(&[r#"click Button "Hold A""#, "wait 1"]),
            ],
        ],
    },
    Run {
        guide: &PHONE_BELL,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Ball (rings)""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Puck""#),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Physics""#),
                Shot,
                P(r#"click Button "Pushed by physics""#),
            ],
            &[
                P(r#"click Button "Move""#),
                Do(|a| {
                    the_model(a, |m| m.transform.translation += patch(2));
                    a.flush_model_edits();
                }),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Puck""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("swung"),
                Shot,
                P(r#"click Button "When a phone is swung""#),
            ],
            &[
                Shot,
                Search("add force"),
                Shot,
                P(r#"click Button "Add force""#),
            ],
            &[
                Shot,
                Link("When a phone is swung", "Then", "Add force", "Go"),
            ],
            &[
                Shot,
                PickBox("Add force"),
                Shot,
                Pick("Mode", "VelocityChange"),
            ],
        ],
    },
    Run {
        guide: &PHONE_BELL_STRENGTH,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Puck (1)""#,
                    r#"click Button "Model: Puck""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("times"),
                Shot,
                P(r#"click Button "Times""#),
            ],
            &[
                Shot,
                Search("position"),
                Shot,
                P(r#"click Button "Position""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("When a phone is swung", "Strength", "Times", "A"),
                Shot,
                Link("Times", "Result", "Position", "Y"),
            ],
            &[Shot, Link("Position", "Position", "Add force", "Force")],
            &[Shot, PickBox("Times"), Shot, P(r#"set SpinButton "B" 20"#)],
            &[
                Shot,
                PLAY,
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                P(r#"click Button "Swing""#),
                P("wait 20"),
            ],
        ],
    },
    Run {
        guide: &PHONE_BELL_RING,
        practice: true,
        steps: &[
            &[
                Any(&[r#"click Button "Stop""#, "wait 1"]),
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Cylinder""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Bell""#),
            ],
            &[
                P(r#"click Button "Move""#),
                Do(|a| {
                    let at = model(a, "Puck").map(|m| m.transform.translation);
                    if let Some(at) = at {
                        the_model(a, |m| {
                            m.transform.translation = at + tf_core::glam::Vec3::Y * 6.0
                        });
                        a.flush_model_edits();
                    }
                }),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Physics""#),
                Shot,
                P(r#"click CheckBox "Trigger zone""#),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Bell""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                P(r#"click Button "Boxes""#),
                Shot,
                P(r#"click Button "When something enters""#),
                Shot,
                Search("show text"),
                Shot,
                P(r#"click Button "Show text""#),
            ],
            &[
                Shot,
                Link("When something enters", "Then", "Show text", "Go"),
            ],
            &[
                Shot,
                PickBox("Show text"),
                Shot,
                P(r#"type TextInput "Text" "Ding!""#),
            ],
            &[
                Shot,
                PLAY,
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                P(r#"click Button "Swing""#),
                P("wait 20"),
            ],
        ],
    },
    Run {
        guide: &PHONE_AIM,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Cube""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Board""#),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Place, turn and size""#),
                Shot,
                P(r#"set SpinButton "Size x" 10"#),
                Shot,
                P(r#"set SpinButton "Size y" 6"#),
            ],
            &[Shot, P(r#"set SpinButton "Size z" 0.3"#)],
            &[
                P(r#"click Button "Move""#),
                Do(|a| {
                    the_model(a, |m| {
                        m.transform.translation += patch(3) + 2.5 * tf_core::glam::Vec3::Y
                    });
                    a.flush_model_edits();
                }),
                P("key f"),
            ],
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Ball (rings)""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Aim""#),
            ],
            &[
                Shot,
                P(r#"set SpinButton "Size x" 0.4"#),
                Shot,
                P(r#"set SpinButton "Size y" 0.4"#),
                Shot,
                P(r#"set SpinButton "Size z" 0.4"#),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Physics""#),
                Shot,
                P(r#"click Button "Moved by logic""#),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Aim""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
        ],
    },
    Run {
        guide: &PHONE_AIM_BOARD,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Aim (1)""#,
                    r#"click Button "Model: Aim""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                P(r#"click Button "Every step""#),
            ],
            &[
                Shot,
                Search("set position"),
                Shot,
                P(r#"click Button "Set position""#),
            ],
            &[
                Shot,
                Search("find by name"),
                Shot,
                P(r#"click Button "Find by name""#),
            ],
            &[
                Shot,
                Search("position of"),
                Shot,
                P(r#"click Button "Position of""#),
            ],
            &[Shot, Search("add"), Shot, P(r#"click Button "Add""#)],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("Every step", "Then", "Set position", "Go"),
                Shot,
                Link("Find by name", "Thing", "Position of", "Thing"),
            ],
            &[
                Shot,
                Link("Position of", "Position", "Add", "A"),
                Shot,
                Link("Add", "Sum", "Set position", "To"),
            ],
        ],
    },
    Run {
        guide: &PHONE_AIM_ACROSS,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Aim (1)""#,
                    r#"click Button "Model: Aim""#,
                ]),
                P("key escape"),
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
            ],
            &[Shot, PickBox("Find by name"), Shot, Pick("Object", "Board")],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("phone pointer"),
                Shot,
                P(r#"click Button "Phone pointer""#),
            ],
            &[Shot, Search("lerp"), Shot, P(r#"click Button "Lerp""#)],
            &[
                Shot,
                Search("position"),
                Shot,
                P(r#"click Button "Position""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("Phone pointer", "X", "Lerp", "T"),
                Shot,
                Link("Lerp", "Result", "Position", "X"),
            ],
            &[Shot, Link("Position", "Position", "Add", "B")],
            &[
                Shot,
                PickBox("Lerp"),
                Shot,
                P(r#"set SpinButton "A" -4"#),
                Shot,
                P(r#"set SpinButton "B" 4"#),
            ],
        ],
    },
    Run {
        guide: &PHONE_AIM_UP,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "Model: Aim (1)""#,
                    r#"click Button "Model: Aim""#,
                ]),
                P("key escape"),
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("lerp"),
                Shot,
                P(r#"click Button "Lerp""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("Phone pointer", "Y", "Lerp", "T"),
                Shot,
                Link("Lerp", "Result", "Position", "Y"),
            ],
            &[
                Shot,
                PickBox("Lerp"),
                Shot,
                P(r#"set SpinButton "A" 0"#),
                Shot,
                P(r#"set SpinButton "B" 5.5"#),
            ],
            &[
                Shot,
                PickBox("Position"),
                Shot,
                P(r#"set SpinButton "Z" 0.4"#),
            ],
            &[
                Shot,
                PLAY,
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                Slide("Turns the pretend phone right", 20.0),
                P("wait 20"),
            ],
        ],
    },
    Run {
        guide: &PHONE_TARGETS,
        practice: true,
        steps: &[
            &[
                Any(&[r#"click Button "Stop""#, "wait 1"]),
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Ball (rings)""#),
                P(r#"click ComboBox """#),
                Shot,
                P(r#"click Button "Add""#),
                Shot,
                P(r#"type TextInput "Name" "Target""#),
            ],
            &[
                P(r#"click Button "Move""#),
                Do(|a| {
                    let board = model(a, "Board").map(|m| m.transform.translation);
                    if let Some(b) = board {
                        the_model(a, |m| {
                            m.transform.translation =
                                tf_core::glam::Vec3::new(b.x + 2.5, 1.5, b.z + 0.4)
                        });
                        a.flush_model_edits();
                    }
                }),
            ],
            &[
                Shot,
                P(r#"click DisclosureTriangle "Physics""#),
                Shot,
                P(r#"click CheckBox "Trigger zone""#),
            ],
            &[
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                P(r#"click Button "Model: Target""#),
                P("key escape"),
                Shot,
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                P(r#"click Button "Boxes""#),
                Shot,
                P(r#"click Button "When something enters""#),
                Shot,
                Search("buzz phone"),
                Shot,
                P(r#"click Button "Buzz phone""#),
            ],
            &[
                Shot,
                Search("destroy"),
                Shot,
                P(r#"click Button "Destroy""#),
            ],
            &[
                Shot,
                Link("When something enters", "Then", "Buzz phone", "Go"),
                Shot,
                Link("Buzz phone", "Then", "Destroy", "Go"),
            ],
        ],
    },
    Run {
        guide: &PHONE_TARGETS_MORE,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Move""#),
                Shot,
                P(r#"click Button "Target""#),
                Shot,
                P(r#"click Button "Duplicate""#),
            ],
            &[Do(|a| {
                the_model(a, |m| m.transform.translation.x -= 2.5);
                a.flush_model_edits();
            })],
            &[
                P(r#"click Button "Duplicate""#),
                Do(|a| {
                    the_model(a, |m| m.transform.translation.x -= 2.5);
                    a.flush_model_edits();
                }),
            ],
            &[
                Shot,
                PLAY,
                Shot,
                P(r#"click Button "Phones""#),
                Shot,
                Slide("Turns the pretend phone right", 20.0),
                P("wait 20"),
            ],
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
            &[Shot, P(r#"click Button "Menus and HUD""#)],
            &[
                Shot,
                P(r#"click Button "Add a ready-made screen""#),
                Shot,
                P(r#"click Button "Main menu""#),
            ],
            &[
                Shot,
                P(r#"click Button "Add a ready-made screen""#),
                Shot,
                P(r#"click Button "HUD""#),
            ],
            &[
                Shot,
                Any(&[
                    r#"click Button "Main menu  · at start  · pauses""#,
                    r#"click Button "Main menu""#,
                ]),
                Shot,
                P(r#"click Button "Text: Title""#),
            ],
            &[Shot, Says("Coin hunt")],
            &[
                Shot,
                Any(&[r#"click Button "HUD  · at start""#, r#"click Button "HUD""#]),
                Shot,
                P(r#"click Button "Text: Score""#),
            ],
            &[Shot, Says("Coins: {Score}")],
        ],
    },
    Run {
        guide: &GAME_UI_START,
        practice: true,
        steps: &[
            &[
                Shot,
                Pick(
                    "Shows the screen as it looks on this kind of screen. Changes nothing in the game.",
                    "Phone on its side (2340 × 1080)",
                ),
                NEXT,
            ],
            &[
                Shot,
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "The whole scene (1)""#,
                    r#"click Button "The whole scene""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("button is pressed"),
                Shot,
                P(r#"click Button "When a button is pressed""#),
            ],
            &[
                Shot,
                PickBox("When a button is pressed"),
                Shot,
                Pick("Button", "Play (on Main menu)"),
            ],
            &[
                Shot,
                Search("set variable"),
                Shot,
                P(r#"click Button "Set variable""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("When a button is pressed", "Then", "Set variable", "Go"),
            ],
            &[
                Shot,
                PickBox("Set variable"),
                Shot,
                P(r#"set SpinButton "To" 0"#),
            ],
            &[Shot, PLAY],
        ],
    },
    Run {
        guide: &WIN_SCREENS,
        practice: true,
        steps: &[
            &[Shot, P(r#"click Button "Menus and HUD""#)],
            &[
                Shot,
                P(r#"click Button "Add a ready-made screen""#),
                Shot,
                P(r#"click Button "Message""#),
            ],
            &[
                Shot,
                TypeIn(
                    "The screen's name. Show screen boxes and buttons find it by this name.",
                    "You win",
                ),
            ],
            &[
                Shot,
                P(r#"click Button "Add a ready-made screen""#),
                Shot,
                P(r#"click Button "Message""#),
            ],
            &[
                Shot,
                TypeIn(
                    "The screen's name. Show screen boxes and buttons find it by this name.",
                    "Time's up",
                ),
            ],
            &[
                Shot,
                P(r#"click Button "Text: Title""#),
                Shot,
                Says("Time's up"),
            ],
        ],
    },
    Run {
        guide: &WIN_AT_FIVE,
        practice: true,
        steps: &[
            &[
                Shot,
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "The whole scene (1)""#,
                    r#"click Button "The whole scene""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("if"),
                Shot,
                P(r#"click Button "If""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("Change variable", "Then", "If", "Go"),
            ],
            &[
                Shot,
                Search("variable"),
                Shot,
                P(r#"click Button "Variable""#),
            ],
            &[
                Shot,
                Search("is at least"),
                Shot,
                P(r#"click Button "Is at least""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("Variable", "Value", "Is at least", "A"),
                Shot,
                Link("Is at least", "Result", "If", "Is it so"),
            ],
            &[
                Shot,
                PickBox("Is at least"),
                Shot,
                P(r#"set SpinButton "B" 5"#),
            ],
        ],
    },
    Run {
        guide: &WIN_SHOWN,
        practice: true,
        steps: &[
            &[
                Shot,
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "The whole scene (1)""#,
                    r#"click Button "The whole scene""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("show screen"),
                Shot,
                P(r#"click Button "Show screen""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("If", "Yes", "Show screen", "Go"),
            ],
            &[
                Shot,
                PickBox("Show screen"),
                Shot,
                Pick("Screen", "You win"),
            ],
            &[
                Shot,
                Search("start timer"),
                Shot,
                P(r#"click Button "Start timer""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("Set variable", "Then", "Start timer", "Go"),
            ],
            &[
                Shot,
                PickBox("Start timer"),
                Shot,
                P(r#"set SpinButton "Seconds" 60"#),
            ],
        ],
    },
    Run {
        guide: &WIN_LOSE,
        practice: true,
        steps: &[
            &[
                Shot,
                P(r#"click Button "Logic""#),
                Shot,
                P(r#"click Button "Logic list""#),
                P(RULES_ON),
                Shot,
                Any(&[
                    r#"click Button "The whole scene (1)""#,
                    r#"click Button "The whole scene""#,
                ]),
                P("key escape"),
            ],
            &[
                Shot,
                P(r#"click Button "Boxes""#),
                Shot,
                Search("timer ends"),
                Shot,
                P(r#"click Button "When a timer ends""#),
            ],
            &[
                Shot,
                Search("show screen"),
                Shot,
                P(r#"click Button "Show screen""#),
            ],
            &[
                Shot,
                P(r#"click Button "Tidy up""#),
                P("wait 3"),
                Shot,
                Link("When a timer ends", "Then", "Show screen", "Go"),
            ],
            &[
                Shot,
                PickBox("Show screen"),
                Shot,
                Pick("Screen", "Time's up"),
            ],
            &[Shot, PLAY],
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
            &[P(r#"click Button "Sky and Weather""#)],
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
        guide: &AI_AGENT,
        practice: false,
        steps: &[
            &[P(r#"click Button "Settings""#)],
            &[P(r#"click CheckBox "Let AI agents work in this window""#)],
            // The AI app is outside Terra Forge.
            &[CantRunHere],
            // What an AI app does through the connector.
            &[Do(|a| {
                let tools = crate::mcp::tools();
                let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"add_object","arguments":{"what":"cube"}}}"#;
                crate::mcp::answer(a, &tools, call);
            })],
            &[P(r#"click Button "Undo""#)],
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
            &[
                P(r#"click Button "Sky and Weather""#),
                P(r#"click Button "Storm""#),
            ],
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
            &[NEXT],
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
        guide: &LOOK_INSIDE,
        practice: true,
        steps: &[
            &[PLAY],
            &[P("key escape")],
            &[
                P(r#"click Button "Logic""#),
                P(
                    r#"click ComboBox "Rules on a Library object run on every copy of it. Rules on the whole scene run once.""#,
                ),
                P(r#"click Button "Model: Coin (1)""#),
                P("key escape"),
            ],
            &[
                P(
                    r#"click ComboBox "Rules on a Library object run on every copy of it. Rules on the whole scene run once.""#,
                ),
                P(r#"click Button "The whole scene (1)""#),
                P("key escape"),
            ],
            &[P(r#"click Button "Menus and HUD""#)],
            &[PLAY],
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
            &[NEXT],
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
                P(r#"click Button "Menus and HUD""#),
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
/// What a thing in a step's picture is called on screen, to match it with
/// a run-through act; None for one with no control (keys, the 3D view).
fn want_of(d: &super::pictures::Do) -> Option<String> {
    use super::pictures::Do as D;
    Some(match d {
        D::Press(x) | D::Tool(x) | D::Tick(x) | D::Open(x) | D::Slider(x) => (*x).into(),
        D::Menu(_, x) | D::Choose(_, x) => (*x).into(),
        D::Type(field, _) => (*field).into(),
        D::Wire(a, b, c, d) => format!("{a}|{b}|{c}|{d}"),
        _ => return None,
    })
}

/// The control an act works on, in the words want_of uses.
fn act_names(act: &Act) -> Option<String> {
    let label = |line: &str| match line.parse::<Press>().ok()? {
        Press::Click(w) | Press::Type(w, _) | Press::Set(w, _) => Some(w.label),
        _ => None,
    };
    match act {
        P(line) => label(line),
        Any(lines) => lines.first().and_then(|l| label(l)),
        Pick(_, item) => Some((*item).into()),
        PickBox(title) => Some((*title).into()),
        Search(_) => Some(SEARCH_BOXES.into()),
        TypeIn(name, _) => Some((*name).into()),
        Says(_) => Some("What it says".into()),
        Slide(words, _) => Some((*words).into()),
        Link(a, b, c, d) => Some(format!("{a}|{b}|{c}|{d}")),
        _ => None,
    }
}

/// A control's name on screen is the picture's words, perhaps with a key or
/// a count after them ("New scene  (Ctrl+N)", "The player (2)").
fn names_match(name: &str, want: &str) -> bool {
    let first = name.lines().next().unwrap_or("").trim().to_lowercase();
    let want = &want.to_lowercase();
    first == *want
        || first
            .strip_prefix(want.as_str())
            .is_some_and(|rest| rest.starts_with(' ') || rest.starts_with(':'))
        || (want.contains("Search") && name == SEARCH_BOXES)
}

fn run_one(run: &Run, dir: &Path) -> Vec<String> {
    CAPTURE.store(
        std::env::var_os("TF_STEP_PICTURES").is_some_and(|v| v == "1"),
        Ordering::Relaxed,
    );
    let problems = run_one_inner(run, dir);
    CAPTURE.store(false, Ordering::Relaxed);
    problems
}

fn run_one_inner(run: &Run, dir: &Path) -> Vec<String> {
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
        // The Show me where pass: start each step from somewhere else and let
        // the step's place bring you to it, so a place that misses the tool
        // or mode a step needs fails here.
        // A step in the same place as the one before starts where that one ended.
        let moved = i == 0 || def.steps[i - 1].place != step.place;
        let from_place = FROM_PLACE.load(Ordering::Relaxed) && step.place.is_some() && moved;
        if from_place {
            h.app.set_mode(Mode::Scene);
            h.app.tool = Tool::Look;
            h.step(&Press::Wait(1));
            h.app.show_me_where();
            h.step(&Press::Wait(2));
        }
        let mut gpu = false;
        let mut menu: Option<Press> = None;
        let capture = CAPTURE.load(Ordering::Relaxed) && !FROM_PLACE.load(Ordering::Relaxed);
        let mut shots: Vec<image::RgbImage> = Vec::new();
        let mut places: Vec<egui::Rect> = Vec::new();
        let mut before: Option<Vec<egui::epaint::ClippedShape>> = None;
        // A step with no Shot acts is pictured by matching: each thing its
        // picture lists is shot at the first act after the last one that
        // names the same control. If any can't be matched, the step keeps
        // its drawn picture.
        let wanted: Option<Vec<String>> = (capture && !acts.iter().any(|a| matches!(a, Shot)))
            .then(|| {
                super::pictures::picture_for(def, i, step)
                    .1
                    .iter()
                    .map(want_of)
                    .collect::<Option<Vec<_>>>()
            })
            .flatten();
        let mut next_want = 0;
        let mut shoot = false;
        for act in *acts {
            // Shot pictures the act after it, numbered in order.
            let mut take = std::mem::take(&mut shoot) && capture;
            if let Some(w) = &wanted
                && let Some(want) = w.get(next_want)
                && act_names(act).is_some_and(|name| names_match(&name, want))
            {
                take = true;
                next_want += 1;
            }
            if take && before.is_none() {
                before = Some(h.frame_drawing());
            }
            let n = shots.len() + 1;
            match act {
                Shot => shoot = true,
                P(line) if from_place && goes_to_a_place(line) => {}
                P(line) => {
                    let press: Press = line.parse().unwrap();
                    if take
                        && let Press::Click(w) | Press::Type(w, _) | Press::Set(w, _) = &press
                        && let Some(r) = h.rect_of(w)
                    {
                        {
                            let (img, at) = shot(h, n, Mark::Rect(r));
                            shots.push(img);
                            places.push(at);
                        }
                    }
                    let mut done = h.step(&press);
                    // The guide says "open" a section or menu, which may
                    // already be open (so the press closed it), or a menu
                    // may need a second press right after another menu's
                    // item: press it once more and try again.
                    if !done && let Some(m) = &menu {
                        h.step(m);
                        done = h.step(&press);
                    }
                    let top_menu = ["File", "Edit", "View", "Window", "Layout", "Help"]
                        .iter()
                        .any(|m| *line == format!("click Button \"{m}\""));
                    let opens = line.starts_with("click DisclosureTriangle") || top_menu;
                    // A mouse click on a menu's item closes the menu; a
                    // click by name doesn't, so close it as the mouse would
                    // (it would cover the next step's pictures).
                    let from_top_menu = menu
                        .as_ref()
                        .is_some_and(|m| matches!(m, Press::Click(w) if w.role == "Button"));
                    if done && from_top_menu && !opens {
                        h.step(&"key escape".parse().unwrap());
                    }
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
                        if take
                            && let Press::Click(w) = &press
                            && let Some(r) = h.rect_of(w)
                        {
                            {
                                let (img, at) = shot(h, n, Mark::Rect(r));
                                shots.push(img);
                                places.push(at);
                            }
                        }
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
                Link(from, out, to, inp) => match drag_link(h, from, out, to, inp) {
                    // Pictured after the drag, so it shows the new link too.
                    Ok((a, z)) => {
                        if take {
                            {
                                let (img, at) = shot(h, n, Mark::Link(a, z));
                                shots.push(img);
                                places.push(at);
                            }
                        }
                    }
                    Err(e) => {
                        problems.push(format!(
                            "{} / step {} \"{}\": {e}",
                            def.title,
                            i + 1,
                            step.name
                        ));
                        break;
                    }
                },
                Says(text) => {
                    let boxed = |h: &Harness<EditorApp>| {
                        h.seen()
                            .iter()
                            .find(|x| {
                                x.widget.role.ends_with("TextInput")
                                    && x.widget.label.lines().next() == Some(SAYS_BOX)
                            })
                            .map(|x| (x.widget.clone(), x.rect))
                    };
                    let mut n = n;
                    if boxed(h).is_none() {
                        let open: Press =
                            r#"click DisclosureTriangle "What it says""#.parse().unwrap();
                        if take
                            && let Press::Click(w) = &open
                            && let Some(r) = h.rect_of(w)
                        {
                            let (img, at) = shot(h, n, Mark::Rect(r));
                            shots.push(img);
                            places.push(at);
                            n += 1;
                        }
                        h.step(&open);
                    }
                    let w = boxed(h);
                    if take && let Some((_, Some(r))) = &w {
                        let (img, at) = shot(h, n, Mark::Rect(*r));
                        shots.push(img);
                        places.push(at);
                    }
                    if !w.is_some_and(|(w, _)| h.type_keys(&w, text, false)) {
                        problems.push(format!(
                            "{} / step {} \"{}\": no What it says box. On screen: {}",
                            def.title,
                            i + 1,
                            step.name,
                            on_screen(h)
                        ));
                        break;
                    }
                }
                TypeIn(name, text) => {
                    let w = h
                        .seen()
                        .iter()
                        .find(|x| {
                            x.widget.role.ends_with("TextInput")
                                && x.widget.label.lines().next() == Some(*name)
                        })
                        .map(|x| (x.widget.clone(), x.rect));
                    if take && let Some((_, Some(r))) = &w {
                        let (img, at) = shot(h, n, Mark::Rect(*r));
                        shots.push(img);
                        places.push(at);
                    }
                    // Typed key by key, as people type: a box of many lines
                    // takes no Enter.
                    let typed = w.is_some_and(|(w, _)| {
                        let many = w.role == "MultilineTextInput";
                        h.type_keys(&w, text, !many)
                    });
                    if !typed {
                        problems.push(format!(
                            "{} / step {} \"{}\": no {name} box to type in. On screen: {}",
                            def.title,
                            i + 1,
                            step.name,
                            on_screen(h)
                        ));
                        break;
                    }
                }
                Search(text) => {
                    let w = crate::monkey::Widget {
                        role: "TextInput".into(),
                        label: SEARCH_BOXES.into(),
                        nth: 1,
                    };
                    let ok = h.step(&Press::Type(w.clone(), (*text).into()));
                    // Pictured after typing, so it shows the words typed.
                    if take && let Some(r) = h.rect_of(&w) {
                        {
                            let (img, at) = shot(h, n, Mark::Rect(r));
                            shots.push(img);
                            places.push(at);
                        }
                    }
                    if !ok {
                        problems.push(format!(
                            "{} / step {} \"{}\": can't find Search boxes. On screen: {}",
                            def.title,
                            i + 1,
                            step.name,
                            on_screen(h)
                        ));
                        break;
                    }
                }
                Pick(list, item) => {
                    let w = h
                        .seen()
                        .iter()
                        .find(|x| {
                            x.widget.role == "ComboBox"
                                && x.widget.label.lines().next() == Some(*list)
                        })
                        .map(|x| x.widget.clone());
                    let picked = w.is_some_and(|w| {
                        if !h.step(&Press::Click(w)) {
                            return false;
                        }
                        // The list is drawn last, so its line is the last
                        // control of that name (the top bar has a Play too).
                        let nth = h
                            .seen()
                            .iter()
                            .filter(|x| x.widget.role == "Button" && x.widget.label == *item)
                            .count()
                            .max(1);
                        let choice = crate::monkey::Widget {
                            role: "Button".into(),
                            label: (*item).into(),
                            nth,
                        };
                        // Pictured with the list open, the choice ringed.
                        if take && let Some(r) = h.rect_of(&choice) {
                            {
                                let (img, at) = shot(h, n, Mark::Rect(r));
                                shots.push(img);
                                places.push(at);
                            }
                        }
                        let ok = h.step(&Press::Click(choice));
                        // A mouse click on a choice closes the list; a click
                        // by name leaves it open over the next control.
                        h.close_popups();
                        ok
                    });
                    if !picked {
                        problems.push(format!(
                            "{} / step {} \"{}\": can't pick {item} in {list}. On screen: {}",
                            def.title,
                            i + 1,
                            step.name,
                            on_screen(h)
                        ));
                        break;
                    }
                }
                Slide(words, value) => {
                    let w = h
                        .seen()
                        .iter()
                        .find(|x| x.number.is_some() && x.widget.label.contains(*words))
                        .map(|x| (x.widget.clone(), x.rect));
                    if take && let Some((_, Some(r))) = &w {
                        let (img, at) = shot(h, n, Mark::Rect(*r));
                        shots.push(img);
                        places.push(at);
                    }
                    if !w.is_some_and(|(w, _)| h.step(&Press::Set(w, *value))) {
                        problems.push(format!(
                            "{} / step {} \"{}\": no slider with {words}. On screen: {}",
                            def.title,
                            i + 1,
                            step.name,
                            on_screen(h)
                        ));
                        break;
                    }
                }
                PickBox(title) => {
                    if take && let Some(r) = box_on_screen(&h.app, title) {
                        {
                            let (img, at) = shot(h, n, Mark::Rect(r));
                            shots.push(img);
                            places.push(at);
                        }
                    }
                    if let Err(e) = click_box(h, title) {
                        problems.push(format!(
                            "{} / step {} \"{}\": {e}",
                            def.title,
                            i + 1,
                            step.name
                        ));
                        break;
                    }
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
        // A list picked by name stays open, where a mouse click would have
        // closed it; close it so it doesn't cover the next step's pictures.
        if capture {
            h.close_popups();
        }
        let matched = wanted
            .as_ref()
            .is_none_or(|w| next_want == w.len() && shots.len() == w.len());
        if capture && !shots.is_empty() && matched {
            let width = shots.iter().map(|s| s.width()).max().unwrap_or(440);
            shots.insert(
                0,
                overview(h, before.take().unwrap_or_default(), &places, width),
            );
            save_shots(def.id, i, &shots);
        }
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
    let mut problems = Vec::new();
    // Both parts in one scene, the second going on from the first.
    'paths: for path in [&paths::SMALL_GAME, &paths::SMALL_GAME_2] {
        h.app.start_path(path);
        h.step(&Press::Wait(2));
        for def in path.guides {
            let on = h.app.guide.as_ref().map(|g| g.id.clone());
            if on.as_deref() != Some(def.id) {
                problems.push(format!(
                    "{}: expected {} next, but the guide running is {on:?}",
                    path.title, def.title
                ));
                break 'paths;
            }
            let run = RUNS.iter().find(|r| r.guide.id == def.id).unwrap();
            problems.extend(
                run_steps(&mut h, run)
                    .into_iter()
                    .map(|p| format!("{}: {p}", path.title)),
            );
        }
        if h.app.guide.is_some() {
            problems.push(format!("{}: still running {:?}", path.title, h.app.guide));
        }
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

/// Phone mini games, every guide in turn in one scene, from What do you
/// want to make? with no practice scenes; then each game is played with
/// the pretend phone, as a person with no phone would try it.
fn run_phone_games(dir: &Path, path: &'static paths::PathDef) -> Vec<String> {
    let work = dir.join(path.id);
    std::fs::create_dir_all(&work).unwrap();
    let mut h = Harness::<EditorApp>::new(&work);
    h.app.start_path(path);
    h.step(&Press::Wait(2));
    let mut problems = Vec::new();
    for def in path.guides {
        let on = h.app.guide.as_ref().map(|g| g.id.clone());
        if on.as_deref() != Some(def.id) {
            problems.push(format!(
                "Phone mini games: expected {} next, but the guide running is {on:?}",
                def.title
            ));
            return problems;
        }
        let run = RUNS.iter().find(|r| r.guide.id == def.id).unwrap();
        problems.extend(
            run_steps(&mut h, run)
                .into_iter()
                .map(|p| format!("Phone mini games: {p}")),
        );
    }
    if h.app.guide.is_some() {
        problems.push(format!("Phone mini games: still running {:?}", h.app.guide));
    }
    // The last guide may end while playing: press Stop, as a person would
    // before trying each game.
    h.step(&Press::Click(crate::monkey::Widget {
        role: "Button".into(),
        label: "Stop".into(),
        nth: 1,
    }));
    h.step(&Press::Wait(5));
    let played = play_phone_games(&mut h.app);
    if !played.is_empty() {
        for (key, list) in &h.app.logic.behaviours {
            for b in list {
                eprintln!("  ({key}:\n{})", tf_logic::csharp::text(b));
            }
        }
    }
    problems.extend(
        played
            .into_iter()
            .map(|p| format!("Phone mini games, played: {p}")),
    );
    problems
}

/// The play id of the model with this name.
fn play_id(a: &EditorApp, name: &str) -> Option<u64> {
    a.models
        .doc
        .list
        .models
        .iter()
        .find(|m| m.name == name)
        .map(|m| crate::play::MODEL_BIT | m.id)
}

/// The pretend phone in seat 1.
fn phone(a: &EditorApp) -> std::sync::MutexGuard<'_, tf_motion::Phones> {
    a.play.phones.hub.lock().unwrap()
}

fn pose(a: &EditorApp, lean_right: f32, tip_away: f32, turn_right: f32) {
    phone(a).set_pretend_pose(
        0,
        tf_motion::PretendPose {
            lean_right,
            tip_away,
            turn_right,
        },
    );
}

/// Let play run for this many seconds, stopping early when `done` is true.
fn play_for(a: &mut EditorApp, seconds: f32, done: impl Fn(&EditorApp) -> bool) -> bool {
    for _ in 0..(seconds * 60.0) as usize {
        if let Some(s) = a.play.session.as_mut() {
            s.game.frame(1.0 / 60.0, &tf_play::Actions::default(), &[]);
        }
        if done(a) {
            return true;
        }
    }
    false
}

fn shown(a: &EditorApp, text: &str) -> bool {
    a.play
        .session
        .as_ref()
        .is_some_and(|s| s.game.shown_text() == Some(text))
}

fn where_is(a: &EditorApp, name: &str) -> Option<tf_core::glam::Vec3> {
    let id = play_id(a, name)?;
    a.play
        .session
        .as_ref()?
        .game
        .world
        .pose(id)
        .map(|p| p.position)
}

fn in_play(a: &EditorApp, name: &str) -> bool {
    play_id(a, name).is_some_and(|id| {
        a.play
            .session
            .as_ref()
            .is_some_and(|s| s.game.world.all_things().any(|(t, _)| t == id))
    })
}

/// Turn and tip the pretend phone until its pointer is at (x, y), as a
/// person moves the phone while watching the aim.
fn point_at(a: &mut EditorApp, x: f32, y: f32) {
    let (mut turn, mut tip) = (0.0_f32, 0.0_f32);
    for _ in 0..30 {
        pose(a, 0.0, tip, turn);
        play_for(a, 0.1, |_| false);
        let p = phone(a).last_step().readings[0].pointer;
        turn += (x - p.x) * 30.0;
        tip += (y - p.y) * 20.0;
    }
}

/// Start play afresh with the pretend phone held straight.
fn start_game(a: &mut EditorApp, game: &str, problems: &mut Vec<String>) -> bool {
    a.stop_play(None);
    pose(a, 0.0, 0.0, 0.0);
    a.start_play();
    if a.play.session.is_none() {
        problems.push(format!("{game}: Play didn't start: {}", a.message));
        return false;
    }
    play_for(a, 0.2, |_| false);
    true
}

fn play_phone_games(a: &mut EditorApp) -> Vec<String> {
    let mut problems = Vec::new();
    let error = |a: &EditorApp| {
        a.play
            .session
            .as_ref()
            .and_then(|s| s.game.error())
            .map(|e| e.line())
    };

    // Marble run: lean right and the marble rolls into the goal.
    if model(a, "Marble").is_some() && start_game(a, "Marble run", &mut problems) {
        let from = where_is(a, "Marble");
        pose(a, 30.0, 0.0, 0.0);
        if !play_for(a, 5.0, |a| shown(a, "You win!")) {
            problems.push(format!(
                "Marble run: leaning right for 5 seconds didn't reach the goal; the marble went from {from:?} to {:?}",
                where_is(a, "Marble")
            ));
        }
        problems.extend(error(a).map(|e| format!("Marble run: {e}")));
    }

    // Crack the safe: A far from the secret spot buzzes, A at it opens.
    if model(a, "Needle").is_some() && start_game(a, "Crack the safe", &mut problems) {
        let press_a = |a: &mut EditorApp| {
            phone(a).pretend_button(0, 1, true);
            play_for(a, 0.2, |_| false);
            phone(a).pretend_button(0, 1, false);
            play_for(a, 0.2, |_| false);
        };
        pose(a, -20.0, 0.0, 0.0);
        play_for(a, 0.3, |_| false);
        press_a(a);
        if !in_play(a, "Door") {
            problems.push("Crack the safe: the door opened far from the secret spot".into());
        }
        let turned_off = a
            .play
            .session
            .as_ref()
            .and_then(|s| s.game.world.pose(play_id(a, "Needle")?))
            .map(|p| p.rotation);
        // A twist of 0.5 is half of a full lean.
        pose(a, 15.0, 0.0, 0.0);
        play_for(a, 0.3, |_| false);
        let twist = phone(a).last_step().readings[0].twist;
        let turned_on = a
            .play
            .session
            .as_ref()
            .and_then(|s| s.game.world.pose(play_id(a, "Needle")?))
            .map(|p| p.rotation);
        if turned_off == turned_on {
            problems.push("Crack the safe: the needle didn't turn with the twist".into());
        }
        press_a(a);
        if in_play(a, "Door") {
            problems.push(format!(
                "Crack the safe: A at the secret spot (twist {twist:.2}) didn't open the door"
            ));
        }
        problems.extend(error(a).map(|e| format!("Crack the safe: {e}")));
    }

    // Ring the bell: one hard swing sends the puck up into the bell.
    if model(a, "Puck").is_some() && start_game(a, "Ring the bell", &mut problems) {
        phone(a).pretend_move(0, tf_motion::PretendMove::Swing);
        if !play_for(a, 3.0, |a| shown(a, "Ding!")) {
            problems.push(format!(
                "Ring the bell: a swing didn't ring the bell; the puck is at {:?}, the bell at {:?}",
                where_is(a, "Puck"),
                where_is(a, "Bell")
            ));
        }
        problems.extend(error(a).map(|e| format!("Ring the bell: {e}")));
    }

    // Aim and pop: pointing right moves the aim right on the board, and
    // pointing at a target pops it.
    if model(a, "Target").is_some() && start_game(a, "Pop the targets", &mut problems) {
        let board = where_is(a, "Board").unwrap_or_default();
        point_at(a, 0.9, 0.5);
        let aim = where_is(a, "Aim").unwrap_or_default() - board;
        if !(aim.x > 2.0 && (2.0..3.5).contains(&aim.y) && (aim.z - 0.4).abs() < 0.1) {
            problems.push(format!(
                "Aim: pointing right should put the aim right of the board's middle, in front; it is {aim:?} from it"
            ));
        }
        let target = where_is(a, "Target").unwrap_or_default() - board;
        // Lerp(-4, 4, x) = target.x and Lerp(0, 5.5, y) = target.y.
        point_at(a, (target.x + 4.0) / 8.0, target.y / 5.5);
        if !play_for(a, 1.0, |a| !in_play(a, "Target")) {
            problems.push(format!(
                "Pop the targets: pointing at a target didn't pop it; the aim is at {:?}, the target at {target:?} from the board",
                where_is(a, "Aim").map(|p| p - board)
            ));
        }
        problems.extend(error(a).map(|e| format!("Pop the targets: {e}")));
    }
    a.stop_play(None);
    problems
}

const CHILD: &str = "guide::runthrough::child";

/// Set while a guide's own run-through saves its real step pictures:
/// `TF_STEP_PICTURES=1` (not the Show me where pass, not a whole path).
static CAPTURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where the real step pictures are kept, beside the app's code.
fn shots_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/guide_steps")
}

/// What a step picture rings: a control, or the two dots of a link.
enum Mark {
    Rect(egui::Rect),
    Link(egui::Pos2, egui::Pos2),
}

/// The box with this title on the Logic canvas, where it is on screen.
fn box_on_screen(a: &EditorApp, title: &str) -> Option<egui::Rect> {
    let (_, pos, size) = box_at(a, title)?;
    Some(a.logic.view.screen_rect(pos, size))
}

/// The window as it is now, cut to the part around `mark`, with `mark`
/// ringed in gold and numbered `n`, as the step's numbered lines are.
fn shot(h: &Harness<EditorApp>, n: usize, mark: Mark) -> (image::RgbImage, egui::Rect) {
    use egui::{Color32, Shape, Stroke, StrokeKind};
    let gold = Color32::from_rgb(240, 190, 70);
    let ink = Stroke::new(3.0, gold);
    let mut extra = Vec::new();
    let (around, badge_at) = match mark {
        Mark::Rect(r) => {
            let r = r.expand(3.0);
            extra.push(Shape::rect_stroke(r, 5.0, ink, StrokeKind::Outside));
            (r, r.left_top())
        }
        Mark::Link(a, z) => {
            extra.push(Shape::line_segment([a, z], Stroke::new(2.0, gold)));
            for p in [a, z] {
                extra.push(Shape::circle_stroke(p, 9.0, ink));
            }
            (
                egui::Rect::from_two_pos(a, z).expand(9.0),
                a + egui::vec2(-14.0, -14.0),
            )
        }
    };
    extra.push(Shape::circle_filled(badge_at, 12.0, gold));
    extra.extend(digits(n, badge_at, 12.0, 2.0));
    let img = h.window_picture(extra);
    // At least 440 x 250, so a control shows with what is around it.
    let want = (around.size() + egui::vec2(100.0, 80.0)).max(egui::vec2(440.0, 250.0));
    let (w, hgt) = (img.width() as f32, img.height() as f32);
    let size = want.min(egui::vec2(w, hgt));
    let min = (around.center() - size / 2.0)
        .clamp(egui::pos2(0.0, 0.0), egui::pos2(w - size.x, hgt - size.y));
    let crop = image::imageops::crop_imm(
        &img,
        min.x as u32,
        min.y as u32,
        size.x as u32,
        size.y as u32,
    )
    .to_image();
    (crop, egui::Rect::from_min_size(min, size))
}

/// The whole window as it was before the step's first shot, made `width`
/// wide, with the part each shot comes from outlined and numbered, so you
/// can see where in the window each thing is.
fn overview(
    h: &Harness<EditorApp>,
    before: Vec<egui::epaint::ClippedShape>,
    places: &[egui::Rect],
    width: u32,
) -> image::RgbImage {
    let gold = egui::Color32::from_rgb(240, 190, 70);
    let mut extra = Vec::new();
    for (k, r) in places.iter().enumerate() {
        extra.push(egui::Shape::rect_stroke(
            *r,
            10.0,
            egui::Stroke::new(8.0, gold),
            egui::StrokeKind::Inside,
        ));
        let at = r.left_top() + egui::vec2(42.0, 42.0);
        extra.push(egui::Shape::circle_filled(at, 36.0, gold));
        extra.extend(digits(k + 1, at, 36.0, 7.0));
    }
    let img = h.picture_of(before, extra);
    let height = (img.height() as f32 * width as f32 / img.width() as f32) as u32;
    image::imageops::resize(&img, width, height, image::imageops::FilterType::Triangle)
}

/// A number drawn with straight lines, as on a clock, centred at `at` in a
/// badge of radius `r`: no letters picture needed, so it shows at any size.
fn digits(n: usize, at: egui::Pos2, r: f32, width: f32) -> Vec<egui::Shape> {
    // Segments a to g: top, top right, bottom right, bottom, bottom left,
    // top left, middle.
    const ON: [u8; 10] = [
        0b0111111, 0b0000110, 0b1011011, 0b1001111, 0b1100110, 0b1101101, 0b1111101, 0b0000111,
        0b1111111, 0b1101111,
    ];
    let text = n.to_string();
    let (h, w) = (r * 0.95, r * 0.5);
    let gap = w * 0.5;
    let total = text.len() as f32 * w + (text.len() as f32 - 1.0) * gap;
    let stroke = egui::Stroke::new(width, egui::Color32::BLACK);
    let mut out = Vec::new();
    for (k, c) in text.bytes().enumerate() {
        let on = ON[(c - b'0') as usize];
        let x0 = at.x - total / 2.0 + k as f32 * (w + gap);
        let (x1, y0, ym, y1) = (x0 + w, at.y - h / 2.0, at.y, at.y + h / 2.0);
        let p = egui::pos2;
        let seg = [
            [p(x0, y0), p(x1, y0)],
            [p(x1, y0), p(x1, ym)],
            [p(x1, ym), p(x1, y1)],
            [p(x0, y1), p(x1, y1)],
            [p(x0, ym), p(x0, y1)],
            [p(x0, y0), p(x0, ym)],
            [p(x0, ym), p(x1, ym)],
        ];
        for (bit, line) in seg.iter().enumerate() {
            if on & (1 << bit) != 0 {
                out.push(egui::Shape::line_segment(*line, stroke));
            }
        }
    }
    out
}

/// Save a step's overview and shots as `<guide>/<step>-<n>.jpg` under
/// shots_dir (0 is the overview), in place of the ones saved before.
fn save_shots(guide: &str, i: usize, shots: &[image::RgbImage]) {
    let dir = shots_dir().join(guide);
    std::fs::create_dir_all(&dir).unwrap();
    for old in std::fs::read_dir(&dir).unwrap().flatten() {
        if old
            .file_name()
            .to_string_lossy()
            .starts_with(&format!("{}-", i + 1))
        {
            let _ = std::fs::remove_file(old.path());
        }
    }
    for (k, img) in shots.iter().enumerate() {
        let file = std::fs::File::create(dir.join(format!("{}-{k}.jpg", i + 1))).unwrap();
        let mut out = std::io::BufWriter::new(file);
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88)
            .encode_image(img)
            .unwrap();
    }
}

/// Write guide/real.rs: every saved shot, by guide and step, built into the
/// app with include_bytes.
fn write_real_list() {
    let mut list: Vec<(String, usize, usize)> = Vec::new();
    for g in std::fs::read_dir(shots_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        let guide = g.file_name().to_string_lossy().into_owned();
        for f in std::fs::read_dir(g.path()).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let Some((step, k)) = name.strip_suffix(".jpg").and_then(|n| n.split_once('-')) else {
                continue;
            };
            if let (Ok(step), Ok(k)) = (step.parse(), k.parse()) {
                list.push((guide.clone(), step, k));
            }
        }
    }
    list.sort();
    let mut code = String::from(
        "//! Made by the run-throughs with TF_STEP_PICTURES=1 (guide/runthrough.rs): each\n//! step's real pictures, cut from the real window as the run-through did the\n//! step. Don't edit by hand.\n\n/// (guide id, step from 1, its shots in order).\npub static REAL: &[(&str, usize, &[&[u8]])] = &[\n",
    );
    let mut i = 0;
    while i < list.len() {
        let (g, step) = (list[i].0.clone(), list[i].1);
        code.push_str(&format!(
            "    (\n        \"{g}\",\n        {step},\n        &[\n"
        ));
        while i < list.len() && list[i].0 == g && list[i].1 == step {
            code.push_str(&format!(
                "            include_bytes!(\"../../assets/guide_steps/{g}/{step}-{}.jpg\"),\n",
                list[i].2
            ));
            i += 1;
        }
        code.push_str("        ],\n    ),\n");
    }
    code.push_str("];\n");
    std::fs::write(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/guide/real.rs"),
        code,
    )
    .unwrap();
}

/// Set for the Show me where pass of the run-throughs.
static FROM_PLACE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A press of a mode tab or a Tool shelf tool: what Show me where does.
fn goes_to_a_place(line: &str) -> bool {
    let Some(name) = line
        .strip_prefix("click Button \"")
        .and_then(|l| l.strip_suffix('"'))
    else {
        return false;
    };
    Mode::ALL
        .iter()
        .any(|m| m.label() == name || m.short_label() == name)
        || Mode::ALL
            .iter()
            .flat_map(|m| m.tools())
            .any(|t| t.label() == name)
}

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
    if std::env::var_os("TF_STEP_PICTURES").is_some_and(|v| v == "1") {
        write_real_list();
    }
    if only.is_none() {
        problems.extend(run_menus(&dir));
    }
    if only.as_deref().is_none_or(|o| o == paths::SMALL_GAME.id) {
        problems.extend(run_small_game(&dir));
    }
    for path in [&paths::PHONE_GAMES, &paths::PHONE_GAMES_2] {
        if only.as_deref().is_none_or(|o| o == path.id) {
            problems.extend(run_phone_games(&dir, path));
        }
    }
    // Again, each step started from Scene mode and brought to its place by
    // Show me where: every step's place must hold what the step presses.
    FROM_PLACE.store(true, Ordering::Relaxed);
    // The Library's detail levels and tags are kept in the working folder:
    // start them fresh, so the same presses change them again.
    let _ = std::fs::remove_file(crate::library_ui::catalog_path());
    let again = dir.join("from-place");
    std::fs::create_dir_all(&again).unwrap();
    for run in RUNS {
        if only.as_deref().is_some_and(|o| o != run.guide.id) {
            continue;
        }
        problems.extend(
            run_one(run, &again)
                .into_iter()
                .map(|p| format!("From Show me where: {p}")),
        );
    }
    FROM_PLACE.store(false, Ordering::Relaxed);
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

    // Coin 1, Link Then to Go and Link who touched it, on the scene's rules.
    h.app.start_guide(&COIN_NOTICE);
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
    assert_eq!(step(&h), Some(4), "the links ticked before they were made");
    link_player(&mut h.app);
    h.step(&Press::Wait(3));
    assert!(
        step(&h).is_none(),
        "Coin 1 didn't finish on its links: step {:?}",
        step(&h)
    );
}
