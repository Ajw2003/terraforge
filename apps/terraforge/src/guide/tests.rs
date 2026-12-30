use super::paths::PATHS;
use super::*;
use crate::layout::Mode;
use std::collections::HashSet;

#[test]
fn steps_are_marked_done_now_and_next() {
    let mut g = RunningGuide::start(&NEW_TERRAIN);
    assert!(g.next());
    assert_eq!(g.state_of(0), StepState::Done);
    assert_eq!(g.state_of(1), StepState::Current);
    assert_eq!(g.state_of(2), StepState::Next);
    g.seen.push(1);
    assert!(g.next());
    assert_eq!(g.state_of(1), StepState::Seen);
}

#[test]
fn next_stops_at_the_last_step() {
    let mut g = RunningGuide::start(&NEW_TERRAIN);
    let last = NEW_TERRAIN.steps.len() - 1;
    for _ in 0..last {
        assert!(g.next());
    }
    assert!(g.is_last_step());
    assert!(!g.next());
    assert_eq!(g.step, last);
}

#[test]
fn back_never_goes_below_the_first_step_and_holds_the_step() {
    let mut g = RunningGuide::start(&NEW_TERRAIN);
    g.back();
    assert_eq!(g.step, 0);
    assert!(g.held);
    assert!(g.next());
    assert!(!g.held);
}

#[test]
fn unknown_guide_is_not_found() {
    assert!(find("no_such_guide").is_none());
    assert!(find("new_terrain").is_some());
}

/// A "where you left off" note from before guides had paths still loads.
#[test]
fn an_old_left_off_guide_still_loads() {
    let g: RunningGuide = serde_json::from_str(r#"{"id":"biomes","step":2}"#).unwrap();
    assert_eq!(g.step, 2);
    assert_eq!(g.path, None);
    assert!(g.seen.is_empty());
}

#[test]
fn ids_are_unique_and_every_guide_is_listed_once() {
    let mut ids = HashSet::new();
    for g in ALL {
        assert!(ids.insert(g.id), "two guides are called {}", g.id);
    }
}

/// Short guides fit in the Guide panel without scrolling, and short
/// steps are quick to read.
#[test]
fn guides_and_steps_are_short() {
    for g in ALL {
        let n = g.steps.len();
        assert!(
            (3..=8).contains(&n),
            "{} has {n} steps; a guide has 3 to 8",
            g.title
        );
        for s in g.steps {
            let words = s.how.split_whitespace().count();
            assert!(
                words <= 45,
                "\"{}\" in {} has {words} words; keep a step to 45",
                s.name,
                g.title
            );
            assert!(
                s.name.split_whitespace().count() <= 7,
                "{}: name too long",
                s.name
            );
        }
    }
}

/// Most steps tick by themselves: at most two per guide wait for Next step.
#[test]
fn most_steps_tick_by_themselves() {
    for g in ALL {
        let manual = g
            .steps
            .iter()
            .filter(|s| matches!(s.sign, Sign::You))
            .count();
        assert!(
            manual <= 2,
            "{} has {manual} steps TerraForge can't see; find a sign for some",
            g.title
        );
    }
}

/// A Show me where place uses a tool its mode has.
#[test]
fn places_name_a_tool_of_their_mode() {
    for g in ALL {
        for s in g.steps {
            if let Some(Place {
                mode,
                tool: Some(tool),
                ..
            }) = s.place
            {
                assert!(
                    mode.tools().contains(&tool),
                    "{} / {}: {} mode has no {}",
                    g.title,
                    s.name,
                    mode.label(),
                    tool.label()
                );
            }
            if let Sign::Tool(t) = s.sign {
                assert!(
                    s.place.is_some_and(|p| p.tool == Some(t)),
                    "{} / {}: a tool step shows where its tool is",
                    g.title,
                    s.name
                );
            }
        }
    }
}

/// Features still being built. Each gets its guide when it lands; until
/// then it is listed here with its issue.
const WAITING: &[(&str, &str)] = &[];

/// Every mode and every tool is in a guide: named by a step's place or
/// sign, or in the words of a step. A new mode or tool fails this until it
/// has a guide, or a line in WAITING.
#[test]
fn every_mode_and_tool_is_in_a_guide() {
    let mut missing = Vec::new();
    let waiting = |name: &str| WAITING.iter().any(|(n, _)| *n == name);
    let steps = || ALL.into_iter().flat_map(|g| g.steps.iter());
    for mode in Mode::ALL {
        let covered = steps().any(|s| {
            s.place.is_some_and(|p| p.mode == mode) || matches!(s.sign, Sign::Mode(m) if m == mode)
        });
        if !covered && !waiting(mode.label()) {
            missing.push(format!("mode {}", mode.label()));
        }
        for &tool in mode.tools() {
            if tool == crate::app::Tool::Look {
                continue;
            }
            let covered = steps().any(|s| {
                s.place.is_some_and(|p| p.tool == Some(tool))
                    || matches!(s.sign, Sign::Tool(t) if t == tool)
                    || s.how.contains(tool.label())
            });
            if !covered && !waiting(tool.label()) {
                missing.push(format!("tool {} in {}", tool.label(), mode.label()));
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(missing.is_empty(), "no guide covers: {missing:?}");
}

#[test]
fn paths_are_short_and_name_real_guides() {
    let mut ids = HashSet::new();
    for p in PATHS {
        assert!(ids.insert(p.id));
        // A path is one goal; A small game takes ten short guides to a game
        // anyone can play.
        assert!((2..=10).contains(&p.guides.len()), "{}", p.title);
        for g in p.guides {
            assert!(
                find(g.id).is_some(),
                "{} names {}, which is not in ALL",
                p.title,
                g.id
            );
        }
        assert!(paths::find(p.id).is_some());
    }
}

/// Terra Forge is the engine: every guide but those in Take it to another
/// engine shows how to do the job inside it, so none of them names another
/// engine or a file meant for one.
#[test]
fn only_the_engine_guides_name_other_engines() {
    const OTHERS: [&str; 5] = ["Unity", "Godot", "Unreal", "Blender", "USD"];
    for g in ALL.into_iter().filter(|g| g.group != Group::Engines) {
        let mut words = vec![g.title, g.result];
        for s in g.steps {
            words.push(s.name);
            words.push(s.how);
        }
        for w in words {
            for e in OTHERS {
                assert!(!w.contains(e), "{}: \"{w}\" names {e}", g.title);
            }
        }
    }
    for p in PATHS {
        for e in OTHERS {
            assert!(!p.summary.contains(e), "{}: names {e}", p.title);
        }
        assert!(
            p.guides.iter().all(|g| g.group != Group::Engines),
            "{} sends work to another engine; paths make things in Terra Forge",
            p.title
        );
    }
}

/// The engine guides come last in Help > Guides, so they are found when
/// wanted and never mistaken for how to make a game.
#[test]
fn the_engine_guides_are_listed_last() {
    assert_eq!(Group::ALL.last(), Some(&Group::Engines));
    let first_engine = ALL.iter().position(|g| g.group == Group::Engines).unwrap();
    assert!(
        ALL[first_engine..]
            .iter()
            .all(|g| g.group == Group::Engines)
    );
}

/// Every step of every guide has a picture, and every control, menu item
/// and key the picture shows is named in the step's words, so the picture
/// and the words never disagree.
#[test]
fn every_step_has_a_picture_that_matches_its_words() {
    for g in ALL {
        let pics = super::pictures::pictures(g.id)
            .unwrap_or_else(|| panic!("{} has no pictures in guide/pictures.rs", g.title));
        assert_eq!(
            pics.len(),
            g.steps.len(),
            "{}: one picture for each step",
            g.title
        );
        for (pic, s) in pics.iter().zip(g.steps) {
            assert!(
                !pic.areas.is_empty() && !pic.does.is_empty(),
                "{} / {}",
                g.title,
                s.name
            );
            assert!(
                pic.does.len() <= 3,
                "{} / {}: at most 3 things a picture",
                g.title,
                s.name
            );
            let words = format!("{} {}", s.name, s.how);
            for d in pic.does {
                for n in d.names() {
                    assert!(
                        words.contains(n),
                        "{} / {}: the picture shows \"{n}\", which the step's words don't name",
                        g.title,
                        s.name
                    );
                }
            }
        }
    }
}

/// Every step's picture, and every Show me how walk's, draws in a narrow and
/// a wide Guide panel, in dark and light.
#[test]
fn every_picture_draws() {
    use eframe::egui;
    for dark in [true, false] {
        for width in [220.0, 420.0] {
            let ctx = egui::Context::default();
            ctx.set_visuals(if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 4000.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                for g in ALL.into_iter().chain(super::fixes::FIXES) {
                    for (i, s) in g.steps.iter().enumerate() {
                        super::pictures::show(ui, g, i, s, &|t| t.to_owned());
                    }
                }
            });
            out.textures_delta.clear();
            assert!(!out.shapes.is_empty());
        }
    }
}

/// Finish in the Rigging steps goes on in a guide whose step is in
/// Characters mode, and leaves a guide on another mode's step alone.
#[test]
fn rigging_finish_goes_on_in_the_guide() {
    use crate::monkey::{Harness, Step as Press};
    let dir = std::env::temp_dir().join(format!("tf_rig_finish_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Harness::<crate::app::EditorApp>::new(&dir);
    h.app.start_path(&paths::CHARACTER);
    h.step(&Press::Wait(3));
    let press = |h: &mut Harness<crate::app::EditorApp>, name: &str| {
        let line = format!(r#"click Button "{name}""#);
        assert!(h.step(&line.parse().unwrap()), "can't find {line}");
        h.step(&Press::Wait(3));
    };
    for name in [
        "Characters and Rigging",
        "Practice person",
        "Next step",
        "Place joint markers",
        "Place these markers",
        "Next step",
        "Make skeleton and skin",
        "Make this skeleton",
        "Next step",
        "Waving",
        "Use this pose",
        "Next step",
    ] {
        press(&mut h, name);
    }
    let on =
        |h: &Harness<crate::app::EditorApp>| h.app.guide.as_ref().map(|g| (g.id.clone(), g.step));
    assert_eq!(
        on(&h),
        Some((RIG_A_CHARACTER.id.into(), 5)),
        "should be on Make a clip"
    );
    press(&mut h, "Finish");
    assert_eq!(
        on(&h),
        Some((SHORT_SHOT.id.into(), 0)),
        "Finish should go on to the next guide"
    );
    // Make a short shot's first step is in Animate mode: Finish leaves it.
    press(&mut h, "Finish");
    assert_eq!(on(&h), Some((SHORT_SHOT.id.into(), 0)));
}

/// A guide with Why lines has one for every step, each short enough to
/// read at a glance.
#[test]
fn why_lines_fit_their_guide() {
    for g in ALL {
        let Some(why) = super::why::why(g.id) else {
            continue;
        };
        assert_eq!(
            why.len(),
            g.steps.len(),
            "{} has {} steps but {} Why lines",
            g.title,
            g.steps.len(),
            why.len()
        );
        for w in why {
            let n = w.split_whitespace().count();
            assert!(
                n <= 35,
                "{}: a Why line has {n} words; keep it to 35: {w}",
                g.title
            );
        }
    }
    // Every guide of Phone mini games explains each step.
    for g in super::paths::PHONE_GAMES
        .guides
        .iter()
        .chain(super::paths::PHONE_GAMES_2.guides)
    {
        assert!(
            super::why::why(g.id).is_some(),
            "{} has no Why lines",
            g.title
        );
    }
}

/// The Guide column in the real window, drawn with no graphics card, for
/// docs and reviews: `target/guide-*.png`. Run by hand:
/// `cargo test -p terraforge guide::tests::picture_guide -- --ignored`
#[test]
#[ignore = "writes pictures; run by hand"]
fn picture_guide_column() {
    use crate::app::EditorApp;
    use crate::layout::LayoutState;
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    for (name, id, step, big) in [
        ("guide-phone-step-5", "phone_ready", 4, false),
        ("guide-terrain-step-3", "new_terrain", 2, false),
        ("guide-terrain-step-4", "new_terrain", 3, false),
        ("guide-big-picture", "phone_ready", 4, true),
        ("guide-real-link", "phone_marble", 6, false),
        ("guide-real-search", "phone_marble", 4, false),
        ("guide-real-big", "phone_marble", 6, true),
    ] {
        let dir =
            std::env::temp_dir().join(format!("tf_guide_picture_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = EditorApp::start(
            dir,
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        );
        app.guides.picker_open = false;
        app.start_guide(super::find(id).unwrap());
        for _ in 0..step {
            app.guide_next();
        }
        app.guides.big_picture = big;
        let path = out.join(format!("{name}.png"));
        crate::scene_groups::picture::draw_sized(
            &mut app,
            &path,
            eframe::egui::vec2(1920.0, 1080.0),
        );
    }
}

/// The Guide column: Hide guide folds it to a strip that keeps the step,
/// Open guide brings it back, and pressing the picture opens it big until
/// Esc.
#[test]
fn the_guide_column_folds_and_its_picture_opens_big() {
    use crate::monkey::{Harness, Step as Press};
    let dir = std::env::temp_dir().join(format!("tf_guide_column_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Harness::<crate::app::EditorApp>::new(&dir);
    h.app.guides.picker_open = false;
    h.app.start_guide(super::find("new_terrain").unwrap());
    h.step(&Press::Wait(3));
    let shows = |h: &Harness<crate::app::EditorApp>, role: &str, start: &str| {
        h.seen()
            .iter()
            .find(|s| s.widget.role == role && s.widget.label.starts_with(start))
            .map(|s| s.widget.clone())
    };
    assert!(
        shows(&h, "Button", "Next step").is_some(),
        "the column shows its buttons"
    );
    assert!(h.step(&r#"click Button "Hide guide""#.parse().unwrap()));
    h.step(&Press::Wait(2));
    assert!(h.app.guides.hidden);
    assert!(
        shows(&h, "Button", "Next step").is_none(),
        "folded, the steps are gone"
    );
    let open = shows(&h, "Button", "Open").expect("Open guide on the strip");
    assert!(h.step(&Press::Click(open)));
    h.step(&Press::Wait(2));
    assert!(!h.app.guides.hidden);
    let picture = shows(&h, "Image", "Picture of the window").expect("the step's picture");
    assert!(
        picture
            .label
            .contains("Press Apply at the top of the 3D view"),
        "{}",
        picture.label
    );
    assert!(h.step(&Press::Click(picture)));
    h.step(&Press::Wait(2));
    assert!(
        h.app.guides.big_picture,
        "pressing the picture opens it big"
    );
    h.step(&Press::Key("escape".into()));
    h.step(&Press::Wait(2));
    assert!(!h.app.guides.big_picture, "Esc closes it");
}

/// A step's picture and numbered lines put each thing where the step's
/// words say it is: "pick VelocityChange in the Inspector's Mode list" is
/// drawn and listed in the Inspector, not in the left column.
#[test]
fn pictures_put_things_where_the_words_say() {
    use super::pictures::{Area, Do};
    let mut wrong = Vec::new();
    for g in ALL {
        for (i, step) in g.steps.iter().enumerate() {
            let (areas, does) = super::pictures::picture_for(g, i, step);
            for d in does.iter() {
                if matches!(
                    d,
                    Do::Keys(_) | Do::Menu(..) | Do::Tool(_) | Do::Wire(..) | Do::Code(_)
                ) {
                    continue;
                }
                let Some(said) = super::screen::said_area(*d, step.how) else {
                    continue;
                };
                // A mode tab or Play is in the top bar whatever the sentence says.
                if said == Area::TopBar
                    || matches!(d, Do::Press(n) if crate::layout::Mode::ALL.iter().any(|m| m.label() == *n) || *n == "Play" || *n == "Stop")
                {
                    continue;
                }
                let line = super::screen::line(*d, &areas, step.how, &|t| t.to_string());
                if !areas.contains(&said) {
                    wrong.push(format!(
                        "{} / {}: the words put {:?} in {said:?}, but the picture has no {said:?} ({line})",
                        g.title, step.name, d.names()
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} mismatches:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Every set of real step pictures (guide/real.rs) is for a step that
/// exists, has the overview and one shot for each thing the step's picture
/// lists, and opens as a picture.
#[test]
fn real_pictures_fit_their_steps() {
    for (id, step, shots) in super::real::REAL {
        let g = super::find(id).unwrap_or_else(|| panic!("real pictures for no guide {id}"));
        let s = g
            .steps
            .get(step - 1)
            .unwrap_or_else(|| panic!("{id} has no step {step}"));
        let (_, does) = super::pictures::picture_for(g, step - 1, s);
        assert_eq!(
            shots.len(),
            does.len() + 1,
            "{} / {}: an overview and one shot for each of {} things; run TF_STEP_PICTURES=1 again",
            g.title,
            s.name,
            does.len()
        );
        for shot in *shots {
            image::load_from_memory(shot).expect("a real picture opens");
        }
    }
}
