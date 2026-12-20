//! Every keyboard shortcut, in one table, for the Keyboard shortcuts panel.
//!
//! The key handlers stay where they are (app.rs, modeling/keys.rs,
//! select_tool.rs, viewport.rs, graph_view.rs...). This table describes
//! them, and the tests below check it against [`Tool::key`] so the two
//! cannot drift apart for the tool keys. When you add a shortcut, add its
//! row here too.

use crate::layout::Mode;

/// Which modes a shortcut works in.
#[derive(Clone, Copy, Debug)]
pub enum Modes {
    /// Every mode.
    Every,
    /// Only these modes.
    Only(&'static [Mode]),
    /// Every mode except these.
    AllBut(&'static [Mode]),
}

impl Modes {
    /// Whether the shortcut works in `mode`.
    pub fn has(self, mode: Mode) -> bool {
        match self {
            Self::Every => true,
            Self::Only(list) => list.contains(&mode),
            Self::AllBut(list) => !list.contains(&mode),
        }
    }
}

/// One row of the Keyboard shortcuts panel.
#[derive(Clone, Copy, Debug)]
pub struct Shortcut {
    /// The keys (or mouse buttons) as written in the app.
    pub keys: &'static str,
    /// What it does, in plain words.
    pub action: &'static str,
    pub modes: Modes,
}

const fn k(keys: &'static str, action: &'static str, modes: Modes) -> Shortcut {
    Shortcut {
        keys,
        action,
        modes,
    }
}

use Mode::*;
use Modes::{AllBut, Every, Only};

const NOT_MATERIALS: Modes = AllBut(&[Materials]);
/// Modes with their own copy and paste keys (models, nodes and boxes) left out.
const NOT_MODEL_OR_MATERIALS: Modes = AllBut(&[Model, Materials, Logic, GameUi]);
/// Modes that show the world in the 3D view, where Play works.
const PLAYS: Modes = AllBut(&[Materials, Effects, Sound]);

/// Every shortcut. Rows for every mode first, then by mode.
pub const SHORTCUTS: &[Shortcut] = &[
    // ---- Every mode ----
    k("Ctrl+Z", "Undo the last change", Every),
    k(
        "Ctrl+Y or Ctrl+Shift+Z",
        "Redo the last undone change",
        Every,
    ),
    k("Ctrl+S", "Save the scene", Every),
    k("Ctrl+Shift+S", "Save the scene as a new file", Every),
    k("Ctrl+O", "Open a scene", Every),
    k("Ctrl+N", "Start a new scene", Every),
    k("Ctrl+Q", "Quit TerraForge", Every),
    k(
        "Ctrl+Plus / Ctrl+Minus / Ctrl+0",
        "Make everything bigger, smaller, or normal size",
        Every,
    ),
    k(
        "F1",
        "Open the Glossary, at the words of the hover note under the mouse",
        Every,
    ),
    k("Ctrl+/", "Open this list of keyboard shortcuts", Every),
    k(
        "Ctrl+Shift+P",
        "Open Performance: budget lights for target devices and where each frame's time goes",
        Every,
    ),
    k("Ctrl+Shift+M", "Turn sound in the editor on or off", Every),
    k(
        "F11",
        "Focus mode on or off: hide every panel but the one in use",
        Every,
    ),
    // ---- Play mode ----
    k("F5 or Ctrl+P", "Play your scene, or stop playing", PLAYS),
    k("Esc while playing", "Stop playing", PLAYS),
    k(
        "W A S D while playing",
        "Walk, or fly with the free camera",
        PLAYS,
    ),
    k(
        "Space while playing",
        "Jump: hold it for a full jump, tap it for a small one",
        PLAYS,
    ),
    k(
        "Mouse wheel while playing",
        "Move the third-person camera nearer or further",
        PLAYS,
    ),
    k("Shift while playing", "Run, or fly faster", PLAYS),
    k(
        "E / Q while playing",
        "Fly up or down with the free camera",
        PLAYS,
    ),
    k(
        "Tab while playing",
        "Free the mouse; click the view to look with it again",
        PLAYS,
    ),
    // ---- Every mode with a 3D view ----
    k("1", "Look around tool", NOT_MATERIALS),
    k(
        "Right drag + W A S D Q E",
        "Fly the camera (hold Shift to go faster)",
        NOT_MATERIALS,
    ),
    k(
        "Mouse wheel",
        "Move the camera closer or further; while flying, fly faster or slower",
        NOT_MATERIALS,
    ),
    k("Middle drag", "Slide the camera sideways", NOT_MATERIALS),
    k(
        "F",
        "Frame: show the whole terrain, or the character or effect you are working on",
        AllBut(&[Model, Materials, Logic, GameUi]),
    ),
    k("Enter", "Use the preview", NOT_MODEL_OR_MATERIALS),
    k(
        "Esc",
        "Cancel the preview or half-built ramp; stop pasting; with Select, select nothing",
        NOT_MODEL_OR_MATERIALS,
    ),
    k("Ctrl+C", "Copy what is selected", NOT_MODEL_OR_MATERIALS),
    k("Ctrl+V", "Paste what was copied", NOT_MODEL_OR_MATERIALS),
    k(
        "[ / ]",
        "Make the brush smaller / larger",
        Only(&[Terrain, PaintScatter, Model]),
    ),
    // ---- Scene ----
    k("2", "Select tool", Only(&[Scene])),
    k("3", "Prepare models tool", Only(&[Scene])),
    k("4", "Render images tool", Only(&[Scene])),
    k(
        "Shift / Ctrl + drag",
        "Select: add to / take away from what is selected",
        Only(&[Scene]),
    ),
    // ---- Terrain ----
    k("2", "Sculpt ground tool", Only(&[Terrain])),
    k("3", "Add a lake tool", Only(&[Terrain])),
    k("4", "Draw a river tool", Only(&[Terrain])),
    k("5", "Test ripples tool", Only(&[Terrain])),
    k("6", "Terrain graph tool", Only(&[Terrain])),
    k(
        "Shift + drag",
        "Sculpt the other way (lower instead of raise)",
        Only(&[Terrain]),
    ),
    k(
        "Shift + click",
        "Test ripples: throw a skipping stone",
        Only(&[Terrain]),
    ),
    // ---- Model ----
    k("2", "Select tool", Only(&[Model])),
    k("3", "Move tool", Only(&[Model])),
    k("4", "Turn tool", Only(&[Model])),
    k("5", "Resize tool", Only(&[Model])),
    k("6", "Knife tool", Only(&[Model])),
    k("7", "Paint texture tool", Only(&[Model])),
    k("F", "Show the picked models", Only(&[Model])),
    k(
        "Tab",
        "Edit shape on or off (points, edges and faces, or whole models)",
        Only(&[Model]),
    ),
    k(
        "Q / W / E / R",
        "Select, Move, Turn or Resize tool, as in Unity",
        Only(&[Model, Animate]),
    ),
    k(
        "T",
        "Move, turn and resize tool: every handle at once",
        Only(&[Model, Animate]),
    ),
    k(
        "X",
        "Handles point along the world, or the picked thing's own turn",
        Only(&[Model, Animate, Characters]),
    ),
    k(
        "Z",
        "Handles sit in the middle of what is picked, or on the origin of the thing picked last",
        Only(&[Model, Animate]),
    ),
    k(
        "Shift + drag",
        "Move, Turn, Resize or a Pose handle: a tenth as far, for fine control",
        Only(&[Model, Animate, Characters]),
    ),
    k(
        "X / Y / Z while dragging",
        "Keep to that axis; the same key again goes back",
        Only(&[Model, Animate, Characters]),
    ),
    k(
        "Shift+X / Y / Z while dragging",
        "Keep to the flat plane across that axis",
        Only(&[Model, Animate, Characters]),
    ),
    k(
        "Esc or right click while dragging",
        "Put it back as it was",
        Only(&[Model, Animate, Characters]),
    ),
    k("K", "Knife: cut across faces", Only(&[Model])),
    k("A", "Pick everything", Only(&[Model])),
    k("Alt+A", "Pick nothing", Only(&[Model])),
    k("Delete", "Delete what is picked", Only(&[Model])),
    k(
        "Ctrl+E",
        "Extrude the picked faces, edges or points",
        Only(&[Model]),
    ),
    k("I", "Inset the picked faces", Only(&[Model])),
    k("M", "Merge the picked points", Only(&[Model])),
    k(
        "J",
        "Connect the picked points with an edge",
        Only(&[Model]),
    ),
    k("Ctrl+B", "Bevel the picked edges", Only(&[Model])),
    k("Ctrl+R", "Loop cut", Only(&[Model])),
    k("Ctrl+J", "Join the picked models into one", Only(&[Model])),
    k(
        "Ctrl+G",
        "Put the picked models, objects and sounds in a new group",
        Only(&[Model]),
    ),
    k(
        "Ctrl+Shift+G",
        "Ungroup: take the picked group's folder away, keeping what is in it",
        Only(&[Model]),
    ),
    k(
        "Shift + click",
        "In the 3D view: add to what is picked; on a thing in a group, add its whole group. In the In the scene list: pick every row from the last one clicked",
        Only(&[Model]),
    ),
    k(
        "Ctrl + click",
        "Add one thing to what is picked, or take it out, in the 3D view or the In the scene list (also inside a group)",
        Only(&[Model]),
    ),
    k(
        "H",
        "Hide the picked things in the 3D view while you work (they still play and export)",
        Only(&[Model]),
    ),
    k(
        "Alt+H",
        "Show every hidden thing and group again",
        Only(&[Model]),
    ),
    k(
        "Ctrl+I",
        "Swap what is picked and what is not",
        Only(&[Model]),
    ),
    k(
        "Ctrl+L",
        "Pick everything linked to what is picked",
        Only(&[Model]),
    ),
    k("Ctrl+T", "Triangulate the picked faces", Only(&[Model])),
    k("Shift+D", "Duplicate what is picked", Only(&[Model])),
    k("Shift+N", "Point the picked faces outside", Only(&[Model])),
    k(
        "Ctrl+C",
        "Copy the picked models; with Paint texture, the picked layer",
        Only(&[Model]),
    ),
    k(
        "Ctrl+V",
        "Paste models; with Paint texture, paste the layer onto the picked model",
        Only(&[Model]),
    ),
    k("Enter", "Apply the edit", Only(&[Model])),
    k("Esc", "Cancel the edit", Only(&[Model])),
    k(
        "Shift / Ctrl + click",
        "Add to / take away from what is picked",
        Only(&[Model]),
    ),
    k(
        "Ctrl + drag",
        "Move, Turn or Resize: go in steps; Paint texture: move the stencil or the projected picture",
        Only(&[Model]),
    ),
    k(
        "Alt + click",
        "Paint texture: set where the clone brush copies from",
        Only(&[Model]),
    ),
    // ---- Paint and Scatter ----
    k("3", "Paint ground tool", Only(&[PaintScatter])),
    k("4", "Scatter objects tool", Only(&[PaintScatter])),
    k("5", "Erase objects tool", Only(&[PaintScatter])),
    k("6", "Paint plants tool", Only(&[PaintScatter])),
    k("7", "Biomes tool", Only(&[PaintScatter])),
    k(
        "Shift + drag",
        "Do the opposite: remove paint or plants, or swap placing and erasing",
        Only(&[PaintScatter]),
    ),
    k(
        "Ctrl + click",
        "Library: add a model to the set you scatter",
        Only(&[PaintScatter]),
    ),
    // ---- Materials ----
    k("F", "Fit the whole graph in view", Only(&[Materials])),
    k(
        "Delete or Backspace",
        "Remove the picked nodes (mouse over the graph)",
        Only(&[Materials]),
    ),
    k(
        "Shift + click",
        "Add a node to the picked nodes",
        Only(&[Materials]),
    ),
    k(
        "Ctrl+C",
        "Copy the picked nodes; with no node picked, the whole material or texture",
        Only(&[Materials]),
    ),
    k("Ctrl+X", "Cut the picked nodes", Only(&[Materials])),
    k(
        "Ctrl+V",
        "Paste nodes under the mouse, or a copied material or texture as a new one",
        Only(&[Materials]),
    ),
    k("Ctrl+D", "Duplicate the picked nodes", Only(&[Materials])),
    k(
        "Ctrl+Shift+C",
        "Copy the picked node's settings",
        Only(&[Materials]),
    ),
    k(
        "Ctrl+Shift+V",
        "Paste settings onto the picked nodes of the same sort",
        Only(&[Materials]),
    ),
    k("Ctrl+A", "Pick every node", Only(&[Materials])),
    k(
        "Right-click",
        "Copy and paste menu on nodes, the graph, the material and texture lists and Use this material on",
        Only(&[Materials]),
    ),
    // ---- Logic ----
    k("F", "Fit the whole Logic graph in view", Only(&[Logic])),
    k(
        "Delete or Backspace",
        "Remove the picked boxes (mouse over the graph)",
        Only(&[Logic]),
    ),
    k(
        "Shift + click",
        "Add a box to the picked boxes",
        Only(&[Logic]),
    ),
    k("Ctrl+C", "Copy the picked boxes", Only(&[Logic])),
    k("Ctrl+X", "Cut the picked boxes", Only(&[Logic])),
    k("Ctrl+V", "Paste boxes under the mouse", Only(&[Logic])),
    k("Ctrl+D", "Duplicate the picked boxes", Only(&[Logic])),
    k(
        "Ctrl+Shift+C",
        "Copy the picked box's settings",
        Only(&[Logic]),
    ),
    k(
        "Ctrl+Shift+V",
        "Paste settings onto the picked boxes of the same sort",
        Only(&[Logic]),
    ),
    k("Ctrl+A", "Pick every box", Only(&[Logic])),
    k(
        "Right-click",
        "Copy and paste menu on boxes and the graph",
        Only(&[Logic]),
    ),
    // ---- Menus and HUD ----
    k(
        "Delete or Backspace",
        "Remove the picked element",
        Only(&[GameUi]),
    ),
    k("Ctrl+D", "Duplicate the picked element", Only(&[GameUi])),
    k(
        "Arrow keys",
        "Move the picked element 1 px (with Shift, 10 px)",
        Only(&[GameUi]),
    ),
    k(
        "Ctrl while dragging",
        "Move or resize without snapping to 8 px",
        Only(&[GameUi]),
    ),
    k(
        "Arrow keys and Enter while playing",
        "Move between a menu's buttons and press one",
        PLAYS,
    ),
    // ---- Characters ----
    k("2", "Move joint markers tool", Only(&[Characters])),
    k("3", "Pose bones tool", Only(&[Characters])),
    k("4", "Add joints tool", Only(&[Characters])),
    k(
        "Delete",
        "Move joint markers or Add joints: remove the picked joint",
        Only(&[Characters]),
    ),
    k(
        "Ctrl + drag",
        "Pose bones: go in steps while dragging a handle",
        Only(&[Characters]),
    ),
    k("Space", "Play or pause the clip", Only(&[Characters])),
    // ---- Effects ----
    k("Space", "Play or pause the effect", Only(&[Effects])),
    k("Space", "Play or stop the made sound", Only(&[Sound])),
    // ---- Animate ----
    k("2", "Select tool", Only(&[Animate])),
    k("3", "Move tool", Only(&[Animate])),
    k("4", "Turn tool", Only(&[Animate])),
    k("5", "Resize tool", Only(&[Animate])),
    k(
        "Shift / Ctrl + click",
        "Add to / take away from what is picked",
        Only(&[Animate]),
    ),
    k(
        "Ctrl + drag",
        "Move, Turn or Resize: go in steps",
        Only(&[Animate]),
    ),
    k("Space", "Play or pause", Only(&[Animate])),
    k(
        "Left / Right",
        "Step one frame back / forward",
        Only(&[Animate]),
    ),
    k("Home / End", "Jump to the start / end", Only(&[Animate])),
    k(
        "K",
        "Add a camera keyframe at the play head",
        Only(&[Animate]),
    ),
    k(
        "Delete",
        "Remove the picked keyframe, strip or track",
        Only(&[Animate]),
    ),
];

/// The rows that work in every mode.
pub fn every_mode() -> impl Iterator<Item = &'static Shortcut> {
    SHORTCUTS.iter().filter(|s| matches!(s.modes, Modes::Every))
}

/// The rows for `mode` that do not work in every mode.
pub fn for_mode(mode: Mode) -> impl Iterator<Item = &'static Shortcut> {
    SHORTCUTS
        .iter()
        .filter(move |s| !matches!(s.modes, Modes::Every) && s.modes.has(mode))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use crate::app::Tool;

    #[test]
    fn every_tool_key_is_listed_for_its_mode() {
        for mode in Mode::ALL {
            // Materials has its own node shelf; the number keys do nothing there.
            if mode == Mode::Materials {
                continue;
            }
            for &tool in mode.tools() {
                // A tool that shares its key with an earlier one has no
                // number key here (Sculpt ground in Model mode).
                if mode.tool_for_key(tool.key()) != Some(tool) {
                    continue;
                }
                let found = SHORTCUTS.iter().any(|s| {
                    s.modes.has(mode) && s.keys == tool.key() && s.action.contains(tool.label())
                });
                assert!(
                    found,
                    "{} mode: key {} for {} is not in the shortcuts table",
                    mode.label(),
                    tool.key(),
                    tool.label()
                );
            }
        }
    }

    #[test]
    fn number_keys_name_only_tools_the_mode_has() {
        for mode in Mode::ALL {
            for s in SHORTCUTS.iter().filter(|s| s.modes.has(mode)) {
                if s.keys.len() == 1 && s.keys.chars().all(|c| c.is_ascii_digit()) {
                    assert!(
                        mode.tools().iter().any(|t| t.key() == s.keys),
                        "{} mode lists key {} but has no tool on it",
                        mode.label(),
                        s.keys
                    );
                }
            }
        }
    }

    #[test]
    fn no_key_is_listed_twice_in_one_mode() {
        for mode in Mode::ALL {
            let keys: Vec<&str> = SHORTCUTS
                .iter()
                .filter(|s| s.modes.has(mode))
                .map(|s| s.keys)
                .collect();
            for (i, key) in keys.iter().enumerate() {
                assert!(
                    !keys[i + 1..].contains(key),
                    "{} mode lists {key} twice",
                    mode.label()
                );
            }
        }
    }

    #[test]
    fn no_row_is_empty() {
        for s in SHORTCUTS {
            assert!(!s.keys.trim().is_empty());
            assert!(!s.action.trim().is_empty(), "{} has no action", s.keys);
            if let Modes::Only(list) = s.modes {
                assert!(!list.is_empty(), "{} works in no mode", s.keys);
            }
        }
    }

    #[test]
    fn the_new_help_keys_are_listed() {
        for key in ["F1", "F11", "Ctrl+/", "Ctrl+Shift+P"] {
            assert!(every_mode().any(|s| s.keys == key), "{key} is missing");
        }
    }

    #[test]
    fn handle_keys_are_listed_where_they_work() {
        for mode in [Mode::Model, Mode::Animate, Mode::Characters] {
            for key in [
                "X",
                "Esc or right click while dragging",
                "X / Y / Z while dragging",
            ] {
                assert!(
                    for_mode(mode).any(|s| s.keys == key),
                    "{} mode: {key} is missing",
                    mode.label()
                );
            }
        }
        assert!(!for_mode(Mode::Model).any(|s| s.keys.contains("G /")));
    }

    #[test]
    fn mode_rows_leave_out_every_mode_rows() {
        assert!(for_mode(Mode::Animate).all(|s| !matches!(s.modes, Modes::Every)));
        assert!(for_mode(Mode::Animate).any(|s| s.keys == "Home / End"));
        assert!(!for_mode(Mode::Terrain).any(|s| s.keys == "Home / End"));
    }
}
