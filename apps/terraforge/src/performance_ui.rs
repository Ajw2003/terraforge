//! Performance: the light in the bottom bar, the Performance tab at the foot
//! of the left column, and the profiler. Design:
//! docs/design/2026-12-19-performance-budgets-design.md; user guide:
//! docs/PERFORMANCE.md.
//!
//! Budgets use counts worked out the game's way in `tf_budget`; the profiler
//! uses times from this computer. The two never mix.

use crate::app::EditorApp;
use crate::help::Note;
use crate::history::Snapshot;
use crate::ui_kit::{self, Kind};
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, vec2};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tf_budget::{
    Budgets, Camera, Copy, Counts, Extra, FrameTimes, Ground, Light, Measure, ModelKind, Part,
    Picture, PlantKindInfo, Profiler, Scene, Stopwatch, Summary, Target, UploadPart,
};
use tf_core::glam::Vec3;

/// How often the counts are worked out, at most.
const COUNT_EVERY: f64 = 0.25;

/// Performance budgets and profiling. `budgets` is saved with the scene.
pub struct PerformanceState {
    pub budgets: Budgets,
    /// The budgets as the last undo step left them.
    committed: Budgets,
    pub profiler: Profiler,
    pub counts: Option<Counts>,
    /// The model kinds the last count used, for advice.
    models: Vec<ModelKind>,
    counted_at: Option<f64>,
    /// Bounds and triangles of each plant kind, worked out once.
    plant_kinds: Vec<PlantKindInfo>,
    /// Bounds of each Library model by (id, revision).
    model_shapes: HashMap<u32, (u32, Vec3, f32, u64)>,
    clock: Instant,
    /// This frame's times, being filled in.
    frame: FrameTimes,
    stopwatch: Option<Stopwatch>,
    /// Last frame's times, waiting for eframe's whole-frame time, which
    /// arrives one frame late.
    waiting: Option<FrameTimes>,
    /// Redraw every frame while the Performance tab is open.
    pub keep_drawing: bool,
    /// What the profiler shows, refreshed less often with Reduce motion on.
    shown: Option<(f64, Option<(Summary, bool)>)>,
    graph: Option<(f64, Vec<(f64, f32)>)>,
    /// Whether the graphics card can time itself (None until the first frame).
    pub gpu_timing: Option<bool>,
    /// The id of the target name box, so typing a name is one undo step.
    name_box: Option<egui::Id>,
}

impl Default for PerformanceState {
    fn default() -> Self {
        Self {
            budgets: Budgets::default(),
            committed: Budgets::default(),
            profiler: Profiler::default(),
            counts: None,
            models: Vec::new(),
            counted_at: None,
            plant_kinds: Vec::new(),
            model_shapes: HashMap::new(),
            clock: Instant::now(),
            frame: FrameTimes::default(),
            stopwatch: None,
            waiting: None,
            keep_drawing: false,
            shown: None,
            graph: None,
            gpu_timing: None,
            name_box: None,
        }
    }
}

impl PerformanceState {
    /// Seconds since TerraForge started.
    pub fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64()
    }

    /// After undo, redo or opening a scene: the budgets as they are now are
    /// the committed ones.
    pub fn after_undo(&mut self) {
        self.budgets.tidy();
        self.committed = self.budgets.clone();
    }

    /// Start timing a frame of the 3D view.
    pub fn start_frame(&mut self) {
        self.frame = FrameTimes::default();
        self.stopwatch = Some(Stopwatch::start());
    }

    /// The time since the last reading goes to `part`.
    pub fn lap(&mut self, part: Part) {
        if let Some(sw) = &mut self.stopwatch {
            self.frame.parts[part.index()] += sw.lap();
        }
    }

    /// The time since the last reading goes to sending `what` to the graphics card.
    pub fn lap_upload(&mut self, what: UploadPart) {
        if let Some(sw) = &mut self.stopwatch {
            let ms = sw.lap();
            self.frame.upload[what.index()] += ms;
            self.frame.parts[Part::Upload.index()] += ms;
        }
    }

    /// End the frame. Last frame's times are recorded now, with eframe's
    /// whole-frame time for it; this frame's wait for the next.
    pub fn end_frame(
        &mut self,
        cpu_seconds: Option<f32>,
        gpu_ms: Option<f32>,
        playing: bool,
        drew: Option<(u64, u64)>,
    ) {
        if self.stopwatch.take().is_none() {
            return;
        }
        if let Some(mut last) = self.waiting.take() {
            last.cpu_ms = cpu_seconds.map(|s| s * 1000.0);
            self.profiler.record(last);
        }
        let mut f = std::mem::take(&mut self.frame);
        f.at = self.now();
        f.gpu_ms = gpu_ms;
        f.playing = playing;
        f.drew = drew;
        self.waiting = Some(f);
    }

    /// The light for one count of the picked target.
    fn light(&self, m: Measure) -> Option<Light> {
        let counts = self.counts.as_ref()?;
        Some(Light::of(counts.get(m), self.budgets.picked().limit(m)))
    }

    /// The worst light and how many lights have it.
    fn worst(&self) -> Option<(Light, usize)> {
        let lights: Vec<Light> = Measure::ALL
            .into_iter()
            .filter_map(|m| self.light(m))
            .collect();
        let worst = *lights.iter().max()?;
        Some((worst, lights.iter().filter(|l| **l == worst).count()))
    }
}

/// The theme's warning colour (docs/UI-RULES.md), darker on light themes.
fn warning(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(0xE0, 0xB9, 0x6A)
    } else {
        Color32::from_rgb(0x8A, 0x60, 0x10)
    }
}

/// The theme's error colour (docs/UI-RULES.md), darker on light themes.
fn error(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(0xE0, 0x7A, 0x7A)
    } else {
        Color32::from_rgb(0xA8, 0x30, 0x30)
    }
}

/// The colour of a light, from the theme; the word goes with it everywhere.
fn light_colour(ui: &egui::Ui, light: Light) -> Color32 {
    match light {
        Light::Fine => Kind::Amount.colour(ui.visuals().dark_mode),
        Light::Close => warning(ui),
        Light::Over => error(ui),
    }
}

/// The colour of a part of the frame, from the theme.
fn part_colour(ui: &egui::Ui, part: Part) -> Color32 {
    let dark = ui.visuals().dark_mode;
    match part {
        Part::Tools => ui.visuals().selection.bg_fill,
        Part::Upload => warning(ui),
        Part::Draw => Kind::Play.colour(dark),
        Part::Saving => Kind::Motion.colour(dark),
        Part::Overlays => Kind::Look.colour(dark),
        Part::Panels => ui.visuals().weak_text_color(),
    }
}

/// A filled dot of `colour`, the size of a line of text.
fn dot(ui: &mut egui::Ui, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, colour);
}

/// Ask for the graphics card's timestamps when it has them, so the
/// profiler can show the card's own time. Cards without them work as before.
pub fn wgpu_options() -> egui_wgpu::WgpuConfiguration {
    let mut config = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(new) = &mut config.wgpu_setup {
        let make = new.device_descriptor.clone();
        new.device_descriptor = Arc::new(move |adapter| {
            let mut d = make(adapter);
            d.required_features |= adapter.features() & tf_render::wgpu::Features::TIMESTAMP_QUERY;
            d
        });
    }
    config
}

impl EditorApp {
    /// Record a budget change as one undo step once the mouse is let go
    /// and the name box is no longer being typed in.
    fn commit_budget_change(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        if let Some(id) = self.perf.name_box
            && ctx.memory(|m| m.has_focus(id))
        {
            return;
        }
        if let Some(label) = self.perf.budgets.describe_change(&self.perf.committed) {
            let before = std::mem::replace(&mut self.perf.committed, self.perf.budgets.clone());
            self.history.push(label.clone(), Snapshot::budgets(before));
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
    }

    /// Whether the counts are wanted now: the light or the tab is showing.
    fn counts_wanted(&self) -> bool {
        self.settings.show_performance_light || self.help.performance_open
    }

    /// Work out the counts for the budgets from `frame`'s camera, at most
    /// four times a second, and only while something shows them.
    pub fn count_for_budgets(
        &mut self,
        renderer: &tf_render::ViewportRenderer,
        frame: &tf_render::FrameSettings,
    ) {
        if !self.counts_wanted() {
            return;
        }
        let now = self.perf.now();
        if self.perf.counted_at.is_some_and(|t| now - t < COUNT_EVERY) {
            return;
        }
        self.perf.counted_at = Some(now);
        let camera = Camera {
            view_proj: frame.view_proj,
            position: frame.camera_pos,
            fov_y: frame.fov_y,
        };

        // Library models and their placed copies.
        let ids: std::collections::BTreeSet<u32> = self
            .scatter
            .placements
            .as_slice()
            .iter()
            .map(|i| i.object)
            .collect();
        let mut kind_of: HashMap<u32, usize> = HashMap::new();
        let mut models = Vec::new();
        for id in ids {
            if let Some(kind) = self.model_kind(id) {
                models.push(kind);
                kind_of.insert(id, models.len() - 1);
            }
        }
        let mut copies = Vec::with_capacity(self.scatter.placements.len());
        for i in self.scatter.placements.as_slice() {
            let Some(&index) = kind_of.get(&i.object) else {
                continue;
            };
            copies.push(Copy {
                kind: index,
                position: i.position(&self.terrain),
                scale: i.scale,
            });
        }

        // Painted plants.
        if self.perf.plant_kinds.is_empty() {
            self.perf.plant_kinds = tf_foliage::PlantKind::ALL
                .iter()
                .map(|k| {
                    let mesh = k.mesh();
                    let points: Vec<Vec3> = mesh.iter().map(|v| Vec3::from(v.position)).collect();
                    let (centre, radius) = sphere(&points);
                    PlantKindInfo {
                        name: k.label().to_string(),
                        triangles: mesh.len() as u64 / 3,
                        centre,
                        radius,
                    }
                })
                .collect();
        }
        let (all_plants, ranges) = self.foliage_cache.gather();
        let mut plants = Vec::with_capacity(all_plants.len());
        for (kind, range) in ranges.iter().enumerate() {
            for p in &all_plants[range.start as usize..range.end as usize] {
                plants.push(Copy {
                    kind,
                    position: Vec3::from(p.position),
                    scale: p.scale,
                });
            }
        }

        let (triangles, chunks) = renderer.ground_in_view(frame.view_proj);
        let ground = Ground {
            triangles,
            chunks,
            layers: renderer.ground_layer_count() as u64,
        };
        let extras: Vec<Extra> = renderer
            .whole_meshes()
            .into_iter()
            .map(|(what, triangles, draw_calls)| Extra {
                what: what.to_string(),
                triangles,
                draw_calls,
            })
            .collect();
        let mut pictures: Vec<Picture> = self
            .materials
            .images
            .loaded()
            .map(|(path, width, height)| Picture {
                name: std::path::Path::new(path)
                    .file_stem()
                    .map_or_else(|| path.to_string(), |s| s.to_string_lossy().into_owned()),
                width,
                height,
            })
            .collect();
        pictures.extend(
            renderer
                .own_pictures()
                .into_iter()
                .map(|(name, width, height)| Picture {
                    name,
                    width,
                    height,
                }),
        );
        let scene = Scene {
            ground,
            models: &models,
            copies: &copies,
            plant_kinds: &self.perf.plant_kinds,
            plants: &plants,
            extras: &extras,
            pictures: &pictures,
        };
        self.perf.counts = Some(tf_budget::count(&camera, &scene));
        self.perf.models = models;
    }

    /// A Library model as the counts see it: triangles, bounds and the
    /// detail levels a game uses (the Library's, Balanced when unset).
    fn model_kind(&mut self, id: u32) -> Option<ModelKind> {
        let asset = self.scatter.library.get(tf_assets::AssetId(id))?;
        let shape = match self.perf.model_shapes.get(&id) {
            Some(s) if s.0 == asset.revision => *s,
            _ => {
                let points: Vec<Vec3> = asset
                    .mesh
                    .vertices
                    .iter()
                    .map(|v| Vec3::from(v.position))
                    .collect();
                let (centre, radius) = sphere(&points);
                let s = (
                    asset.revision,
                    centre,
                    radius,
                    asset.mesh.triangle_count() as u64,
                );
                self.perf.model_shapes.insert(id, s);
                s
            }
        };
        let lod = self
            .lib
            .catalog
            .get(&asset.key)
            .map(|info| info.lod.clone())
            .unwrap_or_default();
        Some(ModelKind {
            name: asset.name.clone(),
            triangles: shape.3,
            centre: shape.1,
            radius: shape.2,
            materials: 1,
            levels: lod
                .levels
                .iter()
                .map(|l| (l.keep_percent, l.until_screen_percent))
                .collect(),
            levels_name: lod.preset.label().to_string(),
            on_fastest_levels: lod.preset == tf_assets::LodPreset::FarScenery,
        })
    }

    /// The small light in the bottom bar, just left of Notices.
    pub fn performance_light(&mut self, ui: &mut egui::Ui) {
        self.commit_budget_change(ui.ctx());
        if !self.settings.show_performance_light {
            return;
        }
        let target = self.perf.budgets.picked();
        let now = self.perf.now();
        let work = self.perf.profiler.recent_summary(now).map(|s| s.0.work_ms);
        let (colour, words) = match self.perf.worst() {
            None => (
                ui.visuals().weak_text_color(),
                format!("{}: counting", target.name),
            ),
            Some((Light::Over, n)) => (
                light_colour(ui, Light::Over),
                format!("{}: {n} over", target.name),
            ),
            Some((Light::Close, n)) => (
                light_colour(ui, Light::Close),
                format!("{}: {n} close", target.name),
            ),
            Some((Light::Fine, _)) => (
                light_colour(ui, Light::Fine),
                format!("{}: fine", target.name),
            ),
        };
        let mut hover = format!("Performance for {}\n", target.name);
        if let Some(counts) = &self.perf.counts {
            for m in Measure::ALL {
                let light = Light::of(counts.get(m), target.limit(m));
                hover.push_str(&format!(
                    "{}: {} of {}. {}\n",
                    m.label(),
                    tf_budget::amount(m, counts.get(m)),
                    tf_budget::amount(m, target.limit(m)),
                    light.word()
                ));
            }
        }
        if let Some(ms) = work {
            hover.push_str(&format!("This computer: {ms:.0} ms of work a frame.\n"));
        }
        hover.push_str("Click for what to change. Ctrl+Shift+P");
        let response = ui
            .scope(|ui| {
                let button = egui::Button::new(words);
                let inner = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if let Some(ms) = work {
                        ui.label(RichText::new(format!("{ms:.0} ms")).small().weak());
                    }
                    let r = ui.add(button);
                    let left = r.rect.left_center() + vec2(-8.0, 0.0);
                    ui.painter().circle_filled(left, 5.0, colour);
                    ui.add_space(12.0);
                    r
                });
                inner.inner
            })
            .inner;
        if response.note(hover).clicked() {
            self.open_performance();
        }
    }

    /// The Performance tab: lights, advice, the profiler and the budgets.
    pub fn performance_panel(&mut self, ui: &mut egui::Ui) {
        self.commit_budget_change(ui.ctx());
        if Self::heading_with_close(
            ui,
            "Performance",
            "Closes Performance. Help > Performance or Ctrl+Shift+P opens it again.",
        ) {
            self.help.performance_open = false;
            return;
        }
        if self.perf.keep_drawing {
            ui.ctx().request_repaint();
        }

        // What you need now: which target, and its four lights.
        ui_kit::heading(ui, Kind::Amount, "Will this view fit on");
        ui.horizontal_wrapped(|ui| {
            for i in 0..self.perf.budgets.targets.len() {
                let name = self.perf.budgets.targets[i].name.clone();
                if ui
                    .selectable_label(self.perf.budgets.picked == i, &name)
                    .note(format!(
                        "Show the lights for {name}: {}.",
                        self.perf.budgets.targets[i].summary()
                    ))
                    .clicked()
                {
                    self.perf.budgets.picked = i;
                }
            }
        });
        let target = self.perf.budgets.picked();
        match self.perf.counts.clone() {
            None => {
                ui.label(
                    RichText::new("The counts show once the 3D view has drawn a frame.").weak(),
                );
            }
            Some(counts) => {
                for m in Measure::ALL {
                    light_row(ui, m, counts.get(m), target.limit(m));
                }
                for a in tf_budget::advice(&counts, &target, &self.perf.models) {
                    advice_box(ui, &a);
                }
                ui.label(
                    RichText::new("The counts follow what a game camera here would draw.")
                        .small()
                        .weak(),
                );
            }
        }
        ui.add_space(6.0);

        let sections = ui_kit::Sections::new("performance");
        self.refresh_profiler_view();
        let summary = self
            .perf
            .shown
            .as_ref()
            .and_then(|s| s.1.clone())
            .map(|s| s.0);
        let time_summary = match &summary {
            Some(s) => format!(
                "{:.0} ms a frame, most of it {}",
                s.work_ms,
                s.biggest().words(s.playing)
            ),
            None => "Waiting for the 3D view to draw".into(),
        };
        sections.show(
            ui,
            "time",
            Kind::Play,
            "Where the time goes (this computer)",
            time_summary,
            |ui| self.profiler_contents(ui),
        );
        sections.show(
            ui,
            "budgets",
            Kind::Amount,
            "Change the budgets",
            format!("{}: {}", target.name, target.summary()),
            |ui| self.budget_editor(ui),
        );
        ui.add_space(4.0);
        ui.checkbox(
            &mut self.settings.show_performance_light,
            "Show the light in the bottom bar",
        )
        .note("The small light next to Notices that shows the picked target's worst light in every mode.");
    }

    /// Refresh what the profiler shows. With Reduce motion on, numbers
    /// change twice a second and the graph once a second, all at once and
    /// never scrolling.
    fn refresh_profiler_view(&mut self) {
        let now = self.perf.now();
        let reduce = self.settings.reduce_motion;
        let fresh = |at: Option<f64>, every: f64| !reduce || at.is_none_or(|t| now - t >= every);
        if fresh(self.perf.shown.as_ref().map(|s| s.0), 0.5) {
            self.perf.shown = Some((now, self.perf.profiler.recent_summary(now)));
        }
        if fresh(self.perf.graph.as_ref().map(|g| g.0), 1.0) {
            self.perf.graph = Some((now, self.perf.profiler.graph(now)));
        }
    }

    fn profiler_contents(&mut self, ui: &mut egui::Ui) {
        let now = self.perf.now();
        if !self.settings.reduce_motion || self.perf.keep_drawing {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }
        let Some((s, idle)) = self.perf.shown.as_ref().and_then(|s| s.1.clone()) else {
            ui.label(
                RichText::new("No frames yet. Move the camera, or tick Keep drawing below.").weak(),
            );
            self.keep_drawing_box(ui);
            return;
        };
        let mut line = if idle {
            format!(
                "Last frames before TerraForge went quiet: {:.1} ms of work a frame",
                s.work_ms
            )
        } else {
            format!("Last second: {:.1} ms of work a frame", s.work_ms)
        };
        if let Some(fps) = s.per_second {
            line.push_str(&format!(" (about {fps:.0} a second)"));
        }
        ui.label(line).note(
            "How long this computer worked on each frame, on average over the last second. Under 16.7 ms keeps up with 60 frames a second.",
        );

        // One bar, split into the parts.
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
        let total = s.work_ms.max(0.001);
        let mut x = rect.left();
        for p in Part::ALL {
            let w = rect.width() * s.part(p) / total;
            if w > 0.0 {
                let r =
                    egui::Rect::from_min_size(egui::pos2(x, rect.top()), vec2(w, rect.height()));
                ui.painter().rect_filled(r, 0.0, part_colour(ui, p));
                x += w;
            }
        }
        for p in Part::ALL {
            if p == Part::Saving && s.part(p) < 0.05 {
                continue;
            }
            let colour = part_colour(ui, p);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                ui.painter().rect_filled(r, 0.0, colour);
                ui.label(p.label(s.playing)).note(p.help());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(format!("{:.1} ms", s.part(p)));
                });
            });
            if p == Part::Upload && s.part(p) >= 0.05 {
                let parts: Vec<String> = UploadPart::ALL
                    .into_iter()
                    .filter(|u| s.upload[u.index()] >= 0.05)
                    .map(|u| format!("{} {:.1}", u.words(), s.upload[u.index()]))
                    .collect();
                if !parts.is_empty() {
                    ui.label(
                        RichText::new(format!("    {} ms", parts.join(", ")))
                            .small()
                            .weak(),
                    );
                }
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Graphics card").note(
                "How long the graphics card itself took to draw the 3D view, timed by the card. Not part of the bar above, because the card works alongside the processor.",
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match s.gpu_ms {
                Some(ms) => {
                    ui.label(format!("{ms:.1} ms"));
                }
                None if self.perf.gpu_timing == Some(false) => {
                    ui.label(RichText::new("Not measured on this card").weak());
                }
                None => {
                    ui.label(RichText::new("Waiting for the card").weak());
                }
            });
        });
        if let Some((calls, tris)) = s.drew {
            ui.label(
                RichText::new(format!(
                    "This computer drew {} draw calls and {} triangles for the view. The budgets count the game's way instead.",
                    tf_budget::thousands(calls),
                    tf_budget::thousands(tris)
                ))
                .small()
                .weak(),
            );
        }

        // The last four seconds.
        ui.add_space(6.0);
        ui.label(
            RichText::new("The last 4 seconds, one point per frame")
                .small()
                .weak(),
        );
        let graph = self
            .perf
            .graph
            .as_ref()
            .map(|g| g.1.clone())
            .unwrap_or_default();
        frame_graph(ui, &graph);

        if let Some((ago, f)) = self.perf.profiler.slowest(now) {
            let big = f.biggest();
            let mut what = big.words(f.playing).to_string();
            if big == Part::Upload {
                what = format!("sending the {}", f.biggest_upload().words());
            }
            let when = match ago.round() as u64 {
                0 => "just now".to_string(),
                1 => "1 second ago".to_string(),
                n => format!("{n} seconds ago"),
            };
            ui.label(format!("Slowest moment, {when}: {:.0} ms", f.work_ms()));
            ui.label(
                RichText::new(format!("Most of it was {what} ({:.0} ms).", f.part(big))).weak(),
            );
        }
        ui.horizontal(|ui| {
            if ui
                .button("Copy report")
                .note(
                    "Puts a plain-text summary of these times on the clipboard, for a bug report.",
                )
                .clicked()
            {
                ui.ctx().copy_text(self.perf.profiler.report(now));
                self.message = "Copied the frame report.".into();
            }
            self.keep_drawing_box(ui);
        });
        ui.label(
            RichText::new(
                "These times are for this computer and TerraForge, not the game on a phone.",
            )
            .small()
            .weak(),
        );
    }

    fn keep_drawing_box(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.perf.keep_drawing, "Keep drawing").note(
            "TerraForge only draws a new frame when something changes. Tick this to draw every frame while Performance is open, to see what an idle scene costs. Uses more power.",
        );
    }

    fn budget_editor(&mut self, ui: &mut egui::Ui) {
        let picked = self
            .perf
            .budgets
            .picked
            .min(self.perf.budgets.targets.len().saturating_sub(1));
        let Some(target) = self.perf.budgets.targets.get_mut(picked) else {
            return;
        };
        ui.horizontal(|ui| {
            ui.label("Name");
            let r = ui
                .text_edit_singleline(&mut target.name)
                .note("The target's name, shown on its button and in the bottom bar.");
            self.perf.name_box = Some(r.id);
        });
        for m in Measure::ALL {
            let unit = match m {
                Measure::Triangles => " triangles",
                Measure::DrawCalls => " draw calls",
                Measure::TextureMemory => " MB",
                Measure::Plants => " plants",
            };
            let speed = match m {
                Measure::Triangles => 1_000.0,
                Measure::DrawCalls | Measure::TextureMemory => 1.0,
                Measure::Plants => 100.0,
            };
            ui.horizontal(|ui| {
                ui.label(match m {
                    Measure::Triangles => "Triangles",
                    Measure::DrawCalls => "Draw calls",
                    Measure::TextureMemory => "Texture memory",
                    Measure::Plants => "Plants",
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::DragValue::new(target.shown_mut(m))
                            .speed(speed)
                            .range(0..=u64::MAX / (1024 * 1024))
                            .suffix(unit)
                            .custom_formatter(|n, _| tf_budget::thousands(n.max(0.0) as u64))
                            .custom_parser(|text| text.replace([',', ' '], "").parse().ok()),
                    )
                    .note(format!(
                        "The budget for {}. {}",
                        m.label().to_lowercase(),
                        m.help()
                    ));
                });
            });
        }
        let name = target.name.clone();
        ui.horizontal_wrapped(|ui| {
            if let Some(ready) = Target::ready_made_named(&name)
                && ready != self.perf.budgets.targets[picked]
                && ui
                    .button("Reset to the starting numbers")
                    .note(format!("Puts back the starting budgets for {name}: {}.", ready.summary()))
                    .clicked()
            {
                self.perf.budgets.targets[picked] = ready;
            }
            if ui
                .button("Add a target")
                .note("Adds your own target, starting from this one's numbers, for a device that isn't listed.")
                .clicked()
            {
                let mut new = self.perf.budgets.targets[picked].clone();
                new.name = self.perf.budgets.free_name("My target");
                self.perf.budgets.targets.push(new);
                self.perf.budgets.picked = self.perf.budgets.targets.len() - 1;
            }
            if self.perf.budgets.targets.len() > 1
                && ui
                    .button("Remove this target")
                    .note(format!("Removes {name} from this scene. You can undo this."))
                    .clicked()
            {
                self.perf.budgets.targets.remove(picked);
                self.perf.budgets.picked = 0;
            }
        });
        ui.label(
            RichText::new(
                "The starting numbers are rules of thumb for a game at 30 to 60 frames a second, not measurements. They leave room for shadows, a game's menus and effects.",
            )
            .small()
            .weak(),
        );
    }
}

/// One light: a dot, the measure, its word, a bar and the numbers.
fn light_row(ui: &mut egui::Ui, m: Measure, value: u64, limit: u64) {
    let light = Light::of(value, limit);
    let colour = light_colour(ui, light);
    ui.horizontal(|ui| {
        dot(ui, colour);
        ui.label(m.label()).note(m.help());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(light.word()).strong().color(colour));
        });
    });
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        let width = (ui.available_width() * 0.55).max(60.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, ui.visuals().faint_bg_color);
        let share = if limit == 0 {
            1.0
        } else {
            value as f32 / limit as f32
        };
        let filled =
            egui::Rect::from_min_size(rect.min, vec2(rect.width() * share.min(1.0), rect.height()));
        painter.rect_filled(filled, 4.0, colour);
        if share > 1.0 {
            // A tick where the budget is, inside the full bar.
            let x = rect.left() + rect.width() / share;
            painter.vline(
                x,
                rect.top() - 3.0..=rect.bottom() + 3.0,
                Stroke::new(1.5, ui.visuals().text_color()),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let about = if m == Measure::TextureMemory && value > 0 {
                "about "
            } else {
                ""
            };
            ui.label(
                RichText::new(format!(
                    "{about}{} of {}",
                    tf_budget::amount(m, value),
                    tf_budget::amount(m, limit)
                ))
                .small()
                .weak(),
            );
        });
    });
}

/// The box of advice for one light that is over.
fn advice_box(ui: &mut egui::Ui, a: &tf_budget::Advice) {
    let colour = light_colour(ui, Light::Over);
    egui::Frame::new()
        .stroke(Stroke::new(1.5, colour))
        .corner_radius(4.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(&a.heading).strong());
            for (i, line) in a.lines.iter().enumerate() {
                ui.label(format!("{}. {line}", i + 1));
            }
        });
}

/// Work per frame over the last four seconds, with lines at 60 and 30 frames a second.
fn frame_graph(ui: &mut egui::Ui, points: &[(f64, f32)]) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 110.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals();
    painter.rect_filled(rect, 2.0, visuals.extreme_bg_color);
    painter.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Inside,
    );
    let top_ms = points
        .iter()
        .map(|p| p.1)
        .fold(50.0f32, f32::max)
        .min(500.0);
    let y = |ms: f32| rect.bottom() - rect.height() * (ms / top_ms).min(1.0);
    let x = |ago: f64| rect.right() - rect.width() * (ago / Profiler::GRAPH_SECONDS) as f32;
    let font = egui::FontId::proportional(12.5);
    for (ms, words, colour) in [
        (16.7, "16.7 ms (60 a second)", warning(ui)),
        (33.3, "33.3 ms (30 a second)", error(ui)),
    ] {
        let line_y = y(ms);
        painter.hline(
            rect.x_range(),
            line_y,
            Stroke::new(1.0, colour.gamma_multiply(0.7)),
        );
        painter.text(
            egui::pos2(rect.right() - 4.0, line_y - 2.0),
            egui::Align2::RIGHT_BOTTOM,
            words,
            font.clone(),
            colour,
        );
    }
    let line: Vec<egui::Pos2> = points
        .iter()
        .map(|&(ago, ms)| egui::pos2(x(ago), y(ms)))
        .collect();
    if line.len() > 1 {
        painter.add(egui::Shape::line(
            line,
            Stroke::new(1.5, visuals.selection.bg_fill),
        ));
    }
}

/// A sphere around `points`: the middle of their box, and the furthest
/// point from it. Good enough for counting what a camera sees.
fn sphere(points: &[Vec3]) -> (Vec3, f32) {
    if points.is_empty() {
        return (Vec3::ZERO, 0.0);
    }
    let (min, max) = points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(a, b), p| (a.min(*p), b.max(*p)),
    );
    let centre = (min + max) * 0.5;
    let radius = points
        .iter()
        .map(|p| p.distance(centre))
        .fold(0.0, f32::max);
    (centre, radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sphere_holds_every_point() {
        let points = [
            Vec3::ZERO,
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(1.0, 4.0, 0.0),
        ];
        let (c, r) = sphere(&points);
        assert!(points.iter().all(|p| p.distance(c) <= r + 1e-5));
    }

    #[test]
    fn frame_times_wait_a_frame_for_the_whole_frame_time() {
        let mut p = PerformanceState::default();
        p.start_frame();
        p.lap(Part::Tools);
        p.end_frame(None, None, false, None);
        assert!(
            p.profiler.is_empty(),
            "the first frame waits for eframe's time"
        );
        p.start_frame();
        p.end_frame(Some(0.020), Some(3.0), false, None);
        let s = p.profiler.summary(p.now()).unwrap();
        assert!((s.work_ms - 20.0).abs() < 0.5);
        assert_eq!(s.gpu_ms, None, "the first frame had no graphics card time");
    }

    fn editor() -> EditorApp {
        let dir = std::env::temp_dir().join(format!("tf_perf_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        EditorApp::start(
            dir,
            crate::settings::Settings::default(),
            crate::left_off::LeftOff::default(),
            crate::layout::LayoutState::default(),
            None,
        )
    }

    #[test]
    fn a_budget_change_is_one_undo_step() {
        let mut app = editor();
        app.perf.budgets.targets[0].triangles = 400_000;
        let ctx = egui::Context::default();
        app.commit_budget_change(&ctx);
        assert_eq!(
            app.history.recent().next(),
            Some("Set the Phone triangle budget to 400,000")
        );
        // Nothing changed since: no second step.
        app.commit_budget_change(&ctx);
        assert_eq!(app.history.recent().count(), 1);
        app.undo();
        assert_eq!(app.perf.budgets.targets[0].triangles, 300_000);
        app.redo();
        assert_eq!(app.perf.budgets.targets[0].triangles, 400_000);
    }
}
