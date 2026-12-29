//! The things Model mode can pick and change with the gizmo: Model-mode
//! models, placed Library objects, the character and the character's
//! bones. Each kind says where it is, how it may move, its plain name and
//! which part of the undo history holds it, so the gizmo, the "In the
//! scene" list and the Inspector treat them all the same way.
//!
//! To plug in a new kind of thing: add a `Thing` variant, fill in each
//! `match` in the `impl EditorApp` below (place, moves, name, undo part),
//! say how a `Change` applies to it in `apply_things_change`, and how it is
//! picked in `is_picked` and `set_picked`.

use crate::app::{EditorApp, Tool};
use crate::characters::{CharacterDoc, CharacterPlace, Reach, reach_of};
use crate::gizmo::{Allowed, Change, HandlePlace, Screen, Space};
use crate::history::Snapshot;
use crate::layout::Mode;
use crate::modeling::{ModelDoc, plural};
use crate::timeline::{CHARACTER, secs};
use eframe::egui::{self, Pos2};
use std::collections::BTreeSet;
use tf_anim::{Pose, Skeleton, ik};
use tf_core::glam::{EulerRot, Mat4, Quat, Vec3};
use tf_scatter::{Instance, Placements};
use tf_select::{ItemId, ItemKind};
use tf_timeline::{Channel, Ease, Place, PoseKey, Sequence, Target, TrackKind};

/// How close, in screen points, a click must be to a bone line to pick it.
pub const BONE_PICK_RADIUS: f32 = 12.0;
/// How close, in metres, a click must pass to a placed sound to pick it.
pub const SOUND_PICK_RADIUS: f32 = 0.6;

/// One thing in the scene that can be picked and changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Thing {
    /// A Model-mode model, by its id.
    Model(u64),
    /// A placed Library object, by its id.
    Object(u64),
    /// The scene's one character.
    Character,
    /// A bone of the character, by its place in the skeleton.
    Bone(usize),
    /// A placed sound, by its id. It only moves.
    Sound(u64),
}

/// Where a thing is, in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThingPlace {
    pub position: Vec3,
    pub turn: Quat,
    pub size: Vec3,
}

/// What a thing's stored data lets it do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moves {
    pub moves: bool,
    pub turns: bool,
    /// Turns around any axis, not only up.
    pub turns_freely: bool,
    pub resizes: bool,
    pub resizes_per_axis: bool,
}

impl Moves {
    const ALL: Moves = Moves {
        moves: true,
        turns: true,
        turns_freely: true,
        resizes: true,
        resizes_per_axis: true,
    };
    /// Placed objects and the character: turn around up, resize evenly.
    const YAW_ONLY: Moves = Moves {
        moves: true,
        turns: true,
        turns_freely: false,
        resizes: true,
        resizes_per_axis: false,
    };

    /// A yaw-only thing: it turns only around up and resizes evenly.
    pub fn yaw_only(self) -> bool {
        !self.turns_freely
    }
}

/// Which History slot holds a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoPart {
    Models,
    Objects,
    Characters,
    /// Animate mode keys changes on the Timeline instead.
    Timeline,
    Sound,
    /// The player's settings (player.rs).
    Player,
}

/// A gizmo or drag-anywhere drag on picked things: what was picked and the
/// parts they change, as they were when the drag started.
#[derive(Clone, Debug)]
pub struct ThingsDrag {
    pub things: Vec<Thing>,
    pub objects: Option<Placements>,
    pub characters: Option<CharacterDoc>,
    /// Placed sounds at the start, when a sound is picked.
    pub sounds: Option<tf_sound::SceneSound>,
    /// The character's place at the start.
    pub character_home: Place,
    /// Model space to world space for the character at the start.
    pub placement: Mat4,
    /// Animate mode: the drag keys the Timeline instead.
    pub keys: Option<KeyDrag>,
}

/// An Animate-mode drag: it keys the picked things at the play head on
/// their Place tracks instead of changing where they stand.
#[derive(Clone, Debug)]
pub struct KeyDrag {
    /// The sequence when the drag started; every frame starts again from it.
    pub seq: Sequence,
    /// The key time: the snapped play head when the drag started (P7).
    pub time: f32,
    /// Each picked character or object and where it stood at `time`.
    pub bases: Vec<(Target, Place)>,
    /// A picked bone and the pose it is changed from: the Pose track's key
    /// at `time` over the edited pose, never motion from clips.
    pub bone: Option<(usize, Pose)>,
}

/// An Inspector number edit on an object, the character or a bone: one
/// History line when the mouse is let go after a drag, or when typing
/// leaves the number box (Enter, Tab or a click elsewhere).
#[derive(Clone, Debug)]
pub struct RowEdit {
    pub before: Snapshot,
    pub label: String,
    pub moved: bool,
    /// The number box being typed in; None for a drag.
    pub typing: Option<egui::Id>,
}

/// Distance along the ray `o + t*d` to the triangle, if it hits.
pub(crate) fn ray_triangle(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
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

/// Distance along the ray to where it enters the box, if it does.
fn ray_box(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3) -> Option<f32> {
    let mut near = 0.0f32;
    let mut far = f32::INFINITY;
    for k in 0..3 {
        if d[k].abs() < 1e-12 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[k] - o[k]) / d[k], (hi[k] - o[k]) / d[k]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return None;
        }
    }
    Some(near)
}

/// What G says now that W picks Move.
pub const OLD_MOVE_KEY: &str =
    "G does nothing here. W moves, E turns, R resizes and T does all three.";

/// Nearest triangle hit along a ray, over positions and three indices each.
fn ray_triangles(o: Vec3, d: Vec3, positions: &[Vec3], indices: &[u32]) -> Option<f32> {
    let n = positions.len();
    indices
        .chunks_exact(3)
        .filter(|t| t.iter().all(|&i| (i as usize) < n))
        .filter_map(|t| {
            let p = |k: usize| positions[t[k] as usize];
            ray_triangle(o, d, p(0), p(1), p(2))
        })
        .min_by(f32::total_cmp)
}

/// A Timeline place as a thing's place: turned about up, resized evenly.
fn place_to_thing(p: Place) -> ThingPlace {
    ThingPlace {
        position: p.position,
        turn: Quat::from_rotation_y(p.turn.to_radians()),
        size: Vec3::splat(p.size),
    }
}

/// An axis within 1e-3 of up or down.
fn is_up(axis: Vec3) -> bool {
    (axis - Vec3::Y).length() < 1e-3 || (axis + Vec3::Y).length() < 1e-3
}

/// The turn around up held in `q`, in radians.
fn yaw_of(q: Quat) -> f32 {
    q.to_euler(EulerRot::YXZ).0
}

/// `new` moved by whole turns to be as close to `old` as it can, so typed
/// and dragged turns carry on past half a turn without jumping.
fn nearest_turn(old: f32, new: f32, full: f32) -> f32 {
    old + (new - old + full * 0.5).rem_euclid(full) - full * 0.5
}

fn object_item(id: u64) -> ItemId {
    ItemId {
        kind: ItemKind::Object,
        id,
    }
}

fn rotation_of(m: Mat4) -> Quat {
    m.to_scale_rotation_translation().1
}

/// Turn or move one bone of `pose` by a world change, for a character
/// drawn with `placement`. Only roots, hands and feet move.
pub(crate) fn change_bone(
    skel: &Skeleton,
    pose: &mut Pose,
    b: usize,
    placement: Mat4,
    change: Change,
) {
    let (scale, rot, _) = placement.to_scale_rotation_translation();
    match change {
        Change::Turn { axis, angle } => {
            let q = Quat::from_axis_angle(axis, angle);
            pose.rotate_world(skel, b, rot.inverse() * q * rot);
        }
        Change::Move(d) => match reach_of(skel, b) {
            Reach::Shift => {
                pose.local[b].translation += rot.inverse() * d / scale.x.max(0.001);
            }
            Reach::Limb => {
                let joint = pose.joint_positions(skel)[b];
                let target = placement.transform_point3(joint) + d;
                let model = placement.inverse().transform_point3(target);
                ik::reach_two_bone(pose, skel, b, model, None);
            }
            _ => {}
        },
        Change::Resize { .. } => {}
    }
}

/// Clear every pick in Model mode: models, objects, the character, its
/// bones and the ground.
pub(crate) fn clear_picks(doc: &mut ModelDoc, items: &mut BTreeSet<ItemId>) {
    doc.picked.clear();
    doc.active = None;
    items.retain(|i| i.kind != ItemKind::Object);
    doc.picked_character = false;
    doc.picked_bone = None;
    doc.picked_ground = false;
    doc.picked_sounds.clear();
    doc.active_thing = None;
    doc.picked_group = None;
}

fn is_picked(doc: &ModelDoc, items: &BTreeSet<ItemId>, t: Thing) -> bool {
    match t {
        Thing::Model(id) => doc.picked.contains(&id),
        Thing::Object(id) => items.contains(&object_item(id)),
        Thing::Character => doc.picked_character && doc.picked_bone.is_none(),
        Thing::Bone(b) => doc.picked_bone == Some(b),
        Thing::Sound(id) => doc.picked_sounds.contains(&id),
    }
}

pub(crate) fn set_picked(doc: &mut ModelDoc, items: &mut BTreeSet<ItemId>, t: Thing, on: bool) {
    match t {
        Thing::Model(id) if on => {
            doc.picked.insert(id);
            doc.active = Some(id);
        }
        Thing::Model(id) => {
            doc.picked.remove(&id);
            if doc.active == Some(id) {
                doc.active = None;
            }
        }
        Thing::Object(id) if on => {
            items.insert(object_item(id));
        }
        Thing::Object(id) => {
            items.remove(&object_item(id));
        }
        Thing::Character => {
            doc.picked_character = on;
            doc.picked_bone = None;
        }
        Thing::Bone(b) if on => {
            clear_picks(doc, items);
            doc.picked_character = true;
            doc.picked_bone = Some(b);
        }
        Thing::Bone(_) => doc.picked_bone = None,
        Thing::Sound(id) if on => {
            doc.picked_sounds.insert(id);
        }
        Thing::Sound(id) => {
            doc.picked_sounds.remove(&id);
        }
    }
}

impl EditorApp {
    fn bone_valid(&self, b: usize) -> bool {
        self.chars.doc.is_rigged() && self.chars.doc.skeleton().is_some_and(|s| b < s.len())
    }

    /// The pose bones are changed from: the edited pose, else the rest pose.
    pub(crate) fn base_pose(doc: &CharacterDoc, skel: &Skeleton) -> Pose {
        doc.pose
            .clone()
            .filter(|p| p.local.len() == skel.len())
            .unwrap_or_else(|| Pose::rest(skel))
    }

    /// The pose a bone change outside Animate mode starts from in `doc`:
    /// the clip being edited at the play head, else `base_pose`.
    pub(crate) fn pose_to_change(&self, doc: &CharacterDoc, skel: &Skeleton) -> Pose {
        if let Some(i) = self.edit_clip_index()
            && let Some(clip) = doc.character.as_ref().and_then(|c| c.clips.get(i))
        {
            return clip.sample(skel, &Pose::rest(skel), self.key_time());
        }
        Self::base_pose(doc, skel)
    }

    /// Put a bone change made from `base` where Characters mode's posing
    /// puts it: keys at the play head in the clip being edited, for the
    /// bones that changed, else the edited pose.
    pub(crate) fn put_bone_pose(&mut self, base: &Pose, mut pose: Pose) {
        let mut changed: Vec<usize> = (0..pose.local.len())
            .filter(|&i| base.local.get(i) != Some(&pose.local[i]))
            .collect();
        // Feet in IK stay planted when the body moves.
        if let Some(skel) = self.chars.doc.skeleton().cloned() {
            let held = self.hold_feet_after(&skel, base, &mut pose, &changed);
            changed.extend(held);
        }
        self.set_shown_pose(pose, &changed);
    }

    pub fn thing_exists(&self, t: Thing) -> bool {
        match t {
            Thing::Model(id) => self.models.doc.list.get(id).is_some(),
            Thing::Object(id) => self.scatter.placements.get(id).is_some(),
            // The character is the player's body; the player is always there.
            Thing::Character => self.mode != Mode::Animate || self.chars.doc.character.is_some(),
            Thing::Bone(b) => self.bone_valid(b),
            Thing::Sound(id) => self.sound.doc.source(id).is_some(),
        }
    }

    /// Where a thing is in the world, or None when it no longer exists.
    pub fn thing_place(&self, t: Thing) -> Option<ThingPlace> {
        match t {
            Thing::Model(id) => {
                let tr = self.models.doc.list.get(id)?.transform;
                Some(ThingPlace {
                    position: tr.translation,
                    turn: tr.rotation,
                    size: tr.scale,
                })
            }
            Thing::Object(id) if self.mode == Mode::Animate => {
                self.scatter.placements.get(id)?;
                Some(place_to_thing(self.animate_place(&Target::Object(id))?))
            }
            Thing::Character if self.mode == Mode::Animate => {
                self.chars.doc.character.as_ref()?;
                Some(place_to_thing(self.animate_place(&CHARACTER)?))
            }
            Thing::Object(id) => {
                let i = self.scatter.placements.get(id)?;
                Some(ThingPlace {
                    position: i.position(&self.terrain),
                    turn: Quat::from_rotation_y(i.yaw),
                    size: Vec3::splat(i.scale),
                })
            }
            Thing::Character => {
                let home = self.character_home();
                Some(ThingPlace {
                    position: home.position,
                    turn: Quat::from_rotation_y(home.turn.to_radians()),
                    size: Vec3::splat(home.size),
                })
            }
            Thing::Bone(b) => {
                if !self.bone_valid(b) {
                    return None;
                }
                let skel = self.chars.doc.skeleton()?;
                let world = self.chars.view_pose()?.world(skel)[b];
                let placement = self.character_placement();
                Some(ThingPlace {
                    position: placement.transform_point3(world.w_axis.truncate()),
                    turn: (rotation_of(placement) * rotation_of(world)).normalize(),
                    size: Vec3::ONE,
                })
            }
            Thing::Sound(id) => Some(ThingPlace {
                position: self.sound.doc.source(id)?.position,
                turn: Quat::IDENTITY,
                size: Vec3::ONE,
            }),
        }
    }

    /// Put a thing at a new place (the Inspector's number rows). Records
    /// nothing in the History; the caller does.
    pub fn set_thing_place(&mut self, t: Thing, p: ThingPlace) {
        match t {
            Thing::Model(id) => {
                if let Some(m) = self.models.doc.list.get_mut(id) {
                    m.transform.translation = p.position;
                    m.transform.rotation = p.turn.normalize();
                    m.transform.scale = p.size;
                    self.models.touch();
                }
            }
            Thing::Object(id) => {
                let Some(old) = self
                    .scatter
                    .placements
                    .get(id)
                    .map(|i| i.position(&self.terrain))
                else {
                    return;
                };
                if let Some(i) = self.scatter.placements.get_mut(id) {
                    i.x = p.position.x;
                    i.z = p.position.z;
                    i.sink -= p.position.y - old.y;
                    i.yaw = nearest_turn(i.yaw, yaw_of(p.turn), std::f32::consts::TAU);
                    i.scale = p.size.x.max(0.01);
                    self.scatter.objects_dirty = true;
                }
            }
            Thing::Character => {
                let home = self.character_home();
                self.chars.doc.place = Some(CharacterPlace {
                    position: p.position,
                    turn: nearest_turn(home.turn, yaw_of(p.turn).to_degrees(), 360.0),
                    size: p.size.x.max(0.01),
                });
            }
            Thing::Bone(b) => {
                let (Some(old), Some(skel)) = (self.thing_place(t), self.chars.doc.skeleton())
                else {
                    return;
                };
                let skel = skel.clone();
                let placement = self.character_placement();
                let base = self.pose_to_change(&self.chars.doc, &skel);
                let mut pose = base.clone();
                let (axis, angle) = (p.turn * old.turn.inverse()).normalize().to_axis_angle();
                if angle.abs() > 1e-6 {
                    change_bone(&skel, &mut pose, b, placement, Change::Turn { axis, angle });
                }
                let d = p.position - old.position;
                if d.length_squared() > 0.0 {
                    change_bone(&skel, &mut pose, b, placement, Change::Move(d));
                }
                self.put_bone_pose(&base, pose);
            }
            Thing::Sound(id) => {
                if let Some(s) = self.sound.doc.source_mut(id) {
                    s.position = p.position;
                }
            }
        }
    }

    pub fn thing_moves(&self, t: Thing) -> Moves {
        match t {
            Thing::Model(_) => Moves::ALL,
            Thing::Object(_) | Thing::Character => Moves::YAW_ONLY,
            Thing::Bone(b) => {
                let moves = self
                    .chars
                    .doc
                    .skeleton()
                    .filter(|s| b < s.len())
                    .is_some_and(|s| matches!(reach_of(s, b), Reach::Shift | Reach::Limb));
                Moves {
                    moves,
                    turns: true,
                    turns_freely: true,
                    resizes: false,
                    resizes_per_axis: false,
                }
            }
            Thing::Sound(_) => Moves {
                moves: true,
                turns: false,
                turns_freely: false,
                resizes: false,
                resizes_per_axis: false,
            },
        }
    }

    pub fn thing_name(&self, t: Thing) -> String {
        match t {
            Thing::Model(id) => self
                .models
                .doc
                .list
                .get(id)
                .map_or_else(|| "a model".into(), |m| m.name.clone()),
            Thing::Object(id) => self.target_name(&Target::Object(id)),
            Thing::Character if self.chars.doc.character.is_none() => "the player".into(),
            Thing::Character => self.character_name(),
            Thing::Bone(b) => self
                .chars
                .doc
                .skeleton()
                .and_then(|s| s.bones.get(b))
                .map_or_else(|| "a bone".into(), |bone| bone.label.clone()),
            Thing::Sound(id) => self
                .sound
                .doc
                .source(id)
                .map_or_else(|| "a sound".into(), |s| format!("the sound {}", s.name)),
        }
    }

    pub fn thing_undo_part(&self, t: Thing) -> UndoPart {
        if self.mode == Mode::Animate {
            return UndoPart::Timeline;
        }
        match t {
            Thing::Model(_) => UndoPart::Models,
            Thing::Object(_) => UndoPart::Objects,
            Thing::Character | Thing::Bone(_) => UndoPart::Characters,
            Thing::Sound(_) => UndoPart::Sound,
        }
    }

    /// What is picked in Model mode's whole models, the active thing first.
    /// A picked bone is always alone.
    /// In Animate mode models are left out: they are not on the Timeline.
    pub fn picked_things(&self) -> Vec<Thing> {
        let doc = &self.models.doc;
        let animate = self.mode == Mode::Animate;
        if let Some(b) = doc.picked_bone
            && self.bone_valid(b)
        {
            return vec![Thing::Bone(b)];
        }
        let mut list: Vec<Thing> = doc
            .picked_ids()
            .into_iter()
            .map(Thing::Model)
            .chain(
                self.selection
                    .ids(ItemKind::Object)
                    .into_iter()
                    .map(Thing::Object),
            )
            .filter(|&t| self.thing_exists(t))
            .filter(|t| !(animate && matches!(t, Thing::Model(_))))
            .collect();
        if doc.picked_character && self.thing_exists(Thing::Character) {
            list.push(Thing::Character);
        }
        // Sounds don't move on the Timeline.
        if !animate {
            list.extend(
                doc.picked_sounds
                    .iter()
                    .map(|&id| Thing::Sound(id))
                    .filter(|&t| self.thing_exists(t)),
            );
        }
        if let Some(a) = doc.active_thing
            && let Some(i) = list.iter().position(|&t| t == a)
        {
            let a = list.remove(i);
            list.insert(0, a);
        }
        list
    }

    /// The thing the Inspector shows and Local space follows.
    pub fn active_thing(&self) -> Option<Thing> {
        self.picked_things().first().copied()
    }

    /// Anything at all picked in whole models, the ground included.
    pub fn anything_picked(&self) -> bool {
        let doc = &self.models.doc;
        !self.picked_things().is_empty()
            || !doc.picked.is_empty()
            || doc.picked_ground
            || doc.picked_character
            || !doc.picked_sounds.is_empty()
    }

    /// "Cube", "the character" or "2 models and 3 objects", for the History.
    pub fn describe_things(&self, things: &[Thing]) -> String {
        match things {
            [] => "nothing".into(),
            [one] => self.thing_name(*one),
            _ => {
                let count = |f: fn(&Thing) -> bool| things.iter().filter(|t| f(t)).count();
                let models = count(|t| matches!(t, Thing::Model(_)));
                let objects = count(|t| matches!(t, Thing::Object(_)));
                let mut parts = Vec::new();
                if models > 0 {
                    parts.push(plural(models, "model"));
                }
                if objects > 0 {
                    parts.push(plural(objects, "object"));
                }
                if things.contains(&Thing::Character) {
                    parts.push("the character".to_string());
                }
                let sounds = count(|t| matches!(t, Thing::Sound(_)));
                if sounds > 0 {
                    parts.push(plural(sounds, "sound"));
                }
                match parts.split_last() {
                    Some((last, [])) => last.clone(),
                    Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
                    None => "nothing".into(),
                }
            }
        }
    }

    // ---- Picking ----------------------------------------------------------

    /// Change what is picked in whole models as one History line. `label`
    /// None says what ends up picked. Nothing is recorded if nothing changed.
    pub fn things_pick_step(
        &mut self,
        label: Option<&str>,
        f: impl FnOnce(&mut ModelDoc, &mut BTreeSet<ItemId>),
    ) {
        if self.models.pending.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        let before = self.models.doc.clone();
        let before_sel = self.selection.clone();
        f(&mut self.models.doc, &mut self.selection.items);
        let doc = &mut self.models.doc;
        if doc.active != before.active {
            doc.editing = false;
            doc.sel = tf_model::MeshSelection::default();
        }
        let sel_changed = self.selection != before_sel;
        if self.models.doc == before && !sel_changed {
            return;
        }
        let label = match label {
            Some(l) => l.to_string(),
            None => format!("Picked {}", self.describe_things(&self.picked_things())),
        };
        let snapshot = Snapshot {
            models: Some(Box::new(before)),
            selection: sel_changed.then_some(before_sel),
            ..Default::default()
        };
        self.history.push(label.clone(), snapshot);
        self.models.committed = self.models.doc.clone();
        self.models.touch();
        self.chars.selected_bone = self.models.doc.picked_bone;
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// Pick `hit` (None: nothing). `add` keeps what is picked (Shift);
    /// with `toggle`, adding the active thing again unpicks it, as clicks
    /// in the 3D view do. A bone is always picked alone.
    pub fn pick_thing(&mut self, hit: Option<Thing>, add: bool, toggle: bool) {
        let active = self.active_thing();
        self.things_pick_step(None, |doc, items| match hit {
            Some(t @ Thing::Bone(_)) => {
                set_picked(doc, items, t, true);
                doc.active_thing = Some(t);
            }
            Some(t) => {
                if add {
                    if doc.picked_bone.take().is_some() {
                        doc.picked_character = false;
                    }
                    doc.picked_ground = false;
                } else {
                    clear_picks(doc, items);
                }
                if add && toggle && is_picked(doc, items, t) && active == Some(t) {
                    set_picked(doc, items, t, false);
                    doc.active_thing = None;
                } else {
                    set_picked(doc, items, t, true);
                    doc.active_thing = Some(t);
                }
            }
            None if !add => clear_picks(doc, items),
            None => {}
        });
    }

    /// Ctrl+click: add `t` to what is picked, or take it out if it is
    /// picked already. A bone is always picked alone.
    pub fn toggle_thing(&mut self, t: Thing) {
        if matches!(t, Thing::Bone(_)) {
            return self.pick_thing(Some(t), false, false);
        }
        self.things_pick_step(None, |doc, items| {
            if doc.picked_bone.take().is_some() {
                doc.picked_character = false;
            }
            doc.picked_ground = false;
            if is_picked(doc, items, t) {
                set_picked(doc, items, t, false);
                if doc.active_thing == Some(t) {
                    doc.active_thing = None;
                }
            } else {
                set_picked(doc, items, t, true);
                doc.active_thing = Some(t);
            }
        });
    }

    /// Characters mode's Pose tool picked bone `b` (None: no bone). Model
    /// mode's bone pick follows it, as picking it there would, so undo keeps
    /// the two in step. Not a History line.
    pub(crate) fn pick_bone_quietly(&mut self, b: Option<usize>) {
        self.chars.selected_bone = b;
        let before = self.models.doc.clone();
        let doc = &mut self.models.doc;
        match b {
            Some(b) => {
                set_picked(doc, &mut self.selection.items, Thing::Bone(b), true);
                doc.active_thing = Some(Thing::Bone(b));
            }
            None => {
                doc.picked_bone = None;
                if matches!(doc.active_thing, Some(Thing::Bone(_))) {
                    doc.active_thing = None;
                }
            }
        }
        if doc.active != before.active {
            doc.editing = false;
            doc.sel = tf_model::MeshSelection::default();
        }
        if self.models.doc != before {
            // Not an Inspector edit, so commit_model_edits must not record it.
            if before == self.models.committed {
                self.models.committed = self.models.doc.clone();
            }
            self.models.touch();
        }
    }

    /// Esc and Alt+A in whole models: nothing of any kind is picked.
    pub fn pick_nothing(&mut self) {
        if self.anything_picked() {
            self.things_pick_step(Some("Picked nothing"), clear_picks);
        }
    }

    /// Esc in Animate mode: the character, objects and bone are picked no
    /// more, as one History line (P14).
    pub fn animate_pick_nothing(&mut self) {
        if self.picked_things().is_empty() {
            return;
        }
        self.things_pick_step(Some("Picked nothing"), |doc, items| {
            items.retain(|i| i.kind != ItemKind::Object);
            doc.picked_character = false;
            doc.picked_bone = None;
            if !matches!(doc.active_thing, Some(Thing::Model(_))) {
                doc.active_thing = None;
            }
        });
    }

    /// The Ground row: the ground alone is picked (decision Q2).
    pub fn pick_ground(&mut self) {
        self.things_pick_step(Some("Picked the ground"), |doc, items| {
            clear_picks(doc, items);
            doc.picked_ground = true;
        });
    }

    /// The character's bones in world space, as drawn: (start, end) each.
    pub fn bone_segments_world(&self) -> Vec<(Vec3, Vec3)> {
        let Some(skel) = self
            .chars
            .doc
            .skeleton()
            .filter(|_| self.chars.doc.is_rigged())
        else {
            return Vec::new();
        };
        let Some(pose) = self.chars.view_pose() else {
            return Vec::new();
        };
        let placement = self.character_placement();
        pose.bone_segments(skel)
            .into_iter()
            .map(|(a, b)| (placement.transform_point3(a), placement.transform_point3(b)))
            .collect()
    }

    /// The bone line within `BONE_PICK_RADIUS` of `at`, nearest first.
    pub(crate) fn bone_under(&self, screen: &Screen, at: Pos2) -> Option<usize> {
        self.bone_segments_world()
            .iter()
            .enumerate()
            .filter_map(|(i, (a, b))| {
                let (sa, sb) = (screen.project(*a)?, screen.project(*b)?);
                let ab = sb - sa;
                let t = ((at - sa).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                let d = (sa + ab * t - at).length();
                (d <= BONE_PICK_RADIUS).then_some((i, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// A placed object as the view shows it: moved by the Timeline in
    /// Animate mode, else as placed.
    pub(crate) fn shown_instance(&self, i: &Instance) -> Instance {
        self.scatter
            .timeline_moves
            .iter()
            .find(|m| m.id == i.id)
            .copied()
            .unwrap_or(*i)
    }

    /// Where `target` stands in Animate mode at the play head: its Place
    /// track's value there, else its home place.
    pub fn animate_place(&self, target: &Target) -> Option<Place> {
        let t = self.tl.seq.snap(self.tl.play.time);
        self.tl
            .seq
            .track_for(target, false)
            .and_then(|track| match &track.kind {
                TrackKind::Place { keys, .. } => keys.sample(t),
                _ => None,
            })
            .or_else(|| self.home_place(target))
    }

    /// The nearest placed object or the character along a world ray, with
    /// the distance. Objects are tested by their Library mesh, or their
    /// bounds box when the mesh has no triangles.
    pub(crate) fn object_or_character_hit(&self, o: Vec3, d: Vec3) -> Option<(Thing, f32)> {
        let mut best: Option<(Thing, f32)> = None;
        let mut take = |t: Thing, dist: f32| {
            if best.is_none_or(|(_, b)| dist < b) {
                best = Some((t, dist));
            }
        };
        // Things in a hidden group can't be clicked.
        let hidden = &self.scatter.hidden_by_groups;
        for i in self
            .scatter
            .placements
            .iter()
            .filter(|i| !hidden.contains(&i.id))
        {
            let Some(asset) = self.scatter.library.get(tf_assets::AssetId(i.object)) else {
                continue;
            };
            let to_local = self.shown_instance(i).transform(&self.terrain).inverse();
            let (lo, ld) = (to_local.transform_point3(o), to_local.transform_vector3(d));
            let (blo, bhi) = asset.mesh.bounds();
            let Some(entry) = ray_box(lo, ld, blo, bhi) else {
                continue;
            };
            let hit = if asset.mesh.indices.len() >= 3 {
                let positions: Vec<Vec3> = asset
                    .mesh
                    .vertices
                    .iter()
                    .map(|v| Vec3::from(v.position))
                    .collect();
                ray_triangles(lo, ld, &positions, &asset.mesh.indices)
            } else {
                Some(entry)
            };
            if let Some(dist) = hit {
                take(Thing::Object(i.id), dist);
            }
        }
        // Placed sounds: a ball of SOUND_PICK_RADIUS around each, not in Animate mode.
        if self.mode != Mode::Animate {
            let groups = &self.models.doc.groups;
            let shown =
                |s: &&tf_sound::SoundSource| groups.shows(crate::scene_groups::Member::Sound(s.id));
            for s in self.sound.doc.sources.iter().filter(shown) {
                let to = s.position - o;
                let along = to.dot(d) / d.length_squared().max(1e-12);
                if along <= 0.0 {
                    continue;
                }
                let gap = (o + d * along).distance(s.position);
                if gap <= SOUND_PICK_RADIUS {
                    take(Thing::Sound(s.id), along);
                }
            }
        }
        if let Some(ch) = &self.chars.doc.character {
            let pose = self.chars.view_pose();
            let (positions, _) = ch.deformed(pose.as_ref());
            let to_model = self.character_placement().inverse();
            let (lo, ld) = (to_model.transform_point3(o), to_model.transform_vector3(d));
            if let Some(dist) = ray_triangles(lo, ld, &positions, &ch.mesh.indices) {
                take(Thing::Character, dist);
            }
        } else if self.mode != Mode::Animate
            && let Some(dist) = self.player_body_hit(o, d)
        {
            take(Thing::Character, dist);
        }
        best
    }

    // ---- Changing picked things ---------------------------------------------

    /// What Move, Turn and Resize act around: the mean place of the picked
    /// things, or with Origin (Z) the place of the thing picked last.
    pub fn things_pivot(&self) -> Option<Vec3> {
        if self.gizmo.place == HandlePlace::Origin
            && let Some(p) = self.active_thing().and_then(|t| self.thing_place(t))
        {
            return Some(p.position);
        }
        let places: Vec<Vec3> = self
            .picked_things()
            .into_iter()
            .filter_map(|t| self.thing_place(t))
            .map(|p| p.position)
            .collect();
        (!places.is_empty()).then(|| places.iter().copied().sum::<Vec3>() / places.len() as f32)
    }

    /// Whether any picked thing turns only around up (decision P3).
    pub fn things_yaw_only(&self) -> bool {
        self.picked_things()
            .into_iter()
            .any(|t| self.thing_moves(t).yaw_only())
    }

    /// Whether any picked model is turned at all.
    fn picked_model_turned(&self) -> bool {
        self.picked_things().into_iter().any(|t| match t {
            Thing::Model(id) => self
                .models
                .doc
                .list
                .get(id)
                .is_some_and(|m| m.transform.rotation.angle_between(Quat::IDENTITY) > 1e-4),
            _ => false,
        })
    }

    /// The handles `tool` shows for what is picked: only what every picked
    /// thing can do. None when nothing is picked, the tool has no handles,
    /// or the picked things can't do what the tool does.
    pub fn things_allowed(&self, tool: Tool) -> Option<Allowed> {
        let moves: Vec<Moves> = self
            .picked_things()
            .into_iter()
            .map(|t| self.thing_moves(t))
            .collect();
        if moves.is_empty() {
            return None;
        }
        let all = |f: fn(&Moves) -> bool| moves.iter().all(f);
        let allowed = match tool {
            Tool::Move => Allowed {
                move_axes: all(|m| m.moves),
                move_planes: all(|m| m.moves),
                move_free: all(|m| m.moves),
                ..Default::default()
            },
            Tool::Turn => {
                let free = all(|m| m.turns_freely);
                Allowed {
                    turn_axes: [free, true, free],
                    turn_view: free,
                    turn_free: free,
                    ..Default::default()
                }
            }
            // Every handle of the three, but inside the rings stays a move.
            Tool::Transform => {
                let of = |t| self.things_allowed(t).unwrap_or_default();
                let mut all = of(Tool::Move).with(of(Tool::Turn)).with(of(Tool::Resize));
                all.turn_free = false;
                all
            }
            Tool::Resize => Allowed {
                // A model stores its size along its own axes, so in World
                // space a turned model shows only the even-resize square.
                resize_axes: all(|m| m.resizes_per_axis)
                    && !(self.gizmo.space == Space::World && self.picked_model_turned()),
                resize_all: all(|m| m.resizes),
                ..Default::default()
            },
            _ => return None,
        };
        (allowed != Allowed::default()).then_some(allowed)
    }

    /// The gizmo's turn: none in World; the active thing's turn in Local,
    /// except that Turn keeps world up when a yaw-only thing is picked (P3).
    pub fn things_orientation(&self, tool: Tool) -> Quat {
        match self.gizmo.space {
            Space::World => Quat::IDENTITY,
            Space::Local if tool == Tool::Turn && self.things_yaw_only() => Quat::IDENTITY,
            Space::Local => self
                .active_thing()
                .and_then(|t| self.thing_place(t))
                .map_or(Quat::IDENTITY, |p| p.turn),
        }
    }

    /// The picked things and their parts as they are now, for a drag.
    pub fn things_drag_start(&self) -> ThingsDrag {
        let things = self.picked_things();
        if self.mode == Mode::Animate {
            let time = self.tl.seq.snap(self.tl.play.time);
            let bases = things
                .iter()
                .filter_map(|&t| {
                    let target = match t {
                        Thing::Character => CHARACTER,
                        Thing::Object(id) => Target::Object(id),
                        _ => return None,
                    };
                    let place = self.animate_place(&target)?;
                    Some((target, place))
                })
                .collect();
            let bone = match things[..] {
                [Thing::Bone(b)] => self.animate_base_pose(time).map(|p| (b, p)),
                _ => None,
            };
            return ThingsDrag {
                things,
                objects: None,
                characters: None,
                sounds: None,
                character_home: self.character_home(),
                placement: self.character_placement(),
                keys: Some(KeyDrag {
                    seq: self.tl.seq.clone(),
                    time,
                    bases,
                    bone,
                }),
            };
        }
        let parts: Vec<UndoPart> = things.iter().map(|&t| self.thing_undo_part(t)).collect();
        let objects = parts
            .contains(&UndoPart::Objects)
            .then(|| self.scatter.placements.clone());
        let characters = parts
            .contains(&UndoPart::Characters)
            .then(|| self.chars.doc.clone());
        let sounds = parts
            .contains(&UndoPart::Sound)
            .then(|| self.sound.doc.clone());
        ThingsDrag {
            things,
            objects,
            characters,
            sounds,
            character_home: self.character_home(),
            placement: self.character_placement(),
            keys: None,
        }
    }

    /// Put `change` (around `pivot`) onto the things of `drag`, starting
    /// from how they were when it started. Models start from `before`.
    /// Returns a note to put before the readout ("Added ...: position. ").
    pub fn apply_things_change(
        &mut self,
        drag: &ThingsDrag,
        before: &ModelDoc,
        pivot: Vec3,
        change: Change,
    ) -> String {
        if let Some(keys) = &drag.keys {
            return match keys.bone {
                Some((b, ref base)) => self.key_pose_change(keys, b, base, drag.placement, change),
                None => self.key_things_change(keys, change),
            };
        }
        let (op, turn, size) = change.to_parts(pivot);
        if drag.things.iter().any(|t| matches!(t, Thing::Model(_))) {
            self.transform_picked(before, op, turn, size);
        }
        let added_turn = match change {
            Change::Turn { axis, angle } if is_up(axis) => angle * axis.y.signum(),
            _ => 0.0,
        };
        let factor = match change {
            Change::Resize { factor, .. } => factor.x,
            _ => 1.0,
        };
        for &t in &drag.things {
            match t {
                Thing::Model(_) => {}
                Thing::Object(id) => {
                    let Some(old) = drag.objects.as_ref().and_then(|o| o.get(id)).copied() else {
                        continue;
                    };
                    let from = old.position(&self.terrain);
                    let to = op.transform_point3(from);
                    if let Some(i) = self.scatter.placements.get_mut(id) {
                        i.x = to.x;
                        i.z = to.z;
                        i.sink = old.sink - (to.y - from.y);
                        i.yaw = old.yaw + added_turn;
                        i.scale = (old.scale * factor).max(0.01);
                        self.scatter.objects_dirty = true;
                    }
                }
                Thing::Character => {
                    let home = drag.character_home;
                    self.chars.doc.place = Some(CharacterPlace {
                        position: op.transform_point3(home.position),
                        turn: home.turn + added_turn.to_degrees(),
                        size: (home.size * factor).max(0.01),
                    });
                }
                Thing::Bone(b) => {
                    let Some(start) = &drag.characters else {
                        continue;
                    };
                    let Some(skel) = start.skeleton().filter(|s| b < s.len()).cloned() else {
                        continue;
                    };
                    let base = self.pose_to_change(start, &skel);
                    let mut pose = base.clone();
                    change_bone(&skel, &mut pose, b, drag.placement, change);
                    self.chars.doc = start.clone();
                    if pose != base {
                        self.put_bone_pose(&base, pose);
                    }
                }
                Thing::Sound(id) => {
                    let Some(from) = drag
                        .sounds
                        .as_ref()
                        .and_then(|s| s.source(id))
                        .map(|s| s.position)
                    else {
                        continue;
                    };
                    if let Some(s) = self.sound.doc.source_mut(id) {
                        s.position = op.transform_point3(from);
                    }
                }
            }
        }
        String::new()
    }

    /// The pose bones are keyed from in Animate mode at `time`: the Pose
    /// track's value there over the edited pose, else the edited pose,
    /// else the rest pose. Clips never come into it.
    pub fn animate_base_pose(&self, time: f32) -> Option<Pose> {
        let skel = self.chars.doc.skeleton()?;
        let edited = Self::base_pose(&self.chars.doc, skel);
        let keyed = self
            .tl
            .seq
            .pose_track_for(&CHARACTER)
            .and_then(|track| match &track.kind {
                TrackKind::Pose { keys, .. } => keys.sample(time),
                _ => None,
            });
        Some(match keyed {
            Some(key) => key.apply(skel, &edited).0,
            None => edited,
        })
    }

    /// Whether a clip playing at `time` on the character's clips track
    /// moves the bone `b`.
    fn clip_moves_bone(&self, time: f32, b: usize) -> bool {
        let (Some(ch), Some(skel)) = (&self.chars.doc.character, self.chars.doc.skeleton()) else {
            return false;
        };
        let name = &skel.bones[b].name;
        let sample = self.timeline_sample(time);
        sample
            .clips
            .iter()
            .filter(|(t, _)| *t == CHARACTER)
            .flat_map(|(_, list)| list)
            .filter(|w| w.weight > 0.0)
            .filter_map(|w| ch.clips.iter().find(|c| c.name == w.clip))
            .any(|clip| clip.tracks.iter().any(|t| t.bone == *name))
    }

    /// Animate mode: key the whole pose at the drag's time on the
    /// character's Pose track, with `change` on bone `b` of `base`. The
    /// track is made when missing. Returns "Added ...: pose. " when it was.
    fn key_pose_change(
        &mut self,
        keys: &KeyDrag,
        b: usize,
        base: &Pose,
        placement: Mat4,
        change: Change,
    ) -> String {
        let Some(skel) = self.chars.doc.skeleton().filter(|s| b < s.len()).cloned() else {
            return String::new();
        };
        let mut pose = base.clone();
        change_bone(&skel, &mut pose, b, placement, change);
        let key = PoseKey::from_pose(&skel, &pose);
        let mut seq = keys.seq.clone();
        let mut note = String::new();
        let id = match seq.pose_track_for(&CHARACTER) {
            Some(track) => track.id,
            None => {
                let name = format!("{}: pose", self.character_name());
                note.push_str(&format!("Added {name}. "));
                seq.add_track(
                    name,
                    TrackKind::Pose {
                        target: CHARACTER,
                        keys: Channel::default(),
                    },
                )
            }
        };
        if let Some(TrackKind::Pose { keys: channel, .. }) = seq.track_mut(id).map(|t| &mut t.kind)
        {
            channel.set(keys.time, key, Ease::default());
        }
        self.tl.seq = seq;
        if self.clip_moves_bone(keys.time, b) {
            note.push_str("A clip moves this bone here, so the clip wins while it plays. ");
        }
        note
    }

    /// Animate mode: key `change` at the drag's time on each picked thing's
    /// Place track, rebuilt from the sequence as it was at the start. A
    /// thing with no Place track gets one. Returns "Added ...: position. "
    /// for each new track.
    fn key_things_change(&mut self, keys: &KeyDrag, change: Change) -> String {
        let mut seq = keys.seq.clone();
        let mut note = String::new();
        for (target, base) in &keys.bases {
            let mut place = *base;
            match change {
                Change::Move(d) => place.position += d,
                Change::Turn { axis, angle } if is_up(axis) => {
                    place.turn += (angle * axis.y.signum()).to_degrees();
                }
                Change::Turn { .. } => {}
                Change::Resize { factor, .. } => {
                    place.size = (place.size * factor.x).clamp(0.05, 20.0);
                }
            }
            let id = match seq.track_for(target, false) {
                Some(track) => track.id,
                None => {
                    let name = format!("{}: position", self.target_name(target));
                    note.push_str(&format!("Added {name}. "));
                    seq.add_track(
                        name,
                        TrackKind::Place {
                            target: target.clone(),
                            keys: Channel::default(),
                        },
                    )
                }
            };
            if let Some(TrackKind::Place { keys: channel, .. }) =
                seq.track_mut(id).map(|t| &mut t.kind)
            {
                channel.set(keys.time, place, Ease::default());
            }
        }
        self.tl.seq = seq;
        note
    }

    /// X: the handles follow the world, or the turn of the thing picked last.
    pub fn toggle_handle_space(&mut self) {
        self.gizmo.space = self.gizmo.space.other();
        self.message = match self.gizmo.space {
            Space::World => "Handles follow the world (X swaps).",
            Space::Local => "Handles follow the picked thing's own turn (X swaps).",
        }
        .into();
    }

    /// Z: the handles sit in the middle of what is picked, or on the origin
    /// of the thing picked last.
    pub fn toggle_handle_place(&mut self) {
        self.gizmo.place = self.gizmo.place.other();
        self.message = match self.gizmo.place {
            HandlePlace::Middle => "Handles sit in the middle of what is picked (Z swaps).",
            HandlePlace::Origin => "Handles sit on the origin of the thing picked last (Z swaps).",
        }
        .into();
    }

    /// Put the things of `drag` back as they were when it started (Esc or
    /// a right click during the drag). Nothing goes into the History.
    pub fn cancel_things_drag(&mut self, before: ModelDoc, drag: ThingsDrag) {
        if let Some(keys) = drag.keys {
            if keys.seq != self.tl.seq {
                self.tl.seq = keys.seq;
                self.timeline_restored();
            }
            return;
        }
        self.models.doc = before;
        if let Some(objects) = drag.objects {
            self.scatter.placements = objects;
            self.scatter.objects_dirty = true;
        }
        if let Some(characters) = drag.characters {
            self.chars.doc = characters;
        }
        if let Some(sounds) = drag.sounds {
            self.sound.doc = sounds;
        }
    }

    /// End a drag on picked things: one History line holding every part
    /// they touch, only if something changed.
    pub fn finish_things_drag(&mut self, before: ModelDoc, drag: ThingsDrag, verb: &str) {
        if let Some(keys) = drag.keys {
            if keys.seq == self.tl.seq {
                return;
            }
            let added: Vec<String> = self
                .tl
                .seq
                .tracks
                .iter()
                .filter(|t| keys.seq.track(t.id).is_none())
                .map(|t| format!("Added {}. ", t.name))
                .collect();
            let label = match drag.things[..] {
                [Thing::Bone(b)] => format!(
                    "Posed the {} at {}",
                    self.thing_name(Thing::Bone(b)).to_lowercase(),
                    secs(keys.time)
                ),
                _ => format!(
                    "{verb} {} at {}",
                    self.describe_things(&drag.things),
                    secs(keys.time)
                ),
            };
            let clip_wins = match drag.things[..] {
                [Thing::Bone(b)] if self.clip_moves_bone(keys.time, b) => {
                    " A clip moves this bone here, so the clip wins while it plays."
                }
                _ => "",
            };
            self.history
                .push(label.clone(), Snapshot::timeline(keys.seq));
            self.timeline_restored();
            self.message = format!("{}{label}. Ctrl+Z undoes it.{clip_wins}", added.concat());
            return;
        }
        let models_changed = self.models.doc != before;
        let objects_changed = drag
            .objects
            .as_ref()
            .is_some_and(|o| *o != self.scatter.placements);
        let characters_changed = drag
            .characters
            .as_ref()
            .is_some_and(|c| *c != self.chars.doc);
        let sounds_changed = drag.sounds.as_ref().is_some_and(|s| *s != self.sound.doc);
        if !(models_changed || objects_changed || characters_changed || sounds_changed) {
            return;
        }
        let mut label = format!("{verb} {}", self.describe_things(&drag.things));
        if characters_changed
            && matches!(drag.things[..], [Thing::Bone(_)])
            && self.edit_clip_index().is_some()
        {
            label.push_str(&format!(" (keyed at {})", secs(self.key_time())));
        }
        let has_models = drag
            .things
            .iter()
            .any(|&t| self.thing_undo_part(t) == UndoPart::Models);
        let snapshot = Snapshot {
            models: has_models.then(|| Box::new(before)),
            objects: drag.objects,
            characters: drag.characters.map(Box::new),
            sound: drag.sounds.map(Box::new),
            ..Default::default()
        };
        self.history.push(label.clone(), snapshot);
        self.models.committed = self.models.doc.clone();
        if sounds_changed {
            self.sound.after_drag();
        }
        if characters_changed {
            self.chars.touched();
        }
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    // ---- Inspector number rows ----------------------------------------------

    /// One History line per number drag, or per typed edit, on an
    /// Inspector row. Call before making the change.
    pub fn thing_row_drag(&mut self, r: &egui::Response, label: &str, part: UndoPart) {
        let snapshot = |app: &EditorApp| match part {
            UndoPart::Models => Snapshot::models(app.models.doc.clone()),
            UndoPart::Objects => Snapshot::objects(app.scatter.placements.clone()),
            UndoPart::Characters => Snapshot::characters(app.chars.doc.clone()),
            UndoPart::Timeline => Snapshot::timeline(app.tl.seq.clone()),
            UndoPart::Sound => Snapshot::sound(app.sound.doc.clone()),
            UndoPart::Player => Snapshot::player(app.play.player),
        };
        if r.drag_started() && self.models.row_edit.is_none() {
            self.models.row_edit = Some(RowEdit {
                before: snapshot(self),
                label: label.to_string(),
                moved: false,
                typing: None,
            });
        }
        if !r.changed() {
            return;
        }
        // Typing in another box ends the edit in the one before.
        if self
            .models
            .row_edit
            .as_ref()
            .is_some_and(|e| e.typing.is_some_and(|id| id != r.id))
        {
            self.end_row_edit();
        }
        match &mut self.models.row_edit {
            Some(e) => e.moved = true,
            // Typing: every key changes the value, so the edit runs until
            // the box loses focus.
            None if r.has_focus() => {
                self.models.row_edit = Some(RowEdit {
                    before: snapshot(self),
                    label: label.to_string(),
                    moved: true,
                    typing: Some(r.id),
                });
            }
            None => {
                self.history.push(label, snapshot(self));
                self.message = format!("{label}. Ctrl+Z undoes it.");
            }
        }
    }

    /// Ends a row edit started with `thing_row_drag` once the mouse is up
    /// (a drag) or the box it types in no longer has `focused` (call every
    /// frame).
    pub fn finish_thing_row_drag(&mut self, pointer_down: bool, focused: Option<egui::Id>) {
        let done = match self.models.row_edit.as_ref().map(|e| e.typing) {
            None => return,
            Some(Some(id)) => focused != Some(id),
            Some(None) => !pointer_down,
        };
        if done {
            self.end_row_edit();
        }
    }

    /// One History line for the running row edit, if it changed anything.
    pub(crate) fn end_row_edit(&mut self) {
        if let Some(e) = self.models.row_edit.take()
            && e.moved
        {
            self.history.push(e.label.clone(), e.before);
            self.message = format!("{}. Ctrl+Z undoes it.", e.label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{LayoutState, Mode};
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_terrain::Heightmap;

    /// An editor in a folder of its own, as project/tests.rs makes one.
    fn editor(name: &str) -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_things_{}_{}_{}",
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
        a.set_mode(Mode::Model);
        a.terrain = Heightmap::flat(65, 65, 1.0);
        a
    }

    /// Place a pine tree at (x, z) and return its id.
    fn place(a: &mut EditorApp, x: f32, z: f32) -> u64 {
        let pine = a.scatter.library.by_key("builtin:pine_tree").unwrap().id.0;
        a.scatter.placements.extend([tf_scatter::Instance {
            id: 0,
            object: pine,
            x,
            z,
            sink: 0.0,
            yaw: 0.0,
            follow_slope: 0.0,
            scale: 1.0,
        }])[0]
    }

    /// Give the editor the practice person, rigged.
    fn rigged_person(a: &mut EditorApp) {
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
            ..Default::default()
        });
    }

    /// Apply one change to what is picked, the way a drag does.
    fn change(a: &mut EditorApp, c: Change) {
        let drag = a.things_drag_start();
        let before = a.models.doc.clone();
        let pivot = a.things_pivot().unwrap();
        a.apply_things_change(&drag, &before, pivot, c);
    }

    #[test]
    fn object_height_moves_sink() {
        let mut a = editor("sink");
        let id = place(&mut a, 20.0, 20.0);
        a.pick_thing(Some(Thing::Object(id)), false, false);
        change(&mut a, Change::Move(Vec3::Y));
        assert!((a.scatter.placements.get(id).unwrap().sink + 1.0).abs() < 1e-5);
        // On a slope, a sideways move keeps the sink (P2).
        let mut slope = Heightmap::flat(65, 65, 1.0);
        for x in 0..65 {
            for z in 0..65 {
                slope.set(x, z, x as f32 * 0.5);
            }
        }
        a.terrain = slope;
        let sink = a.scatter.placements.get(id).unwrap().sink;
        change(&mut a, Change::Move(Vec3::new(3.0, 0.0, 0.0)));
        let i = a.scatter.placements.get(id).unwrap();
        assert!((i.x - 23.0).abs() < 1e-4);
        assert!((i.sink - sink).abs() < 1e-5, "{} vs {sink}", i.sink);
    }

    #[test]
    fn object_turns_around_up_only() {
        let mut a = editor("yaw");
        let id = place(&mut a, 20.0, 20.0);
        let m = a.thing_moves(Thing::Object(id));
        assert!(!m.turns_freely);
        assert!(!m.resizes_per_axis);
        a.pick_thing(Some(Thing::Object(id)), false, false);
        change(
            &mut a,
            Change::Turn {
                axis: Vec3::Y,
                angle: 30f32.to_radians(),
            },
        );
        let yaw = a.scatter.placements.get(id).unwrap().yaw;
        assert!(
            (yaw.to_degrees() - 30.0).abs() < 1e-3,
            "{}",
            yaw.to_degrees()
        );
    }

    #[test]
    fn mixed_picks_show_what_all_can_do() {
        let mut a = editor("mixed");
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 1.0 });
        let model = a.models.doc.active.unwrap();
        let id = place(&mut a, 20.0, 20.0);
        a.pick_thing(Some(Thing::Model(model)), false, false);
        a.pick_thing(Some(Thing::Object(id)), true, false);
        assert_eq!(a.picked_things().len(), 2);
        assert_eq!(
            a.things_allowed(Tool::Turn),
            Some(Allowed {
                turn_axes: [false, true, false],
                turn_view: false,
                ..Default::default()
            })
        );
        assert_eq!(
            a.things_allowed(Tool::Resize),
            Some(Allowed {
                resize_all: true,
                ..Default::default()
            })
        );
    }

    #[test]
    fn world_resize_on_a_turned_model_is_even_only() {
        let mut a = editor("turned_resize");
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 1.0 });
        let id = a.models.doc.active.unwrap();
        a.pick_thing(Some(Thing::Model(id)), false, false);
        let every = Some(Allowed {
            resize_axes: true,
            resize_all: true,
            ..Default::default()
        });
        assert_eq!(a.things_allowed(Tool::Resize), every);
        a.models.doc.list.get_mut(id).unwrap().transform.rotation = Quat::from_rotation_y(0.5);
        assert_eq!(
            a.things_allowed(Tool::Resize),
            Some(Allowed {
                resize_all: true,
                ..Default::default()
            })
        );
        a.gizmo.space = Space::Local;
        assert_eq!(a.things_allowed(Tool::Resize), every);
    }

    /// One Inspector frame: a number box for the tree's x, as the object
    /// rows make it. `focus` puts the keyboard in the box.
    fn x_box_frame(
        a: &mut EditorApp,
        ctx: &egui::Context,
        id: u64,
        events: Vec<egui::Event>,
        focus: bool,
    ) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            a.finish_thing_row_drag(
                ui.input(|i| i.pointer.any_down()),
                ui.memory(|m| m.focused()),
            );
            let mut x = a.scatter.placements.get(id).unwrap().x;
            let r = ui.add(egui::DragValue::new(&mut x));
            a.thing_row_drag(&r, "Moved the tree", UndoPart::Objects);
            if r.changed() {
                a.scatter.placements.get_mut(id).unwrap().x = x;
            }
            if focus {
                ui.memory_mut(|m| m.request_focus(r.id));
            }
        });
        out.textures_delta.clear();
    }

    #[test]
    fn typing_a_number_is_one_history_line() {
        let mut a = editor("typing");
        let id = place(&mut a, 20.0, 20.0);
        let ctx = egui::Context::default();
        let steps = a.history.recent().count();
        let text = |t: &str| vec![egui::Event::Text(t.into())];
        x_box_frame(&mut a, &ctx, id, Vec::new(), true);
        x_box_frame(&mut a, &ctx, id, Vec::new(), false);
        // Each key changes the number: 20, then 203, then 2031.
        x_box_frame(&mut a, &ctx, id, text("3"), false);
        assert_eq!(a.scatter.placements.get(id).unwrap().x, 203.0);
        x_box_frame(&mut a, &ctx, id, text("1"), false);
        assert_eq!(a.scatter.placements.get(id).unwrap().x, 2031.0);
        assert_eq!(a.history.recent().count(), steps, "still typing");
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        x_box_frame(&mut a, &ctx, id, vec![enter], false);
        x_box_frame(&mut a, &ctx, id, Vec::new(), false);
        assert_eq!(a.history.recent().count(), steps + 1);
        assert_eq!(a.history.recent().next(), Some("Moved the tree"));
        a.undo();
        assert_eq!(a.scatter.placements.get(id).unwrap().x, 20.0);
    }

    #[test]
    fn group_turns_around_the_mean() {
        let mut a = editor("group");
        let p = place(&mut a, 20.0, 20.0);
        let q = place(&mut a, 22.0, 20.0);
        a.pick_thing(Some(Thing::Object(p)), false, false);
        a.pick_thing(Some(Thing::Object(q)), true, false);
        change(
            &mut a,
            Change::Turn {
                axis: Vec3::Y,
                angle: std::f32::consts::PI,
            },
        );
        let at = |id| a.scatter.placements.get(id).unwrap().position_2d();
        assert!(at(p).abs_diff_eq(tf_core::glam::Vec2::new(22.0, 20.0), 1e-3));
        assert!(at(q).abs_diff_eq(tf_core::glam::Vec2::new(20.0, 20.0), 1e-3));
    }

    #[test]
    fn object_pick_is_shared_and_one_step() {
        let mut a = editor("shared");
        let id = place(&mut a, 20.0, 20.0);
        let steps = a.history.recent().count();
        a.pick_thing(Some(Thing::Object(id)), false, true);
        assert_eq!(a.selection.ids(ItemKind::Object), vec![id]);
        assert_eq!(a.picked_things(), vec![Thing::Object(id)]);
        assert_eq!(a.history.recent().count(), steps + 1);
        a.undo();
        assert!(a.selection.items.is_empty());
        assert!(a.picked_things().is_empty());
    }

    #[test]
    fn bone_pick_is_alone() {
        let mut a = editor("bone_alone");
        rigged_person(&mut a);
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 1.0 });
        let model = a.models.doc.active.unwrap();
        let id = place(&mut a, 20.0, 20.0);
        a.pick_thing(Some(Thing::Model(model)), false, false);
        a.pick_thing(Some(Thing::Object(id)), true, false);
        a.pick_thing(Some(Thing::Bone(3)), false, false);
        assert_eq!(a.picked_things(), vec![Thing::Bone(3)]);
        assert_eq!(a.chars.selected_bone, Some(3));
        assert!(a.selection.items.is_empty());
        a.undo();
        let picked = a.picked_things();
        assert!(picked.contains(&Thing::Model(model)), "{picked:?}");
        assert!(picked.contains(&Thing::Object(id)), "{picked:?}");
        assert_eq!(a.chars.selected_bone, None);
    }

    #[test]
    fn character_place_drives_placement() {
        let mut a = editor("place");
        rigged_person(&mut a);
        assert_eq!(
            a.character_placement(),
            Mat4::from_translation(a.character_offset())
        );
        let place = CharacterPlace {
            position: Vec3::new(10.0, 2.0, 12.0),
            turn: 90.0,
            size: 2.0,
        };
        a.chars.doc.place = Some(place);
        let p = a.character_placement().transform_point3(Vec3::X);
        assert!(
            p.abs_diff_eq(place.position + Vec3::new(0.0, 0.0, -1.0) * 2.0, 1e-4),
            "{p}"
        );
        assert_eq!(
            a.default_place(),
            Place {
                position: place.position,
                turn: 90.0,
                size: 2.0,
            }
        );
    }

    #[test]
    fn turning_a_bone_changes_only_the_pose() {
        let mut a = editor("turn_bone");
        rigged_person(&mut a);
        let b = 3;
        let rest = a.chars.doc.skeleton().unwrap().bones[b].rest;
        let before = a.chars.doc.pose.clone().unwrap().local[b].rotation;
        a.pick_thing(Some(Thing::Bone(b)), false, false);
        a.tool = Tool::Turn;
        let rect = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let screen = a.model_screen(rect, 800.0 / 600.0);
        let steps = a.history.recent().count();
        // Pressed in a corner, away from the handles: a drag anywhere.
        a.model_drag_begin(Pos2::new(2.0, 2.0), &screen, 800.0 / 600.0);
        a.model_drag_apply(Change::Turn {
            axis: Vec3::X,
            angle: 30f32.to_radians(),
        });
        a.finish_model_drag();
        let after = a.chars.doc.pose.clone().unwrap().local[b].rotation;
        assert!(after.angle_between(before) > 0.1, "the bone turned");
        assert_eq!(a.chars.doc.skeleton().unwrap().bones[b].rest, rest);
        assert_eq!(a.history.recent().count(), steps + 1);
    }

    #[test]
    fn bone_drags_key_the_clip_being_edited() {
        let mut a = editor("clip_bone");
        rigged_person(&mut a);
        let skel = a.chars.doc.skeleton().unwrap().clone();
        a.chars.doc.character_mut().unwrap().clips =
            tf_anim::library::starter_clips(&skel, tf_anim::BodyType::TwoLegs);
        a.chars.doc.step = crate::characters::RigStep::Play;
        a.chars.clip = Some(0);
        a.chars.time = 0.5;
        assert!(a.edit_clip_index().is_some());
        let pose_before = a.chars.doc.pose.clone();
        let clip_before = a.chars.doc.character.as_ref().unwrap().clips[0].clone();
        let b = skel.find("LeftUpperArm").unwrap();
        a.pick_thing(Some(Thing::Bone(b)), false, false);
        let steps = a.history.recent().count();
        drag(
            &mut a,
            Tool::Turn,
            Change::Turn {
                axis: Vec3::X,
                angle: 30f32.to_radians(),
            },
        );
        assert_eq!(
            a.chars.doc.pose, pose_before,
            "the edited pose is unchanged"
        );
        let clip = &a.chars.doc.character.as_ref().unwrap().clips[0];
        assert_ne!(*clip, clip_before, "the clip got a key");
        let shown = clip.sample(&skel, &Pose::rest(&skel), a.key_time());
        let was = clip_before.sample(&skel, &Pose::rest(&skel), a.key_time());
        assert!(shown.local[b].rotation.angle_between(was.local[b].rotation) > 0.1);
        assert_eq!(a.history.recent().count(), steps + 1);
        assert!(a.message.contains("(keyed at"), "{}", a.message);
    }

    /// Drag what is picked by `c` with the tool `tool`, pressed away from
    /// the handles, as one drag in the 3D view.
    fn drag(a: &mut EditorApp, tool: Tool, c: Change) {
        a.tool = tool;
        let rect = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let screen = a.model_screen(rect, 800.0 / 600.0);
        a.model_drag_begin(Pos2::new(2.0, 2.0), &screen, 800.0 / 600.0);
        a.model_drag_apply(c);
        a.finish_model_drag();
    }

    /// The Place keys of `target`: (time, place) each.
    fn place_keys(a: &EditorApp, target: &Target) -> Vec<(f32, Place)> {
        match a.tl.seq.track_for(target, false).map(|t| &t.kind) {
            Some(TrackKind::Place { keys, .. }) => {
                keys.keys.iter().map(|k| (k.time, k.value)).collect()
            }
            _ => Vec::new(),
        }
    }

    #[test]
    fn animate_shows_its_tools() {
        assert_eq!(
            Mode::Animate.tools(),
            &[
                Tool::Look,
                Tool::Select,
                Tool::Move,
                Tool::Turn,
                Tool::Resize,
                Tool::Transform
            ]
        );
        assert!(Mode::Animate.panels().tool_shelf);
    }

    #[test]
    fn moving_the_character_in_animate_keys_it() {
        let mut a = editor("animate_move");
        rigged_person(&mut a);
        a.set_mode(Mode::Animate);
        assert!(a.tl.seq.tracks.is_empty());
        a.tl.play.time = 1.0;
        a.pick_thing(Some(Thing::Character), false, false);
        let home = a.character_home();
        let place = a.chars.doc.place;
        let steps = a.history.recent().count();
        drag(&mut a, Tool::Move, Change::Move(Vec3::new(2.0, 0.0, 0.0)));
        let name = format!("{}: position", a.character_name());
        assert_eq!(a.tl.seq.tracks.len(), 1);
        assert_eq!(a.tl.seq.tracks[0].name, name);
        let keys = place_keys(&a, &CHARACTER);
        assert_eq!(keys.len(), 1);
        assert!((keys[0].0 - 1.0).abs() < 1e-6);
        assert!(
            keys[0]
                .1
                .position
                .abs_diff_eq(home.position + Vec3::new(2.0, 0.0, 0.0), 1e-5)
        );
        assert_eq!(a.chars.doc.place, place, "the stored place is unchanged");
        assert_eq!(a.history.recent().count(), steps + 1);
        assert!(
            a.message.starts_with(&format!("Added {name}. ")),
            "{}",
            a.message
        );
        a.undo();
        assert!(a.tl.seq.tracks.is_empty());
    }

    #[test]
    fn resize_keys_size() {
        let mut a = editor("animate_resize");
        let id = place(&mut a, 20.0, 20.0);
        a.scatter.placements.get_mut(id).unwrap().scale = 1.5;
        a.set_mode(Mode::Animate);
        a.tl.play.time = 2.0;
        a.pick_thing(Some(Thing::Object(id)), false, false);
        drag(
            &mut a,
            Tool::Resize,
            Change::Resize {
                orientation: Quat::IDENTITY,
                factor: Vec3::splat(2.0),
            },
        );
        let keys = place_keys(&a, &Target::Object(id));
        assert_eq!(keys.len(), 1);
        assert!((keys[0].0 - 2.0).abs() < 1e-6);
        assert!((keys[0].1.size - 3.0).abs() < 1e-5, "{}", keys[0].1.size);
        assert_eq!(a.scatter.placements.get(id).unwrap().scale, 1.5);
    }

    #[test]
    fn a_second_drag_replaces_the_key() {
        let mut a = editor("animate_twice");
        let id = place(&mut a, 20.0, 20.0);
        a.set_mode(Mode::Animate);
        a.tl.play.time = 1.0;
        a.pick_thing(Some(Thing::Object(id)), false, false);
        drag(&mut a, Tool::Move, Change::Move(Vec3::X));
        drag(&mut a, Tool::Move, Change::Move(Vec3::X));
        let keys = place_keys(&a, &Target::Object(id));
        assert_eq!(keys.len(), 1);
        // The second drag starts where the first key put it.
        assert!((keys[0].1.position.x - 22.0).abs() < 1e-4, "{:?}", keys[0]);
    }

    #[test]
    fn ctrl_click_in_the_view_adds_one_thing_from_a_group() {
        let mut a = editor("ctrl_view");
        let cube = tf_model::Primitive::Cube { size: 2.0 };
        a.add_shape("Left", cube);
        let left = a.models.doc.active.unwrap();
        a.add_shape("Right", cube);
        let right = a.models.doc.active.unwrap();
        a.models
            .doc
            .list
            .get_mut(right)
            .unwrap()
            .transform
            .translation += Vec3::X * 6.0;
        a.models.touch();
        a.pick_thing(Some(Thing::Model(left)), false, false);
        a.pick_thing(Some(Thing::Model(right)), true, false);
        a.group_picked();
        a.pick_nothing();
        let at = a.models.doc.list.get(right).unwrap().transform.translation + Vec3::Y;
        a.camera.yaw = 0.0;
        a.camera.pitch = 0.0;
        a.camera.position = at - a.camera.forward() * 12.0;
        let rect = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let click = a.model_screen(rect, 800.0 / 600.0).project(at).unwrap();
        a.click_pick(click, rect, 800.0 / 600.0, false, true);
        assert_eq!(
            a.picked_things(),
            vec![Thing::Model(right)],
            "just the one, not its group"
        );
        a.click_pick(click, rect, 800.0 / 600.0, false, true);
        assert!(
            a.picked_things().is_empty(),
            "Ctrl+click again takes it out"
        );
        a.click_pick(click, rect, 800.0 / 600.0, true, false);
        assert_eq!(
            a.picked_things().len(),
            2,
            "Shift+click still takes the group"
        );
    }

    #[test]
    fn models_are_not_picked_in_animate() {
        let mut a = editor("animate_models");
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 2.0 });
        let id = a.models.doc.active.unwrap();
        let at = a.models.doc.list.get(id).unwrap().transform.translation + Vec3::Y;
        a.pick_nothing();
        a.set_mode(Mode::Animate);
        a.camera.yaw = 0.0;
        a.camera.pitch = 0.0;
        a.camera.position = at - a.camera.forward() * 10.0;
        let rect = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let click = a.model_screen(rect, 800.0 / 600.0).project(at).unwrap();
        a.click_pick(click, rect, 800.0 / 600.0, false, false);
        assert_eq!(a.message, "Models don't move on the Timeline yet.");
        assert!(a.picked_things().is_empty());
    }

    #[test]
    fn turning_a_bone_in_animate_keys_the_pose() {
        let mut a = editor("animate_bone");
        rigged_person(&mut a);
        a.set_mode(Mode::Animate);
        a.tl.play.time = 1.0;
        let skel = a.chars.doc.skeleton().unwrap().clone();
        let b = skel.find("LeftUpperArm").unwrap();
        a.pick_thing(Some(Thing::Character), false, false);
        a.pick_thing(Some(Thing::Bone(b)), false, false);
        assert_eq!(a.picked_things(), vec![Thing::Bone(b)]);
        let edited = a.chars.doc.pose.clone();
        let steps = a.history.recent().count();
        let turn = Change::Turn {
            axis: Vec3::X,
            angle: 30f32.to_radians(),
        };
        drag(&mut a, Tool::Turn, turn);
        let name = format!("{}: pose", a.character_name());
        let track = a.tl.seq.pose_track_for(&CHARACTER).expect("a Pose track");
        assert_eq!(track.name, name);
        assert_eq!(track.key_times(), vec![1.0]);
        assert_eq!(a.chars.doc.pose, edited, "the edited pose is unchanged");
        assert_eq!(a.history.recent().count(), steps + 1);
        assert!(
            a.message.starts_with(&format!("Added {name}. ")),
            "{}",
            a.message
        );
        // At the play head the view shows the turned bone.
        let mut want = edited.clone().unwrap();
        change_bone(&skel, &mut want, b, a.character_placement(), turn);
        a.show_timeline_at(1.0);
        let shown = a
            .chars
            .timeline
            .as_ref()
            .and_then(|t| t.pose.clone())
            .unwrap();
        assert!(
            shown.local[b]
                .rotation
                .abs_diff_eq(want.local[b].rotation, 1e-5)
        );
        assert!(
            shown.local[b]
                .rotation
                .angle_between(edited.unwrap().local[b].rotation)
                > 0.4
        );
        a.undo();
        assert!(a.tl.seq.pose_track_for(&CHARACTER).is_none());
    }

    #[test]
    fn clips_win_over_pose_keys() {
        let mut a = editor("clips_win");
        rigged_person(&mut a);
        let skel = a.chars.doc.skeleton().unwrap().clone();
        a.chars.doc.character_mut().unwrap().clips =
            tf_anim::library::starter_clips(&skel, tf_anim::BodyType::TwoLegs);
        a.set_mode(Mode::Animate);
        let wave = a
            .chars
            .doc
            .character
            .as_ref()
            .unwrap()
            .clips
            .iter()
            .find(|c| c.name.starts_with("Wave"))
            .expect("a wave clip")
            .clone();
        let track = wave
            .tracks
            .iter()
            .find(|t| !t.rotation.is_empty() && skel.find(&t.bone).is_some())
            .expect("the wave turns a bone");
        let b = skel.find(&track.bone).unwrap();
        // A Pose key turns that bone far round.
        let mut posed = a.chars.doc.pose.clone().unwrap();
        posed.local[b].rotation = Quat::from_rotation_z(1.5) * posed.local[b].rotation;
        let mut keys = Channel::default();
        keys.set(0.0, PoseKey::from_pose(&skel, &posed), Ease::Steady);
        a.tl.seq.add_track(
            "Person: pose",
            TrackKind::Pose {
                target: CHARACTER,
                keys,
            },
        );
        a.tl.seq.add_track(
            "Person: clips",
            TrackKind::Clips {
                target: CHARACTER,
                strips: vec![tf_timeline::Strip::new(&wave.name, 0.0, wave.length, false)],
            },
        );
        let t = wave.length * 0.4;
        a.show_timeline_at(t);
        let shown = a
            .chars
            .timeline
            .as_ref()
            .and_then(|s| s.pose.clone())
            .unwrap();
        let clip = wave.sample(&skel, &posed, t);
        assert!(
            shown.local[b]
                .rotation
                .abs_diff_eq(clip.local[b].rotation, 1e-5),
            "the clip's turn is shown"
        );
        assert!(
            shown.local[b]
                .rotation
                .angle_between(posed.local[b].rotation)
                > 1e-3
        );
    }

    #[test]
    fn edit_shape_on_an_object_says_why() {
        let mut a = editor("edit_shape");
        let id = place(&mut a, 20.0, 20.0);
        a.pick_thing(Some(Thing::Object(id)), false, false);
        a.toggle_edit_shape();
        assert_eq!(
            a.message,
            "Edit shape works on models. Use Make an editable copy first."
        );
        assert!(!a.models.doc.editing);
    }
}
