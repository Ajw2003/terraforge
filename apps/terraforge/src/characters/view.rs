//! The character in the 3D view: sending the model to the GPU, drawing the
//! joint markers and bones over it, and dragging them with the mouse.

use super::{CharacterState, Drag, DragWhat, Preview, RigStep};
use crate::app::{EditorApp, Tool};
use crate::history::Snapshot;
use crate::layout::Mode;
use eframe::egui::{self, Align2, Color32, FontId, PointerButton, Pos2, Rect, Stroke};
use tf_anim::{Character, Pose, Skeleton, ik};
use tf_core::FlyCamera;
use tf_core::glam::{Mat4, Vec2, Vec3};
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
        let Some(ch) = self.doc.character.clone() else {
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
        let ch = self.doc.character.clone()?;
        let material = material.filter(|_| weights.is_none());
        let now = Uploaded {
            generation: self.generation,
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
                Some((g, u)) if *g == self.generation => u.clone(),
                _ => {
                    let rest: Vec<[f32; 3]> =
                        ch.mesh.positions.iter().map(|p| p.to_array()).collect();
                    let u = std::sync::Arc::new(tf_material::box_unwrap(&rest, &ch.mesh.indices));
                    self.box_unwrap = Some((self.generation, u.clone()));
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
}

fn distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// How dragging a bone moves it.
#[derive(Clone, Debug, PartialEq)]
enum Reach {
    /// Move the whole body (the top bone).
    Shift,
    /// Hand or foot: the two bones above bend so it reaches the mouse.
    Limb,
    /// End of a snake or tail: the bones before it bend to follow.
    Chain(Vec<usize>),
    /// Any other bone turns to point at the mouse.
    Point,
}

fn reach_of(skel: &Skeleton, bone: usize) -> Reach {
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
        let active = self.mode == Mode::Characters && self.chars.preview.is_none();
        if !active || !matches!(self.tool, Tool::Markers | Tool::Pose) {
            // A slider drag in the Inspector is not this view's to end.
            if self
                .chars
                .drag
                .as_ref()
                .is_some_and(|d| d.what != DragWhat::Slider)
            {
                self.chars.drag = None;
            }
            return;
        }
        let view = ViewMath::new(&self.camera, response.rect);
        let offset = self.character_offset();
        match self.tool {
            Tool::Markers => self.marker_input(ui, response, &view, offset),
            Tool::Pose => self.bone_input(ui, response, &view, offset),
            _ => {}
        }
        if response.drag_stopped_by(PointerButton::Primary) {
            self.finish_drag();
        }
    }

    fn marker_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &ViewMath,
        offset: Vec3,
    ) {
        let Some(markers) = &self.chars.doc.markers else {
            if response.clicked_by(PointerButton::Primary) {
                self.message =
                    "There are no joint markers yet. Pick the body type in the Inspector first."
                        .into();
            }
            return;
        };
        let nearest = pick_point(ui, response).and_then(|p| {
            markers
                .handles()
                .into_iter()
                .filter_map(|(id, pos, label)| {
                    let d = view.to_screen(pos + offset)?.distance(p);
                    (d <= PICK_RADIUS).then_some((d, id, label))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
        });
        if let Some((_, _, label)) = &nearest {
            self.chars.hovered = Some(label.clone());
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        if response.drag_started_by(PointerButton::Primary) {
            if let Some((_, id, label)) = &nearest {
                self.chars.selected_marker = Some(*id);
                self.chars.drag = Some(Drag {
                    before: self.chars.doc.clone(),
                    label: marker_history_line(label),
                    what: DragWhat::Marker(*id),
                    moved: false,
                });
            }
        } else if response.clicked_by(PointerButton::Primary) {
            self.chars.selected_marker = nearest.map(|(_, id, _)| id);
        }

        let mirror = self.chars.mirror;
        if let (Some(drag), Some(markers), Some(pointer)) = (
            &mut self.chars.drag,
            &mut self.chars.doc.markers,
            response.interact_pointer_pos(),
        ) && let DragWhat::Marker(id) = drag.what
            && response.dragged_by(PointerButton::Primary)
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(hit) = view.on_facing_plane(pointer, markers.get(id) + offset) {
                markers.set(id, hit - offset, mirror);
                drag.moved = true;
            }
        }
    }

    fn bone_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &ViewMath,
        offset: Vec3,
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
        let Some(shown) = self.chars.view_pose() else {
            return;
        };
        let segments = shown.bone_segments(skel);
        let nearest = pick_point(ui, response).and_then(|p| {
            segments
                .iter()
                .enumerate()
                .filter_map(|(i, (a, b))| {
                    let (sa, sb) = (view.to_screen(*a + offset)?, view.to_screen(*b + offset)?);
                    let d = distance_to_segment(p, sa, sb);
                    (d <= PICK_RADIUS).then_some((d, i))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, i)| i)
        });
        if let Some(b) = nearest {
            self.chars.hovered = Some(skel.bones[b].label.clone());
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        if response.drag_started_by(PointerButton::Primary) {
            let Some(b) = nearest else { return };
            self.chars.selected_bone = Some(b);
            let bone = skel.bones[b].label.to_lowercase();
            let label = if self.edit_clip_index().is_some() {
                // Posing a clip keys it at the play head, on a whole frame.
                self.chars.playing = false;
                self.chars.time = self.key_time();
                format!("Keyed the {bone} at {:.2} s", self.chars.time)
            } else {
                format!("Posed the {bone}")
            };
            self.chars.drag = Some(Drag {
                before: self.chars.doc.clone(),
                label,
                what: DragWhat::Bone(b),
                moved: false,
            });
        } else if response.clicked_by(PointerButton::Primary) {
            self.chars.selected_bone = nearest;
        }

        let Some(drag) = &mut self.chars.drag else {
            return;
        };
        let DragWhat::Bone(b) = drag.what else { return };
        let Some(pointer) = response.interact_pointer_pos() else {
            return;
        };
        if !response.dragged_by(PointerButton::Primary) {
            return;
        }
        drag.moved = true;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        // The pose at the play head, as the clip has it now.
        let Some(shown) = self.chars.view_pose() else {
            return;
        };
        let mut pose = shown;
        let (joint, tip) = segments[b];
        let mut reach = reach_of(skel, b);
        if reach == Reach::Limb && !self.chars.anim.reach {
            reach = Reach::Point;
        }
        let keyed = match &reach {
            Reach::Limb => ik::chain_to(skel, b, 3),
            Reach::Chain(chain) => chain.clone(),
            Reach::Shift | Reach::Point => vec![b],
        };
        match reach {
            Reach::Shift => {
                if let Some(hit) = view.on_facing_plane(pointer, joint + offset) {
                    pose.local[b].translation += hit - offset - joint;
                }
            }
            Reach::Limb => {
                if let Some(hit) = view.on_facing_plane(pointer, joint + offset) {
                    ik::reach_two_bone(&mut pose, skel, b, hit - offset, None);
                }
            }
            Reach::Chain(chain) => {
                if let Some(hit) = view.on_facing_plane(pointer, tip + offset) {
                    ik::reach_chain(&mut pose, skel, &chain, hit - offset, 12);
                }
            }
            Reach::Point => {
                if let Some(hit) = view.on_facing_plane(pointer, tip + offset) {
                    ik::aim(&mut pose, skel, b, hit - offset);
                }
            }
        }
        self.set_shown_pose(pose, &keyed);
    }

    /// End a drag: one History line for the whole drag.
    pub fn finish_drag(&mut self) {
        let Some(drag) = self.chars.drag.take() else {
            return;
        };
        if !drag.moved {
            return;
        }
        self.history
            .push(drag.label.clone(), Snapshot::characters(drag.before));
        self.chars.touched();
        self.message = format!("{}. Ctrl+Z undoes it.", drag.label);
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
        let offset = self.character_offset();
        let screen = |p: Vec3| view.to_screen(p + offset);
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
                for (_, pos, _) in m.handles() {
                    if let Some(p) = screen(pos) {
                        painter.circle_stroke(p, 6.0, Stroke::new(2.0, strong));
                    }
                }
            }
            Some(Preview::Skeleton(s)) => {
                for (a, b) in Pose::rest(s).bone_segments(s) {
                    line(a, b, Stroke::new(2.0, strong));
                    if let Some(p) = screen(a) {
                        painter.circle_stroke(p, 4.0, Stroke::new(1.5, strong));
                    }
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
                let editing_markers = self.tool == Tool::Markers
                    || matches!(self.chars.doc.step, RigStep::Body | RigStep::Markers);
                if let Some(m) = &self.chars.doc.markers
                    && editing_markers
                    && !(ch.is_rigged() && self.tool != Tool::Markers)
                {
                    for i in 0..m.bones.len() {
                        line(m.heads[i], m.tip_of(i), Stroke::new(1.5, weak));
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
                }
                let show_bones = ch.is_rigged()
                    && (self.tool == Tool::Pose || self.chars.doc.step >= RigStep::Skin);
                if show_bones && let (Some(s), Some(pose)) = (&ch.skeleton, self.chars.view_pose())
                {
                    for (i, (a, b)) in pose.bone_segments(s).into_iter().enumerate() {
                        let picked = self.chars.selected_bone == Some(i);
                        let colour = if picked { accent } else { strong };
                        line(a, b, Stroke::new(if picked { 4.0 } else { 2.0 }, colour));
                        if let Some(p) = screen(a) {
                            painter.circle(p, 3.5, colour, Stroke::new(1.0, outline));
                        }
                    }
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
