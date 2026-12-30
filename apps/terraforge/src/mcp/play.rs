//! Play and check: play the game for a few seconds with pretend keys, the
//! checks the editor shows, and pictures of the 3D view and of the editor.
//! None of these change the scene or History: play puts the scene back.

use super::Tool;
use super::look::parse_thing;
use crate::app::EditorApp;
use crate::layout::Mode;
use serde_json::{Value as Json, json};
use std::sync::OnceLock;
use tf_core::glam::{Vec2, Vec3};
use tf_render::{DrawParts, wgpu};

pub const TOOLS: [Tool; 4] = [
    Tool {
        name: "play_test",
        note: "Play the game for a few seconds with no window, holding keys the whole time \
(W A S D walk, Space jumps, Shift runs, and any key the rules listen for, such as E). Says \
what happened: where the player went, the values of the rules that changed (a score), the \
screens shown, lines the rules printed, and any mistake that stopped play. The scene is put \
back afterwards, as Stop does. Use it to prove rules work before you say they do.",
        args: play_args,
        call: play_test,
    },
    Tool {
        name: "check_scene",
        note: "The checks the editor shows: Menus and HUD's Things to check on every screen, \
and the mistakes Logic finds in every thing's rules.",
        args: no_args,
        call: check_scene,
    },
    Tool {
        name: "take_picture",
        note: "A picture of the 3D view, so you can see your work: of one thing (its id), of \
the whole terrain (\"scene\"), or from where the camera is. Needs a graphics card. Give \
save_to (a .png file) to keep it as a file too.",
        args: picture_args,
        call: take_picture,
    },
    Tool {
        name: "picture_of_editor",
        note: "A picture of the Terra Forge window in a mode (Scene, Terrain, Model, Logic...), \
with its panels, to show the owner where a button or setting is. The 3D view in it is empty; \
take_picture shows the world.",
        args: editor_args,
        call: picture_of_editor,
    },
];

fn no_args() -> Json {
    json!({ "type": "object", "properties": {} })
}

fn play_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "seconds": { "type": "number", "description": "0.1 to 30 (3 if not given)" },
            "hold": { "type": "array", "items": { "type": "string" }, "description": "Keys held: W, A, S, D, Space, Shift, E..." },
        },
    })
}

fn picture_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "of": { "type": "string", "description": "A thing's id, or scene" },
            "width": { "type": "integer" },
            "height": { "type": "integer" },
            "save_to": { "type": "string" },
        },
    })
}

fn editor_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "mode": { "type": "string", "enum": Mode::ALL.map(|m| m.label()) },
            "save_to": { "type": "string" },
        },
    })
}

/// Every field of every behaviour, as text, while playing.
fn field_values(app: &EditorApp, game: &tf_logic::Game) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (key, list) in &app.logic.behaviours {
        for (bi, b) in list.iter().enumerate() {
            for f in &b.fields {
                if let Some(v) = game.field_value(key, bi, &f.name) {
                    out.push((format!("{} > {} > {}", key, b.name, f.name), v.text()));
                }
            }
        }
    }
    out
}

fn round(v: Vec3) -> Json {
    let r = |x: f32| (f64::from(x) * 100.0).round() / 100.0;
    json!([r(v.x), r(v.y), r(v.z)])
}

fn play_test(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let seconds = args["seconds"].as_f64().unwrap_or(3.0) as f32;
    if !(0.1..=30.0).contains(&seconds) {
        return Err("seconds is 0.1 to 30.".into());
    }
    let hold: Vec<String> = args["hold"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|k| k.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if crate::csharp_ui::has_scripts(&app.logic.behaviours) {
        return Err("These rules have C# scripts, which need .NET and the editor's Play button. play_test plays rules made of boxes.".into());
    }
    if app.playing() {
        return Err("The game is already playing.".into());
    }
    if !app.can_play() {
        app.set_mode(Mode::Scene);
    }
    app.begin_play_with(None);
    if !app.playing() {
        return Err(app.message.clone());
    }
    let held = |k: &str| hold.iter().any(|h| h.eq_ignore_ascii_case(k));
    let axis = |a: &str, b: &str| f32::from(u8::from(held(a))) - f32::from(u8::from(held(b)));
    let actions = tf_play::Actions {
        moving: Vec2::new(axis("D", "A"), axis("W", "S")),
        jump: held("Space"),
        run: held("Shift"),
        ..Default::default()
    };
    let presses: Vec<tf_logic::KeyChange> = hold
        .iter()
        .map(|k| tf_logic::KeyChange::Pressed(k.clone()))
        .collect();
    let (mut printed, mut problems, mut stopped_by) = (Vec::new(), Vec::new(), None);
    let (start, before) = {
        let s = app.play.session.as_ref().expect("playing");
        (s.game.world.player_position(), field_values(app, &s.game))
    };
    let frames = (seconds * 60.0).round() as u32;
    let doc = app.game_ui.doc.clone();
    let mut ran = 0.0_f32;
    for i in 0..frames {
        let s = app.play.session.as_mut().expect("playing");
        let f = s
            .game
            .frame(1.0 / 60.0, &actions, if i == 0 { &presses } else { &[] });
        ran += 1.0 / 60.0;
        for c in s.game.take_screen_changes() {
            match c {
                tf_logic::ScreenChange::Show(n) => _ = s.ui.show(&doc, &n),
                tf_logic::ScreenChange::Hide(n) => _ = s.ui.hide(&doc, &n),
            }
        }
        printed.extend(s.game.take_printed());
        problems.extend(f.problems.iter().map(|p| p.message()));
        if let Some(e) = f.error {
            stopped_by = Some(e.line());
            break;
        }
        if s.game.stop_requested() {
            stopped_by = Some("The rules stopped the game (Stop play).".into());
            break;
        }
    }
    let s = app.play.session.as_ref().expect("playing");
    let end = s.game.world.player_position();
    let after = field_values(app, &s.game);
    let changed: Vec<Json> = after
        .iter()
        .filter(|(k, v)| {
            before
                .iter()
                .find(|(bk, _)| bk == k)
                .is_none_or(|(_, bv)| bv != v)
        })
        .map(|(k, v)| {
            let was = before
                .iter()
                .find(|(bk, _)| bk == k)
                .map(|(_, bv)| bv.clone());
            json!({ "value": k, "was": was, "now": v })
        })
        .collect();
    let screens: Vec<String> =
        s.ui.shown()
            .iter()
            .filter_map(|&i| doc.screens.get(i).map(|x| x.name.clone()))
            .collect();
    app.stop_play(None);
    printed.truncate(40);
    Ok(json!({
        "played_seconds": (f64::from(ran) * 100.0).round() / 100.0,
        "player": { "from": round(start), "to": round(end), "moved_m": (f64::from(start.distance(end)) * 100.0).round() / 100.0 },
        "values_changed": changed,
        "screens_shown_at_end": screens,
        "printed": printed,
        "problems": problems,
        "stopped_by_mistake": stopped_by,
    }))
}

fn check_scene(app: &mut EditorApp, _: &Json) -> Result<Json, String> {
    let screens: Vec<Json> = app
        .game_ui_issues()
        .into_iter()
        .map(|i| json!({ "screen": app.game_ui.doc.screens.get(i.screen).map(|s| s.name.clone()), "problem": i.message }))
        .collect();
    let all = &app.logic.behaviours;
    let mut rules = Vec::new();
    for (key, list) in all {
        for b in list.iter().filter(|b| b.script.is_none()) {
            for i in tf_logic::check(b)
                .into_iter()
                .chain(tf_logic::scene_issues(all, b))
            {
                rules.push(json!({ "rules_key": key, "behaviour": b.name, "box": i.node.map(|n| n.0), "problem": i.message }));
            }
        }
    }
    Ok(
        json!({ "screens": screens, "rules": rules, "all_clear": screens.is_empty() && rules.is_empty() }),
    )
}

/// The graphics card, found once and kept for the whole run (a static, so
/// it is never dropped while threads end). None when the computer has none.
static GPU: OnceLock<Option<(wgpu::Device, wgpu::Queue)>> = OnceLock::new();

/// The open window's graphics card, when the connector works in a window:
/// its 3D view's renderer lives there, so pictures must be drawn there too.
pub static WINDOW_GPU: OnceLock<(wgpu::Device, wgpu::Queue)> = OnceLock::new();

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    if let Some(g) = WINDOW_GPU.get() {
        return Some(g.clone());
    }
    GPU.get_or_init(|| {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        pollster::block_on(adapter.request_device(&Default::default())).ok()
    })
    .clone()
}

/// PNG bytes of an RGBA or RGB picture.
fn png(img: image::DynamicImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// The answer for a picture: MCP gives it to the agent as an image.
fn picture_answer(bytes: Vec<u8>, args: &Json, about: Json) -> Result<Json, String> {
    let mut saved = None;
    if let Some(path) = args["save_to"].as_str() {
        let p = std::path::Path::new(path);
        if p.extension().is_none_or(|e| !e.eq_ignore_ascii_case("png")) {
            return Err("save_to is a .png file.".into());
        }
        std::fs::write(p, &bytes).map_err(|e| format!("Couldn't save {path}: {e}."))?;
        saved = Some(path.to_string());
    }
    Ok(json!({ "png_base64": super::base64(&bytes), "about": about, "saved_to": saved }))
}

fn take_picture(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let w = args["width"].as_u64().unwrap_or(960).clamp(64, 2048) as u32;
    let h = args["height"].as_u64().unwrap_or(540).clamp(64, 2048) as u32;
    let (device, queue) = gpu().ok_or("This computer has no graphics card that Terra Forge can draw with, so there is no picture.")?;
    let camera = app.camera.clone();
    match args["of"].as_str() {
        None => {}
        Some("scene") => app.frame_terrain(),
        Some(id) => {
            let t = parse_thing(app, id)?;
            let p = app
                .thing_place(t)
                .ok_or("That thing has no place in the world.")?;
            let r = Vec3::splat(1.5) * p.size.max_element().max(1.0);
            app.camera.frame(p.position - r, p.position + r);
        }
    }
    let aspect = w as f32 / h as f32;
    let mut frame = app.scene_frame(
        &app.camera,
        &app.shown_weather(),
        app.shown_clock(),
        aspect,
        false,
    );
    frame.picture_height = h;
    app.camera = camera;
    let placement = app.character_placement();
    app.upload_scene(&device, &queue, &frame, placement);
    let renderer = app.renderer.as_mut().expect("made by upload_scene");
    let parts = DrawParts {
        previews: false,
        ..DrawParts::VIEW
    };
    let img = renderer.render_offscreen(&device, &queue, &frame, (w, h), parts, None)?;
    let rgba = image::RgbaImage::from_raw(img.width, img.height, img.rgba)
        .ok_or("The picture came back the wrong size.")?;
    let bytes = png(image::DynamicImage::ImageRgba8(rgba))?;
    picture_answer(
        bytes,
        args,
        json!({ "of": args["of"], "width": w, "height": h }),
    )
}

fn picture_of_editor(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let mode = match args["mode"].as_str() {
        None => app.mode,
        Some(m) => *Mode::ALL
            .iter()
            .find(|x| x.label().eq_ignore_ascii_case(m.trim()))
            .ok_or(format!("There is no mode called {m:?}."))?,
    };
    let was = app.mode;
    app.set_mode(mode);
    let img = crate::scene_groups::picture::render_rgb(app, eframe::egui::vec2(1600.0, 900.0));
    app.set_mode(was);
    let bytes = png(image::DynamicImage::ImageRgb8(img))?;
    picture_answer(
        bytes,
        args,
        json!({ "mode": mode.label(), "note": "The 3D view is empty in this picture." }),
    )
}
