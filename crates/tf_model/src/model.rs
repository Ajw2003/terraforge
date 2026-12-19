//! Models: a mesh with a place in the world and a list of modifiers.

use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::mesh::Mesh;
use crate::modifiers::{self, ModifierSlot};

/// Place, turn and size of a model in the world.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    pub fn from_matrix(m: Mat4) -> Self {
        let (scale, rotation, translation) = m.to_scale_rotation_translation();
        Self {
            translation,
            rotation,
            scale,
        }
    }
}

/// One model in the scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    /// Stays the same while the model exists (for selection and undo).
    pub id: u64,
    pub name: String,
    /// The shape as edited, before modifiers.
    pub mesh: Mesh,
    /// Applied top to bottom; the result is what is drawn and exported.
    pub modifiers: Vec<ModifierSlot>,
    pub transform: Transform,
    pub visible: bool,
}

impl Model {
    pub fn new(name: &str, mesh: Mesh) -> Self {
        Self {
            id: 0,
            name: name.into(),
            mesh,
            modifiers: Vec::new(),
            transform: Transform::default(),
            visible: true,
        }
    }

    /// The shape after every switched-on modifier. `others` finds other
    /// models (for Boolean).
    pub fn evaluated(&self, others: &dyn Fn(u64) -> Option<(Mesh, Mat4)>) -> Mesh {
        self.evaluated_noting(others).0
    }

    /// [`Model::evaluated`], also saying for each modifier whether it was
    /// held back or cut short for making too many faces.
    pub fn evaluated_noting(
        &self,
        others: &dyn Fn(u64) -> Option<(Mesh, Mat4)>,
    ) -> (Mesh, Vec<bool>) {
        modifiers::evaluate_noting(&self.mesh, &self.modifiers, self.transform.matrix(), others)
    }
}

/// All the models in a scene.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelList {
    pub models: Vec<Model>,
    /// Next id to hand out. Never goes back, also after undo.
    pub next_id: u64,
}

impl ModelList {
    /// Add a model; it gets a fresh id, which is returned.
    pub fn add(&mut self, mut model: Model) -> u64 {
        self.next_id += 1;
        model.id = self.next_id;
        self.models.push(model);
        self.next_id
    }

    pub fn get(&self, id: u64) -> Option<&Model> {
        self.models.iter().find(|m| m.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Model> {
        self.models.iter_mut().find(|m| m.id == id)
    }

    pub fn remove(&mut self, id: u64) -> Option<Model> {
        let i = self.models.iter().position(|m| m.id == id)?;
        Some(self.models.remove(i))
    }

    pub fn names(&self) -> Vec<String> {
        self.models.iter().map(|m| m.name.clone()).collect()
    }

    /// The evaluated shape of one model, with Boolean modifiers able to see
    /// the other models (one level deep, so two models cutting each other
    /// cannot loop forever).
    pub fn evaluated(&self, id: u64) -> Option<Mesh> {
        self.evaluated_noting(id).map(|(m, _)| m)
    }

    /// [`ModelList::evaluated`], also saying for each of the model's
    /// modifiers whether it was held back or cut short for making too many
    /// faces.
    pub fn evaluated_noting(&self, id: u64) -> Option<(Mesh, Vec<bool>)> {
        let m = self.get(id)?;
        let lookup = |other: u64| -> Option<(Mesh, Mat4)> {
            if other == id {
                return None;
            }
            let o = self.get(other)?;
            let none = |_: u64| None;
            Some((o.evaluated(&none), o.transform.matrix()))
        };
        Some(m.evaluated_noting(&lookup))
    }
}
