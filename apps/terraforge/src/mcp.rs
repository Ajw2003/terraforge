//! The MCP connector: `terraforge --mcp [scene.tfscene]` lets an AI app
//! (Claude Desktop, Claude Code or any app that speaks MCP) read and build
//! a scene with tools. It speaks JSON-RPC 2.0, one message a line, on
//! stdin and stdout, as MCP's stdio transport asks, so stdout carries
//! nothing else.
//!
//! This is way B of the design (docs/design/2026-12-30-mcp-connector-design.md):
//! the editor with no window, opening the scene file itself. Tools call
//! the same `EditorApp` code the buttons call, so an agent can do nothing
//! the editor can't. docs/MCP.md says how to add it to an AI app.

mod build;
mod files;
mod learn;
pub mod live;
mod logic;
mod look;
mod play;
#[cfg(test)]
mod tests;
mod world;

use crate::app::EditorApp;
use serde_json::{Value as Json, json};
use std::io::{BufRead, Write};
use std::path::Path;

/// MCP versions this connector speaks, newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// What the agent reads first, before any tool.
const INSTRUCTIONS: &str = "Terra Forge is a game engine made to be easy to learn. \
Its manual is readable as resources (terraforge://docs/...), and find_guide and \
explain_word teach in its own words. Look before you change: scene_overview lists everything in the scene, get_thing tells \
one thing in full. Every change is one undo step, marked AI in History; undo \
takes it back. Nothing reaches the scene file until save_scene. Things are named by ids like model:3, object:7, sound:2, group:4 \
and player. Positions are metres, x and z across the ground, y up.";

/// One tool the agent can call.
pub struct Tool {
    pub name: &'static str,
    /// What the agent reads to decide when to use it, like a hover note.
    pub note: &'static str,
    /// The JSON Schema of its arguments.
    pub args: fn() -> Json,
    pub call: fn(&mut EditorApp, &Json) -> Result<Json, String>,
}

/// Every tool, in the order the agent sees them.
pub fn tools() -> Vec<Tool> {
    look::TOOLS
        .into_iter()
        .chain(build::TOOLS)
        .chain(world::TOOLS)
        .chain(logic::TOOLS)
        .chain(play::TOOLS)
        .chain(learn::TOOLS)
        .chain(files::TOOLS)
        .collect()
}

/// The window's graphics card, kept the first time the 3D view draws, for
/// the connector's pictures in a window (way A).
pub fn remember_window_gpu(device: &tf_render::wgpu::Device, queue: &tf_render::wgpu::Queue) {
    let _ = play::WINDOW_GPU.set((device.clone(), queue.clone()));
}

/// Run a changing tool so it is one History step, called "AI: {label}",
/// however many steps the editor code it calls records.
pub fn as_one_step(
    app: &mut EditorApp,
    label: &str,
    f: impl FnOnce(&mut EditorApp) -> Result<Json, String>,
) -> Result<Json, String> {
    let since = app.history.newest_id();
    let out = f(app);
    if app.history.join_since(since, format!("AI: {label}")) {
        // The status line says what the agent did, as it does for a person.
        app.message = format!("AI: {label}. Ctrl+Z undoes it.");
    }
    out
}

/// A spot from `[x, z]` (standing on the ground there) or `[x, y, z]`.
pub fn read_spot(app: &EditorApp, v: &Json) -> Result<tf_core::glam::Vec3, String> {
    let n: Vec<f32> = v
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_f64().map(|x| x as f32))
                .collect()
        })
        .unwrap_or_default();
    match n[..] {
        [x, z] => Ok(tf_core::glam::Vec3::new(x, app.terrain.sample(x, z), z)),
        [x, y, z] => Ok(tf_core::glam::Vec3::new(x, y, z)),
        _ => Err(format!(
            "{v} is not a spot: give [x, z] to stand on the ground, or [x, y, z]."
        )),
    }
}

/// The editor with no window, as the editor starts: same folders for
/// materials, models and prefabs, and a new scene or the one given.
pub fn headless(work_dir: std::path::PathBuf, scene: Option<&Path>) -> Result<EditorApp, String> {
    let mut app = EditorApp::start(
        work_dir,
        Default::default(),
        Default::default(),
        Default::default(),
        None,
    );
    tf_logic::player_code::add_to(&mut app.logic.behaviours);
    app.logic.after_load();
    if let Some(path) = scene
        && !app.open_scene(path)
    {
        return Err(app.message.clone());
    }
    Ok(app)
}

/// Run the connector until the AI app closes stdin. Returns the exit code.
pub fn run(scene: Option<&Path>) -> i32 {
    crate::start_folder::use_documents_when_packaged();
    if let Some(dir) = windows_work_dir() {
        std::env::set_current_dir(dir).ok();
    }
    let work_dir = std::env::current_dir().unwrap_or_default();
    // An editor window with Settings > AI agents on: work in it (way A).
    if let Some(editor) = live::join(&work_dir) {
        if scene.is_some() {
            eprintln!(
                "A Terra Forge window is open, so the agent works in its scene, not the file given."
            );
        }
        return live::pipe(editor);
    }
    let mut app = match headless(work_dir, scene) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let tools = tools();
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer(&mut app, &tools, &line) {
            // A closed stdout means the AI app has gone.
            if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
    0
}

/// On Windows an AI app starts the connector in a folder of its own, but the
/// editor's shortcuts start in Documents\TerraForge, where the materials,
/// models and prefabs are. Use that folder when it is there, except in a
/// build made with cargo (its program sits in a `target` folder).
fn windows_work_dir() -> Option<std::path::PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    if exe.components().any(|c| c.as_os_str() == "target") {
        return None;
    }
    // shortcut: a Documents folder moved somewhere else is missed; then
    // the AI app's own folder is used, as on the other systems.
    ["OneDrive", "USERPROFILE"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|home| {
            std::path::PathBuf::from(home)
                .join("Documents")
                .join("TerraForge")
        })
        .find(|d| d.is_dir())
}

/// The reply to one line from the AI app, or None for a notification.
pub fn answer(app: &mut EditorApp, tools: &[Tool], line: &str) -> Option<Json> {
    let msg: Json = match serde_json::from_str(line) {
        Ok(m) => m,
        Err(e) => return Some(error(Json::Null, -32700, &format!("Not JSON: {e}"))),
    };
    // A message with no id is a notification: it gets no reply.
    let id = msg.get("id")?.clone();
    let method = msg.get("method").and_then(Json::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Json::Null);
    let result = match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or("");
            let version = VERSIONS
                .iter()
                .find(|v| **v == asked)
                .unwrap_or(&VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {}, "resources": {} },
                "serverInfo": { "name": "terraforge", "version": crate::updater::CURRENT_VERSION },
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "resources/list" => json!({
            "resources": learn::DOCS.iter().map(|(name, _)| json!({
                "uri": format!("terraforge://docs/{name}"),
                "name": name,
                "description": "A page of the Terra Forge manual",
                "mimeType": "text/markdown",
            })).collect::<Vec<_>>()
        }),
        "resources/read" => {
            let uri = params["uri"].as_str().unwrap_or("");
            let Some((_, text)) = uri
                .strip_prefix("terraforge://docs/")
                .and_then(|n| learn::DOCS.iter().find(|(name, _)| *name == n))
            else {
                return Some(error(id, -32002, &format!("There is no page {uri:?}.")));
            };
            json!({ "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": text }] })
        }
        "tools/list" => json!({
            "tools": tools.iter().map(|t| json!({
                "name": t.name,
                "description": t.note,
                "inputSchema": (t.args)(),
            })).collect::<Vec<_>>()
        }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            let Some(tool) = tools.iter().find(|t| t.name == name) else {
                return Some(error(
                    id,
                    -32602,
                    &format!("There is no tool named {name:?}."),
                ));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            // A tool's mistake goes back to the agent as text it can read
            // and fix, as MCP asks, not as a protocol error.
            let mut content = Vec::new();
            let (text, is_error) = match (tool.call)(app, &args) {
                Ok(mut v) => {
                    // A picture goes to the agent as an image, not as text.
                    if let Some(png) = v.as_object_mut().and_then(|o| o.remove("png_base64")) {
                        content
                            .push(json!({ "type": "image", "data": png, "mimeType": "image/png" }));
                    }
                    (serde_json::to_string_pretty(&v).unwrap_or_default(), false)
                }
                Err(e) => (e, true),
            };
            content.insert(0, json!({ "type": "text", "text": text }));
            json!({ "content": content, "isError": is_error })
        }
        _ => return Some(error(id, -32601, &format!("Unknown method {method:?}."))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// Standard base64 with padding, for pictures in MCP answers.
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = u32::from(c[0]) << 16
            | u32::from(*c.get(1).unwrap_or(&0)) << 8
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn error(id: Json, code: i64, message: &str) -> Json {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}
