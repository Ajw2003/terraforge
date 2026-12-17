//! Model mode in the 3D view: drawing models, picking, Move, Turn, Resize
//! and the Knife.

use super::{Axis, Drag};
use crate::app::{EditorApp, Tool};
use crate::history::Snapshot;
use crate::layout::Mode;
use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Stroke};
use std::collections::BTreeSet;
use tf_core::glam::{Mat4, Quat, Vec2, Vec3};
use tf_model::ops::KnifePoint;
use tf_model::select::Element;
use tf_model::{Edge, ElementMode, Mesh, MeshSelection};
use tf_render::ModelVertex;

const PICK_RADIUS: f32 = 12.0;
const ORANGE: Color32 = Color32::from_rgb(255, 160, 40);
const ACTIVE: Color32 = Color32::from_rgb(255, 210, 120);

/// Turns world points into screen points for one frame.
pub struct Screen {
    pub view_proj: Mat4,
    pub rect: Rect,
    pub camera: Vec3,
}

impl Screen {
    pub fn project(&self, p: Vec3) -> Option<Pos2> {
        let c = self.view_proj * p.extend(1.0);
        if c.w <= 1e-5 {
            return None;
        }
        let n = c.truncate() / c.w;
        if n.z < 0.0 || n.z > 1.0 {
            return None;
        }
        Some(Pos2::new(
            self.rect.min.x + (n.x + 1.0) * 0.5 * self.rect.width(),
            self.rect.min.y + (1.0 - n.y) * 0.5 * self.rect.height(),
        ))
    }

    /// World metres per screen point at a distance from the camera.
    pub fn metres_per_point(&self, at: Vec3, fov_y: f32) -> f32 {
        let d = (at - self.camera).length().max(0.01);
        2.0 * d * (fov_y * 0.5).tan() / self.rect.height().max(1.0)
    }
}

/// Which faces point at the camera, and which points and edges can be seen.
struct Visible {
    faces: Vec<bool>,
    verts: Vec<bool>,
}

fn visible(mesh: &Mesh, world: Mat4, camera: Vec3, see_through: bool) -> Visible {
    let mut world_mesh = mesh.clone();
    world_mesh.transform(world);
    let faces: Vec<bool> = (0..mesh.faces.len() as u32)
        .map(|f| {
            see_through
                || world_mesh
                    .face_normal(f)
                    .dot(camera - world_mesh.face_center(f))
                    > 0.0
        })
        .collect();
    let mut verts = vec![see_through; mesh.positions.len()];
    let mut used = vec![false; mesh.positions.len()];
    for (fi, f) in mesh.faces.iter().enumerate() {
        for &v in &f.verts {
            used[v as usize] = true;
            if faces[fi] {
                verts[v as usize] = true;
            }
        }
    }
    for (v, u) in used.iter().enumerate() {
        if !u {
            verts[v] = true;
        }
    }
    Visible { faces, verts }
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    ((a + ab * t - p).length(), t)
}

fn ray_triangle(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 0.0).then_some(t)
}

/// Nearest face of a world-space mesh under a ray.
fn ray_face(mesh: &Mesh, o: Vec3, d: Vec3, only: Option<&[bool]>) -> Option<(u32, f32)> {
    let mut best: Option<(u32, f32)> = None;
    for fi in 0..mesh.faces.len() as u32 {
        if only.is_some_and(|v| !v[fi as usize]) {
            continue;
        }
        let f = &mesh.faces[fi as usize];
        for t in mesh.triangulate_face(fi) {
            let p = |i: usize| mesh.positions[f.verts[t[i]] as usize];
            if let Some(dist) = ray_triangle(o, d, p(0), p(1), p(2))
                && best.is_none_or(|(_, b)| dist < b)
            {
                best = Some((fi, dist));
            }
        }
    }
    best
}

impl EditorApp {
    pub(crate) fn model_screen(&self, rect: Rect, aspect: f32) -> Screen {
        Screen {
            view_proj: self.camera.view_projection(aspect),
            rect,
            camera: self.camera.position,
        }
    }

    pub(crate) fn model_ray(&self, rect: Rect, aspect: f32, at: Pos2) -> (Vec3, Vec3) {
        let uv = Vec2::new(
            (at.x - rect.min.x) / rect.width(),
            (at.y - rect.min.y) / rect.height(),
        );
        let ray = self.camera.screen_ray(uv, aspect);
        (ray.origin, ray.dir)
    }

    /// Where Look around turns about: the picked models, or all of them.
    fn model_orbit_point(&mut self) -> Option<Vec3> {
        self.model_pivot().or_else(|| {
            let meshes = self.models.world_meshes();
            super::bounds_of(meshes.iter().flat_map(|(_, m)| m.positions.iter().copied()))
                .map(|(lo, hi)| (lo + hi) * 0.5)
        })
    }

    /// How far the camera is from the models, or None with no models.
    pub fn model_view_distance(&mut self) -> Option<f32> {
        let p = self.model_orbit_point()?;
        Some((self.camera.position - p).length().max(0.1))
    }

    /// Mouse work in the 3D view while in Model mode.
    pub fn model_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        self.models.view_aspect = aspect;
        if self.mode != Mode::Model {
            self.models.drag = None;
            self.models.box_from = None;
            return;
        }
        // Look around: left drag turns the camera around the picked models.
        if self.tool == Tool::Look && response.dragged_by(PointerButton::Primary) {
            if let Some(pivot) = self.model_orbit_point() {
                let d = response.drag_delta() * 0.006 * self.settings.look_speed;
                let dist = (self.camera.position - pivot).length();
                self.camera.look(Vec2::new(d.x, d.y));
                self.camera.position = pivot - self.camera.forward() * dist;
            }
            return;
        }
        if self.models.pending.is_some() {
            if response.clicked_by(PointerButton::Primary) && self.tool != Tool::Look {
                self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            }
            return;
        }
        match self.tool {
            Tool::Select => self.model_pick_input(ui, response, aspect),
            Tool::Move | Tool::Turn | Tool::Resize => self.model_drag_input(response, aspect),
            Tool::Knife => self.knife_input(response, aspect),
            Tool::PaintTexture => self.paint_input(ui, response, aspect),
            _ => {}
        }
    }

    fn model_pick_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        let rect = response.rect;
        let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
        if response.drag_started_by(PointerButton::Primary) {
            self.models.box_from = ui.input(|i| i.pointer.press_origin());
        }
        if response.drag_stopped_by(PointerButton::Primary)
            && let (Some(from), Some(to)) =
                (self.models.box_from.take(), response.interact_pointer_pos())
        {
            let area = Rect::from_two_pos(from, to);
            self.box_pick(area, rect, aspect, shift, ctrl);
        } else if response.clicked_by(PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
        {
            self.click_pick(at, rect, aspect, shift);
        }
    }

    fn click_pick(&mut self, at: Pos2, rect: Rect, aspect: f32, shift: bool) {
        let screen = self.model_screen(rect, aspect);
        let (o, d) = self.model_ray(rect, aspect, at);
        let doc = &self.models.doc;
        if !doc.editing {
            let hit = self
                .models
                .world_meshes()
                .iter()
                .filter_map(|(id, m)| ray_face(m, o, d, None).map(|(_, t)| (*id, t)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, _)| id);
            let doc = &self.models.doc;
            let mut picked = if shift {
                doc.picked.clone()
            } else {
                BTreeSet::new()
            };
            let mut active = if shift { doc.active } else { None };
            if let Some(id) = hit {
                if shift && picked.contains(&id) && doc.active == Some(id) {
                    picked.remove(&id);
                    active = None;
                } else {
                    picked.insert(id);
                    active = Some(id);
                }
            }
            if picked == doc.picked && active == doc.active {
                return;
            }
            let words = match picked.len() {
                0 => "nothing".to_string(),
                1 => self
                    .models
                    .doc
                    .list
                    .get(*picked.iter().next().unwrap())
                    .map_or("a model".into(), |m| m.name.clone()),
                n => format!("{n} models"),
            };
            self.model_step(&format!("Picked {words}"), |doc| {
                doc.picked = picked;
                doc.active = active;
                doc.sel = MeshSelection::default();
                Ok(())
            });
            return;
        }
        let Some(model) = doc.active_model() else {
            return;
        };
        let world = model.transform.matrix();
        let mesh = &model.mesh;
        let vis = visible(mesh, world, screen.camera, self.models.see_through);
        let element = match doc.element {
            ElementMode::Vertex => mesh
                .positions
                .iter()
                .enumerate()
                .filter(|(v, _)| vis.verts[*v])
                .filter_map(|(v, p)| {
                    screen
                        .project(world.transform_point3(*p))
                        .map(|s| (v, s.distance(at)))
                })
                .filter(|(_, dist)| *dist < PICK_RADIUS)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(v, _)| Element::Vertex(v as u32)),
            ElementMode::Edge => {
                let mut best: Option<(Edge, f32)> = None;
                for e in mesh.all_edges() {
                    if !(vis.verts[e.0 as usize] && vis.verts[e.1 as usize]) {
                        continue;
                    }
                    let (Some(a), Some(b)) = (
                        screen.project(world.transform_point3(mesh.positions[e.0 as usize])),
                        screen.project(world.transform_point3(mesh.positions[e.1 as usize])),
                    ) else {
                        continue;
                    };
                    let (dist, _) = seg_dist(at, a, b);
                    if dist < PICK_RADIUS && best.is_none_or(|(_, b)| dist < b) {
                        best = Some((e, dist));
                    }
                }
                best.map(|(e, _)| Element::Edge(e))
            }
            ElementMode::Face => {
                let mut wm = mesh.clone();
                wm.transform(world);
                let only = (!self.models.see_through).then_some(&vis.faces[..]);
                ray_face(&wm, o, d, only).map(|(f, _)| Element::Face(f))
            }
        };
        let mode = doc.element;
        let mesh = mesh.clone();
        self.model_select(|_, sel, _| match (element, shift) {
            (Some(el), true) => {
                let mut s = sel.clone();
                s.toggle(&mesh, mode, el);
                s
            }
            (Some(Element::Vertex(v)), false) => MeshSelection::from_verts(&mesh, [v]),
            (Some(Element::Edge(e)), false) => MeshSelection::from_edges(&mesh, [e]),
            (Some(Element::Face(f)), false) => MeshSelection::from_faces(&mesh, [f]),
            (None, true) => sel.clone(),
            (None, false) => MeshSelection::default(),
        });
    }

    fn box_pick(&mut self, area: Rect, rect: Rect, aspect: f32, add: bool, remove: bool) {
        let screen = self.model_screen(rect, aspect);
        if !self.models.doc.editing {
            let inside: BTreeSet<u64> = self
                .models
                .world_meshes()
                .iter()
                .filter(|(_, m)| {
                    m.bounds()
                        .and_then(|(lo, hi)| screen.project((lo + hi) * 0.5))
                        .is_some_and(|p| area.contains(p))
                })
                .map(|(id, _)| *id)
                .collect();
            let doc = &self.models.doc;
            let picked: BTreeSet<u64> = if add {
                doc.picked.union(&inside).copied().collect()
            } else if remove {
                doc.picked.difference(&inside).copied().collect()
            } else {
                inside
            };
            let active = doc
                .active
                .filter(|a| picked.contains(a))
                .or_else(|| picked.iter().next().copied());
            let n = picked.len();
            self.model_step(&format!("Picked {}", super::plural(n, "model")), |doc| {
                doc.picked = picked;
                doc.active = active;
                Ok(())
            });
            return;
        }
        let Some(model) = self.models.doc.active_model() else {
            return;
        };
        let world = model.transform.matrix();
        let mesh = model.mesh.clone();
        let vis = visible(&mesh, world, screen.camera, self.models.see_through);
        let in_box = |p: Vec3| {
            screen
                .project(world.transform_point3(p))
                .is_some_and(|s| area.contains(s))
        };
        let verts: Vec<u32> = (0..mesh.positions.len() as u32)
            .filter(|&v| vis.verts[v as usize] && in_box(mesh.positions[v as usize]))
            .collect();
        let found = match self.models.doc.element {
            ElementMode::Vertex => MeshSelection::from_verts(&mesh, verts),
            ElementMode::Edge => {
                let set: BTreeSet<u32> = verts.into_iter().collect();
                MeshSelection::from_edges(
                    &mesh,
                    mesh.all_edges()
                        .into_iter()
                        .filter(|e| set.contains(&e.0) && set.contains(&e.1)),
                )
            }
            ElementMode::Face => MeshSelection::from_faces(
                &mesh,
                (0..mesh.faces.len() as u32)
                    .filter(|&f| vis.faces[f as usize] && in_box(mesh.face_center(f))),
            ),
        };
        let mode = self.models.doc.element;
        self.model_select(|mesh, sel, _| {
            let mut v = sel.verts.clone();
            let mut e = sel.edges.clone();
            let mut f = sel.faces.clone();
            if add {
                v.extend(found.verts.iter().copied());
                e.extend(found.edges.iter().copied());
                f.extend(found.faces.iter().copied());
            } else if remove {
                v.retain(|x| !found.verts.contains(x));
                e.retain(|x| !found.edges.contains(x));
                f.retain(|x| !found.faces.contains(x));
            } else {
                return found.clone();
            }
            MeshSelection {
                verts: v,
                edges: e,
                faces: f,
            }
            .flushed(mesh, mode)
        });
    }

    fn model_drag_input(&mut self, response: &egui::Response, aspect: f32) {
        let rect = response.rect;
        if response.drag_started_by(PointerButton::Primary) {
            let Some(pivot) = self.model_pivot() else {
                self.message = if self.models.doc.editing {
                    "Pick points, edges or faces first (Select tool).".into()
                } else {
                    "Pick a model first (Select tool, or click it in the Models list).".into()
                };
                return;
            };
            self.models.drag = Some(Drag {
                before: self.models.doc.clone(),
                pivot,
                total: Vec2::ZERO,
            });
        }
        let Some(drag) = &mut self.models.drag else {
            return;
        };
        if response.dragged_by(PointerButton::Primary) {
            let d = response.drag_delta();
            drag.total += Vec2::new(d.x, d.y);
            let (before, pivot, total) = (drag.before.clone(), drag.pivot, drag.total);
            let screen = self.model_screen(rect, aspect);
            let (op, turn, size) = self.drag_change(&screen, pivot, total);
            self.transform_picked(&before, op, turn, size);
            self.message = self.drag_words(pivot, total, &screen);
        }
        if response.drag_stopped_by(PointerButton::Primary) {
            self.finish_model_drag();
        }
    }

    /// End a Move, Turn or Resize drag, keeping what it did as one undo step.
    pub fn finish_model_drag(&mut self) {
        let Some(drag) = self.models.drag.take() else {
            return;
        };
        if self.models.doc == drag.before {
            return;
        }
        let label = match self.tool {
            Tool::Move => "Moved",
            Tool::Turn => "Turned",
            _ => "Resized",
        };
        let what = if self.models.doc.editing {
            super::describe_sel(&self.models.doc.sel, self.models.doc.element)
        } else {
            super::plural(self.models.doc.picked.len(), "model")
        };
        let label = format!("{label} {what}");
        self.history
            .push(label.clone(), Snapshot::models(drag.before));
        self.models.committed = self.models.doc.clone();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// The world change for a drag of `total` screen points.
    fn drag_change(&self, screen: &Screen, pivot: Vec3, total: Vec2) -> (Mat4, Quat, Vec3) {
        let axis = self.models.axis.vector();
        let around = |m: Mat4| Mat4::from_translation(pivot) * m * Mat4::from_translation(-pivot);
        match self.tool {
            Tool::Move => {
                let mpp = screen.metres_per_point(pivot, self.camera.fov_y);
                let mut d = (self.camera.right() * total.x - self.camera.up() * total.y) * mpp;
                if let Some(a) = axis {
                    // Follow the mouse along the axis as seen on screen.
                    let on_screen = Vec2::new(a.dot(self.camera.right()), -a.dot(self.camera.up()));
                    let len = on_screen.length();
                    d = if len > 1e-3 {
                        a * (total.dot(on_screen) / len) * mpp / len
                    } else {
                        Vec3::ZERO
                    };
                }
                (Mat4::from_translation(d), Quat::IDENTITY, Vec3::ONE)
            }
            Tool::Turn => {
                let a = axis.unwrap_or(-self.camera.forward());
                let q = Quat::from_axis_angle(a, total.x * 0.01);
                (around(Mat4::from_quat(q)), q, Vec3::ONE)
            }
            _ => {
                let f = (total.x * 0.005).exp();
                let s = match axis {
                    Some(a) => Vec3::ONE + a * (f - 1.0),
                    None => Vec3::splat(f),
                };
                (around(Mat4::from_scale(s)), Quat::IDENTITY, s)
            }
        }
    }

    fn drag_words(&self, pivot: Vec3, total: Vec2, screen: &Screen) -> String {
        match self.tool {
            Tool::Move => {
                let (op, _, _) = self.drag_change(screen, pivot, total);
                let d = op.transform_point3(Vec3::ZERO);
                format!(
                    "Moving by {:.2} m (x {:.2}, y {:.2}, z {:.2}).",
                    d.length(),
                    d.x,
                    d.y,
                    d.z
                )
            }
            Tool::Turn => format!("Turning by {:.0}°.", (total.x * 0.01).to_degrees()),
            _ => format!("Resizing to {:.0}%.", (total.x * 0.005).exp() * 100.0),
        }
    }

    fn knife_input(&mut self, response: &egui::Response, aspect: f32) {
        if !self.models.doc.editing {
            if response.clicked_by(PointerButton::Primary) {
                self.message =
                    "The knife cuts a model's faces. Press Edit shape (Tab) first.".into();
            }
            return;
        }
        let Some(at) = response
            .interact_pointer_pos()
            .filter(|_| response.clicked_by(PointerButton::Primary))
        else {
            return;
        };
        let screen = self.model_screen(response.rect, aspect);
        let Some(model) = self.models.doc.active_model() else {
            return;
        };
        let world = model.transform.matrix();
        let mesh = &model.mesh;
        let vis = visible(mesh, world, screen.camera, self.models.see_through);
        let proj = |v: u32| screen.project(world.transform_point3(mesh.positions[v as usize]));
        let near_vert = (0..mesh.positions.len() as u32)
            .filter(|&v| vis.verts[v as usize])
            .filter_map(|v| proj(v).map(|s| (v, s.distance(at))))
            .filter(|(_, d)| *d < PICK_RADIUS)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let point = if let Some((v, _)) = near_vert {
            Some((
                KnifePoint::Vertex(v),
                world.transform_point3(mesh.positions[v as usize]),
            ))
        } else {
            let mut best: Option<(Edge, f32, f32)> = None;
            for e in mesh.all_edges() {
                if !(vis.verts[e.0 as usize] && vis.verts[e.1 as usize]) {
                    continue;
                }
                let (Some(a), Some(b)) = (proj(e.0), proj(e.1)) else {
                    continue;
                };
                let (dist, t) = seg_dist(at, a, b);
                if dist < PICK_RADIUS && best.is_none_or(|(_, b, _)| dist < b) {
                    best = Some((e, dist, t));
                }
            }
            best.map(|(edge, _, t)| {
                let p = mesh.positions[edge.0 as usize].lerp(mesh.positions[edge.1 as usize], t);
                (KnifePoint::OnEdge { edge, t }, world.transform_point3(p))
            })
        };
        match point {
            Some(p) => {
                self.models.knife.push(p);
                let n = self.models.knife.len();
                self.message = if n < 2 {
                    "Knife: click the next point on an edge or corner.".into()
                } else {
                    format!("Knife: {n} points. Press Enter to cut, or Esc to stop.")
                };
            }
            None => {
                self.message =
                    "Click on an edge or a corner of the model to place a knife point.".into()
            }
        }
    }

    pub fn finish_knife(&mut self) {
        let path: Vec<KnifePoint> = self.models.knife.drain(..).map(|(p, _)| p).collect();
        if path.len() < 2 {
            self.message = "Click at least two points on edges or corners to cut.".into();
            return;
        }
        self.model_edit("Cut with the knife", |m, _| tf_model::ops::knife(m, &path));
    }

    /// Send the models to the GPU when they changed.
    pub fn upload_models(&mut self, device: &tf_render::wgpu::Device) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        if self.models.uploaded == Some(self.models.generation) {
            return;
        }
        self.models.uploaded = Some(self.models.generation);
        let mut vertices: Vec<ModelVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let painted = self.texpaint.shown().clone();
        for (id, mesh) in self.models.world_meshes() {
            if painted.contains(id) {
                // Drawn with its painted pictures instead.
                continue;
            }
            let rm = tf_model::export::render_mesh(mesh);
            let base = vertices.len() as u32;
            // Each point takes the colour of its first slot's triangles.
            let mut colours = vec![[0.8f32, 0.8, 0.8]; rm.positions.len()];
            for (slot, idx) in rm.indices.iter().enumerate() {
                let c = mesh
                    .materials
                    .get(slot)
                    .map_or([0.8, 0.8, 0.8, 1.0], |m| m.color);
                for &i in idx {
                    colours[i as usize] = [c[0], c[1], c[2]];
                }
            }
            for ((p, n), color) in rm.positions.iter().zip(&rm.normals).zip(colours) {
                vertices.push(ModelVertex {
                    position: p.to_array(),
                    normal: n.to_array(),
                    color,
                });
            }
            for idx in &rm.indices {
                indices.extend(idx.iter().map(|i| base + i));
            }
        }
        renderer.set_built_models(device, &vertices, &indices);
    }

    /// Lines, points and picked parts over the 3D view in Model mode.
    pub fn draw_model_overlay(&mut self, ui: &egui::Ui, rect: Rect, aspect: f32) {
        if self.mode != Mode::Model {
            return;
        }
        let screen = self.model_screen(rect, aspect);
        let painter = ui.painter_at(rect);
        let doc = self.models.doc.clone();
        if !doc.editing {
            for (id, mesh) in self.models.world_meshes() {
                if !doc.picked.contains(id) {
                    continue;
                }
                let colour = if doc.active == Some(*id) {
                    ACTIVE
                } else {
                    ORANGE
                };
                for e in mesh.all_edges() {
                    if let (Some(a), Some(b)) = (
                        screen.project(mesh.positions[e.0 as usize]),
                        screen.project(mesh.positions[e.1 as usize]),
                    ) {
                        painter.line_segment([a, b], Stroke::new(1.0, colour.gamma_multiply(0.8)));
                    }
                }
            }
        } else if let Some(model) = doc.active_model() {
            let world = model.transform.matrix();
            let mesh = &model.mesh;
            let vis = visible(mesh, world, screen.camera, self.models.see_through);
            let pts: Vec<Option<Pos2>> = mesh
                .positions
                .iter()
                .map(|p| screen.project(world.transform_point3(*p)))
                .collect();
            // Picked faces: see-through orange.
            for &f in &doc.sel.faces {
                if !vis.faces.get(f as usize).copied().unwrap_or(false) {
                    continue;
                }
                let face = &mesh.faces[f as usize];
                for t in mesh.triangulate_face(f) {
                    let tri: Option<Vec<Pos2>> =
                        t.iter().map(|&c| pts[face.verts[c] as usize]).collect();
                    if let Some(tri) = tri {
                        painter.add(egui::Shape::convex_polygon(
                            tri,
                            ORANGE.gamma_multiply(0.25),
                            Stroke::NONE,
                        ));
                    }
                }
            }
            let wire = Color32::from_gray(25);
            let hidden = Color32::from_gray(25).gamma_multiply(0.25);
            for e in mesh.all_edges() {
                let (Some(a), Some(b)) = (pts[e.0 as usize], pts[e.1 as usize]) else {
                    continue;
                };
                let seen = vis.verts[e.0 as usize] && vis.verts[e.1 as usize];
                let (w, c) = if doc.sel.edges.contains(&e) {
                    (2.0, ORANGE)
                } else if mesh.seams.contains(&e) {
                    (2.0, Color32::from_rgb(220, 60, 60))
                } else if mesh.sharp.contains(&e) {
                    (2.0, Color32::from_rgb(60, 200, 230))
                } else if seen {
                    (1.0, wire)
                } else {
                    (1.0, hidden)
                };
                if seen || doc.sel.edges.contains(&e) {
                    painter.line_segment([a, b], Stroke::new(w, c));
                } else {
                    painter.line_segment([a, b], Stroke::new(1.0, hidden));
                }
            }
            match doc.element {
                ElementMode::Vertex => {
                    for (v, p) in pts.iter().enumerate() {
                        let Some(p) = p else { continue };
                        if !vis.verts[v] {
                            continue;
                        }
                        let picked = doc.sel.verts.contains(&(v as u32));
                        let c = if picked { ORANGE } else { Color32::BLACK };
                        painter.rect_filled(
                            Rect::from_center_size(*p, egui::vec2(5.0, 5.0)),
                            0.0,
                            c,
                        );
                    }
                }
                ElementMode::Face => {
                    for f in 0..mesh.faces.len() as u32 {
                        if !vis.faces[f as usize] {
                            continue;
                        }
                        if let Some(p) = screen.project(world.transform_point3(mesh.face_center(f)))
                        {
                            let c = if doc.sel.faces.contains(&f) {
                                ORANGE
                            } else {
                                Color32::from_gray(30)
                            };
                            painter.rect_filled(
                                Rect::from_center_size(p, egui::vec2(4.0, 4.0)),
                                0.0,
                                c,
                            );
                        }
                    }
                }
                ElementMode::Edge => {}
            }
        }
        // Knife path.
        let knife: Vec<Pos2> = self
            .models
            .knife
            .iter()
            .filter_map(|(_, w)| screen.project(*w))
            .collect();
        for w in knife.windows(2) {
            painter.line_segment(
                [w[0], w[1]],
                Stroke::new(2.0, Color32::from_rgb(120, 230, 120)),
            );
        }
        for p in &knife {
            painter.circle_filled(*p, 4.0, Color32::from_rgb(120, 230, 120));
        }
        // Box being dragged.
        if let (Some(from), Some(now)) =
            (self.models.box_from, ui.input(|i| i.pointer.latest_pos()))
        {
            let r = Rect::from_two_pos(from, now);
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, ORANGE), egui::StrokeKind::Inside);
        }
        // Axis line while a locked drag runs.
        if let (Some(drag), Some(a)) = (&self.models.drag, self.models.axis.vector()) {
            let c = match self.models.axis {
                Axis::X => Color32::from_rgb(230, 80, 80),
                Axis::Y => Color32::from_rgb(120, 220, 120),
                _ => Color32::from_rgb(90, 140, 240),
            };
            let len = (drag.pivot - self.camera.position).length();
            if let (Some(p), Some(q)) = (
                screen.project(drag.pivot - a * len),
                screen.project(drag.pivot + a * len),
            ) {
                painter.line_segment([p, q], Stroke::new(1.0, c));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_hits_the_near_side_of_a_cube() {
        let cube = tf_model::primitives::cube(2.0);
        let (f, t) = ray_face(&cube, Vec3::new(0.0, 0.0, 10.0), Vec3::NEG_Z, None).unwrap();
        assert!((t - 9.0).abs() < 1e-4);
        assert!(cube.face_normal(f).z > 0.9);
    }

    #[test]
    fn only_front_faces_and_their_points_are_visible() {
        let cube = tf_model::primitives::cube(2.0);
        let v = visible(&cube, Mat4::IDENTITY, Vec3::new(0.0, 0.0, 10.0), false);
        assert_eq!(v.faces.iter().filter(|x| **x).count(), 1);
        assert_eq!(v.verts.iter().filter(|x| **x).count(), 4);
    }
}
