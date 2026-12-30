//! Model mode in the 3D view: drawing models, picking, Move, Turn, Resize
//! and the Knife.

use super::{Axis, Drag};
use crate::app::{EditorApp, Tool};
use crate::gizmo::{self, Allowed, DragStart, Handle, Kind, Screen, Space};
use crate::history::Snapshot;
use crate::layout::Mode;
use crate::things::{Thing, ray_triangle};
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

    /// Whether Edit shape is on: points, edges and faces of the active
    /// model, not whole things. Never in Animate mode.
    pub(crate) fn editing_shape(&self) -> bool {
        self.models.doc.editing && self.mode != Mode::Animate
    }

    /// Mouse work in the 3D view while in Model mode, and in Animate mode
    /// for Select, Move, Turn and Resize on the character and placed objects.
    pub fn model_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        self.models.view_aspect = aspect;
        let animate = self.mode == Mode::Animate;
        if self.mode != Mode::Model && !animate {
            self.models.drag = None;
            self.models.box_from = None;
            return;
        }
        if animate {
            // Placing a paste and the Look tool work as before.
            if self.select.pasting
                || !matches!(
                    self.tool,
                    Tool::Select | Tool::Move | Tool::Turn | Tool::Resize
                )
            {
                self.models.drag = None;
                self.models.box_from = None;
                self.select_input(ui, response, aspect);
                return;
            }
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
            Tool::Move | Tool::Turn | Tool::Resize => self.model_drag_input(ui, response, aspect),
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
            self.click_pick(at, rect, aspect, shift, ctrl);
        }
    }

    /// A click in the 3D view. Shift adds (a thing in a group brings its
    /// whole group); Ctrl adds the one thing clicked or takes it out.
    pub(crate) fn click_pick(
        &mut self,
        at: Pos2,
        rect: Rect,
        aspect: f32,
        shift: bool,
        ctrl: bool,
    ) {
        let screen = self.model_screen(rect, aspect);
        let (o, d) = self.model_ray(rect, aspect, at);
        let animate = self.mode == Mode::Animate;
        let doc = &self.models.doc;
        if !self.editing_shape() {
            // With the character picked, a click near a bone line picks the bone.
            let bone = doc
                .picked_character
                .then(|| self.bone_under(&screen, at))
                .flatten()
                .map(Thing::Bone);
            let hit = bone.or_else(|| {
                let model = self
                    .models
                    .world_meshes()
                    .iter()
                    .filter_map(|(id, m)| ray_face(m, o, d, None).map(|(_, t)| (*id, t)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(id, t)| (Thing::Model(id), t));
                let other = self.object_or_character_hit(o, d);
                match (model, other) {
                    (Some(m), Some(x)) => Some(if x.1 < m.1 { x.0 } else { m.0 }),
                    (m, x) => m.or(x).map(|(t, _)| t),
                }
            });
            if animate && matches!(hit, Some(Thing::Model(_))) {
                self.pick_thing(None, shift, true);
                self.message = "Models don't move on the Timeline yet.".into();
                return;
            }
            // Ctrl+click adds or takes out just the thing under the mouse,
            // also when it is in a group; on empty ground it changes nothing.
            if ctrl {
                if let Some(t) = hit {
                    self.toggle_thing(t);
                    self.models.groups_view.anchor = crate::scene_groups::member_of(t);
                }
                return;
            }
            // Shift+click on a thing in a group adds its whole group.
            if shift
                && let Some(t) = hit
                && self.pick_group_of(t)
            {
                return;
            }
            self.pick_thing(hit, shift, true);
            if !shift {
                self.models.groups_view.anchor = hit.and_then(crate::scene_groups::member_of);
            }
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

    pub(crate) fn box_pick(
        &mut self,
        area: Rect,
        rect: Rect,
        aspect: f32,
        add: bool,
        remove: bool,
    ) {
        let screen = self.model_screen(rect, aspect);
        if !self.editing_shape() {
            let in_box = |p: Vec3| screen.project(p).is_some_and(|s| area.contains(s));
            // Models are not on the Timeline, so Animate mode leaves them out.
            let inside: BTreeSet<u64> = if self.mode == Mode::Animate {
                BTreeSet::new()
            } else {
                self.models
                    .world_meshes()
                    .iter()
                    .filter(|(_, m)| m.bounds().is_some_and(|(lo, hi)| in_box((lo + hi) * 0.5)))
                    .map(|(id, _)| *id)
                    .collect()
            };
            let hidden = &self.scatter.hidden_by_groups;
            let objects: BTreeSet<u64> = self
                .scatter
                .placements
                .iter()
                .filter(|i| !hidden.contains(&i.id))
                .filter(|i| in_box(self.shown_instance(i).position(&self.terrain)))
                .map(|i| i.id)
                .collect();
            let character = self.chars.doc.character.is_some()
                && in_box(self.character_placement().w_axis.truncate());
            let object = |id| tf_select::ItemId {
                kind: tf_select::ItemKind::Object,
                id,
            };
            self.things_pick_step(None, |doc, items| {
                let was_bone = doc.picked_bone.take().is_some();
                doc.picked_ground = false;
                if was_bone {
                    doc.picked_character = false;
                }
                if add {
                    doc.picked.extend(inside.iter().copied());
                    items.extend(objects.iter().map(|&id| object(id)));
                    doc.picked_character |= character;
                } else if remove {
                    doc.picked.retain(|id| !inside.contains(id));
                    items.retain(|i| !objects.contains(&i.id) || i.kind != object(0).kind);
                    doc.picked_character &= !character;
                } else {
                    doc.picked = inside.clone();
                    items.retain(|i| i.kind != object(0).kind);
                    items.extend(objects.iter().map(|&id| object(id)));
                    doc.picked_character = character;
                }
                doc.active = doc
                    .active
                    .filter(|a| doc.picked.contains(a))
                    .or_else(|| doc.picked.iter().next().copied());
                // The first in the list after a box pick.
                doc.active_thing = doc
                    .active
                    .map(Thing::Model)
                    .or_else(|| {
                        items
                            .iter()
                            .find(|i| i.kind == object(0).kind)
                            .map(|i| Thing::Object(i.id))
                    })
                    .or(doc.picked_character.then_some(Thing::Character));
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

    fn model_drag_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        let screen = self.model_screen(response.rect, aspect);
        // A click away from the handles picks, as the Select tool does.
        if !self.editing_shape()
            && response.clicked_by(PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
            && self.model_gizmo_hit(&screen, aspect, at).is_none()
        {
            let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
            self.click_pick(at, response.rect, aspect, shift, ctrl);
        }
        if self.models.drag.is_none() {
            let hovered = response
                .hover_pos()
                .and_then(|at| self.model_gizmo_hit(&screen, aspect, at));
            if hovered != self.gizmo.hovered
                && let Some(h) = hovered
            {
                self.message = format!(
                    "{}: drag it. Ctrl: steps, Shift: fine, Esc: put back.",
                    h.name()
                );
            }
            self.gizmo.hovered = hovered;
        }
        if response.drag_started_by(PointerButton::Primary)
            && let Some(at) = response
                .ctx
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos())
        {
            self.model_drag_begin(at, &screen, aspect);
        }
        if self.models.drag.is_none() {
            return;
        }
        let keys = gizmo::drag_keys(&response.ctx);
        if response.dragged_by(PointerButton::Primary) || keys.cancel {
            let at = response.interact_pointer_pos();
            self.model_drag_keys(keys, at, &screen, aspect);
            return;
        }
        // Let go: the drag is over.
        if !response.ctx.input(|i| i.pointer.primary_down()) {
            self.finish_model_drag();
        }
    }

    /// Which handles the tool in use shows, or None for a tool without them.
    /// In whole models, only what every picked thing can do.
    fn model_gizmo_allowed(&self) -> Option<Allowed> {
        if !self.editing_shape() {
            return self.things_allowed(self.tool);
        }
        let moves = Allowed {
            move_axes: true,
            move_planes: true,
            move_free: true,
            ..Default::default()
        };
        let turns = Allowed {
            turn_axes: [true; 3],
            turn_view: true,
            ..Default::default()
        };
        let resizes = Allowed {
            resize_axes: true,
            resize_all: true,
            ..Default::default()
        };
        match self.tool {
            Tool::Move => Some(moves),
            Tool::Turn => Some(Allowed {
                turn_free: true,
                ..turns
            }),
            Tool::Resize => Some(resizes),
            Tool::Transform => Some(moves.with(turns).with(resizes)),
            _ => None,
        }
    }

    /// What a drag of the tool in use does away from the handles: the
    /// Move, turn and resize tool moves.
    fn model_drag_kind(&self) -> Kind {
        match self.tool {
            Tool::Turn => Kind::Turn,
            Tool::Resize => Kind::Resize,
            _ => Kind::Move,
        }
    }

    /// The gizmo's turn: none in World, the active model's own turn in Local
    /// (in whole models, the active thing's).
    fn model_gizmo_orientation(&self) -> Quat {
        if !self.editing_shape() {
            return self.things_orientation(self.tool);
        }
        match self.gizmo.space {
            Space::World => Quat::IDENTITY,
            Space::Local => self
                .models
                .doc
                .active_model()
                .map_or(Quat::IDENTITY, |m| m.transform.rotation),
        }
    }

    /// The handle under `at`, when the tool shows handles and something is picked.
    fn model_gizmo_hit(&mut self, screen: &Screen, aspect: f32, at: Pos2) -> Option<Handle> {
        let allowed = self.model_gizmo_allowed()?;
        let pivot = self.model_pivot()?;
        let view = gizmo::View {
            screen,
            camera: &self.camera,
            aspect,
            pivot,
            orientation: self.model_gizmo_orientation(),
            allowed,
        };
        gizmo::hit(&view, at)
    }

    /// Start a Move, Turn or Resize drag pressed at `at`: on a handle when
    /// one is there, else today's drag anywhere.
    pub(crate) fn model_drag_begin(&mut self, at: Pos2, screen: &Screen, aspect: f32) {
        let Some(pivot) = self.model_pivot() else {
            self.message = if self.editing_shape() {
                "Pick points, edges or faces first (Select tool).".into()
            } else if self.mode == Mode::Animate {
                "Pick the character or a placed object first (Select tool).".into()
            } else {
                "Pick something first (Select tool, or click it in the In the scene list).".into()
            };
            return;
        };
        let editing = self.editing_shape();
        if self.mode == Mode::Animate {
            // The key time is fixed now, so playback stops (P7).
            self.tl.play.playing = false;
        }
        if !editing
            && matches!(self.picked_things()[..], [Thing::Bone(_)])
            && self.things_allowed(self.tool).is_none()
        {
            self.message =
                "This bone can only be turned. Pick the root, a hand or a foot to move it.".into();
            return;
        }
        // As in Characters mode, a bone drag keys the clip being edited at
        // the play head, on a whole frame, so its playback stops there.
        if !editing
            && self.mode != Mode::Animate
            && matches!(self.picked_things()[..], [Thing::Bone(_)])
            && self.edit_clip_index().is_some()
        {
            self.chars.playing = false;
            self.chars.time = self.key_time();
        }
        let start = self
            .model_gizmo_hit(screen, aspect, at)
            .map(|handle| DragStart {
                handle,
                pivot,
                orientation: self.model_gizmo_orientation(),
                at,
            });
        let things = (!editing).then(|| self.things_drag_start());
        self.gizmo.begin_steer(at);
        self.models.drag = Some(Drag {
            before: self.models.doc.clone(),
            pivot,
            total: Vec2::ZERO,
            pressed: at,
            start,
            first: start.map(|s| s.handle),
            things,
        });
    }

    /// Keys during a running drag: Esc or a right click puts it back, X, Y
    /// or Z keep to an axis (Shift: the plane across it), Shift is fine
    /// control and Ctrl snaps. Then carry the drag on to the mouse at `at`.
    pub(crate) fn model_drag_keys(
        &mut self,
        keys: gizmo::DragKeys,
        at: Option<Pos2>,
        screen: &Screen,
        aspect: f32,
    ) {
        if keys.cancel {
            self.cancel_model_drag();
            return;
        }
        if let Some((axis, plane)) = keys.axis {
            self.model_drag_switch(axis, plane);
        }
        let point = match at {
            Some(at) => self.gizmo.steer(at, keys.fine),
            None => match self.gizmo.steered() {
                Some(p) => p,
                None => return,
            },
        };
        self.model_drag_update(point, keys.snap, screen, aspect);
    }

    /// Swap the running drag onto the X, Y or Z handle, as from the press.
    fn model_drag_switch(&mut self, axis: gizmo::Axis3, plane: bool) {
        let allowed = self.model_gizmo_allowed().unwrap_or_default();
        let kind = self.model_drag_kind();
        let orientation = self.model_gizmo_orientation();
        let Some(drag) = &mut self.models.drag else {
            return;
        };
        let now = drag.start.map(|s| s.handle);
        let kind = now.map_or(kind, |h| h.kind());
        match gizmo::switch_handle(kind, now, drag.first, axis, plane, &allowed) {
            Some(to) => {
                drag.start = to.map(|handle| DragStart {
                    handle,
                    pivot: drag.pivot,
                    orientation: drag.start.map_or(orientation, |s| s.orientation),
                    at: drag.pressed,
                });
                self.gizmo.hovered = None;
            }
            None if now.is_none() || drag.first != now => {
                self.message = format!(
                    "What is picked can't {} along {}.",
                    match kind {
                        Kind::Move => "move",
                        Kind::Turn => "turn",
                        Kind::Resize => "resize",
                    },
                    axis.label()
                );
            }
            None => {}
        }
    }

    /// Put everything the running drag changed back as it was.
    pub fn cancel_model_drag(&mut self) {
        let Some(drag) = self.models.drag.take() else {
            return;
        };
        self.gizmo.steer = None;
        match drag.things {
            Some(things) => self.cancel_things_drag(drag.before, things),
            None => self.models.doc = drag.before,
        }
        self.message = "Put it back as it was. Nothing changed.".into();
    }

    /// Carry on the running drag with the drag point at `at` (the mouse,
    /// or less far while Shift is held). `ctrl` snaps.
    pub(crate) fn model_drag_update(&mut self, at: Pos2, ctrl: bool, screen: &Screen, aspect: f32) {
        let kind = self.model_drag_kind();
        let Some(drag) = &mut self.models.drag else {
            return;
        };
        drag.total = Vec2::new(at.x - drag.pressed.x, at.y - drag.pressed.y);
        let (pivot, total, start) = (drag.pivot, drag.total, drag.start);
        let whole = drag.things.is_some();
        let yaw_only = whole && self.things_yaw_only();
        let change = match start {
            Some(start) => {
                let view = gizmo::View {
                    screen,
                    camera: &self.camera,
                    aspect,
                    pivot,
                    orientation: start.orientation,
                    allowed: self.model_gizmo_allowed().unwrap_or_default(),
                };
                gizmo::drag(&view, &start, at, ctrl)
            }
            None => {
                // Objects and the character turn around up and resize evenly (P3).
                let axis = match kind {
                    Kind::Turn if yaw_only => Some(Vec3::Y),
                    Kind::Resize if yaw_only => None,
                    _ => self.models.axis.vector(),
                };
                let change = gizmo::anywhere(kind, axis, total, &self.camera, screen, pivot);
                if ctrl { change.snapped() } else { change }
            }
        };
        self.model_drag_apply(change);
    }

    /// Put `change` onto what the running drag moves, from how it was at
    /// the start, and say it in the status bar.
    pub(crate) fn model_drag_apply(&mut self, change: gizmo::Change) {
        let Some(drag) = self.models.drag.take() else {
            return;
        };
        let note = match &drag.things {
            Some(things) => self.apply_things_change(things, &drag.before, drag.pivot, change),
            None => {
                let (op, turn, size) = change.to_parts(drag.pivot);
                self.transform_picked(&drag.before, op, turn, size);
                String::new()
            }
        };
        let readout = change.readout_on(drag.start.map(|s| s.handle));
        self.models.drag = Some(drag);
        self.message = format!("{note}{readout}");
    }

    /// End a Move, Turn or Resize drag, keeping what it did as one undo step.
    pub fn finish_model_drag(&mut self) {
        let Some(drag) = self.models.drag.take() else {
            return;
        };
        self.gizmo.steer = None;
        let kind = drag
            .start
            .map_or(self.model_drag_kind(), |s| s.handle.kind());
        let label = match kind {
            Kind::Move => "Moved",
            Kind::Turn => "Turned",
            Kind::Resize => "Resized",
        };
        if let Some(things) = drag.things {
            self.finish_things_drag(drag.before, things, label);
            return;
        }
        if self.models.doc == drag.before {
            return;
        }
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
        let play_poses = self.models.play_poses.clone();
        let play_copies = self.models.play_copies.clone();
        let play_tints = self.models.play_tints.clone();
        // Hiding is for editing: while playing, hidden models are drawn too.
        let playing = self.play.session.is_some();
        // Each model as placed or moved by play, then the copies play made.
        let shapes: Vec<_> = if playing {
            self.models.play_meshes()
        } else {
            self.models.world_meshes()
        }
        .iter()
        .map(|(id, _)| {
            let moved = play_poses.as_ref().and_then(|p| p.get(id)).copied();
            (*id, moved, false, play_tints.get(id).copied())
        })
        .chain(
            play_copies
                .iter()
                .map(|(id, m, t)| (*id, Some(*m), true, *t)),
        )
        .collect();
        let meshes = if playing {
            self.models.play_meshes()
        } else {
            self.models.world_meshes()
        };
        for (id, moved_by, copy, tint) in &shapes {
            if painted.contains(id) && !copy {
                // Drawn with its painted pictures instead. Copies made
                // while playing are drawn in their plain colours.
                continue;
            }
            let Some((_, mesh)) = meshes.iter().find(|(m, _)| m == id) else {
                continue;
            };
            let moved;
            let mesh = match moved_by {
                Some(m) => {
                    let mut copy = mesh.clone();
                    copy.transform(*m);
                    moved = copy;
                    &moved
                }
                None => mesh,
            };
            let rm = tf_model::export::render_mesh(mesh);
            let base = vertices.len() as u32;
            // Each point takes the colour of its first slot's triangles.
            let mut colours = vec![[0.8f32, 0.8, 0.8]; rm.positions.len()];
            for (slot, idx) in rm.indices.iter().enumerate() {
                let c = mesh
                    .materials
                    .get(slot)
                    .map_or([0.8, 0.8, 0.8, 1.0], |m| m.color);
                // Set colour multiplies the model's own colours.
                let t = tint.unwrap_or([1.0; 3]);
                for &i in idx {
                    colours[i as usize] = [c[0] * t[0], c[1] * t[1], c[2] * t[2]];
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

    /// The picked character's bones, as Characters mode draws them.
    fn draw_picked_bones(&self, ui: &egui::Ui, painter: &egui::Painter, screen: &Screen) {
        let doc = &self.models.doc;
        if !doc.picked_character {
            return;
        }
        let visuals = ui.visuals();
        let (accent, strong) = (visuals.selection.bg_fill, visuals.strong_text_color());
        let outline = visuals.extreme_bg_color;
        for (i, (a, b)) in self.bone_segments_world().into_iter().enumerate() {
            let picked = doc.picked_bone == Some(i);
            let colour = if picked { accent } else { strong };
            if let (Some(sa), Some(sb)) = (screen.project(a), screen.project(b)) {
                painter.line_segment(
                    [sa, sb],
                    Stroke::new(if picked { 4.0 } else { 2.0 }, colour),
                );
            }
            if let Some(p) = screen.project(a) {
                painter.circle(p, 3.5, colour, Stroke::new(1.0, outline));
            }
        }
    }

    /// Move, turn and resize handles for what is picked.
    fn draw_model_gizmo(&mut self, painter: &egui::Painter, screen: &Screen, aspect: f32) {
        if let Some(allowed) = self.model_gizmo_allowed()
            && let Some(pivot) = self.model_pivot()
        {
            let start = self.models.drag.as_ref().and_then(|d| d.start);
            let view = gizmo::View {
                screen,
                camera: &self.camera,
                aspect,
                pivot,
                orientation: start
                    .map_or_else(|| self.model_gizmo_orientation(), |s| s.orientation),
                allowed,
            };
            gizmo::draw(painter, &view, self.gizmo.hovered, start.map(|s| s.handle));
        }
    }

    /// The picked character's bones and the gizmo over the 3D view in
    /// Animate mode. Picked objects show through `draw_selection`.
    fn draw_animate_overlay(&mut self, ui: &egui::Ui, rect: Rect, aspect: f32) {
        let screen = self.model_screen(rect, aspect);
        let painter = ui.painter_at(rect);
        if matches!(
            self.tool,
            Tool::Select | Tool::Move | Tool::Turn | Tool::Resize
        ) {
            self.draw_picked_bones(ui, &painter, &screen);
        }
        if matches!(self.tool, Tool::Move | Tool::Turn | Tool::Resize) {
            self.draw_model_gizmo(&painter, &screen, aspect);
        }
        // Box being dragged.
        if let (Some(from), Some(now)) =
            (self.models.box_from, ui.input(|i| i.pointer.latest_pos()))
        {
            let r = Rect::from_two_pos(from, now);
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, ORANGE), egui::StrokeKind::Inside);
        }
    }

    /// Lines, points and picked parts over the 3D view in Model mode.
    pub fn draw_model_overlay(&mut self, ui: &egui::Ui, rect: Rect, aspect: f32) {
        if self.mode == Mode::Animate {
            self.draw_animate_overlay(ui, rect, aspect);
            return;
        }
        // While playing, models may have moved away from their outlines.
        if self.mode != Mode::Model || self.playing() {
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
        if !doc.editing {
            self.draw_picked_bones(ui, &painter, &screen);
            self.draw_sound_markers(ui, &painter, &screen);
        }
        self.draw_model_gizmo(&painter, &screen, aspect);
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
        // Axis line while a drag anywhere kept to an axis runs.
        if let (Some(drag), Some(a)) = (&self.models.drag, self.models.axis.vector())
            && drag.start.is_none()
        {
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
    use crate::layout::LayoutState;
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::atomic::{AtomicU32, Ordering};

    const ASPECT: f32 = 800.0 / 600.0;

    /// An editor in a folder of its own, as project/tests.rs makes one.
    fn editor(name: &str) -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_model_view_{}_{}_{}",
            name,
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        EditorApp::start(
            dir,
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        )
    }

    /// An editor in Model mode with one picked cube and the Move tool, the
    /// camera 10 m from the cube, turned by `yaw` (0 looks along -Z).
    fn cube_editor(name: &str, yaw: f32) -> (EditorApp, u64, Screen) {
        let mut a = editor(name);
        a.set_mode(Mode::Model);
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 2.0 });
        a.tool = Tool::Move;
        let id = a.models.doc.active.unwrap();
        let at = a.models.doc.list.get(id).unwrap().transform.translation;
        a.camera.yaw = yaw;
        a.camera.pitch = 0.0;
        a.camera.position = at - a.camera.forward() * 10.0;
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let screen = a.model_screen(rect, ASPECT);
        (a, id, screen)
    }

    fn translation(a: &EditorApp, id: u64) -> Vec3 {
        a.models.doc.list.get(id).unwrap().transform.translation
    }

    /// A point on screen halfway along a handle arrow.
    fn on_arrow(a: &EditorApp, id: u64, screen: &Screen, dir: Vec3) -> Pos2 {
        let at = translation(a, id);
        let len = gizmo::SIZE * screen.metres_per_point(at, a.camera.fov_y);
        screen.project(at + dir * len * 0.5).unwrap()
    }

    #[test]
    fn gizmo_drag_is_one_history_step() {
        let (mut a, id, screen) = cube_editor("gizmo_drag", 0.0);
        let before = translation(&a, id);
        let steps = a.history.recent().count();
        let from = on_arrow(&a, id, &screen, Vec3::X);
        a.model_drag_begin(from, &screen, ASPECT);
        let start = a.models.drag.as_ref().and_then(|d| d.start);
        assert_eq!(
            start.map(|s| s.handle),
            Some(Handle::MoveAxis(gizmo::Axis3::X))
        );
        a.model_drag_update(from + egui::vec2(30.0, 0.0), false, &screen, ASPECT);
        a.model_drag_update(from + egui::vec2(60.0, -10.0), false, &screen, ASPECT);
        a.finish_model_drag();
        let moved = translation(&a, id) - before;
        assert!(moved.x > 0.5, "the cube should move along X: {moved:?}");
        assert!(
            moved.y.abs() < 1e-4 && moved.z.abs() < 1e-4,
            "only along X: {moved:?}"
        );
        assert_eq!(
            a.history.recent().count(),
            steps + 1,
            "one History line per drag"
        );
        a.undo();
        assert!(
            translation(&a, id).abs_diff_eq(before, 1e-6),
            "Ctrl+Z puts it back"
        );
    }

    #[test]
    fn drag_anywhere_is_unchanged() {
        let (mut a, id, screen) = cube_editor("drag_anywhere", 0.0);
        let before = translation(&a, id);
        let from = Pos2::new(100.0, 100.0);
        a.model_drag_begin(from, &screen, ASPECT);
        assert_eq!(a.models.drag.as_ref().map(|d| d.start), Some(None));
        a.model_drag_update(from + egui::vec2(30.0, -20.0), false, &screen, ASPECT);
        a.finish_model_drag();
        // The old drag_change: (right * 30 - up * -20) times 0.019245 m per
        // point, 10 m away with a 60 degree view.
        let moved = translation(&a, id) - before;
        assert!(
            moved.abs_diff_eq(Vec3::new(0.57735, 0.38490, 0.0), 1e-4),
            "{moved:?}"
        );
    }

    #[test]
    fn local_space_uses_the_active_model_turn() {
        // Looking along -X, so world -Z points right on screen.
        let (mut a, id, screen) = cube_editor("local_space", std::f32::consts::FRAC_PI_2);
        a.models.doc.list.get_mut(id).unwrap().transform.rotation =
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        a.gizmo.space = Space::Local;
        let before = translation(&a, id);
        let from = on_arrow(&a, id, &screen, Vec3::NEG_Z);
        a.model_drag_begin(from, &screen, ASPECT);
        let start = a.models.drag.as_ref().and_then(|d| d.start);
        assert_eq!(
            start.map(|s| s.handle),
            Some(Handle::MoveAxis(gizmo::Axis3::X))
        );
        a.model_drag_update(from + egui::vec2(40.0, 0.0), false, &screen, ASPECT);
        a.finish_model_drag();
        let moved = translation(&a, id) - before;
        assert!(moved.z < -0.5, "local X is world -Z: {moved:?}");
        assert!(moved.x.abs() < 1e-4 && moved.y.abs() < 1e-4, "{moved:?}");
    }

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

    fn keys(f: impl FnOnce(&mut gizmo::DragKeys)) -> gizmo::DragKeys {
        let mut k = gizmo::DragKeys::default();
        f(&mut k);
        k
    }

    #[test]
    fn esc_during_a_drag_puts_it_back_with_no_history_line() {
        let (mut a, id, screen) = cube_editor("drag_cancel", 0.0);
        let before = translation(&a, id);
        let steps = a.history.recent().count();
        let from = on_arrow(&a, id, &screen, Vec3::X);
        a.model_drag_begin(from, &screen, ASPECT);
        a.model_drag_keys(
            keys(|_| {}),
            Some(from + egui::vec2(60.0, 0.0)),
            &screen,
            ASPECT,
        );
        assert!(translation(&a, id).x > before.x + 0.5);
        a.model_drag_keys(keys(|k| k.cancel = true), None, &screen, ASPECT);
        assert!(a.models.drag.is_none());
        assert!(translation(&a, id).abs_diff_eq(before, 1e-6));
        a.finish_model_drag();
        assert_eq!(a.history.recent().count(), steps, "nothing to undo");
        assert_eq!(a.message, "Put it back as it was. Nothing changed.");
    }

    #[test]
    fn y_during_an_x_drag_keeps_to_y_and_y_again_goes_back() {
        let (mut a, id, screen) = cube_editor("drag_switch", 0.0);
        let before = translation(&a, id);
        let from = on_arrow(&a, id, &screen, Vec3::X);
        a.model_drag_begin(from, &screen, ASPECT);
        let to = Some(from + egui::vec2(40.0, -40.0));
        a.model_drag_keys(keys(|_| {}), to, &screen, ASPECT);
        let along_x = translation(&a, id) - before;
        assert!(along_x.x > 0.5 && along_x.y.abs() < 1e-4, "{along_x:?}");
        a.model_drag_keys(
            keys(|k| k.axis = Some((gizmo::Axis3::Y, false))),
            to,
            &screen,
            ASPECT,
        );
        let along_y = translation(&a, id) - before;
        assert!(along_y.y > 0.5 && along_y.x.abs() < 1e-4, "{along_y:?}");
        a.model_drag_keys(
            keys(|k| k.axis = Some((gizmo::Axis3::Y, false))),
            to,
            &screen,
            ASPECT,
        );
        assert_eq!(
            a.models
                .drag
                .as_ref()
                .and_then(|d| d.start)
                .map(|s| s.handle),
            Some(Handle::MoveAxis(gizmo::Axis3::X)),
            "back on the arrow the drag began on"
        );
        a.finish_model_drag();
        assert!(a.message.starts_with("Moved"), "{}", a.message);
    }

    #[test]
    fn shift_y_on_a_drag_anywhere_moves_flat_on_x_and_z() {
        let (mut a, id, screen) = cube_editor("drag_plane", 0.0);
        a.camera.pitch = -0.5;
        let at = translation(&a, id);
        a.camera.position = at - a.camera.forward() * 10.0;
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let screen2 = a.model_screen(rect, ASPECT);
        let _ = screen;
        let from = Pos2::new(120.0, 100.0);
        a.model_drag_begin(from, &screen2, ASPECT);
        a.model_drag_keys(
            keys(|k| k.axis = Some((gizmo::Axis3::Y, true))),
            Some(from + egui::vec2(50.0, 30.0)),
            &screen2,
            ASPECT,
        );
        let moved = translation(&a, id) - at;
        assert!(moved.y.abs() < 1e-4, "stays at its height: {moved:?}");
        assert!(moved.x > 0.1 && moved.z > 0.1, "{moved:?}");
    }

    #[test]
    fn shift_moves_a_tenth_as_far() {
        let (mut a, id, screen) = cube_editor("drag_fine", 0.0);
        let before = translation(&a, id);
        let from = Pos2::new(100.0, 100.0);
        a.model_drag_begin(from, &screen, ASPECT);
        a.model_drag_keys(
            keys(|k| k.fine = true),
            Some(from + egui::vec2(100.0, 0.0)),
            &screen,
            ASPECT,
        );
        let fine = translation(&a, id) - before;
        // 10 points at 0.019245 m per point.
        assert!((fine.x - 0.19245).abs() < 1e-3, "{fine:?}");
    }

    #[test]
    fn transform_tool_shows_all_handles_and_drags_anywhere_as_a_move() {
        let (mut a, id, screen) = cube_editor("transform_tool", 0.0);
        a.tool = Tool::Transform;
        let allowed = a.model_gizmo_allowed().unwrap();
        assert!(allowed.move_axes && allowed.move_planes && allowed.turn_axes[0]);
        assert!(allowed.resize_all && !allowed.turn_free);
        let before = translation(&a, id);
        let from = Pos2::new(100.0, 100.0);
        a.model_drag_begin(from, &screen, ASPECT);
        a.model_drag_keys(
            keys(|_| {}),
            Some(from + egui::vec2(30.0, 0.0)),
            &screen,
            ASPECT,
        );
        a.finish_model_drag();
        assert!(translation(&a, id).x > before.x + 0.3);
        a.tool = Tool::Turn;
        assert!(
            a.model_gizmo_allowed().unwrap().turn_free,
            "Turn turns freely inside the rings"
        );
    }

    #[test]
    fn z_puts_the_handles_on_the_origin_of_the_thing_picked_last() {
        let (mut a, first, _) = cube_editor("handle_place", 0.0);
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 2.0 });
        let second = a.models.doc.active.unwrap();
        a.models
            .doc
            .list
            .get_mut(second)
            .unwrap()
            .transform
            .translation += Vec3::new(4.0, 0.0, 0.0);
        a.models.doc.picked = [first, second].into_iter().collect();
        let middle = a.model_pivot().unwrap();
        a.toggle_handle_place();
        let origin = a.model_pivot().unwrap();
        assert!((origin - translation(&a, second)).length() < 1e-5);
        assert!((middle - origin).length() > 1.0);
        a.toggle_handle_space();
        assert_eq!(a.gizmo.space, Space::Local);
    }
}
