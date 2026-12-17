//! Editing clips in Characters mode: keying the pose, key shapes, copy and
//! paste, posing helpers (reach or turn, pins, copy a side), layers, loop
//! and travel tools, foot lock, mirroring and copying clips from another
//! character. The maths lives in `tf_anim`; this is the editor side.
//!
//! Every change is one History line. Changes that rewrite a whole clip
//! (smoothing, closing a loop, retargeting...) show as a preview first.

use super::{CharacterDoc, Preview, RigStep};
use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::settings::Detail;
use eframe::egui::{self, RichText};
use tf_anim::bake::{self, EXPORT_FPS};
use tf_anim::ik;
use tf_anim::keys::{self, Channel, CopiedKeys, KeySel, Part};
use tf_anim::motion::{self, RootMotion};
use tf_anim::posing::{self, ClipPin, Pin};
use tf_anim::retarget::{self, BoneMap, RetargetOptions};
use tf_anim::skeleton::Side;
use tf_anim::{Character, Clip, Interpolation, Layer, LayerBlend, Pose, Skeleton};

/// Keys snap to whole frames at this rate, the same as the Unity export.
pub const FPS: f32 = EXPORT_FPS;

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
    pub(super) fn set_shown_pose(&mut self, mut pose: Pose, bones: &[usize]) {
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
    pub(super) fn pose_change(&mut self, label: impl Into<String>, pose: Pose, bones: &[usize]) {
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

    /// Copy, paste and delete keys in Characters mode. Returns true when it
    /// took the keys, so the scene's own copy and paste do not run too.
    pub fn clip_shortcuts(&mut self, ctx: &egui::Context) -> bool {
        if ctx.egui_wants_keyboard_input() || self.edit_clip_index().is_none() {
            return false;
        }
        let (copy, paste, mirrored, delete) = ctx.input(|i| {
            let copy = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            let mut paste = false;
            let mut mirrored = false;
            for e in &i.events {
                match e {
                    egui::Event::Key {
                        key: egui::Key::V,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.command => {
                        paste = true;
                        mirrored |= modifiers.shift;
                    }
                    egui::Event::Paste(_) => paste = true,
                    _ => {}
                }
            }
            let delete = i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace);
            (copy, paste, mirrored, delete)
        });
        if copy {
            self.copy_keys();
        }
        if paste {
            self.paste_keys(mirrored);
        }
        if delete && !self.chars.anim.picked.is_empty() {
            self.delete_picked_keys();
        }
        true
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
            "Copied {} keys. Move the play head and press Ctrl+V to paste them there.",
            copied.count()
        );
        self.chars.anim.copied = Some(copied);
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
        self.clip_change(format!("Deleted {} keys", picked.len()), |clip, _| {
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
                .on_hover_text(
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
            let Some(i) = self.edit_clip_index() else { return };
            let clip = ch.clips[i].clone();
            if ui
                .button("Copy this clip")
                .on_hover_text("Adds a copy to change, so the original stays as it is.")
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
                .on_hover_text("Removes the clip. Ctrl+Z brings it back.")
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
        let Some(i) = self.edit_clip_index() else {
            return;
        };
        let name = ch.clips[i].name.clone();
        ui.horizontal(|ui| {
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

        egui::CollapsingHeader::new("Keys")
            .default_open(true)
            .show(ui, |ui| self.keys_section(ui, &clip, &skel));
        egui::CollapsingHeader::new("Posing")
            .default_open(true)
            .show(ui, |ui| self.posing_section(ui, &clip, &skel));
        egui::CollapsingHeader::new("Loop and travel")
            .default_open(false)
            .show(ui, |ui| self.loop_section(ui, i, &clip, &skel));
        egui::CollapsingHeader::new("Ghosts before and after")
            .default_open(false)
            .show(ui, |ui| self.onion_section(ui));
        if full {
            egui::CollapsingHeader::new("Layers")
                .default_open(false)
                .show(ui, |ui| self.layers_section(ui, &clip, &skel));
            egui::CollapsingHeader::new("Copy a clip from another character")
                .default_open(false)
                .show(ui, |ui| self.retarget_section(ui, &skel));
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
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!("Key the whole pose at {}", secs(time)))
                .on_hover_text(
                    "Records every bone that is posed (or already keyed) at the play head.",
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
                    .on_hover_text("Records only the picked bone at the play head.")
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
        .on_hover_text("How the bones move from one key to the next.");
        ui.horizontal_wrapped(|ui| {
            for shape in Interpolation::ALL {
                if ui
                    .button(shape.label())
                    .on_hover_text(shape.help())
                    .clicked()
                {
                    let sel = self.chars.anim.picked.clone();
                    let name = shape.label();
                    let label = if sel.is_empty() {
                        format!("Made every key {}", name.to_lowercase())
                    } else {
                        format!("Made {} keys {}", sel.len(), name.to_lowercase())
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

        ui.horizontal(|ui| {
            ui.label("Smoothing")
                .on_hover_text("Calms shaky keys by pulling each toward its neighbours. The first and last keys stay.");
            ui.add(egui::Slider::new(&mut self.chars.anim.smooth, 0.1..=1.0).show_value(false));
            if ui
                .button(if picked == 0 { "Smooth every key" } else { "Smooth the picked keys" })
                .on_hover_text("Shows the result first.")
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
                .on_hover_text("Ctrl+C")
                .on_disabled_hover_text("Pick keys first: click a diamond at the bottom.")
                .clicked()
            {
                self.copy_keys();
            }
            let has_copy = self.chars.anim.copied.is_some();
            if ui
                .add_enabled(has_copy, egui::Button::new("Paste at the play head"))
                .on_hover_text("Ctrl+V")
                .on_disabled_hover_text("Copy some keys first.")
                .clicked()
            {
                self.paste_keys(false);
            }
            if ui
                .add_enabled(has_copy, egui::Button::new("Paste mirrored"))
                .on_hover_text(
                    "Pastes each key onto the bone on the other side, flipped, so a left step becomes a right step. Ctrl+Shift+V",
                )
                .on_disabled_hover_text("Copy some keys first.")
                .clicked()
            {
                self.paste_keys(true);
            }
            if ui
                .add_enabled(has_keys, egui::Button::new("Delete keys"))
                .on_hover_text("Delete key")
                .on_disabled_hover_text("Pick keys first.")
                .clicked()
            {
                self.delete_picked_keys();
            }
        });
    }

    fn posing_section(&mut self, ui: &mut egui::Ui, clip: &Clip, skel: &Skeleton) {
        ui.label("Dragging a hand or foot");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.chars.anim.reach, true, "The arm or leg follows")
                .on_hover_text("The hand or foot goes where you drag it, and the elbow or knee bends to match.");
            ui.selectable_value(&mut self.chars.anim.reach, false, "Turn one bone")
                .on_hover_text("Only the bone you drag turns, one bone at a time.");
        });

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
                    .on_hover_text(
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
            ui.horizontal(|ui| {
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
                .on_hover_text("Copies the left arm and leg pose onto the right side, flipped.")
                .clicked()
            {
                let p = pose.copy_side(skel, Side::Left);
                self.pose_change("Copied the left side onto the right", p, &all);
            }
            if ui
                .button("Right side onto left")
                .on_hover_text("Copies the right arm and leg pose onto the left side, flipped.")
                .clicked()
            {
                let p = pose.copy_side(skel, Side::Right);
                self.pose_change("Copied the right side onto the left", p, &all);
            }
            if ui
                .button("Mirror the pose")
                .on_hover_text("Swaps left and right at the play head.")
                .clicked()
            {
                let p = pose.mirrored(skel);
                self.pose_change("Mirrored the pose", p, &all);
            }
        });
        if ui
            .button("Mirror the whole clip")
            .on_hover_text(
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
        ui.horizontal(|ui| {
            ui.label("Blend over");
            ui.add(
                egui::DragValue::new(&mut self.chars.anim.close_blend)
                    .range(0.05..=clip.length.max(0.05))
                    .speed(0.01)
                    .suffix(" s"),
            );
            if ui
                .button("Close the loop")
                .on_hover_text(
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
            .on_hover_text(
                "Moves the start of the clip to the play head. What came before goes to the end. Shows the result first.",
            )
            .clicked()
        {
            let mut c = clip.clone();
            motion::shift_start(&mut c, t);
            self.preview_clip(format!("Started {} at {}", clip.name, secs(t)), Some(i), c);
        }
        ui.horizontal(|ui| {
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
                .on_hover_text("Cuts the clip down to this part. Shows the result first.")
                .on_disabled_hover_text("The end must be after the start.")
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
                    .on_hover_text("Takes out the forward travel, so it walks on the spot. Shows the result first.")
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
            .on_hover_text("A walk is about 1.2 m/s, a run about 3.5 m/s.");
            if ui
                .button("Add travel")
                .on_hover_text("Moves the body forward through the clip at this speed. Shows the result first.")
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
                ui.horizontal(|ui| {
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
                if ui
                    .button(format!("Hold the {label} still from {} to {}", secs(from), secs(to)))
                    .on_hover_text(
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
            .on_hover_text("Faint copies of the skeleton a little before (blue) and after (green) the play head, to judge spacing.");
        ui.add_enabled_ui(a.onion, |ui| {
            ui.horizontal(|ui| {
                ui.label("How many each side");
                ui.add(egui::Slider::new(&mut a.onion_count, 1..=4));
            });
            ui.horizontal(|ui| {
                ui.label("Frames apart");
                ui.add(egui::Slider::new(&mut a.onion_gap, 1..=10));
            });
        });
    }

    fn layers_section(&mut self, ui: &mut egui::Ui, clip: &Clip, skel: &Skeleton) {
        ui.label(
            RichText::new(
                "A layer adds changes on top of the clip without touching its keys, such as a tired slump on a walk.",
            )
            .weak(),
        );
        ui.horizontal(|ui| {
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
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.chars.anim.layer == Some(n), &layer.name)
                        .on_hover_text("Pick to key into this layer.")
                        .clicked()
                    {
                        self.chars.anim.layer = Some(n);
                        self.chars.anim.picked.clear();
                    }
                    let mut muted = layer.muted;
                    if ui
                        .checkbox(&mut muted, "Off")
                        .on_hover_text("Hides the layer without deleting it.")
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
                ui.horizontal(|ui| {
                    for blend in LayerBlend::ALL {
                        if ui
                            .selectable_label(layer.blend == blend, blend.label())
                            .on_hover_text(blend.help())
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
                ui.horizontal(|ui| {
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
            });
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.chars.anim.new_layer)
                    .hint_text("Name, such as Tired")
                    .desired_width(120.0),
            );
            let name = self.chars.anim.new_layer.trim().to_string();
            if ui
                .add_enabled(!name.is_empty(), egui::Button::new("Add a layer"))
                .on_hover_text(
                    "Adds an empty layer that adds to the clip. Keys you make go into it.",
                )
                .on_disabled_hover_text("Type a name first.")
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
                .on_hover_text(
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
            .on_hover_text("A .glb or .gltf with a skeleton and clips.")
            .clicked()
            && let Some(path) = rfd::FileDialog::new()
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
            .on_hover_text("Fixes arms that point differently at rest, such as an A-pose source on a T-pose character.");
        ui.checkbox(
            &mut src.options.scale_travel,
            "Scale steps to this character's size",
        )
        .on_hover_text("A shorter character takes shorter steps, so its feet do not slide.");
        let options = src.options;
        let map = src.map.clone();
        let name = src.name.clone();
        let clips = src.character.clips.clone();
        let mut chosen = None;
        for clip in &clips {
            if ui
                .button(format!("Try {}   {:.1} s", clip.name, clip.length))
                .on_hover_text("Shows it on this character first. Add this clip keeps it.")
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
