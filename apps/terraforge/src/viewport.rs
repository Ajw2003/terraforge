//! The 3D view: camera controls, sculpting, and showing the rendered image.

use crate::app::{EditorApp, Stroke, Tool};
use eframe::egui::{self, Key, PointerButton, Sense};
use tf_core::glam::{Vec2, Vec3};
use tf_render::{FrameSettings, ViewportRenderer};
use tf_terrain::BrushMode;

const LOOK_RADIANS_PER_POINT: f32 = 0.004;

impl EditorApp {
    pub fn viewport(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let Some(rs) = frame.wgpu_render_state() else {
            ui.label("The 3D view needs a graphics card driver that supports wgpu.");
            return;
        };
        let aspect = rect.width() / rect.height().max(1.0);
        let dt = ui.input(|i| i.stable_dt).min(0.1);

        self.camera_input(ui, &response, dt);
        self.hover_hit = response.hover_pos().and_then(|p| {
            let uv = Vec2::new(
                (p.x - rect.min.x) / rect.width(),
                (p.y - rect.min.y) / rect.height(),
            );
            let ray = self.camera.screen_ray(uv, aspect);
            self.terrain.raycast(&ray, self.camera.far)
        });
        self.select_input(ui, &response, aspect);
        self.sculpt_input(ui, &response, dt);

        // Upload, render, show.
        let frame_settings = self.frame_settings(aspect);
        let renderer = self
            .renderer
            .get_or_insert_with(|| ViewportRenderer::new(&rs.device));
        if std::mem::take(&mut self.mesh_rebuild) {
            renderer.set_terrain(&rs.device, &self.mesh);
            self.vertices_dirty = false;
        } else if std::mem::take(&mut self.vertices_dirty) {
            renderer.update_terrain_vertices(&rs.queue, &self.mesh.vertices);
        }
        let ppp = ui.ctx().pixels_per_point();
        let (w, h) = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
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
        if let Some(id) = self.texture {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, uv, egui::Color32::WHITE);
        }
        self.draw_selection(ui, rect, aspect);

        if self.tool == Tool::Sculpt && self.hover_hit.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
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
        if response.dragged_by(PointerButton::Middle) {
            let d = response.drag_delta();
            let scale = self.camera.speed * 0.01;
            self.camera.pan(Vec2::new(-d.x, d.y) * scale);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                if flying {
                    // Unreal-style: the wheel changes fly speed while looking.
                    self.camera.speed =
                        (self.camera.speed * 1.1f32.powf(scroll / 50.0)).clamp(2.0, 500.0);
                } else {
                    self.camera.dolly(scroll * 0.02 * self.camera.speed);
                }
            }
        }
    }

    fn sculpt_input(&mut self, ui: &egui::Ui, response: &egui::Response, dt: f32) {
        let painting = self.tool == Tool::Sculpt
            && !self.select.pasting
            && response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_down() && !i.pointer.secondary_down());

        if !painting {
            if let Some(stroke) = self.stroke.take()
                && stroke.changed
            {
                self.history.push(
                    stroke.label,
                    crate::history::Snapshot::Terrain(stroke.before),
                );
                self.message = format!("{}. Ctrl+Z undoes it.", stroke.label);
            }
            return;
        }
        let Some(hit) = self.hover_hit else { return };

        let mut brush = self.brush;
        if ui.input(|i| i.modifiers.shift) {
            brush.mode = match brush.mode {
                BrushMode::Raise => BrushMode::Lower,
                BrushMode::Lower => BrushMode::Raise,
                other => other,
            };
        }
        let stroke = self.stroke.get_or_insert_with(|| Stroke {
            before: self.terrain.clone(),
            flatten_to: hit.y,
            label: match brush.mode {
                BrushMode::Raise => "Raised ground",
                BrushMode::Lower => "Lowered ground",
                BrushMode::Smooth => "Smoothed ground",
                BrushMode::Flatten => "Flattened ground",
            },
            changed: false,
        });
        if brush.apply(
            &mut self.terrain,
            Vec2::new(hit.x, hit.z),
            dt,
            stroke.flatten_to,
        ) {
            stroke.changed = true;
            tf_terrain::update_vertices(&self.terrain, &mut self.mesh.vertices);
            self.vertices_dirty = true;
        }
        ui.ctx().request_repaint();
    }

    fn frame_settings(&self, aspect: f32) -> FrameSettings {
        let elev = self.env.sun_height.to_radians();
        let turn = self.env.sun_turn.to_radians();
        let sun_dir = Vec3::new(elev.cos() * turn.sin(), elev.sin(), elev.cos() * turn.cos());
        // Low sun: warmer light and a warmer horizon.
        let low = 1.0 - (self.env.sun_height / 45.0).clamp(0.0, 1.0);
        let sun_color = Vec3::new(1.0, 0.96, 0.9).lerp(Vec3::new(1.0, 0.7, 0.45), low) * 1.1;
        let horizon = Vec3::new(0.72, 0.79, 0.86).lerp(Vec3::new(0.88, 0.70, 0.55), low);
        let sky_top = Vec3::new(0.30, 0.50, 0.78).lerp(Vec3::new(0.32, 0.40, 0.62), low);
        let (_, max_h) = self.terrain.range();
        FrameSettings {
            view_proj: self.camera.view_projection(aspect),
            camera_pos: self.camera.position,
            sun_dir,
            sun_color,
            horizon_color: horizon,
            sky_top_color: sky_top,
            fog_density: self.env.haze * self.env.haze * 0.01,
            brush: (self.tool == Tool::Sculpt)
                .then_some(self.hover_hit)
                .flatten()
                .map(|h| (h.x, h.z, self.brush.radius)),
            grid_spacing: if self.settings.show_grid { 10.0 } else { 0.0 },
            max_height: max_h.max(1.0),
        }
    }
}
