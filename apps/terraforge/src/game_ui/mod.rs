//! Menus and HUD mode: the game's screens (menus, a HUD, settings) made on a
//! canvas the size of a chosen game screen. The model, layout, checks and
//! exports are in `tf_ui`; this module edits them, draws them with egui's
//! painter (draw.rs) and shows them over the game while playing (play.rs).
//! docs/GAME-UI.md.

#[cfg(test)]
mod app_tests;
pub mod canvas;
pub mod draw;
pub mod panels;
pub mod play;

use std::collections::BTreeSet;

use tf_logic::{Behaviours, Op};
use tf_ui::model::{self, Axis, Element, ElementId, Kind, Place};
use tf_ui::{
    Arrange, BarEl, ButtonEl, GroupEl, Look, Screen, SliderEl, TextEl, TextStyle, ToggleEl, UiDoc,
    UiRun,
};

use crate::app::EditorApp;

/// Moving or resizing an element on the canvas.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub id: ElementId,
    /// Resizing from the bottom-right handle, not moving.
    pub resize: bool,
    /// Where the pointer went down, in game pixels.
    pub from: [f32; 2],
    /// The element's rectangle when the drag began, in game pixels.
    pub start: tf_ui::Rect,
}

pub struct GameUiState {
    /// Every screen of the game. Saved, and undoable.
    pub doc: UiDoc,
    /// What History last recorded, to tell when something changed.
    pub committed: UiDoc,
    pub edit_label: Option<String>,
    /// The screen open on the canvas.
    pub screen: usize,
    pub picked: Option<ElementId>,
    /// Which of [`tf_ui::PREVIEWS`] the canvas shows.
    pub preview: usize,
    /// Try it: buttons work on the canvas.
    pub trying: Option<UiRun>,
    /// What Try it presses did, newest last.
    pub said: Vec<String>,
    pub drag: Option<Drag>,
    /// Moves and sizes snap to 8 px (Ctrl turns it off while dragging).
    pub snap: bool,
}

impl Default for GameUiState {
    fn default() -> Self {
        Self {
            doc: UiDoc::default(),
            committed: UiDoc::default(),
            edit_label: None,
            screen: 0,
            picked: None,
            preview: 0,
            trying: None,
            said: Vec::new(),
            drag: None,
            snap: true,
        }
    }
}

/// Snap size in game pixels.
pub const SNAP: f32 = 8.0;

/// The kinds the Add list offers, in order.
/// What the Add list adds, in three groups: things that show, things the
/// player presses, and things that line others up.
pub const ADD_GROUPS: [(&str, [&str; 3]); 3] = [
    ("Show", ["Text", "Bar", "Panel"]),
    ("Press", ["Button", "Slider", "Toggle"]),
    ("Line up", ["Row", "Column", "Grid"]),
];

/// What each kind is, for its hover note.
pub fn add_note(kind: &str) -> &'static str {
    match kind {
        "Text" => "Words on the screen. Type {Score} to show the variable Score.",
        "Button" => "Something to press. Its name is what the Logic graph and C# hear.",
        "Panel" => "A filled box to put other elements on.",
        "Bar" => "A bar that fills with a value, such as health.",
        "Slider" => "A slider the player drags to set a value, such as volume.",
        "Toggle" => "A tick box the player turns on and off. Its value is 1 or 0.",
        "Row" => "Puts what is inside it side by side, left to right.",
        "Column" => "Puts what is inside it one under the other.",
        "Grid" => "Puts what is inside it in rows and columns.",
        _ => "",
    }
}

/// A new element of a kind from [`ADD_GROUPS`], before it gets an id.
pub fn new_element(kind: &str) -> Element {
    let at = |w: f32, h: f32| Place::at([0.5, 0.5], [0.0, 0.0], [w, h]);
    match kind {
        "Text" => Element::new(
            "Text",
            Kind::Text(TextEl {
                style: TextStyle {
                    outline: true,
                    ..TextStyle::default()
                },
                ..TextEl::default()
            }),
            at(400.0, 60.0),
        ),
        "Button" => Element::new("Button", Kind::Button(ButtonEl::default()), at(360.0, 72.0)),
        "Bar" => Element::new("Bar", Kind::Bar(BarEl::default()), at(360.0, 28.0)),
        "Slider" => Element::new("Slider", Kind::Slider(SliderEl::default()), at(320.0, 44.0)),
        "Toggle" => Element::new(
            "Toggle",
            Kind::Toggle(ToggleEl {
                style: TextStyle {
                    outline: true,
                    align: [tf_ui::Align::Start, tf_ui::Align::Centre],
                    ..TextStyle::default()
                },
                ..ToggleEl::default()
            }),
            at(320.0, 56.0),
        ),
        "Row" | "Column" | "Grid" => {
            let arrange = match kind {
                "Row" => Arrange::Row,
                "Column" => Arrange::Column,
                _ => Arrange::Grid { columns: 3 },
            };
            Element::new(
                kind,
                Kind::Group(GroupEl {
                    arrange,
                    padding: 16.0,
                    look: Look {
                        fill: [24, 28, 34, 200],
                        corner: 16.0,
                        ..Look::default()
                    },
                    ..GroupEl::default()
                }),
                at(640.0, 400.0),
            )
        }
        _ => Element::new("Panel", Kind::Panel(Look::default()), at(600.0, 400.0)),
    }
}

/// The variables a screen can show or set, spelt as the rules spell them,
/// for Menus and HUD's lists: every graph's public number and yes/no
/// fields (with the variables its boxes name), the public fields and
/// `Vars["..."]` of C# scripts, the values the screens already name, and
/// the player's menu and text size.
pub fn screen_variables(behaviours: &Behaviours, doc: &UiDoc) -> Vec<String> {
    let mut out = vec![tf_ui::UI_SCALE.to_owned()];
    for b in behaviours.values().flatten() {
        if let Some(src) = &b.script {
            out.extend(quoted_after_spelt(src, "Vars["));
            let words: Vec<&str> = src
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .filter(|w| !w.is_empty())
                .collect();
            out.extend(
                words
                    .windows(3)
                    .filter(|w| {
                        w[0] == "public" && matches!(w[1], "int" | "float" | "double" | "bool")
                    })
                    .map(|w| w[2].to_owned()),
            );
            continue;
        }
        let mut declared = b.clone();
        declared.declare_missing();
        out.extend(
            declared
                .fields
                .iter()
                .filter(|f| f.public && (f.kind.is_number() || f.kind == tf_logic::PinKind::YesNo))
                .map(|f| f.name.trim().to_owned()),
        );
    }
    out.extend(doc.values_used());
    let mut seen = BTreeSet::new();
    out.retain(|n| !n.trim().is_empty() && seen.insert(tf_logic::names::key(n)));
    out
}

/// Every "..." string right after `marker` in C# source, as written.
fn quoted_after_spelt(src: &str, marker: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (i, _) in src.match_indices(marker) {
        let rest = src[i + marker.len()..].trim_start();
        if let Some(r) = rest.strip_prefix('"')
            && let Some(end) = r.find('"')
        {
            out.push(r[..end].trim().to_owned());
        }
    }
    out
}

/// Names used by the game's rules: variables, and buttons something listens
/// for. Lower case.
#[derive(Default)]
pub struct RuleNames {
    pub variables: BTreeSet<String>,
    pub buttons: BTreeSet<String>,
}

impl RuleNames {
    pub fn of(behaviours: &Behaviours) -> Self {
        let mut out = Self::default();
        for list in behaviours.values() {
            for b in list {
                if let Some(src) = &b.script {
                    out.variables.extend(
                        quoted_after(src, "Vars[")
                            .iter()
                            .map(|n| tf_logic::names::key(n)),
                    );
                    out.variables.extend(public_fields(src));
                    if src.contains("WhenButtonPressed") {
                        out.buttons.extend(quoted_after(src, "=="));
                        out.buttons.extend(quoted_after(src, "case "));
                    }
                    continue;
                }
                // Screens read a graph's public fields, with every variable
                // its boxes name declared, as when Play starts.
                let mut declared = b.clone();
                declared.declare_missing();
                out.variables.extend(
                    declared
                        .fields
                        .iter()
                        // Screens show numbers and bools, not lists.
                        .filter(|f| {
                            f.public && (f.kind.is_number() || f.kind == tf_logic::PinKind::YesNo)
                        })
                        .map(|f| tf_logic::names::key(&f.name)),
                );
                for n in b.graph.nodes() {
                    if n.kind.op == Op::ButtonPressed {
                        out.buttons.insert(n.kind.name.trim().to_lowercase());
                    }
                }
            }
        }
        out
    }

    /// Names match ignoring case, spaces and punctuation, as screens find
    /// fields: "high score" is the field `highScore`.
    pub fn has_variable(&self, name: &str) -> bool {
        self.variables.contains(&tf_logic::names::key(name))
    }

    pub fn listens(&self, button: &str) -> bool {
        self.buttons.contains(&button.trim().to_lowercase())
    }
}

/// The names of `public int`, `float`, `double` and `bool` fields in C#
/// source, as screens match them.
fn public_fields(src: &str) -> Vec<String> {
    let words: Vec<&str> = src
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect();
    words
        .windows(3)
        .filter(|w| w[0] == "public" && matches!(w[1], "int" | "float" | "double" | "bool"))
        .map(|w| tf_logic::names::key(w[2]))
        .collect()
}

/// Every "..." string that comes right after `marker` in C# source.
fn quoted_after(src: &str, marker: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (i, _) in src.match_indices(marker) {
        let rest = src[i + marker.len()..].trim_start();
        if let Some(r) = rest.strip_prefix('"')
            && let Some(end) = r.find('"')
        {
            out.push(r[..end].trim().to_lowercase());
        }
    }
    out
}

impl GameUiState {
    pub fn label(&mut self, label: impl Into<String>) {
        self.edit_label = Some(label.into());
    }

    pub fn current(&self) -> Option<&Screen> {
        self.doc.screens.get(self.screen)
    }

    pub fn current_mut(&mut self) -> Option<&mut Screen> {
        self.doc.screens.get_mut(self.screen)
    }

    pub fn picked_element(&self) -> Option<&Element> {
        self.current()?.find(self.picked?)
    }

    pub fn picked_mut(&mut self) -> Option<&mut Element> {
        let id = self.picked?;
        self.current_mut()?.find_mut(id)
    }

    /// After undo or opening a scene: keep what is open where it still exists.
    pub fn after_undo(&mut self) {
        self.committed = self.doc.clone();
        if self.screen >= self.doc.screens.len() {
            self.screen = self.doc.screens.len().saturating_sub(1);
        }
        if self.picked_element().is_none() {
            self.picked = None;
        }
        self.drag = None;
        self.trying = None;
    }

    pub fn after_load(&mut self) {
        self.doc.repair();
        self.screen = 0;
        self.picked = None;
        self.after_undo();
    }

    /// Adds a ready-made screen from `tf_ui::ready` and opens it.
    pub fn add_ready(&mut self, name: &str) -> bool {
        let Some(s) = tf_ui::ready::by_name(name) else {
            return false;
        };
        self.screen = self.doc.add_screen(s);
        self.picked = None;
        let added = self.doc.screens[self.screen].name.clone();
        self.label(format!("Added the {added} screen"));
        true
    }

    pub fn add_blank(&mut self) {
        self.screen = self.doc.add_screen(Screen::new("Screen"));
        self.picked = None;
        let added = self.doc.screens[self.screen].name.clone();
        self.label(format!("Added the {added} screen"));
    }

    pub fn delete_screen(&mut self, i: usize) {
        if i >= self.doc.screens.len() {
            return;
        }
        let s = self.doc.screens.remove(i);
        self.screen = self.screen.min(self.doc.screens.len().saturating_sub(1));
        self.picked = None;
        self.label(format!("Deleted the {} screen", s.name));
    }

    /// A name for a new element that no other element on the screen has.
    fn free_name(&self, base: &str) -> String {
        let taken: BTreeSet<String> = self
            .current()
            .map(|s| {
                model::walk(&s.elements)
                    .iter()
                    .map(|e| e.name.trim().to_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        if !taken.contains(&base.to_lowercase()) {
            return base.into();
        }
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|n| !taken.contains(&n.to_lowercase()))
            .unwrap_or_default()
    }

    /// Adds an element of a kind from [`ADD_GROUPS`]: inside the picked panel or
    /// group, next to the picked element, or on the screen.
    pub fn add(&mut self, kind: &str) -> Option<ElementId> {
        if self.current().is_none() {
            self.add_blank();
        }
        let mut e = new_element(kind);
        e.name = self.free_name(&e.name);
        if let Kind::Button(b) = &mut e.kind {
            b.text = e.name.clone();
        }
        self.doc.renumber(&mut e);
        let id = e.id;
        let picked = self.picked;
        let screen = self.current_mut()?;
        let target = picked.and_then(|p| {
            if screen.find(p).is_some_and(|x| x.kind.holds()) {
                Some(p)
            } else {
                screen.parent_of(p).map(|x| x.id)
            }
        });
        match target.and_then(|t| screen.find_mut(t)) {
            Some(parent) => parent.children.push(e),
            None => screen.elements.push(e),
        }
        self.picked = Some(id);
        self.label(format!("Added a {}", kind.to_lowercase()));
        Some(id)
    }

    pub fn delete_picked(&mut self) {
        let Some(id) = self.picked else { return };
        let Some(screen) = self.current_mut() else {
            return;
        };
        if let Some(e) = screen.remove(id) {
            self.picked = None;
            self.label(format!("Deleted {}", e.name));
        }
    }

    pub fn duplicate_picked(&mut self) {
        let Some(id) = self.picked else { return };
        let Some(screen) = self.doc.screens.get(self.screen) else {
            return;
        };
        let Some(path) = model::path_of(&screen.elements, id) else {
            return;
        };
        let mut copy = screen.find(id).cloned().expect("found by path");
        self.doc.renumber(&mut copy);
        copy.name = self.free_name(copy.name.trim());
        // Shift a free element so the copy is seen.
        for a in [&mut copy.place.x, &mut copy.place.y] {
            if let Axis::Stick { pos, .. } = a {
                *pos += 24.0;
            }
        }
        let new_id = copy.id;
        let name = copy.name.clone();
        let screen = &mut self.doc.screens[self.screen];
        if let Some((list, i)) = model::list_at(&mut screen.elements, &path) {
            list.insert(i + 1, copy);
            self.picked = Some(new_id);
            self.label(format!("Duplicated as {name}"));
        }
    }

    /// Moves the picked element up (-1) or down (1) its list. Later
    /// elements draw on top, and in a group they come later.
    pub fn move_picked(&mut self, by: isize) {
        let Some(id) = self.picked else { return };
        let Some(screen) = self.current_mut() else {
            return;
        };
        let Some(path) = model::path_of(&screen.elements, id) else {
            return;
        };
        if let Some((list, i)) = model::list_at(&mut screen.elements, &path) {
            let j = i as isize + by;
            if j >= 0 && (j as usize) < list.len() {
                list.swap(i, j as usize);
                self.label("Changed the order");
            }
        }
    }

    /// Puts the picked element inside the panel or group just above it.
    pub fn put_inside(&mut self) -> bool {
        let Some(id) = self.picked else { return false };
        let Some(screen) = self.current_mut() else {
            return false;
        };
        let Some(path) = model::path_of(&screen.elements, id) else {
            return false;
        };
        let Some((list, i)) = model::list_at(&mut screen.elements, &path) else {
            return false;
        };
        if i == 0 || !list[i - 1].kind.holds() {
            return false;
        }
        let e = list.remove(i);
        let into = list[i - 1].name.clone();
        list[i - 1].children.push(e);
        self.label(format!("Put inside {into}"));
        true
    }

    /// Takes the picked element out of its panel or group, to just after it.
    pub fn take_out(&mut self) -> bool {
        let Some(id) = self.picked else { return false };
        let Some(screen) = self.current_mut() else {
            return false;
        };
        let Some(path) = model::path_of(&screen.elements, id) else {
            return false;
        };
        if path.len() < 2 {
            return false;
        }
        let parent_path = &path[..path.len() - 1];
        let Some((plist, pi)) = model::list_at(&mut screen.elements, parent_path) else {
            return false;
        };
        let child = *path.last().expect("has a last");
        let e = plist[pi].children.remove(child);
        plist.insert(pi + 1, e);
        self.label("Took it out of its group");
        true
    }

    /// Whether Put inside would work: a panel or group just above the
    /// picked element in its list.
    pub fn can_put_inside(&self) -> bool {
        let Some(id) = self.picked else { return false };
        let Some(screen) = self.current() else {
            return false;
        };
        let mut elements = screen.elements.clone();
        let Some(path) = model::path_of(&elements, id) else {
            return false;
        };
        model::list_at(&mut elements, &path)
            .is_some_and(|(list, i)| i > 0 && list[i - 1].kind.holds())
    }

    /// Whether Take out would work: the picked element is inside a panel or group.
    pub fn can_take_out(&self) -> bool {
        let Some(id) = self.picked else { return false };
        self.current()
            .and_then(|s| model::path_of(&s.elements, id))
            .is_some_and(|p| p.len() >= 2)
    }
}

impl EditorApp {
    /// Record finished edits in History. Runs every frame; waits while a
    /// button is held or a text box is typed in, so one drag is one step.
    pub fn commit_game_ui_edits(&mut self, ctx: &eframe::egui::Context) {
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        if !busy {
            self.flush_game_ui_edits();
        }
    }

    pub fn flush_game_ui_edits(&mut self) {
        let g = &mut self.game_ui;
        if g.doc == g.committed {
            return;
        }
        let label = g
            .edit_label
            .take()
            .unwrap_or_else(|| "Changed the game's screens".into());
        let before = std::mem::replace(&mut g.committed, g.doc.clone());
        self.history
            .push(label, crate::history::Snapshot::ui(before));
    }

    /// File > Export game UI: Godot scenes, Unity files and screens.json.
    pub fn export_game_ui(&mut self) {
        self.flush_game_ui_edits();
        if self.game_ui.doc.screens.is_empty() {
            self.message = "There are no screens to export yet. Make one in Menus and HUD.".into();
            return;
        }
        let dir = tf_engines::export_folder(tf_ui::export::FOLDER);
        match tf_ui::export::write_all(&self.game_ui.doc, &dir) {
            Ok(w) => {
                self.message = format!(
                    "Exported {} screens for Godot and Unity to {}. README.txt there says how to use them.",
                    w.screens,
                    dir.display()
                );
            }
            Err(e) => {
                self.message = "Couldn't export the game UI. Notices has the reason.".into();
                self.notices.push(format!(
                    "Exporting the game UI to {} failed: {e}",
                    dir.display()
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_inside_the_picked_group_and_moves_out() {
        let mut g = GameUiState::default();
        let col = g.add("Column").unwrap();
        let b = g.add("Button").unwrap();
        let s = g.current().unwrap();
        assert_eq!(s.parent_of(b).map(|e| e.id), Some(col));
        // A second add next to the button lands in the same column.
        let b2 = g.add("Button").unwrap();
        let s = g.current().unwrap();
        assert_eq!(s.parent_of(b2).map(|e| e.id), Some(col));
        assert_eq!(s.find(b2).unwrap().name, "Button 2");
        assert!(g.take_out());
        assert_eq!(g.current().unwrap().parent_of(b2), None);
        assert!(g.put_inside());
        assert_eq!(g.current().unwrap().parent_of(b2).map(|e| e.id), Some(col));
    }

    #[test]
    fn duplicate_delete_and_order() {
        let mut g = GameUiState::default();
        g.add("Text");
        g.duplicate_picked();
        let s = g.current().unwrap();
        assert_eq!(s.elements.len(), 2);
        assert_eq!(s.elements[1].name, "Text 2");
        g.move_picked(-1);
        assert_eq!(g.current().unwrap().elements[0].name, "Text 2");
        g.delete_picked();
        assert_eq!(g.current().unwrap().elements.len(), 1);
        assert!(g.picked.is_none());
    }

    #[test]
    fn ready_made_screens_and_names() {
        let mut g = GameUiState::default();
        assert!(g.add_ready("HUD"));
        assert!(g.add_ready("HUD"));
        assert_eq!(g.doc.screens[1].name, "HUD 2");
        assert!(!g.add_ready("Shop"));
        g.delete_screen(0);
        assert_eq!(g.doc.screens.len(), 1);
        assert_eq!(g.screen, 0);
    }

    #[test]
    fn rule_names_come_from_graphs_and_scripts() {
        let mut b = tf_logic::Behaviour::new("Rules");
        let mut n = tf_logic::LogicNode::new(Op::ButtonPressed);
        n.name = "Play".into();
        b.graph.add(n, [0.0, 0.0]);
        let mut v = tf_logic::LogicNode::new(Op::SetVariable);
        v.name = "Score".into();
        b.graph.add(v, [0.0, 0.0]);
        let s = tf_logic::Behaviour::script(
            "Code",
            "void WhenButtonPressed(string button) { if (button == \"Shop\") Vars[\"Coins\"] += 1; }",
        );
        let rules = Behaviours::from([(tf_logic::SCENE.to_string(), vec![b, s])]);
        let names = RuleNames::of(&rules);
        assert!(names.listens("play") && names.listens("Shop"));
        assert!(names.has_variable("score") && names.has_variable("COINS"));
        assert!(!names.listens("Quit"));
        // A C# script's public fields, and a field matched loosely.
        let c = tf_logic::Behaviour::script(
            "Fields",
            "public class Fields : Behaviour { public int highScore = 0; private float hidden; }",
        );
        let mut f = tf_logic::Behaviour::new("Graph");
        let mut lives = tf_logic::Field::new("lives", tf_logic::PinKind::Int);
        lives.public = true;
        f.fields.push(lives);
        f.fields
            .push(tf_logic::Field::new("secret", tf_logic::PinKind::Int));
        let names = RuleNames::of(&Behaviours::from([(
            tf_logic::SCENE.to_string(),
            vec![c, f],
        )]));
        assert!(names.has_variable("high score") && names.has_variable("Lives"));
        assert!(!names.has_variable("hidden") && !names.has_variable("secret"));
    }
}
