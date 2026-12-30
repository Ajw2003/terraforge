//! Lakes and rivers in the editor: the Lake, River and Ripple tools in
//! Terrain mode, the water Inspector, uploading to the renderer and the
//! water.json export. The maths lives in the tf_water crate.

use crate::app::{EditorApp, SceneItem, Tool};
use crate::help::Note;
use crate::history::Snapshot;
use crate::terrain_tools::Preview;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, PointerButton, RichText};
use tf_core::Ray;
use tf_core::glam::{Vec2, Vec3};
use tf_render::ViewportRenderer;
use tf_render::wgpu;
use tf_water::gpu::{BodyUniforms, Conditions};
use tf_water::{
    Impact, Lake, LakeShape, PRESETS, Ripples, River, WaterDoc, WaterLook, WaterShape, WaterStyle,
    WaterWeather, flood_lake, preset, skip_impacts, waves,
};
use tf_weather::WeatherState;

/// Speed of the test stone thrown with Shift+click, m/s along the water.
const TEST_THROW_SPEED: f32 = 12.0;
const TEST_THROW_SKIPS: u32 = 8;

/// Everything about water the editor keeps between frames.
pub struct WaterState {
    /// The lakes and rivers in the scene.
    pub doc: WaterDoc,
    /// The doc as last recorded in the history, to spot Inspector changes.
    committed: WaterDoc,
    /// History line for the Inspector change in progress.
    edit_label: Option<String>,
    /// While a lake or river is previewed: the doc with it added, and its id.
    pending: Option<(WaterDoc, u64)>,
    /// Where the lake being previewed was clicked: the spot and its ground height.
    lake_spot: Option<(Vec2, f32)>,
    /// Points clicked so far for a new river, (x, z).
    pub river_points: Vec<Vec2>,
    /// Water depth where you click with the Lake tool, metres.
    pub lake_depth: f32,
    pub river_width: f32,
    pub river_depth: f32,
    /// Dig the river's bed into the ground when it is added.
    pub dig_bed: bool,
    /// Presets new lakes and rivers start from.
    pub lake_preset: &'static str,
    pub river_preset: &'static str,
    /// Rings from clicks and test stones. Not part of the scene, not undone.
    pub ripples: Ripples,
    /// Meshes must be rebuilt (doc or preview changed).
    pub meshes_dirty: bool,
    /// Lakes as last filled: id, level and which points are wet.
    lakes: Vec<(u64, f32, LakeShape)>,
    /// Bodies that show no water, and why, in plain words.
    problems: Vec<(u64, String)>,
    /// Ids of the meshes given to the renderer, in the same order.
    uploaded: Vec<u64>,
}

impl Default for WaterState {
    fn default() -> Self {
        Self {
            doc: WaterDoc::default(),
            committed: WaterDoc::default(),
            edit_label: None,
            pending: None,
            lake_spot: None,
            river_points: Vec::new(),
            lake_depth: 2.0,
            river_width: 4.0,
            river_depth: 1.0,
            dig_bed: true,
            lake_preset: "Calm lake",
            river_preset: "River",
            ripples: Ripples::default(),
            meshes_dirty: true,
            lakes: Vec::new(),
            problems: Vec::new(),
            uploaded: Vec::new(),
        }
    }
}

impl WaterState {
    /// What the view shows: the preview's water, if there is one.
    pub fn shown(&self) -> &WaterDoc {
        self.pending.as_ref().map_or(&self.doc, |(d, _)| d)
    }

    /// After undo or redo put another doc in place.
    pub fn after_history_step(&mut self) {
        self.committed = self.doc.clone();
        self.edit_label = None;
        self.meshes_dirty = true;
    }

    /// Lakes as last filled: id, level and which points are wet.
    pub fn lake_shapes(&self) -> &[(u64, f32, LakeShape)] {
        &self.lakes
    }

    fn problem(&self, id: u64) -> Option<&str> {
        self.problems
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, p)| p.as_str())
    }
}

/// Wind, rain and clock for the water, from the shared weather.
pub fn water_weather(w: &WeatherState) -> WaterWeather {
    WaterWeather {
        wind_dir: w.wind_dir,
        wind_speed: w.wind_speed,
        gusts: w.gusts,
        rain: w.rain,
        seconds: w.seconds,
    }
}

/// Waves turn into the flow on rivers: their +X runs downstream.
fn flow_frame(body: &tf_water::WaterBody) -> Vec2 {
    if body.is_river() { Vec2::X } else { Vec2::ZERO }
}

impl EditorApp {
    // ---- Previews -----------------------------------------------------------

    /// Show a lake filled from `spot` before adding it.
    pub(crate) fn preview_lake(&mut self, spot: Vec2, ground: f32) {
        let level = ground + self.water.lake_depth;
        let lake = Lake { level, seed: spot };
        let shape = match flood_lake(&self.terrain, &lake) {
            Ok(s) => s,
            Err(e) => {
                self.message = e.to_string();
                return;
            }
        };
        let look = preset(self.water.lake_preset)
            .map(|p| p.look())
            .unwrap_or_default();
        let mut doc = self.water.doc.clone();
        let id = doc.add(WaterShape::Lake(lake), look);
        let name = doc.get(id).map(|b| b.name.clone()).unwrap_or_default();
        let mut summary = format!(
            "{name}: {} of water, {:.1} m deep at most.",
            area_words(shape.area),
            shape.max_depth
        );
        if shape.spills {
            summary.push_str(
                " It reaches the edge of the terrain; lower the depth to keep it inside.",
            );
        }
        self.water.lake_spot = Some((spot, ground));
        self.water.pending = Some((doc, id));
        self.water.meshes_dirty = true;
        self.set_preview(Preview {
            label: format!("Added {name}"),
            summary,
            heights: None,
            paint: None,
            area: Some(shape.bounds),
            from_ramp: false,
        });
    }

    /// Show the river through the clicked points (two or more).
    pub(crate) fn preview_river(&mut self) {
        let points = self.water.river_points.clone();
        if points.len() < 2 {
            return;
        }
        let w = &self.water;
        let river = River::fit(&points, w.river_width, w.river_depth, &self.terrain);
        let look = preset(w.river_preset).map(|p| p.look()).unwrap_or_default();
        let (drop, length) = (
            river.points[0].surface - river.points[points.len() - 1].surface,
            river.length(),
        );
        let mut doc = w.doc.clone();
        let dig = w.dig_bed;
        let (heights, area) = if dig {
            let mut hm = self.terrain.clone();
            match river.carve(&mut hm) {
                Some(a) => (Some(hm), Some(a)),
                None => (None, Some((0, 0, 0, 0))),
            }
        } else {
            (None, Some((0, 0, 0, 0)))
        };
        let id = doc.add(WaterShape::River(river), look);
        let name = doc.get(id).map(|b| b.name.clone()).unwrap_or_default();
        self.water.pending = Some((doc, id));
        self.water.meshes_dirty = true;
        let label = if heights.is_some() {
            format!("Added {name} and dug its bed")
        } else {
            format!("Added {name}")
        };
        self.set_preview(Preview {
            label,
            summary: format!(
                "{name}: {length:.0} m long, {:.1} m wide, dropping {drop:.1} m. Click or drag to add more bends.",
                self.water.river_width
            ),
            heights,
            paint: None,
            area,
            from_ramp: false,
        });
    }

    /// For Apply: put the previewed water in place and return the doc as it
    /// was, for the history. `None` when the preview had no water.
    pub fn take_water_preview(&mut self) -> Option<WaterDoc> {
        let (doc, id) = self.water.pending.take()?;
        self.water.river_points.clear();
        self.water.lake_spot = None;
        self.water.meshes_dirty = true;
        let before = std::mem::replace(&mut self.water.doc, doc);
        self.water.committed = self.water.doc.clone();
        self.selected = SceneItem::Water(id);
        Some(before)
    }

    /// For Cancel: forget the previewed water.
    pub fn drop_water_preview(&mut self) {
        if self.water.pending.take().is_some() {
            self.water.meshes_dirty = true;
        }
        self.water.river_points.clear();
        self.water.lake_spot = None;
    }

    // ---- Clicks in the 3D view --------------------------------------------

    pub fn water_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        if !matches!(self.tool, Tool::Lake | Tool::River) && self.water.pending.is_some() {
            self.cancel_preview();
        }
        if self.tool != Tool::River && !self.water.river_points.is_empty() {
            self.water.river_points.clear();
        }
        if !matches!(self.tool, Tool::Lake | Tool::River | Tool::Ripple) {
            return;
        }
        // A terrain preview (new terrain, import) must be finished first.
        let other_preview = self.preview.is_some() && self.water.pending.is_none();
        // A click, or a press that moved a little before letting go, both count:
        // egui calls anything that moves a few pixels a drag, not a click.
        let released = response.clicked_by(PointerButton::Primary)
            || response.drag_stopped_by(PointerButton::Primary);
        let dragging = response.dragged_by(PointerButton::Primary);
        if other_preview && self.tool != Tool::Ripple {
            if released {
                self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            }
            return;
        }
        // Rivers can be drawn by holding the left button and dragging along
        // the path, as well as by clicking one point at a time.
        if self.tool == Tool::River
            && (dragging || response.drag_stopped_by(PointerButton::Primary))
        {
            let spacing = drag_spacing(self.water.river_width);
            if response.drag_started_by(PointerButton::Primary) {
                let start = ui
                    .input(|i| i.pointer.press_origin())
                    .and_then(|p| self.ground_under(response, p, aspect));
                if let Some(hit) = start {
                    push_drag_point(&mut self.water.river_points, Vec2::new(hit.x, hit.z), 0.0);
                }
            }
            if let Some(hit) = self.hover_hit {
                let p = Vec2::new(hit.x, hit.z);
                let ending = response.drag_stopped_by(PointerButton::Primary);
                // The last point goes where the button was let go.
                let gap = if ending { spacing * 0.25 } else { spacing };
                push_drag_point(&mut self.water.river_points, p, gap);
            }
            if response.drag_stopped_by(PointerButton::Primary) {
                match self.water.river_points.len() {
                    0 => self.message = "Drag along the ground where the river flows.".into(),
                    1 => self.message =
                        "The river starts here. Click or drag to where it flows next. Esc cancels."
                            .into(),
                    _ => self.preview_river(),
                }
            }
            return;
        }
        if !released {
            return;
        }
        match self.tool {
            Tool::Lake => match self.hover_hit {
                Some(hit) => self.preview_lake(Vec2::new(hit.x, hit.z), hit.y),
                None => self.message = "Click on the ground where the lake should be.".into(),
            },
            Tool::River => match self.hover_hit {
                Some(hit) => {
                    self.water.river_points.push(Vec2::new(hit.x, hit.z));
                    if self.water.river_points.len() == 1 {
                        self.message =
                            "The river starts here. Click or drag to where it flows next. Esc cancels."
                                .into();
                    } else {
                        self.preview_river();
                    }
                }
                None => self.message = "Click on the ground where the river flows.".into(),
            },
            Tool::Ripple => {
                let Some(pos) = response.interact_pointer_pos() else {
                    return;
                };
                let ray = self.view_ray(response, pos, aspect);
                let shift = ui.input(|i| i.modifiers.shift);
                self.make_ripples(&ray, shift);
            }
            _ => {}
        }
    }

    /// The camera ray through a point of the 3D view.
    fn view_ray(&self, response: &egui::Response, pos: egui::Pos2, aspect: f32) -> Ray {
        let rect = response.rect;
        let uv = Vec2::new(
            (pos.x - rect.min.x) / rect.width(),
            (pos.y - rect.min.y) / rect.height(),
        );
        self.camera.screen_ray(uv, aspect)
    }

    /// Where the ground is under a point of the 3D view.
    fn ground_under(
        &self,
        response: &egui::Response,
        pos: egui::Pos2,
        aspect: f32,
    ) -> Option<Vec3> {
        let ray = self.view_ray(response, pos, aspect);
        self.terrain.raycast(&ray, self.camera.far)
    }

    /// A ring where the ray meets the water, or a skipping stone (`skip`).
    pub(crate) fn make_ripples(&mut self, ray: &Ray, skip: bool) {
        let Some(hit) = self.water_hit(ray) else {
            self.message = "Click on water to make a ripple.".into();
            return;
        };
        let now = self.weather_clock;
        let impacts = if skip {
            let f = ray.dir;
            let dir = Vec2::new(f.x, f.z).normalize_or(Vec2::X);
            skip_impacts(hit, dir, TEST_THROW_SPEED, TEST_THROW_SKIPS)
                .into_iter()
                .filter(|i| self.on_water(i.position.x, i.position.z))
                .collect()
        } else {
            vec![Impact {
                position: hit,
                strength: 1.0,
                delay: 0.0,
            }]
        };
        let count = impacts.len();
        for i in impacts {
            self.water.ripples.add(i, now);
        }
        let still = !self.settings.weather_moves();
        self.message = match (skip, still) {
            (true, false) => format!("Threw a test stone: it touched the water {count} times."),
            (false, false) => "Made a ripple.".into(),
            (true, true) => format!(
                "Threw a test stone: {count} rings, shown standing still because motion is held still. Turn off Reduce motion in Settings to see them spread."
            ),
            (false, true) => "Made a ripple, shown standing still because motion is held still. Turn off Reduce motion in Settings to see it spread.".into(),
        };
    }

    /// Where a ray from the camera first meets water.
    fn water_hit(&self, ray: &Ray) -> Option<Vec3> {
        let mut best: Option<(f32, Vec3)> = None;
        if ray.dir.y < -1e-4 {
            for (_, level, shape) in &self.water.lakes {
                let t = (level - ray.origin.y) / ray.dir.y;
                if t <= 0.0 || best.is_some_and(|(b, _)| t >= b) {
                    continue;
                }
                let p = ray.origin + ray.dir * t;
                if !self.terrain.contains(p.x, p.z) {
                    continue;
                }
                let (x, z) = self.terrain.nearest_point(p.x, p.z);
                if shape.is_wet(x, z) {
                    best = Some((t, p));
                }
            }
        }
        // Rivers: where the ray meets the ground, if that is under a river.
        if let Some(ground) = self.terrain.raycast(ray, self.camera.far)
            && let Some(surface) = self.river_surface_at(ground.x, ground.z)
        {
            let t = ground.distance(ray.origin);
            if best.is_none_or(|(b, _)| t < b) {
                best = Some((t, Vec3::new(ground.x, surface, ground.z)));
            }
        }
        best.map(|(_, p)| p)
    }

    fn on_water(&self, x: f32, z: f32) -> bool {
        let lake = self.terrain.contains(x, z) && {
            let (gx, gz) = self.terrain.nearest_point(x, z);
            self.water.lakes.iter().any(|(_, _, s)| s.is_wet(gx, gz))
        };
        lake || self.river_surface_at(x, z).is_some()
    }

    /// The surface height of a river at (x, z), if one covers that point.
    fn river_surface_at(&self, x: f32, z: f32) -> Option<f32> {
        let p = Vec2::new(x, z);
        self.water
            .shown()
            .bodies
            .iter()
            .find_map(|b| match &b.shape {
                WaterShape::River(r) => r
                    .path(1.0)
                    .iter()
                    .find(|s| s.position.distance(p) <= s.width * 0.5)
                    .map(|s| s.surface),
                WaterShape::Lake(_) => None,
            })
    }

    // ---- Renderer -----------------------------------------------------------

    /// Send meshes when they changed, and this frame's looks, waves and rings.
    pub fn upload_water(
        &mut self,
        renderer: &mut ViewportRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        terrain_moved: bool,
    ) {
        if std::mem::take(&mut self.water.meshes_dirty) || terrain_moved {
            let hm = self.shown_heights();
            let mut meshes = Vec::new();
            let mut lakes = Vec::new();
            let mut problems = Vec::new();
            for body in &self.water.shown().bodies {
                if let WaterShape::Lake(lake) = &body.shape
                    && let Ok(shape) = flood_lake(hm, lake)
                {
                    lakes.push((body.id, lake.level, shape));
                }
                match tf_water::build_mesh(body, hm) {
                    Ok(m) if m.is_empty() => problems.push((
                        body.id,
                        "No water shows: the river is under the ground. Dig its bed or draw it again.".to_string(),
                    )),
                    Ok(m) => meshes.push((body.id, m)),
                    Err(e) => problems.push((body.id, format!("No water shows. {e}"))),
                }
            }
            let placeholder = BodyUniforms::new(
                &WaterLook::default(),
                &waves(&WaterLook::default(), &WaterWeather::default(), Vec2::ZERO),
            );
            let pairs: Vec<_> = meshes.iter().map(|(_, m)| (m, placeholder)).collect();
            renderer.water.set_bodies(device, &pairs);
            self.water.uploaded = meshes.iter().map(|(id, _)| *id).collect();
            self.water.lakes = lakes;
            self.water.problems = problems;
        }
        let weather = water_weather(&WeatherState::compute(&self.weather, self.weather_clock));
        let shown = self.water.shown();
        let looks: Vec<BodyUniforms> = self
            .water
            .uploaded
            .iter()
            .filter_map(|id| shown.get(*id))
            .map(|b| BodyUniforms::new(&b.look, &waves(&b.look, &weather, flow_frame(b))))
            .collect();
        renderer.water.set_looks(queue, &looks);
        let still = !self.settings.weather_moves();
        if !still {
            self.water.ripples.prune(self.weather_clock);
        }
        renderer.water.set_conditions(Conditions::new(
            &self.water.ripples,
            self.weather_clock,
            still,
        ));
    }

    // ---- History ------------------------------------------------------------

    /// Record an Inspector change once the mouse is let go, so one slider
    /// drag is one undo step.
    pub fn commit_water_change(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) || self.water.doc == self.water.committed {
            return;
        }
        let label = self
            .water
            .edit_label
            .take()
            .unwrap_or_else(|| "Changed the water".into());
        let before = std::mem::replace(&mut self.water.committed, self.water.doc.clone());
        let mut before = Snapshot::water(before);
        self.biomes_follow(&mut before);
        self.history.push(label.clone(), before);
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    fn remove_water(&mut self, id: u64) {
        let before = self.water.doc.clone();
        let Some(body) = self.water.doc.remove(id) else {
            return;
        };
        let label = format!("Removed {}", body.name);
        let mut before = Snapshot::water(before);
        self.biomes_follow(&mut before);
        self.history.push(label.clone(), before);
        self.water.after_history_step();
        self.selected = SceneItem::Terrain;
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    // ---- Export -------------------------------------------------------------

    /// Write `exports/water.json` for the TerraForge package in Unity.
    pub fn export_water(&mut self) {
        if self.water.doc.bodies.is_empty() {
            self.message =
                "There is no water to export yet. Add a lake or river in Terrain mode.".into();
            return;
        }
        let dir = std::env::current_dir().unwrap_or_default().join("exports");
        let path = dir.join("water.json");
        let (text, skipped) = tf_water::water_json(&self.water.doc, &self.terrain);
        for name in &skipped {
            self.notices.push(format!(
                "{name} was left out of water.json because it shows no water."
            ));
        }
        self.message = match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text))
        {
            Ok(()) => format!(
                "Saved {}. In Unity, the TerraForge package builds the lakes and rivers from it.",
                path.display()
            ),
            Err(e) => {
                let text = format!("Could not save {}: {e}", path.display());
                self.notices.push(text.clone());
                text
            }
        };
    }

    // ---- Panels -------------------------------------------------------------

    /// The Tool options strip for the water tools.
    pub fn water_tool_options(&mut self, ui: &mut egui::Ui) {
        match self.tool {
            Tool::Lake => {
                ui.label("Click low ground. Water fills it to the depth set in the Inspector.");
            }
            Tool::River => {
                let n = self.water.river_points.len();
                ui.label(if n == 0 {
                    "Drag along the ground where the river flows, or click point by point. It flows from start to end.".to_string()
                } else {
                    format!("{n} points. Click or drag to add more, Enter to add the river, Esc to cancel.")
                });
            }
            Tool::Ripple => {
                ui.label("Click water to make a ripple. Shift+click throws a skipping stone.");
            }
            _ => {}
        }
    }

    /// Inspector in Terrain mode while a water tool is picked.
    pub fn water_panel(&mut self, ui: &mut egui::Ui) {
        // What you need right now: the tool's settings.
        ui_kit::heading(ui, Kind::Shape, self.tool.label());
        let before = (
            self.water.lake_depth,
            self.water.river_width,
            self.water.river_depth,
            self.water.dig_bed,
        );
        match self.tool {
            Tool::Lake => {
                crate::app::labeled(
                    ui,
                    "Water depth where you click",
                    egui::Slider::new(&mut self.water.lake_depth, 0.2..=30.0).suffix(" m"),
                )
                .note("How deep the water is at the spot you click. The lake fills every low point it joins up to that level.");
                preset_picker(ui, "Look for new lakes", &mut self.water.lake_preset, false);
            }
            Tool::River => {
                crate::app::labeled(
                    ui,
                    "Width",
                    egui::Slider::new(&mut self.water.river_width, 0.5..=60.0).suffix(" m"),
                );
                crate::app::labeled(
                    ui,
                    "Depth in the middle",
                    egui::Slider::new(&mut self.water.river_depth, 0.1..=10.0).suffix(" m"),
                );
                ui.checkbox(&mut self.water.dig_bed, "Dig a bed for it")
                    .note("Cuts a channel into the ground so the water shows, and raises a low bank where the ground beside it is lower.");
                preset_picker(
                    ui,
                    "Look for new rivers",
                    &mut self.water.river_preset,
                    true,
                );
            }
            Tool::Ripple => {
                ui.label("Rings show how the water reacts when something hits it, such as a skipping stone. They are not saved.");
                if ui
                    .add_enabled(
                        !self.water.ripples.is_empty(),
                        egui::Button::new("Clear ripples"),
                    )
                    .disabled_note("There are no ripples to clear.")
                    .clicked()
                {
                    self.water.ripples.clear();
                }
            }
            _ => {}
        }
        // A changed setting updates the preview straight away.
        let after = (
            self.water.lake_depth,
            self.water.river_width,
            self.water.river_depth,
            self.water.dig_bed,
        );
        if before != after && self.water.pending.is_some() {
            match (self.tool, self.water.lake_spot) {
                (Tool::Lake, Some((spot, ground))) => self.preview_lake(spot, ground),
                (Tool::River, _) => self.preview_river(),
                _ => {}
            }
        }
        ui.add_space(8.0);
        match self.selected {
            SceneItem::Water(id) => self.water_inspector(ui, id),
            _ => {
                let n = self.water.doc.bodies.len();
                let summary = match n {
                    0 => "None yet".to_string(),
                    1 => "1 in the scene".to_string(),
                    n => format!("{n} in the scene"),
                };
                let sections = Sections::new("water_list").first_open("list");
                sections.show(ui, "list", Kind::Parts, "Lakes and rivers", summary, |ui| {
                    if self.water.doc.bodies.is_empty() {
                        ui.label(RichText::new("None yet.").weak());
                    }
                    let rows: Vec<_> = self
                        .water
                        .doc
                        .bodies
                        .iter()
                        .map(|b| (b.id, b.name.clone()))
                        .collect();
                    for (id, name) in rows {
                        if ui.button(&name).note("Change its look.").clicked() {
                            self.selected = SceneItem::Water(id);
                        }
                    }
                });
            }
        }
    }

    /// One lake or river: presets first, then a few settings, the rest under
    /// Full detail.
    pub fn water_inspector(&mut self, ui: &mut egui::Ui, id: u64) {
        let full = self.settings.detail == crate::settings::Detail::Full;
        let problem = self.water.problem(id).map(String::from);
        let Some(body) = self.water.doc.get_mut(id) else {
            ui.label(RichText::new("This lake or river is not in the scene any more.").weak());
            return;
        };
        let name = body.name.clone();
        // What you need right now: its presets and, for a lake, its level.
        ui_kit::heading(ui, Kind::Start, &name);
        if let Some(p) = problem {
            ui.label(RichText::new(p).color(ui.visuals().warn_fg_color));
        }
        let mut edit: Option<&'static str> = None;

        // Presets first.
        ui.label("Presets");
        let current = body.look.matching_preset();
        let is_river = body.is_river();
        ui.horizontal_wrapped(|ui| {
            for p in PRESETS.iter().filter(|p| p.river == is_river || p.is_ink()) {
                let b = egui::Button::selectable(current == Some(p.name), p.name);
                if ui.add(b).note(p.help).clicked() {
                    body.look = p.look();
                    if is_river && body.look.flow_speed <= 0.0 {
                        // A river keeps flowing whatever look it takes.
                        body.look.flow_speed = 0.8;
                    }
                    edit = Some(p.name);
                }
            }
        });
        let mut label = edit.map(|n| format!("Changed {name} to {n}"));
        let mut dirty = false;

        let look = &mut body.look;
        let mut changed: Option<&'static str> = None;
        if let WaterShape::Lake(lake) = &mut body.shape
            && crate::app::labeled(
                ui,
                "Water level",
                egui::Slider::new(&mut lake.level, -50.0..=300.0)
                    .suffix(" m")
                    .clamping(egui::SliderClamping::Never),
            )
            .note("Height of the lake's surface. Raising it floods more low ground.")
            .changed()
        {
            changed = Some("water level");
            dirty = true;
        }
        ui.add_space(6.0);
        let sections = Sections::new("water_body").first_open("colour");
        let summary = format!("You can see {:.1} m into it", look.clearness);
        sections.show(
            ui,
            "colour",
            Kind::Look,
            "Colour and clearness",
            summary,
            |ui| {
                if look.style == WaterStyle::Ink {
                    changed = changed.or(color_row(
                        ui,
                        "Water wash",
                        &mut look.shallow_color,
                        "water colour",
                    ));
                    changed = changed.or(color_row(
                        ui,
                        "Deep wash",
                        &mut look.deep_color,
                        "deep colour",
                    ));
                } else {
                    changed = changed.or(color_row(
                        ui,
                        "Shallow colour",
                        &mut look.shallow_color,
                        "shallow colour",
                    ));
                    changed = changed.or(color_row(
                        ui,
                        "Deep colour",
                        &mut look.deep_color,
                        "deep colour",
                    ));
                }
                if crate::app::labeled(
                    ui,
                    "How clear",
                    egui::Slider::new(&mut look.clearness, 0.2..=30.0).suffix(" m"),
                )
                .note("How far you can see into the water before it turns to the deep colour.")
                .changed()
                {
                    changed = Some("clearness");
                }
            },
        );
        let summary = format!(
            "Waves {:.2} m, foam {:.0} %",
            look.wave_height,
            look.foam * 100.0
        );
        sections.show(ui, "waves", Kind::Motion, "Waves and foam", summary, |ui| {
            if crate::app::labeled(ui, "Foam", egui::Slider::new(&mut look.foam, 0.0..=1.0))
                .note("White water along the shore and on wave tops in strong wind.")
                .changed()
            {
                changed = Some("foam");
            }
            if crate::app::labeled(
                ui,
                "Wave height",
                egui::Slider::new(&mut look.wave_height, 0.0..=2.0).suffix(" m"),
            )
            .note("Waves on a calm day. Wind from the weather adds more.")
            .changed()
            {
                changed = Some("wave height");
            }
        });
        if full {
            let summary = format!(
                "{} style, flows at {:.1} m/s",
                look.style.label(),
                look.flow_speed
            );
            sections.show(ui, "more", Kind::More, "More settings", summary, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Style");
                    for s in WaterStyle::ALL {
                        if ui.selectable_label(look.style == s, s.label()).clicked()
                            && look.style != s
                        {
                            look.style = s;
                            changed = Some("style");
                        }
                    }
                });
                let rows: Vec<(&str, &str, &mut f32, std::ops::RangeInclusive<f32>, &str)> = vec![
                    (
                        "Foam width",
                        "foam width",
                        &mut look.foam_width,
                        0.05..=5.0,
                        " m",
                    ),
                    (
                        "Wave length",
                        "wave length",
                        &mut look.wave_length,
                        0.5..=60.0,
                        " m",
                    ),
                    (
                        "How much wind moves it",
                        "wind response",
                        &mut look.wind_response,
                        0.0..=2.0,
                        "",
                    ),
                    (
                        "Sharp wave tops",
                        "choppiness",
                        &mut look.choppiness,
                        0.0..=1.0,
                        "",
                    ),
                    (
                        "Reflections",
                        "reflections",
                        &mut look.reflections,
                        0.0..=1.0,
                        "",
                    ),
                    (
                        "Bending of things below",
                        "refraction",
                        &mut look.refraction,
                        0.0..=1.0,
                        "",
                    ),
                    (
                        "Ripple strength",
                        "ripple strength",
                        &mut look.ripples,
                        0.0..=1.0,
                        "",
                    ),
                    (
                        "Flow speed",
                        "flow speed",
                        &mut look.flow_speed,
                        0.0..=5.0,
                        " m/s",
                    ),
                    ("Ink lines", "ink lines", &mut look.ink_lines, 0.0..=1.0, ""),
                ];
                for (label, word, v, range, suffix) in rows {
                    if crate::app::labeled(ui, label, egui::Slider::new(v, range).suffix(suffix))
                        .changed()
                    {
                        changed = Some(word);
                    }
                }
                if crate::app::labeled(
                    ui,
                    "Ink tones",
                    egui::Slider::new(&mut look.ink_tones, 2..=8),
                )
                .note("How many flat shades the ink style uses.")
                .changed()
                {
                    changed = Some("ink tones");
                }
                changed = changed.or(color_row(
                    ui,
                    "Ink colour",
                    &mut look.ink_color,
                    "ink colour",
                ));
                changed = changed.or(color_row(
                    ui,
                    "Paper colour",
                    &mut look.paper_color,
                    "paper colour",
                ));
            });
        } else {
            ui.label(
                RichText::new("Set Detail to Full in Settings for style, ink and wave settings.")
                    .weak(),
            );
        }
        if let Some(word) = changed {
            label = Some(format!("Changed the {word} of {name}"));
        }
        if label.is_some() {
            self.water.edit_label = label;
        }
        self.water.meshes_dirty |= dirty;
        ui.add_space(6.0);
        if ui
            .button(format!("Remove {name}"))
            .note("Takes the water away. Ground dug for a river stays. You can undo this.")
            .clicked()
        {
            self.remove_water(id);
        }
    }
}

/// A preset picker for new lakes or rivers.
fn preset_picker(ui: &mut egui::Ui, label: &str, chosen: &mut &'static str, river: bool) {
    ui.label(label);
    ui.horizontal_wrapped(|ui| {
        for p in PRESETS.iter().filter(|p| p.river == river || p.is_ink()) {
            if ui
                .add(egui::Button::selectable(*chosen == p.name, p.name))
                .note(p.help)
                .clicked()
            {
                *chosen = p.name;
            }
        }
    });
}

/// A colour button with its name. Returns `word` when it changed.
fn color_row(
    ui: &mut egui::Ui,
    label: &str,
    c: &mut [f32; 3],
    word: &'static str,
) -> Option<&'static str> {
    ui.horizontal(|ui| {
        // Edit a copy: the colour button turns the value into hue and back
        // every frame, which moves it a tiny bit even when nobody touches it.
        let mut edit = *c;
        let changed = ui.color_edit_button_rgb(&mut edit).changed();
        if changed {
            *c = edit;
        }
        ui.label(label);
        changed.then_some(word)
    })
    .inner
}

/// "3,400 m²" or "1.2 km²".
fn area_words(m2: f32) -> String {
    if m2 >= 1_000_000.0 {
        format!("{:.1} km²", m2 / 1_000_000.0)
    } else {
        let n = m2.round() as u64;
        let s = n.to_string();
        let mut out = String::new();
        for (i, ch) in s.chars().enumerate() {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(ch);
        }
        format!("{out} m²")
    }
}

/// How far apart the points of a river drawn by dragging are, in metres.
/// Wider rivers get fewer bends, so the curve stays smooth.
pub fn drag_spacing(width: f32) -> f32 {
    (width * 2.0).max(4.0)
}

/// Add `p` to the points of a river being dragged out, once it is at least
/// `gap` metres from the last one. Returns whether it was added.
pub fn push_drag_point(points: &mut Vec<Vec2>, p: Vec2, gap: f32) -> bool {
    if points
        .last()
        .is_some_and(|last| last.distance(p) < gap.max(0.01))
    {
        return false;
    }
    points.push(p);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_read_plainly() {
        assert_eq!(area_words(12.4), "12 m²");
        assert_eq!(area_words(3400.0), "3,400 m²");
        assert_eq!(area_words(2_500_000.0), "2.5 km²");
    }

    #[test]
    fn dragging_draws_a_river_path() {
        // A drag from (0,0) to (30,0) in 1 m steps, as the mouse reports it.
        let spacing = drag_spacing(4.0);
        let mut points = Vec::new();
        assert!(push_drag_point(&mut points, Vec2::ZERO, 0.0));
        for x in 1..=30 {
            push_drag_point(&mut points, Vec2::new(x as f32, 0.0), spacing);
        }
        // Letting go adds the end unless it sits right on the last point.
        push_drag_point(&mut points, Vec2::new(30.0, 0.0), spacing * 0.25);
        assert!(
            points.len() >= 4,
            "a 30 m drag gives a river with bends: {points:?}"
        );
        assert_eq!(points[0], Vec2::ZERO);
        assert_eq!(*points.last().unwrap(), Vec2::new(30.0, 0.0));
        for pair in points.windows(2) {
            assert!(pair[0].distance(pair[1]) >= spacing * 0.25);
        }
    }

    #[test]
    fn a_still_press_adds_one_point() {
        let mut points = vec![Vec2::new(5.0, 5.0)];
        assert!(!push_drag_point(&mut points, Vec2::new(5.0, 5.0), 0.0));
        assert!(!push_drag_point(
            &mut points,
            Vec2::new(6.0, 5.0),
            drag_spacing(4.0)
        ));
        assert_eq!(points.len(), 1);
        // A wide river spaces its points further apart.
        assert!(drag_spacing(20.0) > drag_spacing(4.0));
    }
}
