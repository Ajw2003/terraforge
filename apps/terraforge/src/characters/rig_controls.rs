//! IK and FK controls like Eden's Blender plugin: the buttons per arm, leg
//! and back, and the shapes the 3D view draws and drags (square hand and
//! foot controls, diamonds for elbows and knees, joint circles, and the
//! ring on the ground). The maths is in `tf_anim::controls`.

use crate::app::EditorApp;
use crate::help::Note;
use eframe::egui::{self, RichText};
use std::sync::Arc;
use tf_anim::controls::{self, Chain, ChainMode, GroundRing, IkControl};
use tf_anim::{Pose, Skeleton};
use tf_core::glam::Vec3;

/// Something the mouse can grab in the view, besides a bone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// The square at a hand, foot or the base of the neck (IK).
    Target(Chain),
    /// The diamond that says which way the elbow, knee or back folds (IK).
    Pole(Chain),
    /// The ring on the ground that carries the whole character.
    Ring,
}

impl Handle {
    pub fn label(self) -> String {
        match self {
            Self::Target(c) => format!("Control for the {} (IK)", c.end_label()),
            Self::Pole(c) => format!("Which way the {} bends (IK)", c.fold_label()),
            Self::Ring => "Ground ring: moves the whole character".to_owned(),
        }
    }
}

/// The controls of one pose, read fresh from it.
pub struct Controls {
    pub ik: Vec<IkControl>,
    pub ring: Option<GroundRing>,
}

/// Points around a circle in 3D, for drawing and picking.
pub fn circle_points(centre: Vec3, normal: Vec3, radius: f32, count: usize) -> Vec<Vec3> {
    let n = normal.normalize_or(Vec3::Y);
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    (0..=count)
        .map(|i| {
            let a = i as f32 / count as f32 * std::f32::consts::TAU;
            centre + (u * a.cos() + v * a.sin()) * radius
        })
        .collect()
}

impl EditorApp {
    /// True when the character has the Humanoid arms, legs and back the
    /// controls need (a two-legged auto rig, or a file with those bones).
    pub fn has_rig_controls(&self) -> bool {
        self.chars
            .doc
            .skeleton()
            .is_some_and(|s| Chain::ALL.iter().any(|c| c.bones(s).is_some()))
    }

    /// The IK squares and diamonds for the chains in IK, and the ground ring.
    pub fn rig_controls(&self, skel: &Skeleton, pose: &Pose) -> Controls {
        let modes = self.chars.doc.chain_modes;
        Controls {
            ik: Chain::ALL
                .into_iter()
                .filter(|c| modes.get(*c) == ChainMode::Ik)
                .filter_map(|c| controls::ik_control(skel, pose, c))
                .collect(),
            ring: controls::ground_ring(skel, pose),
        }
    }

    /// After a drag or a gizmo change of `moved` bones, put every leg in IK
    /// back where its foot was in `before`, except legs that were moved
    /// themselves. Returns the leg bones it bent.
    pub fn hold_feet_after(
        &self,
        skel: &Skeleton,
        before: &Pose,
        pose: &mut Pose,
        moved: &[usize],
    ) -> Vec<usize> {
        if !self.has_rig_controls() {
            return Vec::new();
        }
        let skip: Vec<Chain> = [Chain::LeftLeg, Chain::RightLeg]
            .into_iter()
            .filter(|c| {
                c.bones(skel)
                    .is_some_and(|b| b.iter().any(|x| moved.contains(x)))
            })
            .collect();
        controls::hold_feet(skel, &self.chars.doc.chain_modes, before, pose, &skip)
    }

    /// Keep the joint circle sizes up to date with the character.
    pub fn refresh_joint_rings(&mut self) {
        let Some(ch) = &self.chars.doc.character else {
            self.chars.joint_rings = None;
            return;
        };
        let key = Arc::as_ptr(ch) as usize;
        if self
            .chars
            .joint_rings
            .as_ref()
            .is_some_and(|(k, _)| *k == key)
        {
            return;
        }
        self.chars.joint_rings = Some((key, controls::joint_ring_sizes(ch)));
    }

    /// "Arms, legs and back": IK or FK for each, like the plugin's Rig tab.
    pub fn chain_modes_ui(&mut self, ui: &mut egui::Ui) {
        let Some(skel) = self.chars.doc.skeleton().cloned() else {
            return;
        };
        let chains: Vec<Chain> = Chain::ALL
            .into_iter()
            .filter(|c| c.bones(&skel).is_some())
            .collect();
        if chains.is_empty() {
            return;
        }
        ui.label(RichText::new("Arms, legs and back").strong())
            .note(
                "IK: drag the square at the hand or foot and the arm or leg bends to reach it; \
                 the diamond sets which way the elbow or knee points. \
                 FK: turn each bone on its own by dragging it. Switching keeps the pose.",
            );
        for chain in chains {
            ui.horizontal(|ui| {
                ui.add_sized([90.0, 20.0], egui::Label::new(chain.label()));
                for mode in [ChainMode::Ik, ChainMode::Fk] {
                    let on = self.chars.doc.chain_modes.get(chain) == mode;
                    let help = match mode {
                        ChainMode::Ik => format!(
                            "Pose the {} by its control: drag the square, and the diamond for the bend.",
                            chain.label().to_lowercase()
                        ),
                        ChainMode::Fk => format!(
                            "Pose the {} one bone at a time: drag each bone's circle.",
                            chain.label().to_lowercase()
                        ),
                    };
                    if ui
                        .selectable_label(on, mode.label())
                        .note(help)
                        .clicked()
                        && !on
                    {
                        let what = match mode {
                            ChainMode::Ik => "its control (IK)",
                            ChainMode::Fk => "each bone (FK)",
                        };
                        self.character_change(
                            format!("{} now poses by {what}", chain.label()),
                            |d| d.chain_modes.set(chain, mode),
                        );
                    }
                }
            });
        }
    }
}
