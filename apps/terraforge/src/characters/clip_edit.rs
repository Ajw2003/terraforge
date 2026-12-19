//! Editing clips in Characters mode: keying the pose, key shapes, copy and
//! paste, posing helpers (reach or turn, pins, copy a side), layers, loop
//! and travel tools, foot lock, mirroring and copying clips from another
//! character. The maths lives in `tf_anim`; this is the editor side.
//!
//! Every change is one History line. Changes that rewrite a whole clip
//! (smoothing, closing a loop, retargeting...) show as a preview first.

use super::{CharacterDoc, Preview, RigStep};
use crate::app::EditorApp;
use crate::help::Note;
use crate::history::Snapshot;
use crate::settings::Detail;
use crate::ui_kit::{Kind, Sections};
use eframe::egui::{self, RichText};
use tf_anim::bake::{self, EXPORT_FPS};
use tf_anim::ik;
use tf_anim::keys::{self, Channel, CopiedKeys, KeySel, Part};
use tf_anim::motion::{self, RootMotion};
use tf_anim::posing::{self, ClipPin, CopiedPose, Pin};
use tf_anim::retarget::{self, BoneMap, RetargetOptions};
use tf_anim::skeleton::Side;
use tf_anim::{Character, Clip, Interpolation, Layer, LayerBlend, Pose, Skeleton};

/// Keys snap to whole frames at this rate, the same as the Unity export.
pub const FPS: f32 = EXPORT_FPS;

/// "1 key", "3 keys".
pub(super) fn keys_word(n: usize) -> String {
    crate::modeling::plural(n, "key")
}

/// Characters mode keys, shown in the Keys section of the Inspector. They
/// follow Eden's Blender keymap (Industry Compatible, with Adobe Animate's
/// F5 and F6): see blender-plugin-controls.md in the project notes.
const CLIP_KEYS: &[(&str, &str)] = &[
    ("F6 or S", "Key the picked bone, or the whole pose"),
    ("Shift+W / E / R", "Key only the position, turn or size"),
    ("Alt+S", "Remove the keys at the play head"),
    ("F5 / Shift+F5", "Add a frame here / take this frame out"),
    (
        "Ctrl+C / Ctrl+V",
        "Copy and paste keys, or the pose if no keys are picked",
    ),
    ("Ctrl+Shift+V", "Paste mirrored, left onto right"),
    (
        "Alt+W / E / R",
        "Put the position, turn or size back to rest",
    ),
    ("Up / Down", "Pick the bone above or below"),
    ("Ctrl+A / Ctrl+Shift+A", "Pick every key / no keys"),
    (
        "K   [   ]",
        "Pick the keys at, before or after the play head",
    ),
    ("Delete", "Remove the picked keys"),
    ("Ctrl+D", "Copy the picked keys to just after the last one"),
    (", .   Left / Right", "One frame back or on"),
    (
        "Ctrl+Left / Right",
        "Jump to the start or end (also Home, End)",
    ),
    ("Space", "Play or pause"),
];

/// What a key press does in Characters mode. See `clip_shortcuts`.
#[derive(Clone, Copy, Debug)]
enum ClipKey {
    Copy,
    Duplicate,
    /// True pastes mirrored.
    Paste(bool),
    Delete,
    /// None keys every part; Some keys only that part.
    Key(Option<Part>),
    DeleteHere,
    InsertFrame,
    RemoveFrame,
    PickAll,
    PickNone,
    /// Keys at (0), before (-1) or after (1) the play head.
    PickColumn(i32),
    Clear(Part),
    /// True picks the bone above (the parent).
    PickBone(bool),
    Frame(i32),
    Start,
    End,
}
/// What the bottom panel shows for a clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetView {
    /// One row of diamonds per bone.
    #[default]
    Keys,
    /// The numbers of the picked bone over time, as lines.
    Curves,
}

/// A character file that clips can be copied from.
pub struct RetargetSource {
    pub name: String,
    pub character: Character,
    pub map: BoneMap,
    pub options: RetargetOptions,
}

/// A drag in the keys or curves panel. The clip is rebuilt from `clip`
/// every frame, so the drag is exact, and becomes one History line.
pub struct KeyDrag {
    pub before: CharacterDoc,
    pub clip: Clip,
    pub what: KeyDragWhat,
    pub moved: bool,
}

pub enum KeyDragWhat {
    /// Slide the picked keys in time. `from` is where the press began.
    Move { keys: Vec<KeySel>, from: f32 },
    /// Change one curve key's value.
    Value {
        channel: Channel,
        time: f32,
        value: f32,
        /// Screen points per unit (metre, degree, times).
        per_unit: f32,
    },
}

/// Clip editing state that is not undone: what is picked and tool settings.
pub struct AnimEdit {
    pub view: SheetView,
    /// The picked keys (diamonds) in the clip being edited.
    pub picked: Vec<KeySel>,
    /// Keys go into this layer; None for the clip itself.
    pub layer: Option<usize>,
    /// Hands and feet reach where you drag them (the arm or leg follows).
    /// Off: every bone turns on its own.
    pub reach: bool,
    /// Hands and feet held in place while you pose.
    pub pins: Vec<Pin>,
    /// Faint copies of the skeleton a little before and after the play head.
    pub onion: bool,
    pub onion_count: u32,
    pub onion_gap: u32,
    pub copied: Option<CopiedKeys>,
    /// Bones copied with Ctrl+C when no keys are picked. Only one of this
    /// and `copied` is kept, so Ctrl+V pastes what was copied last.
    pub copied_pose: Option<CopiedPose>,
    pub key_drag: Option<KeyDrag>,
    /// Where a box drawn in the keys panel began: (seconds, screen y).
    pub box_from: Option<(f32, f32)>,
    /// Which part the curves panel shows, and which curve is picked.
    pub part: Part,
    pub curve: Option<Channel>,
    pub smooth: f32,
    pub travel_speed: f32,
    pub close_blend: f32,
    pub trim: (f32, f32),
    pub lock_length: f32,
    pub lock_blend: f32,
    pub new_layer: String,
    pub rename: String,
    pub source: Option<RetargetSource>,
}

impl Default for AnimEdit {
    fn default() -> Self {
        Self {
            view: SheetView::Keys,
            picked: Vec::new(),
            layer: None,
            reach: true,
            pins: Vec::new(),
            onion: false,
            onion_count: 2,
            onion_gap: 4,
            copied: None,
            copied_pose: None,
            key_drag: None,
            box_from: None,
            part: Part::Turn,
            curve: None,
            smooth: 0.5,
            travel_speed: 1.2,
            close_blend: 0.25,
            trim: (0.0, 1.0),
            lock_length: 0.3,
            lock_blend: 0.1,
            new_layer: String::new(),
            rename: String::new(),
            source: None,
        }
    }
}

/// "1.23 s"
fn secs(t: f32) -> String {
    format!("{t:.2} s")
}

/// The bones a pin bends, plus the pinned bone.
fn pinned_bones(skel: &Skeleton, pins: &[Pin]) -> Vec<usize> {
    pins.iter()
        .flat_map(|p| posing::pinned_chain(skel, p.bone))
        .collect()
}

/// Hands and feet: the bones that can reach and be pinned.
pub fn is_hand_or_foot(skel: &Skeleton, bone: usize) -> bool {
    let b = &skel.bones[bone];
    let named = matches!(
        b.unity.as_deref(),
        Some("LeftHand" | "RightHand" | "LeftFoot" | "RightFoot")
    ) || b.name.ends_with("Foot");
    named && ik::chain_to(skel, bone, 3).len() == 3
}

impl EditorApp {
    // ---- Shared helpers ---------------------------------------------------------

    /// The clip being edited: the picked clip on the Play step, while no
    /// preview shows.
    pub fn edit_clip_index(&self) -> Option<usize> {
        if self.chars.doc.step != RigStep::Play || self.chars.preview.is_some() {
            return None;
        }
        let i = self.chars.clip?;
        (self.chars.doc.character.as_ref()?.clips.len() > i).then_some(i)
    }

    pub fn edit_clip(&self) -> Option<&Clip> {
        let i = self.edit_clip_index()?;
        self.chars.doc.character.as_ref()?.clips.get(i)
    }

    pub(super) fn edit_clip_mut(&mut self) -> Option<&mut Clip> {
        let i = self.edit_clip_index()?;
        self.chars.doc.character_mut()?.clips.get_mut(i)
    }

    /// The play head, snapped to a whole frame: where keys go.
    pub fn key_time(&self) -> f32 {
        keys::snap(self.chars.time, FPS)
    }

    /// The layer keys go into, if it still exists.
    pub fn key_layer(&self) -> Option<usize> {
        let n = self.edit_clip().map_or(0, |c| c.layers.len());
        self.chars.anim.layer.filter(|l| *l < n)
    }

    /// Change the edited clip as one History line. False if no clip is edited.
    pub fn clip_change(
        &mut self,
        label: impl Into<String>,
        change: impl FnOnce(&mut Clip, &Skeleton),
    ) -> bool {
        let (Some(i), Some(skel)) = (self.edit_clip_index(), self.chars.doc.skeleton().cloned())
        else {
            return false;
        };
        self.character_change(label, |d| {
            if let Some(c) = d.character_mut().and_then(|c| c.clips.get_mut(i)) {
                change(c, &skel);
            }
        });
        true
    }

    /// Show a changed (or new) clip before it is kept.
    pub fn preview_clip(&mut self, label: impl Into<String>, index: Option<usize>, clip: Clip) {
        self.chars.preview = Some(Preview::Clip {
            label: label.into(),
            index,
            clip,
        });
        self.chars.playing = !self.settings.reduce_motion;
        self.message = if self.chars.playing {
            "The preview plays in the view. Enter keeps it, Esc closes it.".into()
        } else {
            "Press Play (Space) to watch the preview. Enter keeps it, Esc closes it.".into()
        };
    }

    /// Put a posed result where it belongs, with no History line (the
    /// caller makes one): into the clip at the play head as keys for
    /// `bones`, or into the pose when no clip is edited. Pins hold first.
    pub(crate) fn set_shown_pose(&mut self, mut pose: Pose, bones: &[usize]) {
        let Some(skel) = self.chars.doc.skeleton().cloned() else {
            return;
        };
        let pins = self.chars.anim.pins.clone();
        posing::hold_pins(&mut pose, &skel, &pins);
        let mut bones = bones.to_vec();
        bones.extend(pinned_bones(&skel, &pins));
        bones.sort_unstable();
        bones.dedup();
        let (time, layer) = (self.key_time(), self.key_layer());
        if let Some(clip) = self.edit_clip_mut() {
            keys::key_pose(clip, layer, &skel, &pose, time, &bones);
            if let Some(b) = bones.first()
                && let Some(name) = skel.bones.get(*b).map(|b| b.name.clone())
            {
                // Show the key just made as picked.
                self.chars.anim.picked = vec![KeySel::new(&name, time)];
            }
        } else {
            self.chars.doc.pose = Some(pose);
        }
    }

    /// `set_shown_pose` as one History line.
    pub(crate) fn pose_change(&mut self, label: impl Into<String>, pose: Pose, bones: &[usize]) {
        let label = label.into();
        let label = match self.edit_clip_index() {
            Some(_) => format!("{label} (keyed at {})", secs(self.key_time())),
            None => label,
        };
        let before = self.chars.doc.clone();
        self.set_shown_pose(pose, bones);
        self.history
            .push(label.clone(), Snapshot::characters(before));
        self.chars.touched();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    // ---- Keyboard ---------------------------------------------------------------

    /// Keys in Characters mode once the character has a skeleton, in
    /// Eden's Blender keymap (see `CLIP_KEYS`). Posing keys (copy and paste
    /// a pose, put bones back to rest, pick the bone above or below) work
    /// with or without a clip; the rest need a clip picked. Returns true
    /// when it took the keys, so the scene's own keys do not run too.
    pub fn clip_shortcuts(&mut self, ctx: &egui::Context) -> bool {
        if ctx.egui_wants_keyboard_input() || self.chars.doc.skeleton().is_none() {
            return false;
        }
        if ctx.input(|i| i.pointer.secondary_down()) {
            return true; // flying with W A S D
        }
        use egui::{Key, Modifiers};
        let ctrl_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let actions = ctx.input_mut(|i| {
            let mut out = Vec::new();
            if i.events.iter().any(|e| matches!(e, egui::Event::Copy)) {
                out.push(ClipKey::Copy);
            }
            for e in &i.events {
                match e {
                    egui::Event::Key {
                        key: Key::V,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.command => out.push(ClipKey::Paste(modifiers.shift)),
                    egui::Event::Paste(_) => out.push(ClipKey::Paste(false)),
                    _ => {}
                }
            }
            // Keys with Ctrl, Alt or Shift first, so Alt+S is not also read as S.
            let list = [
                (ctrl_shift, Key::A, ClipKey::PickNone),
                (Modifiers::COMMAND, Key::A, ClipKey::PickAll),
                (Modifiers::COMMAND, Key::D, ClipKey::Duplicate),
                (Modifiers::COMMAND, Key::ArrowLeft, ClipKey::Start),
                (Modifiers::COMMAND, Key::ArrowRight, ClipKey::End),
                (Modifiers::ALT, Key::S, ClipKey::DeleteHere),
                (Modifiers::ALT, Key::W, ClipKey::Clear(Part::Position)),
                (Modifiers::ALT, Key::E, ClipKey::Clear(Part::Turn)),
                (Modifiers::ALT, Key::R, ClipKey::Clear(Part::Size)),
                (Modifiers::SHIFT, Key::W, ClipKey::Key(Some(Part::Position))),
                (Modifiers::SHIFT, Key::E, ClipKey::Key(Some(Part::Turn))),
                (Modifiers::SHIFT, Key::R, ClipKey::Key(Some(Part::Size))),
                (Modifiers::SHIFT, Key::F5, ClipKey::RemoveFrame),
                (Modifiers::NONE, Key::F5, ClipKey::InsertFrame),
                (Modifiers::NONE, Key::F6, ClipKey::Key(None)),
                (Modifiers::NONE, Key::S, ClipKey::Key(None)),
                (Modifiers::NONE, Key::K, ClipKey::PickColumn(0)),
                (Modifiers::NONE, Key::OpenBracket, ClipKey::PickColumn(-1)),
                (Modifiers::NONE, Key::CloseBracket, ClipKey::PickColumn(1)),
                (Modifiers::NONE, Key::Delete, ClipKey::Delete),
                (Modifiers::NONE, Key::Backspace, ClipKey::Delete),
                (Modifiers::NONE, Key::ArrowUp, ClipKey::PickBone(true)),
                (Modifiers::NONE, Key::ArrowDown, ClipKey::PickBone(false)),
                (Modifiers::NONE, Key::ArrowLeft, ClipKey::Frame(-1)),
                (Modifiers::NONE, Key::Comma, ClipKey::Frame(-1)),
                (Modifiers::NONE, Key::ArrowRight, ClipKey::Frame(1)),
                (Modifiers::NONE, Key::Period, ClipKey::Frame(1)),
                (Modifiers::NONE, Key::Home, ClipKey::Start),
                (Modifiers::NONE, Key::End, ClipKey::End),
            ];
            for (m, k, a) in list {
                if i.consume_key(m, k) {
                    out.push(a);
                }
            }
            out
        });
        for a in actions {
            self.clip_key(a);
        }
        true
    }

    fn clip_key(&mut self, a: ClipKey) {
        let Some(skel) = self.chars.doc.skeleton().cloned() else {
            return;
        };
        let bone = self.chars.selected_bone;
        let bone_name = |b: usize| skel.bones[b].label.to_lowercase();
        // Keys that work on the pose, with or without a clip.
        match a {
            ClipKey::Copy if self.chars.anim.picked.is_empty() => {
                let Some(pose) = self.chars.view_pose() else {
                    return;
                };
                let bones: Vec<usize> = match bone {
                    Some(b) => vec![b],
                    None => (0..skel.len()).collect(),
                };
                self.chars.anim.copied_pose = Some(posing::copy_pose(&pose, &skel, &bones));
                self.chars.anim.copied = None;
                self.message = match bone {
                    Some(b) => format!(
                        "Copied the pose of the {}. Ctrl+V pastes it, Ctrl+Shift+V onto the other side.",
                        bone_name(b)
                    ),
                    None => {
                        "Copied the whole pose. Ctrl+V pastes it, Ctrl+Shift+V mirrored.".into()
                    }
                };
                return;
            }
            ClipKey::Paste(mirrored) if self.chars.anim.copied_pose.is_some() => {
                let (Some(copied), Some(mut pose)) =
                    (self.chars.anim.copied_pose.clone(), self.chars.view_pose())
                else {
                    return;
                };
                let mut changed = posing::paste_pose(&mut pose, &skel, &copied, mirrored);
                // A whole pose keys only the bones that are posed or already
                // keyed, not every bone at rest.
                if changed.len() > 1
                    && let Some(clip) = self.edit_clip()
                {
                    let worth = keys::bones_to_key(clip, self.key_layer(), &skel, &pose);
                    changed.retain(|b| worth.contains(b));
                }
                if changed.is_empty() {
                    self.message = "None of the copied bones are in this skeleton.".into();
                    return;
                }
                let what = if mirrored {
                    "Pasted the pose mirrored"
                } else {
                    "Pasted the pose"
                };
                self.pose_change(what, pose, &changed);
                return;
            }
            ClipKey::Clear(part) => {
                let Some(mut pose) = self.chars.view_pose() else {
                    return;
                };
                let bones: Vec<usize> = match bone {
                    Some(b) => vec![b],
                    None => (0..skel.len()).collect(),
                };
                posing::clear_part(&mut pose, &skel, &bones, part);
                let what = match part {
                    Part::Position => "position",
                    Part::Turn => "turn",
                    Part::Size => "size",
                };
                let whose = match bone {
                    Some(b) => format!("the {}", bone_name(b)),
                    None => "every bone".to_string(),
                };
                self.pose_change(format!("Put back the {what} of {whose}"), pose, &bones);
                return;
            }
            ClipKey::PickBone(up) => {
                let next = match (bone, up) {
                    (Some(b), true) => skel.bones[b].parent,
                    (Some(b), false) => skel.bones.iter().position(|x| x.parent == Some(b)),
                    (None, _) => skel.bones.iter().position(|x| x.parent.is_none()),
                };
                match next {
                    Some(n) => {
                        self.chars.selected_bone = Some(n);
                        self.message = format!("Picked the {}.", bone_name(n));
                    }
                    None => {
                        self.message = if up {
                            "That bone has nothing above it.".into()
                        } else {
                            "That bone has nothing below it.".into()
                        }
                    }
                }
                return;
            }
            _ => {}
        }
        // The rest need a clip.
        let Some(clip) = self.edit_clip().cloned() else {
            if !matches!(a, ClipKey::Frame(_) | ClipKey::Start | ClipKey::End) {
                self.message = "Pick a clip in the Inspector first; keys go into a clip.".into();
            }
            return;
        };
        let layer = self.key_layer();
        let time = self.key_time();
        let frame = 1.0 / FPS;
        match a {
            ClipKey::Copy => self.copy_keys(),
            ClipKey::Duplicate => self.duplicate_keys(),
            ClipKey::Paste(mirrored) => self.paste_keys(mirrored),
            ClipKey::Delete => {
                if self.chars.anim.picked.is_empty() {
                    self.message =
                        "Pick some keys first: click a diamond, or press Ctrl+A for all.".into();
                } else {
                    self.delete_picked_keys();
                }
            }
            ClipKey::Key(part) => {
                let Some(pose) = self.chars.view_pose() else {
                    return;
                };
                let bones = match bone {
                    Some(b) => vec![b],
                    None => keys::bones_to_key(&clip, layer, &skel, &pose),
                };
                let whose = match bone {
                    Some(b) => format!("the {}", bone_name(b)),
                    None => "the whole pose".to_string(),
                };
                match part {
                    None => self.pose_change(format!("Keyed {whose}"), pose, &bones),
                    Some(part) => {
                        let what = part.label().to_lowercase();
                        self.clip_change(
                            format!("Keyed the {what} of {whose} at {}", secs(time)),
                            |c, s| {
                                keys::key_part(c, layer, s, &pose, time, &bones, part);
                            },
                        );
                    }
                }
            }
            ClipKey::DeleteHere => {
                let names = bone.map(|b| vec![skel.bones[b].name.clone()]);
                let here = keys::keys_at(&clip, layer, time, names.as_deref());
                if here.is_empty() {
                    self.message = format!("There are no keys at {} to remove.", secs(time));
                    return;
                }
                let label = match bone {
                    Some(b) => format!("Removed the {} key at {}", bone_name(b), secs(time)),
                    None => format!("Removed {} at {}", keys_word(here.len()), secs(time)),
                };
                self.clip_change(label, |c, _| {
                    keys::delete_keys(c, layer, &here);
                });
                self.chars.anim.picked.clear();
            }
            ClipKey::InsertFrame => {
                self.clip_change(format!("Added a frame after {}", secs(time)), |c, _| {
                    keys::insert_time(c, time, frame);
                });
            }
            ClipKey::RemoveFrame => {
                if clip.length <= frame + keys::SAME_TIME {
                    self.message = "The clip is only one frame long.".into();
                    return;
                }
                self.clip_change(format!("Took out the frame at {}", secs(time)), |c, _| {
                    keys::remove_time(c, time, frame);
                });
                self.chars.anim.picked.clear();
                if let Some(c) = self.edit_clip() {
                    self.chars.time = self.chars.time.min(c.length);
                }
            }
            ClipKey::PickAll => {
                self.chars.anim.picked = keys::all_keys(&clip, layer);
                self.message = format!(
                    "Picked all {} keys. Ctrl+Shift+A picks none.",
                    self.chars.anim.picked.len()
                );
            }
            ClipKey::PickNone => {
                self.chars.anim.picked.clear();
                self.message = "Picked no keys.".into();
            }
            ClipKey::PickColumn(side) => {
                let all = keys::all_keys(&clip, layer);
                self.chars.anim.picked = all
                    .into_iter()
                    .filter(|k| match side {
                        0 => (k.time - time).abs() < keys::SAME_TIME,
                        s if s < 0 => k.time < time - keys::SAME_TIME,
                        _ => k.time > time + keys::SAME_TIME,
                    })
                    .collect();
                let n = self.chars.anim.picked.len();
                let place = match side {
                    0 => "at",
                    s if s < 0 => "before",
                    _ => "after",
                };
                self.message = format!("Picked {n} keys {place} the play head.");
            }
            ClipKey::Frame(step) => {
                let t = time + step as f32 * frame;
                self.chars.time = keys::snap(t.clamp(0.0, clip.length), FPS);
                self.chars.playing = false;
            }
            ClipKey::Start => {
                self.chars.time = 0.0;
                self.chars.playing = false;
            }
            ClipKey::End => {
                self.chars.time = clip.length;
                self.chars.playing = false;
            }
            ClipKey::Clear(_) | ClipKey::PickBone(_) => {}
        }
    }

    pub fn copy_keys(&mut self) {
        let Some(clip) = self.edit_clip() else { return };
        if self.chars.anim.picked.is_empty() {
            self.message =
                "Pick some keys first: click a diamond, or draw a box around some.".into();
            return;
        }
        let copied = keys::copy_keys(clip, self.key_layer(), &self.chars.anim.picked);
        self.message = format!(
            "Copied {}. Move the play head and press Ctrl+V to paste them there.",
            keys_word(copied.count())
        );
        self.chars.anim.copied = Some(copied);
        self.chars.anim.copied_pose = None;
    }

    /// Ctrl+D: the picked keys copied to one frame after the last picked key.
    pub fn duplicate_keys(&mut self) {
        let Some(clip) = self.edit_clip() else { return };
        if self.chars.anim.picked.is_empty() {
            self.message = "Pick some keys first, then press Ctrl+D to copy them.".into();
            return;
        }
        let layer = self.key_layer();
        let copied = keys::copy_keys(clip, layer, &self.chars.anim.picked);
        let last = self
            .chars
            .anim
            .picked
            .iter()
            .map(|k| k.time)
            .fold(0.0, f32::max);
        let at = keys::snap(last + 1.0 / FPS, FPS);
        let mut picked = Vec::new();
        self.clip_change(
            format!("Copied {} to {}", keys_word(copied.count()), secs(at)),
            |clip, _| {
                picked = keys::paste_keys(clip, layer, &copied, at, None);
            },
        );
        self.chars.anim.picked = picked;
    }

    pub fn paste_keys(&mut self, mirrored: bool) {
        let Some(copied) = self.chars.anim.copied.clone() else {
            self.message = "Nothing is copied yet. Pick keys and press Ctrl+C first.".into();
            return;
        };
        let (at, layer) = (self.key_time(), self.key_layer());
        let what = if mirrored {
            "Pasted keys mirrored"
        } else {
            "Pasted keys"
        };
        let mut picked = Vec::new();
        self.clip_change(format!("{what} at {}", secs(at)), |clip, skel| {
            picked = keys::paste_keys(clip, layer, &copied, at, mirrored.then_some(skel));
        });
        self.chars.anim.picked = picked;
    }

    pub fn delete_picked_keys(&mut self) {
        let picked = std::mem::take(&mut self.chars.anim.picked);
        let layer = self.key_layer();
        let mut n = 0;
        self.clip_change(format!("Deleted {}", keys_word(picked.len())), |clip, _| {
            n = keys::delete_keys(clip, layer, &picked);
        });
        if n == 0 {
            self.message = "Those keys were already gone.".into();
        }
    }

    // ---- Inspector --------------------------------------------------------------

    /// The clip list's buttons: new, copy, rename, delete.
    pub(super) fn clip_list_tools(&mut self, ui: &mut egui::Ui) {
        let Some(ch) = self.chars.doc.character.clone() else {
            return;
        };
        let Some(skel) = ch.skeleton.clone() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("New clip from the pose")
                .note(
                    "Makes a 1 second clip with the current pose keyed at 0 s. Pose bones at other times to add keys.",
                )
                .clicked()
            {
                let pose = self
                    .chars
                    .doc
                    .pose
                    .clone()
                    .filter(|p| p.local.len() == skel.len())
                    .unwrap_or_else(|| Pose::rest(&skel));
                let name = unique_name(&ch.clips, "New clip");
                let mut clip = Clip {
                    name: name.clone(),
                    length: 1.0,
                    looping: false,
                    tracks: Vec::new(),
                    layers: Vec::new(),
                };
                let all: Vec<usize> = (0..skel.len()).collect();
                keys::key_pose(&mut clip, None, &skel, &pose, 0.0, &all);
                let mut index = 0;
                self.character_change(format!("Made the clip {name}"), |d| {
                    if let Some(c) = d.character_mut() {
                        c.clips.push(clip);
                        index = c.clips.len() - 1;
                    }
                });
                self.chars.clip = Some(index);
                self.chars.time = 0.0;
                self.chars.playing = false;
            }
            // `ch` was read before the buttons above. New clip from the pose
            // adds a clip in this frame and picks it, so read the clip from
            // the character as it is now, not from `ch`.
            let Some(i) = self.edit_clip_index() else { return };
            let Some(clip) = self.edit_clip().cloned() else {
                return;
            };
            if ui
                .button("Copy this clip")
                .note("Adds a copy to change, so the original stays as it is.")
                .clicked()
            {
                let mut copy = clip.clone();
                copy.name = unique_name(&ch.clips, &format!("{} copy", clip.name));
                let name = copy.name.clone();
                self.character_change(format!("Copied the clip as {name}"), |d| {
                    if let Some(c) = d.character_mut() {
                        c.clips.insert(i + 1, copy);
                    }
                });
                self.chars.clip = Some(i + 1);
            }
            if ui
                .button("Delete this clip")
                .note("Removes the clip. Ctrl+Z brings it back.")
                .clicked()
            {
                let name = clip.name.clone();
                self.character_change(format!("Deleted the clip {name}"), |d| {
                    if let Some(c) = d.character_mut() {
                        c.clips.remove(i);
                    }
                });
                self.chars.clip = None;
                self.chars.playing = false;
                self.chars.anim.picked.clear();
            }
        });
        // Read the clip as it is now: a button above may have added one.
        let Some(name) = self.edit_clip().map(|c| c.name.clone()) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("Name");
            if self.chars.anim.rename.is_empty() {
                self.chars.anim.rename = name.clone();
            }
            let r = ui
                .add(egui::TextEdit::singleline(&mut self.chars.anim.rename).desired_width(150.0));
            let new = self.chars.anim.rename.trim().to_string();
            if r.lost_focus() && !new.is_empty() && new != name {
                self.clip_change(format!("Renamed {name} to {new}"), |c, _| c.name = new);
            }
            if !r.has_focus() {
                self.chars.anim.rename.clear();
            }
        });
    }

    /// Everything below the play controls when a clip is picked.
    pub(super) fn clip_tools(&mut self, ui: &mut egui::Ui) {
        let (Some(i), Some(ch)) = (self.edit_clip_index(), self.chars.doc.character.clone()) else {
            return;
        };
        let Some(skel) = ch.skeleton.clone() else {
            return;
        };
        let clip = ch.clips[i].clone();
        let full = self.settings.detail == Detail::Full;

        let sections = Sections::new("clip_tools").first_open("keys");
        let summary = format!("Keys at {}", secs(self.key_time()));
        sections.show(ui, "keys", Kind::Motion, "Keys", summary, |ui| {
            self.keys_section(ui, &clip, &skel)
        });
        sections.show(
            ui,
            "posing",
            Kind::Parts,
            "Posing",
            "Pose bones on this clip",
            |ui| self.posing_section(ui, &clip, &skel),
        );
        let summary = if clip.looping {
            "Repeats"
        } else {
            "Plays once"
        };
        sections.show(ui, "loop", Kind::Play, "Loop and travel", summary, |ui| {
            self.loop_section(ui, i, &clip, &skel)
        });
        sections.show(
            ui,
            "ghosts",
            Kind::Look,
            "Ghosts before and after",
            "Faint poses around the play head",
            |ui| self.onion_section(ui),
        );
        if full {
            let summary = match clip.layers.len() {
                0 => "No layers".to_string(),
                1 => "1 layer".to_string(),
                n => format!("{n} layers"),
            };
            sections.show(ui, "layers", Kind::Parts, "Layers", summary, |ui| {
                self.layers_section(ui, &clip, &skel)
            });
            sections.show(
                ui,
                "retarget",
                Kind::Links,
                "Copy a clip from another character",
                "Retarget onto this skeleton",
                |ui| self.retarget_section(ui, &skel),
            );
        } else {
            ui.label(
                RichText::new(
                    "Layers, and copying clips from another character, show when Detail level is Full (in Settings).",
                )
                .weak(),
            );
        }
    }

    fn keys_section(&mut self, ui: &mut egui::Ui, clip: &Clip, skel: &Skeleton) {
        let time = self.key_time();
        let layer = self.key_layer();
        let into = match layer.and_then(|l| clip.layers.get(l)) {
            Some(l) => format!("Keys go into the layer {}.", l.name),
            None => "Keys go into the clip.".to_string(),
        };
        ui.label(RichText::new(into).weak());
        egui::CollapsingHeader::new("Keyboard keys (your Blender keys)")
            .id_salt("clip keys help")
            .show(ui, |ui| {
                for (key, what) in CLIP_KEYS {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(*key).monospace().strong());
                        ui.label(*what);
                    });
                }
            });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!("Key the whole pose at {}", secs(time)))
                .note(
                    "Records every bone that is posed (or already keyed) at the play head. Key: F6 or S with no bone picked.",
                )
                .clicked()
                && let Some(pose) = self.chars.view_pose()
            {
                let bones = keys::bones_to_key(clip, layer, skel, &pose);
                self.pose_change("Keyed the whole pose", pose, &bones);
            }
            if let Some(b) = self.chars.selected_bone
                && ui
                    .button(format!("Key the {}", skel.bones[b].label.to_lowercase()))
                    .note("Records only the picked bone at the play head. Key: F6 or S. Shift+W, E or R keys only its position, turn or size.")
                    .clicked()
                && let Some(pose) = self.chars.view_pose()
            {
                let label = format!("Keyed the {}", skel.bones[b].label.to_lowercase());
                self.pose_change(label, pose, &[b]);
            }
        });

        let picked = self.chars.anim.picked.len();
        ui.add_space(4.0);
        ui.label(if picked == 0 {
            "Shape of every key".to_string()
        } else {
            format!("Shape of the {picked} picked keys")
        })
        .note("How the bones move from one key to the next.");
        ui.horizontal_wrapped(|ui| {
            for shape in Interpolation::ALL {
                if ui.button(shape.label()).note(shape.help()).clicked() {
                    let sel = self.chars.anim.picked.clone();
                    let name = shape.label();
                    let label = if sel.is_empty() {
                        format!("Made every key {}", name.to_lowercase())
                    } else {
                        format!("Made {} {}", keys_word(sel.len()), name.to_lowercase())
                    };
                    self.clip_change(label, |c, _| {
                        if sel.is_empty() {
                            keys::set_shape_all(c, layer, shape);
                        } else {
                            keys::set_shape(c, layer, &sel, shape);
                        }
                    });
                }
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label("Smoothing")
                .note("Calms shaky keys by pulling each toward its neighbours. The first and last keys stay.");
            ui.add(egui::Slider::new(&mut self.chars.anim.smooth, 0.1..=1.0).show_value(false));
            if ui
                .button(if picked == 0 { "Smooth every key" } else { "Smooth the picked keys" })
                .note("Shows the result first.")
                .clicked()
            {
                let mut c = clip.clone();
                let passes = (self.chars.anim.smooth * 4.0).ceil() as usize;
                keys::smooth_keys(&mut c, layer, &self.chars.anim.picked, 1.0, passes.max(1));
                let i = self.edit_clip_index();
                self.preview_clip(format!("Smoothed the keys of {}", clip.name), i, c);
            }
        });

        ui.horizontal_wrapped(|ui| {
            let has_keys = picked > 0;
            if ui
                .add_enabled(has_keys, egui::Button::new("Copy keys"))
                .note("Copies the picked keys. Key: Ctrl+C")
                .disabled_note("Pick keys first: click a diamond at the bottom.")
                .clicked()
            {
                self.copy_keys();
            }
            let has_copy = self.chars.anim.copied.is_some();
            if ui
                .add_enabled(has_copy, egui::Button::new("Paste at the play head"))
                .note("Pastes the copied keys at the play head. Key: Ctrl+V")
                .disabled_note("Copy some keys first.")
                .clicked()
            {
                self.paste_keys(false);
            }
            if ui
                .add_enabled(has_copy, egui::Button::new("Paste mirrored"))
                .note(
                    "Pastes each key onto the bone on the other side, flipped, so a left step becomes a right step. Ctrl+Shift+V",
                )
                .disabled_note("Copy some keys first.")
                .clicked()
            {
                self.paste_keys(true);
            }
            if ui
                .add_enabled(has_keys, egui::Button::new("Delete keys"))
                .note("Removes the picked keys. Key: Delete. Alt+S removes the keys at the play head.")
                .disabled_note("Pick keys first.")
                .clicked()
            {
                self.delete_picked_keys();
            }
        });
    }

    fn posing_section(&mut self, ui: &mut egui::Ui, clip: &Clip, skel: &Skeleton) {
        if self.has_rig_controls() {
            self.chain_modes_ui(ui);
        } else {
            ui.label("Dragging a hand or foot");
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.chars.anim.reach, true, "The arm or leg follows")
                    .note("The hand or foot goes where you drag it, and the elbow or knee bends to match.");
                ui.selectable_value(&mut self.chars.anim.reach, false, "Turn one bone")
                    .note("Only the bone you drag turns, one bone at a time.");
            });
        }

        // Pins.
        if let Some(b) = self
            .chars
            .selected_bone
            .filter(|b| is_hand_or_foot(skel, *b))
        {
            let label = skel.bones[b].label.to_lowercase();
            let pinned = self.chars.anim.pins.iter().any(|p| p.bone == b);
            if !pinned
                && ui
                    .button(format!("Pin the {label}"))
                    .note(
                        "Holds it where it is now while you pose the rest of the body, so a foot stays on the ground.",
                    )
                    .clicked()
                && let Some(pose) = self.chars.view_pose()
            {
                self.chars.anim.pins.push(Pin::here(&pose, skel, b));
                self.message = format!("Pinned the {label}. Move the body and it stays put.");
            }
        } else if self.chars.anim.pins.is_empty() {
            ui.label(
                RichText::new("Pick a hand or foot to pin it in place while you pose.").weak(),
            );
        }
        let mut unpin = None;
        for (n, pin) in self.chars.anim.pins.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Pinned: {}", skel.bones[pin.bone].label));
                if ui.small_button("Unpin").clicked() {
                    unpin = Some(n);
                }
            });
        }
        if let Some(n) = unpin {
            self.chars.anim.pins.remove(n);
        }

        ui.add_space(4.0);
        let Some(pose) = self.chars.view_pose() else {
            return;
        };
        let all: Vec<usize> = (0..skel.len()).collect();
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Left side onto right")
                .note("Copies the left arm and leg pose onto the right side, flipped.")
                .clicked()
            {
                let p = pose.copy_side(skel, Side::Left);
                self.pose_change("Copied the left side onto the right", p, &all);
            }
            if ui
                .button("Right side onto left")
                .note("Copies the right arm and leg pose onto the left side, flipped.")
                .clicked()
            {
                let p = pose.copy_side(skel, Side::Right);
                self.pose_change("Copied the right side onto the left", p, &all);
            }
            if ui
                .button("Mirror the pose")
                .note("Swaps left and right at the play head.")
                .clicked()
            {
                let p = pose.mirrored(skel);
                self.pose_change("Mirrored the pose", p, &all);
            }
        });
        if ui
            .button("Mirror the whole clip")
            .note(
                "Swaps left and right at every key, so a clip that starts on the left foot starts on the right. Shows the result first.",
            )
            .clicked()
        {
            let mut m = posing::mirror_clip(clip, skel);
            m.name = format!("{} mirrored", clip.name);
            self.preview_clip(format!("Mirrored {}", clip.name), None, m);
        }
    }

    fn loop_section(&mut self, ui: &mut egui::Ui, i: usize, clip: &Clip, skel: &Skeleton) {
        // Does the end meet the start?
        let gap = motion::loop_gap(clip, skel);
        let text = if gap.is_seamless() {
            "The end meets the start, so it loops without a jump.".to_string()
        } else if gap.degrees >= 1.0 {
            format!(
                "The end is {:.0}° away from the start at the {}, so it jumps when it loops.",
                gap.degrees,
                gap.bone.as_deref().unwrap_or("body").to_lowercase()
            )
        } else {
            format!(
                "The end is {:.0} mm away from the start, so it jumps when it loops.",
                gap.metres * 1000.0
            )
        };
        ui.label(text);
        ui.horizontal_wrapped(|ui| {
            ui.label("Blend over");
            ui.add(
                egui::DragValue::new(&mut self.chars.anim.close_blend)
                    .range(0.05..=clip.length.max(0.05))
                    .speed(0.01)
                    .suffix(" s"),
            );
            if ui
                .button("Close the loop")
                .note(
                    "Bends the last part of the clip so its end matches its start. Travel forward is kept. Shows the result first.",
                )
                .clicked()
            {
                let mut c = clip.clone();
                motion::close_loop(&mut c, skel, self.chars.anim.close_blend);
                self.preview_clip(format!("Closed the loop of {}", clip.name), Some(i), c);
            }
        });
        let t = self.key_time();
        if ui
            .button(format!("Start the loop at {}", secs(t)))
            .note(
                "Moves the start of the clip to the play head. What came before goes to the end. Shows the result first.",
            )
            .clicked()
        {
            let mut c = clip.clone();
            motion::shift_start(&mut c, t);
            self.preview_clip(format!("Started {} at {}", clip.name, secs(t)), Some(i), c);
        }
        ui.horizontal_wrapped(|ui| {
            let (from, to) = &mut self.chars.anim.trim;
            ui.label("Keep from");
            ui.add(
                egui::DragValue::new(from)
                    .range(0.0..=clip.length)
                    .speed(0.01)
                    .suffix(" s"),
            );
            ui.label("to");
            ui.add(
                egui::DragValue::new(to)
                    .range(0.0..=clip.length)
                    .speed(0.01)
                    .suffix(" s"),
            );
            let (from, to) = (*from, *to);
            if ui
                .add_enabled(to > from + 0.01, egui::Button::new("Trim"))
                .note("Cuts the clip down to this part. Shows the result first.")
                .disabled_note("The end must be after the start.")
                .clicked()
            {
                let mut c = clip.clone();
                motion::trim(&mut c, from, to);
                self.preview_clip(
                    format!("Trimmed {} to {} to {}", clip.name, secs(from), secs(to)),
                    Some(i),
                    c,
                );
            }
        });

        ui.separator();
        // Root motion.
        let travel = motion::travel(clip, skel);
        let mode = RootMotion::of(clip, skel);
        ui.label(match mode {
            RootMotion::InPlace => "It stays in place. In Unity, a script or the Animator moves the character.".to_string(),
            RootMotion::Travels => format!(
                "It moves {:.2} m forward ({:.2} m/s). In Unity, turn on Apply Root Motion to use this.",
                travel.z,
                motion::ground_speed(clip, skel)
            ),
        });
        ui.horizontal_wrapped(|ui| {
            if mode == RootMotion::Travels
                && ui
                    .button("Make it stay in place")
                    .note("Takes out the forward travel, so it walks on the spot. Shows the result first.")
                    .clicked()
            {
                let mut c = clip.clone();
                motion::remove_travel(&mut c, skel);
                self.preview_clip(format!("Made {} stay in place", clip.name), Some(i), c);
            }
            ui.label("Move forward at");
            ui.add(
                egui::DragValue::new(&mut self.chars.anim.travel_speed)
                    .range(0.0..=20.0)
                    .speed(0.05)
                    .suffix(" m/s"),
            )
            .note("A walk is about 1.2 m/s, a run about 3.5 m/s.");
            if ui
                .button("Add travel")
                .note("Moves the body forward through the clip at this speed. Shows the result first.")
                .clicked()
            {
                let mut c = clip.clone();
                let speed = self.chars.anim.travel_speed;
                motion::remove_travel(&mut c, skel);
                motion::add_travel(&mut c, skel, speed);
                self.preview_clip(
                    format!("Made {} move forward at {speed:.1} m/s", clip.name),
                    Some(i),
                    c,
                );
            }
        });

        ui.separator();
        // Foot lock.
        match self
            .chars
            .selected_bone
            .filter(|b| is_hand_or_foot(skel, *b))
        {
            None => {
                ui.label(
                    RichText::new("Foot lock: pick a foot (or hand) to hold it still for part of the clip, so it stops sliding.")
                        .weak(),
                );
            }
            Some(b) => {
                let label = skel.bones[b].label.to_lowercase();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Hold for");
                    ui.add(
                        egui::DragValue::new(&mut self.chars.anim.lock_length)
                            .range(0.03..=clip.length.max(0.03))
                            .speed(0.01)
                            .suffix(" s"),
                    );
                    ui.label("ease");
                    ui.add(
                        egui::DragValue::new(&mut self.chars.anim.lock_blend)
                            .range(0.0..=1.0)
                            .speed(0.01)
                            .suffix(" s"),
                    );
                });
                let from = self.key_time();
                let to = (from + self.chars.anim.lock_length).min(clip.length);
                ui.label(format!("From {} to {}:", secs(from), secs(to)));
                if ui
                    .button(format!("Hold the {label} still"))
                    .note(
                        "Keeps it where it is at the play head, and bends the leg (or arm) to match. Shows the result first.",
                    )
                    .clicked()
                {
                    let mut c = clip.clone();
                    let pin = ClipPin {
                        bone: skel.bones[b].name.clone(),
                        from,
                        to,
                        blend: self.chars.anim.lock_blend,
                    };
                    posing::lock_in_clip(&mut c, skel, &pin, FPS);
                    self.preview_clip(format!("Held the {label} still"), Some(i), c);
                }
            }
        }
    }

    fn onion_section(&mut self, ui: &mut egui::Ui) {
        let a = &mut self.chars.anim;
        ui.checkbox(&mut a.onion, "Show ghosts")
            .note("Faint copies of the skeleton a little before (red) and after (green) the play head, to judge spacing. They fade further away and hide while playing.");
        ui.add_enabled_ui(a.onion, |ui| {
            // Label above each slider so the row never widens the panel.
            ui.label("How many each side");
            ui.add(egui::Slider::new(&mut a.onion_count, 1..=5));
            ui.label("Frames apart");
            ui.add(egui::Slider::new(&mut a.onion_gap, 1..=10));
        });
    }

    fn layers_section(&mut self, ui: &mut egui::Ui, clip: &Clip, skel: &Skeleton) {
        ui.label(
            RichText::new(
                "A layer adds changes on top of the clip without touching its keys, such as a tired slump on a walk.",
            )
            .weak(),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Keys go into");
            if ui
                .selectable_label(self.chars.anim.layer.is_none(), "The clip")
                .clicked()
            {
                self.chars.anim.layer = None;
                self.chars.anim.picked.clear();
            }
        });
        for (n, layer) in clip.layers.iter().enumerate() {
            ui.push_id(("layer", n), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(self.chars.anim.layer == Some(n), &layer.name)
                        .note("Pick to key into this layer.")
                        .clicked()
                    {
                        self.chars.anim.layer = Some(n);
                        self.chars.anim.picked.clear();
                    }
                    let mut muted = layer.muted;
                    if ui
                        .checkbox(&mut muted, "Off")
                        .note("Hides the layer without deleting it.")
                        .changed()
                    {
                        let name = layer.name.clone();
                        let what = if muted { "Turned off" } else { "Turned on" };
                        self.clip_change(format!("{what} the layer {name}"), |c, _| {
                            if let Some(l) = c.layers.get_mut(n) {
                                l.muted = muted;
                            }
                        });
                    }
                    if ui.small_button("Delete").clicked() {
                        let name = layer.name.clone();
                        self.clip_change(format!("Deleted the layer {name}"), |c, _| {
                            if n < c.layers.len() {
                                c.layers.remove(n);
                            }
                        });
                        self.chars.anim.layer = None;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for blend in LayerBlend::ALL {
                        if ui
                            .selectable_label(layer.blend == blend, blend.label())
                            .note(blend.help())
                            .clicked()
                            && layer.blend != blend
                        {
                            let name = layer.name.clone();
                            self.clip_change(
                                format!("Set the layer {name} to {}", blend.label().to_lowercase()),
                                |c, _| {
                                    if let Some(l) = c.layers.get_mut(n) {
                                        l.blend = blend;
                                    }
                                },
                            );
                        }
                    }
                });
                // Label above the slider so the row never widens the panel.
                ui.label("Strength");
                let mut w = layer.weight * 100.0;
                let r = ui.add(egui::Slider::new(&mut w, 0.0..=100.0).suffix(" %"));
                let label = format!("Set the strength of {}", layer.name);
                if self.track_slider(&r, &label)
                    && let Some(c) = self.edit_clip_mut()
                    && let Some(l) = c.layers.get_mut(n)
                {
                    l.weight = w / 100.0;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.chars.anim.new_layer)
                    .hint_text("Name, such as Tired")
                    .desired_width(120.0),
            );
            let name = self.chars.anim.new_layer.trim().to_string();
            if ui
                .add_enabled(!name.is_empty(), egui::Button::new("Add a layer"))
                .note("Adds an empty layer that adds to the clip. Keys you make go into it.")
                .disabled_note("Type a name first.")
                .clicked()
            {
                let mut n = 0;
                self.clip_change(format!("Added the layer {name}"), |c, _| {
                    c.layers.push(Layer::new(&name, LayerBlend::Add));
                    n = c.layers.len() - 1;
                });
                self.chars.anim.layer = Some(n);
                self.chars.anim.new_layer.clear();
            }
        });
        if !clip.layers.is_empty()
            && ui
                .button("Merge the layers into the clip")
                .note(
                    "Bakes the layers into the clip's own keys (30 a second) and removes them. Unity export does this for you, so you only need it to tidy up. Shows the result first.",
                )
                .clicked()
        {
            let merged = bake::merge_layers(clip, skel, FPS);
            let i = self.edit_clip_index();
            self.preview_clip(format!("Merged the layers of {}", clip.name), i, merged);
        }
    }

    fn retarget_section(&mut self, ui: &mut egui::Ui, skel: &Skeleton) {
        ui.label(
            RichText::new(
                "Takes a clip made for another character, such as a Mixamo or Unity Humanoid file, and fits it to this one. Different sizes and bone names are fine.",
            )
            .weak(),
        );
        if ui
            .button("Open a character file...")
            .note("A .glb or .gltf with a skeleton and clips.")
            .clicked()
            && let Some(path) = crate::file_dialog::FileDialog::new()
                .set_title("Open a character to copy clips from")
                .add_filter("Characters", &["glb", "gltf"])
                .pick_file()
        {
            match tf_anim::import::load(&path) {
                Ok(imported) => {
                    let c = imported.character;
                    match &c.skeleton {
                        None => {
                            self.message =
                                format!("{} has no skeleton, so it has no clips to copy.", c.name)
                        }
                        Some(_) if c.clips.is_empty() => {
                            self.message = format!("{} has a skeleton but no clips.", c.name)
                        }
                        Some(src) => {
                            let map = retarget::auto_map(src, skel);
                            self.chars.anim.source = Some(RetargetSource {
                                name: c.name.clone(),
                                map,
                                options: RetargetOptions::default(),
                                character: c,
                            });
                        }
                    }
                }
                Err(e) => self.message = format!("Could not open {}: {e}.", path.display()),
            }
        }
        let Some(src) = &mut self.chars.anim.source else {
            return;
        };
        let Some(src_skel) = src.character.skeleton.clone() else {
            return;
        };
        ui.label(format!(
            "{}: {} of this character's {} bones found a match.",
            src.name,
            src.map.len(),
            skel.len()
        ));
        let missing = src.map.unmatched(skel);
        if !missing.is_empty() {
            let names: Vec<&str> = missing
                .iter()
                .take(6)
                .map(|b| skel.bones[*b].label.as_str())
                .collect();
            let more = missing.len().saturating_sub(6);
            let tail = if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            };
            ui.label(
                RichText::new(format!(
                    "Not matched, so they keep their pose: {}{tail}.",
                    names.join(", ")
                ))
                .weak(),
            );
        }
        ui.checkbox(&mut src.options.match_rest, "Match the standing pose first")
            .note("Fixes arms that point differently at rest, such as an A-pose source on a T-pose character.");
        ui.checkbox(
            &mut src.options.scale_travel,
            "Scale steps to this character's size",
        )
        .note("A shorter character takes shorter steps, so its feet do not slide.");
        let options = src.options;
        let map = src.map.clone();
        let name = src.name.clone();
        let clips = src.character.clips.clone();
        let mut chosen = None;
        for clip in &clips {
            if ui
                .button(format!("Try {}   {:.1} s", clip.name, clip.length))
                .note("Shows it on this character first. Add this clip keeps it.")
                .clicked()
            {
                chosen = Some(clip.clone());
            }
        }
        if let Some(clip) = chosen {
            let mut c = retarget::retarget_clip(&clip, &src_skel, skel, &map, &options);
            let existing = self
                .chars
                .doc
                .character
                .as_ref()
                .map(|c| c.clips.clone())
                .unwrap_or_default();
            c.name = unique_name(&existing, &clip.name);
            self.preview_clip(format!("Copied {} from {name}", clip.name), None, c);
        }
    }
}

/// `base`, or `base 2`, `base 3`... so clip names stay different.
fn unique_name(clips: &[Clip], base: &str) -> String {
    if !clips.iter().any(|c| c.name == base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !clips.iter().any(|c| &c.name == name))
        .unwrap_or_else(|| base.to_string())
}
