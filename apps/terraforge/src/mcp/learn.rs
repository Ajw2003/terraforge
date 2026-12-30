//! Learn tools: the guides, the Glossary and the manual, so the agent
//! teaches in Terra Forge's own words; and press_button, which presses any
//! control in the window by its words, for panels that have no tool yet.

use super::{Tool, as_one_step};
use crate::app::EditorApp;
use crate::layout::Mode;
use eframe::egui::{self, accesskit};
use serde_json::{Value as Json, json};

pub const TOOLS: [Tool; 3] = [
    Tool {
        name: "find_guide",
        note: "The guides that teach a job inside Terra Forge (Build a small game, Make a \
coin, Paint the ground...): search by words, or list them all. Gives each guide's steps \
with how to do each, in the words the owner sees in the Guide panel. Use it to teach, or \
to learn how the editor does something before doing it.",
        args: search_args,
        call: find_guide,
    },
    Tool {
        name: "explain_word",
        note: "What a Terra Forge word means, from the Glossary (Prefab, Behaviour, Field...), \
in one plain sentence. With no word, lists every Glossary word.",
        args: word_args,
        call: explain_word,
    },
    Tool {
        name: "press_button",
        note: "Press a button, tick box or tab in the Terra Forge window by its words, as a \
person would, for something no other tool does. Give `mode` to open that mode first, and \
`nth` when several controls have the same words. Buttons that open file pickers, save, \
open, export, build, install, start phones or change Settings can't be pressed. Gives back \
what the bottom bar says and whether the scene changed (one undo step).",
        args: press_args,
        call: press_button,
    },
];

fn search_args() -> Json {
    json!({ "type": "object", "properties": { "search": { "type": "string" } } })
}

fn word_args() -> Json {
    json!({ "type": "object", "properties": { "word": { "type": "string" } } })
}

fn press_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "words": { "type": "string", "description": "The control's words, as shown" },
            "mode": { "type": "string", "enum": Mode::ALL.map(|m| m.label()) },
            "nth": { "type": "integer", "description": "Which one, counting from 1, when several match" },
        },
        "required": ["words"],
    })
}

fn find_guide(_: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let typed = args["search"].as_str().unwrap_or("").to_lowercase();
    let fits = |g: &crate::guide::GuideDef| {
        let hay = format!("{} {} {}", g.title, g.result, g.group.title()).to_lowercase();
        typed.split_whitespace().all(|w| hay.contains(w))
    };
    let mut found: Vec<&crate::guide::GuideDef> =
        crate::guide::ALL.into_iter().filter(|g| fits(g)).collect();
    // Guides whose title has the words come first, in the list's order.
    let in_title = |g: &crate::guide::GuideDef| {
        let t = g.title.to_lowercase();
        typed.split_whitespace().all(|w| t.contains(w))
    };
    found.sort_by_key(|g| !in_title(g));
    if typed.is_empty() {
        return Ok(
            json!({ "guides": found.iter().map(|g| json!({ "title": g.title, "makes": g.result, "group": g.group.title() })).collect::<Vec<_>>() }),
        );
    }
    if found.is_empty() {
        return Err(format!(
            "No guide fits {typed:?}. find_guide with no search lists them all."
        ));
    }
    Ok(json!({
        "guides": found.iter().take(5).map(|g| json!({
            "title": g.title,
            "makes": g.result,
            "group": g.group.title(),
            "steps": g.steps.iter().map(|s| json!({ "step": s.name, "how": s.how })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>()
    }))
}

fn explain_word(_: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let all = crate::help::glossary::GLOSSARY;
    let Some(word) = args["word"].as_str().map(|w| w.trim().to_lowercase()) else {
        return Ok(json!({ "words": all.iter().map(|t| t.word).collect::<Vec<_>>() }));
    };
    all.iter()
        .find(|t| t.word.to_lowercase() == word || t.spellings.contains(&word.as_str()))
        .map(|t| json!({ "word": t.word, "means": t.meaning }))
        .ok_or_else(|| {
            format!("{word:?} isn't in the Glossary. explain_word with no word lists them.")
        })
}

/// Words that never get pressed: they reach files, other programs, the
/// internet or the settings, which the connector leaves to the owner.
const NEVER: [&str; 13] = [
    "...",
    "…",
    "save",
    "open",
    "export",
    "build",
    "install",
    "update",
    "quit",
    "exit",
    "settings",
    "start phones",
    "send",
];

/// Controls a person can press.
fn pressable(role: accesskit::Role) -> bool {
    use accesskit::Role::*;
    matches!(
        role,
        Button | CheckBox | RadioButton | Tab | MenuItem | Link | ComboBox | Switch
    )
}

/// One frame of the window with these events; the pressable controls in it.
fn frame(
    app: &mut EditorApp,
    ctx: &egui::Context,
    t: &mut f64,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    *t += 1.0 / 60.0;
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        time: Some(*t),
        predicted_dt: 1.0 / 60.0,
        focused: true,
        events,
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    eframe::App::raw_input_hook(app, ctx, &mut input);
    let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
    // No pictures are drawn, so the textures egui sends aren't kept.
    out.textures_delta.clear();
    let ppp = out.pixels_per_point;
    out.platform_output
        .accesskit_update
        .map(|u| {
            u.nodes
                .iter()
                .filter(|(_, n)| pressable(n.role()) && !n.is_disabled())
                .filter_map(|(_, n)| {
                    let words = n.label().or_else(|| n.value())?.to_string();
                    let b = n.bounds()?;
                    Some((
                        words,
                        egui::Rect::from_min_max(
                            egui::pos2(b.x0 as f32 / ppp, b.y0 as f32 / ppp),
                            egui::pos2(b.x1 as f32 / ppp, b.y1 as f32 / ppp),
                        ),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn press_button(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let words = args["words"]
        .as_str()
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .ok_or("Give the control's words.")?;
    let low = words.to_lowercase();
    if let Some(n) = NEVER.iter().find(|n| low.contains(*n)) {
        return Err(format!(
            "{words:?} can't be pressed by an agent (it has {n:?} in it). Ask the owner, or use save_scene and open_scene."
        ));
    }
    let mode = args["mode"]
        .as_str()
        .map(|m| {
            Mode::ALL
                .into_iter()
                .find(|x| x.label().eq_ignore_ascii_case(m.trim()))
                .ok_or(format!("There is no mode called {m:?}."))
        })
        .transpose()?;
    let nth = args["nth"].as_u64().unwrap_or(1).max(1) as usize;
    if app.playing() {
        return Err("The game is playing; press_button works while editing.".into());
    }
    if app.settings_open {
        app.settings_open = false;
    }
    as_one_step(app, &format!("Pressed {words}"), |app| {
        if let Some(m) = mode {
            app.set_mode(m);
        }
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut t = 0.0;
        let mut controls = Vec::new();
        for _ in 0..3 {
            controls = frame(app, &ctx, &mut t, Vec::new());
        }
        let hits: Vec<egui::Rect> = controls
            .iter()
            .filter(|(w, _)| w.trim().eq_ignore_ascii_case(words))
            .map(|(_, r)| *r)
            .collect();
        let Some(at) = hits.get(nth - 1).map(egui::Rect::center) else {
            let mut near: Vec<&str> = controls
                .iter()
                .map(|(w, _)| w.as_str())
                .filter(|w| low.split_whitespace().any(|x| w.to_lowercase().contains(x)))
                .collect();
            near.sort_unstable();
            near.dedup();
            near.truncate(15);
            return Err(format!(
                "No control here reads {words:?}{}. Close ones: {}. picture_of_editor shows the window.",
                if hits.is_empty() { String::new() } else { format!(" a {}th time", nth) },
                if near.is_empty() { "none".into() } else { near.join(", ") }
            ));
        };
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let before = app.message.clone();
        frame(app, &ctx, &mut t, vec![egui::Event::PointerMoved(at)]);
        frame(app, &ctx, &mut t, vec![button(true)]);
        frame(app, &ctx, &mut t, vec![button(false)]);
        for _ in 0..2 {
            frame(app, &ctx, &mut t, Vec::new());
        }
        // Play has its own tool; a press of Play is stopped again.
        let played = app.playing();
        if played {
            app.stop_play(None);
        }
        app.flush_logic_edits();
        app.flush_model_edits();
        Ok(json!({
            "note": played.then_some("That started play, so it was stopped again: play_test plays the game."),
            "pressed": words,
            "same_words_on_screen": hits.len(),
            "bottom_bar": (app.message != before).then(|| app.message.clone()),
            "settings_opened": app.settings_open,
        }))
    })
    .map(|mut v| {
        // Settings stay the owner's: a press never leaves them open.
        if app.settings_open {
            app.settings_open = false;
            v["settings_opened"] = json!("closed again: Settings are the owner's");
        }
        v
    })
}

/// The manual: every page in docs/ whose name is in capitals, built in so the
/// agent can read it wherever Terra Forge is installed (a test checks the list).
pub const DOCS: &[(&str, &str)] = &[
    ("BIOMES.md", include_str!("../../../../docs/BIOMES.md")),
    (
        "BUILD-GAME.md",
        include_str!("../../../../docs/BUILD-GAME.md"),
    ),
    (
        "CHARACTERS.md",
        include_str!("../../../../docs/CHARACTERS.md"),
    ),
    ("CSHARP.md", include_str!("../../../../docs/CSHARP.md")),
    ("DESIGN.md", include_str!("../../../../docs/DESIGN.md")),
    ("EFFECTS.md", include_str!("../../../../docs/EFFECTS.md")),
    (
        "ENGINE-EXPORTS.md",
        include_str!("../../../../docs/ENGINE-EXPORTS.md"),
    ),
    (
        "EXPORT-SCENE.md",
        include_str!("../../../../docs/EXPORT-SCENE.md"),
    ),
    ("FOLIAGE.md", include_str!("../../../../docs/FOLIAGE.md")),
    ("GAME-UI.md", include_str!("../../../../docs/GAME-UI.md")),
    ("GIZMOS.md", include_str!("../../../../docs/GIZMOS.md")),
    ("GUIDES.md", include_str!("../../../../docs/GUIDES.md")),
    (
        "HELP-AND-FOCUS.md",
        include_str!("../../../../docs/HELP-AND-FOCUS.md"),
    ),
    ("LIBRARY.md", include_str!("../../../../docs/LIBRARY.md")),
    ("LOGIC.md", include_str!("../../../../docs/LOGIC.md")),
    ("LOOKS.md", include_str!("../../../../docs/LOOKS.md")),
    (
        "MATERIALS.md",
        include_str!("../../../../docs/MATERIALS.md"),
    ),
    ("MCP.md", include_str!("../../../../docs/MCP.md")),
    ("MODELING.md", include_str!("../../../../docs/MODELING.md")),
    ("MOTION.md", include_str!("../../../../docs/MOTION.md")),
    (
        "PERFORMANCE.md",
        include_str!("../../../../docs/PERFORMANCE.md"),
    ),
    ("PHYSICS.md", include_str!("../../../../docs/PHYSICS.md")),
    (
        "PLAY-MODE.md",
        include_str!("../../../../docs/PLAY-MODE.md"),
    ),
    (
        "PROJECT-FILES.md",
        include_str!("../../../../docs/PROJECT-FILES.md"),
    ),
    ("PROMISES.md", include_str!("../../../../docs/PROMISES.md")),
    (
        "RENDER-ART.md",
        include_str!("../../../../docs/RENDER-ART.md"),
    ),
    (
        "SELECTION.md",
        include_str!("../../../../docs/SELECTION.md"),
    ),
    ("SOUND.md", include_str!("../../../../docs/SOUND.md")),
    (
        "TERRAIN-GRAPH.md",
        include_str!("../../../../docs/TERRAIN-GRAPH.md"),
    ),
    ("TERRAIN.md", include_str!("../../../../docs/TERRAIN.md")),
    ("TESTING.md", include_str!("../../../../docs/TESTING.md")),
    (
        "TEXTURE-PAINTING.md",
        include_str!("../../../../docs/TEXTURE-PAINTING.md"),
    ),
    ("TEXTURES.md", include_str!("../../../../docs/TEXTURES.md")),
    ("TIMELINE.md", include_str!("../../../../docs/TIMELINE.md")),
    ("UI-RULES.md", include_str!("../../../../docs/UI-RULES.md")),
    (
        "UNITY-TESTING.md",
        include_str!("../../../../docs/UNITY-TESTING.md"),
    ),
    ("WATER.md", include_str!("../../../../docs/WATER.md")),
];
