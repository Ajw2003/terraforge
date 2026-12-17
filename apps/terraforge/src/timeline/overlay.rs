//! What the Timeline draws on top of the 3D view: camera markers in the
//! free view, and which camera the shot view looks through.

use super::LookThrough;
use crate::app::EditorApp;
use crate::layout::Mode;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke};
use tf_core::glam::Vec3;

impl EditorApp {
    pub fn draw_camera_markers(&self, ui: &egui::Ui, rect: Rect, aspect: f32) {
        if self.mode != Mode::Animate || self.tl.look != LookThrough::FreeView {
            return;
        }
        let t = self.tl.play.time;
        let sample = self.timeline_sample(t);
        let vp = self.camera.view_projection(aspect);
        let to_screen = |p: Vec3| -> Option<Pos2> {
            let c = vp * p.extend(1.0);
            if c.w <= 1e-3 {
                return None;
            }
            let n = c.truncate() / c.w;
            if n.x.abs() > 1.2 || n.y.abs() > 1.2 {
                return None;
            }
            Some(Pos2::new(
                rect.left() + (n.x * 0.5 + 0.5) * rect.width(),
                rect.top() + (0.5 - n.y * 0.5) * rect.height(),
            ))
        };
        let painter = ui.painter_at(rect);
        let shot = sample.shot.map(|s| s.0);
        for (id, pose) in &sample.cameras {
            let Some(at) = to_screen(pose.position) else {
                continue;
            };
            let name = self
                .tl
                .seq
                .track(*id)
                .map(|t| t.name.as_str())
                .unwrap_or("Camera");
            let in_shot = shot == Some(*id);
            let colour = if in_shot {
                Color32::from_rgb(255, 210, 90)
            } else {
                Color32::from_gray(230)
            };
            painter.circle(
                at,
                6.0,
                Color32::from_black_alpha(160),
                Stroke::new(2.0, colour),
            );
            if let Some(tip) = to_screen(pose.position + pose.forward() * 4.0) {
                painter.line_segment([at, tip], Stroke::new(2.0, colour));
            }
            let label = if in_shot {
                format!("{name} (in the shot now)")
            } else {
                name.to_string()
            };
            let pos = at + egui::vec2(10.0, -10.0);
            let galley = painter.layout_no_wrap(label, FontId::proportional(13.0), colour);
            let bg = Rect::from_min_size(pos, galley.size()).expand(3.0);
            painter.rect_filled(bg, 3.0, Color32::from_black_alpha(150));
            painter.galley(pos, galley, colour);
        }
    }

    /// In shot view: which camera, and a note when the view was moved
    /// but not keyed.
    pub fn shot_strip(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if self.mode != Mode::Animate || self.tl.look != LookThrough::ShotCamera {
            return;
        }
        let t = self.tl.play.time;
        let shot = self.tl.seq.shot_camera(t);
        let name = shot
            .and_then(|id| self.tl.seq.track(id))
            .map(|t| t.name.clone());
        let painter = ui.painter_at(rect);
        let text = match &name {
            Some(n) => format!("Shot camera: {n}"),
            None => "Shot camera: none yet. Add a camera track in the Inspector.".into(),
        };
        let pos = rect.left_bottom() + egui::vec2(10.0, -10.0);
        let galley = painter.layout_no_wrap(text, FontId::proportional(14.0), Color32::WHITE);
        let bg =
            Rect::from_min_size(pos - egui::vec2(0.0, galley.size().y), galley.size()).expand(4.0);
        painter.rect_filled(bg, 3.0, Color32::from_black_alpha(160));
        painter.galley(bg.min + egui::vec2(4.0, 4.0), galley, Color32::WHITE);
        let _ = Align2::LEFT_TOP;

        if !self.tl.moved_not_keyed {
            return;
        }
        let Some(id) = shot else { return };
        let strip = Rect::from_min_size(rect.min, egui::vec2(rect.width(), 40.0));
        ui.painter()
            .rect_filled(strip, 0.0, ui.visuals().panel_fill);
        let (mut key, mut back) = (false, false);
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(strip.shrink2(egui::vec2(10.0, 6.0))),
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new("Not keyed")
                            .strong()
                            .color(ui.visuals().warn_fg_color),
                    );
                    key = ui
                        .button("Key camera")
                        .on_hover_text(
                            "Keeps this view as a key at the play head. Key: K. You can undo it.",
                        )
                        .clicked();
                    back = ui
                        .button("Back to the shot")
                        .on_hover_text("Puts the view back to what the keys say. Nothing changes.")
                        .clicked();
                    ui.label(format!(
                        "You moved {}. The movie still shows the keyed view.",
                        name.as_deref().unwrap_or("the camera")
                    ));
                });
            },
        );
        if key {
            self.key_camera(id);
        } else if back {
            self.tl.moved_not_keyed = false;
            self.tl.shot_shown = None;
        }
    }
}
