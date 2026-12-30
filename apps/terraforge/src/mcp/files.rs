//! History and files: undo, redo, the list of steps, and saving, opening
//! and starting scenes. The agent's first save over a scene file keeps the
//! file as it was beside it, as `name.before-ai.tfscene` (the owner's pick,
//! docs/design/2026-12-30-mcp-connector-design.md).

use super::Tool;
use crate::app::EditorApp;
use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const TOOLS: [Tool; 6] = [
    Tool {
        name: "undo",
        note: "Take back the newest step, as Ctrl+Z does: yours or one made in the editor. \
Gives back what was undone and the steps now in History.",
        args: no_args,
        call: undo,
    },
    Tool {
        name: "redo",
        note: "Do again the step undo took back, as Ctrl+Y does.",
        args: no_args,
        call: redo,
    },
    Tool {
        name: "history",
        note: "The steps in History, newest first, and the steps redo can bring back. Your \
steps start with AI.",
        args: no_args,
        call: history,
    },
    Tool {
        name: "save_scene",
        note: "Save the scene to its file, or to `path` (a .tfscene file). The first time a \
file is saved over, the file as it was is kept beside it as name.before-ai.tfscene, so \
nothing the owner made is lost.",
        args: path_arg,
        call: save_scene,
    },
    Tool {
        name: "open_scene",
        note: "Open a .tfscene file in place of this scene. Changes not saved yet go to the \
editor's autosave folder first, so they aren't lost. History starts fresh.",
        args: path_arg,
        call: open_scene,
    },
    Tool {
        name: "new_scene",
        note: "Start a new scene with hills and a walking player. Changes not saved yet go to \
the autosave folder first.",
        args: no_args,
        call: new_scene,
    },
];

fn no_args() -> Json {
    json!({ "type": "object", "properties": {} })
}

fn path_arg() -> Json {
    json!({
        "type": "object",
        "properties": { "path": { "type": "string", "description": "A .tfscene file" } },
    })
}

fn steps(app: &EditorApp) -> Json {
    json!({
        "history": app.history.recent().take(20).collect::<Vec<_>>(),
        "can_redo": app.history.upcoming().take(20).collect::<Vec<_>>(),
    })
}

fn undo(app: &mut EditorApp, _: &Json) -> Result<Json, String> {
    if !app.history.can_undo() {
        return Err("There is nothing to undo.".into());
    }
    app.undo();
    Ok(json!({ "done": app.message, "steps": steps(app) }))
}

fn redo(app: &mut EditorApp, _: &Json) -> Result<Json, String> {
    if !app.history.can_redo() {
        return Err("There is nothing to redo.".into());
    }
    app.redo();
    Ok(json!({ "done": app.message, "steps": steps(app) }))
}

fn history(app: &mut EditorApp, _: &Json) -> Result<Json, String> {
    Ok(steps(app))
}

fn scene_path(args: &Json) -> Option<Result<PathBuf, String>> {
    let p = PathBuf::from(args.get("path")?.as_str()?);
    Some(if crate::project::is_scene_file(&p) {
        Ok(p)
    } else {
        Err(format!("{} is not a .tfscene file.", p.display()))
    })
}

thread_local! {
    /// Scene files backed up in this run, so a backup keeps the owner's
    /// file and not the agent's own earlier save.
    static BACKED_UP: RefCell<BTreeSet<PathBuf>> = const { RefCell::new(BTreeSet::new()) };
}

/// `name.before-ai.tfscene` beside `path`.
pub fn backup_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!("{stem}.before-ai.{}", crate::project::EXTENSION))
}

fn save_scene(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let path = match scene_path(args) {
        Some(p) => p?,
        None => app
            .project
            .path
            .clone()
            .ok_or("This scene has never been saved: give a path ending in .tfscene.")?,
    };
    let mut backup = None;
    if path.exists() && !BACKED_UP.with(|b| b.borrow().contains(&path)) {
        let to = backup_path(&path);
        std::fs::copy(&path, &to).map_err(|e| {
            format!(
                "Didn't save: couldn't keep the old file as {}: {e}.",
                to.display()
            )
        })?;
        backup = Some(to);
    }
    BACKED_UP.with(|b| b.borrow_mut().insert(path.clone()));
    if !app.save_scene_to(&path) {
        return Err(app.message.clone());
    }
    Ok(json!({
        "saved": path.display().to_string(),
        "old_file_kept_as": backup.map(|b| b.display().to_string()),
    }))
}

fn open_scene(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let path = scene_path(args).ok_or("Give the path of a .tfscene file.")??;
    if !app.open_scene(&path) {
        return Err(app.message.clone());
    }
    Ok(json!({ "opened": path.display().to_string(), "note": app.message }))
}

fn new_scene(app: &mut EditorApp, _: &Json) -> Result<Json, String> {
    app.new_scene();
    Ok(json!({ "done": app.message }))
}
