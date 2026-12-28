//! The Inspector for a picked group, and the "In the group" line shown
//! for a thing that is in one.

use super::app::member_of;
use super::{Member, describe};
use crate::app::EditorApp;
use crate::help::Note;
use crate::modeling::ExportFormat;
use crate::ui_kit::{self, Kind};
use eframe::egui::{self, RichText};

/// A full-width button with a hover note.
fn wide_button(ui: &mut egui::Ui, label: &str, help: &str) -> bool {
    ui.add_sized([ui.available_width(), 26.0], egui::Button::new(label))
        .note(help)
        .clicked()
}

impl EditorApp {
    /// What a group holds, in words: "14 models: 10 here and 4 in Back row".
    pub fn group_holds(&self, g: u64) -> String {
        let ex = self.existing_things();
        let all = self.groups().things_in(g, &|m| ex.has(m));
        let Some(grp) = self.groups().get(g) else {
            return String::new();
        };
        let mut parts = Vec::new();
        let here: Vec<Member> = grp
            .members
            .iter()
            .copied()
            .filter(|m| !m.is_group() && ex.has(*m))
            .collect();
        let inner: Vec<u64> = grp
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Group(c) => Some(*c),
                _ => None,
            })
            .collect();
        if inner.is_empty() {
            return describe(&all);
        }
        if !here.is_empty() {
            parts.push(format!("{} here", here.len()));
        }
        for c in inner {
            let n = self.groups().things_in(c, &|m| ex.has(m)).len();
            parts.push(format!("{n} in {}", self.group_name(c)));
        }
        let list = match parts.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        };
        format!("{}: {list}", describe(&all))
    }

    /// The Inspector while a group is picked.
    pub fn group_inspector(&mut self, ui: &mut egui::Ui, g: u64) {
        let Some(grp) = self.groups().get(g).cloned() else {
            return;
        };
        ui_kit::heading(ui, Kind::Parts, &format!("Group: {}", grp.name));
        ui.label("Name");
        let id = ui.make_persistent_id(("group name", g));
        let mut name = ui
            .data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| grp.name.clone());
        let edit = ui
            .add_sized(
                [ui.available_width(), 24.0],
                egui::TextEdit::singleline(&mut name),
            )
            .note("The group's name in the In the scene list, and the parent's name in exports.");
        if edit.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, name.clone()));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
            if edit.lost_focus() {
                self.rename_group(g, &name);
            }
        }
        ui.label(format!("Holds {}.", self.group_holds(g)));
        match self.prefab_of_group(g).map(|p| p.name.clone()) {
            Some(p) => {
                ui.label(
                    RichText::new(format!("A copy of the prefab {p}."))
                        .color(crate::prefab_drawer::PREFAB_BLUE),
                );
                self.copy_buttons(ui, g);
            }
            None => {
                if ui
                    .button("Save as prefab")
                    .note("Save as prefab\nSaves the group and everything in it, down to its Logic, to the Prefabs tab. This group becomes its first copy.")
                    .clicked()
                {
                    self.save_as_prefab(Some(g));
                }
            }
        }
        ui.add_space(4.0);
        ui.columns(2, |cols| {
            let (label, help) = if grp.shown {
                ("Hide the group", "Hides everything in this group in the 3D view. Play and exports still have it.")
            } else {
                ("Show the group", "Shows the group again. Things hidden on their own stay hidden.")
            };
            if wide_button(&mut cols[0], label, help) {
                self.set_group_shown(g, !grp.shown);
            }
            if wide_button(
                &mut cols[1],
                "Ungroup",
                "Takes the folder away and keeps everything in it, where it is. Ctrl+Shift+G",
            ) {
                self.ungroup(g);
            }
            if wide_button(
                &mut cols[0],
                "Duplicate",
                "Copies the models in this group into a new group just after it, in the same place.",
            ) {
                self.duplicate_group(g);
            }
            if wide_button(
                &mut cols[1],
                "Delete",
                "Deletes this group and everything in it. Ctrl+Z brings it back. To keep what is in it, use Ungroup.",
            ) {
                self.delete_group(g);
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Move (W), Turn (E) and Resize (R) change everything in the group together, around its middle. One Ctrl+Z puts it all back.",
            )
            .weak(),
        );
        let ex = self.existing_things();
        let has_models = self
            .groups()
            .things_in(g, &|m| ex.has(m))
            .iter()
            .any(|m| matches!(m, Member::Model(_)));
        if has_models {
            ui.add_space(6.0);
            if matches!(
                self.models.doc.clip,
                Some(tf_model::clipboard::ModelClip::Settings(_))
            ) && wide_button(
                ui,
                "Paste settings onto its models",
                "Gives every model in this group the settings you copied from one model.",
            ) {
                self.paste_settings();
            }
            ui.horizontal(|ui| {
                ui.label("Export its models:");
                if ui
                    .button("For Unity (.fbx)")
                    .note("Writes this group's models to one .fbx in the exports folder, under a parent named after the group.")
                    .clicked()
                {
                    self.export_models(ExportFormat::Fbx);
                }
                if ui
                    .button(".glb")
                    .note("Writes this group's models to one .glb, under a parent named after the group.")
                    .clicked()
                {
                    self.export_models(ExportFormat::Glb);
                }
            });
        }
    }

    /// For one picked thing that is in a group: which group, and a button
    /// to pick all of it.
    pub fn in_group_row(&mut self, ui: &mut egui::Ui) {
        let Some(t) = self.active_thing() else {
            return;
        };
        let Some(g) = member_of(t).and_then(|m| self.groups().holder(m)) else {
            return;
        };
        let name = self.group_name(g);
        ui.horizontal(|ui| {
            ui.label(format!("In the group {name}"));
            if ui
                .button("Pick the whole group")
                .note("Picks everything in this group. Shift+click on it in the 3D view does the same.")
                .clicked()
            {
                self.pick_group(g, false);
            }
        });
        ui.separator();
    }
}
