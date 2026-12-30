//! The 3D view: camera controls, sculpting, and showing the rendered image.

use crate::app::{EditorApp, PlantStroke, Stroke, Tool};
use crate::help::Note;
use crate::history::Snapshot;
use crate::material_uses::character_key;
use crate::settings::WeatherView;
use crate::terrain_tools::Preview;
use eframe::egui::{self, Key, PointerButton, RichText, Sense};
use tf_budget::{Part, UploadPart};
use tf_core::glam::{Vec2, Vec3};
use tf_render::{FrameSettings, Precipitation, ViewportRenderer};
use tf_terrain::{BrushMode, Ramp, TerrainPatch};
use tf_weather::WeatherState;

const LOOK_RADIANS_PER_POINT: f32 = 0.004;

impl EditorApp {
    pub fn viewport(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.mode == crate::layout::Mode::Effects {
            self.effects_view(ui);
            return;
        }
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        // The profiler times each part of the frame (performance_ui.rs).
        self.perf.start_frame();
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        let playing = self.playing();
        if playing {
            // Playing: the controls drive the player, and nothing is edited.
            // The game runs before the graphics card is asked for, so it also
            // runs where there is none: in the app tester and the promise
            // tests (docs/PROMISES.md), which play it as people do.
            self.play_frame(ui, &response, dt);
        }
        let Some(rs) = frame.wgpu_render_state() else {
            ui.label("The 3D view needs a graphics card driver that supports wgpu.");
            if playing {
                // Stop, Pause and the rest still work without a picture.
                self.play_strip(ui, rect);
            } else {
                // So do Apply and Cancel on a preview.
                self.preview_strip(ui, rect);
            }
            return;
        };
        let aspect = rect.width() / rect.height().max(1.0);

        if !playing {
            self.camera_input(ui, &response, dt);
            let flying = response.dragged_by(PointerButton::Secondary)
                || response.dragged_by(PointerButton::Middle);
            self.timeline_frame(ui, dt, flying);
            self.sculpt_input(ui, &response, aspect, dt);
            if matches!(
                self.mode,
                crate::layout::Mode::Model | crate::layout::Mode::Animate
            ) {
                // Animate mode picks and keys the character and objects the
                // same way Model mode changes them.
                self.model_input(ui, &response, aspect);
            } else {
                self.select_input(ui, &response, aspect);
            }
            self.scatter_input(ui, &response);
            self.library_drop_input(ui, &response, aspect);
            self.prefab_drop_input(ui, &response, aspect);
            self.plants_input(ui, &response, dt);
            self.biomes_input();
            self.water_input(ui, &response, aspect);
            self.advance_playback(ui, dt);
            self.character_input(ui, &response);
        }
        let character_placement = self.character_placement();

        // Weather moves only when allowed; otherwise its clock stands still.
        // While playing it follows play's clock, so Pause stops it too.
        let paused = self
            .play
            .session
            .as_ref()
            .is_some_and(|s| s.game.world.clock.paused);
        if self.settings.weather_moves() && !paused {
            self.weather_clock += dt;
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }

        self.perf.lap(Part::Tools);

        // Upload, render, show.
        let ppp = ui.ctx().pixels_per_point();
        let (w, h) = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let mut frame_settings = self.frame_settings(aspect);
        frame_settings.picture_height = h.max(1);
        crate::mcp::remember_window_gpu(&rs.device, &rs.queue);
        self.upload_scene(&rs.device, &rs.queue, &frame_settings, character_placement);
        let renderer = self.renderer.as_mut().expect("made by upload_scene");
        if renderer.resize(&rs.device, w, h) {
            let view = renderer.color_view().expect("just resized");
            let mut egui_renderer = rs.renderer.write();
            match self.texture {
                Some(id) => egui_renderer.update_egui_texture_from_wgpu_texture(
                    &rs.device,
                    view,
                    tf_render::wgpu::FilterMode::Linear,
                    id,
                ),
                None => {
                    self.texture = Some(egui_renderer.register_native_texture(
                        &rs.device,
                        view,
                        tf_render::wgpu::FilterMode::Linear,
                    ))
                }
            }
        }
        renderer.render(&rs.device, &rs.queue, &frame_settings);
        self.perf.lap(Part::Draw);
        // Pictures being saved are drawn after the view, into their own image.
        self.step_art_job(ui.ctx(), &rs.device, &rs.queue);
        self.perf.lap(Part::Saving);
        if let Some(id) = self.texture {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, uv, egui::Color32::WHITE);
        }
        self.draw_character_overlay(ui, rect);
        self.perf.lap(Part::Overlays);
        self.render_step(ui.ctx(), &rs.device, &rs.queue);
        self.perf.lap(Part::Saving);
        self.draw_selection(ui, rect, aspect);
        self.draw_model_overlay(ui, rect, aspect);
        self.draw_paint_overlay(ui, rect, aspect);
        self.draw_physics_overlay(ui, rect, aspect);
        self.draw_camera_markers(ui, rect, aspect);
        self.draw_player_overlay(ui, rect, aspect);
        self.shot_strip(ui, rect);

        if self.tool != Tool::Look
            && self.hover_hit.is_some()
            && self.mode != crate::layout::Mode::Model
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if playing {
            // A built game has no play strip: its screens fill the window.
            if self.game.is_none() {
                self.play_strip(ui, rect);
            } else {
                self.game_ui_play_draw(ui, rect);
            }
        } else {
            self.preview_strip(ui, rect);
        }
        self.perf.lap(Part::Overlays);

        // Budget counts (a few times a second) and the profiler's frame.
        let mut gpu = None;
        let mut drew = None;
        if let Some(r) = self.renderer.take() {
            self.count_for_budgets(&r, &frame_settings);
            gpu = r.gpu_time_ms(&rs.device);
            self.perf.gpu_timing = r.can_time_gpu();
            let d = r.last_drawn();
            drew = Some((d.draw_calls, d.triangles));
            self.renderer = Some(r);
        }
        self.perf
            .end_frame(frame.info().cpu_usage, gpu, playing, drew);
    }

    /// A one-row strip on top of the 3D view while a preview is shown:
    /// what will change, and Apply / Cancel.
    fn preview_strip(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let Some(preview) = &self.preview else { return };
        let strip = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 40.0));
        let fill = ui.visuals().panel_fill;
        ui.painter().rect_filled(strip, 0.0, fill);
        let summary = preview.summary.clone();
        let from_ramp = preview.from_ramp;
        let tints = preview.heights.is_some() || preview.paint.is_some();
        let (mut apply, mut cancel) = (false, false);
        ui.scope_builder(egui::UiBuilder::new().max_rect(strip.shrink2(egui::vec2(10.0, 6.0))), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new("Preview").strong());
                if from_ramp {
                    ui.label(format!("{summary} Click to build it, or press Esc to cancel. You can undo this."));
                } else {
                    apply = ui
                        .button("Apply")
                        .note("Makes the change. Key: Enter. You can undo it with Ctrl+Z.")
                        .clicked();
                    cancel = ui
                        .button("Cancel")
                        .note("Drops the preview. Nothing changes. Key: Esc.")
                        .clicked();
                    let blue = if tints { " Blue shows what changes." } else { "" };
                    ui.label(format!("{summary}{blue} You can undo this."));
                }
            });
        });
        if apply {
            self.apply_preview();
        } else if cancel {
            self.cancel_preview();
        }
    }

    fn camera_input(&mut self, ui: &egui::Ui, response: &egui::Response, dt: f32) {
        let flying = response.dragged_by(PointerButton::Secondary);
        if flying {
            let d = response.drag_delta() * LOOK_RADIANS_PER_POINT * self.settings.look_speed;
            let dy = if self.settings.invert_y { -d.y } else { d.y };
            self.camera.look(Vec2::new(d.x, dy));
            let mut input = Vec3::ZERO;
            ui.input(|i| {
                let key = |k| if i.key_down(k) { 1.0 } else { 0.0 };
                input.x = key(Key::D) - key(Key::A);
                input.y = key(Key::E) - key(Key::Q);
                input.z = key(Key::W) - key(Key::S);
                if i.modifiers.shift {
                    input *= 3.0;
                }
            });
            if input != Vec3::ZERO {
                self.camera.fly(input, dt);
            }
            ui.ctx().request_repaint(); // keep moving while keys are held
        }
        // In Model mode the wheel and middle drag scale with how far away
        // the models are, so a 1 m prop is as easy to work on as a hill.
        let model_dist = (self.mode == crate::layout::Mode::Model)
            .then(|| self.model_view_distance())
            .flatten();
        if response.dragged_by(PointerButton::Middle) {
            let d = response.drag_delta();
            let scale = model_dist.map_or(self.camera.speed * 0.01, |dist| dist * 0.0015);
            self.camera.pan(Vec2::new(-d.x, d.y) * scale);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                if flying {
                    // Unreal-style: the wheel changes fly speed while looking.
                    self.camera.speed =
                        (self.camera.speed * 1.1f32.powf(scroll / 50.0)).clamp(2.0, 500.0);
                } else if let Some(dist) = model_dist {
                    // Each wheel step goes about 15% of the way to the models.
                    let step = dist * (1.0 - 0.85f32.powf(scroll / 50.0));
                    self.camera.dolly(step.min(dist - 0.05));
                } else {
                    self.camera.dolly(scroll * 0.02 * self.camera.speed);
                }
            }
        }
    }

    fn sculpt_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32, dt: f32) {
        let rect = response.rect;
        self.hover_hit = response.hover_pos().and_then(|p| {
            let uv = Vec2::new(
                (p.x - rect.min.x) / rect.width(),
                (p.y - rect.min.y) / rect.height(),
            );
            let ray = self.camera.screen_ray(uv, aspect);
            self.terrain.raycast(&ray, self.camera.far)
        });

        if self.tool == Tool::Sculpt && self.brush.mode == BrushMode::Ramp {
            self.finish_stroke();
            self.ramp_input(response);
            return;
        }
        // While a preview waits for Apply or Cancel, brushes do nothing, so
        // the preview always shows exactly what Apply will do.
        let blocked = self.preview.is_some();
        let painting = matches!(self.tool, Tool::Sculpt | Tool::Paint)
            && !blocked
            && !self.select.pasting
            && response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_down() && !i.pointer.secondary_down());
        if !painting {
            self.finish_stroke();
            let water_tool = matches!(self.tool, Tool::Lake | Tool::River | Tool::Ripple);
            if blocked
                && response.clicked_by(PointerButton::Primary)
                && self.tool != Tool::Look
                && !water_tool
            {
                self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            }
            return;
        }
        let Some(hit) = self.hover_hit else { return };
        let center = Vec2::new(hit.x, hit.z);
        let shift = ui.input(|i| i.modifiers.shift);

        self.stroke_frame(center, hit.y, shift, dt);
        ui.ctx().request_repaint();
    }

    /// One frame of a sculpt or paint stroke at world (x, z) `center`. `hit_y`
    /// is the ground height there (Flatten's target on a stroke's first frame).
    /// `shift` swaps Raise and Lower, or removes paint. True if the terrain changed.
    pub(crate) fn stroke_frame(&mut self, center: Vec2, hit_y: f32, shift: bool, dt: f32) -> bool {
        let area = if self.tool == Tool::Paint {
            let mut brush = self.paint_brush;
            brush.layer = brush.layer.min(self.paint.layers().len() - 1);
            brush.erase = shift;
            if self.stroke.is_none() {
                let name = &self.paint.layers()[brush.layer].name;
                let label = match brush.kind {
                    tf_terrain::PaintKind::Blend => "Blended ground layers".to_string(),
                    _ if brush.removes() => format!("Removed {name}"),
                    tf_terrain::PaintKind::Patches => format!("Painted {name} in patches"),
                    tf_terrain::PaintKind::Speckles => format!("Painted {name} in spots"),
                    _ => format!("Painted {name}"),
                };
                self.stroke = Some(Stroke {
                    patch: TerrainPatch::new(&self.terrain, &self.paint),
                    flatten_to: 0.0,
                    label,
                    changed: false,
                });
            }
            // Keep the paint of the chunks under the brush before it changes.
            if let (Some(stroke), Some(rect)) = (
                self.stroke.as_mut(),
                self.terrain.points_in_circle(center, brush.radius),
            ) {
                stroke.patch.capture_paint(&self.paint, rect);
            }
            self.paint.paint_on(
                &brush,
                Some(&self.terrain),
                center,
                dt,
                self.terrain.spacing(),
            )
        } else {
            let mut brush = self.brush;
            if shift {
                brush.mode = match brush.mode {
                    BrushMode::Raise => BrushMode::Lower,
                    BrushMode::Lower => BrushMode::Raise,
                    other => other,
                };
            }
            if self.stroke.is_none() {
                self.stroke = Some(Stroke {
                    patch: TerrainPatch::new(&self.terrain, &self.paint),
                    flatten_to: hit_y,
                    label: brush.mode.history_label().into(),
                    changed: false,
                });
            }
            let reach = brush.changed_area(&self.terrain, center);
            let flatten_to = match (self.stroke.as_mut(), reach) {
                (Some(stroke), Some(rect)) => {
                    // Keep the heights the brush may change before it does.
                    stroke.patch.capture_heights(&self.terrain, rect);
                    stroke.flatten_to
                }
                (Some(stroke), None) => stroke.flatten_to,
                (None, _) => hit_y,
            };
            if brush.apply(&mut self.terrain, center, dt, flatten_to) {
                reach
            } else {
                None
            }
        };
        let Some(area) = area else { return false };
        if let Some(stroke) = &mut self.stroke {
            stroke.changed = true;
        }
        if self.tool == Tool::Sculpt {
            // Plants on the changed ground move with it.
            let (x0, z0, x1, z1) = area;
            let s = self.terrain.spacing();
            let lo = Vec2::new(x0 as f32, z0 as f32) * s;
            let hi = Vec2::new(x1 as f32, z1 as f32) * s;
            self.foliage_cache.mark_rect(lo - s, hi + s);
        }
        self.terrain_view.mark_area(area, self.tool == Tool::Paint);
        true
    }

    /// End a stroke, if one is going, and add it to the history.
    pub(crate) fn finish_stroke(&mut self) {
        if let Some(stroke) = self.stroke.take()
            && stroke.changed
        {
            self.message = format!("{}. Ctrl+Z undoes it.", stroke.label);
            let mut before = Snapshot::terrain_patch(stroke.patch);
            self.biomes_follow(&mut before);
            self.history.push(stroke.label, before);
        }
    }

    /// Ramp brush: first click sets the start, the ramp follows the mouse as
    /// a preview, the second click builds it.
    fn ramp_input(&mut self, response: &egui::Response) {
        if self.preview.as_ref().is_some_and(|p| !p.from_ramp) {
            if response.clicked_by(PointerButton::Primary) {
                self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            }
            return;
        }
        let clicked = response.clicked_by(PointerButton::Primary);
        match (self.ramp_start, self.hover_hit) {
            (None, Some(hit)) if clicked => {
                self.ramp_start = Some(hit);
                self.message =
                    "The ramp starts here. Now click where it should end. Esc cancels.".into();
            }
            (Some(_), Some(_)) if clicked && self.preview.is_some() => {
                self.ramp_start = None;
                self.apply_preview();
            }
            (Some(start), Some(end)) => {
                let ramp = Ramp {
                    start,
                    end,
                    half_width: self.brush.radius,
                    falloff: self.brush.falloff,
                };
                let mut hm = self.terrain.clone();
                ramp.apply(&mut hm);
                let lo = Vec2::new(start.x.min(end.x), start.z.min(end.z));
                let hi = Vec2::new(start.x.max(end.x), start.z.max(end.z));
                let area = self.terrain.points_in_circle(
                    (lo + hi) * 0.5,
                    (hi - lo).max_element() * 0.5 + ramp.half_width,
                );
                self.set_preview(Preview {
                    label: "Built a ramp".into(),
                    summary: format!(
                        "Ramp {:.0} m long and {:.0} m wide, {} {:.1} m ({:.1}°).",
                        ramp.length(),
                        ramp.half_width * 2.0,
                        if ramp.rise() >= 0.0 {
                            "rising"
                        } else {
                            "falling"
                        },
                        ramp.rise().abs(),
                        ramp.slope_degrees()
                    ),
                    heights: Some(hm),
                    paint: None,
                    area,
                    from_ramp: true,
                });
            }
            _ => {}
        }
    }

    fn plants_input(&mut self, ui: &egui::Ui, response: &egui::Response, dt: f32) {
        if self.tool != Tool::Plants {
            self.end_plant_stroke();
            // The Biomes tool shows its own plant ghosts while it previews.
            if (self.tool != Tool::Biomes || self.biomes.pending.is_none())
                && self.plant_preview.take().is_some()
            {
                self.plant_preview_dirty = true;
            }
            return;
        }
        let shift = ui.input(|i| i.modifiers.shift);
        let painting = response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_down() && !i.pointer.secondary_down());
        let center = self.hover_hit.map(|h| Vec2::new(h.x, h.z));

        // While a terrain preview waits for Apply or Cancel, painting waits too.
        let blocked = self.preview.is_some();
        if !painting || blocked {
            self.end_plant_stroke();
            if blocked && response.clicked_by(PointerButton::Primary) {
                self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            }
            // Show what the brush would do here before any change is made.
            self.plant_preview_removes = shift;
            self.plant_preview = center.map(|c| {
                tf_foliage::preview(
                    &self.foliage,
                    &self.terrain,
                    &self.plant_brush.dab(c, shift),
                )
            });
            self.plant_preview_dirty = true;
            return;
        }
        if self.plant_preview.take().is_some() {
            self.plant_preview_dirty = true;
        }
        let Some(center) = center else { return };
        let brush = self.plant_brush;
        let stroke = self.plant_stroke.get_or_insert_with(|| PlantStroke {
            record: Default::default(),
            remove: shift,
            mix_name: brush.mix_name(),
        });
        let dab = brush.dab(center, stroke.remove);
        if let Some((lo, hi)) = tf_foliage::paint(
            &mut self.foliage,
            &self.terrain,
            &dab,
            dt,
            &mut stroke.record,
        ) {
            self.foliage_cache.mark_rect(lo, hi);
        }
        ui.ctx().request_repaint();
    }

    /// Send the scene to the renderer as it changed: models, water, the
    /// ground, objects, materials, the character and plants. The view does
    /// this every frame; the MCP connector's pictures do it with no window.
    pub(crate) fn upload_scene(
        &mut self,
        device: &tf_render::wgpu::Device,
        queue: &tf_render::wgpu::Queue,
        frame_settings: &FrameSettings,
        character_placement: tf_core::glam::Mat4,
    ) {
        if self.renderer.is_none() {
            self.renderer = Some(ViewportRenderer::new(device));
        }
        self.paint_frame(device, queue);
        self.upload_models(device);
        self.perf.lap_upload(UploadPart::Models);
        let (terrain_moved, paint_moved) = self.terrain_view.take_changes();
        if let Some(mut r) = self.renderer.take() {
            self.upload_water(&mut r, device, queue, terrain_moved);
            self.perf.lap_upload(UploadPart::Water);
            self.sync_terrain(&mut r, device, queue, frame_settings);
            self.perf.lap_upload(UploadPart::Ground);
            self.renderer = Some(r);
        }
        self.sync_group_hiding();
        let renderer = self
            .renderer
            .get_or_insert_with(|| ViewportRenderer::new(device));
        // Objects stand on the ground that is shown, so they follow a preview too.
        let ground = match &self.preview {
            Some(p) => p.heights.as_ref().unwrap_or(&self.terrain),
            None => &self.terrain,
        };
        self.scatter
            .upload(renderer, device, queue, ground, terrain_moved);
        self.perf.lap_upload(UploadPart::Objects);
        let problems =
            self.materials
                .upload_to_objects(&self.scatter.library, renderer, device, queue);
        self.notices.extend(problems);
        self.perf.lap_upload(UploadPart::Materials);
        let mut problems = Vec::new();
        let character_material = match &self.chars.doc.character {
            Some(ch) => {
                let what = ch.name.clone();
                self.materials
                    .scene_for(&character_key(&what), &what, &mut problems)
            }
            None => None,
        };
        if let Some(problem) = self.chars.upload(
            renderer,
            character_placement,
            device,
            queue,
            character_material,
        ) {
            problems.push(problem);
        }
        self.perf.lap_upload(UploadPart::Character);
        let paint = crate::terrain_tools::shown(&self.terrain, &self.paint, &self.preview).1;
        problems.extend(
            self.materials
                .upload_ground(paint, renderer, device, queue, paint_moved),
        );
        self.notices.extend(problems);
        self.perf.lap_upload(UploadPart::Materials);
        // Plants stand on the shown ground too.
        if self.foliage_cache.rebuild(&self.foliage, ground) {
            let (plants, ranges) = self.foliage_cache.gather();
            renderer.set_plants(device, queue, &plants, &ranges);
        }
        if std::mem::take(&mut self.plant_preview_dirty) {
            let preview = self
                .plant_preview
                .as_ref()
                .map(|p| (&p.plants[..], &p.ranges));
            renderer.set_plant_preview(device, queue, preview);
        }
        self.perf.lap_upload(UploadPart::Plants);
    }

    pub(crate) fn frame_settings(&self, aspect: f32) -> FrameSettings {
        let mut f = self.scene_frame(
            &self.camera,
            &self.shown_weather(),
            self.shown_clock(),
            aspect,
            true,
        );
        if let Some(s) = &self.play.session {
            sun_light(&mut f.weather.light_color, s.game.looks());
        }
        f
    }

    /// What the renderer needs to draw the scene from `camera` with
    /// `weather` at `clock` seconds. `overlays`: brush rings, markers and
    /// the grid, and the view setting that hides rain and snow (all off for
    /// render out, so a movie always shows the weather).
    pub fn scene_frame(
        &self,
        camera: &tf_core::FlyCamera,
        weather: &tf_weather::WeatherSettings,
        clock: f32,
        aspect: f32,
        overlays: bool,
    ) -> FrameSettings {
        let weather = WeatherState::compute(weather, clock);
        let (_, max_h) = self.terrain.range();
        // Render out always uses the scene's own look, never a preview.
        let look = if overlays {
            self.shown_look()
        } else {
            self.look.clone()
        };
        FrameSettings {
            view_proj: camera.view_projection(aspect),
            camera_pos: camera.position,
            weather: weather.uniforms(),
            precipitation: match self.settings.weather_view {
                WeatherView::Hidden if overlays => Precipitation::Hidden,
                _ => Precipitation::Shown,
            },
            brush: self
                .hover_hit
                .filter(|_| overlays)
                .and_then(|h| match self.tool {
                    Tool::Look
                    | Tool::Markers
                    | Tool::AddJoints
                    | Tool::Pose
                    | Tool::Select
                    | Tool::Lake
                    | Tool::Ripple
                    | Tool::Move
                    | Tool::Turn
                    | Tool::Resize
                    | Tool::Transform
                    | Tool::Knife
                    | Tool::PaintTexture
                    | Tool::Prepare
                    | Tool::Biomes
                    | Tool::TerrainGraph
                    | Tool::RenderImages => None,
                    Tool::River => Some((h.x, h.z, self.water.river_width * 0.5)),
                    Tool::Sculpt => Some((h.x, h.z, self.brush.radius)),
                    Tool::Paint => Some((h.x, h.z, self.paint_brush.radius)),
                    Tool::Scatter | Tool::Erase => Some((h.x, h.z, self.scatter.brush.radius)),
                    Tool::Plants => Some((h.x, h.z, self.plant_brush.radius)),
                }),
            plant_preview_removes: overlays && self.plant_preview_removes,
            marker: match self.tool {
                _ if !overlays => None,
                Tool::River => self
                    .water
                    .river_points
                    .last()
                    .map(|p| (p.x, p.y, self.water.river_width * 0.5)),
                _ => self
                    .ramp_start
                    .filter(|_| self.tool == Tool::Sculpt)
                    .map(|s| (s.x, s.z, self.brush.radius)),
            },
            grid_spacing: if overlays && self.settings.show_grid {
                10.0
            } else {
                0.0
            },
            max_height: max_h.max(1.0),
            look: look.uniforms(1080),
            look_overlay: look.needs_overlay(),
            fov_y: camera.fov_y,
            // Callers that know the picture size set it.
            picture_height: 0,
        }
    }
}

/// Set sun colour and Set sun brightness, over the weather's sunlight.
fn sun_light(light: &mut [f32; 4], looks: &tf_logic::Looks) {
    if let Some(c) = looks.sun_colour {
        // Keep the weather's strength, so a colour alone doesn't brighten night.
        let strength = light[..3].iter().copied().fold(0.0f32, f32::max);
        light[..3].copy_from_slice(&c.map(|x| x * strength));
    }
    if let Some(b) = looks.sun_brightness {
        light[..3].iter_mut().for_each(|x| *x *= b);
    }
}
