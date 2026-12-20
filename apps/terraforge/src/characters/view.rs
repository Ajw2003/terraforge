//! The character in the 3D view: sending the model to the GPU, drawing the
//! joint markers and bones over it, and dragging them with the mouse.

use super::rig_controls::{Handle as RigHandle, circle_points};
use super::{CharacterState, Drag, DragWhat, PoseGizmoDrag, Preview, RigStep};
use crate::app::{EditorApp, Tool};
use crate::gizmo::{self, Allowed, Change, DragStart, Handle, Screen, Space};
use crate::history::Snapshot;
use crate::layout::Mode;
use crate::things::{Thing, change_bone};
use eframe::egui::{self, Align2, Color32, FontId, PointerButton, Pos2, Rect, Stroke};
use tf_anim::controls;
use tf_anim::rig::MarkerId;
use tf_anim::weights::WeightOptions;
use tf_anim::{Character, Pose, Skeleton, ik};
use tf_core::FlyCamera;
use tf_core::glam::{Mat4, Quat, Vec2, Vec3};
use tf_render::{MaterialMeshVertex, ModelVertex, SceneMaterial, ViewportRenderer, wgpu};

/// Ghost colours, always explained in words on screen.
const GHOST_BEFORE: Color32 = Color32::from_rgb(225, 110, 105);
const GHOST_AFTER: Color32 = Color32::from_rgb(120, 200, 130);

/// How close, in screen points, the mouse must be to pick a dot or bone.
const PICK_RADIUS: f32 = 12.0;

/// Where to look for a handle: where the press began on the frame a drag
/// starts (the pointer has moved a few pixels by then), else the pointer.
fn pick_point(ui: &egui::Ui, response: &egui::Response) -> Option<egui::Pos2> {
    if response.drag_started_by(PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        return Some(origin);
    }
    response.hover_pos()
}

/// What the GPU was last sent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Uploaded {
    generation: u64,
    pose: Option<Pose>,
    /// Some when weight colours are shown: the picked bone, if any.
    weights: Option<Option<usize>>,
    placement: Mat4,
    /// The material it is drawn with, by its key.
    material: Option<u64>,
}

/// The 3D view's id for the character's material mesh.
const CHARACTER_MESH: u64 = 1 << 62;

/// Calm colours for "which bone moves this part". Muted so none shouts.
const BONE_COLOURS: [[f32; 3]; 8] = [
    [0.44, 0.62, 0.80],
    [0.80, 0.66, 0.40],
    [0.50, 0.70, 0.52],
    [0.72, 0.52, 0.66],
    [0.46, 0.70, 0.72],
    [0.78, 0.54, 0.48],
    [0.62, 0.62, 0.42],
    [0.56, 0.56, 0.74],
];
const WEIGHT_NONE: [f32; 3] = [0.30, 0.31, 0.33];
const WEIGHT_FULL: [f32; 3] = [0.88, 0.72, 0.42];

fn vertex_colours(ch: &Character, weights: Option<Option<usize>>) -> Vec<[f32; 3]> {
    match (weights, &ch.skin) {
        (Some(Some(bone)), Some(skin)) => skin
            .influence_of(bone)
            .into_iter()
            .map(|w| {
                let w = w.clamp(0.0, 1.0);
                std::array::from_fn(|i| WEIGHT_NONE[i] + (WEIGHT_FULL[i] - WEIGHT_NONE[i]) * w)
            })
            .collect(),
        (Some(None), Some(skin)) => skin
            .strongest_bone()
            .into_iter()
            .map(|b| BONE_COLOURS[b % BONE_COLOURS.len()])
            .collect(),
        _ => ch.mesh.colors.clone(),
    }
}

impl CharacterState {
    /// Send the model to the GPU, posed, if anything changed since last time.
    /// Draws it with `material` if one is given, except while weight
    /// colours are shown. Returns a problem to show, if the material could
    /// not be used.
    pub fn upload(
        &mut self,
        renderer: &mut ViewportRenderer,
        placement: Mat4,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: Option<&SceneMaterial>,
    ) -> Option<String> {
        let Some(ch) = self.shown() else {
            if self.uploaded.take().is_some() {
                renderer.clear_model();
                renderer.remove_material_mesh(CHARACTER_MESH);
            }
            return None;
        };
        let pose = self.view_pose();
        let weights = (self.show_weights && ch.is_rigged()).then_some(self.selected_bone);
        self.send(renderer, placement, device, queue, material, pose, weights)
    }

    /// Send the model in `pose` (None: its rest shape) and its own colours,
    /// for a saved picture. The 3D view sends its own pose again next frame,
    /// because what was sent no longer matches it.
    pub fn upload_pose(
        &mut self,
        renderer: &mut ViewportRenderer,
        placement: Mat4,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: Option<&SceneMaterial>,
        pose: Option<Pose>,
    ) -> Option<String> {
        self.send(renderer, placement, device, queue, material, pose, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn send(
        &mut self,
        renderer: &mut ViewportRenderer,
        placement: Mat4,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material: Option<&SceneMaterial>,
        pose: Option<Pose>,
        weights: Option<Option<usize>>,
    ) -> Option<String> {
        let ch = self.shown()?;
        let generation = self.shape_generation();
        let material = material.filter(|_| weights.is_none());
        let now = Uploaded {
            generation,
            pose,
            weights,
            placement,
            material: material.map(|m| m.key),
        };
        if self.uploaded.as_ref() == Some(&now) {
            return None;
        }
        let new_shape = self
            .uploaded
            .as_ref()
            .is_none_or(|u| u.generation != now.generation || u.material != now.material);
        let (positions, normals) = ch.deformed(now.pose.as_ref());
        let mut problem = None;
        if let Some(material) = material {
            let unwrap = match &self.box_unwrap {
                Some((g, u)) if *g == generation => u.clone(),
                _ => {
                    let rest: Vec<[f32; 3]> =
                        ch.mesh.positions.iter().map(|p| p.to_array()).collect();
                    let u = std::sync::Arc::new(tf_material::box_unwrap(&rest, &ch.mesh.indices));
                    self.box_unwrap = Some((generation, u.clone()));
                    u
                }
            };
            let colours = vertex_colours(&ch, None);
            let vertices: Vec<MaterialMeshVertex> = unwrap
                .source
                .iter()
                .zip(&unwrap.uvs)
                .map(|(&i, uv)| {
                    let i = i as usize;
                    MaterialMeshVertex {
                        position: placement.transform_point3(positions[i]).to_array(),
                        normal: placement
                            .transform_vector3(normals[i])
                            .normalize_or_zero()
                            .to_array(),
                        color: colours.get(i).copied().unwrap_or([1.0; 3]),
                        uv: *uv,
                        ..Default::default()
                    }
                })
                .collect();
            let sent = !new_shape
                && renderer.update_material_mesh_vertices(queue, CHARACTER_MESH, &vertices);
            if !sent
                && let Err(e) = renderer.set_material_mesh(
                    device,
                    queue,
                    CHARACTER_MESH,
                    &vertices,
                    &unwrap.indices,
                    material,
                )
            {
                // Show it in its own colours, and say why once: `now` keeps
                // the material's key, so this is not tried again every frame.
                problem = Some(format!("The character's material cannot be shown: {e}"));
            } else {
                renderer.clear_model();
                self.uploaded = Some(now);
                return None;
            }
        }
        renderer.remove_material_mesh(CHARACTER_MESH);
        let colours = vertex_colours(&ch, weights);
        let vertices: Vec<ModelVertex> = positions
            .iter()
            .zip(&normals)
            .zip(&colours)
            .map(|((p, n), c)| ModelVertex {
                position: placement.transform_point3(*p).to_array(),
                normal: placement
                    .transform_vector3(*n)
                    .normalize_or_zero()
                    .to_array(),
                color: *c,
            })
            .collect();
        if new_shape || !renderer.update_model_vertices(queue, &vertices) {
            renderer.set_model(device, &vertices, &ch.mesh.indices);
        }
        self.uploaded = Some(now);
        problem
    }
}

/// Turns world points into screen points and back.
struct ViewMath {
    camera: FlyCamera,
    view_proj: Mat4,
    rect: Rect,
    aspect: f32,
}

impl ViewMath {
    fn new(camera: &FlyCamera, rect: Rect) -> Self {
        let aspect = rect.width() / rect.height().max(1.0);
        Self {
            camera: camera.clone(),
            view_proj: camera.view_projection(aspect),
            rect,
            aspect,
        }
    }

    fn to_screen(&self, p: Vec3) -> Option<Pos2> {
        let c = self.view_proj * p.extend(1.0);
        if c.w <= 1e-4 {
            return None; // behind the camera
        }
        let n = c.truncate() / c.w;
        Some(egui::pos2(
            self.rect.min.x + (n.x * 0.5 + 0.5) * self.rect.width(),
            self.rect.min.y + (0.5 - n.y * 0.5) * self.rect.height(),
        ))
    }

    /// The line from the camera through the mouse: (start, direction).
    fn ray(&self, pointer: Pos2) -> (Vec3, Vec3) {
        let uv = Vec2::new(
            (pointer.x - self.rect.min.x) / self.rect.width(),
            (pointer.y - self.rect.min.y) / self.rect.height(),
        );
        let ray = self.camera.screen_ray(uv, self.aspect);
        (ray.origin, ray.dir)
    }

    /// Where the mouse points, on the flat plane that faces the camera and
    /// passes through `through`. Used to drag things in 3D with a 2D mouse.
    fn on_facing_plane(&self, pointer: Pos2, through: Vec3) -> Option<Vec3> {
        let uv = Vec2::new(
            (pointer.x - self.rect.min.x) / self.rect.width(),
            (pointer.y - self.rect.min.y) / self.rect.height(),
        );
        let ray = self.camera.screen_ray(uv, self.aspect);
        let normal = self.camera.forward();
        let denom = ray.dir.dot(normal);
        if denom.abs() < 1e-6 {
            return None;
        }
        let t = (through - ray.origin).dot(normal) / denom;
        (t > 0.0).then(|| ray.at(t))
    }

    /// Where the mouse points on the level plane at height `y` (the ground
    /// under the character), for sliding the ground ring.
    fn on_level_plane(&self, pointer: Pos2, y: f32) -> Option<Vec3> {
        let uv = Vec2::new(
            (pointer.x - self.rect.min.x) / self.rect.width(),
            (pointer.y - self.rect.min.y) / self.rect.height(),
        );
        let ray = self.camera.screen_ray(uv, self.aspect);
        if ray.dir.y.abs() < 1e-4 {
            return None;
        }
        let t = (y - ray.origin.y) / ray.dir.y;
        (t > 0.0).then(|| ray.at(t))
    }
}

/// How far `p` is from a line through `points`, on screen.
fn distance_to_polyline(p: Pos2, points: &[Pos2]) -> f32 {
    points
        .windows(2)
        .map(|w| distance_to_segment(p, w[0], w[1]))
        .fold(f32::MAX, f32::min)
}

fn distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// How dragging a bone moves it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reach {
    /// Move the whole body (the top bone).
    Shift,
    /// Hand or foot: the two bones above bend so it reaches the mouse.
    Limb,
    /// End of a snake or tail: the bones before it bend to follow.
    Chain(Vec<usize>),
    /// Any other bone turns to point at the mouse.
    Point,
}

pub(crate) fn reach_of(skel: &Skeleton, bone: usize) -> Reach {
    let b = &skel.bones[bone];
    let Some(parent) = b.parent else {
        return Reach::Shift;
    };
    let hand_or_foot = matches!(
        b.unity.as_deref(),
        Some("LeftHand" | "RightHand" | "LeftFoot" | "RightFoot")
    ) || b.name.ends_with("Foot");
    if hand_or_foot && skel.bones[parent].parent.is_some() {
        return Reach::Limb;
    }
    let is_end = skel.children(bone).next().is_none();
    if is_end && b.name.starts_with("Segment") {
        return Reach::Chain(ik::chain_to(skel, bone, skel.len()));
    }
    if is_end && b.name.starts_with("Tail") {
        return Reach::Chain(ik::chain_to(skel, bone, 3));
    }
    Reach::Point
}

/// "Left upper arm (start)" becomes "Moved the left upper arm marker".
fn marker_history_line(label: &str) -> String {
    if let Some(base) = label.strip_suffix(" (start)") {
        format!("Moved the {} marker", base.to_lowercase())
    } else if let Some(base) = label.strip_suffix(" (end)") {
        format!("Moved the end of the {} marker", base.to_lowercase())
    } else {
        format!("Moved the {} marker", label.to_lowercase())
    }
}

impl EditorApp {
    /// Move the clip time forward while a clip plays.
    pub fn advance_playback(&mut self, ui: &egui::Ui, dt: f32) {
        if !self.chars.playing {
            return;
        }
        let Some(clip) = self.chars.active_clip() else {
            self.chars.playing = false;
            return;
        };
        let (length, looping) = (clip.length, clip.looping);
        let t = self.chars.time + dt * self.chars.speed;
        if looping {
            self.chars.time = if length > 0.0 {
                t.rem_euclid(length)
            } else {
                0.0
            };
        } else if t >= length {
            self.chars.time = length;
            self.chars.playing = false;
        } else {
            self.chars.time = t;
        }
        ui.ctx().request_repaint();
    }

    /// Mouse work on the character: picking and dragging markers and bones.
    pub fn character_input(&mut self, ui: &egui::Ui, response: &egui::Response) {
        self.chars.hovered = None;
        self.chars.hovered_handle = None;
        self.refresh_joint_rings();
        // Markers move while the ghost markers or the ghost skeleton show
        // too, so the dots can be set right before they are kept.
        let preview_ok = match &self.chars.preview {
            None => true,
            Some(Preview::Markers(_) | Preview::Skeleton(_)) => self.tool == Tool::Markers,
            Some(_) => false,
        };
        let active = self.mode == Mode::Characters && preview_ok;
        if !active || !matches!(self.tool, Tool::Markers | Tool::AddJoints | Tool::Pose) {
            // A slider drag in the Inspector is not this view's to end.
            if self
                .chars
                .drag
                .as_ref()
                .is_some_and(|d| d.what != DragWhat::Slider)
            {
                self.chars.drag = None;
                self.chars.pose_gizmo = None;
            }
            return;
        }
        let view = ViewMath::new(&self.camera, response.rect);
        let placement = self.character_placement();
        match self.tool {
            Tool::Markers | Tool::AddJoints => self.marker_input(ui, response, &view, placement),
            Tool::Pose => self.bone_input(ui, response, &view, placement),
            _ => {}
        }
        if response.drag_stopped_by(PointerButton::Primary) {
            self.finish_drag();
        }
    }

    /// The Add joints tool's click on the model (not on a dot or a handle).
    fn add_joint_click(&mut self, view: &ViewMath, placement: Mat4, pointer: Pos2) {
        let to_model = placement.inverse();
        let (origin, dir) = view.ray(pointer);
        let fallback = self
            .chars
            .selected_marker
            .zip(self.chars.doc.markers.as_ref())
            .and_then(|(id, m)| {
                view.on_facing_plane(pointer, placement.transform_point3(m.get(m.resolve(id))))
            })
            .map(|p| to_model.transform_point3(p));
        self.add_joint_at(
            to_model.transform_point3(origin),
            to_model.transform_vector3(dir),
            fallback,
        );
    }

    fn marker_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &ViewMath,
        placement: Mat4,
    ) {
        let Some(markers) = self.chars.shown_markers() else {
            if response.clicked_by(PointerButton::Primary) {
                self.message = if self.chars.doc.is_rigged() {
                    "This skeleton came in the model file, so it has no joint markers. Use Pose bones to move its bones.".into()
                } else {
                    "There are no joint markers yet. Pick the body type in the Inspector first."
                        .into()
                };
            }
            return;
        };
        let screen = self.model_screen(view.rect, view.aspect);
        let at = pick_point(ui, response);
        // The picked dot's handles come before the dots, as in Model mode.
        let on_gizmo = at.and_then(|p| self.marker_gizmo_hit(&screen, view.aspect, p));
        let dragging = self.chars.drag.is_some();
        let dot_under = at.filter(|_| !dragging).and_then(|p| {
            markers
                .handles()
                .into_iter()
                .filter_map(|(id, pos, label)| {
                    let d = view.to_screen(placement.transform_point3(pos))?.distance(p);
                    (d <= PICK_RADIUS).then_some((d, id, label))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
        });
        // A drag on a handle wins over a dot under it; a click picks the dot.
        let nearest = dot_under.clone().filter(|_| on_gizmo.is_none());
        if let Some((_, _, label)) = &nearest {
            self.chars.hovered = Some(label.clone());
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if self.chars.drag.is_none() {
            if on_gizmo != self.gizmo.hovered
                && let Some(h) = on_gizmo
            {
                self.message = format!(
                    "{}: drag it. Ctrl: steps, Shift: fine, Esc: put back.",
                    h.name()
                );
            }
            self.gizmo.hovered = on_gizmo;
            if on_gizmo.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }

        if response.drag_started_by(PointerButton::Primary) {
            if let Some(handle) = on_gizmo
                && let Some(id) = self.chars.selected_marker
            {
                self.marker_drag_begin(id, handle, at.unwrap_or_default());
            } else if let Some((_, id, _)) = nearest {
                // Dragging the dot itself moves it freely, like the centre
                // handle, from where it was grabbed.
                self.chars.selected_marker = Some(id);
                self.marker_drag_begin(id, Handle::MoveFree, at.unwrap_or_default());
            }
        } else if response.clicked_by(PointerButton::Primary) {
            match (dot_under, on_gizmo) {
                (Some((_, id, _)), _) => self.chars.selected_marker = Some(id),
                (None, Some(_)) => {} // a click on a handle keeps the dot picked
                (None, None) if self.tool == Tool::AddJoints && self.chars.preview.is_none() => {
                    if let Some(pointer) = response.interact_pointer_pos() {
                        self.add_joint_click(view, placement, pointer);
                    }
                }
                (None, None) => self.chars.selected_marker = None,
            }
        }
        if self.chars.selected_marker.is_some()
            && self.chars.drag.is_none()
            && self.chars.preview.is_none()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
        {
            self.remove_picked_joint();
        }

        // egui drops a drag on Esc without saying it stopped, so look for
        // Esc and a right click whenever a drag runs.
        let running = matches!(
            self.chars.drag.as_ref().map(|d| d.what),
            Some(DragWhat::Marker(_))
        );
        if !running {
            return;
        }
        let keys = gizmo::drag_keys(ui.ctx());
        if keys.cancel {
            self.cancel_marker_drag();
            return;
        }
        let Some(pointer) = response.interact_pointer_pos() else {
            return;
        };
        if !response.dragged_by(PointerButton::Primary) {
            return;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some((axis, plane)) = keys.axis {
            self.marker_gizmo_switch(axis, plane);
        }
        let point = self.gizmo.steer(pointer, keys.fine);
        self.marker_drag_update(point, keys.snap, &screen, view.aspect);
    }

    /// What a joint marker's handles may do: move along an axis, across a
    /// plane or freely. A joint is a point, so it has no turn or size.
    pub(crate) fn marker_gizmo_allowed() -> Allowed {
        Allowed {
            move_axes: true,
            move_planes: true,
            move_free: true,
            ..Default::default()
        }
    }

    /// The handles on the picked joint marker: the marker, its place in the
    /// world and the handles' turn. None when they are not shown.
    pub(crate) fn marker_gizmo(&self) -> Option<(MarkerId, Vec3, Quat)> {
        if self.mode != Mode::Characters || !matches!(self.tool, Tool::Markers | Tool::AddJoints) {
            return None;
        }
        let id = self.chars.selected_marker?;
        let markers = self.chars.shown_markers()?;
        let pos = markers
            .handles()
            .into_iter()
            .find(|(h, _, _)| *h == id)
            .map(|(_, p, _)| p)?;
        let placement = self.character_placement();
        let orientation = match self.gizmo.space {
            Space::World => Quat::IDENTITY,
            Space::Local => placement.to_scale_rotation_translation().1,
        };
        Some((id, placement.transform_point3(pos), orientation))
    }

    /// The picked marker's handle under `at`, if its handles show.
    pub(crate) fn marker_gizmo_hit(
        &self,
        screen: &Screen,
        aspect: f32,
        at: Pos2,
    ) -> Option<Handle> {
        let (_, pivot, orientation) = self.marker_gizmo()?;
        let view = gizmo::View {
            screen,
            camera: &self.camera,
            aspect,
            pivot,
            orientation,
            allowed: Self::marker_gizmo_allowed(),
        };
        gizmo::hit(&view, at)
    }

    /// Start moving marker `id` on `handle`, pressed at `at`.
    pub(crate) fn marker_drag_begin(&mut self, id: MarkerId, handle: Handle, at: Pos2) {
        let Some(markers) = self.chars.shown_markers() else {
            return;
        };
        let Some((_, pos, label)) = markers.handles().into_iter().find(|(h, _, _)| *h == id) else {
            return;
        };
        let placement = self.character_placement();
        let orientation = match self.gizmo.space {
            Space::World => Quat::IDENTITY,
            Space::Local => placement.to_scale_rotation_translation().1,
        };
        self.chars.marker_drag_start = Some(markers.clone());
        self.chars.selected_marker = Some(id);
        self.chars.drag = Some(Drag {
            before: self.chars.doc.clone(),
            label: marker_history_line(&label),
            what: DragWhat::Marker(id),
            moved: false,
        });
        self.chars.pose_gizmo = Some(PoseGizmoDrag {
            start: DragStart {
                handle,
                pivot: placement.transform_point3(pos),
                orientation,
                at,
            },
            first: handle,
            placement,
        });
        // The handle stays under the mouse, so letting go doesn't swap the
        // drag's result in the status bar for the handle's name.
        self.gizmo.hovered = Some(handle);
        self.gizmo.begin_steer(at);
    }

    /// Carry on a marker drag with the drag point at `at`. `ctrl` snaps.
    pub(crate) fn marker_drag_update(
        &mut self,
        at: Pos2,
        ctrl: bool,
        screen: &Screen,
        aspect: f32,
    ) {
        let Some(g) = self.chars.pose_gizmo else {
            return;
        };
        let view = gizmo::View {
            screen,
            camera: &self.camera,
            aspect,
            pivot: g.start.pivot,
            orientation: g.start.orientation,
            allowed: Self::marker_gizmo_allowed(),
        };
        let change = gizmo::drag(&view, &g.start, at, ctrl);
        self.marker_drag_apply(change);
    }

    /// Put `change` onto the dragged marker, from where it was when the
    /// drag began, and say it in the status bar.
    pub(crate) fn marker_drag_apply(&mut self, change: Change) {
        let (Some(g), Some(drag)) = (self.chars.pose_gizmo, &self.chars.drag) else {
            return;
        };
        let DragWhat::Marker(id) = drag.what else {
            return;
        };
        let Change::Move(d) = change else { return };
        let Some(start) = self.chars.marker_drag_start.clone() else {
            return;
        };
        let to_model = g.placement.inverse();
        let target = to_model.transform_point3(g.start.pivot + d);
        let mirror = self.chars.mirror;
        let Some(markers) = self.chars.shown_markers_mut() else {
            return;
        };
        // From the start each time, so a mirrored dot ends where it should.
        *markers = start;
        markers.set(id, target, mirror);
        let moved = d != Vec3::ZERO;
        // The ghost skeleton follows the dots it is made from.
        if let Some(Preview::Skeleton(_)) = &self.chars.preview
            && let Some(m) = &self.chars.doc.markers
        {
            self.chars.preview = Some(Preview::Skeleton(tf_anim::rig::build_skeleton(m)));
        }
        if let Some(drag) = &mut self.chars.drag {
            drag.moved |= moved;
        }
        self.message = change.readout_on(Some(g.start.handle));
    }

    /// X, Y or Z during a marker drag: keep to that axis (with Shift, the
    /// flat plane across it), from the press.
    fn marker_gizmo_switch(&mut self, axis: gizmo::Axis3, plane: bool) {
        let allowed = Self::marker_gizmo_allowed();
        let Some(g) = &mut self.chars.pose_gizmo else {
            return;
        };
        let now = g.start.handle;
        let first = (g.first != Handle::MoveFree).then_some(g.first);
        if let Some(to) =
            gizmo::switch_handle(gizmo::Kind::Move, Some(now), first, axis, plane, &allowed)
        {
            g.start.handle = to.unwrap_or(Handle::MoveFree);
            self.gizmo.hovered = None;
        }
    }

    /// Esc or a right click during a marker drag: the dots go back.
    pub(crate) fn cancel_marker_drag(&mut self) {
        self.chars.pose_gizmo = None;
        self.gizmo.steer = None;
        let start = self.chars.marker_drag_start.take();
        if let Some(drag) = self.chars.drag.take() {
            self.chars.doc = drag.before;
            if let (Some(Preview::Markers(m)), Some(start)) = (&mut self.chars.preview, start) {
                *m = start;
            }
            if let Some(Preview::Skeleton(_)) = &self.chars.preview
                && let Some(m) = &self.chars.doc.markers
            {
                self.chars.preview = Some(Preview::Skeleton(tf_anim::rig::build_skeleton(m)));
            }
            self.message = "Put it back as it was. Nothing changed.".into();
        }
    }

    fn bone_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &ViewMath,
        placement: Mat4,
    ) {
        let Some(ch) = self.chars.doc.character.clone() else {
            return;
        };
        let Some(skel) = ch.skeleton.as_ref().filter(|_| ch.is_rigged()) else {
            if response.clicked_by(PointerButton::Primary) {
                self.message =
                    "This model has no skeleton yet. Follow the Guide to make one.".into();
            }
            return;
        };
        let screen = self.model_screen(view.rect, view.aspect);
        let at = pick_point(ui, response);
        let on_gizmo = at.is_some_and(|p| self.pose_gizmo_hit(&screen, view.aspect, p).is_some());
        // The IK squares, diamonds and the ground ring come before bones;
        // the picked bone's gizmo comes before them.
        let rig_hit = at
            .filter(|_| !on_gizmo && self.chars.drag.is_none())
            .and_then(|p| self.rig_handle_near(view, placement, p));
        let nearest = at
            .filter(|_| rig_hit.is_none())
            .and_then(|p| self.bone_line_near(view, placement, p));
        if let Some(h) = rig_hit {
            self.chars.hovered = Some(h.label());
            self.chars.hovered_handle = Some(h);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        } else if let Some(b) = nearest {
            self.chars.hovered = Some(skel.bones[b].label.clone());
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if self.chars.drag.is_none() {
            let hovered = at.and_then(|p| self.pose_gizmo_hit(&screen, view.aspect, p));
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

        if response.drag_started_by(PointerButton::Primary) {
            if let Some(h) = rig_hit {
                self.rig_drag_begin(h);
            } else if let Some(at) = at {
                self.pose_drag_begin(at, nearest, &screen, view.aspect);
            }
        } else if response.clicked_by(PointerButton::Primary) && rig_hit.is_none() {
            self.pose_click(at, nearest, &screen, view.aspect);
        }

        // egui drops a drag on Esc without saying it stopped, so look
        // for Esc and a right click whenever a drag runs.
        let keys = if self.chars.drag.is_some() {
            gizmo::drag_keys(ui.ctx())
        } else {
            gizmo::DragKeys::default()
        };
        if keys.cancel {
            self.cancel_pose_drag();
            return;
        }
        let Some(pointer) = response.interact_pointer_pos() else {
            return;
        };
        if !response.dragged_by(PointerButton::Primary) || self.chars.drag.is_none() {
            return;
        }
        if self.chars.pose_gizmo.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some((axis, plane)) = keys.axis {
                self.pose_gizmo_switch(axis, plane);
            }
            let point = self.gizmo.steer(pointer, keys.fine);
            self.pose_gizmo_update(point, keys.snap, &screen, view.aspect);
            return;
        }
        if let Some(DragWhat::Handle(h)) = self.chars.drag.as_ref().map(|d| d.what) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            self.chars.hovered_handle = Some(h);
            self.rig_handle_drag(h, pointer, response.drag_delta(), view, placement);
            return;
        }
        if self.bone_line_drag(pointer, view, placement) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }

    /// The bone line within `PICK_RADIUS` of `p`, nearest first.
    fn bone_line_near(&self, view: &ViewMath, placement: Mat4, p: Pos2) -> Option<usize> {
        let skel = self.chars.doc.skeleton()?;
        let shown = self.chars.view_pose()?;
        let controls = self.has_rig_controls();
        let modes = self.chars.doc.chain_modes;
        let rings = self.joint_ring_sizes();
        shown
            .bone_segments(skel)
            .iter()
            .enumerate()
            .filter(|(i, _)| !controls || modes.ik_chain_of(skel, *i).is_none())
            .filter_map(|(i, (a, b))| {
                let sa = view.to_screen(placement.transform_point3(*a))?;
                let sb = view.to_screen(placement.transform_point3(*b))?;
                let mut d = distance_to_segment(p, sa, sb);
                // The joint's circle grabs the bone too.
                if controls && let Some(r) = rings.and_then(|r| r.get(i)) {
                    let ring: Vec<Pos2> = circle_points(*a, *b - *a, *r, 24)
                        .into_iter()
                        .filter_map(|q| view.to_screen(placement.transform_point3(q)))
                        .collect();
                    d = d.min(distance_to_polyline(p, &ring));
                }
                (d <= PICK_RADIUS).then_some((d, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }

    /// Whether hand or foot `b` ends an arm or leg the plugin's controls
    /// have switched to FK, so it only turns and never pulls the limb.
    fn limb_in_fk(&self, skel: &Skeleton, b: usize) -> bool {
        let modes = self.chars.doc.chain_modes;
        self.has_rig_controls()
            && controls::Chain::ALL.into_iter().any(|c| {
                modes.get(c) == controls::ChainMode::Fk
                    && c.bones(skel).is_some_and(|bones| bones[2] == b)
            })
    }

    /// The handles the Pose tool shows on bone `b`: rings on any bone, and
    /// arrows and the centre dot too on the root, hands and feet.
    pub(crate) fn pose_gizmo_allowed(&self, b: usize) -> Option<Allowed> {
        let skel = self
            .chars
            .doc
            .skeleton()
            .filter(|s| b < s.len() && self.chars.doc.is_rigged())?;
        let moves = match reach_of(skel, b) {
            Reach::Shift => true,
            Reach::Limb => !self.limb_in_fk(skel, b),
            _ => false,
        };
        Some(Allowed {
            move_axes: moves,
            move_free: moves,
            turn_axes: [true; 3],
            turn_view: true,
            ..Default::default()
        })
    }

    /// The Pose tool's gizmo on the picked bone: the bone, its joint in the
    /// world, the gizmo's turn and its handles. None when it is not shown.
    fn pose_gizmo(&self) -> Option<(usize, Vec3, Quat, Allowed)> {
        if self.mode != Mode::Characters || self.tool != Tool::Pose || self.chars.preview.is_some()
        {
            return None;
        }
        let b = self.chars.selected_bone?;
        let allowed = self.pose_gizmo_allowed(b)?;
        let place = self.thing_place(Thing::Bone(b))?;
        let orientation = match self.gizmo.space {
            Space::World => Quat::IDENTITY,
            Space::Local => place.turn,
        };
        Some((b, place.position, orientation, allowed))
    }

    /// The Pose tool's handle under `at`, if its gizmo shows.
    fn pose_gizmo_hit(&self, screen: &Screen, aspect: f32, at: Pos2) -> Option<Handle> {
        let (_, pivot, orientation, allowed) = self.pose_gizmo()?;
        let view = gizmo::View {
            screen,
            camera: &self.camera,
            aspect,
            pivot,
            orientation,
            allowed,
        };
        gizmo::hit(&view, at)
    }

    /// A Pose-tool click at `at` with no drag: a click on a handle keeps
    /// the bone picked (handles win over bone lines, as for a drag); else
    /// it picks the bone line `nearest`, or no bone.
    pub(crate) fn pose_click(
        &mut self,
        at: Option<Pos2>,
        nearest: Option<usize>,
        screen: &Screen,
        aspect: f32,
    ) {
        if at.is_some_and(|p| self.pose_gizmo_hit(screen, aspect, p).is_some()) {
            return;
        }
        self.pick_bone_quietly(nearest);
    }

    /// A Pose-tool drag pressed at `at`: on a gizmo handle when one is
    /// there, else today's drag of the bone line `nearest`.
    pub(crate) fn pose_drag_begin(
        &mut self,
        at: Pos2,
        nearest: Option<usize>,
        screen: &Screen,
        aspect: f32,
    ) {
        let Some(skel) = self.chars.doc.skeleton() else {
            return;
        };
        if let Some(handle) = self.pose_gizmo_hit(screen, aspect, at)
            && let Some((b, pivot, orientation, _)) = self.pose_gizmo()
        {
            let verb = match handle {
                Handle::MoveAxis(_) | Handle::MoveFree => "Moved",
                _ => "Turned",
            };
            let bone = skel.bones[b].label.to_lowercase();
            let label = self.pose_drag_label(verb, &bone);
            self.chars.drag = Some(Drag {
                before: self.chars.doc.clone(),
                label,
                what: DragWhat::Bone(b),
                moved: false,
            });
            self.chars.pose_gizmo = Some(PoseGizmoDrag {
                start: DragStart {
                    handle,
                    pivot,
                    orientation,
                    at,
                },
                first: handle,
                placement: self.character_placement(),
            });
            self.gizmo.begin_steer(at);
            return;
        }
        let Some(b) = nearest else { return };
        let bone = skel.bones[b].label.to_lowercase();
        self.pick_bone_quietly(Some(b));
        let label = self.pose_drag_label("Posed", &bone);
        self.chars.drag = Some(Drag {
            before: self.chars.doc.clone(),
            label,
            what: DragWhat::Bone(b),
            moved: false,
        });
    }

    /// The History line for a Pose-tool drag on `bone`. While a clip is
    /// edited the drag keys it at the play head, on a whole frame, so
    /// playback stops there first.
    fn pose_drag_label(&mut self, verb: &str, bone: &str) -> String {
        if self.edit_clip_index().is_some() {
            self.chars.playing = false;
            self.chars.time = self.key_time();
            format!("Keyed the {bone} at {:.2} s", self.chars.time)
        } else {
            format!("{verb} the {bone}")
        }
    }

    /// Esc or a right click during a Pose drag: the pose goes back as it was.
    pub(crate) fn cancel_pose_drag(&mut self) {
        self.chars.pose_gizmo = None;
        self.gizmo.steer = None;
        if let Some(drag) = self.chars.drag.take() {
            self.chars.doc = drag.before;
            self.message = "Put it back as it was. Nothing changed.".into();
        }
    }

    /// X, Y or Z during a Pose handle drag: keep to that axis, from the press.
    fn pose_gizmo_switch(&mut self, axis: gizmo::Axis3, plane: bool) {
        let Some(DragWhat::Bone(b)) = self.chars.drag.as_ref().map(|d| d.what) else {
            return;
        };
        let allowed = self.pose_gizmo_allowed(b).unwrap_or_default();
        let Some(g) = &mut self.chars.pose_gizmo else {
            return;
        };
        let now = g.start.handle;
        match gizmo::switch_handle(now.kind(), Some(now), Some(g.first), axis, plane, &allowed) {
            Some(to) => {
                g.start.handle = to.unwrap_or(g.first);
                self.gizmo.hovered = None;
            }
            None if g.first != now => {}
            None => {
                self.message = format!("This bone can't do that along {}.", axis.label());
            }
        }
    }

    /// Carry on a gizmo drag with the drag point at `at`. `ctrl` snaps.
    pub(crate) fn pose_gizmo_update(&mut self, at: Pos2, ctrl: bool, screen: &Screen, aspect: f32) {
        let Some(g) = self.chars.pose_gizmo else {
            return;
        };
        let Some(DragWhat::Bone(b)) = self.chars.drag.as_ref().map(|d| d.what) else {
            return;
        };
        let view = gizmo::View {
            screen,
            camera: &self.camera,
            aspect,
            pivot: g.start.pivot,
            orientation: g.start.orientation,
            allowed: self.pose_gizmo_allowed(b).unwrap_or_default(),
        };
        let change = gizmo::drag(&view, &g.start, at, ctrl);
        self.pose_gizmo_apply(change);
    }

    /// Put `change` onto the dragged bone, from the pose shown at the
    /// drag's start, as Model mode does for bones, and say it in the status
    /// bar. Like a bone-line drag it keys the edited clip at the play head,
    /// else changes the pose.
    pub(crate) fn pose_gizmo_apply(&mut self, change: Change) {
        let Some(g) = self.chars.pose_gizmo else {
            return;
        };
        let Some(drag) = &self.chars.drag else {
            return;
        };
        let DragWhat::Bone(b) = drag.what else { return };
        let start = drag.before.clone();
        let Some(skel) = start.skeleton().filter(|s| b < s.len()).cloned() else {
            return;
        };
        let base = self.pose_to_change(&start, &skel);
        let mut pose = base.clone();
        change_bone(&skel, &mut pose, b, g.placement, change);
        let moved = pose != base;
        self.chars.doc = start;
        if moved {
            self.put_bone_pose(&base, pose);
        }
        if let Some(drag) = &mut self.chars.drag {
            drag.moved = moved;
        }
        self.message = change.readout_on(Some(g.start.handle));
    }

    /// Today's bone-line drag: the dragged bone follows the mouse at
    /// `pointer`. Returns whether it ran.
    fn bone_line_drag(&mut self, pointer: Pos2, view: &ViewMath, placement: Mat4) -> bool {
        let to_world = |p: Vec3| placement.transform_point3(p);
        let to_model = |p: Vec3| placement.inverse().transform_point3(p);
        let Some(ch) = self.chars.doc.character.clone() else {
            return false;
        };
        let Some(skel) = ch.skeleton.as_ref() else {
            return false;
        };
        let Some(shown) = self.chars.view_pose() else {
            return false;
        };
        let Some(drag) = &mut self.chars.drag else {
            return false;
        };
        let DragWhat::Bone(b) = drag.what else {
            return false;
        };
        drag.moved = true;
        let segments = shown.bone_segments(skel);
        let before = shown.clone();
        let mut pose = shown;
        let (joint, tip) = segments[b];
        let mut reach = reach_of(skel, b);
        if reach == Reach::Limb && !self.chars.anim.reach {
            reach = Reach::Point;
        }
        // With the plugin's controls, a hand or foot whose arm or leg is in
        // FK only turns, one bone at a time; in IK the arm or leg follows.
        if reach == Reach::Limb && self.limb_in_fk(skel, b) {
            reach = Reach::Point;
        }
        let keyed = match &reach {
            Reach::Limb => ik::chain_to(skel, b, 3),
            Reach::Chain(chain) => chain.clone(),
            Reach::Shift | Reach::Point => vec![b],
        };
        match reach {
            Reach::Shift => {
                if let Some(hit) = view.on_facing_plane(pointer, to_world(joint)) {
                    pose.local[b].translation += to_model(hit) - joint;
                }
            }
            Reach::Limb => {
                if let Some(hit) = view.on_facing_plane(pointer, to_world(joint)) {
                    ik::reach_two_bone(&mut pose, skel, b, to_model(hit), None);
                }
            }
            Reach::Chain(chain) => {
                if let Some(hit) = view.on_facing_plane(pointer, to_world(tip)) {
                    ik::reach_chain(&mut pose, skel, &chain, to_model(hit), 12);
                }
            }
            Reach::Point => {
                if let Some(hit) = view.on_facing_plane(pointer, to_world(tip)) {
                    ik::aim(&mut pose, skel, b, to_model(hit));
                }
            }
        }
        let mut keyed = keyed;
        keyed.extend(self.hold_feet_after(skel, &before, &mut pose, &keyed.clone()));
        self.set_shown_pose(pose, &keyed);
        true
    }

    /// The ground ring, the IK squares and the diamonds with a thin line to
    /// the elbow or knee they bend. Shapes differ, so colour is never the
    /// only sign; the one under the mouse is drawn thicker.
    #[allow(clippy::too_many_arguments)]
    fn draw_rig_handles(
        &self,
        painter: &egui::Painter,
        skel: &Skeleton,
        pose: &Pose,
        screen: &dyn Fn(Vec3) -> Option<Pos2>,
        accent: Color32,
        strong: Color32,
        weak: Color32,
    ) {
        let ctrls = self.rig_controls(skel, pose);
        let hot = self.chars.hovered_handle;
        let width = |h: RigHandle| if hot == Some(h) { 3.0 } else { 1.8 };
        if let Some(ring) = ctrls.ring {
            let line: Vec<Pos2> = circle_points(ring.centre, Vec3::Y, ring.radius, 48)
                .into_iter()
                .filter_map(screen)
                .collect();
            painter.line(line, Stroke::new(width(RigHandle::Ring), accent));
        }
        for c in &ctrls.ik {
            if let (Some(m), Some(p)) = (screen(c.middle), screen(c.pole)) {
                let dashes = egui::Shape::dashed_line(&[m, p], Stroke::new(1.0, weak), 4.0, 4.0);
                painter.extend(dashes);
                let h = RigHandle::Pole(c.chain);
                let r = if hot == Some(h) { 8.0 } else { 6.5 };
                let diamond = vec![
                    p + egui::vec2(0.0, -r),
                    p + egui::vec2(r, 0.0),
                    p + egui::vec2(0.0, r),
                    p + egui::vec2(-r, 0.0),
                ];
                painter.add(egui::Shape::convex_polygon(
                    diamond,
                    Color32::TRANSPARENT,
                    Stroke::new(width(h), strong),
                ));
            }
            if let Some(p) = screen(c.target) {
                let h = RigHandle::Target(c.chain);
                let side = if hot == Some(h) { 18.0 } else { 15.0 };
                painter.rect_stroke(
                    Rect::from_center_size(p, egui::vec2(side, side)),
                    1.0,
                    Stroke::new(width(h) + 0.4, accent),
                    egui::StrokeKind::Middle,
                );
            }
        }
    }

    /// The joint circle sizes for the character shown, if made.
    fn joint_ring_sizes(&self) -> Option<&Vec<f32>> {
        let ch = self.chars.doc.character.as_ref()?;
        let (key, sizes) = self.chars.joint_rings.as_ref()?;
        (*key == std::sync::Arc::as_ptr(ch) as usize).then_some(sizes)
    }

    /// The IK square or diamond, or the ground ring, within reach of `p`.
    fn rig_handle_near(&self, view: &ViewMath, placement: Mat4, p: Pos2) -> Option<RigHandle> {
        if !self.has_rig_controls() {
            return None;
        }
        let skel = self.chars.doc.skeleton()?;
        let shown = self.chars.view_pose()?;
        let ctrls = self.rig_controls(skel, &shown);
        let screen = |q: Vec3| view.to_screen(placement.transform_point3(q));
        let mut found: Vec<(f32, RigHandle)> = Vec::new();
        for c in &ctrls.ik {
            if let Some(s) = screen(c.target) {
                found.push((s.distance(p), RigHandle::Target(c.chain)));
            }
            if let Some(s) = screen(c.pole) {
                found.push((s.distance(p), RigHandle::Pole(c.chain)));
            }
        }
        if let Some(ring) = ctrls.ring {
            let line: Vec<Pos2> = circle_points(ring.centre, Vec3::Y, ring.radius, 48)
                .into_iter()
                .filter_map(screen)
                .collect();
            // A little behind the squares, which sit right on it at the feet.
            found.push((distance_to_polyline(p, &line) + 2.0, RigHandle::Ring));
        }
        found
            .into_iter()
            .filter(|(d, _)| *d <= PICK_RADIUS)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, h)| h)
    }

    /// Start dragging an IK square or diamond, or the ground ring.
    fn rig_drag_begin(&mut self, h: RigHandle) {
        let (verb, what) = match h {
            RigHandle::Target(c) => ("Moved", format!("{} control", c.end_label())),
            RigHandle::Pole(c) => ("Bent", c.fold_label().to_owned()),
            RigHandle::Ring => ("Moved", "whole character".to_owned()),
        };
        let label = self.pose_drag_label(verb, &what);
        self.chars.drag = Some(Drag {
            before: self.chars.doc.clone(),
            label,
            what: DragWhat::Handle(h),
            moved: false,
        });
    }

    /// Carry on dragging an IK square or diamond, or the ground ring.
    fn rig_handle_drag(
        &mut self,
        h: RigHandle,
        pointer: Pos2,
        delta: egui::Vec2,
        view: &ViewMath,
        placement: Mat4,
    ) {
        let to_world = |p: Vec3| placement.transform_point3(p);
        let to_model = placement.inverse();
        let (Some(skel), Some(shown)) =
            (self.chars.doc.skeleton().cloned(), self.chars.view_pose())
        else {
            return;
        };
        let mut pose = shown.clone();
        let moved: Vec<usize> = match h {
            RigHandle::Target(chain) | RigHandle::Pole(chain) => {
                let Some(mut c) = controls::ik_control(&skel, &shown, chain) else {
                    return;
                };
                let through = if matches!(h, RigHandle::Target(_)) {
                    c.target
                } else {
                    c.pole
                };
                let Some(hit) = view.on_facing_plane(pointer, to_world(through)) else {
                    return;
                };
                let hit = to_model.transform_point3(hit);
                match h {
                    RigHandle::Target(_) => c.target = hit,
                    _ => c.pole = hit,
                }
                controls::solve(&skel, &mut pose, &c)
                    .map(Vec::from)
                    .unwrap_or_default()
            }
            RigHandle::Ring => {
                let Some(ring) = controls::ground_ring(&skel, &shown) else {
                    return;
                };
                let y = to_world(ring.centre).y;
                let (Some(now), Some(was)) = (
                    view.on_level_plane(pointer, y),
                    view.on_level_plane(pointer - delta, y),
                ) else {
                    return;
                };
                let mut d = to_model.transform_vector3(now - was);
                d.y = 0.0;
                controls::move_ring(&mut pose, &ring, d);
                vec![ring.bone]
            }
        };
        if pose == shown {
            return;
        }
        if let Some(drag) = &mut self.chars.drag {
            drag.moved = true;
        }
        self.set_shown_pose(pose, &moved);
    }

    /// End a drag: one History line for the whole drag.
    pub fn finish_drag(&mut self) {
        self.chars.pose_gizmo = None;
        self.gizmo.steer = None;
        self.chars.marker_drag_start = None;
        let Some(mut drag) = self.chars.drag.take() else {
            return;
        };
        if !drag.moved {
            return;
        }
        if let DragWhat::Marker(_) = drag.what {
            if matches!(self.chars.preview, Some(Preview::Markers(_))) {
                // Only the ghost markers moved: nothing changes until kept.
                self.message =
                    "Moved the dot. Press Place these markers to keep the markers.".into();
                return;
            }
            // A skeleton made from these markers is made again to fit them.
            if self.chars.doc.is_rigged()
                && !self.chars.doc.skeleton_from_file
                && let Some(markers) = self.chars.doc.markers.clone()
            {
                let options = WeightOptions {
                    softness: self.chars.softness,
                };
                if let Some(ch) = self.chars.doc.character_mut() {
                    ch.refit(&markers, options);
                }
                self.chars.doc.pose = self
                    .chars
                    .doc
                    .character
                    .as_ref()
                    .and_then(|c| c.rest_pose());
                drag.label.push_str(" and made the skeleton again");
            }
        }
        self.history
            .push(drag.label.clone(), Snapshot::characters(drag.before));
        self.chars.touched();
        self.message = format!("{}. Ctrl+Z undoes it.", drag.label);
    }

    /// The move handles on the picked joint marker, with Move joint markers.
    fn draw_marker_gizmo(&self, painter: &egui::Painter, rect: Rect, aspect: f32) {
        let Some((_, pivot, orientation)) = self.marker_gizmo() else {
            return;
        };
        let running = matches!(
            self.chars.drag.as_ref().map(|d| d.what),
            Some(DragWhat::Marker(_))
        );
        let start = self.chars.pose_gizmo.filter(|_| running).map(|g| g.start);
        let screen = self.model_screen(rect, aspect);
        let view = gizmo::View {
            screen: &screen,
            camera: &self.camera,
            aspect,
            pivot,
            orientation: start.map_or(orientation, |s| s.orientation),
            allowed: Self::marker_gizmo_allowed(),
        };
        gizmo::draw(painter, &view, self.gizmo.hovered, start.map(|s| s.handle));
    }

    /// Markers, bones and previews drawn over the 3D view.
    pub fn draw_character_overlay(&self, ui: &egui::Ui, rect: Rect) {
        if self.mode != Mode::Characters {
            return;
        }
        let Some(ch) = &self.chars.doc.character else {
            return;
        };
        let view = ViewMath::new(&self.camera, rect);
        let painter = ui.painter_at(rect);
        let visuals = ui.visuals();
        let accent = visuals.selection.bg_fill;
        let strong = visuals.strong_text_color();
        let weak = visuals.weak_text_color();
        let outline = visuals.extreme_bg_color;
        let placement = self.character_placement();
        let screen = |p: Vec3| view.to_screen(placement.transform_point3(p));
        let line = |a: Vec3, b: Vec3, stroke: Stroke| {
            if let (Some(a), Some(b)) = (screen(a), screen(b)) {
                painter.line_segment([a, b], stroke);
            }
        };

        match &self.chars.preview {
            // Ghosts: hollow dots and thin lines, so they read as "not yet".
            Some(Preview::Markers(m)) => {
                for i in 0..m.bones.len() {
                    line(m.heads[i], m.tip_of(i), Stroke::new(1.0, weak));
                }
                for (id, pos, _) in m.handles() {
                    if let Some(p) = screen(pos) {
                        if self.tool == Tool::Markers && self.chars.selected_marker == Some(id) {
                            painter.circle(p, 8.0, accent, Stroke::new(1.5, outline));
                        } else {
                            painter.circle_stroke(p, 6.0, Stroke::new(2.0, strong));
                        }
                    }
                }
                self.draw_marker_gizmo(&painter, rect, view.aspect);
            }
            Some(Preview::Skeleton(s)) => {
                for (a, b) in Pose::rest(s).bone_segments(s) {
                    line(a, b, Stroke::new(2.0, strong));
                    if let Some(p) = screen(a) {
                        painter.circle_stroke(p, 4.0, Stroke::new(1.5, strong));
                    }
                }
                // With Move joint markers, the dots the skeleton is made from.
                if self.tool == Tool::Markers
                    && let Some(m) = &self.chars.doc.markers
                {
                    for (id, pos, _) in m.handles() {
                        let Some(p) = screen(pos) else { continue };
                        let picked = self.chars.selected_marker == Some(id);
                        let r = if picked { 8.0 } else { 6.0 };
                        painter.circle(
                            p,
                            r,
                            if picked { accent } else { strong },
                            Stroke::new(1.5, outline),
                        );
                    }
                    self.draw_marker_gizmo(&painter, rect, view.aspect);
                }
            }
            Some(Preview::Pose { pose, .. }) => {
                if let Some(s) = &ch.skeleton {
                    for (a, b) in pose.bone_segments(s) {
                        line(a, b, Stroke::new(1.0, weak));
                    }
                }
            }
            None | Some(Preview::Clip { .. }) => {
                let marker_tool = matches!(self.tool, Tool::Markers | Tool::AddJoints);
                let editing_markers =
                    marker_tool || matches!(self.chars.doc.step, RigStep::Body | RigStep::Markers);
                if let Some(m) = &self.chars.doc.markers
                    && editing_markers
                    && !(ch.is_rigged() && !marker_tool)
                {
                    for i in 0..m.bones.len() {
                        line(m.heads[i], m.tip_of(i), Stroke::new(1.5, weak));
                        // A thin line to what a joint hangs from, when no
                        // bone runs between them.
                        if let Some(from) = m.joined_from(i) {
                            line(
                                from,
                                m.heads[i],
                                Stroke::new(0.75, weak.gamma_multiply(0.7)),
                            );
                        }
                    }
                    for (id, pos, _) in m.handles() {
                        let Some(p) = screen(pos) else { continue };
                        let picked = self.chars.selected_marker == Some(id);
                        let r = if picked { 8.0 } else { 6.0 };
                        painter.circle(
                            p,
                            r,
                            if picked { accent } else { strong },
                            Stroke::new(1.5, outline),
                        );
                    }
                    self.draw_marker_gizmo(&painter, rect, view.aspect);
                }
                let show_bones = ch.is_rigged()
                    && (self.tool == Tool::Pose || self.chars.doc.step >= RigStep::Skin);
                if show_bones && let (Some(s), Some(pose)) = (&ch.skeleton, self.chars.view_pose())
                {
                    // The plugin's controls while posing: circles on joints
                    // turned one by one, squares and diamonds for IK.
                    let controls = self.tool == Tool::Pose && self.has_rig_controls();
                    let modes = self.chars.doc.chain_modes;
                    let rings = self.joint_ring_sizes().filter(|_| controls);
                    for (i, (a, b)) in pose.bone_segments(s).into_iter().enumerate() {
                        let picked = self.chars.selected_bone == Some(i);
                        let colour = if picked { accent } else { strong };
                        let bent_by_ik = controls && modes.ik_chain_of(s, i).is_some();
                        let width = if picked {
                            4.0
                        } else if bent_by_ik {
                            1.5
                        } else {
                            2.0
                        };
                        line(
                            a,
                            b,
                            Stroke::new(width, if bent_by_ik { weak } else { colour }),
                        );
                        if bent_by_ik {
                            continue;
                        }
                        match rings.and_then(|r| r.get(i)) {
                            Some(r) => {
                                let ring: Vec<Pos2> = circle_points(a, b - a, *r, 32)
                                    .into_iter()
                                    .filter_map(screen)
                                    .collect();
                                painter.line(
                                    ring,
                                    Stroke::new(if picked { 2.5 } else { 1.5 }, colour),
                                );
                            }
                            None => {
                                if let Some(p) = screen(a) {
                                    painter.circle(p, 3.5, colour, Stroke::new(1.0, outline));
                                }
                            }
                        }
                    }
                    if controls {
                        self.draw_rig_handles(&painter, s, &pose, &screen, accent, strong, weak);
                    }
                }
                // Handles on the picked bone.
                if let Some((_, pivot, orientation, allowed)) = self.pose_gizmo() {
                    let start = self.chars.pose_gizmo.map(|g| g.start);
                    let gizmo_screen = self.model_screen(rect, view.aspect);
                    let gizmo_view = gizmo::View {
                        screen: &gizmo_screen,
                        camera: &self.camera,
                        aspect: view.aspect,
                        pivot,
                        orientation: start.map_or(orientation, |s| s.orientation),
                        allowed,
                    };
                    gizmo::draw(
                        &painter,
                        &gizmo_view,
                        self.gizmo.hovered,
                        start.map(|s| s.handle),
                    );
                }
            }
        }

        // Ghosts before and after the play head, and pinned hands and feet.
        if let (Some(s), Some(clip)) = (&ch.skeleton, self.chars.active_clip())
            && self.chars.anim.onion
            && !self.chars.playing
        {
            let rest = Pose::rest(s);
            let gap = self.chars.anim.onion_gap as f32 / super::clip_edit::FPS;
            let count = self.chars.anim.onion_count;
            for (sign, colour) in [(-1.0, GHOST_BEFORE), (1.0, GHOST_AFTER)] {
                for k in 1..=count {
                    let mut t = self.chars.time + sign * gap * k as f32;
                    if clip.looping && clip.length > 0.0 {
                        t = t.rem_euclid(clip.length);
                    } else if t < 0.0 || t > clip.length {
                        continue;
                    }
                    let fade = 0.75 / k as f32;
                    let stroke = Stroke::new(1.5, colour.gamma_multiply(fade));
                    for (a, b) in clip.sample(s, &rest, t).bone_segments(s) {
                        line(a, b, stroke);
                    }
                }
            }
            painter.text(
                rect.left_bottom() + egui::vec2(12.0, -12.0),
                Align2::LEFT_BOTTOM,
                "Ghosts: red lines are before the play head, green lines after.",
                FontId::proportional(13.0),
                weak,
            );
        }
        for pin in &self.chars.anim.pins {
            if let Some(p) = screen(pin.target) {
                painter.rect_stroke(
                    Rect::from_center_size(p, egui::vec2(12.0, 12.0)),
                    2.0,
                    Stroke::new(2.0, accent),
                    egui::StrokeKind::Middle,
                );
                painter.text(
                    p + egui::vec2(9.0, 0.0),
                    Align2::LEFT_CENTER,
                    "Pinned",
                    FontId::proportional(12.0),
                    strong,
                );
            }
        }

        // Name of whatever is under the mouse, in a box next to it.
        if self.chars.show_labels
            && let (Some(text), Some(pos)) = (&self.chars.hovered, ui.ctx().pointer_hover_pos())
        {
            let at = pos + egui::vec2(14.0, -18.0);
            let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(14.0), strong);
            let bg = Rect::from_min_size(at, galley.size()).expand(4.0);
            painter.rect_filled(bg, 4.0, visuals.window_fill);
            painter.galley(at, galley, strong);
        }

        // Short notes in the top left corner, on a dark box so they read over a bright sky.
        let mut notes = Vec::new();
        if self.chars.playing {
            notes.push(format!("Playing  {:.1} s", self.chars.time));
        }
        if matches!(self.chars.preview, Some(Preview::Clip { .. })) {
            notes.push("Preview: not kept yet".to_owned());
        }
        let mut at = rect.left_top() + egui::vec2(12.0, 12.0);
        for note in notes {
            let galley = painter.layout_no_wrap(note, FontId::proportional(14.0), strong);
            let bg = Rect::from_min_size(at, galley.size()).expand(4.0);
            painter.rect_filled(bg, 4.0, visuals.window_fill);
            let height = galley.size().y;
            painter.galley(at, galley, strong);
            at.y += height + 10.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::CharacterDoc;
    use crate::layout::LayoutState;
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_terrain::Heightmap;

    const RECT: Rect = Rect {
        min: Pos2::ZERO,
        max: Pos2::new(800.0, 600.0),
    };

    /// An editor in Characters mode with the practice person, rigged, the
    /// Pose tool picked, in a folder of its own as project/tests.rs makes one.
    fn posing_editor(name: &str) -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_pose_view_{}_{}_{}",
            name,
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = EditorApp::start(
            dir,
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        );
        a.terrain = Heightmap::flat(65, 65, 1.0);
        let mut ch = tf_anim::samples::Sample::Person.build();
        let markers = tf_anim::rig::fit_markers(
            &ch.mesh,
            tf_anim::BodyType::TwoLegs,
            tf_anim::rig::FitOptions::default(),
        );
        ch.rig(&markers, tf_anim::weights::WeightOptions::default());
        let pose = ch.rest_pose();
        a.restore_characters(CharacterDoc {
            character: Some(Arc::new(ch)),
            pose,
            step: RigStep::Pose,
            ..Default::default()
        });
        a.set_mode(Mode::Characters);
        a.tool = Tool::Pose;
        a
    }

    /// Put the camera 4 m in front of `at`, looking at it along -Z.
    fn look_at(a: &mut EditorApp, at: Vec3) {
        a.camera.yaw = 0.0;
        a.camera.pitch = 0.0;
        a.camera.position = at - a.camera.forward() * 4.0;
    }

    fn aspect() -> f32 {
        RECT.width() / RECT.height()
    }

    fn bone(a: &EditorApp, unity: &str) -> usize {
        let skel = a.chars.doc.skeleton().unwrap();
        (0..skel.len())
            .find(|&b| skel.bones[b].unity.as_deref() == Some(unity))
            .unwrap_or_else(|| panic!("no {unity}"))
    }

    fn joint_world(a: &EditorApp, b: usize) -> Vec3 {
        a.thing_place(Thing::Bone(b)).unwrap().position
    }

    #[test]
    fn pose_gizmo_handles_follow_reach() {
        let a = posing_editor("reach");
        let skel = a.chars.doc.skeleton().unwrap();
        let root = (0..skel.len())
            .find(|&b| skel.bones[b].parent.is_none())
            .unwrap();
        let arrows_and_rings = Allowed {
            move_axes: true,
            move_free: true,
            turn_axes: [true; 3],
            turn_view: true,
            ..Default::default()
        };
        let rings_only = Allowed {
            turn_axes: [true; 3],
            turn_view: true,
            ..Default::default()
        };
        assert_eq!(a.pose_gizmo_allowed(root), Some(arrows_and_rings));
        assert_eq!(
            a.pose_gizmo_allowed(bone(&a, "LeftHand")),
            Some(arrows_and_rings)
        );
        assert_eq!(
            a.pose_gizmo_allowed(bone(&a, "LeftUpperArm")),
            Some(rings_only)
        );
    }

    #[test]
    fn gizmo_turn_is_one_step() {
        let mut a = posing_editor("turn");
        let b = bone(&a, "LeftUpperArm");
        a.chars.selected_bone = Some(b);
        let pivot = joint_world(&a, b);
        look_at(&mut a, pivot);
        let screen = a.model_screen(RECT, aspect());
        // A point on the X ring, halfway between up and toward the camera.
        let len = gizmo::SIZE * screen.metres_per_point(pivot, a.camera.fov_y);
        let on_ring = pivot + (Vec3::Y + Vec3::Z).normalize() * len;
        let at = screen.project(on_ring).unwrap();
        let before = a.chars.doc.pose.clone().unwrap().local[b].rotation;
        let steps = a.history.recent().count();
        a.pose_drag_begin(at, None, &screen, aspect());
        assert_eq!(
            a.chars.pose_gizmo.map(|g| g.start.handle),
            Some(Handle::TurnAxis(gizmo::Axis3::X))
        );
        a.pose_gizmo_apply(Change::Turn {
            axis: Vec3::X,
            angle: 30f32.to_radians(),
        });
        a.finish_drag();
        let after = a.chars.doc.pose.clone().unwrap().local[b].rotation;
        assert!(
            (after.angle_between(before).to_degrees() - 30.0).abs() < 1e-2,
            "{}",
            after.angle_between(before).to_degrees()
        );
        assert_eq!(a.history.recent().count(), steps + 1);
        a.undo();
        let back = a.chars.doc.pose.clone().unwrap().local[b].rotation;
        assert!(back.abs_diff_eq(before, 1e-6));
    }

    #[test]
    fn gizmo_turn_keys_the_clip_being_edited() {
        let mut a = posing_editor("turn_clip");
        let skel = a.chars.doc.skeleton().unwrap().clone();
        a.chars.doc.character_mut().unwrap().clips =
            tf_anim::library::starter_clips(&skel, tf_anim::BodyType::TwoLegs);
        a.chars.doc.step = RigStep::Play;
        a.chars.clip = Some(0);
        a.chars.time = 0.5;
        a.chars.playing = true;
        assert!(a.edit_clip_index().is_some());
        let b = bone(&a, "LeftUpperArm");
        a.chars.selected_bone = Some(b);
        let pivot = joint_world(&a, b);
        look_at(&mut a, pivot);
        let screen = a.model_screen(RECT, aspect());
        let len = gizmo::SIZE * screen.metres_per_point(pivot, a.camera.fov_y);
        let on_ring = pivot + (Vec3::Y + Vec3::Z).normalize() * len;
        let at = screen.project(on_ring).unwrap();
        let pose_before = a.chars.doc.pose.clone();
        let clip_before = a.chars.doc.character.as_ref().unwrap().clips[0].clone();
        let steps = a.history.recent().count();
        a.pose_drag_begin(at, None, &screen, aspect());
        assert!(
            a.chars.pose_gizmo.is_some(),
            "no block while a clip is edited"
        );
        assert!(!a.chars.playing, "keying stops playback");
        a.pose_gizmo_apply(Change::Turn {
            axis: Vec3::X,
            angle: 30f32.to_radians(),
        });
        a.finish_drag();
        assert_eq!(
            a.chars.doc.pose, pose_before,
            "the edited pose is unchanged"
        );
        let clip = &a.chars.doc.character.as_ref().unwrap().clips[0];
        let t = a.key_time();
        let now = clip.sample(&skel, &Pose::rest(&skel), t).local[b].rotation;
        let was = clip_before.sample(&skel, &Pose::rest(&skel), t).local[b].rotation;
        assert!((now.angle_between(was).to_degrees() - 30.0).abs() < 1e-1);
        assert_eq!(a.history.recent().count(), steps + 1);
        assert!(a.message.starts_with("Keyed the"), "{}", a.message);
    }

    #[test]
    fn ik_drag_is_unchanged() {
        let mut a = posing_editor("ik");
        assert_eq!(a.chars.doc.place, None);
        let hand = bone(&a, "LeftHand");
        let placement = a.character_placement();
        let (joint, tip) = a
            .chars
            .view_pose()
            .unwrap()
            .bone_segments(a.chars.doc.skeleton().unwrap())[hand];
        let (joint_w, tip_w) = (
            placement.transform_point3(joint),
            placement.transform_point3(tip),
        );
        look_at(&mut a, joint_w);
        let view = ViewMath::new(&a.camera, RECT);
        let screen = a.model_screen(RECT, aspect());
        let at = view.to_screen(joint_w.lerp(tip_w, 0.5)).unwrap();
        let nearest = a.bone_line_near(&view, placement, at);
        assert_eq!(nearest, Some(hand));
        a.pose_drag_begin(at, nearest, &screen, aspect());
        assert!(a.chars.pose_gizmo.is_none(), "no gizmo: a bone-line drag");
        let start = a.chars.view_pose().unwrap();
        let to = at + egui::vec2(20.0, 30.0);
        assert!(a.bone_line_drag(to, &view, placement));
        let skel = a.chars.doc.skeleton().unwrap().clone();
        let hit = view.on_facing_plane(to, joint_w).unwrap();
        let mut expected = start;
        ik::reach_two_bone(
            &mut expected,
            &skel,
            hand,
            placement.inverse().transform_point3(hit),
            None,
        );
        assert_eq!(a.chars.doc.pose, Some(expected));
        a.finish_drag();
    }

    #[test]
    fn a_hand_in_fk_only_turns() {
        let mut a = posing_editor("fk_hand");
        a.character_change("FK", |d| {
            d.chain_modes
                .set(controls::Chain::LeftArm, controls::ChainMode::Fk)
        });
        let hand = bone(&a, "LeftHand");
        let placement = a.character_placement();
        let skel = a.chars.doc.skeleton().unwrap().clone();
        let start = a.chars.view_pose().unwrap();
        let (joint, tip) = start.bone_segments(&skel)[hand];
        let joint_w = placement.transform_point3(joint);
        look_at(&mut a, joint_w);
        let view = ViewMath::new(&a.camera, RECT);
        let screen = a.model_screen(RECT, aspect());
        let at = view
            .to_screen(joint_w.lerp(placement.transform_point3(tip), 0.5))
            .unwrap();
        assert!(a.pose_gizmo_allowed(hand).is_some_and(|g| !g.move_axes));
        a.pose_drag_begin(at, Some(hand), &screen, aspect());
        assert!(a.bone_line_drag(at + egui::vec2(20.0, 30.0), &view, placement));
        let after = a.chars.doc.pose.clone().unwrap();
        for b in 0..skel.len() {
            if b != hand {
                assert_eq!(after.local[b], start.local[b], "only the hand turns");
            }
        }
        assert_ne!(after.local[hand], start.local[hand]);
        a.finish_drag();
    }

    #[test]
    fn the_square_moves_the_hand_and_the_ring_carries_the_body() {
        let mut a = posing_editor("square_ring");
        let placement = a.character_placement();
        let skel = a.chars.doc.skeleton().unwrap().clone();
        let start = a.chars.view_pose().unwrap();
        let ctrl = controls::ik_control(&skel, &start, controls::Chain::LeftArm).unwrap();
        let target_w = placement.transform_point3(ctrl.target);
        look_at(&mut a, target_w);
        let view = ViewMath::new(&a.camera, RECT);
        let at = view.to_screen(target_w).unwrap();
        assert_eq!(
            a.rig_handle_near(&view, placement, at),
            Some(RigHandle::Target(controls::Chain::LeftArm))
        );
        let h = RigHandle::Target(controls::Chain::LeftArm);
        a.rig_drag_begin(h);
        let to = at + egui::vec2(-30.0, -40.0);
        a.rig_handle_drag(h, to, to - at, &view, placement);
        a.finish_drag();
        let moved = a.chars.view_pose().unwrap();
        let hand = bone(&a, "LeftHand");
        let want = placement
            .inverse()
            .transform_point3(view.on_facing_plane(to, target_w).unwrap());
        let got = moved.bone_segments(&skel)[hand].0;
        assert!(got.distance(want) < 0.01, "hand at {got}, square at {want}");
        assert_eq!(
            a.history.recent().next().unwrap(),
            "Moved the left hand control"
        );

        // Look down at the ring and slide it: every joint moves the same.
        let ring = controls::ground_ring(&skel, &moved).unwrap();
        let centre_w = placement.transform_point3(ring.centre);
        a.camera.yaw = 0.0;
        a.camera.pitch = -0.8;
        a.camera.position = centre_w - a.camera.forward() * 5.0;
        let view = ViewMath::new(&a.camera, RECT);
        let edge = view
            .to_screen(placement.transform_point3(ring.centre + Vec3::X * ring.radius))
            .unwrap();
        assert_eq!(
            a.rig_handle_near(&view, placement, edge),
            Some(RigHandle::Ring)
        );
        a.rig_drag_begin(RigHandle::Ring);
        a.rig_handle_drag(
            RigHandle::Ring,
            edge + egui::vec2(40.0, 0.0),
            egui::vec2(40.0, 0.0),
            &view,
            placement,
        );
        a.finish_drag();
        let slid = a.chars.view_pose().unwrap();
        let shift = slid.bone_segments(&skel)[0].0 - moved.bone_segments(&skel)[0].0;
        assert!(shift.length() > 0.01 && shift.y.abs() < 1e-5);
        for (x, y) in slid
            .bone_segments(&skel)
            .iter()
            .zip(moved.bone_segments(&skel))
        {
            assert!((x.0 - y.0 - shift).length() < 1e-4);
        }
    }

    #[test]
    fn switching_ik_and_fk_keeps_the_pose_and_undoes() {
        let mut a = posing_editor("switch_modes");
        let pose = a.chars.view_pose().unwrap();
        a.character_change("FK", |d| {
            d.chain_modes
                .set(controls::Chain::RightLeg, controls::ChainMode::Fk)
        });
        assert_eq!(a.chars.view_pose().unwrap(), pose);
        a.undo();
        assert_eq!(
            a.chars.doc.chain_modes.get(controls::Chain::RightLeg),
            controls::ChainMode::Ik
        );
    }

    #[test]
    fn pose_pick_keeps_model_mode_in_step() {
        let mut a = posing_editor("pick_in_step");
        let b = bone(&a, "LeftUpperArm");
        let screen = a.model_screen(RECT, aspect());
        let steps = a.history.recent().count();
        a.pose_click(None, Some(b), &screen, aspect());
        assert_eq!(a.chars.selected_bone, Some(b));
        assert_eq!(a.models.doc.picked_bone, Some(b));
        assert_eq!(a.picked_things(), vec![Thing::Bone(b)]);
        assert_eq!(
            a.history.recent().count(),
            steps,
            "a bone pick here is no History line"
        );
        // A Model-mode step and its undo leave the bone picked.
        a.set_mode(Mode::Model);
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 1.0 });
        a.undo();
        assert_eq!(a.models.doc.picked_bone, Some(b));
        assert_eq!(a.chars.selected_bone, Some(b));
    }

    #[test]
    fn clicking_a_handle_keeps_the_bone() {
        let mut a = posing_editor("click_handle");
        let b = bone(&a, "LeftUpperArm");
        let screen = a.model_screen(RECT, aspect());
        a.pose_click(None, Some(b), &screen, aspect());
        let pivot = joint_world(&a, b);
        look_at(&mut a, pivot);
        let screen = a.model_screen(RECT, aspect());
        let len = gizmo::SIZE * screen.metres_per_point(pivot, a.camera.fov_y);
        let on_ring = screen
            .project(pivot + (Vec3::Y + Vec3::Z).normalize() * len)
            .unwrap();
        assert!(a.pose_gizmo_hit(&screen, aspect(), on_ring).is_some());
        a.pose_click(Some(on_ring), None, &screen, aspect());
        assert_eq!(a.chars.selected_bone, Some(b));
        assert_eq!(a.models.doc.picked_bone, Some(b));
        // A click on nothing picks no bone.
        a.pose_click(Some(Pos2::new(2.0, 2.0)), None, &screen, aspect());
        assert_eq!(a.chars.selected_bone, None);
        assert_eq!(a.models.doc.picked_bone, None);
    }

    /// Press and let go of the left mouse button at `at`, over two frames
    /// of the clip list's buttons, as a person clicks.
    fn click_clip_list(a: &mut EditorApp, ctx: &egui::Context, at: Pos2) {
        let frame = |a: &mut EditorApp, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(RECT),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| a.clip_list_tools(ui));
            out.textures_delta.clear();
        };
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(a, Vec::new());
        frame(a, vec![egui::Event::PointerMoved(at), button(true)]);
        frame(a, vec![button(false)]);
        frame(a, Vec::new());
    }

    /// Clicking New clip from the pose used to crash: the clip list kept
    /// using the clips it read before the click, then looked up the new
    /// clip in that older list. It must make the clip and keep going,
    /// both with no clips yet and with clips already there.
    #[test]
    fn new_clip_from_the_pose_does_not_crash() {
        for starter in [false, true] {
            let mut a = posing_editor("new_clip");
            let skel = a.chars.doc.skeleton().unwrap().clone();
            if starter {
                a.chars.doc.character_mut().unwrap().clips =
                    tf_anim::library::starter_clips(&skel, tf_anim::BodyType::TwoLegs);
            } else {
                a.chars.doc.character_mut().unwrap().clips.clear();
            }
            a.chars.doc.step = RigStep::Play;
            let before = a.chars.doc.character.as_ref().unwrap().clips.len();
            let ctx = egui::Context::default();
            // The first button in the list is New clip from the pose.
            click_clip_list(&mut a, &ctx, Pos2::new(12.0, 10.0));
            let clips = &a.chars.doc.character.as_ref().unwrap().clips;
            assert_eq!(clips.len(), before + 1, "the click made a clip");
            assert_eq!(a.chars.clip, Some(before), "the new clip is picked");
            assert_eq!(clips[before].name, "New clip");
            assert_eq!(a.history.recent().next(), Some("Made the clip New clip"));
        }
    }
}
