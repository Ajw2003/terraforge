//! Controls in the Inspector: the game's own named controls, as entries in
//! Unity's Input Manager. One is a button (Input.GetButton("Shoot")) and,
//! with negative keys, an axis too (Input.GetAxis("Throttle")).

use eframe::egui::{self, RichText};
use tf_logic::input::{Control, split_keys};

use crate::app::EditorApp;
use crate::help::Note;

impl EditorApp {
    /// The Controls section: shared by every behaviour in the scene.
    pub(super) fn logic_controls(&mut self, ui: &mut egui::Ui) {
        let mut controls = self.logic.controls.clone();
        let mut label = None;
        egui::CollapsingHeader::new(format!("Controls ({})", controls.len()))
            .id_salt("logic_controls")
            .show(ui, |ui| {
                ui.label(
                    RichText::new("The game's own controls, shared by all its rules, as in Unity's Input Manager. Read one with Is input button held, or with Axis when it has negative keys. One called Jump or Fire1 takes the place of Unity's.")
                        .weak(),
                );
                let mut remove = None;
                for (i, c) in controls.iter_mut().enumerate() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        if ui
                            .add(egui::TextEdit::singleline(&mut c.name).desired_width(120.0))
                            .note("Name\nWhat boxes and C# call this control: Input.GetButton(\"Shoot\").")
                            .changed()
                        {
                            label = Some("Renamed a control".to_owned());
                        }
                        if ui
                            .small_button("Delete")
                            .note("Delete\nRemoves this control. Boxes still naming it show in Things to fix. You can undo this.")
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                    for (r, (row, keys, help)) in [
                        ("Keys", &mut c.keys, "Keys\nThe keys that press it, with commas between them: F, Mouse0. On an axis they push it to 1."),
                        ("Negative keys", &mut c.negative, "Negative keys\nLeave empty for a button. Keys here make it an axis too, pushed to -1 by these, like S for a throttle."),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.horizontal(|ui| {
                            ui.label(row);
                            // What is typed stays as typed while the box has
                            // the keyboard, so a comma can be typed.
                            let id = ui.make_persistent_id(("logic_control_keys", i, r));
                            let mut text = ui
                                .data(|d| d.get_temp::<String>(id))
                                .unwrap_or_else(|| keys.join(", "));
                            let resp = ui
                                .add(egui::TextEdit::singleline(&mut text).desired_width(140.0))
                                .note(help);
                            if resp.changed() {
                                *keys = split_keys(&text);
                                label = Some(format!("Changed the keys of {}", c.name.trim()));
                            }
                            if resp.has_focus() {
                                ui.data_mut(|d| d.insert_temp(id, text));
                            } else {
                                ui.data_mut(|d| d.remove::<String>(id));
                            }
                        });
                    }
                    let line = if c.negative.is_empty() {
                        format!("Input.GetButton(\"{}\")", c.name.trim())
                    } else {
                        format!(
                            "Input.GetButton(\"{0}\"), Input.GetAxis(\"{0}\")",
                            c.name.trim()
                        )
                    };
                    ui.label(RichText::new(line).monospace().weak())
                        .note("In C#\nHow a script reads this control.");
                }
                if let Some(i) = remove {
                    let gone = controls.remove(i);
                    label = Some(format!("Deleted the control {}", gone.name.trim()));
                }
                ui.add_space(2.0);
                if ui
                    .button("Add a control")
                    .note("Add a control\nA new button on the F key, to rename and give its own keys.")
                    .clicked()
                {
                    let mut n = 1;
                    let mut name = "Action".to_owned();
                    while controls.iter().any(|c| c.name.trim().eq_ignore_ascii_case(&name)) {
                        n += 1;
                        name = format!("Action{n}");
                    }
                    label = Some(format!("Added the control {name}"));
                    controls.push(Control {
                        name,
                        keys: vec!["F".into()],
                        negative: Vec::new(),
                    });
                }
            });
        if let Some(label) = label {
            self.logic.controls = controls;
            self.logic.label(label);
        }
    }
}
