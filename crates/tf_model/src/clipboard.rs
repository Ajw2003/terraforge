//! Copy and paste for modeling.
//!
//! What can be copied:
//! - **Parts of a mesh** (picked faces, edges or points), pasted into the
//!   same model or another one, keeping their place in the world.
//! - **Whole models**, pasted into this scene or another one.
//! - **Settings from one model to others**: its modifier list, its
//!   materials, its place/turn/size, or its shading.
//!
//! The scene-wide clipboard (things and ground, from tf_select) holds whole
//! models as one more kind of thing; this module holds the pieces that only
//! make sense while modeling.

use std::collections::BTreeMap;

use glam::Mat4;
use serde::{Deserialize, Serialize};

use crate::mesh::{Edge, Face, MaterialSlot, Mesh};
use crate::model::Model;
use crate::modifiers::ModifierSlot;
use crate::select::MeshSelection;

/// Copy the picked part of a mesh into a mesh of its own. Faces come with
/// their corners; picked edges and points that are not part of a picked
/// face come as loose edges and points.
pub fn extract(mesh: &Mesh, sel: &MeshSelection) -> Mesh {
    let mut out = Mesh {
        materials: mesh.materials.clone(),
        ..Default::default()
    };
    let mut map: BTreeMap<u32, u32> = BTreeMap::new();
    let mut take = |v: u32, out: &mut Mesh| -> u32 {
        *map.entry(v)
            .or_insert_with(|| out.add_vertex(mesh.positions[v as usize]))
    };
    for &f in &sel.faces {
        let face = &mesh.faces[f as usize];
        let verts = face.verts.iter().map(|&v| take(v, &mut out)).collect();
        let mut nf = Face::like(face, verts);
        nf.uvs = face.uvs.clone();
        out.faces.push(nf);
    }
    let in_faces: std::collections::BTreeSet<Edge> = sel
        .faces
        .iter()
        .flat_map(|&f| mesh.faces[f as usize].edges().collect::<Vec<_>>())
        .collect();
    for &e in &sel.edges {
        if !in_faces.contains(&e) {
            let (a, b) = (take(e.0, &mut out), take(e.1, &mut out));
            out.loose_edges.insert(Edge::new(a, b));
        }
    }
    for &v in &sel.verts {
        take(v, &mut out);
    }
    for set in [(&mesh.seams, &mut out.seams), (&mesh.sharp, &mut out.sharp)] {
        for e in set.0 {
            if let (Some(&a), Some(&b)) = (map.get(&e.0), map.get(&e.1)) {
                set.1.insert(Edge::new(a, b));
            }
        }
    }
    out
}

/// One thing on the modeling clipboard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ModelClip {
    /// Picked parts, in world space so they land in the same place in
    /// another model.
    Geometry(Mesh),
    /// Whole models, with their modifiers and place.
    Models(Vec<Model>),
    /// Settings taken from one model.
    Settings(CopiedSettings),
}

impl ModelClip {
    /// Plain words for the status bar ("3 faces", "2 models").
    pub fn describe(&self) -> String {
        match self {
            ModelClip::Geometry(m) if !m.faces.is_empty() => plural(m.faces.len(), "face"),
            ModelClip::Geometry(m) if !m.loose_edges.is_empty() => {
                plural(m.loose_edges.len(), "edge")
            }
            ModelClip::Geometry(m) => plural(m.positions.len(), "point"),
            ModelClip::Models(list) => plural(list.len(), "model"),
            ModelClip::Settings(s) => s.describe(),
        }
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// Copy picked parts of `mesh`, which sits in the world at `to_world`.
pub fn copy_geometry(mesh: &Mesh, sel: &MeshSelection, to_world: Mat4) -> Option<ModelClip> {
    if sel.is_empty() {
        return None;
    }
    let mut part = extract(mesh, sel);
    part.transform(to_world);
    Some(ModelClip::Geometry(part))
}

/// Paste copied parts into `mesh`, which sits in the world at `to_world`.
/// The parts land where they were copied from (move them after). Returns
/// the pasted parts as the new selection.
pub fn paste_geometry(mesh: &mut Mesh, part: &Mesh, to_world: Mat4) -> MeshSelection {
    let mut local = part.clone();
    local.transform(to_world.inverse());
    let (v0, f0) = mesh.append(&local);
    if !local.faces.is_empty() {
        MeshSelection::from_faces(mesh, f0..mesh.faces.len() as u32)
    } else {
        MeshSelection::from_verts(mesh, v0..mesh.positions.len() as u32)
    }
}

/// Which settings "Copy settings" takes. The defaults are the ones people
/// copy most often.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsPick {
    pub modifiers: bool,
    pub materials: bool,
    pub place: bool,
    pub turn: bool,
    pub size: bool,
    pub shading: bool,
}

impl Default for SettingsPick {
    fn default() -> Self {
        Self {
            modifiers: true,
            materials: true,
            place: false,
            turn: false,
            size: false,
            shading: false,
        }
    }
}

/// Settings taken from one model, ready to paste onto others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CopiedSettings {
    pub from: String,
    pub modifiers: Option<Vec<ModifierSlot>>,
    pub materials: Option<Vec<MaterialSlot>>,
    pub place: Option<glam::Vec3>,
    pub turn: Option<glam::Quat>,
    pub size: Option<glam::Vec3>,
    /// Smooth shading on all faces, and the hard-edge angle if auto smooth.
    pub shading: Option<bool>,
}

impl CopiedSettings {
    pub fn take(model: &Model, pick: SettingsPick) -> Self {
        let smooth = model.mesh.faces.iter().filter(|f| f.smooth).count() * 2
            >= model.mesh.faces.len().max(1);
        Self {
            from: model.name.clone(),
            modifiers: pick.modifiers.then(|| model.modifiers.clone()),
            materials: pick.materials.then(|| model.mesh.materials.clone()),
            place: pick.place.then_some(model.transform.translation),
            turn: pick.turn.then_some(model.transform.rotation),
            size: pick.size.then_some(model.transform.scale),
            shading: pick.shading.then_some(smooth),
        }
    }

    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(m) = &self.modifiers {
            parts.push(plural(m.len(), "modifier"));
        }
        if let Some(m) = &self.materials {
            parts.push(plural(m.len(), "material"));
        }
        if self.place.is_some() {
            parts.push("place".into());
        }
        if self.turn.is_some() {
            parts.push("turn".into());
        }
        if self.size.is_some() {
            parts.push("size".into());
        }
        if self.shading.is_some() {
            parts.push("shading".into());
        }
        format!("settings from {} ({})", self.from, parts.join(", "))
    }

    /// Put these settings on a model. Modifiers and materials replace the
    /// model's own (faces keep their slot numbers where they still exist).
    pub fn apply_to(&self, model: &mut Model) {
        if let Some(m) = &self.modifiers {
            model.modifiers = m.clone();
        }
        if let Some(m) = &self.materials {
            model.mesh.materials = m.clone();
            model.mesh.fix_material_slots();
        }
        if let Some(p) = self.place {
            model.transform.translation = p;
        }
        if let Some(r) = self.turn {
            model.transform.rotation = r;
        }
        if let Some(s) = self.size {
            model.transform.scale = s;
        }
        if let Some(smooth) = self.shading {
            for f in &mut model.mesh.faces {
                f.smooth = smooth;
            }
        }
    }
}

/// Copy whole models.
pub fn copy_models(models: &[&Model]) -> Option<ModelClip> {
    (!models.is_empty()).then(|| ModelClip::Models(models.iter().map(|m| (*m).clone()).collect()))
}

/// The models to add when pasting, moved by `offset` (world metres) and
/// with fresh names if a name is already taken.
pub fn paste_models(copied: &[Model], offset: glam::Vec3, taken: &[String]) -> Vec<Model> {
    let mut names: Vec<String> = taken.to_vec();
    copied
        .iter()
        .map(|m| {
            let mut m = m.clone();
            m.transform.translation += offset;
            m.name = unique_name(&m.name, &names);
            names.push(m.name.clone());
            m
        })
        .collect()
}

/// "Crate" -> "Crate 2" (or the next free number).
pub fn unique_name(name: &str, taken: &[String]) -> String {
    if !taken.iter().any(|t| t == name) {
        return name.to_string();
    }
    let base = match name.rsplit_once(' ') {
        Some((b, n)) if n.parse::<u32>().is_ok() => b,
        _ => name,
    };
    (2..)
        .map(|i| format!("{base} {i}"))
        .find(|n| !taken.iter().any(|t| t == n))
        .unwrap()
}

/// Turn a copied model into world-space geometry (for pasting a whole
/// model into another model as parts).
pub fn model_as_geometry(model: &Model) -> Mesh {
    let mut m = model.mesh.clone();
    m.transform(model.transform.matrix());
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::Modifier;
    use crate::primitives::cube;
    use glam::Vec3;

    #[test]
    fn faces_paste_into_another_model_in_the_same_world_place() {
        let a = cube(1.0);
        let top = (0..6).find(|&f| a.face_normal(f).y > 0.9).unwrap();
        let sel = MeshSelection::from_faces(&a, [top]);
        let a_at = Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0));
        let Some(ModelClip::Geometry(part)) = copy_geometry(&a, &sel, a_at) else {
            panic!()
        };
        let mut b = cube(1.0);
        let b_at = Mat4::from_translation(Vec3::new(-5.0, 0.0, 0.0));
        let pasted = paste_geometry(&mut b, &part, b_at);
        assert_eq!(b.faces.len(), 7);
        assert_eq!(pasted.faces.len(), 1);
        let f = *pasted.faces.iter().next().unwrap();
        // In b's space the face sits 10 m to the right.
        assert!((b.face_center(f) - Vec3::new(10.0, 0.5, 0.0)).length() < 1e-5);
    }

    #[test]
    fn settings_copy_modifiers_and_materials() {
        let mut a = Model::new("Crate", cube(1.0));
        a.modifiers
            .push(ModifierSlot::new(Modifier::default_bevel()));
        a.mesh.materials[0].name = "Wood".into();
        let mut b = Model::new("Barrel", cube(1.0));
        let s = CopiedSettings::take(&a, SettingsPick::default());
        s.apply_to(&mut b);
        assert_eq!(b.modifiers.len(), 1);
        assert_eq!(b.mesh.materials[0].name, "Wood");
        assert!(s.describe().contains("1 modifier"));
    }

    #[test]
    fn pasted_models_get_new_names() {
        let a = Model::new("Crate", cube(1.0));
        let out = paste_models(&[a], Vec3::X, &["Crate".into(), "Crate 2".into()]);
        assert_eq!(out[0].name, "Crate 3");
    }
}
