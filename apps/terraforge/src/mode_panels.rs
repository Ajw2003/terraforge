//! Which regions and File menu items each mode shows.
//!
//! Every mode declares the regions it needs in [`Mode::panels`]. A region a
//! mode does not use is left out, and the Viewport and Inspector grow into
//! its space. Regions never swap places: the Tool shelf is always at the left
//! edge, the Timeline always at the bottom, and so on.
//!
//! The Top bar, the tool options strip, the Viewport, the Inspector and the
//! Status bar are always shown, so they are not in [`Panels`].
//!
//! Settings > "Show every panel in every mode" turns all of this off and
//! shows every region, for people who prefer a layout that never changes.
//! A guide started from Help > Guides always shows, whatever the mode, and
//! so do the Glossary and the Keyboard shortcuts list once opened.
//!
//! Focus mode (help/mod.rs) then narrows what [`EditorApp::shown_panels`]
//! gives down to one region; the layout asks [`EditorApp::visible_regions`].
//!
//! To add a mode: add its row to [`Mode::panels`] and, for its File menu
//! items, list the mode in their [`EditorApp::file_menu_shows`] call. The
//! tests below check that a mode with more than one tool shows the Tool shelf.

use crate::app::EditorApp;
use crate::layout::Mode;

/// The regions that can be left out. `true` means the mode shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panels {
    /// The Tool shelf at the left edge.
    pub tool_shelf: bool,
    /// The top of the left column: the Scene list, or the In the scene list in Model mode.
    pub scene_list: bool,
    /// The bottom of the left column: the Library, or the material and texture
    /// lists in Materials mode.
    pub library: bool,
    /// The Guide at the foot of the left column, also called the Help slot. A running
    /// guide, the Glossary and the Keyboard shortcuts list always show it.
    pub guide: bool,
    /// The Timeline above the Status bar.
    pub timeline: bool,
}

impl Panels {
    /// Every region, as with Settings > "Show every panel in every mode".
    pub const EVERY: Panels = Panels {
        tool_shelf: true,
        scene_list: true,
        library: true,
        guide: true,
        timeline: true,
    };

    /// Only the regions every mode has.
    pub const NONE: Panels = Panels {
        tool_shelf: false,
        scene_list: false,
        library: false,
        guide: false,
        timeline: false,
    };

    /// Whether the left column has anything to show.
    pub fn left_column(self) -> bool {
        self.scene_list || self.library
    }
}

impl Mode {
    /// The regions this mode needs. One row per mode.
    pub fn panels(self) -> Panels {
        let none = Panels::NONE;
        match self {
            // Pick items in the scene, and drag models in from the Library.
            Self::Scene => Panels {
                tool_shelf: true,
                scene_list: true,
                library: true,
                ..none
            },
            // Lakes and rivers are picked in the Scene list.
            Self::Terrain => Panels {
                tool_shelf: true,
                scene_list: true,
                ..none
            },
            // The model list sits where the Scene list is.
            Self::Model => Panels {
                tool_shelf: true,
                scene_list: true,
                ..none
            },
            // Scatter picks its objects from the Library.
            Self::PaintScatter => Panels {
                tool_shelf: true,
                library: true,
                ..none
            },
            // Node shelf, and the material and texture lists in the Library region.
            Self::Materials => Panels {
                tool_shelf: true,
                library: true,
                ..none
            },
            // Everything is in the Inspector.
            Self::SkyWeather => none,
            // The rigging steps are in the Guide.
            Self::Characters => Panels {
                tool_shelf: true,
                guide: true,
                ..none
            },
            // Presets and emitters are in the Inspector.
            Self::Effects => none,
            // Saved sounds are listed in the Library region.
            Self::Sound => Panels {
                library: true,
                ..none
            },
            Self::Animate => Panels {
                tool_shelf: true,
                timeline: true,
                ..none
            },
            // Behaviours and the boxes to add are in the Library region.
            Self::Logic => Panels {
                library: true,
                ..none
            },
            // Screens, their elements and the Add list are in the Library region.
            Self::GameUi => Panels {
                library: true,
                ..none
            },
        }
    }
}

impl EditorApp {
    /// The regions shown right now.
    pub fn shown_panels(&self) -> Panels {
        let mut panels = if self.settings.show_every_panel {
            Panels::EVERY
        } else {
            self.mode.panels()
        };
        if self.guide.is_some()
            || self.guides.picker_open
            || self.guides.list_open
            || self.help.glossary_open
            || self.help.keys_open
            || self.help.whats_new_open
            || self.help.performance_open
        {
            panels.guide = true;
        }
        // Regions hidden from the Window menu.
        let hide = &self.layout_state.sizes;
        if hide.hide_tool_shelf {
            panels.tool_shelf = false;
        }
        if hide.hide_left {
            panels.scene_list = false;
            panels.library = false;
        }
        if hide.hide_timeline {
            panels.timeline = false;
        }
        panels
    }

    /// Whether a File menu item for these modes shows now.
    pub fn file_menu_shows(&self, modes: &[Mode]) -> bool {
        self.settings.show_every_panel || modes.contains(&self.mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mode_with_tools_shows_the_tool_shelf() {
        for mode in Mode::ALL {
            if mode.tools().len() > 1 {
                assert!(mode.panels().tool_shelf, "{} hides its tools", mode.label());
            }
        }
    }

    #[test]
    fn only_animate_shows_the_timeline() {
        for mode in Mode::ALL {
            assert_eq!(mode.panels().timeline, mode == Mode::Animate);
        }
    }

    #[test]
    fn every_panel_covers_every_region() {
        let e = Panels::EVERY;
        assert!(e.tool_shelf && e.scene_list && e.library && e.guide && e.timeline);
        assert!(e.left_column());
        assert!(!Mode::SkyWeather.panels().left_column());
    }
}
