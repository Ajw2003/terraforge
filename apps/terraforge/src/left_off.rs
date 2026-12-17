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
}

impl LeftOff {
    /// True when there is anything worth showing on the card.
    pub fn has_content(&self) -> bool {
        self.guide.is_some() || !self.recent.is_empty() || !self.note.trim().is_empty()
    }

    /// Plain lines for the card, in a fixed order: mode, guide, changes.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!("Mode: {}", self.mode.label())];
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
}
