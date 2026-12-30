//! Model mode: build and change models the Blender way.
//!
//! All shape work is in `tf_model`; this module keeps the models in the
//! editor, records every step in the one undo history, and connects the
//! Tool shelf, Inspector and 3D view to it.

mod extras;
pub use extras::ModelExtras;
mod keys;
pub use keys::take_tab;
mod panels;
mod view;

use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::things::Thing;
use std::collections::BTreeSet;
use std::path::Path;
use tf_core::glam::{Mat4, Quat, Vec2, Vec3};
use tf_model::check::Finding;
use tf_model::clipboard::{self, ModelClip, SettingsPick};
use tf_model::ops::{self, KnifePoint};
use tf_model::{ElementMode, Mesh, MeshSelection, Model, ModelList, Primitive};

/// Everything in Model mode that undo and redo bring back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelDoc {
    pub list: ModelList,
    /// The model the Inspector shows and Edit shape works on.
    pub active: Option<u64>,
    /// Models picked in Whole models.
    pub picked: BTreeSet<u64>,
    /// Editing the active model's points, edges and faces.
    pub editing: bool,
    pub element: ElementMode,
    /// Picked points, edges and faces of the active model.
    pub sel: MeshSelection,
    /// What Copy took in Model mode.
    pub clip: Option<ModelClip>,
    /// With copied whole models: what the scene kept for each of them
    /// outside the model (physics, game rules, painting), in the same order.
    pub clip_extras: Vec<ModelExtras>,
    /// The character is picked (its bones are drawn while it or a bone is).
    pub picked_character: bool,
    /// A bone of the character, picked on its own. Kept in step with
    /// `chars.selected_bone` (decision Q1).
    pub picked_bone: Option<usize>,
    /// The Ground row is picked (decision Q2).
    pub picked_ground: bool,
    /// Placed sounds picked in Whole models, by id.
    pub picked_sounds: std::collections::BTreeSet<u64>,
    /// The last thing clicked; the first in the list after a box pick.
    pub active_thing: Option<Thing>,
    /// Groups in the In the scene list (folders; nothing moves with them).
    pub groups: crate::scene_groups::Groups,
    /// The group last picked by its row, for the Inspector's heading.
    pub picked_group: Option<u64>,
}

impl ModelDoc {
    pub fn active_model(&self) -> Option<&Model> {
        self.active.and_then(|id| self.list.get(id))
    }

    /// Change the active model's shape with an edit tool. The tool gets the
    /// shape and what is picked, and returns what to pick next.
    pub fn edit(
        &mut self,
        f: impl FnOnce(&mut Mesh, &MeshSelection) -> Result<MeshSelection, String>,
    ) -> Result<(), String> {
        let id = self.active.ok_or("Pick a model first.")?;
        let model = self.list.get_mut(id).ok_or("Pick a model first.")?;
        let next = f(&mut model.mesh, &self.sel)?;
        self.sel = next.flushed(&model.mesh, self.element);
        Ok(())
    }

    /// Picked models, the active one first.
    pub fn picked_ids(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = self
            .active
            .filter(|a| self.picked.contains(a))
            .into_iter()
            .collect();
        ids.extend(
            self.picked
                .iter()
                .copied()
                .filter(|&i| Some(i) != self.active),
        );
        ids
    }
}

/// Which axis Move, Turn and Resize keep to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    /// Move along the screen; turn around the view; resize evenly.
    #[default]
    Free,
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Axis; 4] = [Axis::Free, Axis::X, Axis::Y, Axis::Z];

    pub fn label(self) -> &'static str {
        match self {
            Axis::Free => "Free",
            Axis::X => "X (red)",
            Axis::Y => "Y (up)",
            Axis::Z => "Z (blue)",
        }
    }

    pub fn vector(self) -> Option<Vec3> {
        match self {
            Axis::Free => None,
            Axis::X => Some(Vec3::X),
            Axis::Y => Some(Vec3::Y),
            Axis::Z => Some(Vec3::Z),
        }
    }
}

/// An edit tool with amounts, shown as a preview until Apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpKind {
    Extrude,
    ExtrudeEach,
    Inset,
    Bevel,
    LoopCut,
    Subdivide,
    MergeByDistance,
}

impl OpKind {
    pub fn label(self) -> &'static str {
        match self {
            OpKind::Extrude => "Extrude",
            OpKind::ExtrudeEach => "Extrude each face",
            OpKind::Inset => "Inset",
            OpKind::Bevel => "Bevel",
            OpKind::LoopCut => "Loop cut",
            OpKind::Subdivide => "Subdivide",
            OpKind::MergeByDistance => "Merge points that touch",
        }
    }

    pub fn history_label(self) -> &'static str {
        match self {
            OpKind::Extrude => "Extruded",
            OpKind::ExtrudeEach => "Extruded each face",
            OpKind::Inset => "Inset faces",
            OpKind::Bevel => "Bevelled edges",
            OpKind::LoopCut => "Loop cut",
            OpKind::Subdivide => "Subdivided",
            OpKind::MergeByDistance => "Merged points that touch",
        }
    }

    /// What the amount means, with its unit.
    pub fn amount_label(self) -> Option<&'static str> {
        match self {
            OpKind::Extrude | OpKind::ExtrudeEach => Some("Distance (m)"),
            OpKind::Inset => Some("Width (m)"),
            OpKind::Bevel => Some("Width (m)"),
            OpKind::LoopCut => Some("Slide (-1 to 1)"),
            OpKind::MergeByDistance => Some("Closer than (m)"),
            OpKind::Subdivide => None,
        }
    }

    pub fn count_label(self) -> Option<&'static str> {
        match self {
            OpKind::Bevel => Some("Steps (1 is a flat cut)"),
            OpKind::LoopCut => Some("Number of cuts"),
            OpKind::Subdivide => Some("Number of cuts"),
            _ => None,
        }
    }
}

/// A tool waiting for Apply or Cancel. The shape shown is `before` with the
/// tool run on it, redone each time a setting changes.
#[derive(Clone, Debug)]
pub struct Pending {
    pub kind: OpKind,
    pub before: ModelDoc,
    pub amount: f32,
    pub count: u32,
    /// Inset: each face on its own.
    pub each: bool,
    /// Result of the last run: what it made, or why it could not.
    pub outcome: Result<String, String>,
}

/// A Move, Turn or Resize drag in progress.
#[derive(Clone, Debug)]
pub struct Drag {
    pub before: ModelDoc,
    /// World point everything moves, turns and sizes around.
    pub pivot: Vec3,
    pub total: Vec2,
    /// Where the mouse was pressed.
    pub pressed: eframe::egui::Pos2,
    /// The gizmo handle the drag is on now; None for a drag anywhere.
    /// X, Y or Z during the drag swap it.
    pub start: Option<crate::gizmo::DragStart>,
    /// The handle the drag started on, to go back to.
    pub first: Option<crate::gizmo::Handle>,
    /// Whole models: the picked things and their parts as they were at the
    /// start. None in Edit shape.
    pub things: Option<crate::things::ThingsDrag>,
}

/// Model mode's own state that is not part of undo.
pub struct ModelState {
    pub doc: ModelDoc,
    /// The doc as last recorded in the history, to spot Inspector edits.
    pub(crate) committed: ModelDoc,
    /// Bumped on every change, so the 3D view re-uploads.
    pub generation: u64,
    uploaded: Option<u64>,
    /// While playing: where physics or game rules have moved each model, as
    /// a matrix applied to its shape in the world. Drawing only, never saved.
    pub play_poses: Option<std::collections::HashMap<u64, Mat4>>,
    /// While playing: copies game rules made of models, as (model id, the
    /// matrix for its shape, Set colour's tint). Drawing only, never saved.
    pub play_copies: Vec<(u64, Mat4, Option<[f32; 3]>)>,
    /// While playing: Set colour's tints on models, by model id. Drawing
    /// only, never saved.
    pub play_tints: std::collections::HashMap<u64, [f32; 3]>,
    cache_generation: Option<u64>,
    /// Finished shapes in world space, by model id: the shown models first,
    /// then the hidden ones.
    cache: Vec<(u64, Mesh)>,
    /// How many of `cache` are shown in the 3D view.
    cache_shown: usize,
    /// For each model in `cache`, which modifiers were held back or cut
    /// short for making too many faces.
    held_back: Vec<(u64, Vec<bool>)>,
    pub pending: Option<Pending>,
    pub drag: Option<Drag>,
    pub box_from: Option<egui::Pos2>,
    /// Knife points clicked so far, with where they are in the world.
    pub knife: Vec<(KnifePoint, Vec3)>,
    pub axis: Axis,
    pub see_through: bool,
    pub shape_choice: usize,
    pub pick: SettingsPick,
    pub findings: Option<Vec<Finding>>,
    pub slot_choice: u16,
    pub auto_smooth_angle: f32,
    /// Shape of the 3D view, for placing new models in the middle of it.
    pub view_aspect: f32,
    pub show_uvs: bool,
    /// Export moves the models so the middle of their base is at 0, 0, 0.
    pub export_to_origin: bool,
    /// Tab was pressed in the 3D view (taken out before egui moves focus).
    pub tab_pressed: bool,
    /// An Inspector number drag on a placed object or the character.
    pub row_edit: Option<crate::things::RowEdit>,
    /// Which groups are shut in the list, and a name being typed.
    pub groups_view: crate::scene_groups::GroupsView,
}

use eframe::egui;

impl Default for ModelState {
    fn default() -> Self {
        Self {
            doc: ModelDoc::default(),
            committed: ModelDoc::default(),
            generation: 1,
            uploaded: None,
            play_poses: None,
            play_copies: Vec::new(),
            play_tints: Default::default(),
            cache_generation: None,
            cache: Vec::new(),
            cache_shown: 0,
            held_back: Vec::new(),
            pending: None,
            drag: None,
            box_from: None,
            knife: Vec::new(),
            axis: Axis::Free,
            see_through: false,
            shape_choice: 0,
            pick: SettingsPick::default(),
            findings: None,
            slot_choice: 0,
            auto_smooth_angle: 30.0,
            view_aspect: 1.6,
            show_uvs: true,
            export_to_origin: true,
            tab_pressed: false,
            row_edit: None,
            groups_view: Default::default(),
        }
    }
}

/// File types Model mode can export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    /// glTF binary: Unity with glTFast, Godot, Blender, the web.
    Glb,
    /// FBX binary: Unity's own importer, Maya, Blender.
    Fbx,
    /// Plain OBJ for other tools.
    Obj,
}

impl ModelState {
    pub fn touch(&mut self) {
        self.generation += 1;
        self.findings = None;
    }

    /// Send the models to the GPU again next frame, without rebuilding them.
    pub fn redraw(&mut self) {
        self.uploaded = None;
    }

    /// Finished shapes (modifiers applied) in world space, for drawing and
    /// picking in the 3D view. Models hidden with their eye or their group's
    /// are left out; [`ModelState::play_meshes`] has them too.
    pub fn world_meshes(&mut self) -> &[(u64, Mesh)] {
        self.build_meshes();
        &self.cache[..self.cache_shown]
    }

    /// Every model's finished shape in world space, hidden ones included:
    /// hiding is for editing, so Play and physics still have them.
    pub fn play_meshes(&mut self) -> &[(u64, Mesh)] {
        self.build_meshes();
        &self.cache
    }

    fn build_meshes(&mut self) {
        if self.cache_generation == Some(self.generation) {
            return;
        }
        self.cache.clear();
        self.held_back.clear();
        let groups = &self.doc.groups;
        let shown = |m: &Model| m.visible && groups.shows(crate::scene_groups::Member::Model(m.id));
        let (front, back): (Vec<&Model>, Vec<&Model>) =
            self.doc.list.models.iter().partition(|m| shown(m));
        self.cache_shown = 0;
        for (i, list) in [front, back].into_iter().enumerate() {
            for m in list {
                let Some((mut mesh, held)) = self.doc.list.evaluated_noting(m.id) else {
                    continue;
                };
                mesh.transform(m.transform.matrix());
                self.cache.push((m.id, mesh));
                self.held_back.push((m.id, held));
                if i == 0 {
                    self.cache_shown += 1;
                }
            }
        }
        self.cache_generation = Some(self.generation);
    }

    /// Which of a model's modifiers were held back or cut short for making
    /// too many faces (by place in its list).
    pub fn held_back(&mut self, id: u64) -> Vec<bool> {
        self.world_meshes();
        self.held_back
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, h)| h.clone())
            .unwrap_or_default()
    }

    pub fn world_mesh(&mut self, id: u64) -> Option<&Mesh> {
        self.world_meshes()
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, m)| m)
    }

    /// Send the plain models to the GPU again on the next frame.
    pub fn reupload(&mut self) {
        self.uploaded = None;
    }

    /// After undo, redo or loading: the doc is new, so nothing is pending.
    pub fn reset_after_history(&mut self) {
        self.pending = None;
        self.drag = None;
        self.knife.clear();
        self.committed = self.doc.clone();
        self.touch();
    }
}

/// Amounts a tool starts with, scaled to the model so the preview is visible.
fn start_amount(kind: OpKind, size: f32) -> f32 {
    let s = size.max(0.01);
    match kind {
        OpKind::Extrude | OpKind::ExtrudeEach => (s * 0.25).clamp(0.01, 5.0),
        OpKind::Inset => (s * 0.08).clamp(0.005, 1.0),
        OpKind::Bevel => (s * 0.05).clamp(0.002, 0.5),
        OpKind::LoopCut => 0.0,
        OpKind::MergeByDistance => 0.001,
        OpKind::Subdivide => 0.0,
    }
}

fn start_count(kind: OpKind) -> u32 {
    match kind {
        OpKind::Bevel => 1,
        OpKind::LoopCut | OpKind::Subdivide => 1,
        _ => 0,
    }
}

/// Run a previewed tool on `doc` (a copy of `before`).
fn run_pending(p: &Pending, doc: &mut ModelDoc) -> Result<String, String> {
    let faces_before = doc.active_model().map_or(0, |m| m.mesh.faces.len());
    let verts_before = doc.active_model().map_or(0, |m| m.mesh.positions.len());
    let (amount, count, each) = (p.amount, p.count, p.each);
    let e = |r: ops::EditResult| r.map_err(|e| e.0);
    match p.kind {
        OpKind::Extrude => doc.edit(|m, s| e(ops::extrude(m, s, amount)))?,
        OpKind::ExtrudeEach => doc.edit(|m, s| {
            if s.faces.is_empty() {
                return Err("Pick faces to extrude first.".into());
            }
            e(ops::extrude_individual(m, &s.faces, amount))
        })?,
        OpKind::Inset => doc.edit(|m, s| e(ops::inset(m, &s.faces, amount, each)))?,
        OpKind::Bevel => doc.edit(|m, s| {
            if s.edges.is_empty() {
                return Err("Pick edges to bevel first.".into());
            }
            e(ops::bevel(m, &s.edges, amount, count.max(1)))
        })?,
        OpKind::LoopCut => doc.edit(|m, s| {
            let Some(&edge) = s.edges.iter().next() else {
                return Err("Pick one edge. The cut goes around the model across it.".into());
            };
            e(ops::loop_cut(
                m,
                edge,
                count.max(1),
                amount.clamp(-1.0, 1.0),
            ))
        })?,
        OpKind::Subdivide => doc.edit(|m, s| e(ops::subdivide(m, s, count.max(1))))?,
        OpKind::MergeByDistance => {
            let mut merged = 0;
            doc.edit(|m, s| {
                let only = (!s.verts.is_empty()).then_some(&s.verts);
                merged = ops::merge_by_distance(m, only, amount.max(0.0));
                Ok(MeshSelection::default())
            })?;
            return Ok(match merged {
                0 => "No points are that close.".into(),
                1 => "Merges 1 point.".into(),
                n => format!("Merges {n} points."),
            });
        }
    }
    let m = doc.active_model().ok_or("Pick a model first.")?;
    let faces = m.mesh.faces.len() as i64 - faces_before as i64;
    let verts = m.mesh.positions.len() as i64 - verts_before as i64;
    if faces == 0 && verts == 0 {
        return Err(match p.kind {
            OpKind::Inset if !each => {
                "These faces have no outside edge to inset from. Tick Each face on its own.".into()
            }
            _ => "This makes no change with what is picked.".into(),
        });
    }
    Ok(format!(
        "Adds {} faces and {} points.",
        faces.max(0),
        verts.max(0)
    ))
}

impl EditorApp {
    /// Do one recorded step on the models. Nothing is recorded if it fails
    /// or changes nothing.
    pub fn model_step(&mut self, label: &str, f: impl FnOnce(&mut ModelDoc) -> Result<(), String>) {
        if self.models.pending.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        let before = self.models.doc.clone();
        match f(&mut self.models.doc) {
            Ok(()) if self.models.doc != before => {
                self.history.push(label, Snapshot::models(before));
                self.models.committed = self.models.doc.clone();
                self.models.touch();
                self.message = format!("{label}. Ctrl+Z undoes it.");
            }
            Ok(()) => self.message = "Nothing changed.".into(),
            Err(why) => {
                self.models.doc = before;
                self.message = why;
            }
        }
    }

    /// Record Inspector edits (names, settings, modifier sliders, number
    /// boxes) once the mouse is let go and no box is being typed in, so one
    /// slider drag or one typed value is one undo step.
    pub fn commit_model_edits(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input() {
            return;
        }
        self.flush_model_edits();
    }

    /// Record Inspector edits on the models not yet in History, right now.
    pub fn flush_model_edits(&mut self) {
        let s = &mut self.models;
        if s.pending.is_some() || s.drag.is_some() {
            return;
        }
        if s.doc != s.committed {
            let before = std::mem::replace(&mut s.committed, s.doc.clone());
            self.history
                .push("Changed model settings", Snapshot::models(before));
            self.message = "Changed model settings. Ctrl+Z undoes it.".into();
        }
    }

    /// Start a tool that shows a preview first.
    pub fn start_model_op(&mut self, kind: OpKind) {
        if self.models.pending.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        let doc = &self.models.doc;
        let Some(model) = doc.active_model() else {
            self.message = "Pick a model first.".into();
            return;
        };
        if !doc.editing {
            self.message = format!(
                "{} works on parts of a model. Press Edit shape (Tab) first.",
                kind.label()
            );
            return;
        }
        let size = model
            .mesh
            .bounds()
            .map_or(1.0, |(lo, hi)| (hi - lo).length());
        let mut p = Pending {
            kind,
            before: doc.clone(),
            amount: start_amount(kind, size),
            count: start_count(kind),
            each: false,
            outcome: Ok(String::new()),
        };
        let mut next = p.before.clone();
        p.outcome = run_pending(&p, &mut next);
        match &p.outcome {
            Ok(_) => {
                self.models.doc = next;
                self.message = format!(
                    "Preview: {}. Change the settings in the Inspector, then Apply (Enter) or Cancel (Esc).",
                    kind.label()
                );
                self.models.pending = Some(p);
                self.models.touch();
            }
            Err(why) => self.message = why.clone(),
        }
    }

    /// Run the previewed tool again after a setting changed.
    pub fn rerun_model_op(&mut self) {
        let Some(p) = &mut self.models.pending else {
            return;
        };
        let mut next = p.before.clone();
        p.outcome = run_pending(p, &mut next);
        self.models.doc = match p.outcome {
            Ok(_) => next,
            Err(_) => p.before.clone(),
        };
        self.models.touch();
    }

    pub fn apply_model_op(&mut self) {
        let Some(p) = self.models.pending.take() else {
            return;
        };
        if p.outcome.is_err() || self.models.doc == p.before {
            self.models.doc = p.before;
            self.message = "Nothing changed.".into();
        } else {
            let label = p.kind.history_label();
            self.history.push(label, Snapshot::models(p.before));
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
        self.models.committed = self.models.doc.clone();
        self.models.touch();
    }

    pub fn cancel_model_op(&mut self) {
        if let Some(p) = self.models.pending.take() {
            self.models.doc = p.before;
            self.models.touch();
            self.message = "Cancelled. Nothing changed.".into();
        }
    }

    /// Where a new model goes: the ground in the middle of the view, or the
    /// middle of the terrain.
    pub(crate) fn new_model_spot(&self) -> Vec3 {
        let ray = self
            .camera
            .screen_ray(Vec2::splat(0.5), self.models.view_aspect);
        if let Some(hit) = self.terrain.raycast(&ray, self.camera.far.min(300.0)) {
            return hit;
        }
        let size = self.terrain.size();
        let (x, z) = (size.x * 0.5, size.y * 0.5);
        Vec3::new(x, self.terrain.sample(x, z), z)
    }

    pub fn add_shape(&mut self, name: &str, shape: Primitive) {
        let spot = self.new_model_spot();
        let mesh = shape.build();
        // Stand the shape on the ground.
        let lift = mesh.bounds().map_or(0.0, |(lo, _)| -lo.y);
        let label = format!("Added a {}", name.to_lowercase());
        self.model_step(&label, |doc| {
            let mut model = Model::new(&clipboard::unique_name(name, &doc.list.names()), mesh);
            model.transform.translation = spot + Vec3::Y * lift;
            let id = doc.list.add(model);
            doc.active = Some(id);
            doc.active_thing = Some(Thing::Model(id));
            doc.picked = [id].into_iter().collect();
            doc.editing = false;
            doc.sel = MeshSelection::default();
            Ok(())
        });
    }

    /// Bring in a model file in Model mode. A file with a skeleton becomes
    /// the character (unless `shape_only`); anything else becomes a model
    /// you can edit. Either way it is picked, as one undo step.
    pub fn bring_in_model(&mut self, path: &Path, shape_only: bool) {
        if self.models.pending.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        let imported = match tf_anim::import::load(path) {
            Ok(i) => i,
            Err(e) => {
                let text = format!("Could not open {}: {e}.", path.display());
                self.notices.push(text.clone());
                self.message = text;
                return;
            }
        };
        let ch = imported.character;
        let notes = imported.notes;
        if ch.is_rigged() && !shape_only {
            self.bring_in_character(ch, notes);
        } else {
            let mesh = tf_model::import::from_triangles(
                &ch.mesh.positions,
                &ch.mesh.colors,
                &ch.mesh.indices,
            );
            let lift = mesh.bounds().map_or(0.0, |(lo, _)| -lo.y);
            let name = clipboard::unique_name(&ch.name, &self.models.doc.list.names());
            let mut model = Model::new(&name, mesh);
            model.transform.translation = self.new_model_spot() + Vec3::Y * lift;
            self.add_picked_model(&format!("Brought in {name}"), model);
            self.message = with_notes(format!("Brought in {name}. Ctrl+Z undoes it."), &notes);
        }
    }

    /// A model file with a skeleton becomes the scene's character, picked,
    /// staying in Model mode with the camera where it is.
    fn bring_in_character(&mut self, ch: tf_anim::Character, notes: Vec<String>) {
        let name = ch.name.clone();
        let had_one = self.chars.doc.character.is_some();
        let (lo, hi) = ch.mesh.bounds();
        let place = self.chars.doc.place.unwrap_or_else(|| {
            let spot = self.new_model_spot();
            crate::characters::CharacterPlace {
                position: spot - Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5),
                turn: 0.0,
                size: 1.0,
            }
        });
        let view = self.chars.view();
        if let Some(body) = ch.body {
            self.chars.body_choice = body;
        }
        let mut doc = Self::new_character_doc(ch);
        doc.place = Some(place);
        let before = Snapshot {
            characters: Some(Box::new(self.chars.doc.clone())),
            character_view: Some(view),
            models: Some(Box::new(self.models.doc.clone())),
            selection: Some(self.selection.clone()),
            ..Default::default()
        };
        self.reset_character_view(notes.clone());
        self.chars.doc = doc;
        let d = &mut self.models.doc;
        crate::things::clear_picks(d, &mut self.selection.items);
        d.editing = false;
        d.sel = MeshSelection::default();
        d.picked_character = true;
        d.active_thing = Some(Thing::Character);
        let label = format!("Brought in {name}");
        self.history.push(label, before);
        self.chars.touched();
        self.chars.selected_bone = None;
        self.models.committed = self.models.doc.clone();
        self.models.touch();
        let said = if had_one {
            format!("{name} is now the character. Ctrl+Z brings back the old one.")
        } else {
            format!("Brought in {name} as the character. Ctrl+Z undoes it.")
        };
        self.message = with_notes(said, &notes);
        let missing = self.pose_key_names_missing();
        if missing > 0 {
            self.message.push_str(&format!(
                " {} in Pose keys {} not on this character, so those keys are ignored.",
                plural(missing, "bone name"),
                if missing == 1 { "is" } else { "are" }
            ));
        }
    }

    /// How many different bone names in the character's Pose keys its
    /// skeleton does not have.
    fn pose_key_names_missing(&self) -> usize {
        let Some(skel) = self.chars.doc.skeleton() else {
            return 0;
        };
        let Some(tf_timeline::TrackKind::Pose { keys, .. }) = self
            .tl
            .seq
            .pose_track_for(&crate::timeline::CHARACTER)
            .map(|t| &t.kind)
        else {
            return 0;
        };
        let names: std::collections::BTreeSet<&String> = keys
            .keys
            .iter()
            .flat_map(|k| k.value.bones.keys())
            .filter(|n| skel.find(n).is_none())
            .collect();
        names.len()
    }

    /// Add `model`, picked and active on its own, as one undo step that
    /// also holds what was picked before.
    fn add_picked_model(&mut self, label: &str, model: Model) {
        let before = Snapshot {
            models: Some(Box::new(self.models.doc.clone())),
            selection: Some(self.selection.clone()),
            ..Default::default()
        };
        let d = &mut self.models.doc;
        crate::things::clear_picks(d, &mut self.selection.items);
        let id = d.list.add(model);
        d.picked.insert(id);
        d.active = Some(id);
        d.active_thing = Some(Thing::Model(id));
        d.editing = false;
        d.sel = MeshSelection::default();
        self.history.push(label, before);
        self.models.committed = self.models.doc.clone();
        self.models.touch();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    pub fn bring_in_model_dialog(&mut self, shape_only: bool) {
        let picked = crate::file_dialog::FileDialog::new()
            .set_title("Bring in a model")
            .add_filter("3D models", tf_anim::import::EXTENSIONS)
            .pick_file();
        if let Some(path) = picked {
            self.bring_in_model(&path, shape_only);
        }
    }

    /// A placed object becomes a Model-mode model you can edit, at the
    /// object's place (slope lean included), picked (P9).
    pub fn make_editable_copy(&mut self, id: u64) {
        if self.models.pending.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        let Some(inst) = self.scatter.placements.get(id).copied() else {
            return;
        };
        let Some(asset) = self.scatter.library.get(tf_assets::AssetId(inst.object)) else {
            self.message = "This object's Library model is missing, so it can't be copied.".into();
            return;
        };
        let positions: Vec<Vec3> = asset
            .mesh
            .vertices
            .iter()
            .map(|v| Vec3::from(v.position))
            .collect();
        let colours: Vec<[f32; 3]> = asset.mesh.vertices.iter().map(|v| v.color).collect();
        let mesh = tf_model::import::from_triangles(&positions, &colours, &asset.mesh.indices);
        let name = clipboard::unique_name(&asset.name, &self.models.doc.list.names());
        let (position, rotation, scale) = inst.placement(&self.terrain);
        let mut model = Model::new(&name, mesh);
        model.transform.translation = position;
        model.transform.rotation = rotation;
        model.transform.scale = Vec3::splat(scale);
        let what = self.thing_name(Thing::Object(id));
        self.add_picked_model(&format!("Made an editable copy of {what}"), model);
    }

    pub fn toggle_edit_shape(&mut self) {
        if self.models.doc.active.is_none() {
            self.message = if self.picked_things().is_empty() {
                "Pick a model first, then Edit shape.".into()
            } else {
                "Edit shape works on models. Use Make an editable copy first.".into()
            };
            return;
        }
        let editing = !self.models.doc.editing;
        self.models.knife.clear();
        let label = if editing {
            "Started editing the shape"
        } else {
            "Back to whole models"
        };
        self.model_step(label, |doc| {
            doc.editing = editing;
            if editing && let Some(id) = doc.active {
                doc.picked.insert(id);
            }
            Ok(())
        });
    }

    pub fn set_element_mode(&mut self, mode: ElementMode) {
        self.model_step(&format!("Picking {}", mode.label().to_lowercase()), |doc| {
            doc.element = mode;
            if let Some(m) = doc.active.and_then(|id| doc.list.get(id)) {
                doc.sel = doc.sel.flushed(&m.mesh, mode);
            }
            Ok(())
        });
    }

    /// Change what is picked in Edit shape, as one History line.
    pub fn model_select(
        &mut self,
        f: impl FnOnce(&Mesh, &MeshSelection, ElementMode) -> MeshSelection,
    ) {
        let Some(model) = self.models.doc.active_model() else {
            self.message = "Pick a model first.".into();
            return;
        };
        let next = f(&model.mesh, &self.models.doc.sel, self.models.doc.element);
        let words = describe_sel(&next, self.models.doc.element);
        self.model_step(&format!("Picked {words}"), |doc| {
            doc.sel = next;
            Ok(())
        });
    }

    /// Run an edit tool with no settings straight away.
    pub fn model_edit(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Mesh, &MeshSelection) -> ops::EditResult,
    ) {
        if !self.models.doc.editing {
            self.message = "This works on parts of a model. Press Edit shape (Tab) first.".into();
            return;
        }
        self.model_step(label, |doc| doc.edit(|m, s| f(m, s).map_err(|e| e.0)));
    }

    pub fn delete_models(&mut self) {
        let ids = self.models.doc.picked_ids();
        if ids.is_empty() {
            self.message = "Pick models to delete first.".into();
            return;
        }
        let label = if ids.len() == 1 {
            "Deleted a model".to_string()
        } else {
            format!("Deleted {} models", ids.len())
        };
        self.model_step(&label, |doc| {
            for id in &ids {
                doc.list.remove(*id);
            }
            doc.picked.clear();
            doc.active = None;
            doc.editing = false;
            doc.sel = MeshSelection::default();
            Ok(())
        });
    }

    pub fn duplicate_models(&mut self) {
        let doc = &self.models.doc;
        let copied: Vec<(Model, ModelExtras)> = doc
            .picked_ids()
            .iter()
            .filter_map(|&id| Some((doc.list.get(id)?.clone(), self.model_extras(id))))
            .collect();
        if copied.is_empty() {
            self.message = "Pick models to duplicate first.".into();
            return;
        }
        self.add_models("Duplicated", copied);
        if self.models.pending.is_none() {
            self.tool = crate::app::Tool::Move;
        }
    }

    /// Add copies of models, each with what the scene kept for it outside
    /// the model (physics, game rules, painting), as one undo step.
    fn add_models(&mut self, verb: &str, copied: Vec<(Model, ModelExtras)>) {
        if self.models.pending.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        let n = copied.len();
        let label = if n == 1 {
            format!("{verb} a model")
        } else {
            format!("{verb} {n} models")
        };
        let (models, extras): (Vec<Model>, Vec<ModelExtras>) = copied.into_iter().unzip();
        let mut before = Snapshot::models(self.models.doc.clone());
        self.snapshot_for_extras(&extras, &mut before);
        let doc = &mut self.models.doc;
        let new = clipboard::paste_models(&models, Vec3::ZERO, &doc.list.names());
        doc.picked.clear();
        let mut ids = Vec::with_capacity(n);
        for m in new {
            let id = doc.list.add(m);
            doc.picked.insert(id);
            doc.active = Some(id);
            doc.active_thing = Some(Thing::Model(id));
            ids.push(id);
        }
        doc.editing = false;
        doc.sel = MeshSelection::default();
        for (id, e) in ids.into_iter().zip(extras) {
            self.put_model_extras(id, e);
        }
        self.history.push(&label, before);
        self.models.committed = self.models.doc.clone();
        self.models.touch();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// Ctrl+C in Model mode: picked parts in Edit shape, otherwise whole models.
    pub fn model_copy(&mut self, ctx: &egui::Context) {
        let doc = &self.models.doc;
        let mut extras = Vec::new();
        let clip = if doc.editing {
            doc.active_model()
                .and_then(|m| clipboard::copy_geometry(&m.mesh, &doc.sel, m.transform.matrix()))
        } else {
            let models: Vec<&Model> = doc
                .picked_ids()
                .iter()
                .filter_map(|&id| doc.list.get(id))
                .collect();
            // Taken now, so a paste is the model as it was when copied.
            extras = models.iter().map(|m| self.model_extras(m.id)).collect();
            clipboard::copy_models(&models)
        };
        let Some(clip) = clip else {
            self.message = "Nothing is picked, so nothing was copied.".into();
            return;
        };
        let what = clip.describe();
        self.model_step(&format!("Copied {what}"), |doc| {
            doc.clip = Some(clip);
            doc.clip_extras = extras;
            Ok(())
        });
        // Something must be on the system clipboard, or Ctrl+V never arrives.
        ctx.copy_text(format!("TerraForge: {what}"));
    }

    /// Ctrl+V in Model mode. Parts land where they were copied from in the
    /// world, even in another model; models land on top of the originals.
    pub fn model_paste(&mut self) {
        let Some(clip) = self.models.doc.clip.clone() else {
            self.message =
                "Nothing has been copied in Model mode yet. Pick something and press Ctrl+C."
                    .into();
            return;
        };
        match clip {
            ModelClip::Geometry(part) => {
                if !self.models.doc.editing {
                    self.message = "Copied parts go into a model. Pick a model and press Edit shape (Tab), then paste.".into();
                    return;
                }
                let what = ModelClip::Geometry(part.clone()).describe();
                self.model_step(&format!("Pasted {what}"), |doc| {
                    let id = doc.active.ok_or("Pick a model first.")?;
                    let m = doc.list.get_mut(id).ok_or("Pick a model first.")?;
                    let world = m.transform.matrix();
                    let sel = clipboard::paste_geometry(&mut m.mesh, &part, world);
                    doc.sel = sel.flushed(&m.mesh, doc.element);
                    Ok(())
                });
                self.tool = crate::app::Tool::Move;
            }
            ModelClip::Models(models) => {
                let mut extras = self.models.doc.clip_extras.clone();
                extras.resize(models.len(), ModelExtras::default());
                self.add_models("Pasted", models.into_iter().zip(extras).collect());
                self.tool = crate::app::Tool::Move;
            }
            ModelClip::Settings(_) => self.paste_settings(),
        }
    }

    pub fn copy_settings(&mut self) {
        let Some(m) = self.models.doc.active_model() else {
            self.message = "Pick the model to copy settings from first.".into();
            return;
        };
        let copied = clipboard::CopiedSettings::take(m, self.models.pick);
        let what = copied.describe();
        self.model_step(&format!("Copied {what}"), |doc| {
            doc.clip = Some(ModelClip::Settings(copied));
            doc.clip_extras.clear();
            Ok(())
        });
    }

    pub fn paste_settings(&mut self) {
        let Some(ModelClip::Settings(copied)) = self.models.doc.clip.clone() else {
            self.message = "Copy settings from a model first.".into();
            return;
        };
        let ids = self.models.doc.picked_ids();
        if ids.is_empty() {
            self.message = "Pick the models to paste the settings onto.".into();
            return;
        }
        let n = ids.len();
        self.model_step(
            &format!("Pasted settings onto {}", plural(n, "model")),
            |doc| {
                for id in ids {
                    if let Some(m) = doc.list.get_mut(id) {
                        copied.apply_to(m);
                    }
                }
                Ok(())
            },
        );
    }

    /// Join the other picked models into the active one (Blender's Ctrl+J).
    pub fn join_models(&mut self) {
        let ids = self.models.doc.picked_ids();
        if ids.len() < 2 {
            self.message =
                "Pick two or more models. The others join the last one you picked.".into();
            return;
        }
        let label = format!("Joined {} models", ids.len());
        self.model_step(&label, |doc| {
            let target = doc.active.ok_or("Pick a model first.")?;
            let to_local = doc
                .list
                .get(target)
                .ok_or("Pick a model first.")?
                .transform
                .matrix()
                .inverse();
            for id in ids.iter().copied().filter(|&i| i != target) {
                let Some(other) = doc.list.remove(id) else {
                    continue;
                };
                let mut part = other.mesh.clone();
                part.transform(to_local * other.transform.matrix());
                if let Some(t) = doc.list.get_mut(target) {
                    t.mesh.append(&part);
                }
            }
            doc.picked = [target].into_iter().collect();
            Ok(())
        });
    }

    /// Bake every switched-on modifier into the shape.
    pub fn apply_all_modifiers(&mut self) {
        self.model_step("Applied the modifiers", |doc| {
            let id = doc.active.ok_or("Pick a model first.")?;
            let mesh = doc.list.evaluated(id).ok_or("Pick a model first.")?;
            let m = doc.list.get_mut(id).ok_or("Pick a model first.")?;
            if m.modifiers.iter().all(|s| !s.enabled) {
                return Err("This model has no switched-on modifiers to apply.".into());
            }
            m.mesh = mesh;
            m.modifiers.retain(|s| !s.enabled);
            doc.sel = MeshSelection::default();
            Ok(())
        });
    }

    /// Write the picked models (or all) to the exports folder.
    pub fn export_models(&mut self, format: ExportFormat) {
        let ids: Vec<u64> = {
            let picked = self.models.doc.picked_ids();
            if picked.is_empty() {
                self.models.doc.list.models.iter().map(|m| m.id).collect()
            } else {
                picked
            }
        };
        if ids.is_empty() {
            self.message = "There are no models to export yet. Add a shape first.".into();
            return;
        }
        let list = &self.models.doc.list;
        let finished: Vec<(u64, String, Mesh, tf_model::Transform)> = ids
            .iter()
            .filter_map(|&id| {
                Some((
                    id,
                    list.get(id)?.name.clone(),
                    list.evaluated(id)?,
                    list.get(id)?.transform,
                ))
            })
            .collect();
        // Painted models carry their texture sets inside the .glb.
        let painted: Vec<Option<tf_model::export::GlbTextures>> = if format == ExportFormat::Glb {
            finished
                .iter()
                .map(|(id, ..)| self.painted_glb(*id))
                .collect()
        } else {
            Vec::new()
        };
        let painted_refs: Vec<Option<&tf_model::export::GlbTextures>> =
            painted.iter().map(Option::as_ref).collect();
        let painted_note = if format == ExportFormat::Fbx
            && finished
                .iter()
                .any(|(id, ..)| self.texpaint.is_painted(*id))
        {
            " Painted maps are not inside .fbx files: save the texture set for Unity from the Paint texture tool, or export .glb."
        } else {
            ""
        };
        let mut objects: Vec<tf_model::export::ExportObject> = finished
            .iter()
            .map(|(_, name, mesh, t)| tf_model::export::ExportObject {
                name,
                mesh,
                transform: *t,
            })
            .collect();
        let moved = if self.models.export_to_origin {
            let shift = tf_model::export::move_to_origin(&mut objects);
            if shift.length() > 1e-4 {
                " Centred at 0 0 0 in the file."
            } else {
                ""
            }
        } else {
            ""
        };
        // Groups in the In the scene list become parent nodes in the file.
        let placed: Vec<(crate::scene_groups::Member, Vec3)> = finished
            .iter()
            .zip(&objects)
            .map(|((id, ..), o)| {
                (
                    crate::scene_groups::Member::Model(*id),
                    o.transform.translation,
                )
            })
            .collect();
        let (parents, object_parent) = self.models.doc.groups.export_tree(&placed);
        let hierarchy = tf_model::export::Hierarchy {
            parents: parents
                .iter()
                .map(|(name, position, parent)| tf_model::export::ExportParent {
                    name,
                    position: *position,
                    parent: *parent,
                })
                .collect(),
            object_parent,
        };
        // One whole group exported: the file takes the group's name.
        let one_group = (hierarchy.parents.len() == 1
            && hierarchy.object_parent.iter().all(|p| p.is_some()))
        .then(|| file_name(hierarchy.parents[0].name));
        let base = if objects.len() == 1 {
            file_name(objects[0].name)
        } else {
            one_group.unwrap_or_else(|| "models".to_string())
        };
        let dir = std::env::current_dir().unwrap_or_default().join("exports");
        let result = std::fs::create_dir_all(&dir).and_then(|_| match format {
            ExportFormat::Obj => {
                let (text, mtl) = tf_model::export::to_obj(&objects, &format!("{base}.mtl"));
                std::fs::write(dir.join(format!("{base}.mtl")), mtl)?;
                std::fs::write(dir.join(format!("{base}.obj")), text)?;
                Ok(format!(
                    "Saved {}. OBJ keeps shapes, UVs and colours; use .glb or .fbx for Unity.",
                    dir.join(format!("{base}.obj")).display()
                ))
            }
            ExportFormat::Fbx => {
                let path = dir.join(format!("{base}.fbx"));
                std::fs::write(&path, tf_model::fbx::to_fbx_grouped(&objects, &hierarchy))?;
                Ok(format!(
                    "Saved {}. Unity opens .fbx with no extra package.{painted_note}",
                    path.display()
                ))
            }
            ExportFormat::Glb => {
                let (bytes, summary) =
                    tf_model::export::to_glb_grouped(&objects, &painted_refs, &hierarchy);
                let path = dir.join(format!("{base}.glb"));
                std::fs::write(&path, bytes)?;
                Ok(summary.message(&path.display().to_string()))
            }
        });
        self.message = match result {
            Ok(m) => format!("{m}{moved}"),
            Err(e) => {
                let text = format!("Could not save the models: {e}");
                self.notices.push(text.clone());
                text
            }
        };
    }

    /// F in Model mode: show the picked models, or all.
    pub fn frame_models(&mut self) {
        let ids = self.models.doc.picked_ids();
        let editing = self.models.doc.editing;
        let sel_world: Option<(Vec3, Vec3)> = editing
            .then(|| {
                let m = self.models.doc.active_model()?;
                let world = m.transform.matrix();
                bounds_of(
                    self.models
                        .doc
                        .sel
                        .verts
                        .iter()
                        .map(|&v| world.transform_point3(m.mesh.positions[v as usize])),
                )
            })
            .flatten();
        let boxes = sel_world.or_else(|| {
            let meshes = self.models.world_meshes();
            bounds_of(
                meshes
                    .iter()
                    .filter(|(id, _)| ids.is_empty() || ids.contains(id))
                    .flat_map(|(_, m)| m.positions.iter().copied()),
            )
        });
        match boxes {
            Some((lo, hi)) => {
                let pad = (hi - lo).max(Vec3::splat(0.5)) * 0.15;
                self.camera.frame(lo - pad, hi + pad);
                self.message = "Moved the camera to show the models.".into();
            }
            None => self.frame_terrain(),
        }
    }

    /// World centre of what Move, Turn and Resize act on.
    pub fn model_pivot(&mut self) -> Option<Vec3> {
        let doc = &self.models.doc;
        if self.editing_shape() {
            let m = doc.active_model()?;
            let world = m.transform.matrix();
            let (lo, hi) = bounds_of(
                doc.sel
                    .verts
                    .iter()
                    .map(|&v| world.transform_point3(m.mesh.positions[v as usize])),
            )?;
            Some((lo + hi) * 0.5)
        } else {
            // Models, placed objects, the character or a bone.
            self.things_pivot()
        }
    }

    /// Put `op` (a world-space change around nothing in particular) onto
    /// what is picked, starting from `before`.
    pub fn transform_picked(&mut self, before: &ModelDoc, op: Mat4, turn: Quat, size: Vec3) {
        let mut doc = before.clone();
        if doc.editing {
            if let Some(id) = doc.active
                && let Some(m) = doc.list.get_mut(id)
            {
                let world = m.transform.matrix();
                let local = world.inverse() * op * world;
                ops::transform_verts(&mut m.mesh, &doc.sel.verts, local);
            }
        } else {
            for id in doc.picked_ids() {
                if let Some(m) = doc.list.get_mut(id) {
                    m.transform.translation = op.transform_point3(m.transform.translation);
                    m.transform.rotation = (turn * m.transform.rotation).normalize();
                    m.transform.scale *= size;
                }
            }
        }
        self.models.doc = doc;
        self.models.touch();
    }
}

/// A status line with the importer's notes after it.
fn with_notes(said: String, notes: &[String]) -> String {
    if notes.is_empty() {
        said
    } else {
        format!("{said} {}", notes.join(" "))
    }
}

pub fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// "3 faces", "nothing" and so on, for the History and status bar.
pub fn describe_sel(sel: &MeshSelection, mode: ElementMode) -> String {
    let n = match mode {
        ElementMode::Vertex => sel.verts.len(),
        ElementMode::Edge => sel.edges.len(),
        ElementMode::Face => sel.faces.len(),
    };
    let word = match mode {
        ElementMode::Vertex => "point",
        ElementMode::Edge => "edge",
        ElementMode::Face => "face",
    };
    if n == 0 {
        "nothing".into()
    } else {
        plural(n, word)
    }
}

pub fn bounds_of(points: impl Iterator<Item = Vec3>) -> Option<(Vec3, Vec3)> {
    let mut any = false;
    let (lo, hi) = points.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
        any = true;
        (lo.min(p), hi.max(p))
    });
    any.then_some((lo, hi))
}

fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_with_cube() -> ModelDoc {
        let mut doc = ModelDoc::default();
        let id = doc
            .list
            .add(Model::new("Cube", tf_model::primitives::cube(1.0)));
        doc.active = Some(id);
        doc.picked.insert(id);
        doc.editing = true;
        doc.element = ElementMode::Face;
        doc
    }

    #[test]
    fn preview_reruns_from_before() {
        let mut doc = doc_with_cube();
        let top = (0..6u32)
            .find(|&f| doc.active_model().unwrap().mesh.face_normal(f).y > 0.9)
            .unwrap();
        doc.sel = MeshSelection::from_faces(&doc.active_model().unwrap().mesh, [top]);
        let mut p = Pending {
            kind: OpKind::Extrude,
            before: doc.clone(),
            amount: 0.5,
            count: 0,
            each: false,
            outcome: Ok(String::new()),
        };
        let mut a = p.before.clone();
        assert!(run_pending(&p, &mut a).is_ok());
        p.amount = 1.0;
        let mut b = p.before.clone();
        run_pending(&p, &mut b).unwrap();
        // Running again starts from the same shape, so the face count matches.
        let fa = a.active_model().unwrap().mesh.faces.len();
        let fb = b.active_model().unwrap().mesh.faces.len();
        assert_eq!(fa, fb);
        assert_eq!(fa, 10);
        let (_, hi) = b.active_model().unwrap().mesh.bounds().unwrap();
        assert!((hi.y - 1.5).abs() < 1e-4);
    }

    #[test]
    fn tool_without_picked_parts_says_why() {
        let doc = doc_with_cube();
        let p = Pending {
            kind: OpKind::Bevel,
            before: doc.clone(),
            amount: 0.1,
            count: 1,
            each: false,
            outcome: Ok(String::new()),
        };
        let mut d = doc.clone();
        let err = run_pending(&p, &mut d).unwrap_err();
        assert!(err.contains("Pick edges"));
    }

    /// An editor in Model mode, in a folder of its own, as project/tests.rs makes one.
    fn editor(name: &str) -> (EditorApp, std::path::PathBuf) {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_bring_in_{}_{}_{}",
            name,
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = EditorApp::start(
            dir.clone(),
            crate::settings::Settings::default(),
            crate::left_off::LeftOff::default(),
            crate::layout::LayoutState::default(),
            None,
        );
        a.set_mode(crate::layout::Mode::Model);
        (a, dir)
    }

    /// The practice person, rigged, as a .glb file in `dir`.
    fn rigged_glb(dir: &Path) -> std::path::PathBuf {
        let mut ch = tf_anim::samples::Sample::Person.build();
        let markers = tf_anim::rig::fit_markers(
            &ch.mesh,
            tf_anim::BodyType::TwoLegs,
            tf_anim::rig::FitOptions::default(),
        );
        ch.rig(&markers, tf_anim::weights::WeightOptions::default());
        let path = dir.join("hero.glb");
        std::fs::write(&path, tf_anim::export::to_glb(&ch, None)).unwrap();
        path
    }

    /// An old character, not rigged, standing at a saved place.
    fn old_character(a: &mut EditorApp) -> crate::characters::CharacterPlace {
        let place = crate::characters::CharacterPlace {
            position: Vec3::new(20.0, 3.0, 25.0),
            turn: 45.0,
            size: 1.2,
        };
        a.restore_characters(crate::characters::CharacterDoc {
            character: Some(std::sync::Arc::new(
                tf_anim::samples::Sample::Lantern.build(),
            )),
            place: Some(place),
            ..Default::default()
        });
        place
    }

    #[test]
    fn bring_in_an_obj_makes_a_model() {
        let (mut a, dir) = editor("obj");
        let path = dir.join("crate.obj");
        let mut obj = String::new();
        for i in 0..8 {
            let c = |bit: i32| if i & bit == 0 { -0.5 } else { 0.5 };
            obj += &format!("v {} {} {}\n", c(1), c(2), c(4));
        }
        for f in [
            "1 3 4 2", "5 6 8 7", "1 2 6 5", "3 7 8 4", "1 5 7 3", "2 4 8 6",
        ] {
            obj += &format!("f {f}\n");
        }
        std::fs::write(&path, obj).unwrap();
        a.bring_in_model(&path, false);
        assert_eq!(a.models.doc.list.models.len(), 1, "{}", a.message);
        let id = a.models.doc.active.unwrap();
        assert_eq!(a.picked_things(), vec![Thing::Model(id)]);
        let at = a.models.doc.list.get(id).unwrap().transform.translation;
        let (lo, _) = a.models.world_mesh(id).unwrap().bounds().unwrap();
        let ground = a.terrain.sample(at.x, at.z);
        assert!(
            (lo.y - ground).abs() < 0.05,
            "stands on the ground: {lo} vs {ground}"
        );
        a.undo();
        assert!(a.models.doc.list.models.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bring_in_a_rigged_glb_replaces_the_character() {
        let (mut a, dir) = editor("rigged");
        let path = rigged_glb(&dir);
        let place = old_character(&mut a);
        let old = a.chars.doc.clone();
        a.bring_in_model(&path, false);
        assert!(a.chars.doc.is_rigged(), "{}", a.message);
        assert_eq!(a.chars.doc.place, Some(place));
        assert_eq!(a.picked_things(), vec![Thing::Character]);
        assert_eq!(a.mode, crate::layout::Mode::Model);
        assert!(a.message.contains("is now the character"), "{}", a.message);
        a.undo();
        assert_eq!(a.chars.doc, old, "one Ctrl+Z brings back the old character");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn undo_bring_in_restores_the_character_view() {
        let (mut a, dir) = editor("view_back");
        old_character(&mut a);
        a.chars.body_choice = tf_anim::BodyType::Chain;
        a.chars.time = 1.5;
        a.chars.notes = vec!["Old note.".into()];
        let view = a.chars.view();
        let mut ch = tf_anim::samples::Sample::Person.build();
        let markers = tf_anim::rig::fit_markers(
            &ch.mesh,
            tf_anim::BodyType::TwoLegs,
            tf_anim::rig::FitOptions::default(),
        );
        ch.rig(&markers, tf_anim::weights::WeightOptions::default());
        ch.body = Some(tf_anim::BodyType::TwoLegs);
        a.bring_in_character(ch, vec!["New note.".into()]);
        assert_eq!(a.chars.body_choice, tf_anim::BodyType::TwoLegs);
        assert_eq!(a.chars.time, 0.0);
        assert_ne!(a.chars.view(), view);
        let after = a.chars.view();
        a.undo();
        assert_eq!(a.chars.view(), view);
        a.redo();
        assert_eq!(a.chars.view(), after);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn model_edits_wait_while_typing() {
        let (mut a, dir) = editor("typing_models");
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 1.0 });
        let id = a.models.doc.active.unwrap();
        let steps = a.history.recent().count();
        let ctx = egui::Context::default();
        let frame = |a: &mut EditorApp, focus: bool| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let mut text = String::new();
                let r = ui.text_edit_singleline(&mut text);
                if focus {
                    r.request_focus();
                } else {
                    r.surrender_focus();
                }
                a.models
                    .doc
                    .list
                    .get_mut(id)
                    .unwrap()
                    .transform
                    .translation
                    .x += 1.0;
                a.commit_model_edits(ui.ctx());
            });
            out.textures_delta.clear();
        };
        frame(&mut a, true);
        frame(&mut a, true);
        frame(&mut a, true);
        assert_eq!(a.history.recent().count(), steps, "still typing");
        frame(&mut a, false);
        assert_eq!(a.history.recent().count(), steps + 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shape_only_keeps_the_character() {
        let (mut a, dir) = editor("shape_only");
        let path = rigged_glb(&dir);
        old_character(&mut a);
        let old = a.chars.doc.clone();
        a.bring_in_model(&path, true);
        assert_eq!(a.models.doc.list.models.len(), 1, "{}", a.message);
        assert!(!a.models.doc.list.models[0].mesh.faces.is_empty());
        assert_eq!(a.chars.doc, old);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn editable_copy_keeps_the_shape() {
        let (mut a, dir) = editor("editable_copy");
        let pine = a.scatter.library.by_key("builtin:pine_tree").unwrap().id.0;
        let id = a.scatter.placements.extend([tf_scatter::Instance {
            id: 0,
            object: pine,
            x: 20.0,
            z: 22.0,
            sink: 0.1,
            yaw: 0.7,
            follow_slope: 0.0,
            scale: 1.3,
        }])[0];
        a.make_editable_copy(id);
        let model = a.models.doc.active_model().unwrap().clone();
        let asset = &a
            .scatter
            .library
            .get(tf_assets::AssetId(pine))
            .unwrap()
            .mesh;
        let at = |i: u32| Vec3::from(asset.vertices[i as usize].position);
        let whole = asset
            .indices
            .chunks_exact(3)
            .filter(|t| {
                let (p, q, r) = (at(t[0]), at(t[1]), at(t[2]));
                let far = |x: Vec3, y: Vec3| x.distance(y) >= tf_model::import::MERGE_DISTANCE;
                far(p, q) && far(q, r) && far(p, r)
            })
            .count();
        assert_eq!(model.mesh.triangle_count(), whole);
        let inst = *a.scatter.placements.get(id).unwrap();
        assert!(
            model
                .transform
                .translation
                .abs_diff_eq(inst.position(&a.terrain), 1e-5)
        );
        assert_eq!(a.picked_things(), vec![Thing::Model(model.id)]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn picked_ids_put_active_first() {
        let mut doc = ModelDoc::default();
        let a = doc.list.add(Model::new("A", Mesh::default()));
        let b = doc.list.add(Model::new("B", Mesh::default()));
        doc.picked = [a, b].into_iter().collect();
        doc.active = Some(b);
        assert_eq!(doc.picked_ids(), vec![b, a]);
    }
}
