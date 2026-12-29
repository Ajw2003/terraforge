//! The Add a box list in Logic mode: a search box, groups that fold, the
//! fields and local variables to read and set, and a hover note on every
//! box saying what it does, where to use it and its C#.

use eframe::egui::{self, RichText};
use tf_graph::NodeId;
use tf_logic::{Group, LogicNode, Op, Typing, search};

use super::SET_VARIABLE_SPOT;
use crate::app::EditorApp;
use crate::guide::{Spotted, spot};
use crate::help::Note;
use crate::ui_kit::{self, Kind};

/// A box's hover note: its title, what it does, where to use it, its C#.
pub fn box_note(op: Op) -> String {
    format!("{}\n{}", op.word().title, box_help(op))
}

/// The note without the title, for a box on the canvas, whose note
/// already starts with its title.
pub fn box_help(op: Op) -> String {
    format!(
        "{}\nWhere to use it: {}\nIn C#: {}",
        op.word().help,
        op.use_when(),
        tf_logic::csharp::example(op)
    )
}

impl EditorApp {
    /// The search box and the groups of boxes, under the behaviours list.
    pub(super) fn logic_box_list(&mut self, ui: &mut egui::Ui) {
        ui_kit::list_header(ui, Kind::Links, "Add a box", None, |_| {});
        let r = ui
            .add(
                egui::TextEdit::singleline(&mut self.logic.search)
                    .hint_text("Search boxes, C# words and uses")
                    .desired_width(ui.available_width()),
            )
            .note("Search boxes\nShows only boxes whose name, C# words, note or group has every word you type, as the Library's search does. Try float, += or timer. Esc empties it.");
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.logic.search.clear();
        }
        let typed = self.logic.search.trim().to_owned();
        if typed.is_empty() {
            ui.label(
                RichText::new("Click a box to add it, then drag from a pin to link it. Hover a box for what it does.")
                    .weak(),
            );
            // A guide pointing at Set variable opens its group once.
            let wanted_group = (spot::wants(ui.ctx(), SET_VARIABLE_SPOT)
                && spot::scroll_pending(ui.ctx()))
            .then(|| Op::SetVariable.word().group);
            for group in Group::ALL {
                let ops: Vec<Op> = Op::ALL
                    .iter()
                    .copied()
                    .filter(|o| o.word().group == group)
                    .collect();
                // The same id as before, so groups stay open or folded as
                // they were left, also after a search.
                egui::CollapsingHeader::new(group.word())
                    .id_salt(("logic_group", group.word()))
                    .default_open(matches!(group, Group::Events | Group::Actions))
                    .open((wanted_group == Some(group)).then_some(true))
                    .show(ui, |ui| {
                        ui.label(RichText::new(group.help()).weak());
                        if group == Group::Variables {
                            self.logic_variable_rows(ui);
                        }
                        self.logic_box_buttons(ui, &ops, "");
                    })
                    .header_response
                    .note(format!(
                        "{}\n{} {} boxes.",
                        group.word(),
                        group.help(),
                        ops.len()
                    ));
            }
            return;
        }
        let found = search::found(&typed);
        let count: usize = found.iter().map(|(_, ops)| ops.len()).sum();
        let line = match (count, found.len()) {
            (0, _) => "No box matches. Try fewer words, or a C# word like int or +=.".to_owned(),
            (1, _) => "1 box. Other groups are hidden.".to_owned(),
            (n, 1) => format!("{n} boxes in 1 group. Other groups are hidden."),
            (n, g) => format!("{n} boxes in {g} groups. Other groups are hidden."),
        };
        ui.label(RichText::new(line).weak());
        for (group, ops) in found {
            // A search opens its groups under ids of their own, so the
            // folding you chose comes back when the search is emptied.
            egui::CollapsingHeader::new(group.word())
                .id_salt(("logic_group_search", group.word()))
                .open(Some(true))
                .show(ui, |ui| self.logic_box_buttons(ui, &ops, &typed));
        }
    }

    fn logic_box_buttons(&mut self, ui: &mut egui::Ui, ops: &[Op], typed: &str) {
        for op in ops {
            let w = op.word();
            let mut title = RichText::new(w.title);
            if !typed.is_empty()
                && typed
                    .split_whitespace()
                    .any(|t| w.title.to_lowercase().contains(&t.to_lowercase()))
            {
                title = title.strong();
            }
            let b = ui
                .add(egui::Button::new(title).min_size(egui::vec2(ui.available_width(), 24.0)))
                .note(box_note(*op));
            let b = if *op == Op::SetVariable {
                b.spot(SET_VARIABLE_SPOT)
            } else {
                b
            };
            if b.clicked() {
                self.add_box(*op);
            }
        }
    }

    /// At the top of Variables: the fields, and the local variables the
    /// picked box can use, each with Get and Set.
    fn logic_variable_rows(&mut self, ui: &mut egui::Ui) {
        let Some(b) = self.logic.current() else {
            return;
        };
        let typing = Typing::of(b);
        let fields: Vec<(String, String)> = b
            .fields
            .iter()
            .map(|f| {
                let access = if f.constant {
                    "const "
                } else if f.public {
                    "public "
                } else {
                    ""
                };
                (f.name.clone(), format!("{access}{}", b.type_name(f.kind)))
            })
            .collect();
        let picked: Option<NodeId> =
            match self.logic.view.selected.iter().copied().collect::<Vec<_>>()[..] {
                [id] => Some(id),
                _ => None,
            };
        // A value box has no place in a chain itself: it is where the box it
        // feeds is.
        let place = picked.and_then(|id| {
            let mut at = id;
            for _ in 0..32 {
                if typing.scope.contains_key(&at) {
                    return Some(at);
                }
                at = b.graph.links().iter().find(|l| l.from.node == at)?.to.node;
            }
            None
        });
        let locals: Vec<(String, String)> = place
            .and_then(|id| typing.scope.get(&id))
            .map(|list| {
                list.iter()
                    .filter_map(|d| b.graph.node(*d))
                    // A Call's result is in scope too, but it isn't a variable.
                    .filter(|n| n.kind.op != Op::Call)
                    .map(|n| {
                        let ty = n.kind.ty.unwrap_or(tf_logic::PinKind::Number);
                        (n.kind.name.trim().to_owned(), b.type_name(ty))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let constants: Vec<bool> = b.fields.iter().map(|f| f.constant).collect();
        ui.add_space(6.0);
        ui_kit::list_header(
            ui,
            Kind::Amount,
            "On these rules (fields)",
            Some(fields.len()),
            |_| {},
        );
        if fields.is_empty() {
            ui.label(RichText::new("No fields yet.").weak());
        }
        let mut add: Option<(Op, String)> = None;
        for (i, (name, ty)) in fields.iter().enumerate() {
            let constant = constants.get(i).copied().unwrap_or(false);
            if let Some(op) = variable_row(
                ui,
                name,
                ty,
                !constant,
                "a field: it lasts as long as the thing these rules are on",
            ) {
                add = Some((op, name.clone()));
            }
        }
        if ui
            .small_button("Add a field")
            .note("Add a field\nA variable that belongs to these rules and lasts while playing, one for each thing they are on. C#: a field at the top of the class. Set its name, type and starting value in the Inspector.")
            .clicked()
        {
            self.add_field();
        }
        ui.label(
            RichText::new("In this chain (local variables)")
                .small()
                .strong(),
        );
        if locals.is_empty() {
            ui.label(
                RichText::new(if picked.is_some() {
                    "None here. A Local variable box before the picked box makes one."
                } else {
                    "Pick a box to see the local variables it can use."
                })
                .weak(),
            );
        }
        for (name, ty) in &locals {
            if let Some(op) = variable_row(
                ui,
                name,
                ty,
                true,
                "a local variable: it only exists inside this chain, from its Local variable box to the end of its block",
            ) {
                add = Some((op, name.clone()));
            }
        }
        ui.add_space(4.0);
        if let Some((op, name)) = add {
            self.add_named_box(op, &name);
        }
    }

    /// Add a variable box already naming `name`.
    pub(super) fn add_named_box(&mut self, op: Op, name: &str) {
        let at = match self.logic.next_at.take() {
            Some(at) => at,
            None => self.free_spot(&LogicNode::new(op)),
        };
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        let mut node = LogicNode::new(op);
        node.name = name.to_owned();
        let id = b.graph.add(node, at);
        self.logic.view.selected = [id].into();
        let what = if op == Op::GetVariable { "Read" } else { "Set" };
        self.logic.label(format!("Added {what} {name}"));
    }
}

/// One variable: its name, its type in C#, and Get and Set buttons. The
/// button pressed, if any.
fn variable_row(ui: &mut egui::Ui, name: &str, ty: &str, can_set: bool, what: &str) -> Option<Op> {
    let mut pressed = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).monospace().strong())
            .note(format!("{name}\n{ty}: {what}."));
        ui.label(RichText::new(ty).monospace().weak());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_enabled(can_set, egui::Button::new("Set").small())
                .note(format!(
                    "Set {name}\nAdds a Set variable box for {name}. C#: {name} = ...;"
                ))
                .disabled_note(format!("{name} is a constant, so it can't be set."))
                .clicked()
            {
                pressed = Some(Op::SetVariable);
            }
            if ui
                .add(egui::Button::new("Get").small())
                .note(format!(
                    "Get {name}\nAdds a Variable box that reads {name}. C#: {name}"
                ))
                .clicked()
            {
                pressed = Some(Op::GetVariable);
            }
        });
    });
    pressed
}
