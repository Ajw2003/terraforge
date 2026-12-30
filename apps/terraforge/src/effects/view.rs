//! The Effects stage: a small set with water, drawn with egui shapes, where
//! the effect plays. It does not use the 3D terrain view, so effects are
//! seen on their own, like a turntable.

use super::Orbit;
use crate::app::EditorApp;
use crate::help::Note;
use eframe::egui::{self, Color32, Mesh, PointerButton, Pos2, Rect, Sense, Shape, Stroke};
use tf_core::glam::{Mat4, Quat, Vec3};
use tf_fx::art::{Image, Shape3d};
use tf_fx::{Blend, Colour, Effect, Facing, Look, Motion, Particle, Picture, Sim, Sprite};

/// Where the stage's light comes from (for shape particles).
const LIGHT: Vec3 = Vec3::new(0.4, 0.8, 0.45);
const PAPER: Color32 = Color32::from_rgb(0xF1, 0xEA, 0xDA);
const PAPER_LINE: Color32 = Color32::from_rgb(0xD9, 0xCF, 0xBB);

/// Points on the stage to points on the screen.
pub struct Projector {
    view_proj: Mat4,
    rect: Rect,
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// Added to every point first: where a played effect stands in the world.
    offset: Vec3,
}

impl Projector {
    pub fn new(orbit: &Orbit, rect: Rect) -> Self {
        let cam = orbit.camera();
        let aspect = rect.width() / rect.height().max(1.0);
        Self {
            view_proj: cam.view_projection(aspect),
            rect,
            eye: cam.position,
            right: cam.right(),
            up: cam.up(),
            offset: Vec3::ZERO,
        }
    }

    /// Through a play camera, for an effect standing at `at`: its points are
    /// moved there, and the eye is seen from the effect's own place.
    pub fn for_play(cam: &tf_core::FlyCamera, rect: Rect, at: Vec3) -> Self {
        let aspect = rect.width() / rect.height().max(1.0);
        Self {
            view_proj: cam.view_projection(aspect),
            rect,
            eye: cam.position - at,
            right: cam.right(),
            up: cam.up(),
            offset: at,
        }
    }

    pub fn to_screen(&self, p: Vec3) -> Option<Pos2> {
        let c = self.view_proj * (p + self.offset).extend(1.0);
        if c.w <= 0.05 {
            return None;
        }
        let n = c.truncate() / c.w;
        Some(egui::pos2(
            self.rect.min.x + (n.x * 0.5 + 0.5) * self.rect.width(),
            self.rect.min.y + (0.5 - n.y * 0.5) * self.rect.height(),
        ))
    }
}

/// sRGB colour with opacity to what egui draws. Glow adds light: egui
/// treats alpha 0 with colour as adding.
fn colour32(c: Colour, blend: Blend) -> Color32 {
    let a = c[3].clamp(0.0, 1.0);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    match blend {
        Blend::Normal => {
            Color32::from_rgba_unmultiplied(byte(c[0]), byte(c[1]), byte(c[2]), byte(a))
        }
        Blend::Glow => {
            Color32::from_rgba_premultiplied(byte(c[0] * a), byte(c[1] * a), byte(c[2] * a), 0)
        }
    }
}

fn to_colour_image(img: &Image) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.rgba)
}

/// One thing to draw, kept so everything can be sorted back to front.
struct Item<'a> {
    depth: f32,
    particle: &'a Particle,
}

impl EditorApp {
    /// The stage, in place of the 3D view, while in Effects mode.
    pub fn effects_view(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        self.orbit_input(ui, &response);
        self.advance_effect(ui.ctx(), dt);

        let painter = ui.painter_at(rect);
        let paper = self.fx.shown().preview.paper;
        let backdrop = if paper {
            PAPER
        } else {
            ui.visuals().extreme_bg_color
        };
        painter.rect_filled(rect, 0.0, backdrop);
        let proj = Projector::new(&self.fx.orbit, rect);
        let grid = ui.visuals().widgets.noninteractive.bg_stroke.color;
        self.draw_stage(&painter, &proj, paper, grid);
        self.draw_particles(ui.ctx(), &painter, &proj);

        // What is on the stage, in a quiet corner.
        let shown = self.fx.shown();
        let count = self.fx.sim.particles.len();
        let mut note = format!("{count} particles   {:.1} s", self.fx.sim.time);
        if self.settings.reduce_motion && !self.fx.playing {
            note += "   Reduce motion is on: press Play the effect to see it move";
        } else if !self.fx.playing {
            note += "   Paused";
        }
        if shown.emitters.iter().any(|e| !e.look.material.is_empty()) {
            note += "   Materials show in Unity only";
        }
        let weak = if paper {
            Color32::from_rgb(0x6A, 0x63, 0x58)
        } else {
            ui.visuals().weak_text_color()
        };
        painter.text(
            rect.left_bottom() + egui::vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            note,
            egui::FontId::proportional(13.0),
            weak,
        );
        self.effect_preview_strip(ui, rect);
    }

    fn orbit_input(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let o = &mut self.fx.orbit;
        let speed = 0.008 * self.settings.look_speed;
        if response.dragged_by(PointerButton::Primary)
            || response.dragged_by(PointerButton::Secondary)
        {
            let d = response.drag_delta();
            let dy = if self.settings.invert_y { -d.y } else { d.y };
            o.yaw -= d.x * speed;
            o.pitch = (o.pitch + dy * speed).clamp(-0.2, 1.45);
        }
        if response.dragged_by(PointerButton::Middle) {
            let cam = o.camera();
            let d = response.drag_delta() * o.distance * 0.0015;
            o.target += -cam.right() * d.x + cam.up() * d.y;
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                o.distance = (o.distance * (-scroll * 0.002).exp()).clamp(1.0, 80.0);
            }
        }
    }

    /// Water or ground, a grid and the skipping stone.
    fn draw_stage(&self, painter: &egui::Painter, proj: &Projector, paper: bool, grid: Color32) {
        let half = 5.0;
        let line = if paper { PAPER_LINE } else { grid };
        if self.fx.water {
            // In small squares, so the part behind the camera can be left out.
            let fill = if paper {
                Color32::from_rgba_unmultiplied(0x8F, 0xAE, 0xC2, 110)
            } else {
                Color32::from_rgba_unmultiplied(0x3A, 0x6A, 0x88, 70)
            };
            let mut mesh = Mesh::default();
            let cells = 20;
            let step = half * 2.0 / cells as f32;
            for i in 0..cells {
                for j in 0..cells {
                    let x = -half + i as f32 * step;
                    let z = -half + j as f32 * step;
                    let corners = [
                        Vec3::new(x, 0.0, z),
                        Vec3::new(x + step, 0.0, z),
                        Vec3::new(x + step, 0.0, z + step),
                        Vec3::new(x, 0.0, z + step),
                    ];
                    let pts: Option<Vec<Pos2>> =
                        corners.iter().map(|&c| proj.to_screen(c)).collect();
                    let Some(pts) = pts else { continue };
                    let base = mesh.vertices.len() as u32;
                    for p in pts {
                        mesh.colored_vertex(p, fill);
                    }
                    mesh.add_triangle(base, base + 1, base + 2);
                    mesh.add_triangle(base, base + 2, base + 3);
                }
            }
            painter.add(Shape::mesh(mesh));
        }
        if self.settings.show_grid {
            let stroke = Stroke::new(1.0, line.gamma_multiply(0.7));
            for i in -5..=5 {
                let f = i as f32;
                for (a, b) in [
                    (Vec3::new(f, 0.0, -half), Vec3::new(f, 0.0, half)),
                    (Vec3::new(-half, 0.0, f), Vec3::new(half, 0.0, f)),
                ] {
                    if let (Some(a), Some(b)) = (proj.to_screen(a), proj.to_screen(b)) {
                        painter.line_segment([a, b], stroke);
                    }
                }
            }
        }
        // Ripples the effect asked the water for.
        let now = self.fx.sim.time;
        for &(at, radius, born) in &self.fx.ripples {
            let age = ((now - born) / super::RIPPLE_SHOWN).clamp(0.0, 1.0);
            let r = radius * (0.3 + 0.7 * age);
            let pts: Vec<Pos2> = (0..32)
                .filter_map(|k| {
                    let a = k as f32 / 32.0 * std::f32::consts::TAU;
                    proj.to_screen(at + Vec3::new(r * a.cos(), 0.0, r * a.sin()))
                })
                .collect();
            let c = if paper {
                Color32::from_rgb(0x3A, 0x3F, 0x4F)
            } else {
                Color32::from_rgb(0xC8, 0xE4, 0xF4)
            };
            painter.add(Shape::closed_line(
                pts,
                Stroke::new(1.5, c.gamma_multiply(1.0 - age)),
            ));
        }
        // The stone that carries a skipping effect.
        if self.fx.shown().preview.motion == Motion::Skip
            && let Some(p) = proj.to_screen(self.fx.sim.origin())
        {
            let size = 0.12 * 600.0 / proj.eye.distance(self.fx.sim.origin()).max(0.5);
            painter.add(Shape::ellipse_filled(
                p,
                egui::vec2(size * 1.3, size * 0.7),
                Color32::from_rgb(0x55, 0x58, 0x5E),
            ));
        }
    }

    /// The texture for a sprite picture, loaded once.
    fn sprite_texture(&mut self, ctx: &egui::Context, picture: &Picture) -> egui::TextureId {
        let key = match picture {
            Picture::Builtin(s) => s.file_stem().to_string(),
            Picture::File(path) => path.clone(),
        };
        if let Some(t) = self.fx.textures.get(&key) {
            return t.id();
        }
        let image = match picture {
            Picture::Builtin(s) => s.image(),
            Picture::File(path) => match tf_fx::art::read_png(std::path::Path::new(path)) {
                Ok(img) => img,
                Err(e) => {
                    if !self.fx.missing_pictures.contains(path) {
                        self.fx.missing_pictures.push(path.clone());
                        self.notices.push(format!(
                            "Could not read the picture {path} ({e}). The preview shows a soft dot instead."
                        ));
                    }
                    Sprite::SoftDot.image()
                }
            },
        };
        let handle = ctx.load_texture(
            format!("fx_{key}"),
            to_colour_image(&image),
            egui::TextureOptions::LINEAR,
        );
        let id = handle.id();
        self.fx.textures.insert(key, handle);
        id
    }

    fn draw_particles(&mut self, ctx: &egui::Context, painter: &egui::Painter, proj: &Projector) {
        let effect = self.fx.shown().clone();
        let sim = std::mem::replace(&mut self.fx.sim, Sim::new(&effect, &tf_fx::Env::calm()));
        self.draw_effect(ctx, painter, proj, &effect, &sim);
        self.fx.sim = sim;
    }

    /// One running effect's particles, through `proj`.
    pub fn draw_effect(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        proj: &Projector,
        effect: &Effect,
        sim: &Sim,
    ) {
        // Textures first, so the drawing below only borrows.
        let mut textures = Vec::with_capacity(effect.emitters.len());
        for e in &effect.emitters {
            textures.push(match &e.look.kind {
                Look::Sprite(sheet) => Some(self.sprite_texture(ctx, &sheet.picture)),
                Look::Mesh(_) => None,
            });
        }
        let shapes: Vec<Option<Shape3d>> = effect
            .emitters
            .iter()
            .map(|e| match e.look.kind {
                Look::Mesh(m) => Some(m.shape()),
                Look::Sprite(_) => None,
            })
            .collect();

        let mut items: Vec<Item> = sim
            .particles
            .iter()
            .filter(|p| p.emitter < effect.emitters.len())
            .map(|p| Item {
                depth: sim.world_pos(effect, p).distance_squared(proj.eye),
                particle: p,
            })
            .collect();
        items.sort_by(|a, b| b.depth.total_cmp(&a.depth));

        // Trails go under the particles.
        for it in &items {
            draw_trail(painter, proj, effect, sim, it.particle);
        }

        let mut mesh = Mesh::default();
        for it in &items {
            let p = it.particle;
            let e = &effect.emitters[p.emitter];
            let tex = textures[p.emitter];
            let want = tex.unwrap_or(egui::TextureId::default());
            if mesh.texture_id != want && !mesh.is_empty() {
                painter.add(Shape::mesh(std::mem::take(&mut mesh)));
            }
            mesh.texture_id = want;
            let (colour, size) = sim.look_of(effect, p);
            let colour = colour32(colour, e.look.blend);
            let pos = sim.world_pos(effect, p);
            match (&e.look.kind, &shapes[p.emitter]) {
                (Look::Sprite(sheet), _) => {
                    let frame = sheet.frame_at(p.t(), p.pick);
                    let cols = sheet.columns.max(1);
                    let rows = sheet.rows.max(1);
                    let (cx, cy) = ((frame % cols) as f32, (frame / cols) as f32);
                    let uv = Rect::from_min_max(
                        egui::pos2(cx / cols as f32, cy / rows as f32),
                        egui::pos2((cx + 1.0) / cols as f32, (cy + 1.0) / rows as f32),
                    );
                    let half = size * 0.5;
                    let (ax, ay) = sprite_axes(e.look.facing, e.look.stretch, p, proj);
                    let spin = Quat::from_axis_angle(
                        ax.cross(ay).normalize_or_zero(),
                        p.rotation.to_radians(),
                    );
                    let (ax, ay) = if e.look.facing == Facing::AlongMotion {
                        (ax, ay)
                    } else {
                        (spin * ax, spin * ay)
                    };
                    let len = if e.look.facing == Facing::AlongMotion {
                        half + p.vel.length() * e.look.stretch * 0.5
                    } else {
                        half
                    };
                    let corners = [
                        pos - ax * len + ay * half,
                        pos + ax * len + ay * half,
                        pos + ax * len - ay * half,
                        pos - ax * len - ay * half,
                    ];
                    let pts: Option<Vec<Pos2>> =
                        corners.iter().map(|&c| proj.to_screen(c)).collect();
                    let Some(pts) = pts else { continue };
                    let base = mesh.vertices.len() as u32;
                    let uvs = [
                        uv.left_top(),
                        uv.right_top(),
                        uv.right_bottom(),
                        uv.left_bottom(),
                    ];
                    for (pt, uv) in pts.into_iter().zip(uvs) {
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos: pt,
                            uv,
                            color: colour,
                        });
                    }
                    mesh.indices
                        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                }
                (Look::Mesh(_), Some(shape)) => {
                    let turn = Quat::from_axis_angle(
                        p.axis.normalize_or(Vec3::Y),
                        p.rotation.to_radians(),
                    );
                    add_shape(&mut mesh, proj, shape, pos, turn, size, colour);
                }
                _ => {}
            }
        }
        if !mesh.is_empty() {
            painter.add(Shape::mesh(mesh));
        }
    }

    /// A strip over the stage while a preset or file is shown before use.
    fn effect_preview_strip(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(preview) = &self.fx.preview else {
            return;
        };
        let summary = preview.summary.clone();
        let can_add = preview.can_add;
        let strip = Rect::from_min_size(rect.min, egui::vec2(rect.width(), 40.0));
        ui.painter()
            .rect_filled(strip, 0.0, ui.visuals().panel_fill);
        let (mut apply, mut add, mut cancel) = (false, false, false);
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(strip.shrink2(egui::vec2(10.0, 6.0))),
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(egui::RichText::new("Preview").strong());
                    apply = ui
                        .button("Apply")
                        .note("Uses this in place of your effect. Key: Enter. You can undo it.")
                        .clicked();
                    if can_add {
                        add = ui
                            .button("Add to my effect")
                            .note(
                                "Keeps your effect and adds these emitters to it. You can undo it.",
                            )
                            .clicked();
                    }
                    cancel = ui
                        .button("Cancel")
                        .note("Drops the preview. Nothing changes. Key: Esc.")
                        .clicked();
                    ui.label(format!("{summary} You can undo this."));
                });
            },
        );
        if apply || add {
            self.apply_effect_preview(add);
        } else if cancel {
            self.cancel_effect_preview();
        }
    }
}

/// The two directions a sprite's picture spans, in the world.
fn sprite_axes(facing: Facing, stretch: f32, p: &Particle, proj: &Projector) -> (Vec3, Vec3) {
    match facing {
        Facing::Camera => (proj.right, proj.up),
        Facing::Flat => (Vec3::X, Vec3::Z),
        Facing::AlongMotion => {
            let dir = p.vel.normalize_or_zero();
            if dir == Vec3::ZERO || stretch <= 0.0 {
                return (proj.right, proj.up);
            }
            let to_eye = (proj.eye - p.pos).normalize_or(Vec3::Z);
            let side = dir.cross(to_eye).normalize_or(proj.up);
            (dir, side)
        }
    }
}

/// A particle's ribbon, as a strip from its oldest point to the particle.
fn draw_trail(painter: &egui::Painter, proj: &Projector, effect: &Effect, sim: &Sim, p: &Particle) {
    let e = &effect.emitters[p.emitter];
    let Some(trail) = &e.trail else { return };
    if p.trail.is_empty() {
        return;
    }
    let head = sim.world_pos(effect, p);
    let (_, size) = sim.look_of(effect, p);
    let width = (p.size.max(size) * trail.width).max(0.005);
    let mut points: Vec<(Vec3, f32)> = p
        .trail
        .iter()
        .map(|&(q, t)| (q, ((sim.time - t) / trail.lasts.max(0.01)).clamp(0.0, 1.0)))
        .collect();
    points.push((head, 0.0));
    let mut mesh = Mesh::default();
    for w in points.windows(2) {
        let (a, ta) = w[0];
        let (b, tb) = w[1];
        let dir = (b - a).normalize_or_zero();
        if dir == Vec3::ZERO {
            continue;
        }
        let to_eye = (proj.eye - a).normalize_or(Vec3::Z);
        let side = dir.cross(to_eye).normalize_or(Vec3::Y) * width * 0.5;
        let quad = [
            a - side * (1.0 - ta),
            a + side * (1.0 - ta),
            b + side * (1.0 - tb),
            b - side * (1.0 - tb),
        ];
        let pts: Option<Vec<Pos2>> = quad.iter().map(|&q| proj.to_screen(q)).collect();
        let Some(pts) = pts else { continue };
        let ca = colour32(trail.colour.eval(ta), e.look.blend);
        let cb = colour32(trail.colour.eval(tb), e.look.blend);
        let base = mesh.vertices.len() as u32;
        for (i, pt) in pts.into_iter().enumerate() {
            let color = if i < 2 { ca } else { cb };
            mesh.colored_vertex(pt, color);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// A small 3D shape, lit from above, with its far side left out.
fn add_shape(
    mesh: &mut Mesh,
    proj: &Projector,
    shape: &Shape3d,
    pos: Vec3,
    turn: Quat,
    size: f32,
    colour: Color32,
) {
    let world: Vec<Vec3> = shape
        .positions
        .iter()
        .map(|&v| pos + turn * (v * size))
        .collect();
    let light = LIGHT.normalize();
    for tri in &shape.triangles {
        let [a, b, c] = tri.map(|i| world[i as usize]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        if n.dot(proj.eye - a) <= 0.0 {
            continue; // faces away
        }
        let (Some(pa), Some(pb), Some(pc)) =
            (proj.to_screen(a), proj.to_screen(b), proj.to_screen(c))
        else {
            continue;
        };
        let shade = 0.45 + 0.55 * n.dot(light).max(0.0);
        let [r, g, bl, al] = colour.to_array();
        let lit = Color32::from_rgba_premultiplied(
            (r as f32 * shade) as u8,
            (g as f32 * shade) as u8,
            (bl as f32 * shade) as u8,
            al,
        );
        let base = mesh.vertices.len() as u32;
        // Shapes use no picture: the white spot of the font texture.
        for p in [pa, pb, pc] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p,
                uv: egui::epaint::WHITE_UV,
                color: lit,
            });
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glow_adds_light() {
        let c = colour32([1.0, 0.5, 0.0, 0.5], Blend::Glow);
        assert_eq!(c.a(), 0);
        assert!(c.r() > 100 && c.r() < 140);
        let n = colour32([1.0, 0.5, 0.0, 0.5], Blend::Normal);
        assert_eq!(n.a(), 128);
    }

    #[test]
    fn the_centre_of_the_stage_is_on_screen() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let proj = Projector::new(&Orbit::default(), rect);
        let p = proj.to_screen(Orbit::default().target).unwrap();
        assert!((p.x - 400.0).abs() < 1.0 && (p.y - 300.0).abs() < 1.0);
        // Behind the camera is not drawn.
        let behind = proj.eye + (proj.eye - Orbit::default().target);
        assert!(proj.to_screen(behind).is_none());
    }
}
