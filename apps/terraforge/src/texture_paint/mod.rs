//! Texture painting in Model mode: paint base colour, roughness, metallic,
//! height and glow straight onto a model, in layers with masks, then save
//! Unity texture sets. The paint data lives in `tf_paint`; this module
//! keeps the helper maps and finished pictures per model, sends them to
//! the 3D view and turns mouse drags into brush strokes.

mod panels;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Stroke as Line};
use tf_core::glam::{Mat4, Vec2, Vec3};
use tf_model::Mesh;
use tf_paint::{
    BakeSettings, Brush, BrushMode, Dirty, FillMaps, FillSource, Fills, MeshBake, PaintDoc,
    PaintUndo, Project, ProjectionPicture, Stencil, StencilPicture, Stroke, TextureSet,
};
use tf_render::{PaintedMaps, PaintedVertex};

use crate::app::{EditorApp, Tool};
use crate::history::Snapshot;
use crate::layout::Mode;

/// Size the textures and materials behind fill layers are made at.
const FILL_SIZE: usize = 256;

/// What the Paint texture tool does with the left mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintTool {
    Paint,
    Erase,
    Clone,
    Project,
}

impl PaintTool {
    pub const ALL: [PaintTool; 4] = [
        PaintTool::Paint,
        PaintTool::Erase,
        PaintTool::Clone,
        PaintTool::Project,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PaintTool::Paint => "Paint",
            PaintTool::Erase => "Erase",
            PaintTool::Clone => "Clone",
            PaintTool::Project => "Project a picture",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            PaintTool::Paint => BrushMode::Paint.help(),
            PaintTool::Erase => BrushMode::Erase.help(),
            PaintTool::Clone => BrushMode::Clone.help(),
            PaintTool::Project => {
                "Lay a picture onto the model as you see it, like a decal or a photo. Place it in the Inspector, then press Project."
            }
        }
    }

    fn brush_mode(self) -> BrushMode {
        match self {
            PaintTool::Erase => BrushMode::Erase,
            PaintTool::Clone => BrushMode::Clone,
            _ => BrushMode::Paint,
        }
    }
}

/// A picture laid over the 3D view: a stencil for the brush, or one to
/// project onto the model. Placed in the view, so it moves with the camera.
pub struct Overlay<P> {
    pub name: String,
    pub picture: Arc<P>,
    /// Picture width over height.
    pub shape: f32,
    pub handle: egui::TextureHandle,
    /// Middle, as a fraction of the view (0,0 top left).
    pub center: Vec2,
    /// Height as a fraction of the view's height.
    pub size: f32,
    /// Turn, in degrees.
    pub angle: f32,
}

impl<P> Overlay<P> {
    /// Object space to picture position (0..1, rows from the top) as seen
    /// through `view_proj`, for a model placed by `model`.
    fn to_picture(&self, view_proj: Mat4, model: Mat4, aspect: f32) -> Mat4 {
        // Clip space x, y (-1..1, y up) to view fractions (y down).
        let to_view = Mat4::from_translation(Vec3::new(0.5, 0.5, 0.0))
            * Mat4::from_scale(Vec3::new(0.5, -0.5, 1.0));
        let place = Mat4::from_translation(Vec3::new(0.5, 0.5, 0.0))
            * Mat4::from_scale(Vec3::new(
                1.0 / (self.size * self.shape).max(1e-4),
                1.0 / self.size.max(1e-4),
                1.0,
            ))
            * Mat4::from_rotation_z(-self.angle.to_radians())
            * Mat4::from_scale(Vec3::new(aspect, 1.0, 1.0))
            * Mat4::from_translation(Vec3::new(-self.center.x, -self.center.y, 0.0));
        place * to_view * view_proj * model
    }

    /// The picture's four corners in the view, clockwise from top left.
    fn corners(&self, rect: Rect) -> [Pos2; 4] {
        let h = self.size * rect.height();
        let w = h * self.shape;
        let c = rect.min + egui::vec2(self.center.x * rect.width(), self.center.y * rect.height());
        let (s, co) = self.angle.to_radians().sin_cos();
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| {
            let (dx, dy) = (x * w, y * h);
            c + egui::vec2(dx * co - dy * s, dx * s + dy * co)
        })
    }
}

/// A stencil picture: where it is light the brush paints.
pub struct StencilOverlay {
    pub place: Overlay<StencilPicture>,
    pub invert: bool,
}

/// A picture to project.
pub struct ProjectionOverlay {
    pub place: Overlay<ProjectionPicture>,
    /// How strongly it covers what is there, 0 to 1.
    pub strength: f32,
}

/// The working pictures of one painted model.
struct Live {
    /// The finished shape in object space the helper maps were made for.
    mesh: Mesh,
    size: usize,
    settings: BakeSettings,
    bake: Option<Arc<MeshBake>>,
    job: Option<mpsc::Receiver<MeshBake>>,
    set: TextureSet,
    /// Texels whose layers must be mixed again.
    mix: Option<Dirty>,
    /// Texels to send to the GPU.
    send: Option<Dirty>,
    maps_sent: bool,
    /// The model generation whose world shape was last sent.
    mesh_sent: Option<u64>,
    /// The layer settings, without painted pixels, last mixed. Inspector
    /// edits (a new fill layer, opacity, masks) change it and mix again.
    mixed_look: Option<Project>,
}

/// A brush stroke under way.
struct ActiveStroke {
    model: u64,
    stroke: Stroke,
    clone_from: Option<Arc<TextureSet>>,
    brush: Brush,
    mode: BrushMode,
}

/// A project's layer settings without the painted pixels, which strokes
/// change and mark for mixing themselves.
fn look_of(project: &Project) -> Project {
    let mut look = project.clone();
    look.active = None;
    look.on_mask = false;
    for layer in &mut look.layers {
        if let tf_paint::LayerKind::Paint { planes } = &mut layer.kind {
            planes.clear();
        }
        if let Some(mask) = &mut layer.mask {
            mask.painted = None;
        }
    }
    look
}

/// Texture painting's state. `doc` is part of undo; the rest is not.
pub struct PaintState {
    pub doc: PaintDoc,
    committed: PaintDoc,
    live: HashMap<u64, Live>,
    fills: Fills,
    missing_fills: HashSet<FillSource>,
    pub brush: Brush,
    pub brush_choice: Option<usize>,
    pub tool: PaintTool,
    pub resolution: usize,
    stroke: Option<ActiveStroke>,
    /// Where the clone tool copies from (object space of the model).
    clone_source: Option<(u64, Vec3)>,
    /// Clone offset is set at the first dab after a new source.
    clone_fresh: bool,
    pub stencil: Option<StencilOverlay>,
    pub projection: Option<ProjectionOverlay>,
    /// Under the mouse: world point, world normal.
    hover: Option<(Vec3, Vec3)>,
    /// Models that showed painted last frame (for the plain model upload).
    shown: HashSet<u64>,
    last_mode: Option<Mode>,
    /// Smart materials picker choice.
    pub smart_choice: usize,
    /// A copied layer and the size of the painting it came from, to paste
    /// onto this model or another one.
    pub layer_clip: Option<(tf_paint::Layer, usize)>,
}

impl Default for PaintState {
    fn default() -> Self {
        Self {
            doc: PaintDoc::default(),
            committed: PaintDoc::default(),
            live: HashMap::new(),
            fills: Fills::new(),
            missing_fills: HashSet::new(),
            brush: tf_paint::presets::brushes()[0].brush.clone(),
            brush_choice: Some(0),
            tool: PaintTool::Paint,
            resolution: 2048,
            stroke: None,
            clone_source: None,
            clone_fresh: false,
            stencil: None,
            projection: None,
            hover: None,
            shown: HashSet::new(),
            last_mode: None,
            smart_choice: 0,
            layer_clip: None,
        }
    }
}

impl PaintState {
    /// Models drawn with their painted pictures (so the plain model
    /// drawing leaves them out).
    pub fn shown(&self) -> &HashSet<u64> {
        &self.shown
    }

    pub fn is_painted(&self, id: u64) -> bool {
        self.doc.projects.contains_key(&id)
    }

    /// True while the helper maps of `id` are still being made.
    pub fn baking(&self, id: u64) -> bool {
        self.doc.projects.contains_key(&id) && self.live.get(&id).is_none_or(|l| l.bake.is_none())
    }

    /// After undo or redo: everything may differ, so mix again.
    pub fn after_history(&mut self) {
        self.committed = self.doc.clone();
        self.stroke = None;
        for l in self.live.values_mut() {
            l.mix = Some(Dirty::all(l.size));
        }
    }

    /// A new or opened scene: drop every painting and what was made from
    /// it, so a new model that reuses an id doesn't pick up old paint.
    pub fn clear_scene(&mut self) {
        self.doc = PaintDoc::default();
        self.committed = PaintDoc::default();
        self.live.clear();
        self.stroke = None;
        self.clone_source = None;
        self.clone_fresh = false;
        self.hover = None;
    }

    /// Textures or materials changed: make fill pictures again.
    pub fn library_changed(&mut self) {
        self.fills.clear();
        self.missing_fills.clear();
        for l in self.live.values_mut() {
            l.mix = Some(Dirty::all(l.size));
        }
    }

    /// Ready helper maps and finished pictures of a painted model.
    fn ready(&self, id: u64) -> Option<(&Arc<MeshBake>, &TextureSet)> {
        let l = self.live.get(&id)?;
        Some((l.bake.as_ref()?, &l.set))
    }
}

/// Object-space shape of a model with its modifiers applied.
fn local_mesh(app: &EditorApp, id: u64) -> Option<Mesh> {
    app.models.doc.list.evaluated(id)
}

fn model_matrix(app: &EditorApp, id: u64) -> Option<Mat4> {
    Some(app.models.doc.list.get(id)?.transform.matrix())
}

/// How many metres one object-space metre is, roughly.
fn matrix_scale(m: Mat4) -> f32 {
    let s = m.to_scale_rotation_translation().0.abs();
    ((s.x + s.y + s.z) / 3.0).max(1e-6)
}

/// True if the faces of `mesh` cover some of the UV square.
pub fn has_uvs(mesh: &Mesh) -> bool {
    let mut area = 0.0;
    for (fi, f) in mesh.faces.iter().enumerate() {
        for t in mesh.triangulate_face(fi as u32) {
            let (a, b, c) = (f.uvs[t[0]], f.uvs[t[1]], f.uvs[t[2]]);
            area += (b - a).perp_dot(c - a).abs() * 0.5;
        }
    }
    area > 1e-5
}

/// World-space corners of a painted model, with tangents for its normal map.
pub fn painted_vertices(mesh: &Mesh, m: Mat4) -> (Vec<PaintedVertex>, Vec<u32>) {
    let rm = tf_model::export::render_mesh(mesh);
    let indices: Vec<u32> = rm.indices.concat();
    let normal_m = m.inverse().transpose();
    let n = rm.positions.len();
    let mut tan = vec![Vec3::ZERO; n];
    let mut bit = vec![Vec3::ZERO; n];
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let (e1, e2) = (
            rm.positions[b] - rm.positions[a],
            rm.positions[c] - rm.positions[a],
        );
        let (d1, d2) = (rm.uvs[b] - rm.uvs[a], rm.uvs[c] - rm.uvs[a]);
        let r = d1.x * d2.y - d2.x * d1.y;
        if r.abs() < 1e-12 {
            continue;
        }
        let tu = (e1 * d2.y - e2 * d1.y) / r;
        let tv = (e2 * d1.x - e1 * d2.x) / r;
        for i in [a, b, c] {
            tan[i] += tu;
            bit[i] += tv;
        }
    }
    let vertices = (0..n)
        .map(|i| {
            let nl = rm.normals[i];
            let t = (tan[i] - nl * nl.dot(tan[i])).normalize_or(nl.any_orthonormal_vector());
            let w = if nl.cross(t).dot(bit[i]) < 0.0 {
                -1.0
            } else {
                1.0
            };
            let wn = normal_m.transform_vector3(nl).normalize_or_zero();
            let wt = m.transform_vector3(t).normalize_or_zero();
            PaintedVertex {
                position: m.transform_point3(rm.positions[i]).to_array(),
                normal: wn.to_array(),
                uv: rm.uvs[i].to_array(),
                tangent: [wt.x, wt.y, wt.z, w],
            }
        })
        .collect();
    (vertices, indices)
}

/// A file name made only of safe characters.
fn file_stem(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "model".into() } else { s }
}

impl EditorApp {
    fn model_name(&self, id: u64) -> String {
        self.models
            .doc
            .list
            .get(id)
            .map_or_else(|| "the model".into(), |m| m.name.clone())
    }

    /// Record one painting change made by `f`. Nothing is recorded if it
    /// changes nothing.
    pub fn paint_step(&mut self, label: &str, f: impl FnOnce(&mut PaintDoc)) {
        let before = self.texpaint.doc.clone();
        f(&mut self.texpaint.doc);
        if self.texpaint.doc != before {
            self.history.push(
                label,
                Snapshot::painting(PaintUndo::Whole(Box::new(before))),
            );
            self.texpaint.committed = self.texpaint.doc.clone();
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
    }

    /// Ctrl+C with the Paint texture tool: copy the picked layer.
    pub fn copy_paint_layer(&mut self, ctx: &egui::Context) {
        let Some(id) = self.models.doc.active else {
            self.message = "Pick a painted model first.".into();
            return;
        };
        let Some(p) = self.texpaint.doc.projects.get(&id) else {
            self.message = "This model is not painted yet, so there is no layer to copy.".into();
            return;
        };
        let Some(layer) = p.active.and_then(|l| p.layer(l)) else {
            self.message = "Pick a layer to copy first.".into();
            return;
        };
        let name = layer.name.clone();
        self.texpaint.layer_clip = Some((layer.clone(), p.resolution));
        ctx.copy_text(format!("TerraForge: layer {name}"));
        self.message = format!(
            "Copied layer {name}. Ctrl+V pastes it onto this model or another painted one."
        );
    }

    /// Ctrl+V with the Paint texture tool: paste the copied layer above the
    /// picked one, on the picked model.
    pub fn paste_paint_layer(&mut self) {
        let Some((layer, from)) = self.texpaint.layer_clip.clone() else {
            self.message =
                "Nothing has been copied yet. Pick a layer and press Ctrl+C first.".into();
            return;
        };
        let Some(id) = self
            .models
            .doc
            .active
            .filter(|id| self.texpaint.is_painted(*id))
        else {
            self.message = "Pick a painted model to paste the layer onto.".into();
            return;
        };
        let name = layer.name.clone();
        self.paint_step(&format!("Pasted layer {name}"), |doc| {
            if let Some(p) = doc.projects.get_mut(&id) {
                p.paste_layer(layer, from);
            }
        });
    }

    /// Record Inspector edits (sliders, names, colours) once the mouse is
    /// let go, so one slider drag is one undo step.
    pub fn commit_paint_edits(&mut self, ctx: &egui::Context) {
        if self.texpaint.stroke.is_some() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        self.flush_paint_edits();
    }

    /// Record Inspector edits now, mouse down or not: before the app closes
    /// or another scene replaces this one.
    pub fn flush_paint_edits(&mut self) {
        let s = &mut self.texpaint;
        if s.doc != s.committed {
            let before = std::mem::replace(&mut s.committed, s.doc.clone());
            self.history.push(
                "Changed painting settings",
                Snapshot::painting(PaintUndo::Whole(Box::new(before))),
            );
            self.message = "Changed painting settings. Ctrl+Z undoes it.".into();
        }
    }

    /// Start painting the active model at the chosen size.
    pub fn start_painting(&mut self, id: u64) {
        let name = self.model_name(id);
        let size = self.texpaint.resolution;
        self.paint_step(&format!("Started painting {name}"), |doc| {
            doc.projects.entry(id).or_insert_with(|| Project::new(size));
        });
    }

    /// Every frame: keep helper maps, fill pictures and finished pictures up
    /// to date, and send what changed to the GPU.
    pub fn paint_frame(
        &mut self,
        device: &tf_render::wgpu::Device,
        queue: &tf_render::wgpu::Queue,
    ) {
        if self.texpaint.last_mode != Some(self.mode) {
            if self.mode == Mode::Model && self.texpaint.last_mode.is_some() {
                // Back from the texture maker or material editor.
                self.texpaint.library_changed();
            }
            self.texpaint.last_mode = Some(self.mode);
        }
        // Forget models that are gone or no longer painted.
        let wanted: Vec<u64> = self
            .texpaint
            .doc
            .projects
            .keys()
            .copied()
            .filter(|id| self.models.doc.list.get(*id).is_some())
            .collect();
        self.texpaint.live.retain(|id, _| wanted.contains(id));
        for &id in &wanted {
            self.keep_bake_current(id);
        }
        self.make_fills();
        let s = &mut self.texpaint;
        for (id, l) in s.live.iter_mut() {
            let (Some(bake), Some(project)) = (&l.bake, s.doc.projects.get(id)) else {
                continue;
            };
            let look = look_of(project);
            if l.mixed_look.as_ref() != Some(&look) {
                l.mix = Some(Dirty::all(l.size));
                l.mixed_look = Some(look);
            }
            if let Some(region) = l.mix.take() {
                let full = region == Dirty::all(l.size);
                let changed = tf_paint::composite(
                    project,
                    bake,
                    &s.fills,
                    (!full).then_some(region),
                    &mut l.set,
                );
                tf_paint::add_dirty(&mut l.send, changed);
            }
        }
        self.send_painted(device, queue);
    }

    /// Start (or restart) the helper-map bake when the shape, size or bake
    /// settings changed, and pick up a finished bake.
    fn keep_bake_current(&mut self, id: u64) {
        let Some(project) = self.texpaint.doc.projects.get(&id) else {
            return;
        };
        let (size, settings) = (project.resolution, project.bake);
        let gen_changed = self
            .texpaint
            .live
            .get(&id)
            .is_none_or(|l| l.size != size || l.settings != settings);
        let shape = if gen_changed
            || self
                .texpaint
                .live
                .get(&id)
                .is_some_and(|l| l.mesh_sent != Some(self.models.generation))
        {
            local_mesh(self, id)
        } else {
            None
        };
        let s = &mut self.texpaint;
        if let Some(mesh) = shape {
            let stale = s
                .live
                .get(&id)
                .is_none_or(|l| l.mesh != mesh || l.size != size || l.settings != settings);
            if stale {
                let (tx, rx) = mpsc::channel();
                let m = mesh.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(MeshBake::new(&m, size, settings));
                });
                let old = s.live.remove(&id);
                s.live.insert(
                    id,
                    Live {
                        mesh,
                        size,
                        settings,
                        // Keep painting on the old maps until the new ones are ready.
                        bake: old
                            .as_ref()
                            .and_then(|o| (o.size == size).then(|| o.bake.clone()).flatten()),
                        job: Some(rx),
                        set: old.map_or_else(|| TextureSet::new(size), |o| o.set),
                        mix: None,
                        send: None,
                        maps_sent: false,
                        mesh_sent: None,
                        mixed_look: None,
                    },
                );
                s.stroke = None;
            }
        }
        if let Some(l) = s.live.get_mut(&id)
            && let Some(rx) = &l.job
        {
            match rx.try_recv() {
                Ok(bake) => {
                    l.bake = Some(Arc::new(bake));
                    l.job = None;
                    l.mix = Some(Dirty::all(l.size));
                    l.maps_sent = false;
                    l.mesh_sent = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => l.job = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    /// Make the pictures behind fill layers that are not made yet.
    fn make_fills(&mut self) {
        let mut needed: Vec<FillSource> = Vec::new();
        for p in self.texpaint.doc.projects.values() {
            for layer in &p.layers {
                if let tf_paint::LayerKind::Fill(f) = &layer.kind
                    && f.source != FillSource::Plain
                    && !self.texpaint.fills.contains_key(&f.source)
                    && !self.texpaint.missing_fills.contains(&f.source)
                    && !needed.contains(&f.source)
                {
                    needed.push(f.source.clone());
                }
            }
        }
        for source in needed {
            let maps = match &source {
                FillSource::Texture(stem) => self
                    .textures
                    .bake_by_stem(stem, FILL_SIZE)
                    .map(|m| FillMaps::from_texture(&m)),
                FillSource::Material(stem) => {
                    let found = self
                        .materials
                        .library
                        .iter()
                        .find(|e| e.file.file_stem().is_some_and(|s| s == stem.as_str()))
                        .map(|e| e.material.clone());
                    found
                        .map(|m| FillMaps::from_material(&m, FILL_SIZE, &mut self.materials.images))
                }
                FillSource::Plain => None,
            };
            match maps {
                Some(m) => {
                    self.texpaint.fills.insert(source, Arc::new(m));
                }
                None => {
                    self.notices.push(format!(
                        "A fill layer uses {}, which is not in the library any more, so it shows its plain colour.",
                        source.label()
                    ));
                    self.texpaint.missing_fills.insert(source);
                }
            }
            for l in self.texpaint.live.values_mut() {
                l.mix = Some(Dirty::all(l.size));
            }
        }
    }

    /// Send changed pictures and shapes of painted models to the GPU.
    fn send_painted(&mut self, device: &tf_render::wgpu::Device, queue: &tf_render::wgpu::Queue) {
        let generation = self.models.generation;
        let mut matrices = HashMap::new();
        for id in self.texpaint.live.keys() {
            // Hidden for editing, drawn while playing.
            let shown = self.playing() || self.thing_shown(crate::things::Thing::Model(*id));
            if let Some(m) = self.models.doc.list.get(*id).filter(|_| shown) {
                matrices.insert(*id, m.transform.matrix());
            }
        }
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let mut shown = HashSet::new();
        for (id, l) in self.texpaint.live.iter_mut() {
            let Some(&m) = matrices.get(id) else { continue };
            if l.bake.is_none() {
                continue;
            }
            let maps = PaintedMaps {
                size: l.set.size as u32,
                base: &l.set.base,
                orm: &l.set.orm,
                normal: &l.set.normal,
                glow: &l.set.emissive,
            };
            if !l.maps_sent {
                renderer.set_painted_maps(device, queue, *id, &maps, None);
                l.maps_sent = true;
                l.send = None;
            } else if let Some(d) = l.send.take() {
                let rect = [d.x0 as u32, d.y0 as u32, d.x1 as u32, d.y1 as u32];
                renderer.set_painted_maps(device, queue, *id, &maps, Some(rect));
            }
            if l.mesh_sent != Some(generation) {
                let (v, i) = painted_vertices(&l.mesh, m);
                renderer.set_painted_mesh(device, *id, &v, &i);
                l.mesh_sent = Some(generation);
            }
            shown.insert(*id);
        }
        renderer.retain_painted(|id| shown.contains(&id));
        if shown != self.texpaint.shown {
            self.texpaint.shown = shown;
            self.models.reupload();
        }
    }

    /// Where the mouse ray meets the active painted model: model id,
    /// object-space point and normal, world point and normal.
    fn paint_hit(
        &self,
        rect: Rect,
        aspect: f32,
        at: Pos2,
    ) -> Option<(u64, Vec3, Vec3, Vec3, Vec3)> {
        let id = self.models.doc.active?;
        let (bake, _) = self.texpaint.ready(id)?;
        let m = model_matrix(self, id)?;
        let inv = m.inverse();
        let (o, d) = self.model_ray(rect, aspect, at);
        let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
        let hit = bake.bvh.closest(lo, ld, f32::MAX)?;
        let p = lo + ld * hit.t;
        let n = bake.hit_normal(&hit);
        let wn = inv.transpose().transform_vector3(n).normalize_or_zero();
        Some((id, p, n, m.transform_point3(p), wn))
    }

    /// Mouse work in the 3D view with the Paint texture tool.
    pub fn paint_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        let rect = response.rect;
        let pointer = response.hover_pos().or(response.interact_pointer_pos());
        let hit = pointer.and_then(|at| self.paint_hit(rect, aspect, at));
        self.texpaint.hover = hit.map(|h| (h.3, h.4));
        let (alt, ctrl) = ui.input(|i| (i.modifiers.alt, i.modifiers.command));

        // Ctrl+drag moves a stencil or the picture to project.
        if ctrl && response.dragged_by(PointerButton::Primary) {
            let d = response.drag_delta();
            let shift = Vec2::new(d.x / rect.width(), d.y / rect.height());
            if self.texpaint.tool == PaintTool::Project
                && let Some(p) = &mut self.texpaint.projection
            {
                p.place.center += shift;
            } else if let Some(s) = &mut self.texpaint.stencil {
                s.place.center += shift;
            }
            return;
        }
        if self.texpaint.tool == PaintTool::Project {
            return;
        }
        // Alt+click: where the clone tool copies from.
        if self.texpaint.tool == PaintTool::Clone
            && alt
            && response.clicked_by(PointerButton::Primary)
        {
            if let Some((id, p, ..)) = hit {
                self.texpaint.clone_source = Some((id, p));
                self.texpaint.clone_fresh = true;
                self.message = "Clone source set. Now paint where the copy should go.".into();
            }
            return;
        }
        if response.drag_started_by(PointerButton::Primary)
            || response.clicked_by(PointerButton::Primary)
        {
            self.begin_paint_stroke(hit.map(|h| h.0));
        }
        let down = ui.input(|i| i.pointer.primary_down());
        if down && let Some((id, p, n, ..)) = hit {
            self.paint_dab(id, p, n);
        }
        if !down {
            self.finish_paint_stroke();
        }
    }

    fn begin_paint_stroke(&mut self, id: Option<u64>) {
        let Some(id) = id else {
            if self
                .models
                .doc
                .active
                .is_some_and(|a| self.texpaint.baking(a))
            {
                self.message = "Still getting the model ready for painting. One moment.".into();
            }
            return;
        };
        let s = &self.texpaint;
        let Some(project) = s.doc.projects.get(&id) else {
            return;
        };
        if let Some(why) = tf_paint::why_not(project) {
            self.message = why.into();
            return;
        }
        let mode = s.tool.brush_mode();
        let mut brush = s.brush.clone();
        brush.mode = mode;
        let clone_from = if mode == BrushMode::Clone {
            match s.clone_source {
                Some((src, _)) if src == id => s.ready(id).map(|(_, set)| Arc::new(set.clone())),
                _ => {
                    self.message = "Alt+click where to copy from first.".into();
                    return;
                }
            }
        } else {
            None
        };
        if let Some(stroke) = Stroke::begin(project) {
            self.texpaint.stroke = Some(ActiveStroke {
                model: id,
                stroke,
                clone_from,
                brush,
                mode,
            });
        }
    }

    fn paint_dab(&mut self, id: u64, p: Vec3, n: Vec3) {
        let scale = model_matrix(self, id).map_or(1.0, matrix_scale);
        let view_proj = self.camera.view_projection(self.models.view_aspect);
        let aspect = self.models.view_aspect;
        let model = model_matrix(self, id).unwrap_or(Mat4::IDENTITY);
        let s = &mut self.texpaint;
        let Some(active) = s.stroke.as_mut().filter(|a| a.model == id) else {
            return;
        };
        if active.mode == BrushMode::Clone && s.clone_fresh {
            if let Some((_, src)) = s.clone_source {
                s.brush.clone_offset = src - p;
            }
            s.clone_fresh = false;
        }
        let mut brush = active.brush.clone();
        brush.radius = s.brush.radius / scale;
        brush.clone_offset = s.brush.clone_offset;
        let stencil = s.stencil.as_ref().map(|st| Stencil {
            picture: st.place.picture.clone(),
            to_picture: st.place.to_picture(view_proj, model, aspect),
            invert: st.invert,
        });
        let (Some(project), Some(l)) = (s.doc.projects.get_mut(&id), s.live.get_mut(&id)) else {
            return;
        };
        let Some(bake) = l.bake.clone() else { return };
        if let Some(d) = active.stroke.drag_to(
            project,
            &bake,
            &brush,
            stencil.as_ref(),
            active.clone_from.as_deref(),
            p,
            n,
        ) {
            tf_paint::add_dirty(&mut l.mix, d);
        }
    }

    pub fn finish_paint_stroke(&mut self) {
        let Some(active) = self.texpaint.stroke.take() else {
            return;
        };
        let Some(project) = self.texpaint.doc.projects.get(&active.model) else {
            return;
        };
        let on_mask = active.stroke.on_mask;
        let layer = project
            .layer(active.stroke.layer)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        if let Some(diff) = active.stroke.finish(project) {
            let verb = match active.mode {
                BrushMode::Erase => "Erased on",
                BrushMode::Clone => "Cloned on",
                BrushMode::Paint => "Painted on",
            };
            let what = if on_mask {
                format!("{layer} mask")
            } else {
                layer
            };
            let name = self.model_name(active.model);
            let label = format!("{verb} {what} ({name})");
            self.history.push(
                label.clone(),
                Snapshot::painting(PaintUndo::Stroke {
                    model: active.model,
                    diff,
                }),
            );
            self.texpaint.committed = self.texpaint.doc.clone();
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
    }

    /// Lay the projection picture onto the active model as seen now.
    pub fn project_now(&mut self) {
        let Some(id) = self.models.doc.active else {
            return;
        };
        let Some(m) = model_matrix(self, id) else {
            return;
        };
        let aspect = self.models.view_aspect;
        let view_proj = self.camera.view_projection(aspect);
        let eye = m.inverse().transform_point3(self.camera.position);
        let s = &mut self.texpaint;
        let Some(over) = &s.projection else {
            self.message = "Load a picture to project first.".into();
            return;
        };
        let (Some(project), Some(l)) = (s.doc.projects.get_mut(&id), s.live.get_mut(&id)) else {
            return;
        };
        let Some(bake) = l.bake.clone() else {
            self.message = "Still getting the model ready for painting. One moment.".into();
            return;
        };
        if let Some(why) = tf_paint::why_not(project) {
            self.message = why.into();
            return;
        }
        let Some(mut stroke) = Stroke::begin(project) else {
            return;
        };
        let to_picture = over.place.to_picture(view_proj, m, aspect);
        let d = stroke.project_picture(
            project,
            &bake,
            &over.place.picture,
            to_picture,
            eye,
            over.strength,
            &s.brush.values,
            s.brush.channels,
        );
        let name = over.place.name.clone();
        if let Some(d) = d {
            tf_paint::add_dirty(&mut l.mix, d);
        }
        match stroke.finish(project) {
            Some(diff) => {
                let label = format!("Projected {name} onto {}", self.model_name(id));
                self.history.push(
                    label.clone(),
                    Snapshot::painting(PaintUndo::Stroke { model: id, diff }),
                );
                self.texpaint.committed = self.texpaint.doc.clone();
                self.message = format!("{label}. Ctrl+Z undoes it.");
            }
            None => {
                self.message =
                    "The picture does not cover the model from here. Move it over the model, or turn the camera."
                        .into();
            }
        }
    }

    /// Brush circle, clone source and stencil or picture over the 3D view.
    pub fn draw_paint_overlay(&mut self, ui: &egui::Ui, rect: Rect, aspect: f32) {
        if self.mode != Mode::Model || self.tool != Tool::PaintTexture {
            return;
        }
        let screen = self.model_screen(rect, aspect);
        let painter = ui.painter_at(rect);
        let accent = ui.visuals().selection.stroke.color;
        let over = match self.texpaint.tool {
            PaintTool::Project => self
                .texpaint
                .projection
                .as_ref()
                .map(|p| (&p.place.handle, p.place.corners(rect), 0.55)),
            _ => self
                .texpaint
                .stencil
                .as_ref()
                .map(|s| (&s.place.handle, s.place.corners(rect), 0.35)),
        };
        if let Some((handle, c, alpha)) = over {
            let mut mesh = egui::Mesh::with_texture(handle.id());
            let tint = Color32::from_white_alpha((alpha * 255.0) as u8);
            for (p, uv) in c
                .iter()
                .zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
            {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: *p,
                    uv: egui::pos2(uv.0, uv.1),
                    color: tint,
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
            painter.add(egui::Shape::mesh(mesh));
            let mut outline = c.to_vec();
            outline.push(c[0]);
            painter.add(egui::Shape::line(outline, Line::new(1.0, accent)));
        }
        if self.texpaint.tool == PaintTool::Project {
            return;
        }
        if let Some((p, n)) = self.texpaint.hover {
            let r = self.texpaint.brush.radius;
            let (a, b) = n.any_orthonormal_pair();
            let ring: Vec<Pos2> = (0..=32)
                .filter_map(|k| {
                    let t = k as f32 / 32.0 * std::f32::consts::TAU;
                    screen.project(p + (a * t.cos() + b * t.sin()) * r)
                })
                .collect();
            if ring.len() > 2 {
                let colour = if self.texpaint.tool == PaintTool::Erase {
                    ui.visuals().warn_fg_color
                } else {
                    accent
                };
                painter.add(egui::Shape::line(ring, Line::new(1.5, colour)));
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if self.texpaint.tool == PaintTool::Clone
            && let Some((id, src)) = self.texpaint.clone_source
            && let Some(m) = model_matrix(self, id)
            && let Some(at) = screen.project(m.transform_point3(src))
        {
            let c = ui.visuals().strong_text_color();
            painter.line_segment(
                [at - egui::vec2(6.0, 0.0), at + egui::vec2(6.0, 0.0)],
                Line::new(2.0, c),
            );
            painter.line_segment(
                [at - egui::vec2(0.0, 6.0), at + egui::vec2(0.0, 6.0)],
                Line::new(2.0, c),
            );
        }
    }

    /// Painted maps for a model's .glb, if it is painted and ready.
    pub fn painted_glb(&mut self, id: u64) -> Option<tf_model::export::GlbTextures> {
        let stem = file_stem(&self.model_name(id));
        let s = &mut self.texpaint;
        let project = s.doc.projects.get(&id)?;
        let l = s.live.get_mut(&id)?;
        let bake = l.bake.clone()?;
        if let Some(region) = l.mix.take() {
            let d = tf_paint::composite(project, &bake, &s.fills, Some(region), &mut l.set);
            tf_paint::add_dirty(&mut l.send, d);
        }
        Some(tf_paint::png_set(&l.set, &bake, &stem).glb_textures())
    }

    /// Save the active model's texture set as Unity PNGs.
    pub fn export_texture_set(&mut self, id: u64) {
        let name = self.model_name(id);
        let stem = file_stem(&name);
        let dir = std::env::current_dir()
            .unwrap_or_default()
            .join("exports")
            .join("textures")
            .join(&stem);
        let s = &mut self.texpaint;
        let (Some(project), Some(l)) = (s.doc.projects.get(&id), s.live.get_mut(&id)) else {
            return;
        };
        let Some(bake) = l.bake.clone() else {
            self.message = "Still getting the model ready for painting. One moment.".into();
            return;
        };
        if let Some(region) = l.mix.take() {
            let d = tf_paint::composite(project, &bake, &s.fills, Some(region), &mut l.set);
            tf_paint::add_dirty(&mut l.send, d);
        }
        let pngs = tf_paint::png_set(&l.set, &bake, &stem);
        match tf_paint::write_unity(&pngs, &dir) {
            Ok(files) => {
                self.message = format!(
                    "Saved {} files for Unity in {}. The note there says which map goes where.",
                    files.len(),
                    dir.display()
                );
            }
            Err(e) => {
                let text = format!("Could not save the texture set: {e}");
                self.notices.push(text.clone());
                self.message = text;
            }
        }
    }

    fn painting_dir(&self, id: u64) -> PathBuf {
        std::env::current_dir()
            .unwrap_or_default()
            .join("paintings")
            .join(file_stem(&self.model_name(id)))
    }

    /// Save the active model's layers to the paintings folder.
    pub fn save_painting(&mut self, id: u64) {
        let dir = self.painting_dir(id);
        let Some(project) = self.texpaint.doc.projects.get(&id) else {
            return;
        };
        match tf_paint::save_dir(project, &dir) {
            Ok(()) => self.message = format!("Saved the painting in {}.", dir.display()),
            Err(e) => {
                let text = format!("Could not save the painting: {e}");
                self.notices.push(text.clone());
                self.message = text;
            }
        }
    }

    /// Load the active model's layers from the paintings folder.
    pub fn open_painting(&mut self, id: u64) {
        let dir = self.painting_dir(id);
        match tf_paint::load_dir(&dir) {
            Ok(project) => {
                let name = self.model_name(id);
                self.paint_step(&format!("Opened the saved painting of {name}"), |doc| {
                    doc.projects.insert(id, project);
                });
            }
            Err(e) => {
                let text = format!(
                    "Could not open a saved painting from {}: {e}",
                    dir.display()
                );
                self.notices.push(text.clone());
                self.message = text;
            }
        }
    }

    /// Load a picture file for the stencil or the projection tool.
    pub fn load_paint_picture(&mut self, ctx: &egui::Context, stencil: bool) {
        let Some(path) = crate::file_dialog::FileDialog::new()
            .add_filter("Pictures", &["png", "jpg", "jpeg", "tga", "bmp"])
            .pick_file()
        else {
            return;
        };
        let img = match image::open(&path) {
            Ok(i) => i,
            Err(e) => {
                let text = format!("Could not read {}: {e}", path.display());
                self.notices.push(text.clone());
                self.message = text;
                return;
            }
        };
        let name = path
            .file_stem()
            .map_or_else(|| "picture".into(), |s| s.to_string_lossy().into_owned());
        let rgba = img.thumbnail(512, 512).to_rgba8();
        let (w, h) = rgba.dimensions();
        let colour =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        let handle = ctx.load_texture(
            format!("paint-{name}"),
            colour,
            egui::TextureOptions::LINEAR,
        );
        let shape = img.width() as f32 / img.height().max(1) as f32;
        if stencil {
            self.texpaint.stencil = Some(StencilOverlay {
                place: Overlay {
                    name: name.clone(),
                    picture: Arc::new(StencilPicture::from_image(&img)),
                    shape,
                    handle,
                    center: Vec2::splat(0.5),
                    size: 0.4,
                    angle: 0.0,
                },
                invert: false,
            });
            self.message = format!("{name} is the stencil. The brush paints where it is light.");
        } else {
            self.texpaint.projection = Some(ProjectionOverlay {
                place: Overlay {
                    name: name.clone(),
                    picture: Arc::new(ProjectionPicture::from_image(&img)),
                    shape,
                    handle,
                    center: Vec2::splat(0.5),
                    size: 0.5,
                    angle: 0.0,
                },
                strength: 1.0,
            });
            self.message = format!("Place {name} over the model, then press Project.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> Mesh {
        let mut m = tf_model::primitives::cube(1.0);
        tf_model::uv::unwrap(&mut m, None, 0.02);
        m
    }

    #[test]
    fn tangents_follow_u_and_stay_on_the_surface() {
        let mesh = cube();
        let (v, i) = painted_vertices(&mesh, Mat4::IDENTITY);
        assert!(!i.is_empty() && i.len() % 3 == 0);
        for p in &v {
            let n = Vec3::from(p.normal);
            let t = Vec3::new(p.tangent[0], p.tangent[1], p.tangent[2]);
            assert!((n.length() - 1.0).abs() < 1e-3);
            assert!((t.length() - 1.0).abs() < 1e-3);
            assert!(n.dot(t).abs() < 1e-3, "tangent leaves the surface");
            assert!(p.tangent[3] == 1.0 || p.tangent[3] == -1.0);
        }
    }

    #[test]
    fn moved_models_send_moved_corners() {
        let mesh = cube();
        let m =
            Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0)) * Mat4::from_scale(Vec3::splat(2.0));
        let (a, _) = painted_vertices(&mesh, Mat4::IDENTITY);
        let (b, _) = painted_vertices(&mesh, m);
        let pa = Vec3::from(a[0].position);
        let pb = Vec3::from(b[0].position);
        assert!((pb - (pa * 2.0 + Vec3::new(5.0, 0.0, 0.0))).length() < 1e-4);
        assert!((Vec3::from(b[0].normal).length() - 1.0).abs() < 1e-3);
        assert!((matrix_scale(m) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn layer_settings_mix_again_but_brush_pixels_dont() {
        let mut p = Project::new(64);
        let id = p.add_layer(tf_paint::Layer::paint("Paint"));
        let before = look_of(&p);
        // A stroke marks its own texels; the look stays the same.
        p.replace_plane(
            id,
            tf_paint::Part::Channel(tf_paint::Channel::BaseColour),
            Some(Arc::new(tf_paint::Plane::new(64, 3))),
        );
        assert_eq!(look_of(&p), before);
        // An Inspector edit changes it, so the whole set is mixed again.
        p.layer_mut(id).unwrap().opacity = 0.5;
        assert_ne!(look_of(&p), before);
        let mut q = p.clone();
        q.add_layer(tf_paint::Layer::fill("Paper", tf_paint::Fill::default()));
        assert_ne!(look_of(&q), look_of(&p));
    }

    #[test]
    fn uv_check_sees_unwrapped_and_blank_layouts() {
        assert!(has_uvs(&cube()));
        let mut blank = cube();
        for f in &mut blank.faces {
            f.uvs.iter_mut().for_each(|u| *u = Vec2::ZERO);
        }
        assert!(!has_uvs(&blank));
    }

    #[test]
    fn stencil_placement_maps_the_view_middle_to_the_picture_middle() {
        // A camera-free check: identity view-projection means clip = object.
        let ctx = egui::Context::default();
        let handle = ctx.load_texture(
            "t",
            egui::ColorImage::filled([1, 1], Color32::WHITE),
            Default::default(),
        );
        let o = Overlay {
            name: "t".into(),
            picture: Arc::new(()),
            shape: 1.0,
            handle,
            center: Vec2::splat(0.5),
            size: 0.5,
            angle: 0.0,
        };
        let m = o.to_picture(Mat4::IDENTITY, Mat4::IDENTITY, 1.0);
        let mid = m.project_point3(Vec3::ZERO);
        assert!((mid.x - 0.5).abs() < 1e-5 && (mid.y - 0.5).abs() < 1e-5);
        // A quarter of the view up (clip y +0.5) is half the picture up.
        let up = m.project_point3(Vec3::new(0.0, 0.5, 0.0));
        assert!((up.y - 0.0).abs() < 1e-5, "{up}");
        let right = m.project_point3(Vec3::new(0.5, 0.0, 0.0));
        assert!((right.x - 1.0).abs() < 1e-5, "{right}");
    }
}
