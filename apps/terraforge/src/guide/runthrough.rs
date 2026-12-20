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

/// Link the coin's boxes: enters -> If <- Is the player.
fn link_coin(a: &mut EditorApp) {
    use tf_graph::{InPin, OutPin};
    let Some(b) = a.logic.current_mut() else {
        return;
    };
    let find = |title: &str| {
        b.graph
            .nodes()
            .iter()
            .find(|n| n.kind.title() == title)
            .map(|n| n.id)
    };
    if let (Some(enters), Some(when_if), Some(player)) = (
        find("When something enters"),
        find("If"),
        find("Is the player"),
    ) {
        b.graph
            .connect(
                OutPin {
                    node: enters,
                    pin: 0,
                },
                InPin {
                    node: when_if,
                    pin: 0,
                },
            )
            .expect("the coin's boxes link");
        b.graph
            .connect(
                OutPin {
                    node: enters,
                    pin: 1,
                },
                InPin {
                    node: player,
                    pin: 0,
                },
            )
            .expect("the coin's boxes link");
        b.graph
            .connect(
                OutPin {
                    node: player,
                    pin: 0,
                },
                InPin {
                    node: when_if,
                    pin: 1,
                },
            )
            .expect("the coin's boxes link");
    }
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

static RUNS: &[Run] = &[
    Run {
        guide: &NEW_TERRAIN,
        practice: false,
        steps: &[
            &[MODE_TERRAIN],
            &[P(r#"click Button "New hilly terrain""#), APPLY],
            &[P(r#"click Button "Sculpt ground""#), Do(stroke)],
            &[
                P(r#"click DisclosureTriangle "Heightmap files""#),
                P(r#"click Button "Export terrain for Unity""#),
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
            &[P(r#"click Button "Export terrain for Unity""#)],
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
            &[P(r#"click Button "Edit shape""#)],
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
            ],
            &[
                P(r#"click Button "Edit shape""#),
                P(r#"click DisclosureTriangle "UV map""#),
                P(r#"click Button "Smart project""#),
            ],
            &[
                P(r#"click Button "Whole models""#),
                P(r#"click DisclosureTriangle "Export""#),
                P(r#"click Button "Export for Unity (.fbx)""#),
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
            &[P(r#"click Button "Gentle""#)],
            &[
                P(r#"click DisclosureTriangle "Clean up the mesh""#),
                P(r#"click Button "Merge close points""#),
                P("wait 30"),
                NEXT,
            ],
            &[FINISH],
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
            &[FINISH],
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
            &[P(r#"click Button "Colour""#), P("wait 5")],
            &[
                P(r#"click DisclosureTriangle "Use this material on""#),
                P(r#"click CheckBox "Boulder""#),
            ],
            &[FINISH],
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
            &[
                P(r#"click DisclosureTriangle "Unity""#),
                P(r#"click Button "Export timeline for Unity""#),
            ],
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
        guide: &COIN_AND_SCORE,
        practice: true,
        steps: &[
            &[
                P(r#"click Button "Model""#),
                P(r#"click Button "Look around""#),
                P(r#"click Button "Add""#),
                P(r#"click DisclosureTriangle "Physics""#),
                P(r#"click CheckBox "Trigger zone""#),
            ],
            &[
                P(r#"click Button "Logic""#),
                P(r#"click Button "Add a behaviour""#),
            ],
            &[
                P(r#"click Button "When something enters""#),
                P(r#"click DisclosureTriangle "Decide and wait""#),
                P(r#"click Button "If""#),
                P(r#"click DisclosureTriangle "Values""#),
                P(r#"click Button "Is the player""#),
                Do(link_coin),
                P("wait 3"),
            ],
            &[
                P(r#"click DisclosureTriangle "Variables""#),
                P(r#"click Button "Change variable""#),
                P("wait 3"),
            ],
            &[P(r#"click Button "Play""#)],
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
            ],
            &[CantRunHere],
            &[NEXT],
            &[
                P(r#"click Button "Logic""#),
                P(r#"click Button "Add a behaviour""#),
                P(r#"click DisclosureTriangle "Variables""#),
                P(r#"click Button "Set variable""#),
                P("wait 3"),
            ],
            &[P(r#"click Button "Play""#)],
            &[
                P(r#"click Button "Menus""#),
                P(r#"click Button "File""#),
                P(r#"click Button "Export game UI for Godot and Unity""#),
            ],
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
            &[FINISH],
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
            &[P(r#"click Button "Sound""#), P(r#"click Button "Jump""#)],
            &[P(r#"click Button "Vary""#)],
            &[P(r#"click Button "Randomise""#)],
            &[P(r#"click Button "Save to Library""#)],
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
                P(r#"click Button "Stop""#),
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
                            on_screen(&h)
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
    if h.app.guide.as_ref().is_some_and(|g| g.id == def.id) {
        problems.push(format!("{}: still running after its last step", def.title));
    }
    crate::file_dialog::answer_from(None);
    problems
}

/// Help > Guides starts a guide, and a path goes on to its next guide.
fn run_menus(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let mut h = Harness::<EditorApp>::new(&dir.join("menus"));
    for line in [
        r#"click Button "Help""#,
        r#"click Button "Guides""#,
        r#"click DisclosureTriangle "Files and game engines""#,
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
