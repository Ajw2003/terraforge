//! The "where you left off" note. Written when TerraForge closes, shown as
//! a card when it opens, so nothing about the last session has to be
//! remembered.

use crate::guide::RunningGuide;
use crate::layout::Mode;
use serde::{Deserialize, Serialize};

/// How many recent changes the note keeps.
pub const RECENT_COUNT: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LeftOff {
    pub mode: Mode,
    pub guide: Option<RunningGuide>,
    /// Names of the last changes, newest first.
    pub recent: Vec<String>,
    /// A line the user writes for themselves, such as "next: paint the riverbank".
    pub note: String,
    /// The scene file that was open.
    pub scene: Option<std::path::PathBuf>,
    /// The autosave that holds changes made after the scene was last saved.
    pub unsaved: Option<std::path::PathBuf>,
}

impl LeftOff {
    /// True when there is anything worth showing on the card.
    pub fn has_content(&self) -> bool {
        self.guide.is_some()
            || !self.recent.is_empty()
            || !self.note.trim().is_empty()
            || self.scene_to_open().is_some()
    }

    /// The file "Continue" opens: the autosave with unsaved changes if it
    /// is still there, else the saved scene.
    pub fn scene_to_open(&self) -> Option<&std::path::Path> {
        self.unsaved
            .as_deref()
            .filter(|p| p.exists())
            .or(self.scene.as_deref().filter(|p| p.exists()))
    }

    /// Plain lines for the card, in a fixed order: scene, mode, guide, changes.
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(open) = self.scene_to_open() {
            let name = self
                .scene
                .as_deref()
                .and_then(|p| p.file_stem())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Untitled scene".into());
            if self.unsaved.as_deref() == Some(open) {
                out.push(format!(
                    "Scene: {name}, with changes that were not saved (kept in its autosave)"
                ));
            } else {
                out.push(format!("Scene: {name}"));
            }
        }
        out.push(format!("Mode: {}", self.mode.label()));
        if let Some(g) = &self.guide
            && let Some(def) = g.def()
            && let Some(step) = def.steps.get(g.step)
        {
            out.push(format!(
                "Guide: {}, step {} of {}: {}",
                def.title,
                g.step + 1,
                def.steps.len(),
                step.name
            ));
        }
        if !self.recent.is_empty() {
            out.push(format!("Last changes: {}", self.recent.join(", ")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::NEW_TERRAIN;

    #[test]
    fn empty_note_has_no_content() {
        assert!(!LeftOff::default().has_content());
        let blank = LeftOff {
            note: "   ".into(),
            ..Default::default()
        };
        assert!(!blank.has_content());
    }

    #[test]
    fn lines_name_the_mode_guide_step_and_changes() {
        let mut g = RunningGuide::start(&NEW_TERRAIN);
        g.next();
        let lo = LeftOff {
            mode: Mode::Terrain,
            guide: Some(g),
            recent: vec!["Raise".into(), "Smooth".into()],
            note: String::new(),
            ..Default::default()
        };
        assert!(lo.has_content());
        assert_eq!(
            lo.lines(),
            vec![
                "Mode: Terrain".to_string(),
                "Guide: Make a new terrain, step 2 of 4: Start flat or with hills".to_string(),
                "Last changes: Raise, Smooth".to_string(),
            ]
        );
    }

    #[test]
    fn the_scene_comes_first_and_unsaved_changes_win() {
        let dir = std::env::temp_dir().join(format!("tf_left_off_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let scene = dir.join("Valley.tfscene");
        let auto = dir.join("autosave_Valley.tfscene");
        let mut lo = LeftOff {
            scene: Some(scene.clone()),
            unsaved: Some(auto.clone()),
            ..Default::default()
        };
        // Neither file is there: nothing to open.
        assert!(!lo.has_content());
        std::fs::write(&scene, b"x").unwrap();
        assert_eq!(lo.scene_to_open(), Some(scene.as_path()));
        assert_eq!(lo.lines()[0], "Scene: Valley");
        std::fs::write(&auto, b"x").unwrap();
        assert_eq!(lo.scene_to_open(), Some(auto.as_path()));
        assert!(lo.lines()[0].contains("not saved"));
        lo.unsaved = None;
        assert_eq!(lo.scene_to_open(), Some(scene.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
