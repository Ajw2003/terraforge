//! The Paint texture tool's Inspector: brush, stencil, picture to project,
//! layers with masks, and saving texture sets for Unity.

use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use tf_paint::channel::{linear_to_srgb, srgb_to_linear};
use tf_paint::{
    BlendMode, Channel, Fill, FillSource, Layer, LayerKind, Mask, MaskBase, Project, RESOLUTIONS,
    Values,
};

use super::{PaintTool, has_uvs};
use crate::app::EditorApp;
use crate::help::Note;
use crate::settings::Detail;

/// A full-width button with a hover note.
fn wide_button(ui: &mut egui::Ui, label: &str, help: &str) -> bool {
    ui.add_sized([ui.available_width(), 26.0], egui::Button::new(label))
        .note(help)
        .clicked()
}

/// A colour picker for a linear colour.
fn colour_edit(ui: &mut egui::Ui, linear: &mut [f32; 3]) -> bool {
    let mut srgb = linear.map(linear_to_srgb);
    let changed = ui.color_edit_button_rgb(&mut srgb).changed();
    if changed {
        *linear = srgb.map(srgb_to_linear);
    }
    changed
}

/// Sliders and pickers for the values of the ticked channels.
fn values_ui(ui: &mut egui::Ui, values: &mut Values, on: impl Fn(Channel) -> bool) {
    egui::Grid::new(ui.next_auto_id()).num_columns(2).show(ui, |ui| {
        if on(Channel::BaseColour) {
            ui.label("Base colour").note(Channel::BaseColour.help());
            colour_edit(ui, &mut values.base_colour);
            ui.end_row();
        }
        if on(Channel::Roughness) {
            ui.label("Roughness").note(Channel::Roughness.help());
            ui.add(egui::Slider::new(&mut values.roughness, 0.0..=1.0));
            ui.end_row();
        }
        if on(Channel::Metallic) {
            ui.label("Metallic").note(Channel::Metallic.help());
            ui.add(egui::Slider::new(&mut values.metallic, 0.0..=1.0));
            ui.end_row();
        }
        if on(Channel::Height) {
            ui.label("Height").note(
                "0.5 leaves the surface flat. Higher raises bumps, lower carves grooves. Unity reads it through the normal map.",
            );
            ui.add(egui::Slider::new(&mut values.height, 0.0..=1.0));
            ui.end_row();
        }
        if on(Channel::Emissive) {
            ui.label("Glow").note(Channel::Emissive.help());
            colour_edit(ui, &mut values.emissive);
            ui.end_row();
        }
    });
}

/// Ticks for which channels something changes.
fn channel_ticks(ui: &mut egui::Ui, set: &mut tf_paint::channel::ChannelSet) {
    ui.horizontal_wrapped(|ui| {
        for c in Channel::PAINTABLE {
            let mut on = set.has(c);
            if ui.checkbox(&mut on, c.label()).note(c.help()).changed() {
                set.set(c, on);
            }
        }
    });
}

impl EditorApp {
    /// Tool options strip for the Paint texture tool.
    pub fn paint_tool_options(&mut self, ui: &mut egui::Ui) {
        for t in PaintTool::ALL {
            ui.selectable_value(&mut self.texpaint.tool, t, t.label())
                .note(t.help());
        }
        ui.separator();
        if self.texpaint.tool != PaintTool::Project {
            ui.label("Size");
            ui.add(
                egui::Slider::new(&mut self.texpaint.brush.radius, 0.002..=5.0)
                    .logarithmic(true)
                    .suffix(" m"),
            )
            .note("Brush radius in metres. Keys: [ and ]");
        }
        let hint = match self.texpaint.tool {
            PaintTool::Clone => "Alt+click to set the source, then paint.",
            PaintTool::Project => "Ctrl+drag moves the picture.",
            _ if self.texpaint.stencil.is_some() => "Ctrl+drag moves the stencil.",
            _ => "Paints on the picked model.",
        };
        ui.label(RichText::new(hint).weak());
    }

    /// Inspector for the Paint texture tool.
    pub fn paint_inspector(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.models.doc.active else {
            ui_kit::heading(ui, Kind::Start, "Texture painting");
            ui.label(RichText::new("Pick a model in the Models list to paint it.").weak());
            return;
        };
        let name = self
            .models
            .doc
            .list
            .get(id)
            .map(|m| m.name.clone())
            .unwrap_or_default();
        if !self.texpaint.is_painted(id) {
            ui_kit::heading(ui, Kind::Start, "Texture painting");
            self.start_panel(ui, id, &name);
            return;
        }
        if self.texpaint.baking(id) {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label("Working out the model's edges, gaps and shade for painting…");
            });
        }
        // What you need right now: the brush, and the picture when projecting.
        ui_kit::heading(ui, Kind::Start, &format!("Brush on {name}"));
        self.brush_panel(ui);
        if self.texpaint.tool == PaintTool::Project {
            ui.add_space(6.0);
            ui_kit::heading(ui, Kind::Look, "Picture to project");
            self.projection_panel(ui);
        }
        ui.add_space(6.0);

        let sections = Sections::new("texture_paint").first_open("layers");
        sections.show(
            ui,
            "layers",
            Kind::Parts,
            "Layers",
            "Paint, fill and mask layers",
            |ui| self.layers_panel(ui, id),
        );
        let summary = match &self.texpaint.stencil {
            Some(st) => st.place.name.clone(),
            None => "No stencil".to_string(),
        };
        sections.show(ui, "stencil", Kind::Shape, "Stencil", summary, |ui| {
            self.stencil_panel(ui)
        });
        sections.show(
            ui,
            "save",
            Kind::Files,
            "Save for Unity",
            "Texture files for the model",
            |ui| self.save_panel(ui, id, &name),
        );
        if self.settings.detail == Detail::Full {
            sections.show(
                ui,
                "settings",
                Kind::More,
                "Painting settings",
                "Picture size, bump depth and edges",
                |ui| self.project_settings_panel(ui, id),
            );
        }
    }

    fn start_panel(&mut self, ui: &mut egui::Ui, id: u64, name: &str) {
        ui.label(format!("{name} is not painted yet."));
        let mesh = super::local_mesh(self, id);
        let uvs = mesh.as_ref().is_some_and(has_uvs);
        if !uvs {
            ui.label(
                "Painting needs a UV layout, so every face has its own place on the picture. This model has none yet.",
            );
            if wide_button(
                ui,
                "Unwrap UVs now",
                "Lays the faces flat on the picture, cut along seams. You can undo this.",
            ) {
                self.model_step(&format!("Unwrapped UVs of {name}"), |doc| {
                    if let Some(m) = doc.list.get_mut(id) {
                        tf_model::uv::unwrap(&mut m.mesh, None, 0.02);
                    }
                    Ok(())
                });
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Picture size").note(
                "Texels across each map. 2048 suits a prop seen up close; 1024 is fine for small things. Bigger takes more memory.",
            );
            for r in RESOLUTIONS {
                ui.selectable_value(&mut self.texpaint.resolution, r, format!("{r}"));
            }
        });
        if wide_button(
            ui,
            &format!("Start painting {name}"),
            "Adds a grey base and an empty paint layer. Then paint, or add a smart material from Layers.",
        ) {
            self.start_painting(id);
        }
        if wide_button(
            ui,
            "Open saved painting",
            "Reads this model's layers from the paintings folder.",
        ) {
            self.open_painting(id);
        }
    }

    fn brush_panel(&mut self, ui: &mut egui::Ui) {
        let presets = tf_paint::presets::brushes();
        ui.horizontal_wrapped(|ui| {
            for (i, p) in presets.iter().enumerate() {
                let on = self.texpaint.brush_choice == Some(i);
                if ui
                    .add(egui::Button::selectable(on, p.name))
                    .note(p.help)
                    .clicked()
                {
                    let radius = self.texpaint.brush.radius;
                    self.texpaint.brush = p.brush.clone();
                    self.texpaint.brush.radius = radius;
                    self.texpaint.brush_choice = Some(i);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Tool");
            for t in PaintTool::ALL {
                ui.selectable_value(&mut self.texpaint.tool, t, t.label())
                    .note(t.help());
            }
        });
        let before = self.texpaint.brush.clone();
        let full = self.settings.detail == Detail::Full;
        let b = &mut self.texpaint.brush;
        egui::Grid::new("paint-brush")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Size")
                    .note("Brush radius in metres. Keys: [ and ]");
                ui.add(
                    egui::Slider::new(&mut b.radius, 0.002..=5.0)
                        .logarithmic(true)
                        .suffix(" m"),
                );
                ui.end_row();
                ui.label("Hardness")
                    .note("0 fades softly to the edge; 1 is a crisp edge.");
                ui.add(egui::Slider::new(&mut b.hardness, 0.0..=1.0));
                ui.end_row();
                ui.label("Flow")
                    .note("How much each dab lays down. Low flow builds up slowly.");
                ui.add(egui::Slider::new(&mut b.flow, 0.01..=1.0));
                ui.end_row();
                if full {
                    ui.label("Spacing").note(
                        "Gap between dabs, as a share of the size. Small gaps make smooth lines.",
                    );
                    ui.add(egui::Slider::new(&mut b.spacing, 0.02..=2.0));
                    ui.end_row();
                }
            });
        ui.label("Paints into");
        channel_ticks(ui, &mut b.channels);
        let channels = b.channels;
        values_ui(ui, &mut b.values, |c| channels.has(c));
        ui.horizontal_wrapped(|ui| {
            ui.label("Mirror").note(
                "Paints the same stroke on the other side of the model, across its own middle.",
            );
            ui.checkbox(&mut b.symmetry.x, "Left-right");
            ui.checkbox(&mut b.symmetry.y, "Top-bottom");
            ui.checkbox(&mut b.symmetry.z, "Front-back");
        });
        if full {
            ui.checkbox(&mut b.front_only, "Only paint what faces me")
                .note("Leaves the back of thin parts alone when painting through.");
        }
        if *b != before {
            self.texpaint.brush_choice = None;
        }
    }

    fn stencil_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        match &mut self.texpaint.stencil {
            None => {
                if ui
                    .button("Add a stencil picture…")
                    .note("The brush only paints where the picture is light, like spraying through a cut-out. It stays put on screen.")
                    .clicked()
                {
                    self.load_paint_picture(&ctx, true);
                }
            }
            Some(s) => {
                ui.label(format!("Stencil: {}", s.place.name));
                place_ui(ui, &mut s.place.center, &mut s.place.size, &mut s.place.angle);
                ui.checkbox(&mut s.invert, "Paint where it is dark instead");
                let mut remove = false;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Use another picture…").clicked() {
                        self.load_paint_picture(&ctx, true);
                    }
                    remove = ui.button("Remove stencil").clicked();
                });
                if remove {
                    self.texpaint.stencil = None;
                }
            }
        }
    }

    fn projection_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        match &mut self.texpaint.projection {
            None => {
                if wide_button(
                    ui,
                    "Pick a picture to project…",
                    "A photo, a logo or a hand-drawn sheet. It is laid on the model as you see it.",
                ) {
                    self.load_paint_picture(&ctx, false);
                }
            }
            Some(p) => {
                ui.label(format!("Picture: {}", p.place.name));
                place_ui(
                    ui,
                    &mut p.place.center,
                    &mut p.place.size,
                    &mut p.place.angle,
                );
                ui.horizontal(|ui| {
                    ui.label("Strength");
                    ui.add(egui::Slider::new(&mut p.strength, 0.0..=1.0));
                });
                ui.label(RichText::new("Base colour comes from the picture; the other ticked channels use the brush values.").weak());
                if wide_button(
                    ui,
                    "Project",
                    "Lays the picture onto the faces you can see. Hidden faces are left alone. You can undo this.",
                ) {
                    self.project_now();
                }
                if ui.button("Use another picture…").clicked() {
                    self.load_paint_picture(&ctx, false);
                }
            }
        }
    }

    fn layers_panel(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(project) = self.texpaint.doc.projects.get(&id) else {
            return;
        };
        let rows: Vec<(u64, String, String, bool, bool)> = project
            .layers
            .iter()
            .rev()
            .map(|l| {
                (
                    l.id,
                    l.name.clone(),
                    l.kind_words(),
                    l.visible,
                    l.mask.is_some(),
                )
            })
            .collect();
        let active = project.active;
        for (lid, name, kind, shown, masked) in rows {
            ui.horizontal(|ui| {
                let eye = if shown { "Shown" } else { "Hidden" };
                if ui
                    .small_button(eye)
                    .note("Show or hide this layer.")
                    .clicked()
                {
                    self.paint_step(
                        if shown {
                            "Hid a layer"
                        } else {
                            "Showed a layer"
                        },
                        |doc| {
                            if let Some(l) =
                                doc.projects.get_mut(&id).and_then(|p| p.layer_mut(lid))
                            {
                                l.visible = !shown;
                            }
                        },
                    );
                }
                let words = if masked {
                    format!("{name}   {kind}, masked")
                } else {
                    format!("{name}   {kind}")
                };
                let row = egui::Button::selectable(active == Some(lid), words)
                    .min_size(egui::vec2(ui.available_width(), 22.0));
                let row = ui.add(row).note(
                    "Click to paint on this layer and change its settings. Right-click to copy or paste a layer.",
                );
                let pick = |app: &mut Self| {
                    app.paint_step(&format!("Picked layer {name}"), |doc| {
                        if let Some(p) = doc.projects.get_mut(&id) {
                            p.active = Some(lid);
                            p.on_mask = false;
                        }
                    });
                };
                if row.clicked() {
                    pick(self);
                }
                let pasteable = self.texpaint.layer_clip.is_some();
                let mut chosen = None;
                row.context_menu(|ui| {
                    if ui
                        .button("Copy")
                        .note("Copies this layer, to paste onto this model or another painted one. Key: Ctrl+C")
                        .clicked()
                    {
                        chosen = Some(true);
                    }
                    if ui
                        .add_enabled(pasteable, egui::Button::new("Paste"))
                        .note("Adds the copied layer above this one. You can undo this. Key: Ctrl+V")
                        .disabled_note("Copy a layer first.")
                        .clicked()
                    {
                        chosen = Some(false);
                    }
                    if chosen.is_some() {
                        ui.close();
                    }
                });
                if let Some(copy) = chosen {
                    if active != Some(lid) {
                        pick(self);
                    }
                    if copy {
                        self.copy_paint_layer(ui.ctx());
                    } else {
                        self.paste_paint_layer();
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Add paint layer")
                .note("An empty layer to paint on, above the picked one.")
                .clicked()
            {
                self.paint_step("Added a paint layer", |doc| {
                    if let Some(p) = doc.projects.get_mut(&id) {
                        let n = p.layers.len();
                        p.add_layer(Layer::paint(&format!("Paint {n}")));
                    }
                });
            }
            ui.menu_button("Add fill layer", |ui| self.add_fill_menu(ui, id));
            if let Some(lid) = active {
                if ui
                    .button("Duplicate")
                    .note("Makes a copy of the picked layer above it. To paste it onto another model, right-click the layer or press Ctrl+C, then Ctrl+V there.")
                    .clicked()
                {
                    self.paint_step("Duplicated a layer", |doc| {
                        if let Some(p) = doc.projects.get_mut(&id) {
                            p.duplicate_layer(lid);
                        }
                    });
                }
                if ui
                    .button("Up")
                    .note("Moves the picked layer over the one above it.")
                    .clicked()
                {
                    self.paint_step("Moved a layer up", |doc| {
                        if let Some(p) = doc.projects.get_mut(&id) {
                            p.move_layer(lid, true);
                        }
                    });
                }
                if ui
                    .button("Down")
                    .note("Moves the picked layer under the one below it.")
                    .clicked()
                {
                    self.paint_step("Moved a layer down", |doc| {
                        if let Some(p) = doc.projects.get_mut(&id) {
                            p.move_layer(lid, false);
                        }
                    });
                }
                if ui
                    .button("Delete")
                    .note("Removes the picked layer. You can undo this.")
                    .clicked()
                {
                    self.paint_step("Deleted a layer", |doc| {
                        if let Some(p) = doc.projects.get_mut(&id) {
                            p.remove_layer(lid);
                        }
                    });
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let smart = tf_paint::presets::smart_materials();
            let pick = self
                .texpaint
                .smart_choice
                .min(smart.len().saturating_sub(1));
            egui::ComboBox::from_id_salt("paint-smart")
                .selected_text(smart[pick].name)
                .show_ui(ui, |ui| {
                    for (i, m) in smart.iter().enumerate() {
                        ui.selectable_value(&mut self.texpaint.smart_choice, i, m.name)
                            .note(m.help);
                    }
                });
            if ui
                .button("Add smart material")
                .note(smart[pick].help)
                .clicked()
            {
                let layers = smart[pick].layers.clone();
                self.paint_step(
                    &format!("Added smart material {}", smart[pick].name),
                    |doc| {
                        if let Some(p) = doc.projects.get_mut(&id) {
                            for l in layers {
                                p.add_layer(l);
                            }
                        }
                    },
                );
            }
        });
        ui.separator();
        self.layer_settings(ui, id);
    }

    fn add_fill_menu(&mut self, ui: &mut egui::Ui, id: u64) {
        let mut chosen: Option<(String, FillSource)> = None;
        if ui
            .button("Plain colour")
            .note("One colour, roughness and metallic over the whole model; shape it with a mask.")
            .clicked()
        {
            chosen = Some(("Fill".into(), FillSource::Plain));
        }
        ui.separator();
        ui.label(RichText::new("Textures").weak());
        for e in &self.textures.library {
            if let Some(stem) = e.file.file_stem()
                && ui.button(&e.doc.name).clicked()
            {
                chosen = Some((
                    e.doc.name.clone(),
                    FillSource::Texture(stem.to_string_lossy().into()),
                ));
            }
        }
        if self.textures.library.is_empty() {
            ui.label(RichText::new("None yet. Make one in Materials → Textures.").weak());
        }
        ui.separator();
        ui.label(RichText::new("Materials").weak());
        for e in &self.materials.library {
            if let Some(stem) = e.file.file_stem()
                && ui.button(&e.material.name).clicked()
            {
                chosen = Some((
                    e.material.name.clone(),
                    FillSource::Material(stem.to_string_lossy().into()),
                ));
            }
        }
        if let Some((name, source)) = chosen {
            ui.close();
            self.paint_step(&format!("Added fill layer {name}"), |doc| {
                if let Some(p) = doc.projects.get_mut(&id) {
                    let mut fill = Fill {
                        source,
                        ..Fill::default()
                    };
                    if fill.source == FillSource::Plain {
                        fill.values = Values {
                            base_colour: [0.5; 3],
                            ..Values::default()
                        };
                    }
                    p.add_layer(Layer::fill(&name, fill));
                }
            });
        }
    }

    fn layer_settings(&mut self, ui: &mut egui::Ui, id: u64) {
        let full = self.settings.detail == Detail::Full;
        let Some(project) = self.texpaint.doc.projects.get_mut(&id) else {
            return;
        };
        let Some(lid) = project.active else {
            ui.label(RichText::new("Pick a layer to change it.").weak());
            return;
        };
        let mut on_mask = project.on_mask;
        let Some(layer) = project.layer_mut(lid) else {
            return;
        };
        ui.label(RichText::new(format!("Layer: {}", layer.name)).strong());
        egui::Grid::new("paint-layer")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut layer.name);
                ui.end_row();
                ui.label("Opacity")
                    .note("How strongly the layer covers the ones under it.");
                let mut pct = layer.opacity * 100.0;
                if ui
                    .add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %"))
                    .changed()
                {
                    layer.opacity = pct / 100.0;
                }
                ui.end_row();
                ui.label("Blend")
                    .note("How the layer mixes with the ones under it.");
                egui::ComboBox::from_id_salt("paint-blend")
                    .selected_text(layer.blend.label())
                    .show_ui(ui, |ui| {
                        for m in BlendMode::ALL {
                            ui.selectable_value(&mut layer.blend, m, m.label());
                        }
                    });
                ui.end_row();
            });
        ui.label("Changes");
        channel_ticks(ui, &mut layer.channels);
        let channels = layer.channels;
        if let LayerKind::Fill(fill) = &mut layer.kind {
            ui.label(RichText::new(format!("Fill from {}", fill.source.label())).weak());
            if fill.source == FillSource::Plain {
                values_ui(ui, &mut fill.values, |c| channels.has(c));
            } else {
                egui::Grid::new("paint-fill").num_columns(2).show(ui, |ui| {
                    ui.label("Repeat")
                        .note("How many times the picture repeats across the model's UV layout.");
                    ui.add(egui::Slider::new(&mut fill.repeat, 0.25..=32.0).logarithmic(true));
                    ui.end_row();
                    ui.label("Tint")
                        .note("Multiplies the base colour. White keeps it as it is.");
                    colour_edit(ui, &mut fill.tint);
                    ui.end_row();
                });
            }
        }
        ui.separator();
        match &mut layer.mask {
            None => {
                ui.menu_button("Add mask", |ui| {
                    for (name, help, base) in tf_paint::presets::masks() {
                        if ui.button(name).note(help).clicked() {
                            layer.mask = Some(Mask::new(base));
                            ui.close();
                        }
                    }
                });
            }
            Some(mask) => {
                ui.label(RichText::new("Mask").strong())
                    .note("Says where the layer shows. Paint on it to show or hide parts by hand.");
                if let MaskBase::Smart(sm) = &mut mask.base {
                    ui.label(RichText::new(sm.kind.label()).weak())
                        .note(sm.kind.help());
                    egui::Grid::new("paint-smart-mask")
                        .num_columns(2)
                        .show(ui, |ui| {
                            ui.label("Amount");
                            ui.add(egui::Slider::new(&mut sm.amount, 0.0..=1.0));
                            ui.end_row();
                            ui.label("Softness");
                            ui.add(egui::Slider::new(&mut sm.softness, 0.0..=1.0));
                            ui.end_row();
                            ui.label("Breakup").note(
                                "Roughens the mask's edge with noise so it looks worn, not drawn.",
                            );
                            ui.add(egui::Slider::new(&mut sm.breakup, 0.0..=1.0));
                            ui.end_row();
                            if full {
                                ui.label("Breakup size");
                                ui.add(
                                    egui::Slider::new(&mut sm.breakup_size, 0.005..=2.0)
                                        .logarithmic(true)
                                        .suffix(" m"),
                                );
                                ui.end_row();
                                ui.label("Seed").note("Another pattern of the same kind.");
                                ui.add(egui::DragValue::new(&mut sm.seed));
                                ui.end_row();
                            }
                        });
                }
                ui.checkbox(&mut mask.invert, "Invert")
                    .note("Shows the layer where it was hidden and hides it where it showed.");
                ui.checkbox(&mut on_mask, "Paint on the mask")
                    .note("Brush strokes show (white) or hide (black) this layer instead of painting colour.");
                let mut remove = false;
                ui.horizontal_wrapped(|ui| {
                    if on_mask {
                        ui.selectable_value(
                            &mut self.texpaint.brush.mask_white,
                            true,
                            "Paint white (show)",
                        );
                        ui.selectable_value(
                            &mut self.texpaint.brush.mask_white,
                            false,
                            "Paint black (hide)",
                        );
                    }
                    remove = ui.button("Remove mask").clicked();
                });
                if remove {
                    layer.mask = None;
                    on_mask = false;
                }
            }
        }
        project.on_mask = on_mask && project.active_layer().is_some_and(|l| l.mask.is_some());
    }

    fn save_panel(&mut self, ui: &mut egui::Ui, id: u64, name: &str) {
        if wide_button(
            ui,
            "Save texture set for Unity",
            "Writes BaseColor, MetallicSmoothness, Normal, Occlusion, Height and Emission PNGs to exports/textures, with a note on which URP Lit slot each goes in.",
        ) {
            self.export_texture_set(id);
        }
        ui.label(
            RichText::new(format!(
                "Exporting {name} as .glb in Whole models carries these maps inside it too."
            ))
            .weak(),
        );
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Save painting")
                .note("Keeps the layers in the paintings folder, to carry on later.")
                .clicked()
            {
                self.save_painting(id);
            }
            if ui
                .button("Open saved painting")
                .note("Replaces these layers with the saved ones. You can undo this.")
                .clicked()
            {
                self.open_painting(id);
            }
        });
    }

    fn project_settings_panel(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(project) = self.texpaint.doc.projects.get_mut(&id) else {
            return;
        };
        settings_ui(ui, project);
        if ui
            .button("Stop painting this model")
            .note(
                "Removes the layers; the model goes back to its plain colours. You can undo this.",
            )
            .clicked()
        {
            let name = self.model_name(id);
            self.paint_step(&format!("Stopped painting {name}"), |doc| {
                doc.projects.remove(&id);
            });
        }
    }
}

fn settings_ui(ui: &mut egui::Ui, project: &mut Project) {
    egui::Grid::new("paint-settings")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Picture size")
                .note("Texels across each map. Changing it resizes what you painted.");
            egui::ComboBox::from_id_salt("paint-res")
                .selected_text(format!("{}", project.resolution))
                .show_ui(ui, |ui| {
                    for r in RESOLUTIONS {
                        if ui
                            .selectable_label(project.resolution == r, format!("{r}"))
                            .clicked()
                        {
                            project.set_resolution(r);
                        }
                    }
                });
            ui.end_row();
            ui.label("Bump depth")
                .note("How deep height painting looks in the normal map.");
            ui.add(egui::Slider::new(&mut project.bump_depth, 0.0..=4.0));
            ui.end_row();
            ui.label("Edge width")
                .note("How wide the worn-edge and dirt masks reach from edges.");
            ui.add(
                egui::Slider::new(&mut project.bake.edge_width, 0.002..=0.2)
                    .logarithmic(true)
                    .suffix(" m"),
            );
            ui.end_row();
            ui.label("Shade reach")
                .note("How far away parts still shade each other for the shadowed mask.");
            ui.add(
                egui::Slider::new(&mut project.bake.occlusion_distance, 0.05..=5.0)
                    .logarithmic(true)
                    .suffix(" m"),
            );
            ui.end_row();
            ui.label("Shade quality");
            ui.add(egui::Slider::new(&mut project.bake.occlusion_rays, 4..=128));
            ui.end_row();
        });
}

/// Where a picture sits over the view.
fn place_ui(ui: &mut egui::Ui, center: &mut tf_core::glam::Vec2, size: &mut f32, angle: &mut f32) {
    egui::Grid::new(ui.next_auto_id())
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Across");
            ui.add(egui::Slider::new(&mut center.x, 0.0..=1.0));
            ui.end_row();
            ui.label("Down");
            ui.add(egui::Slider::new(&mut center.y, 0.0..=1.0));
            ui.end_row();
            ui.label("Size");
            ui.add(egui::Slider::new(size, 0.05..=3.0).logarithmic(true));
            ui.end_row();
            ui.label("Turn");
            ui.add(egui::Slider::new(angle, -180.0..=180.0).suffix("°"));
            ui.end_row();
        });
}
