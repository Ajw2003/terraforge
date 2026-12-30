//! The left column in Logic mode, like Unreal's My Blueprint panel and the
//! Blackboard in Unity's graph editors: what the rules are on, its
//! behaviours, and the behaviour's Fields, Methods, Enums, Structs and
//! Controls as lists. Picking one shows it in the Inspector on the right.
//! A second tab holds every box to add (box_list.rs).

use eframe::egui::{self, RichText};
use tf_logic::SCENE;

use super::{DefPick, LeftTab};
use crate::app::EditorApp;
use crate::graph_view::GraphView;
use crate::guide::{Spot, Spotted};
use crate::help::Note;
use crate::ui_kit::{self, Kind};

/// A field dragged from the Logic list onto the canvas, for Get or Set.
#[derive(Clone, Debug)]
pub struct FieldDrag {
    pub name: String,
    pub can_set: bool,
}

impl EditorApp {
    /// The Library region in Logic mode: the Logic list and Boxes tabs.
    pub fn logic_library(&mut self, ui: &mut egui::Ui) {
        let key = (
            self.logic.owner.clone().unwrap_or_default(),
            self.logic.open,
        );
        if self.logic.last_open.as_ref() != Some(&key) {
            self.logic.picked_def = None;
            self.logic.locked = None;
            self.logic.renaming = None;
            self.logic.last_open = Some(key);
        }
        let graph = self.logic.current().is_some_and(|b| b.script.is_none());
        ui.horizontal(|ui| {
            let tabs = [
                (LeftTab::List, "Logic list", "Logic list\nWhat the rules are on, its behaviours, and their fields, methods, enums, structs and controls. Pick one to change it in the Inspector."),
                (LeftTab::Boxes, "Boxes", "Boxes\nEvery box you can add, by group, with a search. You can also right-click the canvas or press Space there."),
            ];
            for (tab, word, note) in tabs {
                let on = self.logic.left_tab == tab;
                let r = ui
                    .add_enabled(graph || tab == LeftTab::List, egui::Button::selectable(on, word))
                    .note(note)
                    .disabled_note("C# scripts have no boxes.");
                let r = if tab == LeftTab::Boxes {
                    r.spot(Spot::Named("logic.boxes_tab"))
                } else {
                    r
                };
                if r.clicked() {
                    self.logic.left_tab = tab;
                }
            }
        });
        ui.separator();
        // A guide pointing at a box to add opens the Boxes tab.
        if graph && crate::guide::spot::wants(ui.ctx(), super::SET_VARIABLE_SPOT) {
            self.logic.left_tab = LeftTab::Boxes;
        }
        egui::ScrollArea::vertical()
            .id_salt(("logic_left", self.logic.left_tab == LeftTab::List))
            .show(ui, |ui| {
                if self.logic.left_tab == LeftTab::Boxes && graph {
                    self.logic_box_list(ui);
                } else {
                    self.logic_list(ui);
                }
            });
    }

    fn logic_list(&mut self, ui: &mut egui::Ui) {
        ui_kit::list_header(ui, Kind::Links, "Game rules on", None, |_| {});
        let owners = self.logic_owners();
        let current = self.logic.owner.clone().unwrap_or_else(|| SCENE.into());
        let shown = owners
            .iter()
            .find(|o| o.key == current)
            .map_or_else(|| current.clone(), |o| o.name.clone());
        egui::ComboBox::from_id_salt("logic_owner")
            .width(ui.available_width())
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for o in &owners {
                    let count = self.logic.behaviours.get(&o.key).map_or(0, Vec::len);
                    let text = if count > 0 {
                        format!("{} ({count})", o.name)
                    } else {
                        o.name.clone()
                    };
                    if ui.selectable_label(o.key == current, text).clicked() {
                        self.logic.owner = Some(o.key.clone());
                        self.logic.open = 0;
                        self.logic.view = GraphView::default();
                        // An old search would hide the boxes these rules start from.
                        self.logic.search.clear();
                    }
                }
            })
            .response
            .note("Rules on a Library object run on every copy of it. Rules on the whole scene run once.");
        if self.logic.owner.is_none() {
            self.logic.owner = Some(current.clone());
        }
        ui.add_space(6.0);

        // Behaviours, with Add, Add C# and Delete.
        let names: Vec<(String, bool)> = self
            .logic
            .behaviours
            .get(&current)
            .map(|l| {
                l.iter()
                    .map(|b| (b.name.clone(), b.script.is_some()))
                    .collect()
            })
            .unwrap_or_default();
        ui_kit::list_header(ui, Kind::Parts, "Behaviours", Some(names.len()), |_| {});
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(egui::Button::new((ui_kit::Glyph::Plus.atom(12.0), "Add a behaviour")))
                .note("Add a behaviour\nAdds a new set of rules here, starting with When play starts.")
                .spot(Spot::Named("logic.add_behaviour"))
                .clicked()
            {
                self.add_behaviour(&current);
            }
            if ui
                .add(egui::Button::new((ui_kit::Glyph::Plus.atom(12.0), "Add a C# script")))
                .note("Add a C# script\nAdds rules written in C# instead of boxes. Running them needs the free .NET 10 SDK.")
                .clicked()
            {
                self.add_script(&current);
            }
        });
        if names.is_empty() && current == tf_logic::PLAYER {
            ui.label(
                RichText::new(
                    "The player walks, jumps and animates by built-in code. Show as boxes puts that code here as boxes you can read and change.",
                )
                .weak(),
            );
            if ui
                .small_button("Show as boxes")
                .note("Show as boxes\nAdds Player movement and Player animation: boxes that do what the built-in code does, so you can see how the player moves and change it.")
                .clicked()
            {
                self.show_player_code();
            }
        } else if names.is_empty() {
            ui.label(RichText::new("No behaviours here yet. Pick what it should do, or press Add a behaviour for empty rules.").weak());
        }
        // Ready-made rules: whole linked behaviours, picked by what they do.
        let ready: Vec<&super::ready::Ready> = Self::ready_rules_for(&current).collect();
        let mut picked = None;
        if !ready.is_empty() {
            let open_list = names.is_empty();
            egui::CollapsingHeader::new(RichText::new("Ready-made rules").strong())
                .id_salt(("logic_ready", open_list))
                .default_open(open_list)
                .show(ui, |ui| {
                    for r in &ready {
                        let b = egui::Button::new(r.name)
                            .min_size(egui::vec2(ui.available_width(), 26.0));
                        if ui
                            .add(b)
                            .note(format!("{}\n{} Adds real linked boxes you can read and change. You can undo this.", r.name, r.does))
                            .spot(Spot::Named("logic.ready_rules"))
                            .clicked()
                        {
                            picked = Some(*r);
                        }
                        ui.label(RichText::new(r.does).weak().small());
                    }
                });
        }
        if let Some(r) = picked {
            self.add_ready_rules(&current, r);
            return;
        }
        let f2 =
            !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::F2));
        for (i, (name, script)) in names.iter().enumerate() {
            if self.logic.renaming == Some(i) {
                let mut new = name.clone();
                let (r, changed) =
                    ui_kit::commit_text(ui, ("logic_rename", i), &mut new, ui.available_width());
                // The box takes the keyboard once, when renaming starts;
                // once it lets go (Enter, Esc or a click elsewhere) the row
                // comes back.
                if self.logic.rename_focus {
                    r.request_focus();
                    self.logic.rename_focus = false;
                } else if !r.has_focus() {
                    self.logic.renaming = None;
                }
                r.note("Name\nEnter keeps the new name, Esc puts back the old one. Show as C# uses it for the class name.");
                if changed && !new.trim().is_empty() {
                    if let Some(b) = self
                        .logic
                        .behaviours
                        .get_mut(&current)
                        .and_then(|l| l.get_mut(i))
                    {
                        b.name = new.trim().to_owned();
                    }
                    self.logic.label("Renamed a behaviour");
                }
                continue;
            }
            let text = if *script {
                format!("{name} (C#)")
            } else {
                name.clone()
            };
            let row = egui::Button::selectable(self.logic.open == i, text)
                .min_size(egui::vec2(ui.available_width(), 26.0));
            let r = ui
                .add(row)
                .note("Opens these rules on the canvas. Double-click or press F2 to rename.");
            if r.clicked() {
                self.logic.open = i;
                self.logic.view = GraphView::default();
            }
            if r.double_clicked() || (f2 && self.logic.open == i && r.hovered()) {
                self.start_rename(i);
            }
        }
        if !names.is_empty() {
            ui.horizontal(|ui| {
                if ui
                    .small_button("Rename")
                    .note("Rename\nRenames the open behaviour. Double-clicking it, or F2, does the same.")
                    .clicked()
                {
                    self.start_rename(self.logic.open);
                }
                if ui
                    .small_button("Delete")
                    .note("Delete\nRemoves the open behaviour. You can undo this.")
                    .clicked()
                {
                    self.delete_behaviour(&current);
                }
            });
        }
        if f2 && self.logic.renaming.is_none() && !names.is_empty() && ui.ui_contains_pointer() {
            self.start_rename(self.logic.open);
        }

        let Some(b) = self.logic.current() else {
            return;
        };
        if b.script.is_some() {
            return;
        }
        let defs = super::defs_of(b);
        let fields: Vec<(String, String, bool)> = b
            .fields
            .iter()
            .map(|f| {
                (
                    f.name.clone(),
                    defs.type_name(f.kind).to_string(),
                    !f.constant,
                )
            })
            .collect();
        let methods: Vec<String> = b.methods.iter().map(|m| m.name.clone()).collect();
        let enums: Vec<String> = b.enums.iter().map(|d| d.name.clone()).collect();
        let structs: Vec<String> = b.structs.iter().map(|d| d.name.clone()).collect();
        let controls: Vec<String> = self.logic.controls.iter().map(|c| c.name.clone()).collect();

        ui.add_space(8.0);
        ui_kit::list_header(ui, Kind::Amount, "Fields", Some(fields.len()), |ui| {
            if ui
                .add(egui::Button::new((ui_kit::Glyph::Plus.atom(12.0), "Add")))
                .note("Add a field\nA new float field, starting at 0. Drag a field onto the canvas for Get or Set.")
                .clicked()
            {
                self.add_field();
                let n = self.logic.current().map_or(0, |b| b.fields.len());
                self.pick_def(DefPick::Field(n.saturating_sub(1)));
            }
        });
        for (i, (name, ty, can_set)) in fields.iter().enumerate() {
            let pick = DefPick::Field(i);
            let kind = self
                .logic
                .current()
                .and_then(|b| b.fields.get(i))
                .map(|f| f.kind);
            let dot = kind.map_or(ui.visuals().weak_text_color(), |k| super::pin_colour(ui, k));
            let row = egui::Button::selectable(
                self.logic.picked_def == Some(pick),
                RichText::new(name).monospace(),
            )
            .right_text(ui_kit::tag(dot, ty))
            .min_size(egui::vec2(ui.available_width(), 26.0))
            .sense(egui::Sense::click_and_drag());
            let r = ui.add(row);
            let r = r.note(format!(
                "{name}\n{ty}. Click to change it in the Inspector. Drag it onto the canvas to read or set it."
            ));
            if r.clicked() {
                self.pick_def(pick);
            }
            if r.drag_started() {
                egui::DragAndDrop::set_payload(
                    ui.ctx(),
                    FieldDrag {
                        name: name.clone(),
                        can_set: *can_set,
                    },
                );
            }
            if r.dragged()
                && let Some(p) = ui.ctx().pointer_interact_pos()
            {
                egui::Area::new(egui::Id::unique("logic_field_drag"))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(p + egui::vec2(12.0, 4.0))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label(RichText::new(name).monospace());
                        });
                    });
            }
        }
        if fields.is_empty() {
            ui.label(RichText::new("None yet.").weak());
        }
        // Methods, enums, structs, controls and layers are C# ideas: kept in one
        // folded group until one is used, so a first look isn't a programmer's.
        let used =
            !(methods.is_empty() && enums.is_empty() && structs.is_empty() && controls.is_empty())
                || self.logic.layers != tf_physics::Layers::default();
        ui.add_space(8.0);
        // A short title: a long one would widen the left column and squeeze the canvas.
        ui.label(
            RichText::new("Methods, enums, structs, controls and layers:")
                .weak()
                .small(),
        );
        egui::CollapsingHeader::new(RichText::new("For coders").strong())
            .id_salt("logic_for_coders")
            .default_open(used)
            .show(ui, |ui| {
            let parts: [Part<'_>; 4] = [
                (
                    Kind::Play,
                    "Methods",
                    "Add a method\nA new void method with no parameters, and its Method box on the canvas.",
                    &methods,
                    DefPick::Method,
                ),
                (
                    Kind::Shape,
                    "Enums",
                    "Add an enum\nA new enum with three values to rename.",
                    &enums,
                    DefPick::Enum,
                ),
                (
                    Kind::Shape,
                    "Structs",
                    "Add a struct\nA new struct with a name and a number to start with.",
                    &structs,
                    DefPick::Struct,
                ),
                (
                    Kind::Motion,
                    "Controls",
                    "Add a control\nA new button on the F key, to rename and give its own keys. Controls are shared by every behaviour in the scene.",
                    &controls,
                    DefPick::Control,
                ),
            ];
            for (kind, title, add_note, names, make) in parts {
                ui.add_space(8.0);
                let mut add = false;
                ui_kit::list_header(ui, kind, title, Some(names.len()), |ui| {
                    add = ui
                        .add(egui::Button::new((ui_kit::Glyph::Plus.atom(12.0), "Add")))
                        .note(add_note)
                        .clicked();
                });
                if add {
                    let n = names.len();
                    match make(0) {
                        DefPick::Method(_) => self.add_method(),
                        DefPick::Enum(_) => self.add_enum(),
                        DefPick::Struct(_) => self.add_struct(),
                        DefPick::Control(_) => self.add_control(),
                        DefPick::Field(_) | DefPick::Layer(_) => {}
                    }
                    self.pick_def(make(n));
                }
                for (i, name) in names.iter().enumerate() {
                    let pick = make(i);
                    let row = egui::Button::selectable(
                        self.logic.picked_def == Some(pick),
                        RichText::new(name).monospace(),
                    )
                    .min_size(egui::vec2(ui.available_width(), 26.0));
                    if ui
                        .add(row)
                        .note(format!("{name}\nClick to change it in the Inspector."))
                        .clicked()
                    {
                        self.pick_def(pick);
                    }
                }
                if names.is_empty() {
                    ui.label(RichText::new("None yet.").weak());
                }
            }
            self.layer_list(ui);
            });
    }

    /// The game's layers, as Unity's Tags and Layers: the named ones, and
    /// Add to name another.
    fn layer_list(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        let mut add = false;
        let named = super::layers::named(&self.logic.layers).len();
        ui_kit::list_header(ui, Kind::World, "Layers", Some(named), |ui| {
            add = ui
                .add(egui::Button::new((ui_kit::Glyph::Plus.atom(12.0), "Add")))
                .note("Add a layer\nNames the next free layer, to rename. Things pick their layer in their Physics section. Layers are shared by every behaviour in the scene.")
                .clicked();
        });
        if add && let Some(l) = self.add_layer() {
            self.pick_def(DefPick::Layer(l));
        }
        for l in super::layers::named(&self.logic.layers) {
            let pick = DefPick::Layer(l);
            let name = self.logic.layers.name(l).to_owned();
            let row = egui::Button::selectable(
                self.logic.picked_def == Some(pick),
                RichText::new(&name).monospace(),
            )
            .right_text(RichText::new(l.to_string()).monospace().weak())
            .min_size(egui::vec2(ui.available_width(), 26.0));
            if ui
                .add(row)
                .note(format!(
                    "{name}\nLayer {l}. Click to rename it and choose what it bumps into."
                ))
                .clicked()
            {
                self.pick_def(pick);
            }
        }
    }

    /// Turn behaviour `i`'s row into a name box that has the keyboard.
    fn start_rename(&mut self, i: usize) {
        self.logic.renaming = Some(i);
        self.logic.rename_focus = true;
    }

    /// Show a field, method, enum, struct or control in the Inspector.
    pub(super) fn pick_def(&mut self, pick: DefPick) {
        self.logic.picked_def = Some(pick);
        self.logic.view.selected.clear();
        self.logic.locked = None;
    }
}

/// One list in the Logic list: title, hover note of its +, names, and
/// what picking a row picks.
type Part<'a> = (
    Kind,
    &'a str,
    &'a str,
    &'a Vec<String>,
    fn(usize) -> DefPick,
);
