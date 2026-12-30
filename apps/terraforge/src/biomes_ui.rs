//! The Biomes tool (Paint and Scatter mode): biome rules that fill the
//! ground with plants, objects and paint, a preview before they apply, and
//! keeping them right when the ground changes. The rules themselves live in
//! `tf_biome`; this file is the editor side. See docs/BIOMES.md.

use crate::app::EditorApp;
use crate::help::Note;
use crate::history::Snapshot;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use tf_biome::{
    Biome, Biomes, Conditions, Fields, Made, MadeUndo, NoMasks, ObjectSource, PRESETS, Plan, Range,
    Resolve, What,
};
use tf_foliage::{FoliageDiff, PlantKind};
use tf_scatter::{Placements, Pool};
use tf_terrain::{ChunkGrid, PaintLayers, TerrainPatch};

/// Biomes and what they made, kept with the scene.
pub struct BiomeState {
    pub doc: Biomes,
    /// `doc` as it was at the last undo step, so edits become one step
    /// each once the mouse is let go.
    committed: Biomes,
    pub made: Made,
    /// Wetness and distance from water at the last run, to see which
    /// chunks a change moved.
    fields: Option<Fields>,
    /// The biome shown in the Inspector.
    pub picked: usize,
    /// A run waiting for Apply or Cancel.
    pub pending: Option<Pending>,
    /// Where "Save as preset" writes and saved presets are read from.
    presets_dir: PathBuf,
    preset_name: String,
}

/// A biome run shown before it is applied.
pub struct Pending {
    plan: Plan,
    /// The run covers every chunk (not only the changed ones).
    whole: bool,
}

impl Default for BiomeState {
    fn default() -> Self {
        Self::new(PathBuf::from("biomes"))
    }
}

impl BiomeState {
    pub fn new(presets_dir: PathBuf) -> Self {
        Self {
            doc: Biomes::default(),
            committed: Biomes::default(),
            made: Made::default(),
            fields: None,
            picked: 0,
            pending: None,
            presets_dir,
            preset_name: String::new(),
        }
    }

    /// A scene was opened (or a new one started).
    pub fn opened(&mut self, doc: Biomes, mut made: Made, placed: &Placements) {
        made.adopt_object_numbers(placed);
        self.committed = doc.clone();
        self.doc = doc;
        self.made = made;
        self.fields = None;
        self.picked = 0;
        self.pending = None;
    }

    pub fn after_history_step(&mut self) {
        self.committed = self.doc.clone();
        self.picked = self.picked.min(self.doc.list.len().saturating_sub(1));
    }

    /// True once biomes have been applied, so changes to the ground re-run them.
    pub fn applied(&self) -> bool {
        !self.made.is_empty()
    }

    fn saved_presets(&self) -> Vec<(String, PathBuf)> {
        let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(&self.presets_dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), p)))
            .collect();
        out.sort();
        out
    }
}

/// Biome changes in an undo step: the biomes before (when they changed)
/// and the records of the chunks a run changed, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BiomeUndo {
    pub doc: Option<Biomes>,
    pub made: Vec<MadeUndo>,
}

impl BiomeUndo {
    pub fn swap(self, s: &mut BiomeState) -> BiomeUndo {
        let doc = self.doc.map(|d| std::mem::replace(&mut s.doc, d));
        // Last made, first undone; the result is then in the right order
        // for undoing again (redo).
        let made = self
            .made
            .into_iter()
            .rev()
            .map(|m| m.swap(&mut s.made))
            .collect();
        s.pending = None;
        BiomeUndo { doc, made }
    }
}

/// The scene's names for what rules ask for.
struct Names<'a> {
    pools: &'a [Pool],
    library: &'a tf_assets::Library,
    paint: &'a PaintLayers,
}

impl Resolve for Names<'_> {
    fn objects(&self, from: &ObjectSource) -> Option<Vec<(u32, f32)>> {
        match from {
            ObjectSource::Pool(name) => self
                .pools
                .iter()
                .find(|p| &p.name == name)
                .map(Pool::choices),
            ObjectSource::Object(key) => self.library.by_key(key).map(|a| vec![(a.id.0, 1.0)]),
        }
    }

    fn layer(&self, name: &str, id: u32) -> Option<usize> {
        (id != 0)
            .then(|| self.paint.index_of(id))
            .flatten()
            .or_else(|| self.paint.layers().iter().position(|l| l.name == name))
    }
}

/// Plain words for a count: "1 plant", "about 1,240 plants".
fn about(n: i64, one: &str, many: &str) -> String {
    match n.unsigned_abs() {
        1 => format!("1 {one}"),
        n => format!("about {} {many}", crate::plants_ui::count(n)),
    }
}

fn card(name: &str, sentence: &str) -> String {
    format!("{name}\n{sentence}")
}

impl EditorApp {
    /// Work out what the rules want in `chunks` (all of them if `None`).
    fn plan_biomes(&mut self, chunks: Option<Vec<usize>>) -> Plan {
        self.foliage.ensure_covers(self.terrain.size());
        let fields = match self.biomes.fields.take() {
            Some(f) if f.fits(&self.terrain) => f,
            _ => Fields::build(&self.terrain, &self.water.doc),
        };
        let grid = ChunkGrid::for_heightmap(&self.terrain);
        let chunks = chunks.unwrap_or_else(|| (0..grid.count()).collect());
        let names = Names {
            pools: &self.scatter.pools,
            library: &self.scatter.library,
            paint: &self.paint,
        };
        let plan = tf_biome::plan(
            &self.biomes.doc,
            &tf_biome::Ground {
                heights: &self.terrain,
                fields: &fields,
                masks: &NoMasks,
            },
            &tf_biome::Scene {
                paint: &self.paint,
                plants: &self.foliage,
                objects: &self.scatter.placements,
                made: &self.biomes.made,
            },
            &names,
            &chunks,
        );
        self.biomes.fields = Some(fields);
        for note in &plan.missing {
            if !self.notices.contains(note) {
                self.notices.push(note.clone());
            }
        }
        plan
    }

    /// Show what the biomes would do, for Apply or Cancel. `whole`: every
    /// chunk; otherwise only the chunks waiting for an update.
    pub fn preview_biomes(&mut self, whole: bool) {
        if self.preview.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        let chunks = (!whole).then(|| self.biomes.doc.waiting.clone());
        let plan = self.plan_biomes(chunks);
        if plan.changes_nothing() {
            self.message = if plan.missing.is_empty() {
                "The biome rules change nothing here.".into()
            } else {
                "The biome rules change nothing here. Notices lists rules that were skipped.".into()
            };
            return;
        }
        let ghosts = tf_foliage::change_preview(&self.foliage, &plan.plants, &self.terrain);
        let points = (self.terrain.width() * self.terrain.depth()).max(1);
        let mut parts = Vec::new();
        if ghosts.change > 0 {
            parts.push(format!("adds {}", about(ghosts.change, "plant", "plants")));
        } else if ghosts.change < 0 {
            parts.push(format!(
                "takes away {}",
                about(ghosts.change, "plant", "plants")
            ));
        }
        if !plan.add.is_empty() {
            parts.push(format!(
                "places {}",
                about(plan.add.len() as i64, "object", "objects")
            ));
        }
        if !plan.remove.is_empty() {
            parts.push(format!(
                "takes away {}",
                about(plan.remove.len() as i64, "object", "objects")
            ));
        }
        if !plan.paint.is_empty() {
            let pct = (plan.paint.len() * 100).div_ceil(points);
            parts.push(format!("repaints {pct}% of the ground"));
        }
        let mut summary = parts.join(", ");
        if let Some(first) = summary.get(..1) {
            summary = first.to_uppercase() + &summary[1..];
        }
        summary.push_str(". You can undo this.");
        let n = self.biomes.doc.list.iter().filter(|b| b.on).count();
        let label = if whole {
            format!("Applied {n} biome{}", if n == 1 { "" } else { "s" })
        } else {
            "Updated the biomes on changed ground".to_string()
        };
        let paint = (!plan.paint.is_empty()).then(|| {
            let mut p = self.paint.clone();
            for (x, z, w) in &plan.paint {
                p.blend_point_toward(*x as usize, *z as usize, w, 1.0);
            }
            p
        });
        self.plant_preview = Some(ghosts);
        self.plant_preview_removes = false;
        self.plant_preview_dirty = true;
        self.set_preview(crate::terrain_tools::Preview {
            label,
            summary,
            heights: None,
            area: Some(plan.paint_area().unwrap_or((0, 0, 0, 0))),
            paint,
            from_ramp: false,
        });
        self.biomes.pending = Some(Pending { plan, whole });
    }

    /// Apply the biome preview as one undo step. Called by `apply_preview`.
    pub(crate) fn apply_biome_preview(&mut self) {
        let Some(pending) = self.biomes.pending.take() else {
            return;
        };
        let Some(p) = self.preview.take() else { return };
        let mut before = Snapshot::default();
        let old_doc = self.biomes.doc.clone();
        if pending.whole {
            self.biomes.doc.waiting.clear();
            // Once applied, the biomes follow changes to the ground.
            if !self.biomes.applied() {
                self.biomes.doc.keep_up_to_date = true;
            }
        } else {
            let done = &pending.plan.chunks;
            self.biomes.doc.waiting.retain(|c| !done.contains(c));
        }
        if self.biomes.doc != old_doc {
            before.biomes = Some(BiomeUndo {
                doc: Some(old_doc),
                made: Vec::new(),
            });
        }
        self.run_biome_plan(pending.plan, &mut before);
        self.biomes.committed = self.biomes.doc.clone();
        self.history.push(&p.label, before);
        self.drop_biome_ghosts();
        self.refresh_mesh_after_preview(Some(p.area), p.paint.is_some());
        self.message = format!("{}. Ctrl+Z undoes it.", p.label);
    }

    /// Forget the biome preview. Called by `cancel_preview`.
    pub(crate) fn drop_biome_preview(&mut self) {
        if self.biomes.pending.take().is_some() {
            self.drop_biome_ghosts();
        }
    }

    fn drop_biome_ghosts(&mut self) {
        if self.plant_preview.take().is_some() {
            self.plant_preview_dirty = true;
        }
        self.scatter.preview = crate::scatter::Preview::None;
    }

    /// Show the biome preview's objects as ghosts (the scatter tools clear
    /// them each frame).
    pub(crate) fn biomes_input(&mut self) {
        if self.tool == crate::app::Tool::Biomes
            && let Some(p) = &self.biomes.pending
        {
            self.scatter.preview = crate::scatter::Preview::Place(p.plan.add.clone());
        }
    }

    /// Write a plan into the scene and keep what it replaced in `before`.
    fn run_biome_plan(&mut self, plan: Plan, before: &mut Snapshot) {
        let mut made_undo = Vec::new();
        if let Some(u) = self
            .biomes
            .made
            .fit_to(self.terrain.width(), self.terrain.depth())
        {
            made_undo.push(u);
        }
        let paint_area = plan.paint_area();
        if !plan.paint.is_empty() {
            if before.heights.is_some() || before.paint.is_some() {
                if before.paint.is_none() {
                    before.paint = Some(self.paint.clone());
                }
            } else {
                let grid = ChunkGrid::for_heightmap(&self.terrain);
                let patch = before
                    .terrain
                    .get_or_insert_with(|| TerrainPatch::new(&self.terrain, &self.paint));
                let mut chunks: Vec<usize> = plan
                    .paint
                    .iter()
                    .map(|&(x, z, _)| {
                        let n = tf_terrain::CHUNK_CELLS;
                        let cx = (x as usize / n).min(grid.cols() - 1);
                        let cz = (z as usize / n).min(grid.rows() - 1);
                        grid.index(cx, cz)
                    })
                    .collect();
                chunks.sort_unstable();
                chunks.dedup();
                for c in chunks {
                    patch.capture_paint(&self.paint, grid.owned(c));
                }
            }
        }
        if (!plan.add.is_empty() || !plan.remove.is_empty()) && before.objects.is_none() {
            before.objects = Some(self.scatter.placements.clone());
        }
        let applied = plan.apply(
            &mut self.paint,
            &mut self.foliage,
            &mut self.scatter.placements,
            &mut self.biomes.made,
        );
        made_undo.push(applied.made);
        if let Some((lo, hi)) = applied.plants.bounds() {
            self.foliage_cache
                .mark_rect(lo, hi + tf_core::glam::Vec2::ONE);
        }
        merge_plants(&mut before.plants, applied.plants);
        before
            .biomes
            .get_or_insert_with(BiomeUndo::default)
            .made
            .extend(made_undo);
        if let Some(a) = paint_area {
            self.terrain_view.mark_area(a, true);
        }
        self.scatter.objects_dirty = true;
    }

    /// After the ground or water changed (`before` holds what it was), run
    /// the biomes again on the chunks that changed, inside the same undo
    /// step. With "Keep biomes up to date" off, note the chunks as waiting.
    pub(crate) fn biomes_follow(&mut self, before: &mut Snapshot) {
        let ground = before.heights.is_some()
            || before
                .terrain
                .as_ref()
                .is_some_and(TerrainPatch::holds_heights);
        if !self.biomes.applied() || !(ground || before.water.is_some()) {
            return;
        }
        let grid = ChunkGrid::for_heightmap(&self.terrain);
        let mut chunks: Vec<usize> = Vec::new();
        if before.heights.is_some() {
            chunks.extend(0..grid.count());
        } else if let Some(p) = before.terrain.as_ref().filter(|p| p.holds_heights()) {
            // A height change tilts the points beside it too.
            for c in p.chunks() {
                chunks.extend(grid.chunks_touching(grid.owned(c)));
            }
        }
        let fresh = Fields::build(&self.terrain, &self.water.doc);
        match &self.biomes.fields {
            Some(old) => chunks.extend(old.changed_chunks(&fresh)),
            // Nothing to compare with: water changes reach everywhere.
            None if before.water.is_some() => chunks.extend(0..grid.count()),
            None => {}
        }
        self.biomes.fields = Some(fresh);
        chunks.sort_unstable();
        chunks.dedup();
        if chunks.is_empty() {
            return;
        }
        if !self.biomes.doc.keep_up_to_date {
            let old = self.biomes.doc.clone();
            self.biomes.doc.add_waiting(chunks);
            if self.biomes.doc != old {
                before.biomes.get_or_insert_with(BiomeUndo::default).doc = Some(old);
                self.biomes.committed = self.biomes.doc.clone();
            }
            return;
        }
        let plan = self.plan_biomes(Some(chunks));
        if !plan.changes_nothing() {
            self.run_biome_plan(plan, before);
        }
    }

    /// The line in the tool options strip.
    pub(crate) fn biomes_strip_text(&self) -> String {
        let b = &self.biomes;
        if b.pending.is_some() {
            "Blue shows what the biomes add. Enter applies, Esc cancels.".into()
        } else if b.doc.list.is_empty() {
            "Add a biome in the Inspector, then preview it.".into()
        } else if !b.doc.waiting.is_empty() {
            format!(
                "{} chunks changed since the biomes last ran. Update them in the Inspector.",
                b.doc.waiting.len()
            )
        } else if b.applied() && b.doc.keep_up_to_date {
            "Biomes follow your changes to the ground.".into()
        } else {
            "Preview the biomes in the Inspector to see what they place.".into()
        }
    }

    /// Turn an edit made in the Inspector into one undo step once the mouse
    /// is let go.
    fn commit_biome_edit(&mut self, ctx: &egui::Context, label: &str) {
        if ctx.input(|i| i.pointer.any_down()) || self.biomes.doc == self.biomes.committed {
            return;
        }
        let before = std::mem::replace(&mut self.biomes.committed, self.biomes.doc.clone());
        self.history.push(
            label,
            Snapshot {
                biomes: Some(BiomeUndo {
                    doc: Some(before),
                    made: Vec::new(),
                }),
                ..Default::default()
            },
        );
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// The Inspector for the Biomes tool.
    pub fn biomes_panel(&mut self, ui: &mut egui::Ui) {
        let mut edit_label: Option<String> = None;
        ui_kit::heading(ui, Kind::Start, "Biomes");
        if let Some(p) = &self.preview
            && self.biomes.pending.is_some()
        {
            ui.label(&p.summary);
            ui.horizontal(|ui| {
                if ui
                    .button("Apply")
                    .note("Makes the change. Key: Enter. You can undo it with Ctrl+Z.")
                    .clicked()
                {
                    self.apply_preview();
                }
                if ui
                    .button("Cancel")
                    .note("Drops the preview. Nothing changes. Key: Esc.")
                    .clicked()
                {
                    self.cancel_preview();
                }
            });
            return;
        }
        let none = self.biomes.doc.list.is_empty();
        if none {
            ui.label("No biomes yet. Add a ready-made one below, then preview it.");
        } else {
            let on = self.biomes.doc.list.iter().filter(|b| b.on).count();
            ui.label(format!(
                "{on} of {} biomes on. Higher in the list wins where two fit.",
                self.biomes.doc.list.len()
            ));
            if ui
                .add_enabled(on > 0, egui::Button::new("Preview the biomes")).disabled_note("Turn on at least one biome in the list first.")
                .note(card(
                    "Preview the biomes",
                    "Shows in blue what the biomes would place and paint on the whole terrain. Nothing changes until Apply.",
                ))
                .clicked()
            {
                self.preview_biomes(true);
            }
            let waiting = self.biomes.doc.waiting.len();
            if waiting > 0
                && ui
                    .button(format!("Update {waiting} changed chunks"))
                    .note(card(
                        "Update changed chunks",
                        "Runs the biomes again only where the ground changed since they last ran, with a preview first.",
                    ))
                    .clicked()
            {
                self.preview_biomes(false);
            }
            let mut keep = self.biomes.doc.keep_up_to_date;
            if ui
                .checkbox(&mut keep, "Keep biomes up to date")
                .note(card(
                    "Keep biomes up to date",
                    "When on, sculpting or changing water runs the biomes again where the ground changed, in the same undo step. Things you placed or painted by hand stay.",
                ))
                .changed()
            {
                self.biomes.doc.keep_up_to_date = keep;
                edit_label = Some(if keep {
                    "Biomes now follow the ground".into()
                } else {
                    "Biomes no longer follow the ground".into()
                });
            }
        }
        ui.add_space(6.0);

        let sections = Sections::new("biomes").first_open(if none { "start" } else { "list" });
        let summary = format!("{} ready-made", PRESETS.len());
        if let Some(Some(l)) = sections.show(
            ui,
            "start",
            Kind::Start,
            "Ready-made biomes",
            summary,
            |ui| self.biome_presets_ui(ui),
        ) {
            edit_label = Some(l);
        }
        let summary = match self.biomes.doc.list.len() {
            0 => "None yet".to_string(),
            1 => "1 biome".to_string(),
            n => format!("{n} biomes"),
        };
        if let Some(Some(l)) = sections.show(
            ui,
            "list",
            Kind::Parts,
            "Biomes in this scene",
            summary,
            |ui| self.biome_list_ui(ui),
        ) {
            edit_label = Some(l);
        }
        let b = self.biomes.picked;
        if let Some(biome) = self.biomes.doc.list.get(b) {
            let name = biome.name.clone();
            let summary = biome.grows.summary();
            let title = format!("Where {name} grows");
            if let Some(true) = sections.show(ui, "where", Kind::Shape, &title, summary, |ui| {
                ui.label(RichText::new("Leave every box empty to grow everywhere.").small());
                conditions_ui(ui, &mut self.biomes.doc.list[b].grows, "grows")
            }) {
                edit_label = Some(format!("Changed where {name} grows"));
            }
            let rules = self.biomes.doc.list[b].rules.len();
            let summary = match rules {
                0 => "Nothing yet".to_string(),
                1 => "1 rule".to_string(),
                n => format!("{n} rules"),
            };
            let title = format!("What {name} places");
            if let Some(Some(l)) = sections.show(ui, "rules", Kind::Amount, &title, summary, |ui| {
                self.biome_rules_ui(ui, b)
            }) {
                edit_label = Some(l);
            }
        }
        let summary = if self.biomes.applied() {
            "Applied; hand edits stay yours".to_string()
        } else {
            "Not applied yet".to_string()
        };
        sections.show(ui, "more", Kind::More, "How biomes work", summary, |ui| {
            ui.label("Wetness is how much rain water runs to a spot, worked out from the shape of the ground: valleys and stream lines are wet, ridges are dry.");
            ui.label("Distance from water is measured to the nearest lake or river.");
            ui.label("Biomes write into the plants, objects and paint you already have. Anything you paint, move, resize or delete by hand afterwards stays as you left it.");
        });
        let label = edit_label.unwrap_or_else(|| "Changed the biomes".into());
        self.commit_biome_edit(ui.ctx(), &label);
    }

    fn biome_presets_ui(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let mut label = None;
        for p in &PRESETS {
            if ui
                .button(format!("Add {}", p.name))
                .note(card(p.name, p.help))
                .clicked()
            {
                let i = self.biomes.doc.add((p.make)());
                self.biomes.picked = i;
                label = Some(format!("Added the {} biome", p.name));
            }
        }
        let saved = self.biomes.saved_presets();
        if !saved.is_empty() {
            ui.separator();
            ui.label("Your presets");
            for (name, path) in saved {
                if ui
                    .button(format!("Add {name}"))
                    .note(card(&name, "A biome you saved as a preset."))
                    .clicked()
                {
                    match std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|t| tf_biome::from_preset_json(&t))
                    {
                        Ok(b) => {
                            let i = self.biomes.doc.add(b);
                            self.biomes.picked = i;
                            label = Some(format!("Added the {name} biome"));
                        }
                        Err(e) => self.notices.push(format!("{name}: {e}")),
                    }
                }
            }
        }
        if let Some(b) = self.biomes.doc.list.get(self.biomes.picked) {
            ui.separator();
            if self.biomes.preset_name.is_empty() {
                self.biomes.preset_name = b.name.clone();
            }
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.biomes.preset_name)
                    .note(card("Preset name", "The name the preset is saved under."));
                if ui
                    .button("Save as preset")
                    .note(card(
                        "Save as preset",
                        "Saves the picked biome to the biomes folder, so every scene can add it.",
                    ))
                    .clicked()
                {
                    let mut b = b.clone();
                    b.name = self.biomes.preset_name.trim().to_string();
                    // Layer ids belong to this scene; other scenes find
                    // the layer by name.
                    for r in &mut b.rules {
                        if let What::Paint { layer_id, .. } = &mut r.what {
                            *layer_id = 0;
                        }
                    }
                    let file = self
                        .biomes
                        .presets_dir
                        .join(tf_biome::preset_file_name(&b.name));
                    let result = std::fs::create_dir_all(&self.biomes.presets_dir)
                        .and_then(|_| std::fs::write(&file, tf_biome::to_preset_json(&b)));
                    self.message = match result {
                        Ok(()) => format!("Saved the {} biome as a preset.", b.name),
                        Err(e) => format!("Could not save the preset: {e}."),
                    };
                }
            });
        }
        label
    }

    fn biome_list_ui(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let mut label = None;
        let n = self.biomes.doc.list.len();
        let mut action: Option<(usize, i32)> = None;
        for i in 0..n {
            ui.horizontal(|ui| {
                let picked = self.biomes.picked == i;
                let b = &mut self.biomes.doc.list[i];
                let [r, g, bl] = b.color;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 2.0, egui::Color32::from_rgb(r, g, bl));
                if ui
                    .checkbox(&mut b.on, "")
                    .note(card("On", "Off leaves this biome out when the biomes run."))
                    .changed()
                {
                    label = Some(format!(
                        "Turned {} {}",
                        b.name,
                        if b.on { "on" } else { "off" }
                    ));
                }
                if ui
                    .selectable_label(picked, &b.name)
                    .note(card(&b.name, "Click to change this biome below."))
                    .clicked()
                {
                    self.biomes.picked = i;
                }
                if ui
                    .add_enabled(i > 0, egui::Button::new("Up")).disabled_note("This biome is already at the top.")
                    .note(card("Up", "Moves the biome up. Higher biomes win where two fit."))
                    .clicked()
                {
                    action = Some((i, -1));
                }
                if ui
                    .add_enabled(i + 1 < n, egui::Button::new("Down")).disabled_note("This biome is already at the bottom.")
                    .note(card("Down", "Moves the biome down the list."))
                    .clicked()
                {
                    action = Some((i, 1));
                }
                if ui
                    .button("Remove")
                    .note(card(
                        "Remove",
                        "Takes the biome off the list. What it already placed stays until the biomes run again. You can undo this.",
                    ))
                    .clicked()
                {
                    action = Some((i, 0));
                }
            });
        }
        if let Some((i, d)) = action {
            let list = &mut self.biomes.doc.list;
            let name = list[i].name.clone();
            if d == 0 {
                list.remove(i);
                label = Some(format!("Removed the {name} biome"));
            } else {
                let j = (i as i32 + d) as usize;
                list.swap(i, j);
                self.biomes.picked = j;
                label = Some(format!("Moved the {name} biome"));
            }
            self.biomes.picked = self.biomes.picked.min(list.len().saturating_sub(1));
        }
        if let Some(b) = self.biomes.doc.list.get_mut(self.biomes.picked) {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut b.name)
                    .note(card("Name", "The biome's name in lists and the History."));
            });
            let mut c = b.color;
            ui.horizontal(|ui| {
                ui.label("Colour");
                if ui
                    .color_edit_button_srgb(&mut c)
                    .note(card("Colour", "Marks the biome in this list."))
                    .changed()
                {
                    b.color = c;
                }
            });
        }
        if ui
            .button("Add an empty biome")
            .note(card(
                "Add an empty biome",
                "A biome with no rules, to fill in yourself.",
            ))
            .clicked()
        {
            let i = self.biomes.doc.add(Biome {
                id: 0,
                name: format!("Biome {}", self.biomes.doc.list.len() + 1),
                color: [140, 140, 200],
                on: true,
                grows: Conditions::default(),
                rules: Vec::new(),
            });
            self.biomes.picked = i;
            label = Some("Added a biome".into());
        }
        label
    }

    fn biome_rules_ui(&mut self, ui: &mut egui::Ui, b: usize) -> Option<String> {
        let mut label = None;
        let layers: Vec<(u32, String)> = self
            .paint
            .layers()
            .iter()
            .map(|l| (l.id, l.name.clone()))
            .collect();
        let pools: Vec<String> = self.scatter.pools.iter().map(|p| p.name.clone()).collect();
        let objects: Vec<(String, String)> = self
            .scatter
            .library
            .iter()
            .map(|a| (a.key.clone(), a.name.clone()))
            .collect();
        let mut remove = None;
        let biome = &mut self.biomes.doc.list[b];
        for (k, rule) in biome.rules.iter_mut().enumerate() {
            ui.push_id(rule.id, |ui| {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut rule.on, "")
                        .note(card("On", "Off leaves this rule out."));
                    ui.label(RichText::new(rule.what.kind_label()).strong());
                    if ui
                        .button("Remove")
                        .note(card("Remove", "Takes the rule off. You can undo this."))
                        .clicked()
                    {
                        remove = Some(k);
                    }
                });
                what_ui(ui, &mut rule.what, &layers, &pools, &objects);
                let summary = rule.only.summary();
                egui::CollapsingHeader::new(format!("Only where: {summary}"))
                    .id_salt("only")
                    .show(ui, |ui| {
                        conditions_ui(ui, &mut rule.only, "only");
                    });
            });
        }
        if let Some(k) = remove {
            let what = biome.rules.remove(k).what.kind_label().to_lowercase();
            label = Some(format!("Removed a {what} rule"));
        }
        ui.separator();
        ui.horizontal(|ui| {
            let (first_id, first_name) = layers.first().cloned().unwrap_or((0, "Grass".into()));
            let mut paint = What::paint(&first_name, 100.0);
            if let What::Paint { layer_id, .. } = &mut paint {
                *layer_id = first_id;
            }
            let adds = [
                ("Add plants", What::plants("short_grass", 60.0)),
                (
                    "Add objects",
                    What::objects(ObjectSource::Object("builtin:boulder".into()), 1.0, 4.0),
                ),
                ("Add paint", paint),
            ];
            for (name, what) in adds {
                if ui
                    .button(name)
                    .note(card(name, "Adds a rule to this biome."))
                    .clicked()
                {
                    self.biomes.doc.add_rule(b, what);
                    label = Some(format!("{name} rule"));
                }
            }
        });
        label
    }
}

/// Undo values for plant cells: keep the oldest value of each cell.
fn merge_plants(into: &mut Option<FoliageDiff>, more: FoliageDiff) {
    if more.cells.is_empty() {
        return;
    }
    match into {
        None => *into = Some(more),
        Some(d) => {
            let seen: std::collections::HashSet<(u8, u32, u32)> =
                d.cells.iter().map(|c| (c.kind, c.x, c.z)).collect();
            d.cells.extend(
                more.cells
                    .into_iter()
                    .filter(|c| !seen.contains(&(c.kind, c.x, c.z))),
            );
        }
    }
}

/// What a rule places. Returns true when something changed.
fn what_ui(
    ui: &mut egui::Ui,
    what: &mut What,
    layers: &[(u32, String)],
    pools: &[String],
    objects: &[(String, String)],
) {
    match what {
        What::Plants { plant, coverage } => {
            let shown = PlantKind::ALL
                .iter()
                .find(|k| k.id() == plant)
                .map_or(plant.clone(), |k| k.label().to_string());
            egui::ComboBox::from_id_salt("plant")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for k in PlantKind::ALL {
                        ui.selectable_value(plant, k.id().to_string(), k.label());
                    }
                })
                .response
                .note(card("Plant", "Which plant this rule grows."));
            ui.label("Coverage (%)");
            ui.add(
                egui::Slider::new(coverage, 0.0..=100.0)
                    .suffix(" %")
                    .fixed_decimals(0),
            )
            .note(card(
                "Coverage",
                "How thickly the plant grows where the rule fully applies. 100 % is full.",
            ));
        }
        What::Objects {
            from,
            density,
            spacing,
            size_min,
            size_max,
            sink,
            follow_slope,
        } => {
            let shown = match from {
                ObjectSource::Pool(n) => format!("Pool: {n}"),
                ObjectSource::Object(k) => objects
                    .iter()
                    .find(|(key, _)| key == k)
                    .map_or(k.clone(), |(_, name)| name.clone()),
            };
            egui::ComboBox::from_id_salt("objects")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for p in pools {
                        ui.selectable_value(
                            from,
                            ObjectSource::Pool(p.clone()),
                            format!("Pool: {p}"),
                        );
                    }
                    for (key, name) in objects {
                        ui.selectable_value(from, ObjectSource::Object(key.clone()), name);
                    }
                })
                .response
                .note(card(
                    "Objects",
                    "A pool (a saved mix of objects with a chance each) or one Library object.",
                ));
            ui.label("Density (per 100 m²)");
            ui.add(egui::Slider::new(density, 0.05..=25.0).logarithmic(true).suffix(" per 100 m²"))
                .note(card(
                    "Density",
                    "How many objects stand on 100 square metres where the rule fully applies. The spacing can hold it lower.",
                ));
            ui.label("Spacing (m)");
            ui.add(
                egui::Slider::new(spacing, 0.5..=50.0)
                    .logarithmic(true)
                    .suffix(" m"),
            )
            .note(card(
                "Spacing",
                "Each object gets its own square this wide, so objects never crowd together.",
            ));
            ui.horizontal(|ui| {
                ui.label("Size from");
                ui.add(
                    egui::DragValue::new(size_min)
                        .range(0.05..=10.0)
                        .speed(0.01)
                        .suffix(" x"),
                )
                .note(card(
                    "Size from",
                    "Smallest size, as a multiple of the object's own size.",
                ));
                ui.label("to");
                ui.add(
                    egui::DragValue::new(size_max)
                        .range(0.05..=10.0)
                        .speed(0.01)
                        .suffix(" x"),
                )
                .note(card(
                    "Size to",
                    "Biggest size, as a multiple of the object's own size.",
                ));
            });
            ui.horizontal(|ui| {
                ui.label("Sink (m)");
                ui.add(
                    egui::DragValue::new(sink)
                        .range(0.0..=5.0)
                        .speed(0.01)
                        .suffix(" m"),
                )
                .note(card(
                    "Sink",
                    "How far below the surface the object's base sits.",
                ));
            });
            ui.label("Lean with the slope (%)");
            let mut pct = *follow_slope * 100.0;
            if ui
                .add(
                    egui::Slider::new(&mut pct, 0.0..=100.0)
                        .suffix(" %")
                        .fixed_decimals(0),
                )
                .note(card(
                    "Lean with the slope",
                    "0 % stands straight up; 100 % stands square to the ground.",
                ))
                .changed()
            {
                *follow_slope = pct / 100.0;
            }
        }
        What::Paint {
            layer,
            layer_id,
            strength,
        } => {
            // Show the layer's name today: it may have been renamed.
            if let Some((_, name)) = layers.iter().find(|(id, _)| *id == *layer_id && *id != 0) {
                layer.clone_from(name);
            }
            egui::ComboBox::from_id_salt("layer")
                .selected_text(layer.clone())
                .show_ui(ui, |ui| {
                    for (id, name) in layers {
                        if ui.selectable_label(*layer_id == *id, name).clicked() {
                            *layer_id = *id;
                            layer.clone_from(name);
                        }
                    }
                })
                .response
                .note(card("Paint layer", "Which ground layer this rule paints."));
            ui.label("Strength (%)");
            ui.add(
                egui::Slider::new(strength, 0.0..=100.0)
                    .suffix(" %")
                    .fixed_decimals(0),
            )
            .note(card(
                "Strength",
                "How much of the layer covers the ground where the rule fully applies.",
            ));
        }
    }
}

/// One optional condition row: a check box, then from and to.
fn range_row(
    ui: &mut egui::Ui,
    range: &mut Option<Range>,
    name: &str,
    help: &str,
    unit: &str,
    default: (f32, f32),
    limits: (f32, f32),
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let mut on = range.is_some();
        if ui.checkbox(&mut on, name).note(card(name, help)).changed() {
            *range = on.then(|| Range::new(default.0, default.1));
            changed = true;
        }
        if let Some(r) = range {
            let speed = ((limits.1 - limits.0) / 400.0).max(0.01);
            changed |= ui
                .add(
                    egui::DragValue::new(&mut r.from)
                        .range(limits.0..=limits.1)
                        .speed(speed)
                        .suffix(unit),
                )
                .note(card(&format!("{name}: from"), help))
                .changed();
            ui.label("to");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut r.to)
                        .range(limits.0..=limits.1)
                        .speed(speed)
                        .suffix(unit),
                )
                .note(card(&format!("{name}: to"), help))
                .changed();
        }
    });
    changed
}

/// The conditions editor. Returns true when something changed. The mask
/// condition stays hidden until masks exist (the terrain graph).
fn conditions_ui(ui: &mut egui::Ui, c: &mut Conditions, salt: &str) -> bool {
    ui.push_id(salt, |ui| {
        let mut changed = false;
        changed |= range_row(
            ui,
            &mut c.height,
            "Height",
            "Only at ground heights between these, in metres.",
            " m",
            (0.0, 50.0),
            (-10_000.0, 10_000.0),
        );
        changed |= range_row(
            ui,
            &mut c.slope,
            "Slope",
            "Only where the ground is this steep: 0° is flat, 90° is a wall.",
            "°",
            (0.0, 20.0),
            (0.0, 90.0),
        );
        changed |= range_row(
            ui,
            &mut c.wetness,
            "Wetness",
            "Only where this much rain water runs to the spot: 0 % on ridges, 100 % in stream lines and valley floors.",
            " %",
            (40.0, 100.0),
            (0.0, 100.0),
        );
        changed |= range_row(
            ui,
            &mut c.water,
            "Distance from water",
            "Only this far from the nearest lake or river, in metres.",
            " m",
            (0.0, 10.0),
            (0.0, tf_biome::MAX_WATER_DISTANCE),
        );
        if let Some(m) = &c.mask {
            ui.label(format!(
                "Mask {} (masks come with the terrain graph; until then this places nothing).",
                m.name
            ));
        }
        changed
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Tool;
    use crate::terrain_view::tests::editor;

    /// An editor with hills, the meadow and rocks biomes, nothing applied.
    fn with_biomes(name: &str) -> EditorApp {
        let mut app = editor(name);
        app.tool = Tool::Biomes;
        for p in PRESETS
            .iter()
            .filter(|p| matches!(p.name, "Dry rocks" | "Meadow valley"))
        {
            app.biomes.doc.add((p.make)());
        }
        app.biomes.committed = app.biomes.doc.clone();
        app
    }

    fn sculpt_hill(app: &mut EditorApp) {
        let c = app.terrain.size() * 0.5;
        app.tool = Tool::Sculpt;
        app.brush.mode = tf_terrain::BrushMode::Raise;
        app.brush.radius = 6.0;
        app.brush.strength = 1.0;
        for _ in 0..30 {
            app.stroke_frame(c, 0.0, false, 0.1);
        }
        app.finish_stroke();
        app.tool = Tool::Biomes;
    }

    #[test]
    fn preview_then_apply_is_one_undo_step() {
        let mut app = with_biomes("biome_apply");
        // The plant map grows to fit the terrain once and stays that size.
        app.foliage.ensure_covers(app.terrain.size());
        let (paint, plants, objects) = (
            app.paint.clone(),
            app.foliage.clone(),
            app.scatter.placements.clone(),
        );
        app.preview_biomes(true);
        assert!(app.biomes.pending.is_some(), "{}", app.message);
        assert!(app.preview.is_some());
        // Nothing changed yet.
        assert_eq!(app.paint, paint);
        assert_eq!(app.foliage, plants);
        app.apply_preview();
        assert!(app.biomes.pending.is_none());
        assert_ne!(app.paint, paint);
        assert_ne!(app.foliage, plants);
        assert!(app.biomes.applied());
        assert!(app.biomes.doc.keep_up_to_date);
        assert!(
            app.history
                .recent()
                .next()
                .unwrap()
                .starts_with("Applied 2 biomes")
        );
        app.undo();
        assert_eq!(app.paint, paint);
        assert_eq!(app.foliage, plants);
        // Ids only go up across undo, so compare the objects themselves.
        assert_eq!(app.scatter.placements.as_slice(), objects.as_slice());
        assert!(!app.biomes.applied());
        app.redo();
        assert!(app.biomes.applied());
    }

    #[test]
    fn cancel_changes_nothing() {
        let mut app = with_biomes("biome_cancel");
        let paint = app.paint.clone();
        app.preview_biomes(true);
        app.cancel_preview();
        assert!(app.biomes.pending.is_none());
        assert_eq!(app.paint, paint);
        assert!(!app.biomes.applied());
    }

    #[test]
    fn sculpting_reruns_the_biomes_in_the_same_undo_step() {
        let mut app = with_biomes("biome_follow");
        app.preview_biomes(true);
        app.apply_preview();
        let steps = app.history.recent().count();
        let paint = app.paint.clone();
        let heights = app.terrain.clone();
        sculpt_hill(&mut app);
        assert_eq!(app.history.recent().count(), steps + 1);
        assert_ne!(app.terrain, heights);
        // Only the chunks near the hill can change.
        let grid = ChunkGrid::for_heightmap(&app.terrain);
        let far = grid.owned(0);
        assert_eq!(
            app.paint.point_weights(far.0, far.1),
            paint.point_weights(far.0, far.1)
        );
        app.undo();
        assert_eq!(app.terrain, heights);
        assert_eq!(app.paint, paint);
    }

    #[test]
    fn with_keep_up_to_date_off_changed_chunks_wait() {
        let mut app = with_biomes("biome_wait");
        app.preview_biomes(true);
        app.apply_preview();
        app.biomes.doc.keep_up_to_date = false;
        app.biomes.committed = app.biomes.doc.clone();
        sculpt_hill(&mut app);
        assert!(!app.biomes.doc.waiting.is_empty());
        assert!(app.biomes_strip_text().contains("chunks changed"));
        app.preview_biomes(false);
        app.apply_preview();
        assert!(app.biomes.doc.waiting.is_empty());
        // Undo brings the waiting list back.
        app.undo();
        assert!(!app.biomes.doc.waiting.is_empty());
    }

    #[test]
    fn biome_edits_are_undo_steps() {
        let mut app = with_biomes("biome_edit");
        let before = app.biomes.doc.clone();
        app.biomes.doc.list[0].on = false;
        let ctx = egui::Context::default();
        app.commit_biome_edit(&ctx, "Turned Dry rocks off");
        app.undo();
        assert_eq!(app.biomes.doc, before);
    }

    #[test]
    fn undo_records_merge_plants_keeping_the_oldest_value() {
        let cell = |v| tf_foliage::CellValue {
            kind: 0,
            x: 1,
            z: 1,
            value: v,
        };
        let mut a = Some(FoliageDiff {
            cells: vec![cell(1)],
        });
        merge_plants(
            &mut a,
            FoliageDiff {
                cells: vec![cell(9)],
            },
        );
        assert_eq!(a.unwrap().cells, vec![cell(1)]);
    }
}
