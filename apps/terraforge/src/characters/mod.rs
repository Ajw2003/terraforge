//! Characters and Rigging mode: bring in a model, give it a skeleton, pose
//! it and play clips. The rigging itself lives in the `tf_anim` crate; this
//! module holds the editor state, the guide and the undoable actions.
//!
//! - `panels.rs`: the Guide, the Inspector and the tool options strip.
//! - `view.rs`: the character in the 3D view, markers, bones and dragging.
//! - `joints.rs`: custom joint layouts: the Add joints tool and the Picked joint box.
//! - `clip_edit.rs`: editing clips: keys, shapes, layers, loop, travel,
//!   foot lock, mirroring and copying clips from another character.
//! - `clip_sheet.rs`: the keys and curves of a clip in the bottom panel.

mod clip_edit;
mod clip_sheet;
mod joints;
#[cfg(test)]
mod marker_tests;
mod panels;
mod rig_controls;
mod view;
pub(crate) use view::{Reach, reach_of};

pub use clip_edit::AnimEdit;

use crate::app::{EditorApp, Tool};
use crate::history::Snapshot;
use crate::layout::Mode;
use std::path::Path;
use std::sync::Arc;
use tf_anim::rig::{FitOptions, MarkerId};
use tf_anim::samples::Sample;
use tf_anim::weights::WeightOptions;
use tf_anim::{BodyType, Character, Markers, Pose, Skeleton};
use tf_core::glam::{Mat4, Quat, Vec3};

/// The practice person with joint markers fitted and a skeleton made from
/// them, as the Rigging steps would make it.
pub(crate) fn ready_person(name: &str) -> (Character, Markers) {
    let mut ch = Sample::Person.build();
    let markers = tf_anim::rig::fit_markers(&ch.mesh, BodyType::TwoLegs, FitOptions::default());
    ch.rig(&markers, WeightOptions::default());
    ch.name = name.into();
    (ch, markers)
}

/// The steps of the rigging guide, in order.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum RigStep {
    #[default]
    Bring,
    Face,
    Body,
    Markers,
    Skin,
    Pose,
    Play,
}

impl RigStep {
    pub const ALL: [RigStep; 7] = [
        Self::Bring,
        Self::Face,
        Self::Body,
        Self::Markers,
        Self::Skin,
        Self::Pose,
        Self::Play,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Bring => "Bring in a model",
            Self::Face => "Stand it up and face it forward",
            Self::Body => "Pick the body type",
            Self::Markers => "Check the joint markers",
            Self::Skin => "Make the skeleton and skin",
            Self::Pose => "Try a pose",
            Self::Play => "Play and edit clips",
        }
    }

    pub fn how(self) -> &'static str {
        match self {
            Self::Bring => {
                "Open a model file (.glb, .gltf, .fbx or .obj), drop one onto the window, or pick a practice model in the Inspector. Ready-to-walk person comes with its skeleton made."
            }
            Self::Face => {
                "The model should stand upright with its face toward you. If it does not, use the turn buttons in the Inspector."
            }
            Self::Body => {
                "Pick the kind of body in the Inspector, then press Place joint markers to see where the joints would go."
            }
            Self::Markers => {
                "Each dot is a joint. Pick Move joint markers in the Tool shelf and drag any dot that is in the wrong place. For more heads, wings or tails, pick Add joints and click the model."
            }
            Self::Skin => {
                "Press Make skeleton and skin. It joins the bones to the model so the model bends with them."
            }
            Self::Pose => {
                "Try a ready-made pose, or pick Pose bones in the Tool shelf and drag a bone. Hands and feet reach where you drag them."
            }
            Self::Play => {
                "Pick a clip in the Inspector and press Play, or press Space. Its keys show at the bottom. Pick Pose bones and drag a bone to key it at the play head, or press F6. The Keys section lists your Blender keys."
            }
        }
    }

    /// Steps that a model with its own skeleton skips.
    pub fn comes_with_skeleton(self) -> bool {
        matches!(self, Self::Face | Self::Body | Self::Markers | Self::Skin)
    }
}

/// Where the character stands in the scene, outside Animate mode.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CharacterPlace {
    /// Where the model's own origin (its feet) goes, as in a Timeline place.
    pub position: Vec3,
    /// Degrees about +Y.
    pub turn: f32,
    /// 1 = as imported.
    pub size: f32,
}

/// The undoable part of Characters mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterDoc {
    /// Shared so that undo steps do not each copy the whole model.
    pub character: Option<Arc<Character>>,
    /// Joint markers, from "Place joint markers" until the skeleton is made.
    pub markers: Option<Markers>,
    /// The current pose. Some once the character has a skeleton.
    pub pose: Option<Pose>,
    pub step: RigStep,
    /// The skeleton came in the file, so steps 2 to 5 were skipped.
    pub skeleton_from_file: bool,
    /// Where it stands. None: on the middle of the terrain.
    pub place: Option<CharacterPlace>,
    /// IK or FK for each arm, leg and the back. All start in IK.
    pub chain_modes: tf_anim::controls::ChainModes,
}

impl CharacterDoc {
    pub fn character_mut(&mut self) -> Option<&mut Character> {
        self.character.as_mut().map(Arc::make_mut)
    }

    pub fn skeleton(&self) -> Option<&Skeleton> {
        self.character.as_ref()?.skeleton.as_ref()
    }

    pub fn is_rigged(&self) -> bool {
        self.character.as_ref().is_some_and(|c| c.is_rigged())
    }

    pub fn body(&self) -> Option<BodyType> {
        let ch = self.character.as_ref()?;
        ch.body
            .or_else(|| ch.skeleton.as_ref().map(tf_anim::library::guess_body))
    }

    /// Whether "Next step" may be pressed, and if not, why.
    pub fn can_leave(&self) -> Result<(), &'static str> {
        match self.step {
            RigStep::Bring if self.character.is_none() => {
                Err("Bring in a model or pick a practice model first.")
            }
            RigStep::Body if self.markers.is_none() && !self.is_rigged() => {
                Err("Press Place joint markers first.")
            }
            RigStep::Skin if !self.is_rigged() => Err("Press Make skeleton and skin first."),
            _ => Ok(()),
        }
    }

    pub fn next_step(&mut self) {
        let i = self.step.index();
        let mut next = RigStep::ALL[(i + 1).min(RigStep::ALL.len() - 1)];
        if self.skeleton_from_file && next.comes_with_skeleton() {
            next = RigStep::Pose;
        }
        self.step = next;
    }

    pub fn back_step(&mut self) {
        let i = self.step.index();
        let mut back = RigStep::ALL[i.saturating_sub(1)];
        if self.skeleton_from_file && back.comes_with_skeleton() {
            back = RigStep::Bring;
        }
        self.step = back;
    }
}

/// A change shown in the 3D view before it is made.
#[derive(Clone, Debug)]
pub enum Preview {
    /// Ghost dots where the joints would go.
    Markers(Markers),
    /// Ghost bones of the skeleton that would be made.
    Skeleton(Skeleton),
    /// The model shown in a pose that is not applied yet.
    Pose { name: String, pose: Pose },
    /// A changed or new clip, shown playing before it is kept. `index` is
    /// the clip it replaces; None adds it as a new clip.
    Clip {
        label: String,
        index: Option<usize>,
        clip: tf_anim::Clip,
    },
}

impl Preview {
    /// One line for the Inspector: what applying it does, with a count.
    pub fn describe(&self) -> String {
        match self {
            Self::Markers(m) => format!(
                "{} joint markers, shown as hollow dots on the model.",
                m.handles().len()
            ),
            Self::Skeleton(s) => format!(
                "A skeleton of {} bones, shown as thin lines, joined to every point of the model.",
                s.len()
            ),
            Self::Pose { name, .. } => format!("The pose \"{name}\", shown on the model."),
            Self::Clip {
                label, index: None, ..
            } => format!("{label}. It shows on the model as a new clip."),
            Self::Clip { label, .. } => {
                format!("{label}. It shows on the model in place of the clip.")
            }
        }
    }

    pub fn apply_label(&self) -> &'static str {
        match self {
            Self::Markers(_) => "Place these markers",
            Self::Skeleton(_) => "Make this skeleton",
            Self::Pose { .. } => "Use this pose",
            Self::Clip { index: None, .. } => "Add this clip",
            Self::Clip { .. } => "Keep this change",
        }
    }
}

/// A mouse drag or slider drag that becomes one History line when it ends.
pub struct Drag {
    pub before: CharacterDoc,
    pub label: String,
    pub what: DragWhat,
    pub moved: bool,
}

/// A Pose-tool drag that began on a gizmo handle: where it began and how
/// the character was placed then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseGizmoDrag {
    /// The handle the drag is on now; X, Y or Z during the drag swap it.
    pub start: crate::gizmo::DragStart,
    /// The handle the drag began on, to go back to.
    pub first: crate::gizmo::Handle,
    pub placement: Mat4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragWhat {
    Marker(MarkerId),
    Bone(usize),
    /// An IK square or diamond, or the ground ring.
    Handle(rig_controls::Handle),
    Slider,
}

/// What Characters mode shows that is not part of the character itself:
/// the body type picked and the clip on show. Bringing in a character
/// resets it, so undoing that puts it back.
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterView {
    pub body_choice: BodyType,
    pub clip: Option<usize>,
    pub playing: bool,
    pub time: f32,
    pub notes: Vec<String>,
}

impl Default for CharacterView {
    fn default() -> Self {
        CharacterState::default().view()
    }
}

/// Everything in Characters mode, undoable or not.
pub struct CharacterState {
    pub doc: CharacterDoc,
    /// Goes up whenever `doc` changes, so the 3D view knows to rebuild.
    pub generation: u64,
    pub body_choice: BodyType,
    pub chain_bones: usize,
    pub softness: f32,
    pub preview: Option<Preview>,
    pub mirror: bool,
    pub show_labels: bool,
    pub show_weights: bool,
    pub selected_marker: Option<MarkerId>,
    /// The picked joint's name while it is being typed.
    pub name_edit: Option<joints::NameEdit>,
    pub selected_bone: Option<usize>,
    /// Name of the marker or bone under the mouse.
    pub hovered: Option<String>,
    pub clip: Option<usize>,
    pub playing: bool,
    pub time: f32,
    pub speed: f32,
    pub drag: Option<Drag>,
    /// Some while a Pose or Move joint markers drag runs on a gizmo handle
    /// (for a marker, a drag on the dot itself runs on the centre handle).
    pub pose_gizmo: Option<PoseGizmoDrag>,
    /// The markers shown when a marker drag began, for Esc to put back.
    pub marker_drag_start: Option<Markers>,
    pub new_pose_name: String,
    /// Notes from the last import, such as "Textures are not shown yet."
    pub notes: Vec<String>,
    /// What the GPU last got, so it is only sent again when something changed.
    pub(crate) uploaded: Option<view::Uploaded>,
    /// Box-projected texture positions for the character's rest shape, made
    /// once per shape (`generation`), for drawing it with a material.
    pub(crate) box_unwrap: Option<(u64, std::sync::Arc<tf_material::BoxUnwrap>)>,
    /// Set by the Timeline in Animate mode (and while rendering): the pose
    /// and place it gives the character at the play head.
    pub timeline: Option<TimelineShow>,
    /// Set while playing as the character (Third-person): its pose and
    /// place now, and the stand-in drawn when the scene has no character.
    pub play: Option<PlayShow>,
    /// Clip editing: picked keys, pins, ghosts and tool settings.
    pub anim: AnimEdit,
    /// The size of each joint's circle, for the character it was made for.
    pub joint_rings: Option<(usize, Vec<f32>)>,
    /// The IK control or ring under the mouse, drawn brighter.
    pub hovered_handle: Option<rig_controls::Handle>,
}

/// How Play mode shows the character it walks as.
#[derive(Clone, Debug)]
pub struct PlayShow {
    pub pose: Option<Pose>,
    pub place: tf_timeline::Place,
    /// Drawn instead when the scene has no character.
    pub stand_in: Option<std::sync::Arc<tf_anim::Character>>,
}

/// How the Timeline shows the character at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimelineShow {
    /// None when no clips play: the character keeps its edited pose.
    pub pose: Option<Pose>,
    /// None when the character has no place track: it stands where the
    /// Characters mode shows it.
    pub place: Option<tf_timeline::Place>,
}

impl CharacterState {
    /// The character drawn now: Play mode's stand-in, or the scene's own.
    pub fn shown(&self) -> Option<std::sync::Arc<tf_anim::Character>> {
        match self.play.as_ref().and_then(|p| p.stand_in.clone()) {
            Some(s) => Some(s),
            None => self.doc.character.clone(),
        }
    }

    /// Which shape is drawn, for telling when to rebuild it.
    pub(crate) fn shape_generation(&self) -> u64 {
        let stand_in = self.play.as_ref().is_some_and(|p| p.stand_in.is_some());
        self.generation ^ if stand_in { 1 << 63 } else { 0 }
    }
}

impl Default for CharacterState {
    fn default() -> Self {
        Self {
            doc: CharacterDoc::default(),
            generation: 0,
            body_choice: BodyType::TwoLegs,
            chain_bones: FitOptions::default().chain_bones,
            softness: WeightOptions::default().softness,
            preview: None,
            mirror: true,
            show_labels: true,
            show_weights: false,
            selected_marker: None,
            name_edit: None,
            selected_bone: None,
            hovered: None,
            clip: None,
            playing: false,
            time: 0.0,
            speed: 1.0,
            drag: None,
            pose_gizmo: None,
            marker_drag_start: None,
            new_pose_name: String::new(),
            notes: Vec::new(),
            uploaded: None,
            box_unwrap: None,
            timeline: None,
            play: None,
            anim: AnimEdit::default(),
            joint_rings: None,
            hovered_handle: None,
        }
    }
}

impl CharacterState {
    /// The body type picked and the clip on show, for undo.
    pub fn view(&self) -> CharacterView {
        CharacterView {
            body_choice: self.body_choice,
            clip: self.clip,
            playing: self.playing,
            time: self.time,
            notes: self.notes.clone(),
        }
    }

    /// Put back what `view` took.
    pub fn set_view(&mut self, v: CharacterView) {
        self.body_choice = v.body_choice;
        self.clip = v.clip;
        self.playing = v.playing;
        self.time = v.time;
        self.notes = v.notes;
    }

    /// The joint markers Move joint markers works on: the ghost markers
    /// while their preview shows, else the kept ones.
    pub fn shown_markers(&self) -> Option<&Markers> {
        match &self.preview {
            Some(Preview::Markers(m)) => Some(m),
            _ => self.doc.markers.as_ref(),
        }
    }

    pub fn shown_markers_mut(&mut self) -> Option<&mut Markers> {
        match &mut self.preview {
            Some(Preview::Markers(m)) => Some(m),
            _ => self.doc.markers.as_mut(),
        }
    }

    /// Call after `doc` was replaced or edited.
    pub fn touched(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        let bones = self.doc.skeleton().map_or(0, |s| s.len());
        if self.selected_bone.is_some_and(|b| b >= bones) {
            self.selected_bone = None;
        }
        let clips = self.doc.character.as_ref().map_or(0, |c| c.clips.len());
        if self.clip.is_some_and(|c| c >= clips) {
            self.clip = None;
            self.playing = false;
        }
        if self.doc.markers.is_none() {
            self.selected_marker = None;
        }
        self.anim.pins.retain(|p| p.bone < bones);
    }

    /// The clip picked in the Inspector, while on the "Play and edit
    /// clips" step. A clip preview shows in its place.
    pub fn active_clip(&self) -> Option<&tf_anim::Clip> {
        if self.doc.step != RigStep::Play {
            return None;
        }
        if let Some(Preview::Clip { clip, .. }) = &self.preview {
            return Some(clip);
        }
        self.doc.character.as_ref()?.clips.get(self.clip?)
    }

    /// The pose to show: a pose preview, the clip at the current time, or
    /// the pose being edited.
    pub fn view_pose(&self) -> Option<Pose> {
        if let Some(p) = &self.play {
            return p.pose.clone();
        }
        let skel = self.doc.skeleton()?;
        if let Some(pose) = self.timeline.as_ref().and_then(|t| t.pose.as_ref())
            && pose.local.len() == skel.len()
        {
            return Some(pose.clone());
        }
        if let Some(Preview::Pose { pose, .. }) = &self.preview {
            return Some(pose.clone());
        }
        if let Some(clip) = self.active_clip() {
            return Some(clip.sample(skel, &Pose::rest(skel), self.time));
        }
        Some(
            self.doc
                .pose
                .clone()
                .filter(|p| p.local.len() == skel.len())
                .unwrap_or_else(|| Pose::rest(skel)),
        )
    }
}

/// Model space to world space for a Timeline place: the model's own origin
/// (its feet) goes to `position`, turned about +Y and scaled.
pub fn place_matrix(p: &tf_timeline::Place) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::splat(p.size.max(0.001)),
        Quat::from_rotation_y(p.turn.to_radians()),
        p.position,
    )
}

/// The natural body type for each practice model.
fn sample_body(sample: Sample) -> BodyType {
    match sample {
        Sample::Person => BodyType::TwoLegs,
        Sample::Animal => BodyType::FourLegs,
        Sample::Snake => BodyType::Chain,
        Sample::Lantern => BodyType::OnePiece,
    }
}

impl EditorApp {
    /// Make an undoable change to the character, with a plain History line.
    pub fn character_change(
        &mut self,
        label: impl Into<String>,
        change: impl FnOnce(&mut CharacterDoc),
    ) {
        let label = label.into();
        let before = self.chars.doc.clone();
        change(&mut self.chars.doc);
        self.history
            .push(label.clone(), Snapshot::characters(before));
        self.chars.touched();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// Put a saved character state back. Returns the state it replaced.
    pub fn restore_characters(&mut self, doc: CharacterDoc) -> CharacterDoc {
        self.chars.preview = None;
        self.chars.drag = None;
        self.chars.pose_gizmo = None;
        self.chars.anim.picked.clear();
        self.chars.anim.key_drag = None;
        let old = std::mem::replace(&mut self.chars.doc, doc);
        self.chars.touched();
        old
    }

    /// A fresh character doc for a newly brought-in model: a skeleton from
    /// the file skips to "Try a pose". It has no place yet.
    pub(crate) fn new_character_doc(character: Character) -> CharacterDoc {
        let from_file = character.is_rigged();
        let pose = character.rest_pose();
        CharacterDoc {
            character: Some(Arc::new(character)),
            markers: None,
            pose,
            step: if from_file {
                RigStep::Pose
            } else {
                RigStep::Face
            },
            skeleton_from_file: from_file,
            place: None,
            chain_modes: Default::default(),
        }
    }

    /// Forget what was showing for the old character: previews and clips.
    pub(crate) fn reset_character_view(&mut self, notes: Vec<String>) {
        self.chars.preview = None;
        self.chars.clip = None;
        self.chars.playing = false;
        self.chars.time = 0.0;
        self.chars.notes = notes;
    }

    /// Characters mode: make this the character, then show it there.
    fn replace_character(&mut self, label: String, character: Character, notes: Vec<String>) {
        let doc = Self::new_character_doc(character);
        self.reset_character_view(notes);
        self.character_change(label, |d| *d = doc);
        self.set_mode(Mode::Characters);
        self.frame_character();
    }

    /// Bring in a model file. Errors go to the bottom bar and the Notices list.
    pub fn import_model(&mut self, path: &Path) {
        match tf_anim::import::load(path) {
            Ok(imported) => {
                let ch = imported.character;
                let rigged = ch.is_rigged();
                let label = format!("Brought in {}", ch.name);
                let summary = ch.summary();
                if let Some(body) = ch.body {
                    self.chars.body_choice = body;
                }
                self.replace_character(label, ch, imported.notes);
                self.message = if rigged {
                    format!(
                        "Brought in a model with its own skeleton: {summary}. Steps 2 to 5 came with the file."
                    )
                } else {
                    format!(
                        "Brought in a model: {summary}. Next, check that it stands up and faces you."
                    )
                };
            }
            Err(e) => {
                let text = format!("Could not open {}: {e}.", path.display());
                self.notices.push(text.clone());
                self.message = text;
            }
        }
    }

    pub fn open_model_dialog(&mut self) {
        let picked = crate::file_dialog::FileDialog::new()
            .set_title("Open a model")
            .add_filter("3D models", tf_anim::import::EXTENSIONS)
            .pick_file();
        if let Some(path) = picked {
            self.import_model(&path);
        }
    }

    /// A practice person that already has its skeleton, skin and walking
    /// clips, so a first game needs no rigging.
    pub fn load_ready_person(&mut self) {
        let (ch, markers) = ready_person("Ready-to-walk person");
        self.chars.body_choice = BodyType::TwoLegs;
        let mut doc = Self::new_character_doc(ch);
        doc.markers = Some(markers);
        doc.skeleton_from_file = false;
        doc.step = RigStep::Pose;
        self.reset_character_view(Vec::new());
        self.character_change("Brought in a ready-to-walk person", |d| *d = doc);
        self.set_mode(Mode::Characters);
        self.frame_character();
        self.message = "Brought in a ready-to-walk person: it has a skeleton and walking clips, so it is the player and can walk straight away. You can undo this.".into();
    }

    pub fn load_sample(&mut self, sample: Sample) {
        self.chars.body_choice = sample_body(sample);
        self.replace_character(
            format!("Brought in the {}", sample.label().to_lowercase()),
            sample.build(),
            Vec::new(),
        );
    }

    /// Show the preview of the joint markers for the chosen body type.
    pub fn preview_markers(&mut self) {
        let Some(ch) = &self.chars.doc.character else {
            return;
        };
        let options = FitOptions {
            chain_bones: self.chars.chain_bones,
        };
        let markers = tf_anim::rig::fit_markers(&ch.mesh, self.chars.body_choice, options);
        self.chars.preview = Some(Preview::Markers(markers));
        self.message =
            "Showing where the joint markers would go. Press Place these markers to keep them."
                .into();
    }

    pub fn preview_skeleton(&mut self) {
        let Some(markers) = &self.chars.doc.markers else {
            return;
        };
        let skeleton = tf_anim::rig::build_skeleton(markers);
        self.chars.preview = Some(Preview::Skeleton(skeleton));
        self.message =
            "Showing the skeleton that would be made. Press Make this skeleton to keep it.".into();
    }

    pub fn preview_pose(&mut self, name: String, pose: Pose) {
        self.chars.preview = Some(Preview::Pose { name, pose });
        self.chars.playing = false;
    }

    pub fn apply_character_preview(&mut self) {
        let Some(preview) = self.chars.preview.take() else {
            return;
        };
        let softness = self.chars.softness;
        match preview {
            Preview::Markers(markers) => {
                let count = markers.handles().len();
                self.character_change(format!("Placed {count} joint markers"), |d| {
                    d.markers = Some(markers);
                    d.step = RigStep::Markers;
                });
                self.tool = Tool::Markers;
            }
            Preview::Skeleton(_) => {
                let Some(markers) = self.chars.doc.markers.clone() else {
                    return;
                };
                let mut bones = 0;
                self.character_change("Made the skeleton and skin", |d| {
                    if let Some(ch) = d.character_mut() {
                        ch.rig(&markers, WeightOptions { softness });
                        bones = ch.skeleton.as_ref().map_or(0, |s| s.len());
                    }
                    d.pose = d.character.as_ref().and_then(|c| c.rest_pose());
                });
                self.chars.show_weights = true;
                self.message = format!(
                    "Made a skeleton of {bones} bones and joined it to the model. The colours show which bone moves each part. Ctrl+Z undoes it."
                );
            }
            Preview::Pose { name, pose } => {
                self.character_change(format!("Posed: {name}"), |d| d.pose = Some(pose));
            }
            Preview::Clip { label, index, clip } => {
                let mut added = None;
                self.character_change(label, |d| {
                    if let Some(ch) = d.character_mut() {
                        match index.filter(|i| *i < ch.clips.len()) {
                            Some(i) => ch.clips[i] = clip,
                            None => {
                                ch.clips.push(clip);
                                added = Some(ch.clips.len() - 1);
                            }
                        }
                    }
                });
                if added.is_some() {
                    self.chars.clip = added;
                }
                self.chars.anim.picked.clear();
            }
        }
    }

    pub fn cancel_character_preview(&mut self) {
        if self.chars.preview.take().is_some() {
            self.message = "Preview closed. Nothing changed.".into();
        }
    }

    pub fn turn_character(&mut self) {
        self.character_change("Turned the model a quarter turn", |d| {
            if let Some(ch) = d.character_mut() {
                ch.turn_quarter();
            }
            d.markers = None;
        });
    }

    pub fn stand_character(&mut self) {
        self.character_change("Stood the model up", |d| {
            if let Some(ch) = d.character_mut() {
                ch.stand_up();
            }
            d.markers = None;
        });
        self.frame_character();
    }

    /// Remove the skeleton so the model can be rigged again from step 2.
    pub fn start_rigging_again(&mut self) {
        self.character_change("Removed the skeleton to rig again", |d| {
            if let Some(ch) = d.character_mut() {
                ch.unrig();
            }
            d.pose = None;
            d.skeleton_from_file = false;
            d.step = if d.markers.is_some() {
                RigStep::Markers
            } else {
                RigStep::Face
            };
        });
    }

    /// Bottom-centre of the model is placed on the ground at the middle of
    /// the terrain. Returns the offset from model space to world space.
    pub fn character_offset(&self) -> Vec3 {
        let size = self.terrain.size();
        let (x, z) = (size.x * 0.5, size.y * 0.5);
        let ground = Vec3::new(x, self.terrain.sample(x, z), z);
        // With no character the player still stands there.
        let Some(ch) = &self.chars.doc.character else {
            return ground;
        };
        let (lo, hi) = ch.mesh.bounds();
        ground - Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5)
    }

    /// Where the character stands outside the Timeline: its saved place,
    /// else on the middle of the terrain.
    pub fn character_home(&self) -> tf_timeline::Place {
        match self.chars.doc.place {
            Some(p) => tf_timeline::Place {
                position: p.position,
                turn: p.turn,
                size: p.size,
            },
            None => tf_timeline::Place {
                position: self.character_offset(),
                turn: 0.0,
                size: 1.0,
            },
        }
    }

    /// Model space to world space for drawing: the Timeline's place when it
    /// gives one, else the character's home.
    pub fn character_placement(&self) -> Mat4 {
        if let Some(p) = &self.chars.play {
            return place_matrix(&p.place);
        }
        match self.chars.timeline.as_ref().and_then(|t| t.place) {
            Some(p) => place_matrix(&p),
            None => place_matrix(&self.character_home()),
        }
    }

    /// Move the camera so the character fills the view, seen from the front.
    pub fn frame_character(&mut self) {
        let Some(ch) = &self.chars.doc.character else {
            self.frame_terrain();
            return;
        };
        let (lo, hi) = ch.mesh.bounds();
        let placement = self.character_placement();
        let corners = (0..8).map(|i| {
            let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
            placement.transform_point3(Vec3::new(
                pick(1, lo.x, hi.x),
                pick(2, lo.y, hi.y),
                pick(4, lo.z, hi.z),
            ))
        });
        let (lo, hi) = crate::modeling::bounds_of(corners).unwrap_or((lo, hi));
        // Characters face +Z, so the camera looks along -Z at their front.
        self.camera.yaw = 0.0;
        self.camera.pitch = -0.15;
        self.camera.frame(lo, hi);
        self.message = "Moved the camera to show the whole character.".into();
    }
}

#[cfg(test)]
mod ready_tests {
    use crate::app::EditorApp;
    use crate::layout::{LayoutState, Mode};

    #[test]
    fn a_ready_to_walk_person_walks_with_no_rigging_and_undoes() {
        let dir = std::env::temp_dir().join(format!("tf_ready_person_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = EditorApp::start(
            dir,
            crate::settings::Settings::default(),
            crate::left_off::LeftOff::default(),
            LayoutState::default(),
            None,
        );
        a.load_ready_person();
        assert_eq!(a.mode, Mode::Characters);
        assert!(a.chars.doc.is_rigged(), "it has a skeleton");
        let ch = a.chars.doc.character.clone().unwrap();
        assert!(!ch.clips.is_empty(), "it has walking clips");
        assert!(
            a.chars.doc.markers.is_some(),
            "its markers can still be moved"
        );
        a.mode = Mode::Scene;
        a.play.player.kind = tf_play::PlayerKind::ThirdPerson;
        a.start_play();
        assert!(a.playing());
        assert!(
            !a.notices.iter().any(|n| n.contains("no character")),
            "it plays as the person, not a stand-in"
        );
        a.stop_play(None);
        a.undo();
        assert!(a.chars.doc.character.is_none());
    }
}
