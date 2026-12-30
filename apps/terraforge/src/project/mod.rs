//! Saving and opening whole scenes, autosave and Ctrl+S.
//!
//! A scene is one `.tfscene` file (see `file.rs`) holding a section for each
//! part of the editor (see `sections.rs`). docs/PROJECT-FILES.md explains
//! the format and how a new feature adds itself.

mod file;
mod sections;
#[cfg(test)]
mod tests;

pub use file::SceneFile;
pub use sections::SECTIONS;

use crate::app::EditorApp;
use crate::history::{Changed, History};
use sections::{In, Out};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// File extension of scene files.
pub const EXTENSION: &str = "tfscene";
/// Folder (in the folder TerraForge starts in) that autosaves go to.
pub const AUTOSAVE_DIR: &str = "autosave";
/// Autosave waits this long after the mouse is let go, so it never lands
/// in the middle of a stroke.
const SETTLE: Duration = Duration::from_millis(400);

/// About the file itself: the `scene/info.json` entry.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    /// TerraForge version that saved it.
    pub saved_by: String,
    /// Section keys the saving TerraForge knew.
    pub sections: Vec<String>,
    /// For an autosave: the scene file it is a copy of, so opening the
    /// autosave and pressing Ctrl+S saves over the scene, not the copy.
    pub copy_of: Option<PathBuf>,
    /// True for an autosave, also one of a scene that was never saved.
    pub autosave: bool,
}

/// The scene the editor had open while Load scene plays other levels in
/// its place: put back, with its history, when play stops.
pub struct Home {
    file: SceneFile,
    history: History,
    saved_state: u64,
    autosaved_state: u64,
    changed_at: Option<Instant>,
    last_save: Option<Instant>,
}

impl Home {
    /// The scene as it was, for a Load scene that names it.
    pub fn file(&self) -> &SceneFile {
        &self.file
    }
}

/// The scene file the editor is working on and its save state.
pub struct ProjectState {
    /// Where Ctrl+S saves. None until the scene is first saved.
    pub path: Option<PathBuf>,
    /// The folder TerraForge started in; autosaves go in `autosave/` here.
    pub work_dir: PathBuf,
    /// `History::state` when the scene was last saved or opened.
    saved_state: u64,
    /// `History::state` at the last autosave.
    autosaved_state: u64,
    pub last_save: Option<Instant>,
    pub last_autosave: Option<(Instant, PathBuf)>,
    /// When the scene last changed after being saved, to time autosave.
    changed_at: Option<Instant>,
    /// Entries from sections this TerraForge does not know (a newer
    /// version wrote them). Kept so saving again does not lose them.
    unknown: BTreeMap<String, Vec<u8>>,
    /// The window title last set, to set it only when it changes.
    title: String,
}

impl ProjectState {
    pub fn new(work_dir: PathBuf) -> Self {
        Self {
            path: None,
            work_dir,
            saved_state: 0,
            autosaved_state: 0,
            last_save: None,
            last_autosave: None,
            changed_at: None,
            unknown: BTreeMap::new(),
            title: String::new(),
        }
    }

    /// The scene's name: its file name, or "Untitled scene".
    pub fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled scene".into())
    }

    /// Where this scene's autosave goes.
    pub fn autosave_path(&self) -> PathBuf {
        let stem = self
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into());
        self.work_dir
            .join(AUTOSAVE_DIR)
            .join(format!("{stem}.{EXTENSION}"))
    }
}

/// How the scene stands against its file, for the top bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveState {
    /// Nothing changed since it was saved or opened.
    Saved,
    /// Changed since the last save.
    Changed,
}

impl EditorApp {
    pub fn save_state(&self) -> SaveState {
        if self.history.state() == self.project.saved_state {
            SaveState::Saved
        } else {
            SaveState::Changed
        }
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.save_state() == SaveState::Changed
    }

    /// The whole scene as a file. `autosave` is `Some(the scene's own file)`
    /// for an autosave copy (`Some(None)` when the scene was never saved).
    pub fn scene_file(&self, autosave: Option<Option<&Path>>) -> Result<SceneFile, String> {
        let mut file = SceneFile {
            entries: self.project.unknown.clone(),
        };
        for s in SECTIONS {
            // Drop what this section wrote before, in case it writes less now.
            file.entries
                .retain(|k, _| !k.starts_with(&format!("{}/", s.key)));
            let mut out = Out {
                file: &mut file,
                key: s.key,
            };
            (s.save)(self, &mut out).map_err(|e| format!("Could not save {}: {e}", s.what))?;
        }
        let info = Info {
            saved_by: format!("TerraForge {}", env!("CARGO_PKG_VERSION")),
            sections: SECTIONS.iter().map(|s| s.key.to_string()).collect(),
            copy_of: autosave.flatten().map(Path::to_path_buf),
            autosave: autosave.is_some(),
        };
        file.put(
            "scene/info.json",
            serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?,
        );
        Ok(file)
    }

    /// Ctrl+S: save to the scene's file, or ask where the first time.
    pub fn save_scene(&mut self) {
        match self.project.path.clone() {
            Some(path) => {
                self.save_scene_to(&path);
            }
            None => self.save_scene_as(),
        }
    }

    /// Ask where to save, then save there. From then on Ctrl+S saves there.
    pub fn save_scene_as(&mut self) {
        let start = self
            .project
            .path
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.project.work_dir.clone());
        let Some(mut path) = crate::file_dialog::FileDialog::new()
            .set_title("Save the scene")
            .add_filter("TerraForge scene", &[EXTENSION])
            .set_directory(start)
            .set_file_name(format!("{}.{EXTENSION}", self.project.name()))
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension(EXTENSION);
        }
        self.save_scene_to(&path);
    }

    /// Save the whole scene to `path` and make it the scene's file.
    /// Returns true when it worked.
    pub fn save_scene_to(&mut self, path: &Path) -> bool {
        if self.play.home.is_some() {
            self.message = "Stop play first: another level is playing in place of your scene, and Stop puts your scene back.".into();
            return false;
        }
        self.flush_material_edits();
        self.flush_texture_edits();
        self.flush_paint_edits();
        let result = self.scene_file(None).and_then(|f| f.write(path));
        match result {
            Ok(()) => {
                self.project.path = Some(path.to_path_buf());
                self.project.saved_state = self.history.state();
                self.project.autosaved_state = self.project.saved_state;
                self.project.last_save = Some(Instant::now());
                self.project.changed_at = None;
                self.message = format!("Saved the scene to {}.", path.display());
                true
            }
            Err(e) => {
                let text = format!("Could not save the scene to {}: {e}", path.display());
                self.notices.push(text.clone());
                self.message = text;
                false
            }
        }
    }

    /// Write the autosave copy now, if anything changed since the last
    /// save or autosave. Returns where it went.
    pub fn autosave_now(&mut self) -> Option<PathBuf> {
        let state = self.history.state();
        if state == self.project.saved_state || state == self.project.autosaved_state {
            return None;
        }
        let path = self.project.autosave_path();
        let copy_of = self.project.path.clone();
        match self
            .scene_file(Some(copy_of.as_deref()))
            .and_then(|f| f.write(&path))
        {
            Ok(()) => {
                self.project.autosaved_state = state;
                self.project.last_autosave = Some((Instant::now(), path.clone()));
                Some(path)
            }
            Err(e) => {
                // Said once; the next try comes after the next change.
                self.project.autosaved_state = state;
                self.notices
                    .push(format!("Could not autosave to {}: {e}", path.display()));
                None
            }
        }
    }

    /// Runs every frame: autosave once the scene has had unsaved changes
    /// for the set number of minutes and nothing is being dragged.
    pub fn autosave_tick(&mut self, ctx: &eframe::egui::Context) {
        let minutes = self.settings.autosave_minutes;
        let state = self.history.state();
        let dirty = state != self.project.saved_state && state != self.project.autosaved_state;
        if !dirty || minutes == 0 {
            self.project.changed_at = None;
            return;
        }
        let since = *self.project.changed_at.get_or_insert_with(Instant::now);
        let due = since + Duration::from_secs(minutes as u64 * 60);
        let now = Instant::now();
        if now < due {
            // Wake up then even if nobody touches anything.
            ctx.request_repaint_after(due - now);
            return;
        }
        if self.busy_for_autosave(ctx) {
            ctx.request_repaint_after(SETTLE);
            return;
        }
        if let Some(path) = self.autosave_now() {
            self.project.changed_at = None;
            if self.message.is_empty() || self.message.starts_with("Autosaved") {
                self.message = format!("Autosaved a copy to {}.", path.display());
            }
        }
    }

    /// True while a stroke, drag or preview is under way.
    fn busy_for_autosave(&self, ctx: &eframe::egui::Context) -> bool {
        ctx.input(|i| i.pointer.any_down())
            || self.stroke.is_some()
            || self.plant_stroke.is_some()
            || self.scatter.stroke.is_some()
            || self.preview.is_some()
    }

    /// File > Open scene...
    pub fn open_scene_dialog(&mut self) {
        let start = self
            .project
            .path
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.project.work_dir.clone());
        if let Some(path) = crate::file_dialog::FileDialog::new()
            .set_title("Open a scene")
            .add_filter("TerraForge scene", &[EXTENSION])
            .set_directory(start)
            .pick_file()
        {
            self.open_scene(&path);
        }
    }

    /// File > Open an autosave...
    pub fn open_autosave_dialog(&mut self) {
        if let Some(path) = crate::file_dialog::FileDialog::new()
            .set_title("Open an autosave")
            .add_filter("TerraForge scene", &[EXTENSION])
            .set_directory(self.project.work_dir.join(AUTOSAVE_DIR))
            .pick_file()
        {
            self.open_scene(&path);
        }
    }

    /// Open a scene file, replacing the scene. Unsaved changes to the scene
    /// that was open go to its autosave first, so nothing is lost.
    pub fn open_scene(&mut self, path: &Path) -> bool {
        if self.play.home.is_some() {
            self.message = "Stop play first: another level is playing in place of your scene, and Stop puts your scene back.".into();
            return false;
        }
        let file = match SceneFile::read(path) {
            Ok(f) => f,
            Err(e) => {
                let text = format!("Could not open {}: {e}.", path.display());
                self.notices.push(text.clone());
                self.message = text;
                return false;
            }
        };
        let kept = self.keep_unsaved_before_replacing();
        let info: Info = file
            .get("scene/info.json")
            .and_then(|b| serde_json::from_slice(b).ok())
            .unwrap_or_default();
        let problems = self.load_scene_file(&file);
        let is_copy = info.autosave || info.copy_of.is_some();
        if is_copy {
            // An autosave: Ctrl+S saves over the scene it is a copy of.
            self.project.path = info.copy_of.clone();
            self.project.saved_state = u64::MAX;
        } else {
            self.project.path = Some(path.to_path_buf());
        }
        let mut msg = if is_copy {
            match &info.copy_of {
                Some(scene) => format!(
                    "Opened the autosave of {}. Ctrl+S saves it over {}.",
                    self.project.name(),
                    scene.display()
                ),
                None => "Opened the autosave. Ctrl+S asks where to save it.".to_string(),
            }
        } else {
            format!("Opened {}.", path.display())
        };
        if let Some(k) = kept {
            msg.push_str(&format!(
                " The changes to the scene you had open are in {}.",
                k.display()
            ));
        }
        if !problems.is_empty() {
            msg.push_str(&format!(
                " Some parts could not be read; the Notices list says which ({}).",
                problems.len()
            ));
        }
        self.notices.extend(problems);
        self.message = msg;
        true
    }

    /// File > New scene: a fresh terrain and empty scene. Unsaved changes
    /// go to the autosave first.
    pub fn new_scene(&mut self) {
        if self.play.home.is_some() {
            self.message = "Stop play first: another level is playing in place of your scene, and Stop puts your scene back.".into();
            return;
        }
        let kept = self.keep_unsaved_before_replacing();
        self.clear_unfinished();
        for s in SECTIONS {
            (s.reset)(self);
        }
        // A new scene's player moves by boxes, so the code can be read.
        tf_logic::player_code::add_to(&mut self.logic.behaviours);
        self.play.player.from_camera = false;
        self.logic.after_load();
        self.after_scene_replaced();
        self.project.path = None;
        self.message = match kept {
            Some(k) => format!(
                "Started a new scene. The changes to the scene you had open are in {}.",
                k.display()
            ),
            None => "Started a new scene.".into(),
        };
    }

    /// Take the scene out of the editor to play a level in its place. Its
    /// unsaved changes go to the autosave too, so closing TerraForge while a
    /// level plays loses nothing.
    pub fn take_home(&mut self) -> Result<Home, String> {
        let file = self.scene_file(None)?;
        self.keep_unsaved_before_replacing();
        Ok(Home {
            file,
            history: std::mem::take(&mut self.history),
            saved_state: self.project.saved_state,
            autosaved_state: self.project.autosaved_state,
            changed_at: self.project.changed_at,
            last_save: self.project.last_save,
        })
    }

    /// Put the scene taken by [`Self::take_home`] back, as it was.
    pub fn put_home_back(&mut self, home: Home) -> Vec<String> {
        let problems = self.load_scene_file(&home.file);
        self.history = home.history;
        self.project.saved_state = home.saved_state;
        self.project.autosaved_state = home.autosaved_state;
        self.project.changed_at = home.changed_at;
        self.project.last_save = home.last_save;
        problems
    }

    /// Before the scene is replaced: stop play, which would go on with the
    /// old scene's things, and put unsaved changes in the autosave.
    fn keep_unsaved_before_replacing(&mut self) -> Option<PathBuf> {
        if self.playing() {
            self.stop_play(None);
        }
        if self.has_unsaved_changes() {
            self.flush_material_edits();
            self.flush_texture_edits();
            self.flush_paint_edits();
            // Even if the last autosave is up to date, say where it is.
            self.autosave_now()
                .or_else(|| self.project.last_autosave.as_ref().map(|(_, p)| p.clone()))
        } else {
            None
        }
    }

    /// Put a read scene file into the editor. Every section is reset first,
    /// then each saved one is loaded. Returns problems with single parts;
    /// those parts start as in a new scene.
    pub fn load_scene_file(&mut self, file: &SceneFile) -> Vec<String> {
        self.clear_unfinished();
        for s in SECTIONS {
            (s.reset)(self);
        }
        let mut problems = Vec::new();
        for s in SECTIONS {
            if !file.has_section(s.key) {
                continue;
            }
            let i = In { file, key: s.key };
            if let Err(e) = (s.load)(self, &i) {
                (s.reset)(self);
                problems.push(format!(
                    "Could not read {} from the scene file: {e}",
                    s.what
                ));
            }
        }
        self.project.unknown = file
            .entries
            .iter()
            .filter(|(k, _)| {
                let section = k.split('/').next().unwrap_or_default();
                section != "scene" && !SECTIONS.iter().any(|s| s.key == section)
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !self.project.unknown.is_empty() {
            problems.push(
                "This scene has parts from a newer TerraForge. They are kept when you save, but not shown."
                    .into(),
            );
        }
        self.after_scene_replaced();
        problems
    }

    /// After the whole scene was swapped: a fresh history and everything
    /// worked out again, as after an undo that changed every part.
    fn after_scene_replaced(&mut self) {
        self.history = History::default();
        self.selection = Default::default();
        self.clipboard = None;
        self.select.pasting = false;
        self.tl.picked = None;
        self.tl.play.time = 0.0;
        if let crate::app::SceneItem::Water(_) = self.selected {
            self.selected = crate::app::SceneItem::Terrain;
        }
        self.after_history_step(Changed::all());
        self.project.saved_state = self.history.state();
        self.project.autosaved_state = self.project.saved_state;
        self.project.changed_at = None;
        self.project.last_save = None;
    }

    /// Keep the window title in step: scene name, and whether it is saved.
    pub fn update_title(&mut self, ctx: &eframe::egui::Context) {
        let mark = if self.has_unsaved_changes() {
            " (not saved)"
        } else {
            ""
        };
        let title = format!("{}{mark} - TerraForge", self.project.name());
        if title != self.project.title {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Title(title.clone()));
            self.project.title = title;
        }
    }

    /// A `.tfscene` file dropped onto the window is opened.
    pub fn handle_dropped_scene(&mut self, ctx: &eframe::egui::Context) {
        let path = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .find(|p| is_scene_file(p))
        });
        if let Some(p) = path {
            self.open_scene(&p);
        }
    }
}

pub fn is_scene_file(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// "just now", "3 minutes ago": for the save state's hover note.
pub fn ago(t: Instant) -> String {
    let s = t.elapsed().as_secs();
    match s {
        0..=59 => "just now".into(),
        60..=119 => "1 minute ago".into(),
        120..=3599 => format!("{} minutes ago", s / 60),
        3600..=7199 => "1 hour ago".into(),
        _ => format!("{} hours ago", s / 3600),
    }
}
