//! Custom joint layouts: the Add joints tool, removing the picked joint and
//! the Picked joint box in the Inspector. The layout changes themselves live
//! in `tf_anim::joint_edit`; each change here is one History line.

use crate::app::{EditorApp, Tool};
use crate::help::Note;
use eframe::egui::{self, RichText};
use tf_anim::Markers;
use tf_anim::joint_edit::inside_point;
use tf_anim::rig::{MarkerId, Start, TipFrom};
use tf_anim::skeleton::Side;
use tf_core::glam::Vec3;

/// Text being typed in the picked joint's Name box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NameEdit {
    pub bone: usize,
    pub text: String,
}

/// The plain name of dot `id`, like "Left neck 3" or "the end of Left neck 3".
pub fn dot_name(m: &Markers, id: MarkerId) -> String {
    let b = &m.bones[id.bone];
    if id.tip {
        format!("the end of {}", b.label)
    } else {
        b.label.clone()
    }
}

/// The bone a dot's Name, Joined to and Side boxes change: the bone that
/// starts at it, or for an end dot, the bone it ends.
fn bone_of(id: MarkerId) -> usize {
    id.bone
}

impl EditorApp {
    /// Keep a changed joint layout as one History line. A skeleton made from
    /// these markers is made again to fit them, as when a dot is moved.
    fn change_layout(&mut self, label: impl Into<String>, markers: Markers) {
        let mut label = label.into();
        let remake = self.chars.doc.is_rigged() && !self.chars.doc.skeleton_from_file;
        if remake {
            label.push_str(" and made the skeleton again");
        }
        let options = tf_anim::weights::WeightOptions {
            softness: self.chars.softness,
        };
        self.character_change(label, |d| {
            if remake && let Some(ch) = d.character_mut() {
                ch.refit(&markers, options);
            }
            if remake {
                d.pose = d.character.as_ref().and_then(|c| c.rest_pose());
            }
            d.markers = Some(markers);
        });
    }

    /// The model's width across, for telling left joints from right ones.
    fn character_width(&self) -> f32 {
        self.chars.doc.character.as_ref().map_or(1.0, |ch| {
            let (lo, hi) = ch.mesh.bounds();
            (hi.x - lo.x).max(1e-3)
        })
    }

    /// The Add joints tool's click: add a joint where the line from
    /// `origin` along `dir` (model space) goes through the model, or at
    /// `fallback` when it misses, joined to the picked dot.
    pub(super) fn add_joint_at(&mut self, origin: Vec3, dir: Vec3, fallback: Option<Vec3>) {
        let Some(from) = self.chars.selected_marker else {
            self.message =
                "Click a dot first to pick it. The new joint joins to the picked dot.".into();
            return;
        };
        let Some(ch) = &self.chars.doc.character else {
            return;
        };
        let Some(at) = inside_point(&ch.mesh, origin, dir).or(fallback) else {
            return;
        };
        self.add_joint(from, at);
    }

    fn add_joint(&mut self, from: MarkerId, at: Vec3) {
        let width = self.character_width();
        let mirror = self.chars.mirror;
        let Some(mut m) = self.chars.doc.markers.clone() else {
            return;
        };
        let before = m.bones.len();
        let id = m.add_after(from, at, width, mirror);
        let name = m.bones[id.bone].label.clone();
        let twin = m.bones.len() > before + 1;
        let label = if twin {
            format!("Added {name} and its twin")
        } else {
            format!("Added {name}")
        };
        self.change_layout(label, m);
        self.chars.selected_marker = Some(id);
        self.chars.name_edit = None;
    }

    /// "Add a joint after it": a short step past the picked dot, the way its
    /// bone points.
    fn add_joint_after_picked(&mut self) {
        let (Some(m), Some(id)) = (&self.chars.doc.markers, self.chars.selected_marker) else {
            return;
        };
        let id = m.resolve(id);
        let here = m.get(id);
        let b = id.bone;
        let along = if id.tip {
            m.tips[b] - m.heads[b]
        } else {
            match m.bones[b].parent {
                Some(p) if m.bones[p].tip == TipFrom::Child(b) => m.heads[b] - m.heads[p],
                _ => m.tip_of(b) - m.heads[b],
            }
        };
        let step = if along.length() > 1e-4 {
            along * 0.5
        } else {
            Vec3::Y * 0.1
        };
        self.add_joint(id, here + step);
    }

    /// Delete in Move joint markers or Add joints: remove the picked joint.
    pub(super) fn remove_picked_joint(&mut self) {
        let (Some(m), Some(id)) = (&self.chars.doc.markers, self.chars.selected_marker) else {
            return;
        };
        let name = dot_name(m, m.resolve(id));
        let mut changed = m.clone();
        match changed.remove(id, self.chars.mirror) {
            Ok(()) => {
                self.change_layout(format!("Removed {name}"), changed);
                self.chars.selected_marker = None;
                self.chars.name_edit = None;
            }
            Err(e) => self.message = e.message().into(),
        }
    }

    fn rename_joint(&mut self, bone: usize, text: &str) {
        let Some(m) = &self.chars.doc.markers else {
            return;
        };
        if m.bones.get(bone).is_none_or(|b| b.label == text.trim()) {
            return;
        }
        let mut changed = m.clone();
        let name = changed.rename(bone, text);
        self.change_layout(format!("Renamed a joint to {name}"), changed);
    }

    fn rejoin_joint(&mut self, bone: usize, to: usize) {
        let Some(m) = &self.chars.doc.markers else {
            return;
        };
        let mut changed = m.clone();
        let to_name = m.bones[to].label.clone();
        match changed.rejoin(bone, to) {
            Ok(()) => self.change_layout(
                format!("Joined {} to {to_name}", m.bones[bone].label),
                changed,
            ),
            Err(e) => self.message = e.message().into(),
        }
    }

    fn set_joint_side(&mut self, bone: usize, side: Side) {
        let Some(m) = &self.chars.doc.markers else {
            return;
        };
        let mut changed = m.clone();
        changed.set_side(bone, side);
        self.change_layout(format!("Set the side of {}", m.bones[bone].label), changed);
    }

    /// The Picked joint box in the Inspector's Check the joint markers step.
    pub(super) fn picked_joint_box(&mut self, ui: &mut egui::Ui) {
        let Some(m) = self.chars.doc.markers.clone() else {
            return;
        };
        if self.tool != Tool::AddJoints
            && ui
                .button("Pick Add joints")
                .note("Chooses the tool that adds joints where you click the model. Key: 4")
                .clicked()
        {
            self.tool = Tool::AddJoints;
        }
        let Some(id) = self
            .chars
            .selected_marker
            .map(|id| m.resolve(id))
            .filter(|id| id.bone < m.bones.len())
        else {
            ui.label(
                RichText::new("Click a dot to pick it. Then Add joints adds joints after it.")
                    .weak(),
            );
            return;
        };
        let bone = bone_of(id);
        let b = &m.bones[bone];
        ui.add_space(4.0);
        ui.label(RichText::new("Picked joint").strong());

        // Name: typed text is kept until Enter or clicking away.
        let mut edit = match self.chars.name_edit.take() {
            Some(e) if e.bone == bone => e,
            _ => NameEdit {
                bone,
                text: b.label.clone(),
            },
        };
        let mut commit = false;
        ui.horizontal(|ui| {
            ui.label("Name");
            let r = ui
                .text_edit_singleline(&mut edit.text)
                .note("The joint's name. It becomes the bone's name in the export, so Unity shows it too.");
            commit = r.lost_focus();
        });
        if commit {
            let text = edit.text.clone();
            self.rename_joint(bone, &text);
        } else {
            self.chars.name_edit = Some(edit);
        }

        // Joined to.
        let m = self.chars.doc.markers.clone().unwrap_or(m);
        let b = &m.bones[bone];
        if id.tip {
            ui.label(format!("End of {}", b.label));
        } else if b.start != Start::Own {
            ui.label(format!(
                "Branches from {}",
                b.parent
                    .map_or("nothing".into(), |p| m.bones[p].label.clone())
            ));
        } else if let Some(parent) = b.parent {
            let mut to = parent;
            ui.horizontal(|ui| {
                ui.label("Joined to");
                egui::ComboBox::from_id_salt(("joined_to", bone))
                    .selected_text(m.bones[parent].label.clone())
                    .show_ui(ui, |ui| {
                        for i in m.join_choices(bone) {
                            ui.selectable_value(&mut to, i, m.bones[i].label.clone());
                        }
                    })
                    .response
                    .note("The bone this joint hangs from. When that bone turns, this joint moves with it.");
            });
            if to != parent {
                self.rejoin_joint(bone, to);
            }
        } else {
            ui.label("The first joint: the skeleton starts here.");
        }

        // Side.
        let mut side = b.side;
        ui.horizontal(|ui| {
            ui.label("Side");
            for (s, label, note) in [
                (
                    Side::Left,
                    "Left",
                    "The model's own left, which is your right when it faces you.",
                ),
                (
                    Side::Middle,
                    "Middle",
                    "On the middle line, like a spine, neck or tail.",
                ),
                (
                    Side::Right,
                    "Right",
                    "The model's own right, which is your left when it faces you.",
                ),
            ] {
                ui.radio_value(&mut side, s, label).note(note);
            }
        });
        if side != b.side {
            self.set_joint_side(bone, side);
        }

        ui.horizontal(|ui| {
            if ui
                .button("Add a joint after it")
                .note("Adds a joint a short way past this one, joined to it. Move it with its handles after.")
                .clicked()
            {
                self.add_joint_after_picked();
            }
            if ui
                .button("Remove this joint")
                .note("Removes the joint. The joints after it join to the one before it. Key: Delete")
                .clicked()
            {
                self.remove_picked_joint();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::{CharacterDoc, RigStep};
    use crate::layout::{LayoutState, Mode};
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_anim::BodyType;

    /// An editor on Check the joint markers with the practice person's
    /// Two legs markers, Add joints picked.
    fn editor(name: &str) -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_joints_{}_{}_{}",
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
        let ch = tf_anim::samples::Sample::Person.build();
        let markers = tf_anim::rig::fit_markers(
            &ch.mesh,
            BodyType::TwoLegs,
            tf_anim::rig::FitOptions::default(),
        );
        a.restore_characters(CharacterDoc {
            character: Some(Arc::new(ch)),
            markers: Some(markers),
            step: RigStep::Markers,
            ..Default::default()
        });
        a.set_mode(Mode::Characters);
        a.tool = Tool::AddJoints;
        a
    }

    fn markers(a: &EditorApp) -> &Markers {
        a.chars.doc.markers.as_ref().unwrap()
    }

    fn find(a: &EditorApp, name: &str) -> usize {
        markers(a)
            .bones
            .iter()
            .position(|b| b.name == name)
            .unwrap()
    }

    #[test]
    fn clicking_the_model_adds_a_joint_inside_it() {
        let mut a = editor("add");
        let head = find(&a, "Head");
        a.chars.selected_marker = Some(MarkerId {
            bone: head,
            tip: true,
        });
        let top = markers(&a).tips[head];
        let count = markers(&a).bones.len();
        // A line from in front of the head, straight back through it.
        a.add_joint_at(top - Vec3::Y * 0.05 + Vec3::Z * 3.0, -Vec3::Z, None);
        let m = markers(&a);
        assert_eq!(m.bones.len(), count + 1, "a middle joint has no twin");
        let id = a.chars.selected_marker.unwrap();
        assert_eq!(id.bone, count, "the new joint is picked");
        let at = m.get(id);
        assert!(at.z.abs() < 0.12, "inside the head, not on its face: {at}");
        assert!(a.message.starts_with("Added Joint 1"), "{}", a.message);
        a.undo();
        assert_eq!(markers(&a).bones.len(), count);
    }

    #[test]
    fn nothing_is_added_without_a_picked_dot() {
        let mut a = editor("nopick");
        a.chars.selected_marker = None;
        let count = markers(&a).bones.len();
        a.add_joint_at(Vec3::new(0.0, 1.5, 3.0), -Vec3::Z, None);
        assert_eq!(markers(&a).bones.len(), count);
        assert!(a.message.contains("Click a dot first"));
    }

    #[test]
    fn a_missed_click_uses_the_fallback_point_and_mirror_adds_a_twin() {
        let mut a = editor("miss");
        a.chars.mirror = true;
        let hand = find(&a, "LeftHand");
        a.chars.selected_marker = Some(MarkerId {
            bone: hand,
            tip: true,
        });
        let count = markers(&a).bones.len();
        let past = markers(&a).tips[hand] + Vec3::X * 0.3;
        a.add_joint_at(past + Vec3::Z * 3.0, Vec3::Z, Some(past));
        let m = markers(&a);
        assert_eq!(m.bones.len(), count + 2, "the right hand got a twin");
        assert!(a.message.contains("twin"), "{}", a.message);
        assert_eq!(m.get(a.chars.selected_marker.unwrap()), past);
    }

    #[test]
    fn delete_removes_the_picked_joint_and_keeps_the_rest_joined() {
        let mut a = editor("remove");
        a.chars.mirror = false;
        let forearm = find(&a, "LeftLowerArm");
        a.chars.selected_marker = Some(MarkerId {
            bone: forearm,
            tip: false,
        });
        a.remove_picked_joint();
        let m = markers(&a);
        assert!(m.bones.iter().all(|b| b.name != "LeftLowerArm"));
        let hand = find(&a, "LeftHand");
        assert_eq!(m.bones[m.bones[hand].parent.unwrap()].name, "LeftUpperArm");
        assert_eq!(m.body, BodyType::Custom);
        assert_eq!(a.chars.selected_marker, None);
        assert!(
            a.message.starts_with("Removed Left forearm"),
            "{}",
            a.message
        );
        a.undo();
        assert!(markers(&a).bones.iter().any(|b| b.name == "LeftLowerArm"));
    }

    #[test]
    fn the_first_joint_says_why_it_stays() {
        let mut a = editor("first");
        a.chars.selected_marker = Some(MarkerId {
            bone: find(&a, "Hips"),
            tip: false,
        });
        let count = markers(&a).bones.len();
        a.remove_picked_joint();
        assert_eq!(markers(&a).bones.len(), count);
        assert!(a.message.contains("first joint"), "{}", a.message);
    }

    #[test]
    fn rename_rejoin_and_side_are_one_history_line_each() {
        let mut a = editor("edit");
        let shoulder = find(&a, "LeftShoulder");
        a.rename_joint(shoulder, "Left wing root");
        assert_eq!(markers(&a).bones[shoulder].label, "Left wing root");
        let hips = find(&a, "Hips");
        a.rejoin_joint(shoulder, hips);
        assert_eq!(markers(&a).bones[shoulder].parent, Some(hips));
        a.set_joint_side(shoulder, Side::Middle);
        assert_eq!(markers(&a).bones[shoulder].side, Side::Middle);
        a.undo();
        a.undo();
        a.undo();
        let m = markers(&a);
        assert_eq!(m.bones[shoulder].label, "Left shoulder");
        assert_eq!(m.bones[shoulder].side, Side::Left);
        assert_eq!(m.body, BodyType::TwoLegs);
    }

    #[test]
    fn adding_after_the_skeleton_is_made_makes_it_again() {
        let mut a = editor("rigged");
        let m = markers(&a).clone();
        if let Some(ch) = a.chars.doc.character_mut() {
            ch.rig(&m, tf_anim::weights::WeightOptions::default());
        }
        let bones = a.chars.doc.skeleton().unwrap().len();
        let head = find(&a, "Head");
        a.chars.selected_marker = Some(MarkerId {
            bone: head,
            tip: true,
        });
        let top = markers(&a).tips[head];
        a.add_joint_at(top + Vec3::Z * 3.0, -Vec3::Z, Some(top + Vec3::Y * 0.1));
        assert_eq!(a.chars.doc.skeleton().unwrap().len(), bones + 1);
        assert!(
            a.message.contains("made the skeleton again"),
            "{}",
            a.message
        );
        a.undo();
        assert_eq!(a.chars.doc.skeleton().unwrap().len(), bones);
    }
}
