//! Your own methods, enums and structs in the Inspector, each listed like
//! Fields: names, types, and the C# they become.

use eframe::egui::{self, RichText};
use tf_logic::{EnumDef, LogicNode, MethodDef, Op, Param, PinKind, StructDef};

use super::fields::type_picker;
use super::{DefPick, defs_of};
use crate::app::EditorApp;
use crate::help::Note;

/// What changed in one frame, so the boxes can follow it.
#[derive(Default)]
struct Edit {
    changed: bool,
    label: Option<String>,
    /// A method renamed: its boxes follow the new name.
    renamed: Option<(String, String)>,
    /// An enum or struct to take out.
    remove_type: Option<PinKind>,
    add_method: bool,
}

/// Rows for parameters or struct fields: a name and a type each.
fn params_editor(
    ui: &mut egui::Ui,
    salt: &str,
    what: &str,
    params: &mut Vec<Param>,
    defs: &tf_logic::Behaviour,
) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (i, p) in params.iter_mut().enumerate() {
        // The name on one row and the type under it, so the Inspector
        // stays its width.
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            changed |= ui
                .add(egui::TextEdit::singleline(&mut p.name).desired_width(120.0))
                .note(format!(
                    "{what} name\nC# style is camelCase, like maxHealth."
                ))
                .changed();
            if ui
                .small_button("Remove")
                .note(format!("Remove\nTakes this {} out.", what.to_lowercase()))
                .clicked()
            {
                remove = Some(i);
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            let mut k = p.kind;
            if type_picker(ui, (salt, i), &mut k, defs) {
                p.kind = k;
                changed = true;
            }
        });
    }
    if let Some(i) = remove {
        params.remove(i);
        changed = true;
    }
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if ui
            .small_button(format!("Add a {}", what.to_lowercase()))
            .note(format!(
                "Add a {}\nOne more, an int to start with.",
                what.to_lowercase()
            ))
            .clicked()
        {
            let mut name = format!("{}{}", what.to_lowercase(), params.len() + 1);
            name.retain(|c| c.is_ascii_alphanumeric());
            params.push(Param {
                name,
                kind: PinKind::Int,
            });
            changed = true;
        }
    });
    changed
}

/// A name not taken yet: `base`, `base2`, `base3`.
fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_owned();
    let mut n = 2;
    while taken(&name) {
        name = format!("{base}{n}");
        n += 1;
    }
    name
}

impl EditorApp {
    /// The Methods, Enums and Structs parts of the Inspector, or with
    /// `only` the one picked in the Logic list.
    pub(super) fn logic_defs(&mut self, ui: &mut egui::Ui, only: Option<DefPick>) {
        let plain = only.is_some();
        let one = |want: fn(usize) -> DefPick, i: usize| only.is_none_or(|o| o == want(i));
        let shows = |want: fn(usize) -> DefPick| {
            only.is_none_or(|o| std::mem::discriminant(&o) == std::mem::discriminant(&want(0)))
        };
        let Some(b) = self.logic.current() else {
            return;
        };
        let defs = defs_of(b);
        let uses: Vec<usize> = b.own_types().into_iter().map(|t| b.uses_of(t)).collect();
        let mut methods = b.methods.clone();
        let mut enums = b.enums.clone();
        let mut structs = b.structs.clone();
        let mut e = Edit::default();

        if shows(DefPick::Method) {
            crate::ui_kit::part(
                ui,
                plain,
                format!("Methods ({})", methods.len()),
                "logic_methods",
                false,
                |ui| {
                    ui.label(
                    RichText::new("Your own methods: a Method box starts each one's chain, Return gives back its value, and Call runs it. C# style is PascalCase, like AddScore.")
                        .weak(),
                );
                    let mut remove = None;
                    for (i, m) in methods.iter_mut().enumerate() {
                        if !one(DefPick::Method, i) {
                            continue;
                        }
                        if !plain {
                            ui.separator();
                        }
                        let old = m.name.clone();
                        ui.horizontal(|ui| {
                        ui.label("Name");
                        let (r, new_name) = crate::ui_kit::commit_text(ui, ("logic_method_name", i), &mut m.name, 120.0);
                        r.note("Name\nThe method's C# name. Its Method, Call and Return boxes follow a new name. Enter keeps it, Esc puts back the old one.");
                        if new_name {
                            e.changed = true;
                            e.renamed = Some((old.clone(), m.name.clone()));
                            e.label = Some(format!("Renamed the method {old}"));
                        }
                        if ui
                            .small_button("Delete")
                            .note("Delete\nRemoves this method. Boxes still naming it show in Things to fix. You can undo this.")
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                        ui.horizontal(|ui| {
                        let mut gives = m.returns.is_some();
                        if ui
                            .checkbox(&mut gives, "Gives back")
                            .note("Gives back\nTicked, the method gives back a value with Return, like int. Unticked it is void and gives back nothing.")
                            .changed()
                        {
                            m.returns = gives.then_some(PinKind::Int);
                            e.changed = true;
                        }
                        if let Some(mut k) = m.returns
                            && type_picker(ui, ("logic_method_returns", i), &mut k, &defs)
                        {
                            m.returns = Some(k);
                            e.changed = true;
                        }
                        if m.returns.is_none() {
                            ui.label(RichText::new("void").monospace().weak());
                        }
                    });
                        e.changed |= ui
                        .checkbox(&mut m.public, "Public")
                        .note("Public\nOther behaviours can run it with Call on, as enemy.Get<Enemy>().TakeDamage(10). Otherwise it is private, as C# advises for anything only these rules use.")
                        .changed();
                        ui.label("Parameters");
                        e.changed |= params_editor(
                            ui,
                            &format!("logic_param_{i}"),
                            "Parameter",
                            &mut m.params,
                            &defs,
                        );
                        ui.label(
                            RichText::new(tf_logic::csharp::method_line(&defs, m))
                                .monospace()
                                .weak(),
                        )
                        .note("In C#\nThe method's first line.");
                    }
                    if let Some(i) = remove {
                        let gone = methods.remove(i);
                        e.changed = true;
                        e.label = Some(format!("Deleted the method {}", gone.name));
                    }
                    ui.add_space(2.0);
                    if !plain
                    && ui
                    .button("Add a method")
                    .note("Add a method\nA new void method with no parameters, and its Method box on the canvas.")
                    .clicked()
                {
                    e.add_method = true;
                }
                },
            );
        }

        if shows(DefPick::Enum) {
            crate::ui_kit::part(
                ui,
                plain,
                format!("Enums ({})", enums.len()),
                "logic_enums",
                false,
                |ui| {
                    ui.label(
                    RichText::new("Your own enums: a type with a set of named values, like Weapon with Sword, Bow and Wand. Use them for fields, local variables and Switch.")
                        .weak(),
                );
                    let mut remove = None;
                    for (i, d) in enums.iter_mut().enumerate() {
                        if !one(DefPick::Enum, i) {
                            continue;
                        }
                        if !plain {
                            ui.separator();
                        }
                        ui.horizontal(|ui| {
                            ui.label("Name");
                            let (r, new_name) = crate::ui_kit::commit_text(
                                ui,
                                ("logic_enum_name", i),
                                &mut d.name,
                                120.0,
                            );
                            e.changed |= new_name;
                            r.note(
                                "Name\nThe enum's C# name. C# style is PascalCase, like Weapon.",
                            );
                            let used = uses.get(i).copied().unwrap_or(0);
                            if ui
                                .add_enabled(used == 0, egui::Button::new("Delete").small())
                                .note("Delete\nRemoves this enum. You can undo this.")
                                .disabled_note(used_note(used))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                        let mut drop = None;
                        for (v, name) in d.values.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            e.changed |= ui
                                .add(egui::TextEdit::singleline(name).desired_width(100.0))
                                .note("Value\nOne of the enum's values. C# style is PascalCase, like Sword.")
                                .changed();
                            if ui.small_button("Remove").note("Remove\nTakes this value out of the enum.").clicked() {
                                drop = Some(v);
                            }
                        });
                        }
                        if let Some(v) = drop {
                            d.values.remove(v);
                            e.changed = true;
                        }
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            if ui
                                .small_button("Add a value")
                                .note("Add a value\nOne more named value.")
                                .clicked()
                            {
                                let name = free_name("Value", |n| d.values.iter().any(|v| v == n));
                                d.values.push(name);
                                e.changed = true;
                            }
                        });
                        ui.label(
                            RichText::new(format!(
                                "public enum {} {{ {} }}",
                                d.name.trim(),
                                d.values.join(", ")
                            ))
                            .monospace()
                            .weak(),
                        );
                    }
                    if let Some(i) = remove {
                        e.remove_type = Some(PinKind::Enum(i as u8));
                    }
                    ui.add_space(2.0);
                    if !plain
                        && enums.len() < 200
                        && ui
                            .button("Add an enum")
                            .note("Add an enum\nA new enum with three values to rename.")
                            .clicked()
                    {
                        let name = free_name("Choice", |n| enums.iter().any(|d| d.name == n));
                        enums.push(EnumDef {
                            name,
                            values: vec!["First".into(), "Second".into(), "Third".into()],
                        });
                        e.changed = true;
                        e.label = Some("Added an enum".into());
                    }
                },
            );
        }

        let enum_count = enums.len();
        if shows(DefPick::Struct) {
            crate::ui_kit::part(
                ui,
                plain,
                format!("Structs ({})", structs.len()),
                "logic_structs",
                false,
                |ui| {
                    ui.label(
                    RichText::new("Your own structs: a type made of fields, like an Enemy with a name and health. A struct is copied when it is set, as in C#.")
                        .weak(),
                );
                    let mut remove = None;
                    for (i, d) in structs.iter_mut().enumerate() {
                        if !one(DefPick::Struct, i) {
                            continue;
                        }
                        if !plain {
                            ui.separator();
                        }
                        ui.horizontal(|ui| {
                            ui.label("Name");
                            let (r, new_name) = crate::ui_kit::commit_text(
                                ui,
                                ("logic_struct_name", i),
                                &mut d.name,
                                120.0,
                            );
                            e.changed |= new_name;
                            r.note(
                                "Name\nThe struct's C# name. C# style is PascalCase, like Enemy.",
                            );
                            let used = uses.get(enum_count + i).copied().unwrap_or(0);
                            if ui
                                .add_enabled(used == 0, egui::Button::new("Delete").small())
                                .note("Delete\nRemoves this struct. You can undo this.")
                                .disabled_note(used_note(used))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                        e.changed |= params_editor(
                            ui,
                            &format!("logic_struct_{i}"),
                            "Field",
                            &mut d.fields,
                            &defs,
                        );
                        let mut lines = format!("public struct {}\n{{", d.name.trim());
                        for f in &d.fields {
                            lines += &format!(
                                "\n    public {} {};",
                                defs.type_name(f.kind),
                                f.name.trim()
                            );
                        }
                        lines += "\n}";
                        ui.label(RichText::new(lines).monospace().weak());
                    }
                    if let Some(i) = remove {
                        e.remove_type = Some(PinKind::Struct(i as u8));
                    }
                    ui.add_space(2.0);
                    if !plain
                    && structs.len() < 200
                    && ui
                        .button("Add a struct")
                        .note("Add a struct\nA new struct with a name and a number to start with.")
                        .clicked()
                {
                    let name = free_name("Item", |n| structs.iter().any(|d| d.name == n));
                    structs.push(StructDef {
                        name,
                        fields: vec![
                            Param { name: "name".into(), kind: PinKind::Text },
                            Param { name: "amount".into(), kind: PinKind::Int },
                        ],
                    });
                    e.changed = true;
                    e.label = Some("Added a struct".into());
                }
                },
            );
        }

        if e.add_method {
            let at = self.logic.view.paste_spot(None);
            let Some(b) = self.logic.current_mut() else {
                return;
            };
            let name = free_name("NewMethod", |n| b.methods.iter().any(|m| m.name == n));
            b.methods.push(MethodDef {
                public: false,
                name: name.clone(),
                ..Default::default()
            });
            let mut node = LogicNode::new(Op::Method);
            node.name = name.clone();
            let id = b.graph.add(node, at);
            b.sync_boxes();
            self.logic.view.selected = [id].into();
            self.logic.label(format!("Added the method {name}"));
            self.message = format!(
                "Added the method {name} and its box. Link boxes after it, and run it with a Call box. You can undo this."
            );
            return;
        }
        if let Some(kind) = e.remove_type {
            let Some(b) = self.logic.current_mut() else {
                return;
            };
            let name = b.type_name(kind);
            if b.remove_type(kind) {
                self.logic.label(format!("Deleted {name}"));
            }
            return;
        }
        if !e.changed {
            return;
        }
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        if let Some((old, new)) = &e.renamed {
            for n in b.graph.nodes_mut() {
                let k = &mut n.kind;
                if matches!(k.op, Op::Method | Op::Call | Op::Return) && k.name.trim() == old.trim()
                {
                    k.name = new.trim().to_owned();
                }
            }
        }
        b.methods = methods;
        b.enums = enums;
        b.structs = structs;
        b.sync_boxes();
        self.logic
            .label(e.label.unwrap_or_else(|| "Changed your types".to_owned()));
    }
}

fn used_note(used: usize) -> String {
    format!(
        "Used in {used} place{}: fields, boxes, methods or struct fields. Change those first.",
        if used == 1 { "" } else { "s" }
    )
}

impl EditorApp {
    /// A new void method with no parameters, and its Method box.
    pub(super) fn add_method(&mut self) {
        let at = self.logic.view.paste_spot(None);
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        let name = free_name("NewMethod", |n| b.methods.iter().any(|m| m.name == n));
        b.methods.push(MethodDef {
            public: false,
            name: name.clone(),
            ..Default::default()
        });
        let mut node = LogicNode::new(Op::Method);
        node.name = name.clone();
        b.graph.add(node, at);
        b.sync_boxes();
        self.logic.label(format!("Added the method {name}"));
        self.message = format!(
            "Added the method {name} and its box. Change it in the Inspector, link boxes after it, and run it with a Call box. You can undo this."
        );
    }

    /// A new enum with three values to rename.
    pub(super) fn add_enum(&mut self) {
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        if b.enums.len() >= 200 {
            return;
        }
        let name = free_name("Choice", |n| b.enums.iter().any(|d| d.name == n));
        b.enums.push(EnumDef {
            name: name.clone(),
            values: vec!["First".into(), "Second".into(), "Third".into()],
        });
        b.sync_boxes();
        self.logic.label(format!("Added the enum {name}"));
    }

    /// A new struct with a name and a number to start with.
    pub(super) fn add_struct(&mut self) {
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        if b.structs.len() >= 200 {
            return;
        }
        let name = free_name("Item", |n| b.structs.iter().any(|d| d.name == n));
        b.structs.push(StructDef {
            name: name.clone(),
            fields: vec![
                Param {
                    name: "name".into(),
                    kind: PinKind::Text,
                },
                Param {
                    name: "amount".into(),
                    kind: PinKind::Int,
                },
            ],
        });
        b.sync_boxes();
        self.logic.label(format!("Added the struct {name}"));
    }
}
