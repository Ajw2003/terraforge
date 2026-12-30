//! Model mode's Scene list, Inspector and tool options.

use super::{Axis, ExportFormat, OpKind};
use crate::app::{EditorApp, Tool};
use crate::gizmo::{HandlePlace, Space};
use crate::help::Note;
use crate::history::Snapshot;
use crate::scene_groups::{Click, Member, RowSpot};
use crate::settings::Detail;
use crate::things::{Thing, ThingPlace, UndoPart};
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, Color32, RichText};
use tf_core::glam::{EulerRot, Quat, Vec3};
use tf_model::check::{self, FindingKind};
use tf_model::modifiers::{BoolOp, DecimateMode, Modifier, ModifierSlot};
use tf_model::ops::{self, DeleteWhat, MergeAt};
use tf_model::select::{edge_loop, edge_ring};
use tf_model::{ElementMode, MaterialSlot, MeshSelection, Primitive};

/// A full-width button with a hover note.
fn tool_button(ui: &mut egui::Ui, label: &str, help: &str) -> bool {
    ui.add_sized([ui.available_width(), 26.0], egui::Button::new(label))
        .note(help)
        .clicked()
}

impl EditorApp {
    /// The "In the scene" list in Model mode: models, placed objects, the
    /// character with its bones, and the ground. Click a row to pick it.
    pub fn model_list(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("In the scene").strong());
        // Scene mode draws the same search and filters above its world rows.
        if self.mode != crate::layout::Mode::Scene {
            self.hierarchy_filters(ui);
        }
        self.follow_pick(ui);
        use crate::hierarchy::Show;
        let show = crate::hierarchy::shown_kind(ui.ctx());
        let how = Click::from_keys(ui.input(|i| i.modifiers));
        let row_size = |ui: &egui::Ui| egui::vec2(ui.available_width(), 24.0);
        let mut spots = Vec::new();
        // The player first: the thing tuned most, never in a group. Its
        // body is the scene's character, whose bones show while it is picked.
        if crate::hierarchy::row_passes(ui.ctx(), "Player", Show::Player) {
            ui.label(RichText::new("Player").small().strong());
            let doc = &self.models.doc;
            let picked = doc.picked_character && doc.picked_bone.is_none();
            let body = match &self.chars.doc.character {
                Some(c) => c.name.clone(),
                None => self.play.player.kind.word().to_owned(),
            };
            let r = ui
                .horizontal(|ui| {
                    crate::hierarchy::kind_icon(ui, Show::Player, false, false);
                    let row = egui::Button::selectable(picked, format!("Player · {body}"))
                        .min_size(row_size(ui));
                    ui.add(row)
                        .note("Player\nWhere play starts and every value the player plays with. Click to pick. Ctrl+click adds it to what is picked, or takes it out. Double-click to show it in the view. Right-click for more. Its bones are listed below while it is picked.")
                })
                .inner;
            self.scroll_if_followed(ui, Thing::Character, &r);
            r.context_menu(|ui| self.thing_menu(ui, Thing::Character));
            if r.double_clicked() {
                self.frame_thing(Thing::Character);
            } else if r.clicked() {
                match how {
                    Click::Toggle => self.toggle_thing(Thing::Character),
                    Click::Range => self.pick_thing(Some(Thing::Character), true, false),
                    Click::Only => self.pick_thing(Some(Thing::Character), false, false),
                }
            }
            let bones: Vec<String> = match self.chars.doc.skeleton() {
                Some(s) if self.models.doc.picked_character && self.chars.doc.is_rigged() => {
                    s.bones.iter().map(|b| b.label.clone()).collect()
                }
                _ => Vec::new(),
            };
            ui.indent("bones", |ui| {
                for (b, label) in bones.into_iter().enumerate() {
                    let picked = self.models.doc.picked_bone == Some(b);
                    let row = egui::Button::selectable(picked, label).min_size(row_size(ui));
                    if ui.add(row).note("Click to pick this bone.").clicked() {
                        self.pick_thing(Some(Thing::Bone(b)), false, false);
                    }
                }
            });
        }
        ui.add_space(4.0);
        self.group_list(ui, how, &mut spots);
        let strip = self.group_drop_strip(ui);

        // Things in a group are listed in it, above; here only the rest.
        let groups = &self.models.doc.groups;
        let loose_models: Vec<u64> = self
            .models
            .doc
            .list
            .models
            .iter()
            .map(|m| m.id)
            .filter(|id| !groups.is_grouped(Member::Model(*id)))
            .collect();
        let loose_objects: Vec<u64> = self
            .scatter
            .placements
            .iter()
            .map(|i| i.id)
            .filter(|id| !groups.is_grouped(Member::Object(*id)))
            .collect();
        let any_grouped = groups.has_groups();

        let models_shown = show.shows(Show::Models);
        if models_shown {
            ui.add_space(4.0);
            ui.label(RichText::new("Models").small().strong());
        }
        if models_shown && loose_models.is_empty() {
            let empty = if self.models.doc.list.models.is_empty() {
                "No models yet. Add a shape in the Inspector."
            } else {
                "Every model is in a group."
            };
            ui.label(RichText::new(empty).weak());
        }
        for id in loose_models {
            let r = ui.horizontal(|ui| self.thing_row(ui, Thing::Model(id), how));
            spots.push(RowSpot {
                rect: r.response.rect,
                member: Member::Model(id),
                parent: None,
            });
        }

        let objects_shown = show.shows(Show::Objects);
        if objects_shown {
            ui.add_space(4.0);
            ui.label(RichText::new("Objects").small().strong());
        }
        if objects_shown && loose_objects.is_empty() {
            let empty = if any_grouped && !self.scatter.placements.is_empty() {
                "Every placed object is in a group."
            } else {
                "No placed objects. Scatter or drop them from the Library."
            };
            ui.label(RichText::new(empty).weak());
        }
        for id in loose_objects {
            let r = ui.horizontal(|ui| self.thing_row(ui, Thing::Object(id), how));
            spots.push(RowSpot {
                rect: r.response.rect,
                member: Member::Object(id),
                parent: None,
            });
        }

        if show.shows(Show::Sounds) {
            self.sound_list_rows(ui, how, &mut spots);
        }

        if self.mode != crate::layout::Mode::Scene {
            self.world_rows(ui);
        }
        if crate::hierarchy::row_passes(ui.ctx(), "Ground", Show::World) {
            ui.add_space(4.0);
            ui.label(RichText::new("Ground").small().strong());
            let row = egui::Button::selectable(self.models.doc.picked_ground, "Ground")
                .min_size(row_size(ui));
            if ui
                .add(row)
                .note("The terrain. Shape it with Sculpt ground.")
                .clicked()
            {
                self.pick_ground();
            }
        }
        self.drop_group_rows(ui, &spots, strip);
    }

    pub fn model_tool_options(&mut self, ui: &mut egui::Ui) {
        match self.tool {
            Tool::Move | Tool::Turn | Tool::Resize | Tool::Transform => {
                ui.label("Free drag keeps to");
                for a in Axis::ALL {
                    ui.selectable_value(&mut self.models.axis, a, a.label());
                }
                ui.separator();
                ui.label("Point");
                ui.selectable_value(&mut self.gizmo.space, Space::World, Space::World.label())
                    .note("The handles point along the world's X, Y and Z. X swaps.");
                ui.selectable_value(&mut self.gizmo.space, Space::Local, Space::Local.label())
                    .note("Local uses the picked thing's own turn. X swaps.");
                if !self.editing_shape() {
                    ui.separator();
                    ui.label("Sit");
                    for place in [HandlePlace::Middle, HandlePlace::Origin] {
                        ui.selectable_value(&mut self.gizmo.place, place, place.label())
                            .note(match place {
                                HandlePlace::Middle => {
                                    "The handles sit in the middle of everything picked. Z swaps."
                                }
                                HandlePlace::Origin => {
                                    "The handles sit on the origin of the thing picked last. Z swaps."
                                }
                            });
                    }
                }
            }
            Tool::Knife => {
                ui.label("Click points on edges or corners, then press Enter to cut.");
                if ui
                    .add_enabled(self.models.knife.len() >= 2, egui::Button::new("Cut"))
                    .disabled_note("Click at least two points on edges or corners first.")
                    .clicked()
                {
                    self.finish_knife();
                }
            }
            Tool::Select => {
                ui.label("Click or drag a box. Shift adds, Ctrl takes away.");
                ui.checkbox(&mut self.models.see_through, "See through")
                    .note("Also picks points and faces on the far side of the model.");
            }
            _ => {
                ui.label("Left drag turns around the models. Right drag and W A S D fly.");
            }
        }
    }

    pub fn model_inspector(&mut self, ui: &mut egui::Ui) {
        self.finish_thing_row_drag(
            ui.input(|i| i.pointer.any_down()),
            ui.memory(|m| m.focused()),
        );
        if self.tool == Tool::PaintTexture && self.models.pending.is_none() {
            self.paint_inspector(ui);
            return;
        }
        if self.models.pending.is_some() {
            self.pending_panel(ui);
            return;
        }
        if self.tool == Tool::Sculpt {
            self.sculpt_panel(ui);
            return;
        }
        self.add_shape_section(ui);
        self.add_sound_section(ui);
        ui.separator();
        if let Some(g) = self.picked_group() {
            return self.group_inspector(ui, g);
        }
        self.in_group_row(ui);
        match self.active_thing() {
            Some(Thing::Object(id)) => return self.object_rows(ui, id),
            Some(Thing::Character) => return self.character_rows(ui),
            Some(Thing::Bone(b)) => return self.bone_rows(ui, b),
            Some(Thing::Sound(id)) => return self.sound_rows(ui, id),
            _ => {}
        }
        if self.models.doc.picked_ground {
            ui_kit::heading(ui, Kind::Start, "Ground");
            ui.label(RichText::new("The ground is shaped with Sculpt ground.").weak());
            if ui
                .button("Sculpt ground")
                .note("Picks the Sculpt ground tool. Its settings show here.")
                .clicked()
            {
                self.tool = Tool::Sculpt;
            }
            return;
        }
        if self.models.doc.active_model().is_none() {
            ui.label(
                RichText::new(
                    "Pick something in the In the scene list or with the Select tool to change it.",
                )
                .weak(),
            );
            self.copy_paste_row(ui);
            return;
        }
        ui.horizontal(|ui| {
            let editing = self.models.doc.editing;
            if ui
                .add(egui::Button::selectable(!editing, "Whole models"))
                .note("Move, turn and resize whole models, and set their modifiers and materials. Key: Tab")
                .clicked()
                && editing
            {
                self.toggle_edit_shape();
            }
            if ui
                .add(egui::Button::selectable(editing, "Edit shape"))
                .note("Change the model's points, edges and faces. Key: Tab")
                .clicked()
                && !editing
            {
                self.toggle_edit_shape();
            }
        });
        ui.separator();
        // Sliders and buttons here change the model in place; redraw the
        // finished shape (modifiers and all) whenever they did.
        let before = self.models.doc.active_model().cloned();
        if self.models.doc.editing {
            self.edit_shape_sections(ui);
        } else {
            self.whole_model_sections(ui);
        }
        if self.models.doc.active_model() != before.as_ref() {
            self.models.touch();
        }
    }

    // ---- Objects, the character and bones ----------------------------------

    /// Three numbers in a row, each drag one History line.
    fn xyz_row(&mut self, ui: &mut egui::Ui, v: &mut Vec3, label: &str, part: UndoPart) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            for (c, value) in ["x", "y", "z"].iter().zip(v.as_mut()) {
                ui.label(*c);
                let r = ui.add(egui::DragValue::new(value).speed(0.05).max_decimals(3));
                self.thing_row_drag(&r, label, part);
                changed |= r.changed();
            }
        });
        changed
    }

    /// Turn (degrees) and size rows. Returns true when either changed.
    fn turn_size_rows(
        &mut self,
        ui: &mut egui::Ui,
        turn: &mut f32,
        size: &mut f32,
        name: &str,
        part: UndoPart,
    ) -> bool {
        ui.label("Turn (°)");
        let r = ui.add(
            egui::DragValue::new(turn)
                .speed(1.0)
                .max_decimals(1)
                .suffix("°"),
        );
        self.thing_row_drag(&r, &format!("Turned {name}"), part);
        let mut changed = r.changed();
        ui.label("Size (x)");
        let r = ui.add(
            egui::DragValue::new(size)
                .speed(0.01)
                .range(0.01..=1000.0)
                .max_decimals(3),
        );
        self.thing_row_drag(&r, &format!("Resized {name}"), part);
        changed |= r.changed();
        changed
    }

    /// The Inspector for what is picked in the "In the scene" list, for
    /// Scene mode: a group, an object, the character, a bone or a sound.
    /// False when nothing there is picked.
    pub(crate) fn thing_inspector(&mut self, ui: &mut egui::Ui) -> bool {
        if let Some(g) = self.picked_group() {
            self.group_inspector(ui, g);
            return true;
        }
        self.finish_thing_row_drag(
            ui.input(|i| i.pointer.any_down()),
            ui.memory(|m| m.focused()),
        );
        match self.active_thing() {
            Some(Thing::Object(id)) => self.object_rows(ui, id),
            Some(Thing::Character) => self.character_rows(ui),
            Some(Thing::Bone(b)) => self.bone_rows(ui, b),
            Some(Thing::Sound(id)) => self.sound_rows(ui, id),
            // A model picked in Scene mode: its whole-model settings, as in
            // Model mode (its shape is edited there).
            Some(Thing::Model(_)) => {
                let before = self.models.doc.active_model().cloned();
                self.whole_model_sections(ui);
                if self.models.doc.active_model() != before.as_ref() {
                    self.models.touch();
                }
            }
            None => return false,
        }
        true
    }

    fn object_rows(&mut self, ui: &mut egui::Ui, id: u64) {
        let thing = Thing::Object(id);
        let (Some(place), Some(inst)) = (
            self.thing_place(thing),
            self.scatter.placements.get(id).copied(),
        ) else {
            return;
        };
        let name = self.thing_name(thing);
        ui_kit::heading(ui, Kind::Start, &name);
        let mut position = place.position;
        let mut turn = inst.yaw.to_degrees();
        let mut size = inst.scale;
        ui.label("Place (m)");
        let mut changed = self.xyz_row(
            ui,
            &mut position,
            &format!("Moved {name}"),
            UndoPart::Objects,
        );
        changed |= self.turn_size_rows(ui, &mut turn, &mut size, &name, UndoPart::Objects);
        if changed {
            self.set_thing_place(
                thing,
                ThingPlace {
                    position,
                    turn: Quat::from_rotation_y(turn.to_radians()),
                    size: Vec3::splat(size),
                },
            );
        }
        if ui
            .button("Stand on ground")
            .note("Puts its base back on the ground.")
            .clicked()
        {
            let before = self.scatter.placements.clone();
            if let Some(i) = self.scatter.placements.get_mut(id) {
                i.sink = 0.0;
            }
            if self.scatter.placements != before {
                let label = format!("Stood {name} on the ground");
                self.history.push(label.clone(), Snapshot::objects(before));
                self.scatter.objects_dirty = true;
                self.message = format!("{label}. Ctrl+Z undoes it.");
            }
        }
        if ui
            .button("Make an editable copy")
            .note("Adds a model you can edit, made from this object's shape, at its place.")
            .clicked()
        {
            self.make_editable_copy(id);
        }
        let asset = self
            .scatter
            .library
            .get(tf_assets::AssetId(inst.object))
            .map(|a| (a.key.clone(), a.category, a.name.clone()));
        if let Some((key, category, object_name)) = asset {
            ui.separator();
            self.material_slot(ui, key.clone(), &format!("every {object_name}"));
            ui.separator();
            let sections = ui_kit::Sections::new("object_physics");
            self.physics_section(
                ui,
                &sections,
                &key,
                Some(category),
                &format!("every {object_name}"),
            );
            // Rules on a Library object are on every copy of it, as its physics is.
            self.logic_part(ui, &sections, &key, &format!("every {object_name}"), &[]);
        }
    }

    fn character_rows(&mut self, ui: &mut egui::Ui) {
        let Some(place) = self.thing_place(Thing::Character) else {
            return;
        };
        let home = self.character_home();
        let name = self.thing_name(Thing::Character);
        ui_kit::heading(ui, Kind::Start, "Player");
        match &self.chars.doc.character {
            Some(ch) => {
                ui.label(format!("Its body is the character {}.", ch.name))
                    .note("The character is the player's body: third-person play walks as it.");
                let key = crate::material_uses::character_key(&ch.name);
                self.material_slot(ui, key, &name.clone());
            }
            None => {
                ui.label(
                    RichText::new(
                        "No character yet, so a practice person walks in third-person. Bring one in from Characters mode.",
                    )
                    .weak(),
                );
            }
        }
        let mut position = place.position;
        let mut turn = home.turn;
        let mut size = home.size;
        ui.label("Position (m)");
        let mut changed = self.xyz_row(
            ui,
            &mut position,
            &format!("Moved {name}"),
            UndoPart::Characters,
        );
        changed |= self.turn_size_rows(ui, &mut turn, &mut size, &name, UndoPart::Characters);
        if changed {
            self.set_thing_place(
                Thing::Character,
                ThingPlace {
                    position,
                    turn: Quat::from_rotation_y(turn.to_radians()),
                    size: Vec3::splat(size),
                },
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Stand on ground")
                .note("Puts its feet on the ground where it stands.")
                .clicked()
            {
                let min_y = self
                    .chars
                    .doc
                    .character
                    .as_ref()
                    .map_or(0.0, |c| c.mesh.bounds().0.y);
                let ground = self.terrain.sample(home.position.x, home.position.z);
                let stood = crate::characters::CharacterPlace {
                    position: Vec3::new(
                        home.position.x,
                        ground - min_y * home.size,
                        home.position.z,
                    ),
                    turn: home.turn,
                    size: home.size,
                };
                self.character_change(format!("Stood {name} on the ground"), |d| {
                    d.place = Some(stood);
                });
            }
            if ui
                .button("Frame")
                .note("Moves the camera to show the player from its front.")
                .clicked()
            {
                self.frame_player();
            }
            if ui
                .button("Go to Characters mode")
                .note("Rigging and clips are there.")
                .clicked()
            {
                self.set_mode(crate::layout::Mode::Characters);
            }
        });
        ui.separator();
        self.player_sections(ui);
    }

    fn bone_rows(&mut self, ui: &mut egui::Ui, b: usize) {
        let Some(ch) = self.chars.doc.character.clone() else {
            return;
        };
        let Some(skel) = ch.skeleton.as_ref() else {
            return;
        };
        let current = self
            .chars
            .view_pose()
            .unwrap_or_else(|| tf_anim::Pose::rest(skel));
        self.picked_bone_section(ui, skel, &current, b);
    }

    fn pending_panel(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.models.pending.clone() else {
            return;
        };
        ui_kit::heading(ui, Kind::Start, &format!("Preview: {}", p.kind.label()));
        let mut changed = false;
        let mut amount = p.amount;
        let mut count = p.count;
        let mut each = p.each;
        if let Some(label) = p.kind.amount_label() {
            ui.label(label);
            let slider = match p.kind {
                OpKind::LoopCut => egui::Slider::new(&mut amount, -1.0..=1.0),
                OpKind::MergeByDistance => {
                    egui::Slider::new(&mut amount, 0.0..=0.1).logarithmic(true)
                }
                _ => {
                    egui::Slider::new(&mut amount, -2.0..=2.0).clamping(egui::SliderClamping::Never)
                }
            };
            changed |= ui.add(slider).changed();
        }
        if let Some(label) = p.kind.count_label() {
            ui.label(label);
            changed |= ui.add(egui::Slider::new(&mut count, 1..=12)).changed();
        }
        if p.kind == OpKind::Inset {
            changed |= ui.checkbox(&mut each, "Each face on its own").changed();
        }
        if changed && let Some(pm) = &mut self.models.pending {
            pm.amount = amount;
            pm.count = count;
            pm.each = each;
            self.rerun_model_op();
        }
        match &self.models.pending.as_ref().map(|p| p.outcome.clone()) {
            Some(Ok(text)) => {
                ui.label(format!("{text} You can undo this."));
            }
            Some(Err(why)) => {
                ui.label(RichText::new(why).color(ui.visuals().warn_fg_color));
            }
            None => {}
        }
        ui.horizontal(|ui| {
            if ui
                .button("Apply")
                .note("Makes the change. Key: Enter. Ctrl+Z undoes it.")
                .clicked()
            {
                self.apply_model_op();
            }
            if ui
                .button("Cancel")
                .note("Drops the preview. Nothing changes. Key: Esc.")
                .clicked()
            {
                self.cancel_model_op();
            }
        });
    }

    fn add_shape_section(&mut self, ui: &mut egui::Ui) {
        ui_kit::heading(ui, Kind::Parts, "Add a shape");
        let presets = Primitive::presets();
        let choice = self.models.shape_choice.min(presets.len() - 1);
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("shape_choice")
                .selected_text(presets[choice].0)
                .show_ui(ui, |ui| {
                    for (i, (name, _)) in presets.iter().enumerate() {
                        ui.selectable_value(&mut self.models.shape_choice, i, *name);
                    }
                });
            if ui
                .button("Add")
                .note("Puts the shape on the ground in the middle of the view. Ctrl+Z undoes it.")
                .clicked()
            {
                let (name, shape) = presets[self.models.shape_choice.min(presets.len() - 1)];
                self.add_shape(name, shape);
            }
        });
    }

    fn copy_paste_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Copy")
                .note("Copies the picked models, or picked parts in Edit shape. Ctrl+C")
                .clicked()
            {
                self.model_copy(&ui.ctx().clone());
            }
            let paste_help = match &self.models.doc.clip {
                Some(c) => format!("Pastes {}. Ctrl+V", c.describe()),
                None => "Nothing copied yet. Ctrl+V".into(),
            };
            if ui
                .add_enabled(self.models.doc.clip.is_some(), egui::Button::new("Paste"))
                .disabled_note("Copy a model first (Ctrl+C).")
                .note(paste_help)
                .clicked()
            {
                self.model_paste();
            }
        });
    }

    // ---- Whole models ------------------------------------------------------

    fn whole_model_sections(&mut self, ui: &mut egui::Ui) {
        let full = self.settings.detail == Detail::Full;
        let Some(id) = self.models.doc.active else {
            return;
        };
        let others: Vec<(u64, String)> = self
            .models
            .doc
            .list
            .models
            .iter()
            .filter(|m| m.id != id)
            .map(|m| (m.id, m.name.clone()))
            .collect();
        let stats = self.models.world_mesh(id).map(check::stats);
        // What you need right now: the picked model and what to do with it.
        let (n_mods, n_mats) = {
            let Some(m) = self.models.doc.list.get_mut(id) else {
                return;
            };
            ui_kit::heading(ui, Kind::Start, &m.name.clone());
            ui.label("Name");
            let r = ui.text_edit_singleline(&mut m.name);
            ui_kit::name_text(&r, "Name", &m.name);
            if let Some(s) = stats {
                let with = if m.modifiers.iter().any(|slot| slot.enabled) {
                    " (with modifiers)"
                } else {
                    ""
                };
                ui.label(
                    RichText::new(format!(
                        "{}, {}, {}{with}.",
                        super::plural(s.faces, "face"),
                        super::plural(s.triangles, "triangle"),
                        super::plural(s.points, "point")
                    ))
                    .weak(),
                );
            }
            (m.modifiers.len(), m.mesh.materials.len().max(1))
        };
        ui.columns(2, |cols| {
            if tool_button(
                &mut cols[0],
                "Duplicate",
                "Copies the picked models in the same place, then Move. Ctrl+D or Shift+D",
            ) {
                self.duplicate_models();
            }
            if tool_button(
                &mut cols[1],
                "Delete",
                "Deletes the picked models. Key: Delete. Ctrl+Z brings them back.",
            ) {
                self.delete_models();
            }
            if tool_button(
                &mut cols[0],
                "Join",
                "Joins the other picked models into the one you picked last. Ctrl+J",
            ) {
                self.join_models();
            }
            if tool_button(
                &mut cols[1],
                "Frame",
                "Moves the camera to show the picked models. Key: F",
            ) {
                self.frame_models();
            }
            if tool_button(
                &mut cols[0],
                "Group",
                "Puts the picked models, objects and sounds in a new group in the In the scene list, so they can be picked together. Nothing moves. Ctrl+G",
            ) {
                self.group_picked();
            }
        });
        self.copy_paste_row(ui);
        ui.add_space(6.0);

        let sections = Sections::new("whole_model").first_open("modifiers");
        let summary = self
            .models
            .doc
            .list
            .get_mut(id)
            .map(|m| {
                let t = m.transform.translation;
                format!("At {:.1}, {:.1}, {:.1} m", t.x, t.y, t.z)
            })
            .unwrap_or_default();
        sections.show(
            ui,
            "place",
            Kind::Motion,
            "Place, turn and size",
            summary,
            |ui| {
                let Some(m) = self.models.doc.list.get_mut(id) else {
                    return;
                };
                let t = &mut m.transform;
                ui.label("Place (m)");
                ui.horizontal(|ui| {
                    for (c, v) in ["x", "y", "z"].iter().zip(t.translation.as_mut()) {
                        ui.label(*c);
                        let r = ui.add(egui::DragValue::new(v).speed(0.05).max_decimals(3));
                        ui_kit::name_number(&r, &format!("Place {c}"), f64::from(*v));
                    }
                });
                ui.label("Turn (degrees)");
                let (ex, ey, ez) = t.rotation.to_euler(EulerRot::YXZ);
                let mut deg = Vec3::new(ey.to_degrees(), ex.to_degrees(), ez.to_degrees());
                let mut turned = false;
                ui.horizontal(|ui| {
                    for (c, v) in ["x", "y", "z"].iter().zip(deg.as_mut()) {
                        ui.label(*c);
                        turned |= ui
                            .add(egui::DragValue::new(v).speed(1.0).max_decimals(1))
                            .changed();
                    }
                });
                if turned {
                    t.rotation = Quat::from_euler(
                        EulerRot::YXZ,
                        deg.y.to_radians(),
                        deg.x.to_radians(),
                        deg.z.to_radians(),
                    );
                }
                ui.label("Size");
                ui.horizontal(|ui| {
                    for (c, v) in ["x", "y", "z"].iter().zip(t.scale.as_mut()) {
                        ui.label(*c);
                        let r = ui.add(
                            egui::DragValue::new(v)
                                .speed(0.01)
                                .range(0.001..=1000.0)
                                .max_decimals(3),
                        );
                        ui_kit::name_number(&r, &format!("Size {c}"), f64::from(*v));
                    }
                });
            },
        );
        sections.show(ui, "shading", Kind::Look, "Shading", "Smooth, flat or auto smooth", |ui| {
            if let Some(m) = self.models.doc.list.get_mut(id) {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Smooth")
                        .note("Shades every face smoothly.")
                        .clicked()
                    {
                        for f in &mut m.mesh.faces {
                            f.smooth = true;
                        }
                    }
                    if ui
                        .button("Flat")
                        .note("Shades every face flat, like cut stone.")
                        .clicked()
                    {
                        for f in &mut m.mesh.faces {
                            f.smooth = false;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut self.models.auto_smooth_angle)
                        .range(1.0..=180.0)
                        .suffix("°"),
                );
                if ui
                    .button("Auto smooth")
                    .note("Smooth shading, with hard edges where faces meet at more than this angle.")
                    .clicked()
                {
                    let a = self.models.auto_smooth_angle;
                    self.model_step("Auto smooth", |doc| {
                        let m = doc
                            .active
                            .and_then(|i| doc.list.get_mut(i))
                            .ok_or("Pick a model first.")?;
                        ops::auto_smooth(&mut m.mesh, a);
                        Ok(())
                    });
                }
            });
        });
        let summary = super::plural(n_mods, "modifier");
        sections.show(ui, "modifiers", Kind::Parts, "Modifiers", summary, |ui| {
            self.modifier_section(ui, id, &others)
        });
        let summary = super::plural(n_mats, "material slot");
        sections.show(ui, "materials", Kind::Look, "Materials", summary, |ui| {
            self.material_section(ui, id)
        });
        let model_name = self
            .models
            .doc
            .list
            .get(id)
            .map_or_else(|| "the model".to_owned(), |m| m.name.clone());
        self.physics_section(
            ui,
            &sections,
            &crate::physics_ui::model_key(id),
            None,
            &model_name,
        );
        self.logic_part(
            ui,
            &sections,
            &crate::physics_ui::model_key(id),
            &model_name,
            &[],
        );
        sections.show(
            ui,
            "copy_settings",
            Kind::More,
            "Copy settings to other models",
            "Modifiers, materials, place and more",
            |ui| {
                let p = &mut self.models.pick;
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut p.modifiers, "Modifiers");
                    ui.checkbox(&mut p.materials, "Materials");
                    ui.checkbox(&mut p.shading, "Shading");
                    ui.checkbox(&mut p.place, "Place");
                    ui.checkbox(&mut p.turn, "Turn");
                    ui.checkbox(&mut p.size, "Size");
                });
                ui.horizontal(|ui| {
                    if ui
                        .button("Copy settings")
                        .note("Takes the ticked settings from the active model.")
                        .clicked()
                    {
                        self.copy_settings();
                    }
                    let can = matches!(
                        self.models.doc.clip,
                        Some(tf_model::clipboard::ModelClip::Settings(_))
                    );
                    if ui
                        .add_enabled(can, egui::Button::new("Paste settings"))
                        .disabled_note("Press Copy settings on a model first.")
                        .note("Puts the copied settings onto every picked model.")
                        .clicked()
                    {
                        self.paste_settings();
                    }
                });
            },
        );
        sections.show(ui, "export", Kind::Files, "Export", "For Unity (.fbx) or .glb", |ui| {
            ui.checkbox(&mut self.models.export_to_origin, "Put it at 0 0 0 in the file")
                .note("Moves the export so the middle of its base sits at 0 0 0, so a prop arrives in Unity ready to place. Your scene is not changed.");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Export for Unity (.fbx)")
                    .note("Saves the picked models (or all) with modifiers applied to the exports folder. Unity opens .fbx on its own.")
                    .clicked()
                {
                    self.export_models(ExportFormat::Fbx);
                }
                if ui
                    .button("Export .glb")
                    .note("glTF: for Unity with the glTFast package, Godot, Blender and the web.")
                    .clicked()
                {
                    self.export_models(ExportFormat::Glb);
                }
                if full && ui.button("Export .obj").note("Plain shapes, UVs and colours for other tools.").clicked() {
                    self.export_models(ExportFormat::Obj);
                }
            });
        });
        sections.show(
            ui,
            "check",
            Kind::More,
            "Check for problems",
            "Holes, flipped faces, doubled points",
            |ui| self.check_section(ui),
        );
    }

    fn modifier_section(&mut self, ui: &mut egui::Ui, id: u64, others: &[(u64, String)]) {
        ui.label(RichText::new("Changes that run on a copy of the shape, top to bottom. The shape itself stays as you built it until you apply them.").weak());
        let mut add: Option<Modifier> = None;
        egui::ComboBox::from_id_salt("add_modifier")
            .selected_text("Add a modifier...")
            .height(400.0)
            .show_ui(ui, |ui| {
                for m in Modifier::all_defaults() {
                    if ui
                        .selectable_label(false, m.label())
                        .note(m.help())
                        .clicked()
                    {
                        add = Some(m);
                    }
                }
            });
        if let Some(m) = add {
            let label = format!("Added the {} modifier", m.label());
            self.model_step(&label, |doc| {
                doc.list
                    .get_mut(id)
                    .ok_or("Pick a model first.")?
                    .modifiers
                    .push(ModifierSlot::new(m));
                Ok(())
            });
        }
        let held_back = self.models.held_back(id);
        let Some(model) = self.models.doc.list.get_mut(id) else {
            return;
        };
        let mut action: Option<(usize, &'static str)> = None;
        let n = model.modifiers.len();
        for (i, slot) in model.modifiers.iter_mut().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut slot.enabled, "").note("Switch this modifier on or off.");
                    ui.label(RichText::new(slot.modifier.label()).strong()).note(slot.modifier.help());
                });
                if slot.enabled && held_back.get(i).copied().unwrap_or(false) {
                    ui.label(
                        RichText::new(held_back_note(&slot.modifier))
                            .color(ui.visuals().warn_fg_color),
                    );
                }
                modifier_settings(ui, &mut slot.modifier, others);
                ui.horizontal(|ui| {
                    if ui.add_enabled(i > 0, egui::Button::new("Up")).disabled_note("This modifier is already at the top.").clicked() {
                        action = Some((i, "up"));
                    }
                    if ui.add_enabled(i + 1 < n, egui::Button::new("Down")).disabled_note("This modifier is already at the bottom.").clicked() {
                        action = Some((i, "down"));
                    }
                    if ui
                        .add_enabled(i == 0, egui::Button::new("Apply")).disabled_note("Only the top modifier can be applied, as in Blender. Move this one up first.")
                        .note("Bakes this modifier into the shape. Only the top one can be applied, as in Blender.")
                        .clicked()
                    {
                        action = Some((i, "apply"));
                    }
                    if ui.button("Remove").clicked() {
                        action = Some((i, "remove"));
                    }
                });
            });
        }
        if let Some((i, what)) = action {
            let label = match what {
                "up" | "down" => "Moved a modifier",
                "apply" => "Applied a modifier",
                _ => "Removed a modifier",
            };
            self.model_step(label, |doc| {
                let world_of = |list: &tf_model::ModelList,
                                o: u64|
                 -> Option<(tf_model::Mesh, tf_core::glam::Mat4)> {
                    let m = list.get(o)?;
                    let none = |_: u64| None;
                    Some((m.evaluated(&none), m.transform.matrix()))
                };
                let snapshot = doc.list.clone();
                let m = doc.list.get_mut(id).ok_or("Pick a model first.")?;
                match what {
                    "up" => m.modifiers.swap(i, i - 1),
                    "down" => m.modifiers.swap(i, i + 1),
                    "apply" => {
                        let lookup = |o: u64| {
                            if o == id {
                                None
                            } else {
                                world_of(&snapshot, o)
                            }
                        };
                        let world = m.transform.matrix();
                        tf_model::modifiers::apply_first(
                            &mut m.mesh,
                            &mut m.modifiers,
                            1,
                            world,
                            &lookup,
                        );
                    }
                    _ => {
                        m.modifiers.remove(i);
                    }
                }
                doc.sel = MeshSelection::default();
                Ok(())
            });
        }
        if n > 1 && ui.button("Apply all modifiers").clicked() {
            self.apply_all_modifiers();
        }
    }

    fn material_section(&mut self, ui: &mut egui::Ui, id: u64) {
        ui.label(RichText::new("Each slot becomes one material in Unity, in this order.").weak());
        let Some(m) = self.models.doc.list.get_mut(id) else {
            return;
        };
        if m.mesh.materials.is_empty() {
            m.mesh.materials.push(MaterialSlot::default());
        }
        let mut remove = None;
        let count = m.mesh.materials.len();
        for (i, slot) in m.mesh.materials.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}.", i + 1));
                let mut rgb = [slot.color[0], slot.color[1], slot.color[2]];
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    slot.color = [rgb[0], rgb[1], rgb[2], slot.color[3]];
                }
                ui.add(egui::TextEdit::singleline(&mut slot.name).desired_width(110.0));
                if count > 1 && ui.small_button("Remove").clicked() {
                    remove = Some(i);
                }
            });
            if let Some(node) = &slot.node_material {
                ui.label(RichText::new(format!("Node material: {node}")).weak());
            }
        }
        if let Some(i) = remove {
            m.mesh.materials.remove(i);
            for f in &mut m.mesh.faces {
                if f.material as usize == i {
                    f.material = 0;
                } else if f.material as usize > i {
                    f.material -= 1;
                }
            }
        }
        if ui.button("Add a material slot").clicked() {
            let n = m.mesh.materials.len() + 1;
            m.mesh.materials.push(MaterialSlot {
                name: format!("Material {n}"),
                ..Default::default()
            });
        }
    }

    fn check_section(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Finds things that look wrong in game engines: holes, flipped faces, doubled points.")
                .weak(),
        );
        if ui.button("Check this model").clicked() {
            let found = self
                .models
                .doc
                .active_model()
                .map(|m| check::check_mesh(&m.mesh))
                .unwrap_or_default();
            self.message = if found.is_empty() {
                "No problems found.".into()
            } else {
                format!("Found {}.", super::plural(found.len(), "kind of problem"))
            };
            self.models.findings = Some(found);
        }
        let Some(findings) = self.models.findings.clone() else {
            return;
        };
        let open = self
            .models
            .doc
            .active_model()
            .map(|m| check::open_edges(&m.mesh))
            .unwrap_or_default();
        if findings.is_empty() && open.is_empty() {
            ui.label("No problems found.");
        }
        for f in findings {
            ui.label(&f.message);
            ui.horizontal(|ui| {
                if (!f.verts.is_empty() || !f.edges.is_empty() || !f.faces.is_empty())
                    && ui.button("Show").clicked()
                {
                    let f2 = f.clone();
                    let keep = self.models.findings.clone();
                    if !self.models.doc.editing {
                        self.toggle_edit_shape();
                    }
                    self.model_select(|mesh, _, _| {
                        let mut s = MeshSelection::from_faces(mesh, f2.faces.iter().copied());
                        s.verts.extend(f2.verts.iter().copied());
                        s.edges.extend(f2.edges.iter().copied());
                        for e in &f2.edges {
                            s.verts.insert(e.0);
                            s.verts.insert(e.1);
                        }
                        s
                    });
                    self.models.findings = keep;
                }
                if let Some(label) = f.kind.fix_label()
                    && ui.button(label).clicked()
                {
                    let kind = f.kind;
                    let faces = f.faces.clone();
                    self.model_step(label, |doc| {
                        let m = doc
                            .active
                            .and_then(|i| doc.list.get_mut(i))
                            .ok_or("Pick a model first.")?;
                        match kind {
                            FindingKind::FlippedNeighbours | FindingKind::InsideOut => {
                                ops::recalculate_outside(&mut m.mesh, None);
                            }
                            FindingKind::DoublePoints | FindingKind::ZeroArea => {
                                ops::merge_by_distance(&mut m.mesh, None, 1e-4);
                            }
                            FindingKind::LoosePoints => {
                                m.mesh.loose_edges.clear();
                                m.mesh.remove_unused_vertices();
                            }
                            FindingKind::NotFlat => {
                                ops::triangulate(&mut m.mesh, Some(&faces)).map_err(|e| e.0)?;
                            }
                            FindingKind::TooManyFacesOnEdge => {}
                        }
                        doc.sel = MeshSelection::default();
                        Ok(())
                    });
                    self.models.findings = None;
                }
            });
        }
        if !open.is_empty() {
            ui.label(format!(
                "{} {} an opening (a hole). Fine for flat parts like leaves; a solid prop should have none.",
                super::plural(open.len(), "edge"),
                if open.len() == 1 { "is the edge of" } else { "are the edges of" }
            ));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Show").note("Picks the edges around the holes.").clicked() {
                    // Picking changes no shape, so the list stays up.
                    let keep = self.models.findings.clone();
                    if !self.models.doc.editing {
                        self.toggle_edit_shape();
                    }
                    self.model_select(|mesh, _, mode| {
                        MeshSelection::from_edges(mesh, open.iter().copied()).flushed(mesh, mode)
                    });
                    self.models.findings = keep;
                }
                if ui
                    .button("Fill the holes")
                    .note("Puts one face across each hole.")
                    .clicked()
                {
                    self.model_step("Filled holes", |doc| {
                        let m = doc
                            .active
                            .and_then(|i| doc.list.get_mut(i))
                            .ok_or("Pick a model first.")?;
                        if ops::fill_holes(&mut m.mesh) == 0 {
                            return Err("These openings are not closed loops, so they can't be filled in one go. Pick points around one and use Fill.".into());
                        }
                        doc.sel = MeshSelection::default();
                        Ok(())
                    });
                    self.models.findings = None;
                }
            });
        }
    }

    // ---- Edit shape --------------------------------------------------------

    fn edit_shape_sections(&mut self, ui: &mut egui::Ui) {
        let full = self.settings.detail == Detail::Full;
        // What you need right now: what to pick and what is picked.
        ui_kit::heading(ui, Kind::Start, "Pick");
        ui.horizontal(|ui| {
            for mode in [ElementMode::Vertex, ElementMode::Edge, ElementMode::Face] {
                if ui
                    .add(egui::Button::selectable(
                        self.models.doc.element == mode,
                        mode.label(),
                    ))
                    .note(match mode {
                        ElementMode::Vertex => "Pick single points (corners).",
                        ElementMode::Edge => "Pick edges between points.",
                        ElementMode::Face => "Pick whole faces.",
                    })
                    .clicked()
                {
                    self.set_element_mode(mode);
                }
            }
        });
        let words = super::describe_sel(&self.models.doc.sel, self.models.doc.element);
        ui.label(RichText::new(format!("Picked: {words}")).weak());
        ui.columns(3, |c| {
            if tool_button(&mut c[0], "All", "Picks everything. Key: A") {
                self.model_select(|m, _, _| MeshSelection::all(m));
            }
            if tool_button(&mut c[1], "None", "Picks nothing. Key: Alt+A") {
                self.model_select(|_, _, _| MeshSelection::default());
            }
            if tool_button(&mut c[2], "Invert", "Picks what is not picked, and drops what is. Ctrl+I") {
                self.model_select(|m, s, mode| s.inverted(m, mode));
            }
            if tool_button(&mut c[0], "Linked", "Adds everything joined to what is picked. Ctrl+L") {
                self.model_select(|m, s, mode| s.linked(m, mode));
            }
            if tool_button(&mut c[1], "Grow", "One ring more around what is picked.") {
                self.model_select(|m, s, mode| s.grown(m, mode));
            }
            if tool_button(&mut c[2], "Shrink", "One ring less.") {
                self.model_select(|m, s, mode| s.shrunk(m, mode));
            }
            if tool_button(&mut c[0], "Edge loop", "Picks the loop that runs through the picked edge. Alt+click in Blender.") {
                self.model_select(|m, s, mode| match s.edges.iter().next() {
                    Some(&e) => MeshSelection::from_edges(m, edge_loop(m, e)).flushed(m, mode),
                    None => s.clone(),
                });
            }
            if tool_button(&mut c[1], "Edge ring", "Picks the edges across the faces next to the picked edge. Ctrl+Alt+click in Blender.") {
                self.model_select(|m, s, mode| match s.edges.iter().next() {
                    Some(&e) => MeshSelection::from_edges(m, edge_ring(m, e).0.into_iter().map(|r| r.edge())).flushed(m, mode),
                    None => s.clone(),
                });
            }
        });
        self.copy_paste_row(ui);
        ui.add_space(6.0);

        let sections = Sections::new("edit_shape").first_open("tools");
        sections.show(
            ui,
            "tools",
            Kind::Shape,
            "Shape tools",
            "Extrude, cut, bevel and more",
            |ui| {
                ui.label(RichText::new("Tools with amounts show a preview first.").weak());
                ui.columns(2, |c| {
                    if tool_button(
                        &mut c[0],
                        "Extrude",
                        "Pulls the picked faces, edges or points out, making new sides. Key: E",
                    ) {
                        self.start_model_op(OpKind::Extrude);
                    }
                    if tool_button(
                        &mut c[1],
                        "Inset",
                        "Makes a smaller face inside the picked faces. Key: I",
                    ) {
                        self.start_model_op(OpKind::Inset);
                    }
                    if tool_button(
                        &mut c[0],
                        "Bevel",
                        "Rounds or cuts off the picked edges. Ctrl+B",
                    ) {
                        self.start_model_op(OpKind::Bevel);
                    }
                    if tool_button(
                        &mut c[1],
                        "Loop cut",
                        "Cuts a ring around the model across the picked edge. Ctrl+R",
                    ) {
                        self.start_model_op(OpKind::LoopCut);
                    }
                    if tool_button(
                        &mut c[0],
                        "Subdivide",
                        "Cuts the picked faces or edges into smaller ones.",
                    ) {
                        self.start_model_op(OpKind::Subdivide);
                    }
                    if tool_button(
                        &mut c[1],
                        "Merge",
                        "Joins the picked points into one, in their middle. Key: M",
                    ) {
                        self.model_edit("Merged points", |m, s| {
                            ops::merge(m, &s.vert_list(), MergeAt::Centre)
                        });
                    }
                    if tool_button(
                        &mut c[0],
                        "Bridge",
                        "Joins two picked edge loops (or two faces) with a tube.",
                    ) {
                        self.model_edit("Bridged edge loops", ops::bridge);
                    }
                    if tool_button(
                        &mut c[1],
                        "Fill",
                        "Makes a face from the picked edges or points.",
                    ) {
                        self.model_edit("Filled a face", ops::fill);
                    }
                    if tool_button(
                        &mut c[0],
                        "Connect",
                        "Joins two picked points on the same face with a new edge. Key: J",
                    ) {
                        self.model_edit("Connected points", |m, s| ops::connect(m, &s.vert_list()));
                    }
                    if tool_button(
                        &mut c[1],
                        "Duplicate",
                        "Copies the picked parts in the same place, then Move. Shift+D",
                    ) {
                        self.model_edit("Duplicated parts", ops::duplicate);
                        self.tool = Tool::Move;
                    }
                    if tool_button(
                        &mut c[0],
                        "Delete",
                        "Deletes what is picked (points, edges or faces). Key: X or Delete",
                    ) {
                        self.delete_parts();
                    }
                    if tool_button(
                        &mut c[1],
                        "Dissolve edges",
                        "Removes the picked edges and joins the faces on each side.",
                    ) {
                        self.model_edit("Dissolved edges", |m, s| ops::dissolve_edges(m, &s.edges));
                    }
                });
                if full {
                    ui.columns(2, |c| {
                        if tool_button(
                            &mut c[0],
                            "Extrude each face",
                            "Pulls each picked face out on its own.",
                        ) {
                            self.start_model_op(OpKind::ExtrudeEach);
                        }
                        if tool_button(
                            &mut c[1],
                            "Merge touching",
                            "Joins points closer than a distance (Merge by distance).",
                        ) {
                            self.start_model_op(OpKind::MergeByDistance);
                        }
                        if tool_button(
                            &mut c[0],
                            "Delete only faces",
                            "Removes the faces but keeps their edges.",
                        ) {
                            self.model_edit("Deleted faces only", |m, s| {
                                ops::delete(m, s, DeleteWhat::OnlyFaces)
                            });
                        }
                        if tool_button(
                            &mut c[1],
                            "Triangulate",
                            "Cuts the picked faces into triangles. Ctrl+T",
                        ) {
                            self.model_edit("Cut into triangles", |m, s| {
                                ops::triangulate(m, Some(&s.faces))
                            });
                        }
                    });
                }
            },
        );
        sections.show(
            ui,
            "faces",
            Kind::Parts,
            "Faces and edges",
            "Flip, shading, hard edges, materials",
            |ui| {
                ui.columns(2, |c| {
                    if tool_button(&mut c[0], "Flip", "Turns the picked faces round.") {
                        self.model_edit("Flipped faces", |m, s| {
                            ops::flip_faces(m, &s.faces);
                            Ok(s.clone())
                        });
                    }
                    if tool_button(
                        &mut c[1],
                        "Point outside",
                        "Makes all faces point outwards (Recalculate normals). Shift+N",
                    ) {
                        self.model_edit("Made faces point outside", |m, s| {
                            let only = (!s.faces.is_empty()).then_some(&s.faces);
                            ops::recalculate_outside(m, only);
                            Ok(s.clone())
                        });
                    }
                    if tool_button(&mut c[0], "Smooth", "Smooth shading on the picked faces.") {
                        self.model_edit("Smooth shading", |m, s| {
                            ops::set_smooth(m, &s.faces, true);
                            Ok(s.clone())
                        });
                    }
                    if tool_button(&mut c[1], "Flat", "Flat shading on the picked faces.") {
                        self.model_edit("Flat shading", |m, s| {
                            ops::set_smooth(m, &s.faces, false);
                            Ok(s.clone())
                        });
                    }
                    if tool_button(
                        &mut c[0],
                        "Mark hard edge",
                        "Smooth shading stops at the picked edges.",
                    ) {
                        self.model_edit("Marked hard edges", |m, s| {
                            ops::set_sharp(m, &s.edges, true);
                            Ok(s.clone())
                        });
                    }
                    if tool_button(
                        &mut c[1],
                        "Clear hard edge",
                        "The picked edges shade smoothly again.",
                    ) {
                        self.model_edit("Cleared hard edges", |m, s| {
                            ops::set_sharp(m, &s.edges, false);
                            Ok(s.clone())
                        });
                    }
                });
                // Material slot for picked faces.
                let slots: Vec<String> = self
                    .models
                    .doc
                    .active_model()
                    .map(|m| m.mesh.materials.iter().map(|s| s.name.clone()).collect())
                    .unwrap_or_default();
                if slots.len() > 1 {
                    ui.horizontal(|ui| {
                        let choice = (self.models.slot_choice as usize).min(slots.len() - 1);
                        egui::ComboBox::from_id_salt("slot_choice")
                            .selected_text(&slots[choice])
                            .show_ui(ui, |ui| {
                                for (i, s) in slots.iter().enumerate() {
                                    ui.selectable_value(&mut self.models.slot_choice, i as u16, s);
                                }
                            });
                        if ui.button("Give picked faces this material").clicked() {
                            let slot = self.models.slot_choice;
                            self.model_edit("Set the material of faces", |m, s| {
                                ops::set_material(m, &s.faces, slot);
                                Ok(s.clone())
                            });
                        }
                    });
                }
            },
        );
        sections.show(
            ui,
            "uv",
            Kind::Look,
            "UV map",
            "Seams and unwrapping",
            |ui| self.uv_section(ui),
        );
        sections.show(
            ui,
            "check",
            Kind::More,
            "Check for problems",
            "Holes, flipped faces, doubled points",
            |ui| self.check_section(ui),
        );
    }

    pub(super) fn delete_parts(&mut self) {
        let what = match self.models.doc.element {
            ElementMode::Vertex => DeleteWhat::Points,
            ElementMode::Edge => DeleteWhat::Edges,
            ElementMode::Face => DeleteWhat::Faces,
        };
        let words = super::describe_sel(&self.models.doc.sel, self.models.doc.element);
        self.model_edit(&format!("Deleted {words}"), |m, s| ops::delete(m, s, what));
    }

    fn uv_section(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("How a flat picture (texture) wraps onto the model.").weak());
        ui.columns(2, |c| {
            if tool_button(&mut c[0], "Mark seam", "UV unwrapping cuts the map open along the picked edges. Shown red.") {
                self.model_edit("Marked seams", |m, s| {
                    ops::set_seam(m, &s.edges, true);
                    Ok(s.clone())
                });
            }
            if tool_button(&mut c[1], "Clear seam", "Removes seams from the picked edges.") {
                self.model_edit("Cleared seams", |m, s| {
                    ops::set_seam(m, &s.edges, false);
                    Ok(s.clone())
                });
            }
            if tool_button(&mut c[0], "Unwrap", "Lays the picked faces (or all) flat, cutting along seams, with little stretching.") {
                let mut report = None;
                self.model_edit("Unwrapped the UV map", |m, s| {
                    let only = (!s.faces.is_empty()).then_some(&s.faces);
                    report = Some(tf_model::uv::unwrap(m, only, 0.02));
                    Ok(s.clone())
                });
                if let Some(r) = report {
                    self.message = r.message();
                }
            }
            if tool_button(&mut c[1], "Smart project", "Cuts the faces into pieces by the way they face and lays them flat. Good for boxes and props, no seams needed.") {
                let mut pieces = 0;
                self.model_edit("Smart UV project", |m, s| {
                    let only = (!s.faces.is_empty()).then_some(&s.faces);
                    pieces = tf_model::uv::smart_project(m, only, 66.0, 0.02);
                    Ok(s.clone())
                });
                if pieces > 0 {
                    self.message = format!("Laid the faces flat in {}. Ctrl+Z undoes it.", super::plural(pieces, "piece"));
                }
            }
            if tool_button(&mut c[0], "Seams from map", "Marks seams wherever the current UV map is cut.") {
                self.model_edit("Marked seams from the UV map", |m, s| {
                    tf_model::uv::seams_from_map(m);
                    Ok(s.clone())
                });
            }
            if tool_button(&mut c[1], "Reset", "Each picked face gets the whole square.") {
                self.model_edit("Reset the UV map", |m, s| {
                    let only = (!s.faces.is_empty()).then_some(&s.faces);
                    tf_model::uv::reset(m, only);
                    Ok(s.clone())
                });
            }
        });
        ui.checkbox(&mut self.models.show_uvs, "Show the UV map");
        if !self.models.show_uvs {
            return;
        }
        let Some(model) = self.models.doc.active_model() else {
            return;
        };
        let side = ui.available_width().min(260.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
        let to_screen = |uv: tf_core::glam::Vec2| {
            egui::pos2(rect.min.x + uv.x * side, rect.max.y - uv.y * side)
        };
        let sel = &self.models.doc.sel.faces;
        let line = ui.visuals().text_color().gamma_multiply(0.6);
        let orange = Color32::from_rgb(255, 160, 40);
        for (fi, f) in model.mesh.faces.iter().enumerate() {
            let pts: Vec<egui::Pos2> = f.uvs.iter().map(|u| to_screen(*u)).collect();
            if sel.contains(&(fi as u32)) {
                for t in model.mesh.triangulate_face(fi as u32) {
                    painter.add(egui::Shape::convex_polygon(
                        t.iter().map(|&c| pts[c]).collect(),
                        orange.gamma_multiply(0.3),
                        egui::Stroke::NONE,
                    ));
                }
            }
            for i in 0..pts.len() {
                painter.line_segment(
                    [pts[i], pts[(i + 1) % pts.len()]],
                    egui::Stroke::new(1.0, line),
                );
            }
        }
        let stretch = tf_model::uv::stretch(&model.mesh);
        let overlap = tf_model::uv::has_overlap(&model.mesh);
        let no_room = tf_model::uv::faces_without_room(&model.mesh);
        let note = match (stretch > 1.3, overlap) {
            _ if no_room > 0 => format!(
                "{} no room in the map yet (made after the last unwrap). Unwrap again.",
                if no_room == 1 {
                    "1 face has".to_string()
                } else {
                    format!("{no_room} faces have")
                }
            ),
            (false, false) => format!(
                "Stretch {:.0}%. No pieces overlap.",
                (stretch - 1.0) * 100.0
            ),
            (true, false) => format!(
                "Stretch {:.0}%: a texture will look pulled. Add seams and unwrap again.",
                (stretch - 1.0) * 100.0
            ),
            (_, true) => {
                "Some faces overlap in the map, so they share the same part of the texture.".into()
            }
        };
        ui.label(RichText::new(note).weak());
    }
}

/// The settings of one modifier, simple words first.
/// Why a modifier was held back or cut short, for the Inspector.
fn held_back_note(m: &Modifier) -> String {
    // Whole thousands, written with a comma.
    let faces = |n: usize| format!("{},{:03} faces", n / 1000, n % 1000);
    let limit = faces(tf_model::modifiers::FACE_LIMIT);
    match m {
        Modifier::Subdivision { .. } => {
            format!("Stopped at fewer levels: more would pass {limit}.")
        }
        Modifier::Array { .. } => format!("Makes fewer copies: more would pass {limit}."),
        Modifier::Boolean { .. } => format!(
            "Not used: the two shapes have more than {} together.",
            faces(tf_model::modifiers::BOOLEAN_FACE_LIMIT)
        ),
        _ => format!("Not used: the shape would pass {limit}."),
    }
}

fn modifier_settings(ui: &mut egui::Ui, m: &mut Modifier, others: &[(u64, String)]) {
    match m {
        Modifier::Mirror {
            x,
            y,
            z,
            merge,
            clip,
            ..
        } => {
            ui.horizontal(|ui| {
                ui.label("Across");
                ui.checkbox(x, "X");
                ui.checkbox(y, "Y");
                ui.checkbox(z, "Z");
            });
            ui.checkbox(merge, "Join the middle")
                .note("Merges points on the mirror line, so the halves are one piece.");
            ui.checkbox(clip, "Keep points from crossing")
                .note("Points on the mirror line stay on it.");
        }
        Modifier::Array {
            count,
            relative_offset,
            merge,
            ..
        } => {
            ui.label("Copies");
            ui.add(egui::Slider::new(count, 1..=50));
            ui.label("Step, in model sizes (x y z)");
            ui.horizontal(|ui| {
                for v in relative_offset.as_mut() {
                    ui.add(egui::DragValue::new(v).speed(0.05).max_decimals(2));
                }
            });
            ui.checkbox(merge, "Join touching copies");
        }
        Modifier::Bevel {
            width,
            segments,
            angle_limit,
        } => {
            ui.label("Width (m)");
            ui.add(egui::Slider::new(width, 0.001..=1.0).logarithmic(true));
            ui.label("Steps");
            ui.add(egui::Slider::new(segments, 1..=8));
            ui.label("Only edges sharper than (degrees)");
            ui.add(egui::Slider::new(angle_limit, 0.0..=180.0));
        }
        Modifier::Subdivision { levels, smooth } => {
            ui.label("Levels (each has 4 times the faces)");
            ui.add(egui::Slider::new(levels, 1..=4));
            ui.checkbox(smooth, "Round the shape")
                .note("Off: cut faces without rounding (Simple).");
        }
        Modifier::Solidify { thickness, rim, .. } => {
            ui.label("Thickness (m)");
            ui.add(egui::Slider::new(thickness, -1.0..=1.0));
            ui.checkbox(rim, "Close the edges");
        }
        Modifier::Boolean { operation, object } => {
            ui.horizontal_wrapped(|ui| {
                for op in [BoolOp::Join, BoolOp::Cut, BoolOp::Overlap] {
                    ui.selectable_value(operation, op, op.label());
                }
            });
            let name = object
                .and_then(|o| others.iter().find(|(i, _)| *i == o))
                .map_or("Pick a model...".to_string(), |(_, n)| n.clone());
            egui::ComboBox::from_id_salt(("bool_with", others.len()))
                .selected_text(name)
                .show_ui(ui, |ui| {
                    for (i, n) in others {
                        ui.selectable_value(object, Some(*i), n);
                    }
                });
            if object.is_some() {
                ui.label(RichText::new("Hide the other model to see the result clearly.").weak());
            }
        }
        Modifier::Decimate { mode } => {
            let mut planar = matches!(mode, DecimateMode::Planar { .. });
            ui.horizontal(|ui| {
                if ui.selectable_label(!planar, "By amount").clicked() {
                    planar = false;
                }
                if ui.selectable_label(planar, "Merge flat areas").clicked() {
                    planar = true;
                }
            });
            match (planar, &mut *mode) {
                (false, DecimateMode::Collapse { ratio }) => {
                    ui.label("Keep this share of faces");
                    ui.add(egui::Slider::new(ratio, 0.02..=1.0));
                }
                (true, DecimateMode::Planar { angle }) => {
                    ui.label("Faces closer than this angle merge (degrees)");
                    ui.add(egui::Slider::new(angle, 0.1..=45.0));
                }
                (false, _) => *mode = DecimateMode::Collapse { ratio: 0.5 },
                (true, _) => *mode = DecimateMode::Planar { angle: 5.0 },
            }
        }
    }
}
