//! Terrain tools: the Sculpt and Paint panels, previews of big changes,
//! and heightmap and paint layer files.

use crate::app::{EditorApp, Tool, labeled};
use crate::help::Note;
use crate::history::Snapshot;
use crate::material_uses::{ground_key, material_key};
use crate::settings::Detail;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};
use tf_terrain::{
    BrushMode, ByteOrder, ErosionSettings, Falloff, Heightmap, ImportSettings, MAX_LAYERS,
    PaintKind, PaintLayer, PaintLayers,
};

/// A grid area, `(x0, z0, x1, z1)` inclusive.
pub type Area = (usize, usize, usize, usize);

/// A change shown in the 3D view before it is applied. The parts of the
/// terrain it would change are tinted blue.
pub struct Preview {
    /// Name for the History list, in the past tense ("Built a ramp").
    pub label: String,
    /// One plain sentence saying what will happen.
    pub summary: String,
    /// New heights, or `None` to keep them.
    pub heights: Option<Heightmap>,
    /// New paint layers, or `None` to keep them. Must be set whenever the
    /// heights change size.
    pub paint: Option<PaintLayers>,
    /// Where it differs from the current terrain; `None` = anywhere.
    pub area: Option<Area>,
    /// Ramps are applied by clicking in the 3D view, not with Apply.
    pub from_ramp: bool,
}

/// What is held while a layer's name is dragged in the Layers list: the
/// layer's fixed id.
struct LayerDrag(u32);

/// The gap a dragged layer would drop into: 0 is above the first row,
/// `rows.len()` below the last.
fn drop_slot(rows: &[egui::Rect], y: f32) -> usize {
    rows.iter().filter(|r| r.center().y < y).count()
}

/// The place a layer at `from` ends up when dropped into gap `slot`.
fn place_after_drop(from: usize, slot: usize) -> usize {
    if slot > from { slot - 1 } else { slot }
}

/// Settings that belong to the terrain tools and are not saved between runs.
#[derive(Default)]
pub struct TerrainToolState {
    pub import: ImportSettings,
    /// A new layer's name being typed in.
    pub new_layer_name: String,
    /// A new layer's colour.
    pub new_layer_color: Option<[u8; 3]>,
    /// The chosen layer's name while it is being edited.
    pub rename: Option<(usize, String)>,
    /// Which layer takes over when the chosen one is removed.
    pub remove_into: usize,
}

impl EditorApp {
    /// The heights the 3D view shows: the preview's, if there is one.
    pub fn shown_heights(&self) -> &Heightmap {
        shown(&self.terrain, &self.paint, &self.preview).0
    }

    /// Show a change in the 3D view without applying it yet.
    pub fn set_preview(&mut self, preview: Preview) {
        debug_assert!(
            preview.paint.is_some() || preview.heights.as_ref().is_none_or(|h| self.paint.fits(h)),
            "a preview that changes the terrain size must bring its own paint"
        );
        let old = self
            .preview
            .replace(preview)
            .map(|p| (p.area, p.paint.is_some()));
        if !self.preview.as_ref().is_some_and(|p| p.from_ramp) {
            let p = self.preview.as_ref().unwrap();
            let blue = if p.heights.is_some() || p.paint.is_some() {
                " Blue shows what changes."
            } else {
                ""
            };
            self.message = format!("Preview: {}{blue} Enter applies, Esc cancels.", p.summary);
        }
        let (old_area, old_had_paint) = old.map_or((None, false), |(a, p)| (Some(a), p));
        self.refresh_mesh_after_preview(old_area, old_had_paint);
    }

    /// Drop the preview. Nothing changes.
    pub fn cancel_preview(&mut self) {
        if let Some(p) = self.preview.take() {
            self.message = "Cancelled the preview. Nothing changed.".to_string();
            self.drop_water_preview();
            self.drop_biome_preview();
            self.refresh_mesh_after_preview(Some(p.area), p.paint.is_some());
        }
    }

    /// Apply the preview as one undoable step.
    pub fn apply_preview(&mut self) {
        // A biome preview applies its own way: paint, plants and objects.
        if self.biomes.pending.is_some() {
            self.apply_biome_preview();
            return;
        }
        let Some(p) = self.preview.take() else { return };
        let old_size = (self.terrain.width(), self.terrain.depth());
        let mut before = Snapshot {
            heights: p.heights.map(|h| std::mem::replace(&mut self.terrain, h)),
            paint: p.paint.map(|x| std::mem::replace(&mut self.paint, x)),
            water: self.take_water_preview(),
            ..Default::default()
        };
        let resized = old_size != (self.terrain.width(), self.terrain.depth());
        // Selected ground belongs to the old size of terrain, so it is let go.
        if resized && self.selection.ground.is_some() {
            before.selection = Some(self.selection.clone());
            self.selection.ground = None;
        }
        self.biomes_follow(&mut before);
        self.history.push(&p.label, before);
        // Removing a layer can take away the one the brush had chosen.
        self.keep_paint_layer_in_range();
        self.terrain_changed_shape();
        if resized {
            crate::app::frame_camera(&mut self.camera, &self.terrain);
        }
        self.message = format!("{}. Ctrl+Z undoes it.", p.label);
    }

    /// Bring the terrain chunks in line with what is shown after the preview
    /// changed. `old_area` is the previous preview's area (`None` = there
    /// was none); `old_had_paint` says whether it changed paint.
    pub(crate) fn refresh_mesh_after_preview(
        &mut self,
        old_area: Option<Option<Area>>,
        old_had_paint: bool,
    ) {
        let new_area = self.preview.as_ref().map(|p| p.area);
        let area = match (old_area, new_area) {
            (Some(None), _) | (_, Some(None)) => None,
            (Some(Some(a)), Some(Some(b))) => Some(union(a, b)),
            (Some(Some(a)), None) | (None, Some(Some(a))) => Some(a),
            (None, None) => return,
        };
        // Plants stand on the shown ground, so they follow the preview too.
        match area {
            Some((x0, z0, x1, z1)) => {
                let step = self.terrain.spacing();
                let lo = tf_core::glam::Vec2::new(x0 as f32, z0 as f32) * step;
                let hi = tf_core::glam::Vec2::new(x1 as f32, z1 as f32) * step;
                self.foliage_cache.mark_rect(lo - step, hi + step);
            }
            None => self.foliage_cache.mark_all(),
        }
        let (h, _) = shown(&self.terrain, &self.paint, &self.preview);
        let same_size = self.terrain_view.grid() == tf_terrain::ChunkGrid::for_heightmap(h);
        let new_has_paint = self.preview.as_ref().is_some_and(|p| p.paint.is_some());
        let (w, d) = (h.width(), h.depth());
        match area {
            Some(a) if same_size => self
                .terrain_view
                .mark_area(a, old_had_paint || new_has_paint),
            _ => self.terrain_view.mark_all(w, d),
        }
    }

    /// Sculpt tool settings.
    pub fn sculpt_panel(&mut self, ui: &mut egui::Ui) {
        // What you need right now: the brush.
        ui_kit::heading(ui, Kind::Shape, "Brush");
        egui::Grid::new("brush_modes")
            .num_columns(2)
            .show(ui, |ui| {
                for (i, mode) in BrushMode::ALL.into_iter().enumerate() {
                    let selected = self.brush.mode == mode;
                    let button = egui::Button::selectable(selected, mode.label())
                        .min_size(egui::vec2(110.0, 30.0));
                    if ui.add(button).note(mode_hover(mode)).clicked() {
                        self.set_brush_mode(mode);
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        // Always visible, so the effect never has to be remembered.
        ui.label(RichText::new(self.brush.mode.help()).italics());
        match self.brush.mode {
            BrushMode::Raise | BrushMode::Lower => {
                ui.label(RichText::new("Hold Shift to do the opposite.").small());
            }
            BrushMode::Ramp => {
                let step = if self.ramp_start.is_some() {
                    "Step 2 of 2: click where the ramp ends. Esc cancels."
                } else {
                    "Step 1 of 2: click where the ramp starts."
                };
                ui.label(RichText::new(step).strong());
                ui.label(RichText::new("Size sets how wide the ramp is.").small());
            }
            _ => {}
        }
        ui.add_space(4.0);
        let size_label = if self.brush.mode == BrushMode::Ramp {
            "Ramp half-width (m)"
        } else {
            "Size (m)"
        };
        labeled(
            ui,
            size_label,
            egui::Slider::new(&mut self.brush.radius, 1.0..=128.0).logarithmic(true),
        )
        .note(
            "Width of the circle, from its centre to its edge, in metres. Keys [ and ] change it too.",
        );
        if self.brush.mode != BrushMode::Ramp {
            labeled(
                ui,
                &format!("Strength ({})", self.brush.mode.strength_unit()),
                egui::Slider::new(&mut self.brush.strength, 0.5..=40.0).logarithmic(true),
            )
            .note("How fast the ground changes while you hold the mouse button.");
        }
        if self.settings.detail == Detail::Full {
            falloff_row(ui, &mut self.brush.falloff);
        }
        if self.brush.mode == BrushMode::Erode {
            ui.add_space(6.0);
            self.erosion_settings(ui);
        }
    }

    /// The erosion settings, shared by the Erode brush and "Erode whole terrain".
    fn erosion_settings(&mut self, ui: &mut egui::Ui) {
        let full = self.settings.detail == Detail::Full;
        let e = &mut self.brush.erosion;
        ui.label(RichText::new("Erosion settings").strong())
            .note("Used by the Erode brush and by Erode whole terrain in the Scene panel.");
        labeled(
            ui,
            "Rain",
            egui::Slider::new(&mut e.rain, 0.1..=8.0).logarithmic(true),
        )
        .note("How much rain falls. More rain cuts deeper channels. 1 is normal.");
        labeled(
            ui,
            "Channel width (m)",
            egui::Slider::new(&mut e.channel_width, 0.5..=20.0).logarithmic(true),
        )
        .note("How wide each rain channel is. Wider channels look softer.");
        labeled(
            ui,
            "Soften after",
            egui::Slider::new(&mut e.soften, 0.0..=1.0),
        )
        .note("Smooths the ground a little after the rain. 0 keeps every detail.");
        ui.checkbox(&mut e.remove_spikes, "Remove spikes").note(
            "Pulls lone points, and ridges or cracks only one point wide, back in line with their neighbours, so the lighting stays smooth.",
        );
        if full {
            labeled(ui, "Digging", egui::Slider::new(&mut e.digging, 0.0..=1.0))
                .note("How fast running water picks up soil.");
            labeled(ui, "Soil settling", egui::Slider::new(&mut e.settling, 0.0..=1.0))
                .note("How fast water lets soil drop when it slows down. Higher builds bigger fans of soil.");
            labeled(
                ui,
                "Soil carried",
                egui::Slider::new(&mut e.carry, 0.5..=32.0).logarithmic(true),
            )
            .note("How much soil fast water can carry before it has to drop some.");
            labeled(
                ui,
                "Straight channels",
                egui::Slider::new(&mut e.straightness, 0.0..=0.95),
            )
            .note("How much water keeps going the same way. Higher makes straighter channels.");
            labeled(ui, "Drying", egui::Slider::new(&mut e.drying, 0.0..=0.5))
                .note("How fast the water dries up. Higher makes shorter channels.");
            labeled(
                ui,
                "Water travel (steps)",
                egui::Slider::new(&mut e.drop_steps, 5..=200),
            )
            .note("How far each rain drop can run before it stops, in steps of about one point.");
            labeled(
                ui,
                "Crumble slopes steeper than (°)",
                egui::Slider::new(&mut e.crumble_angle, 10.0..=80.0),
            )
            .note("Loose soil slides off slopes steeper than this angle.");
            labeled(
                ui,
                "Pattern number",
                egui::Slider::new(&mut e.seed, 1..=999),
            )
            .note("The same number gives the same rain pattern every time.");
            if ui
                .button("Reset erosion settings")
                .note("Puts every erosion setting back to its starting value.")
                .clicked()
            {
                *e = ErosionSettings::default();
            }
        }
    }

    pub fn set_brush_mode(&mut self, mode: BrushMode) {
        if self.brush.mode == BrushMode::Ramp && mode != BrushMode::Ramp {
            self.cancel_ramp();
        }
        self.brush.mode = mode;
    }

    /// Stop building a ramp, if one was started.
    pub fn cancel_ramp(&mut self) {
        if self.ramp_start.take().is_some() && self.preview.as_ref().is_some_and(|p| p.from_ramp) {
            self.cancel_preview();
            self.message = "Ramp cancelled. Nothing changed.".into();
        }
    }

    /// Paint tool settings.
    /// The layer list and what can be done to the chosen layer.
    fn paint_layers_section(&mut self, ui: &mut egui::Ui, sections: &Sections, picked: &mut bool) {
        let uses_layer = self.paint_brush.kind.uses_layer();
        let count = self.paint.layers().len();
        let chosen = self.paint.layers()[self.paint_brush.layer].name.clone();
        let summary = format!(
            "{count} layer{}, painting with {chosen}",
            if count == 1 { "" } else { "s" }
        );
        sections.show(ui, "layers", Kind::Parts, "Layers", summary, |ui| {
        ui.label(
            RichText::new(
                "A layer is one ground material, like grass or rock. Each spot can mix several layers.",
            )
            .weak(),
        );
        let mut rows: Vec<egui::Rect> = Vec::with_capacity(count);
        for i in 0..self.paint.layers().len() {
            let layer = self.paint.layers()[i].clone();
            let material = self.layer_material_name(&layer.name);
            let row = ui.horizontal(|ui| {
                let mut c = layer.color;
                if ui
                    .color_edit_button_srgb(&mut c)
                    .note(format!(
                        "Colour of {} in the 3D view and in the Unity export.",
                        layer.name
                    ))
                    .changed()
                {
                    self.set_layer_colour(i, c);
                }
                let selected = self.paint_brush.layer == i;
                let button = egui::Button::selectable(selected && uses_layer, &layer.name)
                    .min_size(egui::vec2(110.0, 24.0))
                    .sense(egui::Sense::click_and_drag());
                let r = ui.add(button).note(format!(
                    "Paint with {}. Drag it up or down to change its place in the list.",
                    layer.name
                ));
                // Drag a name to move the layer; see `drop_dragged_layer`.
                r.dnd_set_drag_payload(LayerDrag(layer.id));
                if r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if r.clicked() {
                    self.paint_brush.layer = i;
                    if !uses_layer {
                        self.paint_brush.kind = PaintKind::Paint;
                    }
                    *picked = true;
                }
                let cover = self.paint.coverage(i) * 100.0;
                let note = match &material {
                    Some(m) => format!("{cover:.0}% · {m}"),
                    None => format!("{cover:.0}%"),
                };
                ui.label(RichText::new(note).small()).note(
                    "How much of the terrain this layer covers, and its material if it has one.",
                );
            });
            rows.push(row.response.rect);
        }
        self.drop_dragged_layer(ui, &rows);
        if count > 1 {
            ui.label(
                RichText::new("Drag a layer's name up or down to move it.")
                    .small()
                    .weak(),
            );
        }

        });

        // The chosen layer.
        let i = self.paint_brush.layer;
        let name = self.paint.layers()[i].name.clone();
        let looks = self
            .layer_material_name(&name)
            .unwrap_or_else(|| "its colour".to_string());
        let summary = format!(
            "Looks like {looks}, covers {:.0}%",
            self.paint.coverage(i) * 100.0
        );
        sections.show(ui, "chosen", Kind::Look, &format!("Chosen layer: {name}"), summary, |ui| {

        // Name.
        ui.horizontal(|ui| {
            ui.label("Name");
            let text = match &mut self.tool_state.rename {
                Some((j, t)) if *j == i => t,
                _ => {
                    self.tool_state.rename = Some((i, name.clone()));
                    &mut self.tool_state.rename.as_mut().unwrap().1
                }
            };
            let r = ui
                .add(egui::TextEdit::singleline(text).desired_width(130.0))
                .note("The layer's name. Unity export file names use it. Press Enter to keep it.");
            if r.lost_focus() {
                let new = text.trim().to_string();
                self.rename_layer(i, new);
            }
        });

        // Look: flat colour or a material from Materials mode.
        ui.horizontal(|ui| {
            ui.label("Looks like");
            let key = ground_key(&name);
            let current = self.materials.uses.map.get(&key).cloned();
            let shown = self
                .layer_material_name(&name)
                .unwrap_or_else(|| "Its colour".to_string());
            let mut choice: Option<Option<String>> = None;
            let mut texture: Option<usize> = None;
            let mut picture = false;
            let baking = self.textures.baking();
            egui::ComboBox::from_id_salt("layer_material")
                .selected_text(shown)
                .width(150.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(current.is_none(), "Its colour")
                        .note("Draws the layer in its flat colour.")
                        .clicked()
                    {
                        choice = Some(None);
                    }
                    for entry in &self.materials.library {
                        let k = material_key(entry);
                        if ui
                            .selectable_label(
                                current.as_deref() == Some(k.as_str()),
                                &entry.material.name,
                            )
                            .note("A material made in Materials mode. It repeats every 2 metres.")
                            .clicked()
                        {
                            choice = Some(Some(k));
                        }
                    }
                    if !self.textures.library.is_empty() {
                        ui.separator();
                        ui.label(RichText::new("Textures").small().weak());
                    }
                    for (t, entry) in self.textures.library.iter().enumerate() {
                        if ui
                            .add_enabled(
                                !baking,
                                egui::Button::selectable(false, &entry.doc.name),
                            ).disabled_note("A texture is being baked now. Wait until it is done.")
                            .note(
                                "A texture from the Textures page. Bakes its pictures and makes \
                                 a material from them, then paints this layer with it. It repeats \
                                 every 2 metres.",
                            )
                            .clicked()
                        {
                            texture = Some(t);
                        }
                    }
                    ui.separator();
                    if ui
                        .selectable_label(false, "A picture file…")
                        .note(
                            "Pick a PNG, JPG, TGA or BMP. It becomes a material and this layer \
                             is painted with it, repeating every 2 metres. Tiling pictures look best.",
                        )
                        .clicked()
                    {
                        picture = true;
                    }
                })
                .response
                .note(
                    "Draw this layer in its flat colour, a material from Materials mode, a \
                     texture from the Textures page or a picture file. The Unity export carries \
                     the choice.",
                );
            let id = self.paint.layers()[i].id;
            if let Some(t) = texture {
                self.paint_layer_with_texture(t, id);
            }
            if picture
                && let Some(file) = crate::file_dialog::FileDialog::new()
                    .add_filter("Picture", &["png", "jpg", "jpeg", "tga", "bmp"])
                    .pick_file()
            {
                self.ground_layer_from_picture(id, &file);
            }
            if let Some(choice) = choice
                && choice != current
            {
                let before = self.materials.uses.map.clone();
                let label = match &choice {
                    Some(m) => {
                        let m_name = self
                            .materials
                            .library
                            .iter()
                            .find(|e| material_key(e) == *m)
                            .map(|e| e.material.name.clone())
                            .unwrap_or_else(|| m.clone());
                        format!("Used {m_name} on {name}")
                    }
                    None => format!("Gave {name} its flat colour"),
                };
                if let Err(e) = self.materials.uses.set_use(key, choice) {
                    self.notices.push(e);
                }
                self.history.push(&label, Snapshot::material_uses(before));
                self.message = format!("{label}. Ctrl+Z undoes it.");
            }
        });
        if let Some((texture, layer)) = self.textures.ground_bake() {
            let target = self
                .paint
                .index_of(layer)
                .map(|j| self.paint.layers()[j].name.clone())
                .unwrap_or_default();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(format!("Baking {texture} for {target}…")).small());
            });
        }
        if self.materials.library.is_empty() && self.textures.library.is_empty() {
            ui.label(
                RichText::new(
                    "Materials from Materials mode and textures from its Textures page show in this list.",
                )
                .small()
                .weak(),
            );
        }

        // Order, copy, remove.
        let count = self.paint.layers().len();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(i > 0, egui::Button::new("Move up")).disabled_note("This layer is already at the top.")
                .note("Moves the layer up the list. Its paint stays where it is.")
                .clicked()
            {
                self.move_layer(i, i - 1);
            }
            if ui
                .add_enabled(i + 1 < count, egui::Button::new("Move down")).disabled_note("This layer is already at the bottom.")
                .note("Moves the layer down the list. Its paint stays where it is.")
                .clicked()
            {
                self.move_layer(i, i + 1);
            }
            if ui
                .add_enabled(count < MAX_LAYERS, egui::Button::new("Copy layer")).disabled_note("There are as many layers as there can be.")
                .note(format!(
                    "Adds a copy of {name} below it, with the same colour and material and half of its paint, so the ground looks the same. Up to {MAX_LAYERS} layers."
                ))
                .clicked()
            {
                self.copy_layer(i);
            }
        });
        if count > 1 {
            let into = if self.tool_state.remove_into == i || self.tool_state.remove_into >= count {
                if i == 0 { 1 } else { 0 }
            } else {
                self.tool_state.remove_into
            };
            self.tool_state.remove_into = into;
            ui.horizontal_wrapped(|ui| {
                ui.label("Remove it; its ground goes to");
                egui::ComboBox::from_id_salt("remove_into")
                    .selected_text(self.paint.layers()[into].name.clone())
                    .show_ui(ui, |ui| {
                        for (j, l) in self.paint.layers().iter().enumerate() {
                            if j != i {
                                ui.selectable_value(&mut self.tool_state.remove_into, j, &l.name);
                            }
                        }
                    })
                    .response
                    .note("Where the removed layer was painted, this layer takes its place.");
                if ui
                    .button("Remove…")
                    .note(format!(
                        "Shows a preview of removing {name} first. You can undo this."
                    ))
                    .clicked()
                {
                    let into = self.tool_state.remove_into;
                    let into_name = self.paint.layers()[into].name.clone();
                    let mut paint = self.paint.clone();
                    if paint.remove_layer_into(i, into) {
                        self.set_preview(Preview {
                            label: format!("Removed layer {name}"),
                            summary: format!(
                                "Removes {name}. {into_name} covers the {:.0}% of the ground it had.",
                                self.paint.coverage(i) * 100.0
                            ),
                            heights: None,
                            paint: Some(paint),
                            area: None,
                            from_ramp: false,
                        });
                    }
                }
            });
        }

        });

        // Add a new layer.
        let count = self.paint.layers().len();
        if count < MAX_LAYERS {
            let summary = format!("{count} of {MAX_LAYERS} layers used");
            sections.show(ui, "new_layer", Kind::Parts, "New layer", summary, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Adds an empty layer below the chosen one. Up to {MAX_LAYERS} layers."
                    ))
                    .weak(),
                );
                let mut colour = self
                    .tool_state
                    .new_layer_color
                    .unwrap_or(NEW_LAYER_COLOURS[count % NEW_LAYER_COLOURS.len()]);
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut colour)
                        .note("Colour of the new layer.");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.tool_state.new_layer_name)
                            .hint_text("Name, like Moss")
                            .desired_width(110.0),
                    );
                    let new_name = self.tool_state.new_layer_name.trim().to_string();
                    let taken = self.paint.layers().iter().any(|l| l.name == new_name);
                    let hover = if taken {
                        format!("There is already a layer called {new_name}.")
                    } else {
                        format!("Adds an empty layer below {name}. Paint it in with the brush.")
                    };
                    if ui
                        .add_enabled(
                            !new_name.is_empty() && !taken,
                            egui::Button::new("Add layer"),
                        )
                        .disabled_note("Type a name that no other layer has.")
                        .note(hover)
                        .clicked()
                    {
                        let before = self.paint.clone();
                        if let Some(at) = self
                            .paint
                            .insert_layer(i + 1, PaintLayer::new(&new_name, colour))
                        {
                            self.history
                                .push(format!("Added layer {new_name}"), Snapshot::paint(before));
                            self.paint_brush.layer = at;
                            self.paint_brush.kind = PaintKind::Paint;
                            self.tool_state.new_layer_name.clear();
                            self.tool_state.new_layer_color = None;
                            *picked = true;
                            self.terrain_changed_shape();
                            self.message = format!("Added layer {new_name}. Ctrl+Z undoes it.");
                            return;
                        }
                    }
                    self.tool_state.new_layer_color = Some(colour);
                });
            });
        }
    }

    /// The material a ground layer is drawn with, by its shown name.
    fn layer_material_name(&self, layer: &str) -> Option<String> {
        let stem = self.materials.uses.map.get(&ground_key(layer))?;
        Some(
            self.materials
                .library
                .iter()
                .find(|e| material_key(e) == *stem)
                .map(|e| e.material.name.clone())
                .unwrap_or_else(|| format!("{stem} (missing)")),
        )
    }

    fn set_layer_colour(&mut self, i: usize, c: [u8; 3]) {
        // One History line per colour drag: merge with the last step if it
        // was this same layer's colour.
        let name = self.paint.layers()[i].name.clone();
        let label = format!("Changed the colour of {name}");
        if self.history.recent().next() != Some(label.as_str()) {
            self.history
                .push(&label, Snapshot::paint(self.paint.clone()));
        }
        self.paint.layer_mut(i).color = c;
        self.terrain_changed_shape();
    }

    fn rename_layer(&mut self, i: usize, new: String) {
        self.tool_state.rename = None;
        let old = self.paint.layers()[i].name.clone();
        if new.is_empty() || new == old {
            return;
        }
        if self.paint.layers().iter().any(|l| l.name == new) {
            self.message = format!("There is already a layer called {new}.");
            return;
        }
        let before = Snapshot {
            paint: Some(self.paint.clone()),
            material_uses: Some(self.materials.uses.map.clone()),
            ..Default::default()
        };
        self.paint.layer_mut(i).name = new.clone();
        if let Err(e) = self
            .materials
            .uses
            .copy_use(&ground_key(&old), &ground_key(&new), false)
        {
            self.notices.push(e);
        }
        self.history
            .push(format!("Renamed layer {old} to {new}"), before);
        self.message = format!("Renamed layer {old} to {new}. Ctrl+Z undoes it.");
    }

    /// Move layer `from` to place `to`. The brush keeps painting with the
    /// layer it had, wherever that layer is now.
    fn move_layer(&mut self, from: usize, to: usize) {
        let before = self.paint.clone();
        let name = self.paint.layers()[from].name.clone();
        self.keep_paint_layer_in_range();
        let painting_with = self.paint.layers()[self.paint_brush.layer].id;
        if self.paint.move_layer(from, to) {
            let label = match to.abs_diff(from) {
                1 if to < from => format!("Moved layer {name} up"),
                1 => format!("Moved layer {name} down"),
                _ => format!("Moved layer {name} to place {}", to + 1),
            };
            self.history.push(&label, Snapshot::paint(before));
            self.paint_brush.layer = self.paint.index_of(painting_with).unwrap_or(to);
            self.tool_state.rename = None;
            self.terrain_changed_shape();
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
    }

    /// While a layer name is dragged over the list, show where it would
    /// go; on release, move it there. `rows` are the list's rows in order.
    fn drop_dragged_layer(&mut self, ui: &egui::Ui, rows: &[egui::Rect]) {
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            return;
        };
        if !egui::DragAndDrop::has_payload_of_type::<LayerDrag>(ui.ctx()) {
            return;
        }
        let list = first.union(*last).expand2(egui::vec2(0.0, 12.0));
        let Some(pointer) = ui.ctx().pointer_latest_pos().filter(|p| list.contains(*p)) else {
            return;
        };
        let slot = drop_slot(rows, pointer.y);
        let y = match slot {
            0 => first.top(),
            n if n == rows.len() => last.bottom(),
            n => (rows[n - 1].bottom() + rows[n].top()) / 2.0,
        };
        let stroke = egui::Stroke::new(2.0, ui.visuals().selection.bg_fill);
        ui.painter().hline(first.x_range(), y, stroke);
        if ui.input(|i| i.pointer.any_released())
            && let Some(drag) = egui::DragAndDrop::take_payload::<LayerDrag>(ui.ctx())
            && let Some(from) = self.paint.index_of(drag.0)
        {
            let to = place_after_drop(from, slot);
            if to != from {
                self.move_layer(from, to);
            }
        }
    }

    fn copy_layer(&mut self, i: usize) {
        let name = self.paint.layers()[i].name.clone();
        let mut n = 2;
        let new = loop {
            let candidate = format!("{name} {n}");
            if !self.paint.layers().iter().any(|l| l.name == candidate) {
                break candidate;
            }
            n += 1;
        };
        let before = Snapshot {
            paint: Some(self.paint.clone()),
            material_uses: Some(self.materials.uses.map.clone()),
            ..Default::default()
        };
        if let Some(at) = self.paint.duplicate_layer(i, &new, true) {
            if let Err(e) =
                self.materials
                    .uses
                    .copy_use(&ground_key(&name), &ground_key(&new), true)
            {
                self.notices.push(e);
            }
            self.history.push(format!("Copied layer {name}"), before);
            self.paint_brush.layer = at;
            self.tool_state.rename = None;
            self.terrain_changed_shape();
            self.message = format!("Copied {name} as {new}. Ctrl+Z undoes it.");
        }
    }

    /// Undo, redo and opening a scene can take layers away; keep the
    /// chosen one in range.
    pub(crate) fn keep_paint_layer_in_range(&mut self) {
        let count = self.paint.layers().len();
        self.paint_brush.layer = self.paint_brush.layer.min(count.saturating_sub(1));
    }

    pub fn paint_panel(&mut self, ui: &mut egui::Ui) {
        self.keep_paint_layer_in_range();
        if self.tool != Tool::Paint {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Pick Paint ground in the Tool shelf to paint.").small());
                if ui
                    .small_button("Paint ground")
                    .note("Switches to the Paint ground tool. Key 3 does too.")
                    .clicked()
                {
                    self.tool = Tool::Paint;
                }
            });
            ui.add_space(2.0);
        }

        // What you need right now: the brush.
        ui_kit::heading(ui, Kind::Shape, "Brush");
        let mut picked = false;
        ui.horizontal_wrapped(|ui| {
            for kind in PaintKind::ALL {
                let r = ui
                    .selectable_value(&mut self.paint_brush.kind, kind, kind.label())
                    .note(format!("{}\n{}", kind.label(), kind.help()));
                picked |= r.clicked();
            }
        });
        let layer_name = self.paint.layers()[self.paint_brush.layer].name.clone();
        let (does, shift) = match self.paint_brush.kind {
            PaintKind::Paint => (
                format!("Paints {layer_name} under the circle."),
                format!("Shift removes {layer_name}."),
            ),
            PaintKind::Remove => (
                format!("Removes {layer_name} under the circle."),
                format!("Shift paints {layer_name}."),
            ),
            PaintKind::Blend => (
                "Blends all layers under the circle.".to_string(),
                String::new(),
            ),
            PaintKind::Patches => (
                format!("Paints {layer_name} in patches."),
                format!("Shift removes {layer_name} in patches."),
            ),
            PaintKind::Speckles => (
                format!("Paints {layer_name} in small spots."),
                format!("Shift removes {layer_name} in spots."),
            ),
        };
        ui.label(RichText::new(does).italics());
        if !shift.is_empty() {
            ui.label(RichText::new(shift).small());
        }
        labeled(
            ui,
            "Size (m)",
            egui::Slider::new(&mut self.paint_brush.radius, 1.0..=128.0).logarithmic(true),
        )
        .note("Width of the circle, from its centre to its edge, in metres. Keys [ and ] change it too.");
        labeled(
            ui,
            "Strength (per second)",
            egui::Slider::new(&mut self.paint_brush.strength, 0.1..=10.0).logarithmic(true),
        )
        .note("1 covers the centre fully in about one second. Lower values build up slowly.");
        falloff_row(ui, &mut self.paint_brush.falloff);
        // One row that is always there, so the layer list below never moves.
        if self.paint_brush.kind == PaintKind::Speckles {
            labeled(
                ui,
                "Spots (%)",
                egui::Slider::new(&mut self.paint_brush.density, 0.02..=0.8)
                    .custom_formatter(|v, _| format!("{:.0}", v * 100.0))
                    .custom_parser(|t| t.trim().parse::<f64>().ok().map(|v| v / 100.0)),
            )
            .note("Share of points under the circle that get a spot, in percent.");
        } else {
            let on = self.paint_brush.kind == PaintKind::Patches;
            ui.add_enabled_ui(on, |ui| {
                labeled(
                    ui,
                    "Patch size (m)",
                    egui::Slider::new(&mut self.paint_brush.pattern_size, 1.0..=64.0)
                        .logarithmic(true),
                )
            })
            .inner
            .note("About how wide each patch is, in metres. Used by the Patches brush.")
            .disabled_note("Used by the Patches brush. Pick Patches above to change it.");
        }
        ui.add_space(6.0);
        let sections = Sections::new("paint_ground").first_open("layers");
        self.paint_layers_section(ui, &sections, &mut picked);
        if self.settings.detail == Detail::Full {
            let limits = &self.paint_brush.limits;
            let summary = match (limits.slope, limits.height) {
                (None, None) => "Anywhere".to_string(),
                (Some((a, b)), None) => format!("Slopes {a:.0}° to {b:.0}°"),
                (None, Some((a, b))) => format!("Heights {a:.1} to {b:.1} m"),
                (Some((a, b)), Some((c, d))) => {
                    format!("Slopes {a:.0}° to {b:.0}°, heights {c:.1} to {d:.1} m")
                }
            };
            sections.show(ui, "limits", Kind::Shape, "Only paint on", summary, |ui| {
            ui.label(
                RichText::new(
                    "Limits where the brush paints, so you can paint rock only on steep ground, or snow only up high.",
                )
                .weak(),
            );
            let (lo_h, hi_h) = self.terrain.range();
            let limits = &mut self.paint_brush.limits;
            let mut on = limits.slope.is_some();
            if ui
                .checkbox(&mut on, "Slopes between (°)")
                .note("Only paints where the ground is this steep. 0° is flat, 90° is a wall.")
                .changed()
            {
                limits.slope = on.then_some((30.0, 90.0));
            }
            if let Some((a, b)) = &mut limits.slope {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(a).range(0.0..=90.0).suffix(" °"));
                    ui.label("to");
                    ui.add(egui::DragValue::new(b).range(0.0..=90.0).suffix(" °"));
                });
            }
            let mut on = limits.height.is_some();
            if ui
                .checkbox(&mut on, "Heights between (m)")
                .note(format!(
                    "Only paints where the ground is this high. This terrain goes from {lo_h:.1} m to {hi_h:.1} m."
                ))
                .changed()
            {
                limits.height = on.then_some((lo_h + (hi_h - lo_h) * 0.5, hi_h));
            }
            if let Some((a, b)) = &mut limits.height {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(a).speed(0.1).suffix(" m"));
                    ui.label("to");
                    ui.add(egui::DragValue::new(b).speed(0.1).suffix(" m"));
                });
            }
            });
        }

        if picked {
            self.tool = Tool::Paint;
        }
        let summary = format!("Auto paint by slope, or fill with {layer_name}");
        sections.show(ui, "whole", Kind::More, "Whole terrain", summary, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Auto paint by slope")
                .note(
                    "Grass on flat ground, dirt on gentle slopes, rock on steep slopes, sand in the lowest places. \
                     Uses the first four layers. Shows a preview first.",
                )
                .clicked()
            {
                let mut paint = self.paint.clone();
                paint.auto_paint(&self.terrain);
                self.set_preview(Preview {
                    label: "Auto painted by slope".into(),
                    summary: "Repaints the whole terrain by its shape.".into(),
                    heights: None,
                    paint: Some(paint),
                    area: None,
                    from_ramp: false,
                });
            }
            if ui
                .button(format!("Fill with {layer_name}"))
                .note(format!(
                    "Covers the whole terrain with {layer_name}. Shows a preview first."
                ))
                .clicked()
            {
                let mut paint = self.paint.clone();
                paint.fill(self.paint_brush.layer);
                self.set_preview(Preview {
                    label: format!("Filled with {layer_name}"),
                    summary: format!("Covers the whole terrain with {layer_name}."),
                    heights: None,
                    paint: Some(paint),
                    area: None,
                    from_ramp: false,
                });
            }
        });
        });
    }

    /// Terrain section of the Inspector: size, new terrain, import, export.
    pub fn terrain_inspector(&mut self, ui: &mut egui::Ui) {
        let sections = Sections::new("terrain").first_open("terrain");
        let size = self.terrain.size();
        let (lo, hi) = self.terrain.range();
        let summary = format!("{} x {} m, ground {:.1} to {:.1} m", size.x, size.y, lo, hi);
        sections.show(ui, "terrain", Kind::Shape, "Terrain size and new terrain", summary, |ui| {
        ui.label(format!(
            "{} x {} points, {} x {} m. Ground from {:.1} to {:.1} m.",
            self.terrain.width(),
            self.terrain.depth(),
            size.x,
            size.y,
            lo,
            hi
        ));
        if self.settings.detail == Detail::Full {
            ui.label("New terrain size");
            egui::ComboBox::from_id_salt("new_size")
                .selected_text(format!("{0} x {0} points", self.new_size))
                .show_ui(ui, |ui| {
                    for n in crate::app::TERRAIN_SIZES {
                        ui.selectable_value(&mut self.new_size, n, format!("{n} x {n} points"));
                    }
                });
        }
        let new_size = if self.settings.detail == Detail::Full {
            self.new_size
        } else {
            self.terrain.width()
        };
        ui.horizontal(|ui| {
            if ui
                .button("New flat terrain")
                .note("Replaces the terrain with flat ground. Shows a preview first. You can undo it.")
                .clicked()
            {
                let hm = Heightmap::flat(new_size, new_size, 1.0);
                self.preview_new_terrain("Made a new flat terrain", "Replaces the terrain with flat ground.", hm, false);
            }
            if ui
                .button("New hilly terrain")
                .note("Replaces the terrain with fresh hills. Shows a preview first. You can undo it.")
                .clicked()
            {
                let seed = (ui.input(|i| i.time) * 1000.0) as u32;
                let mut hm = Heightmap::flat(new_size, new_size, 1.0);
                tf_terrain::add_hills(&mut hm, seed, crate::app::HILL_HEIGHT);
                self.preview_new_terrain("Made a new hilly terrain", "Replaces the terrain with fresh hills.", hm, true);
            }
        });
        });

        let summary = format!(
            "White is {:.0} m; import, or export for Unity",
            self.tool_state.import.height_range
        );
        sections.show(ui, "heightmap", Kind::Files, "Heightmap files", summary, |ui| {
        ui.label(
            RichText::new("A heightmap is a greyscale image of the ground: black is low, white is high.")
                .weak(),
        );
        labeled(
            ui,
            "Height of white (m)",
            egui::Slider::new(&mut self.tool_state.import.height_range, 1.0..=2000.0).logarithmic(true),
        )
        .note(
            "When importing, the brightest value becomes this height. In Unity this is Terrain Height.",
        );
        if self.settings.detail == Detail::Full {
            labeled(
                ui,
                "Point spacing (m)",
                egui::Slider::new(&mut self.tool_state.import.spacing, 0.25..=8.0),
            )
            .note("Distance between heightmap points when importing.");
            ui.horizontal(|ui| {
                ui.label("RAW byte order:").note(
                    "How 16-bit RAW files store each number. Unity calls these Windows and Mac. Use Windows unless the file came from a Mac setting.",
                );
                ui.selectable_value(&mut self.tool_state.import.byte_order, ByteOrder::Windows, "Windows");
                ui.selectable_value(&mut self.tool_state.import.byte_order, ByteOrder::Mac, "Mac");
            });
        }
        if ui
            .button("Import heightmap (.raw or .png)")
            .note(
                "Opens a file and shows it as a preview first. Reads 16-bit RAW and 8 or 16-bit PNG. You can also drop a file on the window.",
            )
            .clicked()
            && let Some(path) = crate::file_dialog::FileDialog::new()
                .add_filter("Heightmap", &["raw", "r16", "png"])
                .pick_file()
        {
            self.import_heightmap_file(&path);
        }
        if ui
            .button("Export terrain for Unity")
            .note(
                "Saves the heightmap (16-bit RAW and PNG), the paint layers (splat maps and one mask per layer) and a note with the Unity settings, in the exports folder.",
            )
            .clicked()
        {
            self.export_terrain();
        }
        });

        if self.settings.detail == Detail::Full {
            let summary = "Uses the Erode brush settings";
            sections.show(
                ui,
                "erode",
                Kind::More,
                "Erode whole terrain",
                summary,
                |ui| {
                    ui.label(
                        RichText::new(
                            "Erosion is how rain and loose soil wear land down over time. \
                     Uses the erosion settings of the Erode brush (Sculpt ground, Erode).",
                        )
                        .weak(),
                    );
                    if ui
                .button("Erode whole terrain")
                .note("Runs rain over the whole terrain. Shows a preview first. You can undo it.")
                .clicked()
            {
                let mut hm = self.terrain.clone();
                let report = tf_terrain::erode_terrain(&mut hm, &self.brush.erosion);
                let mut summary =
                    format!("Runs {} rain drops over the whole terrain.", report.drops);
                if report.spikes_fixed > 0 {
                    summary += &format!(" Smooths {} spikes afterwards.", report.spikes_fixed);
                }
                if report.repaired > 0 {
                    summary += &format!(" Repairs {} broken points.", report.repaired);
                }
                self.set_preview(Preview {
                    label: "Eroded the whole terrain".into(),
                    summary,
                    heights: Some(hm),
                    paint: None,
                    area: None,
                    from_ramp: false,
                });
            }
                },
            );
        }
    }

    pub(crate) fn preview_new_terrain(
        &mut self,
        label: &str,
        summary: &str,
        hm: Heightmap,
        auto_paint: bool,
    ) {
        let mut paint = PaintLayers::new(hm.width(), hm.depth(), self.paint.layers().to_vec());
        if auto_paint {
            paint.auto_paint(&hm);
        }
        self.set_preview(Preview {
            label: label.into(),
            summary: summary.into(),
            heights: Some(hm),
            paint: Some(paint),
            area: None,
            from_ramp: false,
        });
    }

    /// Read a heightmap file and show it as a preview.
    pub fn import_heightmap_file(&mut self, path: &Path) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.message = format!("Could not open {name}: {e}");
                return;
            }
        };
        match tf_terrain::import_heightmap(&bytes, &self.tool_state.import) {
            Ok(hm) => {
                let mut paint =
                    PaintLayers::new(hm.width(), hm.depth(), self.paint.layers().to_vec());
                paint.auto_paint(&hm);
                let size = hm.size();
                let (lo, hi) = hm.range();
                let summary = format!(
                    "Replaces the terrain with {name}: {} x {} points, {} x {} m, ground from {lo:.1} to {hi:.1} m. Paint is set by slope.",
                    hm.width(),
                    hm.depth(),
                    size.x,
                    size.y
                );
                self.set_preview(Preview {
                    label: format!("Imported {name}"),
                    summary,
                    heights: Some(hm),
                    paint: Some(paint),
                    area: None,
                    from_ramp: false,
                });
            }
            Err(e) => self.message = format!("Could not import {name}. {e}"),
        }
    }

    /// Write everything Unity needs into `exports/terrain_<w>x<d>/`.
    pub fn export_terrain(&mut self) {
        let hm = &self.terrain;
        let dir = std::env::current_dir()
            .unwrap_or_default()
            .join("exports")
            .join(format!("terrain_{}x{}", hm.width(), hm.depth()));
        let materials = &mut self.materials;
        let entries: Vec<Option<tf_material::Material>> = self
            .paint
            .layers()
            .iter()
            .map(|l| {
                let key = crate::material_uses::ground_key(&l.name);
                materials
                    .uses
                    .material_for(&materials.library, &key)
                    .map(|e| e.material.clone())
            })
            .collect();
        let layer_materials: Vec<Option<&tf_material::Material>> =
            entries.iter().map(Option::as_ref).collect();
        self.message = match write_unity_export(
            hm,
            &self.paint,
            &layer_materials,
            &mut materials.images,
            &dir,
        ) {
            Ok((note, problems)) => {
                self.notices.extend(problems);
                format!("Saved the terrain to {}. {note}", dir.display())
            }
            Err(e) => {
                let text = format!("Could not save to {}: {e}", dir.display());
                self.notices.push(text.clone());
                text
            }
        };
    }

    pub fn status_tool_name(&self) -> String {
        if self.playing() {
            return format!("Playing: {}", self.play.player.kind.word());
        }
        if self.mode == crate::layout::Mode::Materials && self.textures.open {
            return format!("Texture: {}", self.textures.doc().name);
        }
        if self.mode == crate::layout::Mode::Materials {
            return format!("Material: {}", self.materials.material().name);
        }
        match self.tool {
            Tool::Look => "Look around".into(),
            Tool::Sculpt => format!("Sculpt: {}", self.brush.mode.label()),
            Tool::Paint => format!(
                "Paint: {}",
                self.paint.layers()[self.paint_brush.layer].name
            ),
            Tool::Plants => format!("Paint plants: {}", self.plant_brush.mix_name()),
            Tool::Select if self.select.pasting => "Select: pasting".into(),
            other => other.label().into(),
        }
    }

    pub fn status_hint(&self) -> &'static str {
        if self.playing() {
            return if self.play.player.kind == tf_play::PlayerKind::FreeCamera {
                "W A S D: fly   E Q: up and down   Shift: faster   Mouse: look   Tab: free the mouse   F5 or Esc: stop"
            } else {
                "W A S D: walk   Space: jump   Shift: run   Mouse: look   Tab: free the mouse   F5 or Esc: stop"
            };
        }
        if self.mode == crate::layout::Mode::Model {
            return self.model_hint();
        }
        if self.mode == crate::layout::Mode::Materials {
            return "Drag title: move node   Drag dot to dot: link   Drag empty space: move view   Wheel: zoom   Delete: remove   F: whole graph";
        }
        if self.mode == crate::layout::Mode::Logic {
            return "Drag title: move box   Drag dot to dot: link   Drag empty space: move view   Wheel: zoom   Delete: remove   F: whole graph";
        }
        if self.mode == crate::layout::Mode::Sound {
            return "Space: play the sound   The sliders on the right change it";
        }
        match self.tool {
            Tool::Look if self.mode == crate::layout::Mode::Characters => {
                "Right mouse + W A S D: fly   Middle mouse: slide   F: whole character"
            }
            Tool::Look if self.mode == crate::layout::Mode::Effects => {
                "Drag: turn around the effect   Middle mouse: slide   Wheel: closer   Space: play   F: reset view"
            }
            Tool::Look => "Right mouse + W A S D: fly   Middle mouse: slide   F: whole terrain",
            Tool::Sculpt if self.brush.mode == BrushMode::Ramp => {
                if self.ramp_start.is_some() {
                    "Left click: ramp end   Esc: cancel   Right mouse + W A S D: fly"
                } else {
                    "Left click: ramp start   Right mouse + W A S D: fly   [ ]: ramp width"
                }
            }
            Tool::Sculpt => "Left mouse: sculpt   Right mouse + W A S D: fly   [ ]: brush size",
            Tool::Paint => {
                "Left mouse: paint   Shift: remove   Right mouse + W A S D: fly   [ ]: brush size"
            }
            Tool::Scatter => "Left mouse: place   Shift: erase   [ ]: brush size",
            Tool::Erase => "Left mouse: erase   Shift: place   [ ]: brush size",
            Tool::Plants => "Left mouse: paint   Shift: remove   [ ]: brush size",
            Tool::Biomes => "Enter: apply the preview   Esc: cancel   Right mouse + W A S D: fly",
            Tool::Lake => "Left click: fill low ground   Enter: add it   Esc: cancel",
            Tool::River => "Left drag or click: draw the path   Enter: add the river   Esc: cancel",
            Tool::Ripple => {
                "Left click: ripple   Shift+click: skipping stone   Right mouse + W A S D: fly"
            }
            Tool::TerrainGraph if self.terrain_graph.show_graph => {
                "Drag title: move step   Drag dot to dot: link   Drag empty space: move view   Wheel: zoom   Delete: remove"
            }
            Tool::TerrainGraph => {
                "Enter: apply the preview   Esc: cancel   Right mouse + W A S D: fly"
            }
            Tool::Markers => {
                "Left mouse: drag a dot, or click it for handles   X: World or Local   Right mouse + W A S D: fly   F: whole character"
            }
            Tool::AddJoints => {
                "Click a dot: pick it   Click the model: add a joint after it   Delete: remove it   Right mouse + W A S D: fly"
            }
            Tool::Pose => {
                "Left mouse: pick or drag a bone   Right mouse + W A S D: fly   Space: play"
            }
            Tool::Select => self.select_hint(),
            Tool::RenderImages => {
                "Right mouse + W A S D: fly   Store images show what this view shows"
            }
            Tool::Prepare => {
                "Click a Library model: show it   Ctrl+click: choose more   Drag a model onto the ground: place it"
            }
            Tool::Move | Tool::Turn | Tool::Resize | Tool::Transform | Tool::Knife => {
                self.model_hint()
            }
            Tool::PaintTexture => {
                "Left drag paints on the picked model. [ and ] change the size. Ctrl+Z undoes a stroke."
            }
        }
    }
}

/// Write everything Unity needs to rebuild this terrain into `dir`:
/// heightmap, splat maps at Unity's alphamap size, one colour texture and one
/// mask per layer, `terrain.json` for scripts and `unity-import.txt` for people.
///
/// A layer that uses a node material (from `layer_materials`, one entry per
/// paint layer) gets one repeat of it worked out into a colour texture, a
/// normal map and a mask map instead of its flat colour. Things those
/// pictures cannot carry are listed in the second value returned.
pub fn write_unity_export(
    hm: &Heightmap,
    paint: &PaintLayers,
    layer_materials: &[Option<&tf_material::Material>],
    images: &mut tf_material::ImageStore,
    dir: &Path,
) -> std::io::Result<(String, Vec<String>)> {
    let to_io = |e: tf_terrain::PngError| std::io::Error::other(e.to_string());
    std::fs::create_dir_all(dir)?;
    let raw = tf_terrain::to_raw16(hm);
    std::fs::write(dir.join("heightmap.raw"), &raw.bytes)?;
    std::fs::write(
        dir.join("heightmap.png"),
        tf_terrain::to_png16(hm).map_err(to_io)?,
    )?;

    let res = unity_alphamap_resolution(paint.width().max(paint.depth()));
    let mut splats = Vec::new();
    for (i, rgba) in paint.splat_images(res).iter().enumerate() {
        let name = format!("splatmap_{i}.png");
        let png = tf_terrain::encode_png8(rgba, res, res, true).map_err(to_io)?;
        std::fs::write(dir.join(&name), png)?;
        splats.push(name);
    }
    let mut layers = Vec::new();
    let mut problems = Vec::new();
    for (i, (layer, mask)) in paint.layers().iter().zip(paint.alphamaps(res)).enumerate() {
        let base = format!("layer_{}_{}", i + 1, file_safe(&layer.name));
        let mask_file = format!("{base}_mask.png");
        let png = tf_terrain::encode_png8(&mask, res, res, false).map_err(to_io)?;
        std::fs::write(dir.join(&mask_file), png)?;
        let color_file = format!("{base}_color.png");
        let mut material = None;
        if let Some(m) = layer_materials.get(i).copied().flatten() {
            let tile = tf_material::bake_tile(m, BAKED_TILE_SIZE, GROUND_TILE_METRES, images);
            let n = BAKED_TILE_SIZE;
            let write = |file: &str, pixels: &[u8]| -> std::io::Result<()> {
                let png = tf_terrain::encode_png8(pixels, n, n, true).map_err(to_io)?;
                std::fs::write(dir.join(file), png)
            };
            write(&color_file, &tile.base_colour)?;
            let normal = format!("{base}_normal.png");
            write(&normal, &tile.normal)?;
            let mask_map = format!("{base}_maskmap.png");
            write(&mask_map, &tile.mask)?;
            if tile.reads_place_or_time {
                problems.push(format!(
                    "{}: the material changes with place, direction or time, so the Unity ground layer shows one still repeat of it.",
                    layer.name
                ));
            }
            if tile.drops_glow_or_opacity {
                problems.push(format!(
                    "{}: Unity ground layers cannot glow or be see-through, so the material's glow and opacity are left out there.",
                    layer.name
                ));
            }
            material = Some(LayerMaterial {
                name: m.name.clone(),
                normal,
                mask_map,
            });
        } else {
            let [r, g, b] = layer.color;
            let pixels = [r, g, b, 255].repeat(COLOR_TEXTURE_SIZE * COLOR_TEXTURE_SIZE);
            let png =
                tf_terrain::encode_png8(&pixels, COLOR_TEXTURE_SIZE, COLOR_TEXTURE_SIZE, true)
                    .map_err(to_io)?;
            std::fs::write(dir.join(&color_file), png)?;
        }
        layers.push(ExportedLayer {
            name: layer.name.clone(),
            color: layer.color,
            splat: splats[i / 4].clone(),
            channel: i % 4,
            mask: mask_file,
            texture: color_file,
            material,
        });
    }

    let size = hm.size();
    let info = ExportInfo {
        resolution: hm.width(),
        width_m: size.x,
        length_m: size.y,
        height_m: raw.max_height - raw.min_height,
        lowest: raw.min_height,
        spacing: hm.spacing(),
        alphamap: res,
        splats,
        layers,
    };
    std::fs::write(dir.join("terrain.json"), info.json())?;
    std::fs::write(dir.join("unity-import.txt"), info.note())?;
    Ok((
        format!(
            "In Unity: Import Raw, Depth 16 bit, Byte Order Windows, Resolution {}, Terrain Size {} x {:.1} x {} m. The steps are in unity-import.txt.",
            info.resolution, info.width_m, info.height_m, info.length_m
        ),
        problems,
    ))
}

/// Side of each layer's solid colour texture, in pixels.
const COLOR_TEXTURE_SIZE: usize = 8;

/// Side of the pictures one repeat of a layer's node material is worked out
/// into, in pixels.
const BAKED_TILE_SIZE: usize = 256;

/// How wide one repeat of a node material is on the ground, in metres. The
/// same as `TF_GROUND_TILE` in the 3D view's shader.
const GROUND_TILE_METRES: f32 = 2.0;

/// The pictures a paint layer that uses a node material is exported with.
struct LayerMaterial {
    name: String,
    normal: String,
    mask_map: String,
}

/// Unity's control texture (alphamap) size for a terrain with `points` grid
/// points per side: the largest power of two up to `points - 1`, 16 to 4096.
pub fn unity_alphamap_resolution(points: usize) -> usize {
    let cells = points.saturating_sub(1).max(1);
    let pow = 1usize << (usize::BITS - 1 - cells.leading_zeros());
    pow.clamp(16, 4096)
}

struct ExportedLayer {
    name: String,
    color: [u8; 3],
    splat: String,
    channel: usize,
    mask: String,
    texture: String,
    material: Option<LayerMaterial>,
}

struct ExportInfo {
    resolution: usize,
    width_m: f32,
    length_m: f32,
    height_m: f32,
    lowest: f32,
    spacing: f32,
    alphamap: usize,
    splats: Vec<String>,
    layers: Vec<ExportedLayer>,
}

const CHANNELS: [&str; 4] = ["red", "green", "blue", "alpha"];

impl ExportInfo {
    fn unity_ok(&self) -> bool {
        self.resolution >= 33 && (self.resolution - 1).is_power_of_two()
    }

    /// Machine-readable description, read by the Unity-side importer.
    /// The format is described in docs/TERRAIN.md.
    fn json(&self) -> String {
        let layers: Vec<String> = self
            .layers
            .iter()
            .map(|l| {
                let [r, g, b] = l.color;
                let material = match &l.material {
                    Some(m) => format!(
                        ",\n      \"material\": {},\n      \"normalMap\": {},\n      \"maskMap\": {},\n      \"tileOffset\": [{}, 0]",
                        json_str(&m.name),
                        json_str(&m.normal),
                        json_str(&m.mask_map),
                        -self.width_m,
                    ),
                    None => String::new(),
                };
                format!(
                    "    {{\n      \"name\": {},\n      \"colorSrgb\": [{r}, {g}, {b}],\n      \"colorHex\": \"#{r:02X}{g:02X}{b:02X}\",\n      \"texture\": {},\n      \"tileSize\": [2, 2],\n      \"metallic\": 0,\n      \"smoothness\": 0,\n      \"splatmap\": {},\n      \"channel\": \"{}\",\n      \"mask\": {}{material}\n    }}",
                    json_str(&l.name),
                    json_str(&l.texture),
                    json_str(&l.splat),
                    ["r", "g", "b", "a"][l.channel],
                    json_str(&l.mask),
                )
            })
            .collect();
        let splats: Vec<String> = self.splats.iter().map(|s| json_str(s)).collect();
        format!(
            "{{
  \"format\": \"terraforge-terrain\",
  \"version\": 1,
  \"units\": \"metres\",
  \"axes\": \"TerraForge is right-handed and Unity left-handed, so Unity = (-x, y, z). Values below are already in Unity's axes.\",
  \"position\": [{unity_x}, {lowest}, 0],
  \"size\": {{ \"width\": {width}, \"height\": {height}, \"length\": {length} }},
  \"pointSpacing\": {spacing},
  \"heightmap\": {{
    \"file\": \"heightmap.raw\",
    \"png\": \"heightmap.png\",
    \"resolution\": {res},
    \"bits\": 16,
    \"byteOrder\": \"little-endian\",
    \"firstRow\": \"TerraForge's near edge (z = 0), which is Unity's row 0\",
    \"columns\": \"column 0 is TerraForge's highest x, which is Unity's x = position.x\",
    \"meaning\": \"0 = position.y, 65535 = position.y + size.height\",
    \"unityResolutionOk\": {ok}
  }},
  \"alphamap\": {{
    \"resolution\": {alpha},
    \"files\": [{splats}],
    \"channelsPerFile\": 4,
    \"firstRow\": \"TerraForge's near edge (z = 0), which is Unity's row 0, so the image's top row is alphamap row 0\",
    \"columns\": \"column 0 is TerraForge's highest x, which is Unity's x = position.x\",
    \"texelCenter\": \"texel x covers (x + 0.5) / resolution of the width, like Unity\",
    \"sumsTo\": 255
  }},
  \"shading\": \"A layer without a material is a flat colour: diffuse texture only, no normal map, metallic 0, smoothness 0. A layer with a material has one repeat of it as texture, normalMap (tangent space, green up) and maskMap (Unity's layout: red metallic, green occlusion, blue height, alpha smoothness), with tileOffset so it lines up with TerraForge.\",
  \"layers\": [
{layers}
  ]
}}
",
            lowest = self.lowest,
            unity_x = -self.width_m,
            width = self.width_m,
            height = self.height_m,
            length = self.length_m,
            spacing = self.spacing,
            res = self.resolution,
            ok = self.unity_ok(),
            alpha = self.alphamap,
            splats = splats.join(", "),
            layers = layers.join(",\n"),
        )
    }

    /// Plain steps for doing it by hand in Unity's editor.
    fn note(&self) -> String {
        let res_note = if self.unity_ok() {
            String::new()
        } else {
            format!(
                "\nNote: Unity needs a heightmap resolution of 33, 65, 129, 257, 513, 1025, 2049 or 4097. \
                 This one is {}. Make a new terrain at one of those sizes, or resize the heightmap in an image editor.\n",
                self.resolution
            )
        };
        let mut layer_lines = String::new();
        for (i, l) in self.layers.iter().enumerate() {
            layer_lines += &format!(
                "  {}. {}: {} of {}, texture {}\n",
                i + 1,
                l.name,
                CHANNELS[l.channel],
                l.splat,
                l.texture
            );
            if let Some(m) = &l.material {
                layer_lines += &format!(
                    "     Uses the material {}: also set Normal Map {} and Mask Map {} (untick sRGB on both),\n     and Tile Offset X {}, Y 0, so it lines up with TerraForge.\n",
                    m.name, m.normal, m.mask_map, -self.width_m
                );
            }
        }
        let masks: Vec<&str> = self.layers.iter().map(|l| l.mask.as_str()).collect();
        format!(
            "TerraForge terrain export
=========================

Files
  terrain.json    everything below in one file, for an import script
  heightmap.raw   16-bit heightmap for Unity (Byte Order: Windows)
  heightmap.png   the same heightmap as a 16-bit PNG, for other tools
  {splats}   paint layers, four per image (red, green, blue, alpha), {alpha} x {alpha}
  layer_N_..._color.png   one colour texture per layer, to look the same as in TerraForge
  layer_N_..._normal.png, layer_N_..._maskmap.png   only for layers that use a material
  {masks}   one greyscale mask per layer (white = fully covered)

Heightmap in Unity
  1. Select your Terrain and open Terrain Settings (the gear icon).
  2. Set Terrain Width {width} m, Terrain Length {length} m, Terrain Height {height:.2} m.
  3. Click Import Raw... and choose heightmap.raw.
  4. Use Depth: Bit 16, Resolution: {res}, Byte Order: Windows, Flip Vertically: off.
  5. Set Control Texture Resolution to {alpha}.
  6. Set the terrain's Position to X -{width}, Y {lowest:.2}, Z 0.
  Unity is left-handed, so TerraForge's +X becomes Unity's -X. The files already hold the
  columns from high x to low, so with this position the terrain sits where TerraForge's
  scene export expects it and is not mirrored.
  If the hills still come out mirrored front to back, import again with Flip Vertically: on,
  and tell us, so the export can be fixed.
{res_note}
Paint layers in Unity
  Make one Terrain Layer per line below, in this order, so the splat map channels line up.
  Give each one its colour texture, Tile Size 2 x 2, Metallic 0 and Smoothness 0:
{layer_lines}
  Unity's Terrain Tools package can bring the splat maps in: Window > Terrain > Terrain Toolbox,
  Terrain Utilities, Import Splatmaps. Or paint by hand using the layer masks as a guide.
",
            splats = self.splats.join(", "),
            masks = masks.join(", "),
            alpha = self.alphamap,
            width = self.width_m,
            length = self.length_m,
            height = self.height_m,
            res = self.resolution,
            lowest = self.lowest,
        )
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Colours offered for new layers, in turn.
const NEW_LAYER_COLOURS: [[u8; 3]; 8] = [
    [72, 110, 60],
    [150, 120, 84],
    [92, 92, 96],
    [210, 200, 160],
    [64, 92, 120],
    [170, 90, 70],
    [230, 232, 236],
    [120, 140, 70],
];

fn falloff_row(ui: &mut egui::Ui, falloff: &mut Falloff) {
    ui.horizontal(|ui| {
        ui.label("Edge:")
            .note("How the effect fades toward the edge of the circle.");
        for f in Falloff::ALL {
            ui.selectable_value(falloff, f, f.label());
        }
    });
}

fn mode_hover(mode: BrushMode) -> String {
    let key = match mode {
        BrushMode::Raise => "Shift turns it into Lower.",
        BrushMode::Lower => "Shift turns it into Raise.",
        BrushMode::Erode => "Erosion means wearing land down, the way weather does.",
        _ => "",
    };
    format!("{}\n{} {key}", mode.label(), mode.help())
}

/// Which points the preview would change, for tinting them in the 3D view.
/// `None` when there is no preview, it changes neither heights nor paint, or
/// it makes a whole new terrain of another size (everything changes, so no tint).
pub(crate) fn preview_tint<'a>(
    terrain: &'a Heightmap,
    paint: &'a PaintLayers,
    preview: &'a Option<Preview>,
) -> Option<Box<dyn Fn(usize, usize) -> bool + 'a>> {
    let p = preview.as_ref()?;
    if p.heights.is_none() && p.paint.is_none() {
        return None;
    }
    let (h, shown_paint) = shown(terrain, paint, preview);
    if h.width() != terrain.width() || h.depth() != terrain.depth() {
        return None;
    }
    let (heights, repaint) = (p.heights.is_some(), p.paint.is_some());
    Some(Box::new(move |x, z| {
        (heights && (h.get(x, z) - terrain.get(x, z)).abs() > 0.01)
            || (repaint && shown_paint.color(x, z) != paint.color(x, z))
    }))
}

pub(crate) fn shown<'a>(
    terrain: &'a Heightmap,
    paint: &'a PaintLayers,
    preview: &'a Option<Preview>,
) -> (&'a Heightmap, &'a PaintLayers) {
    let p = preview.as_ref();
    (
        p.and_then(|p| p.heights.as_ref()).unwrap_or(terrain),
        p.and_then(|p| p.paint.as_ref()).unwrap_or(paint),
    )
}

fn union(a: Area, b: Area) -> Area {
    (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
}

/// Letters, digits, - and _ only, so the name works as a file name everywhere.
fn file_safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "layer".into() } else { s }
}

/// Files dropped on the window that look like heightmaps.
pub fn dropped_heightmap(ctx: &egui::Context) -> Option<PathBuf> {
    ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .find(|p| {
                p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    ["raw", "r16", "png"].contains(&e.to_ascii_lowercase().as_str())
                })
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_layer_lands_in_the_gap_under_the_pointer() {
        let rows: Vec<egui::Rect> = (0..4)
            .map(|i| {
                egui::Rect::from_min_size(egui::pos2(0.0, i as f32 * 30.0), egui::vec2(100.0, 28.0))
            })
            .collect();
        assert_eq!(drop_slot(&rows, -5.0), 0, "above the first row");
        assert_eq!(drop_slot(&rows, 20.0), 1, "lower half of the first row");
        assert_eq!(drop_slot(&rows, 200.0), 4, "below the last row");
        // Layer 0 dropped under layer 2 ends at place 2; layer 3 dropped at
        // the top ends at place 0; dropped next to itself, it stays.
        assert_eq!(place_after_drop(0, 3), 2);
        assert_eq!(place_after_drop(3, 0), 0);
        assert_eq!(place_after_drop(1, 1), 1);
        assert_eq!(place_after_drop(1, 2), 1);
    }

    #[test]
    fn moving_a_layer_keeps_the_brush_on_its_layer_and_undoes() {
        let mut a = crate::terrain_view::tests::editor("move_layer");
        let before = a.paint.clone();
        a.paint_brush.layer = 1; // Dirt
        a.move_layer(3, 0); // Sand to the top
        let names: Vec<&str> = a.paint.layers().iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Sand", "Grass", "Dirt", "Rock"]);
        assert_eq!(a.paint.layers()[a.paint_brush.layer].name, "Dirt");
        assert_eq!(
            a.history.recent().next(),
            Some("Moved layer Sand to place 1")
        );
        a.undo();
        assert!(a.paint == before, "one undo puts the order back");
    }

    #[test]
    fn a_baked_texture_paints_layers_and_reuses_its_material() {
        let mut a = crate::terrain_view::tests::editor("texture_layer");
        let folder = std::env::temp_dir().join("tf_texture_layer_Stone");
        let files = [tf_texture::export::WrittenMap {
            channel: tf_texture::export::Channel::BaseColor,
            path: folder.join("Stone_BaseMap.png"),
            file: "Stone_BaseMap.png".into(),
            srgb: true,
            normal_map: false,
        }];
        let (grass, rock) = (a.paint.layers()[0].id, a.paint.layers()[2].id);
        let materials = a.materials.library.len();
        // The layer was moved while the texture baked: it is found by id.
        a.move_layer(2, 0);
        a.ground_layer_from_texture("Stone", &folder, &files, rock);
        a.ground_layer_from_texture("Stone", &folder, &files, grass);
        assert_eq!(
            a.materials.library.len(),
            materials + 1,
            "made once, then reused"
        );
        let uses = &a.materials.uses.map;
        assert!(uses.get(&ground_key("Rock")).is_some());
        assert_eq!(
            uses.get(&ground_key("Rock")),
            uses.get(&ground_key("Grass"))
        );
        assert_eq!(a.history.recent().next(), Some("Painted Grass with Stone"));
    }

    #[test]
    fn a_picture_paints_a_layer_in_one_undo_step() {
        let mut a = crate::terrain_view::tests::editor("picture_layer");
        let rock = a.paint.layers()[2].id;
        let (materials, uses) = (a.materials.library.len(), a.materials.uses.map.clone());
        a.ground_layer_from_picture(rock, std::path::Path::new("/pictures/cliff.png"));
        assert_eq!(a.materials.library.len(), materials + 1);
        let key = a.materials.uses.map.get(&ground_key("Rock")).cloned();
        let made = a.materials.library.last().unwrap();
        assert_eq!(key, Some(material_key(made)));
        assert_eq!(a.history.recent().next(), Some("Painted Rock with cliff"));
        a.undo();
        assert_eq!(a.materials.library.len(), materials, "the material goes");
        assert_eq!(a.materials.uses.map, uses, "the layer looks as before");
    }

    #[test]
    fn size_menu_offers_big_terrains() {
        assert_eq!(crate::app::TERRAIN_SIZES, [129, 257, 513, 1025, 2049, 4097]);
    }

    #[test]
    fn preview_tint_marks_only_changed_points() {
        let hm = Heightmap::flat(33, 33, 1.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let raised = |by: f32| {
            let mut h = hm.clone();
            h.set(5, 7, by);
            Some(Preview {
                label: "Raised".into(),
                summary: "Raises one point.".into(),
                heights: Some(h),
                paint: None,
                area: Some((5, 7, 5, 7)),
                from_ramp: false,
            })
        };
        let preview = raised(1.0);
        let tint = preview_tint(&hm, &paint, &preview).unwrap();
        for z in 0..33 {
            for x in 0..33 {
                assert_eq!(tint(x, z), (x, z) == (5, 7), "({x}, {z})");
            }
        }
        let preview = raised(0.005);
        let tint = preview_tint(&hm, &paint, &preview).unwrap();
        assert!(!tint(5, 7));

        let bigger = Heightmap::flat(65, 65, 1.0);
        let preview = Some(Preview {
            label: "New terrain".into(),
            summary: "Makes a new terrain.".into(),
            paint: Some(PaintLayers::for_heightmap(&bigger)),
            heights: Some(bigger),
            area: None,
            from_ramp: false,
        });
        assert!(preview_tint(&hm, &paint, &preview).is_none());
    }

    #[test]
    fn export_writes_every_file() {
        let dir = std::env::temp_dir().join(format!("tf_export_test_{}", std::process::id()));
        let mut hm = Heightmap::flat(33, 33, 1.0);
        tf_terrain::add_hills(&mut hm, 1, 10.0);
        let mut paint = PaintLayers::for_heightmap(&hm);
        paint.auto_paint(&hm);
        let (note, _) =
            write_unity_export(&hm, &paint, &[], &mut Default::default(), &dir).unwrap();
        assert!(note.contains("Resolution 33"));
        for f in [
            "heightmap.raw",
            "heightmap.png",
            "splatmap_0.png",
            "layer_1_Grass_mask.png",
            "layer_1_Grass_color.png",
            "layer_4_Sand_mask.png",
            "unity-import.txt",
            "terrain.json",
        ] {
            assert!(dir.join(f).exists(), "{f} missing");
        }
        assert_eq!(
            std::fs::read(dir.join("heightmap.raw")).unwrap().len(),
            33 * 33 * 2
        );
        let text = std::fs::read_to_string(dir.join("unity-import.txt")).unwrap();
        assert!(text.contains("1. Grass: red of splatmap_0.png, texture layer_1_Grass_color.png"));
        assert!(text.contains("Control Texture Resolution to 32"));
        let json = std::fs::read_to_string(dir.join("terrain.json")).unwrap();
        assert!(json.contains("\"resolution\": 33"));
        assert!(json.contains("\"colorHex\": \"#608042\""));
        assert!(json.contains("\"files\": [\"splatmap_0.png\"]"));
        assert!(!text.contains("Note: Unity needs"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn material_layer_exports_baked_pictures() {
        let dir = std::env::temp_dir().join(format!("tf_export_material_{}", std::process::id()));
        let hm = Heightmap::flat(33, 33, 1.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let mud = tf_material::Material::new("Mud");
        write_unity_export(&hm, &paint, &[Some(&mud)], &mut Default::default(), &dir).unwrap();
        for f in [
            "layer_1_Grass_color.png",
            "layer_1_Grass_normal.png",
            "layer_1_Grass_maskmap.png",
        ] {
            assert!(dir.join(f).exists(), "{f} missing");
        }
        // Other layers keep their flat colour and get no extra pictures.
        assert!(!dir.join("layer_2_Rock_normal.png").exists());
        let json = std::fs::read_to_string(dir.join("terrain.json")).unwrap();
        assert!(json.contains("\"material\": \"Mud\""), "{json}");
        assert!(json.contains("\"tileOffset\": [-32, 0]"), "{json}");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(parsed["layers"][0]["normalMap"], "layer_1_Grass_normal.png");
        let text = std::fs::read_to_string(dir.join("unity-import.txt")).unwrap();
        assert!(text.contains("Uses the material Mud"), "{text}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn unity_export_follows_the_flip_x_rule() {
        // Unity = (-x, y, z): terrain at (-width, lowest, 0), file row r = TerraForge z r,
        // column c = TerraForge x (width - 1 - c).
        let dir = std::env::temp_dir().join(format!("tf_export_axes_{}", std::process::id()));
        let mut hm = Heightmap::flat(33, 33, 2.0);
        hm.set(32, 0, 10.0); // TerraForge: highest x, near edge
        let paint = PaintLayers::for_heightmap(&hm);
        write_unity_export(&hm, &paint, &[], &mut Default::default(), &dir).unwrap();
        let raw = std::fs::read(dir.join("heightmap.raw")).unwrap();
        let first = u16::from_le_bytes([raw[0], raw[1]]);
        assert_eq!(
            first, 65535,
            "file row 0, column 0 is TerraForge (x high, z 0)"
        );
        let json = std::fs::read_to_string(dir.join("terrain.json")).unwrap();
        assert!(json.contains("\"position\": [-64, 0, 0]"), "{json}");
        assert!(json.contains("Unity = (-x, y, z)"));
        let text = std::fs::read_to_string(dir.join("unity-import.txt")).unwrap();
        assert!(text.contains("Position to X -64, Y 0.00, Z 0."));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn odd_sizes_get_a_unity_note() {
        let info = ExportInfo {
            resolution: 100,
            width_m: 99.0,
            length_m: 99.0,
            height_m: 5.0,
            lowest: 0.0,
            spacing: 1.0,
            alphamap: 64,
            splats: vec!["s.png".into()],
            layers: Vec::new(),
        };
        assert!(info.note().contains("Note: Unity needs"));
        assert!(info.json().contains("\"unityResolutionOk\": false"));
    }

    #[test]
    fn alphamap_size_follows_unity() {
        assert_eq!(unity_alphamap_resolution(257), 256);
        assert_eq!(unity_alphamap_resolution(513), 512);
        assert_eq!(unity_alphamap_resolution(100), 64);
        assert_eq!(unity_alphamap_resolution(9), 16);
        assert_eq!(unity_alphamap_resolution(10000), 4096);
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(json_str("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_safe("Wet rock/2"), "Wet_rock_2");
        assert_eq!(file_safe(""), "layer");
    }
}
