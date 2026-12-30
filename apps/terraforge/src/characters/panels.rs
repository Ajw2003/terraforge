//! Characters mode in the Guide, the Inspector and the tool options strip.

use super::{Drag, DragWhat, RigStep};
use crate::app::{EditorApp, Tool};
use crate::gizmo::Space;
use crate::guide::StepState;
use crate::help::Note;
use crate::history::Snapshot;
use crate::settings::{Detail, GuidePacing};
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use tf_anim::character::SavedPose;
use tf_anim::samples::Sample;
use tf_anim::{BodyType, Pose, Skeleton, library};
use tf_core::glam::{EulerRot, Quat};

impl EditorApp {
    // ---- Guide ----------------------------------------------------------------

    pub fn character_guide(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Guide").strong());
        ui.label(RichText::new("Rig and animate a character").heading());

        // Buttons first, so they are always in view without scrolling.
        let doc = self.chars.doc.clone();
        let can_leave = doc.can_leave();
        let last = doc.step == RigStep::Play;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(doc.step != RigStep::Bring, egui::Button::new("Back"))
                .disabled_note("This is the first step.")
                .note("Go to the step before. Nothing you made is changed.")
                .clicked()
            {
                self.chars.doc.back_step();
                self.chars.preview = None;
                self.tool_for_step();
            }
            let label = if last { "Finish" } else { "Next step" };
            let next = ui.add_enabled(can_leave.is_ok(), egui::Button::new(label));
            let next = match can_leave {
                Ok(()) => next.note("Go to the next step."),
                Err(why) => next.disabled_note(why),
            };
            if next.clicked() {
                self.chars.preview = None;
                if last {
                    self.message = "Your character is ready. It stays in the scene.".into();
                    // Finishing the Rigging steps finishes a guide's step here too.
                    if self.guide_step_in(crate::layout::Mode::Characters) {
                        self.guide_next();
                    }
                } else {
                    self.chars.doc.next_step();
                    self.tool_for_step();
                }
            }
        });
        if let Err(why) = can_leave {
            ui.label(RichText::new(why).weak());
        }
        ui.add_space(4.0);

        let current = doc.step.index();
        let accent = ui.visuals().selection.bg_fill;
        let one_at_a_time = self.settings.guide_pacing == GuidePacing::OneAtATime;
        for (i, step) in RigStep::ALL.into_iter().enumerate() {
            if doc.skeleton_from_file && step.comes_with_skeleton() {
                // One line for the steps the file already did, to keep the list short.
                if step == RigStep::Face {
                    ui.label(
                        RichText::new("2 to 5. Make the skeleton   (Came with the file)").weak(),
                    )
                    .note(
                        "The file already had a skeleton and skin, so these steps were not needed.",
                    );
                }
                continue;
            }
            let state = match i.cmp(&current) {
                std::cmp::Ordering::Less => StepState::Done,
                std::cmp::Ordering::Equal => StepState::Current,
                std::cmp::Ordering::Greater => StepState::Next,
            };
            if state == StepState::Next && one_at_a_time {
                continue;
            }
            let text = format!("{}. {}   ({})", i + 1, step.name(), state.word());
            let text = match state {
                StepState::Seen | StepState::Done => RichText::new(text).weak(),
                StepState::Current => RichText::new(text).strong().color(accent),
                StepState::Next => RichText::new(text),
            };
            ui.label(text);
            if state == StepState::Current {
                ui.indent(("rig_how", i), |ui| ui.label(step.how()));
            }
        }
        if one_at_a_time {
            let left = RigStep::ALL.len() - current - 1;
            if left > 0 {
                ui.label(RichText::new(format!("{left} more after this.")).weak());
            }
        }
    }

    /// Pick the tool that the new step needs, so it is never hunted for.
    fn tool_for_step(&mut self) {
        self.tool = match self.chars.doc.step {
            RigStep::Markers => Tool::Markers,
            RigStep::Pose => Tool::Pose,
            _ => Tool::Look,
        };
    }

    // ---- Tool options strip ---------------------------------------------------

    pub fn character_tool_options(&mut self, ui: &mut egui::Ui) {
        match self.tool {
            Tool::Markers => {
                ui.checkbox(&mut self.chars.mirror, "Mirror left and right")
                    .note("Moving a dot on one side moves the matching dot on the other side too.");
                ui.separator();
                ui.label("Drag a dot, or click it for handles.")
                    .note("Arrows keep to X, Y or Z, squares to a flat plane, and the centre dot moves freely. Ctrl: steps, Shift: fine, Esc: put back.");
                ui.separator();
                ui.label("Space");
                ui.selectable_value(&mut self.gizmo.space, Space::World, Space::World.label())
                    .note("The handles point along the world's X, Y and Z.");
                ui.selectable_value(&mut self.gizmo.space, Space::Local, Space::Local.label())
                    .note("Local turns the handles with the character.");
            }
            Tool::AddJoints => {
                ui.checkbox(&mut self.chars.mirror, "Mirror left and right")
                    .note("Adding or removing a joint on one side does the other side too.");
                ui.separator();
                ui.label("Click a dot to pick it, then click the model to add a joint after it. Delete removes the picked joint.");
            }
            Tool::Pose => {
                ui.label("Drag a hand or foot and the arm or leg follows. Drag any other bone to point it. Click a bone for handles: rings turn it.");
                ui.separator();
                ui.label("Space");
                ui.selectable_value(&mut self.gizmo.space, Space::World, Space::World.label())
                    .note("The handles point along the world's X, Y and Z.");
                ui.selectable_value(&mut self.gizmo.space, Space::Local, Space::Local.label())
                    .note("Local uses the picked bone's own turn.");
            }
            _ => {}
        }
    }

    // ---- Inspector ------------------------------------------------------------

    pub fn character_inspector(&mut self, ui: &mut egui::Ui) {
        self.preview_box(ui);
        match &self.chars.doc.character {
            Some(ch) => {
                ui_kit::heading(ui, Kind::Start, &ch.name);
                ui.label(RichText::new(ch.summary()).weak());
            }
            None => {
                ui_kit::status(ui, ui_kit::Tone::Off, "No model yet");
            }
        }
        ui.separator();
        match self.chars.doc.step {
            RigStep::Bring => self.bring_section(ui),
            RigStep::Face => self.face_section(ui),
            RigStep::Body => self.body_section(ui),
            RigStep::Markers => self.markers_section(ui),
            RigStep::Skin => self.skin_section(ui),
            RigStep::Pose => self.pose_section(ui),
            RigStep::Play => self.play_section(ui),
        }
    }

    fn preview_box(&mut self, ui: &mut egui::Ui) {
        let Some(preview) = &self.chars.preview else {
            return;
        };
        let (text, apply) = (preview.describe(), preview.apply_label());
        let mut act = None;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(RichText::new("Preview").strong());
            ui.label(text);
            ui.label(RichText::new("Nothing has changed yet. You can undo this after.").weak());
            ui.horizontal(|ui| {
                if ui
                    .button(apply)
                    .note("Keep what the preview shows. It goes into History.")
                    .clicked()
                {
                    act = Some(true);
                }
                if ui
                    .button("Cancel")
                    .note("Close the preview. Nothing changes.")
                    .clicked()
                {
                    act = Some(false);
                }
            });
        });
        match act {
            Some(true) => self.apply_character_preview(),
            Some(false) => self.cancel_character_preview(),
            None => {}
        }
        ui.separator();
    }

    fn bring_section(&mut self, ui: &mut egui::Ui) {
        ui_kit::heading(ui, Kind::Start, "Bring in a model");
        ui_kit::does(
            ui,
            "Start with a person that walks, open your own model, or try the steps on a practice one.",
        );
        ui.add_space(4.0);
        // First: a player for a first game, with no rigging to learn.
        let ready = egui::Button::new(RichText::new("Ready-to-walk person").strong())
            .min_size(egui::vec2(ui.available_width(), 40.0))
            .fill(ui.visuals().selection.bg_fill.gamma_multiply(0.5));
        if ui
            .add(ready)
            .note("Brings in a person that already has its skeleton and walking clips, so it is your player straight away. Rigging a model of your own is in the steps on the left.")
            .clicked()
        {
            self.load_ready_person();
        }
        ui.label(RichText::new("Has a skeleton already. Press Play and walk.").weak());
        ui.add_space(6.0);
        if ui
            .add(
                egui::Button::new(RichText::new("Open a model file...").strong())
                    .fill(ui.visuals().selection.bg_fill.gamma_multiply(0.35)),
            )
            .note(
                "Pick a .glb, .gltf, .fbx or .obj file. You can also drop a file onto the window.",
            )
            .clicked()
        {
            self.open_model_dialog();
        }
        ui.label(RichText::new("glTF (.glb, .gltf) is best: it keeps skeletons and clips. FBX and OBJ bring in the shape only.").weak());
        ui.add_space(8.0);
        ui_kit::list_header(
            ui,
            Kind::Parts,
            "Practice models to rig yourself",
            Some(Sample::ALL.len()),
            |_| {},
        );
        for sample in Sample::ALL {
            let button =
                egui::Button::new(sample.label()).min_size(egui::vec2(ui.available_width(), 30.0));
            if ui.add(button).note(sample.help()).clicked() {
                self.load_sample(sample);
            }
        }
        if let Some(ch) = &self.chars.doc.character {
            ui.label(
                RichText::new(format!(
                    "Bringing in another model replaces {}. You can undo this.",
                    ch.name
                ))
                .weak(),
            );
        }
        for note in &self.chars.notes {
            ui.label(RichText::new(note).weak());
        }
    }

    fn face_section(&mut self, ui: &mut egui::Ui) {
        if self.chars.doc.is_rigged() {
            ui.label(
                RichText::new("The model already has a skeleton, so it is not turned here.").weak(),
            );
            return;
        }
        ui.label("Look at the model from the front (press F). It should stand upright with its face toward you.");
        if ui
            .button("Turn a quarter turn")
            .note("Turns the model 90° to its left, seen from above. Press again to keep turning.")
            .clicked()
        {
            self.turn_character();
        }
        if ui
            .button("Stand it up")
            .note("For models that lie on their back, which some programs save. Tips the model upright.")
            .clicked()
        {
            self.stand_character();
        }
        if ui.button("Show the whole character   F").clicked() {
            self.frame_character();
        }
    }

    fn body_section(&mut self, ui: &mut egui::Ui) {
        ui.label("What kind of body is it?");
        for body in BodyType::ALL {
            ui.radio_value(&mut self.chars.body_choice, body, body.label())
                .note(body.help());
        }
        ui.label(RichText::new(self.chars.body_choice.help()).weak());
        if self.chars.body_choice == BodyType::Chain {
            ui.label("Bones in the chain");
            ui.add(egui::Slider::new(&mut self.chars.chain_bones, 2..=32).suffix(" bones"))
                .note("More bones bend more smoothly. 8 suits most snakes and tails.");
        }
        let has_markers = self.chars.doc.markers.is_some();
        if ui
            .add_enabled(
                self.chars.doc.character.is_some(),
                egui::Button::new("Place joint markers"),
            )
            .disabled_note("Bring in a model first, under Bring in a model.")
            .note(
                "Shows a preview of where the joints would go. Nothing changes until you keep it.",
            )
            .clicked()
        {
            self.preview_markers();
        }
        if has_markers {
            ui.label(
                RichText::new("Placing markers again replaces the markers you have now.").weak(),
            );
        }
    }

    fn markers_section(&mut self, ui: &mut egui::Ui) {
        let Some(m) = &self.chars.doc.markers else {
            ui.label(
                RichText::new(
                    "No joint markers yet. Go back one step and press Place joint markers.",
                )
                .weak(),
            );
            return;
        };
        let count = m.handles().len();
        let is_chain = m.body == BodyType::Chain;
        let picked = self
            .chars
            .selected_marker
            .and_then(|id| m.handles().into_iter().find(|(h, _, _)| *h == id))
            .map(|(_, _, label)| label);
        ui.label(format!("{count} joint markers, {} bones.", m.bones.len()));
        ui.label(match picked {
            Some(label) => format!("Picked: {label}"),
            None => "Click a dot to pick it.".into(),
        });
        if self.tool != Tool::Markers
            && ui
                .button("Pick Move joint markers")
                .note("Chooses the tool that drags the dots. Key: 2")
                .clicked()
        {
            self.tool = Tool::Markers;
        }
        ui.checkbox(&mut self.chars.mirror, "Mirror left and right")
            .note("Moving, adding or removing a dot on one side does the other side too.");
        ui.checkbox(&mut self.chars.show_labels, "Show names under the mouse")
            .note("Shows the name of the joint or bone the mouse is over.");
        if is_chain
            && ui
                .button("Swap the chain ends")
                .note("Makes the other end the start of the chain. The start stays still and the rest follows it.")
                .clicked()
        {
            self.character_change("Swapped the chain ends", |d| {
                if let Some(m) = &mut d.markers {
                    m.swap_chain_ends();
                }
            });
        }
        self.picked_joint_box(ui);
        if self.chars.doc.is_rigged() {
            ui.label(RichText::new("The skeleton is already made. Moved markers change it only after you make it again in the next step.").weak());
        }
    }

    fn skin_section(&mut self, ui: &mut egui::Ui) {
        let rigged = self.chars.doc.is_rigged();
        let has_markers = self.chars.doc.markers.is_some();
        if self.settings.detail == Detail::Full {
            ui.label("Soft bends");
            ui.add(egui::Slider::new(&mut self.chars.softness, 0.0..=1.0))
                .note("0 makes sharp bends at the joints, like a robot. 1 makes soft, rounded bends, like skin.");
        }
        let label = if rigged {
            "Make skeleton and skin again"
        } else {
            "Make skeleton and skin"
        };
        if ui
            .add_enabled(has_markers, egui::Button::new(label))
            .note("Shows a preview of the skeleton. Keeping it joins every point of the model to the nearest bones (the skin).")
            .disabled_note("Needs joint markers. Go back to Pick the body type.")
            .clicked()
        {
            self.preview_skeleton();
        }
        if rigged {
            ui.checkbox(&mut self.chars.show_weights, "Show which bone moves each part")
                .note("Colours the model by bone. With a bone picked, bright parts move with it and grey parts do not.");
            ui.label(
                RichText::new("Pick Pose bones (key 3) and click a bone to see just its part.")
                    .weak(),
            );
        }
        if rigged && self.settings.detail == Detail::Full {
            self.rig_again_button(ui);
        }
    }

    fn rig_again_button(&mut self, ui: &mut egui::Ui) {
        if ui
            .button("Start rigging again")
            .note("Removes the skeleton, skin and clips, and keeps the model. You can undo this.")
            .clicked()
        {
            self.start_rigging_again();
        }
    }

    fn pose_section(&mut self, ui: &mut egui::Ui) {
        let Some(ch) = self.chars.doc.character.clone() else {
            return;
        };
        let (Some(skel), Some(body)) = (ch.skeleton.as_ref(), self.chars.doc.body()) else {
            ui.label(RichText::new("This model has no skeleton yet.").weak());
            return;
        };
        let current = self.chars.view_pose().unwrap_or_else(|| Pose::rest(skel));

        // What you need right now: the bone you picked.
        ui_kit::heading(ui, Kind::Start, "Picked bone");
        match self.chars.selected_bone {
            None => {
                ui.label(RichText::new("Pick Pose bones (key 3) and click a bone.").weak());
            }
            Some(b) => self.picked_bone_section(ui, skel, &current, b),
        }
        ui.add_space(6.0);

        let sections = Sections::new("pose").first_open("ready");
        sections.show(
            ui,
            "ready",
            Kind::Parts,
            "Ready-made poses",
            "Pick one, reset or mirror",
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    for recipe in library::poses(body) {
                        if ui.button(recipe.name).note(recipe.help).clicked() {
                            let pose = library::apply_pose(skel, &Pose::rest(skel), body, &recipe);
                            self.preview_pose(recipe.name.to_string(), pose);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .button("Reset whole pose")
                        .note("Puts every bone back how it was when the skeleton was made.")
                        .clicked()
                    {
                        self.character_change("Reset the pose", |d| {
                            d.pose = Some(Pose::rest(skel))
                        });
                    }
                    if ui
                    .button("Mirror the pose")
                    .note("Swaps left and right, so a raised left arm becomes a raised right arm.")
                    .clicked()
                {
                    let mirrored = current.mirrored(skel);
                    self.character_change("Mirrored the pose", |d| d.pose = Some(mirrored));
                }
                });
            },
        );
        if self.has_rig_controls() {
            sections.show(
                ui,
                "chains",
                Kind::Motion,
                "Arms, legs and back",
                "IK or FK for each limb",
                |ui| self.chain_modes_ui(ui),
            );
        }
        let summary = match ch.saved_poses.len() {
            0 => "None saved yet".to_string(),
            1 => "1 saved pose".to_string(),
            n => format!("{n} saved poses"),
        };
        sections.show(ui, "saved", Kind::Files, "Your poses", summary, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.chars.new_pose_name)
                        .hint_text("Name, such as Jumping")
                        .desired_width(150.0),
                );
                let name = self.chars.new_pose_name.trim().to_string();
                if ui
                    .add_enabled(!name.is_empty(), egui::Button::new("Save this pose"))
                    .note("Keeps the pose under this name, so you can use it again.")
                    .disabled_note("Type a name first.")
                    .clicked()
                {
                    let saved = SavedPose::capture(&name, skel, &current);
                    self.character_change(format!("Saved the pose {name}"), |d| {
                        if let Some(ch) = d.character_mut() {
                            ch.saved_poses.retain(|p| p.name != name);
                            ch.saved_poses.push(saved);
                        }
                    });
                    self.chars.new_pose_name.clear();
                }
            });
            if ch.saved_poses.is_empty() {
                ui.label(RichText::new("No saved poses yet.").weak());
            }
            for saved in &ch.saved_poses {
                if ui
                    .button(format!("Try: {}", saved.name))
                    .note("Shows this pose as a preview first.")
                    .clicked()
                {
                    self.preview_pose(saved.name.clone(), saved.to_pose(skel));
                }
            }
        });
        if self.settings.detail == Detail::Full {
            sections.show(
                ui,
                "rig_again",
                Kind::More,
                "Rig again",
                "Start the rig over",
                |ui| self.rig_again_button(ui),
            );
        }
    }

    /// The picked bone's name, its three angle sliders and Reset. Shared by
    /// Characters mode and Model mode's Inspector.
    pub(crate) fn picked_bone_section(
        &mut self,
        ui: &mut egui::Ui,
        skel: &Skeleton,
        current: &Pose,
        b: usize,
    ) {
        let bone = &skel.bones[b];
        ui.label(&bone.label);
        let rest = bone.rest.rotation;
        let rel = rest.inverse() * current.local[b].rotation;
        let (x, y, z) = rel.to_euler(EulerRot::XYZ);
        // Tiny values show as 0, not -0.
        let mut angles = [x, y, z].map(|a| if a.abs() < 1e-4 { 0.0 } else { a.to_degrees() });
        let names = [
            (
                "Tip forward or back (°)",
                "Turns the bone around the line from the character's left to right.",
            ),
            (
                "Turn left or right (°)",
                "Turns the bone around the up and down line.",
            ),
            (
                "Lean to the side (°)",
                "Turns the bone around the line from the character's front to back.",
            ),
        ];
        let mut changed = false;
        for (i, (name, help)) in names.iter().enumerate() {
            ui.label(*name).note(*help);
            let r = ui.add(egui::Slider::new(&mut angles[i], -180.0..=180.0).suffix("°"));
            changed |= self.track_slider(&r, &format!("Turned the {}", bone.label.to_lowercase()));
        }
        if changed {
            let [x, y, z] = angles.map(f32::to_radians);
            let mut pose = current.clone();
            pose.local[b].rotation = rest * Quat::from_euler(EulerRot::XYZ, x, y, z);
            if self.edit_clip_index().is_some() {
                // Model mode shows the clip being edited: key it at the
                // play head, as a bone drag does.
                self.chars.playing = false;
                self.set_shown_pose(pose, &[b]);
            } else {
                self.chars.doc.pose = Some(pose);
            }
        }
        if ui
            .button("Reset this bone")
            .note("Puts only this bone back how it was when the skeleton was made.")
            .clicked()
        {
            let mut pose = current.clone();
            pose.local[b] = skel.bones[b].rest;
            let label = format!("Reset the {}", skel.bones[b].label.to_lowercase());
            if self.edit_clip_index().is_some() {
                self.chars.playing = false;
                self.pose_change(label, pose, &[b]);
            } else {
                self.character_change(label, |d| d.pose = Some(pose));
            }
        }
    }

    /// Slider changes become one History line per drag (or per typed value).
    /// Returns true when the value changed this frame.
    pub(super) fn track_slider(&mut self, r: &egui::Response, label: &str) -> bool {
        if r.drag_started() {
            self.chars.drag = Some(Drag {
                before: self.chars.doc.clone(),
                label: label.to_string(),
                what: DragWhat::Slider,
                moved: false,
            });
        }
        if r.changed() {
            match &mut self.chars.drag {
                Some(d) if d.what == DragWhat::Slider => d.moved = true,
                _ => {
                    // Typed or arrow keys: one History line straight away.
                    // The change itself is made by the caller after this.
                    let before = self.chars.doc.clone();
                    self.history.push(label, Snapshot::characters(before));
                    self.message = format!("{label}. Ctrl+Z undoes it.");
                }
            }
        }
        if r.drag_stopped() {
            self.finish_drag();
        }
        r.changed()
    }

    fn play_section(&mut self, ui: &mut egui::Ui) {
        let Some(ch) = self.chars.doc.character.clone() else {
            return;
        };
        if !ch.is_rigged() {
            ui.label(RichText::new("This model has no skeleton yet.").weak());
            return;
        }
        // What you need right now: the clips, and playing the picked one.
        ui_kit::heading(ui, Kind::Start, "Clips");
        if ch.clips.is_empty() {
            ui.label(RichText::new("This character has no clips yet.").weak());
        }
        if ui
            .selectable_label(self.chars.clip.is_none(), "No clip (show the pose)")
            .clicked()
        {
            self.chars.clip = None;
            self.chars.playing = false;
        }
        for (i, clip) in ch.clips.iter().enumerate() {
            let text = format!("{}   {:.1} s", clip.name, clip.length);
            if ui
                .selectable_label(self.chars.clip == Some(i), text)
                .note("Shows this clip on the character.")
                .clicked()
            {
                self.chars.clip = Some(i);
                self.chars.time = 0.0;
                self.chars.anim.picked.clear();
                self.chars.anim.layer = None;
                self.chars.anim.trim = (0.0, clip.length);
            }
        }
        self.clip_list_tools(ui);
        let Some(index) = self.chars.clip else {
            ui.add_space(6.0);
            self.export_button(ui);
            return;
        };
        let Some(clip) = ch.clips.get(index) else {
            return;
        };

        ui.add_space(6.0);
        ui_kit::heading(ui, Kind::Play, &clip.name);
        ui.horizontal(|ui| {
            let label = if self.chars.playing { "Pause" } else { "Play" };
            if ui
                .button(label)
                .note("Start or stop the clip. Key: Space")
                .clicked()
            {
                self.toggle_playing();
            }
            if ui
                .button("Back to the start")
                .note("Moves to 0 s.")
                .clicked()
            {
                self.chars.time = 0.0;
            }
        });
        ui.label("Time");
        if ui
            .add(egui::Slider::new(&mut self.chars.time, 0.0..=clip.length).suffix(" s"))
            .changed()
        {
            self.chars.playing = false;
        }
        ui.label("Speed");
        ui.add(egui::Slider::new(&mut self.chars.speed, 0.1..=2.0).suffix(" x"))
            .note("1 x is normal speed. 0.5 x is half speed.");
        let mut looping = clip.looping;
        if ui
            .checkbox(&mut looping, "Play again from the start when it ends")
            .changed()
        {
            let what = if looping { "repeat" } else { "play once" };
            let name = clip.name.clone();
            self.character_change(format!("Set {name} to {what}"), |d| {
                if let Some(c) = d.character_mut().and_then(|c| c.clips.get_mut(index)) {
                    c.looping = looping;
                }
            });
        }
        if ui
            .button("Use this frame as the pose")
            .note("Copies the clip's pose at this time, so you can change it with Pose bones.")
            .clicked()
            && let Some(skel) = &ch.skeleton
        {
            let pose = clip.sample(skel, &Pose::rest(skel), self.chars.time);
            let label = format!("Used {} at {:.1} s as the pose", clip.name, self.chars.time);
            self.character_change(label, |d| d.pose = Some(pose));
            self.chars.clip = None;
            self.chars.playing = false;
        }
        ui.add_space(6.0);
        self.clip_tools(ui);
        ui.add_space(6.0);
        self.export_button(ui);
    }

    fn export_button(&mut self, ui: &mut egui::Ui) {
        if ui
            .button("Export for Unity (.glb)")
            .note("Saves the model, skeleton, clips and the current pose into the exports folder. Unity reads it with the glTFast package.")
            .clicked()
        {
            self.export_character();
        }
    }

    pub fn toggle_playing(&mut self) {
        if self.chars.active_clip().is_some() {
            self.chars.playing = !self.chars.playing;
            // A clip preview plays; other previews close.
            if !matches!(self.chars.preview, Some(super::Preview::Clip { .. })) {
                self.chars.preview = None;
            }
        } else {
            self.message = "Pick a clip first, on the Play and edit clips step.".into();
        }
    }
}
