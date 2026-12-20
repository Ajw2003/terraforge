//! The fields of a Logic graph in the Inspector: each one's name, C# type,
//! starting value, and whether it is public or a constant.

use eframe::egui::{self, RichText};
use tf_logic::{Behaviour, Elem, Field, Op, PinKind, Typing, VarRef};

use super::{defs_of, value_editor};
use crate::app::EditorApp;
use crate::help::Note;

/// A type picker: one value, a List or an array, and of which C# type,
/// the behaviour's own enums and structs included.
pub(super) fn type_picker(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug + Copy,
    kind: &mut PinKind,
    defs: &Behaviour,
) -> bool {
    const SHAPES: [(&str, &str); 3] = [
        (
            "one value",
            "One value\nThe variable holds one value, like float speed.",
        ),
        (
            "List",
            "List\nA list you can add to and take from while playing, like List<int> scores. In C# it is a class from System.Collections.Generic.",
        ),
        (
            "array",
            "Array\nA fixed number of slots, like int[] scores. The number of slots never changes once it is made.",
        ),
    ];
    let mut shape = match kind {
        PinKind::List(_) => 1,
        PinKind::Array(_) => 2,
        _ => 0,
    };
    let mut base = kind.elem().map_or(*kind, Elem::kind);
    let mut changed = false;
    egui::ComboBox::from_id_salt(("shape", salt))
        .selected_text(SHAPES[shape].0)
        .width(80.0)
        .show_ui(ui, |ui| {
            for (i, (word, note)) in SHAPES.iter().enumerate() {
                changed |= ui.selectable_value(&mut shape, i, *word).note(*note).changed();
            }
        })
        .response
        .note("Shape\nOne value, a List or an array. C# writes a List as List<int> and an array as int[].");
    egui::ComboBox::from_id_salt(salt)
        .selected_text(RichText::new(defs.type_name(base)).monospace())
        .show_ui(ui, |ui| {
            let own = defs.own_types();
            for k in PinKind::VALUES.into_iter().chain(own.iter().copied()) {
                if shape != 0 && Elem::of(k).is_none() {
                    continue;
                }
                let name = defs.type_name(k);
                let note = match k {
                    PinKind::Enum(_) => format!("{name}\nYour own enum, listed under Enums. {}", k.plain()),
                    PinKind::Struct(_) => format!("{name}\nYour own struct, listed under Structs. {}", k.plain()),
                    _ => format!("{name}\n{}", k.plain()),
                };
                changed |= ui
                    .selectable_value(&mut base, k, RichText::new(name).monospace())
                    .note(note)
                    .changed();
            }
        })
        .response
        .note("Type\nWhat the variable holds, by its C# name. Hover a type in the list for what it means.");
    if changed {
        let elem = Elem::of(base).unwrap_or(Elem::Float);
        *kind = match shape {
            1 => PinKind::List(elem),
            2 => PinKind::Array(elem),
            _ => base,
        };
        if shape != 0 {
            ui.label(RichText::new(defs.type_name(*kind)).monospace().weak());
        }
    }
    changed
}

impl EditorApp {
    /// Add a new float field and say where to change it.
    pub(super) fn add_field(&mut self) {
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        let mut name = "newField".to_owned();
        let mut n = 2;
        while b.field(&name).is_some() {
            name = format!("newField{n}");
            n += 1;
        }
        b.fields.push(Field::new(name.clone(), PinKind::Number));
        self.logic.label(format!("Added the field {name}"));
        self.message = format!(
            "Added the field {name} (float). Change its name, type and starting value under Fields in the Inspector. You can undo this."
        );
    }

    /// The Fields section of the Inspector.
    /// The Fields part of the Inspector, or with `only` that one field.
    pub(super) fn logic_fields(&mut self, ui: &mut egui::Ui, only: Option<usize>) {
        let Some(b) = self.logic.current() else {
            return;
        };
        let count = b.fields.len();
        let typing = Typing::of(b);
        let defs = defs_of(b);
        let plain = only.is_some();
        crate::ui_kit::part(
            ui,
            plain,
            format!("Fields ({count})"),
            "logic_fields",
            true,
            |ui| {
                ui.label(
                    RichText::new("Variables that belong to these rules and last while playing, one set for each thing they are on. In C# they are the class's fields.")
                        .weak(),
                );
                let Some(mut fields) = self.logic.current().map(|b| b.fields.clone()) else {
                    return;
                };
                let mut changed = false;
                let mut remove = None;
                let mut renamed: Option<(usize, String, String)> = None;
                for (i, f) in fields.iter_mut().enumerate() {
                    if only.is_some_and(|o| o != i) {
                        continue;
                    }
                    if !plain {
                        ui.separator();
                    }
                    let old = f.name.clone();
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        let (r, new_name) = crate::ui_kit::commit_text(ui, ("logic_field_name", i), &mut f.name, 120.0);
                        r.note("Name\nThe field's C# name: letters, digits and _, starting with a letter. C# style is camelCase, like highScore. Boxes using it follow a new name. Enter keeps it, Esc puts back the old one.");
                        if new_name {
                            changed = true;
                            renamed = Some((i, old.clone(), f.name.clone()));
                        }
                        if ui
                            .small_button("Delete")
                            .note("Delete\nRemoves this field. Boxes still naming it show in Things to fix. You can undo this.")
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Type");
                        let mut k = f.kind;
                        if type_picker(ui, ("logic_field_type", i), &mut k, &defs) {
                            f.set_kind(k);
                            if matches!(k, PinKind::Enum(_) | PinKind::Struct(_)) {
                                f.start = defs.default_value(k);
                            }
                            changed = true;
                        }
                    });
                    if f.kind == PinKind::Thing {
                        ui.label(
                            RichText::new("Starts as null: C# can't start a field with a thing. Set it in When play starts.")
                                .weak(),
                        );
                    } else {
                        let mut start = f.start.cast(f.kind);
                        if value_editor(ui, "Starts as", &mut start, &defs) {
                            f.start = start;
                            changed = true;
                        }
                    }
                    ui.horizontal(|ui| {
                        changed |= ui
                            .checkbox(&mut f.public, "Public")
                            .note("Public\nOther rules and Menus and HUD screens can read it. Otherwise it is private, as C# advises for anything only these rules use.")
                            .changed();
                        let can = f.kind.can_be_constant();
                        changed |= ui
                            .add_enabled(can, egui::Checkbox::new(&mut f.constant, "Constant"))
                            .note("Constant\nIt never changes while playing (C# const), like a speed you only tune here.")
                            .disabled_note("C# allows a constant only for int, float, double, bool, string and char.")
                            .changed();
                        changed |= ui
                            .add_enabled(!f.constant, egui::Checkbox::new(&mut f.shared, "Shared"))
                            .note("Shared\nOne value for every thing these rules are on, not one each (C# static): a count of enemies, a best score. Other rules read it with Field of and no Thing.")
                            .disabled_note("A constant is already shared: C# makes every const static.")
                            .changed();
                    });
                    let users = typing
                        .refs
                        .values()
                        .filter(|r| **r == VarRef::Field(i))
                        .count();
                    let line = tf_logic::csharp::field_line(&defs, f);
                    ui.label(RichText::new(line).monospace().weak())
                        .note(format!(
                            "In C#\n{users} box{} use{} it.",
                            if users == 1 { "" } else { "es" },
                            if users == 1 { "s" } else { "" }
                        ));
                }
                if let Some(i) = remove {
                    fields.remove(i);
                    changed = true;
                }
                ui.add_space(2.0);
                if !plain
                    && ui
                        .button("Add a field")
                        .note("Add a field\nA new float field, starting at 0.")
                        .clicked()
                {
                    self.add_field();
                    return;
                }
                if !changed {
                    return;
                }
                let refs = typing.refs.clone();
                let Some(b) = self.logic.current_mut() else {
                    return;
                };
                if let Some((i, old, new)) = &renamed {
                    // Boxes that meant this field follow its new name.
                    for n in b.graph.nodes_mut() {
                        let k = &mut n.kind;
                        let meant = refs.get(&n.id) == Some(&VarRef::Field(*i))
                            || (!refs.contains_key(&n.id)
                                && k.op.uses_variable()
                                && k.op != Op::LocalVariable
                                && k.name.trim() == old.trim());
                        if meant {
                            k.name = new.trim().to_owned();
                        }
                    }
                }
                b.fields = fields;
                // Boxes that set a struct's field follow the field's type.
                b.sync_boxes();
                self.logic.label(match renamed {
                    Some((_, old, new)) => format!("Renamed the field {old} to {new}"),
                    None => "Changed a field".to_owned(),
                });
            },
        );
    }
}
