use crate::clip::Clip;
use crate::library;
use crate::mesh::{Mesh, Skin};
use crate::pose::Pose;
use crate::rig::{self, BodyType, Markers};
use crate::skeleton::Skeleton;
use crate::transform::Transform;
use crate::weights::{self, WeightOptions};
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// A pose the user saved by name. Bones are found by name, so it still fits
/// if the skeleton is rebuilt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedPose {
    pub name: String,
    pub bones: Vec<(String, Transform)>,
}

impl SavedPose {
    pub fn capture(name: &str, skeleton: &Skeleton, pose: &Pose) -> Self {
        Self {
            name: name.into(),
            bones: skeleton
                .bones
                .iter()
                .zip(&pose.local)
                .map(|(b, t)| (b.name.clone(), *t))
                .collect(),
        }
    }

    pub fn to_pose(&self, skeleton: &Skeleton) -> Pose {
        let mut pose = Pose::rest(skeleton);
        for (name, t) in &self.bones {
            if let Some(i) = skeleton.find(name) {
                pose.local[i] = *t;
            }
        }
        pose
    }
}

/// A model plus everything that makes it move.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub name: String,
    /// Where it came from: a file path, or "built in".
    pub source: String,
    pub mesh: Mesh,
    pub skeleton: Option<Skeleton>,
    pub skin: Option<Skin>,
    pub body: Option<BodyType>,
    pub clips: Vec<Clip>,
    pub saved_poses: Vec<SavedPose>,
    /// True when the skeleton came with the file rather than from auto-rigging.
    pub skeleton_from_file: bool,
}

impl Character {
    pub fn from_mesh(name: &str, mesh: Mesh) -> Self {
        Self {
            name: name.into(),
            source: "built in".into(),
            mesh,
            skeleton: None,
            skin: None,
            body: None,
            clips: Vec::new(),
            saved_poses: Vec::new(),
            skeleton_from_file: false,
        }
    }

    pub fn is_rigged(&self) -> bool {
        match (&self.skeleton, &self.skin) {
            (Some(s), Some(k)) => k.is_valid_for(&self.mesh, s.len()),
            _ => false,
        }
    }

    /// Height in metres.
    pub fn height(&self) -> f32 {
        let (lo, hi) = self.mesh.bounds();
        (hi.y - lo.y).max(0.0)
    }

    pub fn rest_pose(&self) -> Option<Pose> {
        self.skeleton.as_ref().map(Pose::rest)
    }

    /// Positions and normals in `pose`. Without a rig, the mesh as it is.
    pub fn deformed(&self, pose: Option<&Pose>) -> (Vec<Vec3>, Vec<Vec3>) {
        match (&self.skeleton, &self.skin, pose) {
            (Some(s), Some(k), Some(p)) if self.is_rigged() && p.local.len() == s.len() => {
                k.deform(&self.mesh, &p.skin_matrices(s, &k.inverse_bind))
            }
            _ => (self.mesh.positions.clone(), self.mesh.normals.clone()),
        }
    }

    /// Turn the model a quarter turn to the left (seen from above). Only for
    /// models without a skeleton, to make them face forward before rigging.
    pub fn turn_quarter(&mut self) -> bool {
        if self.skeleton.is_some() {
            return false;
        }
        let (lo, hi) = self.mesh.bounds();
        let c = (lo + hi) * 0.5;
        let m = Mat4::from_translation(c)
            * Mat4::from_quat(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
            * Mat4::from_translation(-c);
        self.mesh.transform(m);
        true
    }

    /// Lay the model's side down to stand it up, for models made lying down
    /// (Z up files). Only before rigging.
    pub fn stand_up(&mut self) -> bool {
        if self.skeleton.is_some() {
            return false;
        }
        let (lo, hi) = self.mesh.bounds();
        let c = (lo + hi) * 0.5;
        let m = Mat4::from_translation(c)
            * Mat4::from_quat(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
            * Mat4::from_translation(-c);
        self.mesh.transform(m);
        true
    }

    /// Make the skeleton from markers, work out skin weights, and add
    /// starter clips that suit the body type.
    pub fn rig(&mut self, markers: &Markers, options: WeightOptions) {
        let skeleton = rig::build_skeleton(markers);
        self.skin = Some(weights::auto_weights(&self.mesh, &skeleton, options));
        self.clips = library::starter_clips(&skeleton, markers.body);
        self.body = Some(markers.body);
        self.skeleton = Some(skeleton);
        self.skeleton_from_file = false;
    }

    /// Make the skeleton and skin again from moved joint markers, keeping
    /// the clips. A ready-made clip that was never changed is made again
    /// for the new skeleton, since its keys hold the old bone positions;
    /// a clip that was changed keeps its keys as they are.
    pub fn refit(&mut self, markers: &Markers, options: WeightOptions) {
        let body = self.body.unwrap_or(markers.body);
        let old = self
            .skeleton
            .as_ref()
            .map(|s| library::starter_clips(s, body))
            .unwrap_or_default();
        let skeleton = rig::build_skeleton(markers);
        let new = library::starter_clips(&skeleton, body);
        for clip in &mut self.clips {
            if old.contains(clip)
                && let Some(fresh) = new.iter().find(|n| n.name == clip.name)
            {
                *clip = fresh.clone();
            }
        }
        self.skin = Some(weights::auto_weights(&self.mesh, &skeleton, options));
        self.body = Some(markers.body);
        self.skeleton = Some(skeleton);
        self.skeleton_from_file = false;
    }

    /// Remove the skeleton and skin, keeping the model.
    pub fn unrig(&mut self) {
        self.skeleton = None;
        self.skin = None;
        self.body = None;
        self.clips.clear();
        self.saved_poses.clear();
        self.skeleton_from_file = false;
    }

    /// One line for the user: size, bones and clips.
    pub fn summary(&self) -> String {
        let mut s = format!(
            "{} points, {} triangles, {:.2} m tall",
            self.mesh.vertex_count(),
            self.mesh.triangle_count(),
            self.height()
        );
        if let Some(sk) = &self.skeleton {
            s.push_str(&format!(", {} bones", sk.len()));
        }
        if !self.clips.is_empty() {
            s.push_str(&format!(", {} clips", self.clips.len()));
        }
        s
    }
}
