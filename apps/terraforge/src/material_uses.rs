//! Materials on scene parts: which placed object, character and ground
//! layer uses which material, the "Use this material on" list in Materials
//! mode, and sending the materials to the 3D view.
//!
//! The choices are kept in `materials/object_materials.json` (a key to a
//! material file name), go into the one undo list, and are written into the
//! Unity exports. Keys: a library object's key (like `builtin:rock`) for
//! every placed copy of it, `character:<name>` for a character and
//! `ground:<layer name>` for a paint layer.
//!
//! Placed objects get box-projected texture coordinates in the 3D view,
//! because imported models carry none of their own. Characters get the same
//! projection made once on their rest shape ([`tf_material::box_unwrap`]),
//! so pictures stay on the skin when they move. Ground layers repeat every
//! 2 metres along x and z.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};
use tf_assets::Library;
use tf_material::{ImageStore, Material, SceneMaterial, scene_material};
use tf_render::ViewportRenderer;
use tf_render::wgpu;

use crate::app::EditorApp;
use crate::graph_view::Copied;
use crate::help::Note;
use crate::history::Snapshot;
use crate::materials::{MaterialEntry, MaterialsState};

/// Library object key (like `builtin:rock`) to material file name without
/// its extension (like `Mossy_rock`).
pub type MaterialUses = BTreeMap<String, String>;

pub const USES_FILE: &str = "object_materials.json";

/// The `MaterialUses` key for a character.
pub fn character_key(name: &str) -> String {
    format!("character:{name}")
}

/// The `MaterialUses` key for a ground paint layer.
pub fn ground_key(layer: &str) -> String {
    format!("ground:{layer}")
}

/// Points of a mesh that has texture positions of its own (such as a
/// modelled mesh), ready for `ViewportRenderer::set_material_mesh`. `uvs` have
/// (0, 0) at the bottom-left of a picture, as `tf_model` keeps them; the
/// material reads them top-left first, like the glTF export.
// Model mode calls this once it is in main; the allow can go then.
#[allow(dead_code)]
pub fn uv_mesh_vertices(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    colour: [f32; 3],
) -> Vec<tf_render::MaterialMeshVertex> {
    positions
        .iter()
        .zip(normals)
        .zip(uvs)
        .map(|((p, n), uv)| tf_render::MaterialMeshVertex {
            position: *p,
            normal: *n,
            color: colour,
            uv: [uv[0], 1.0 - uv[1]],
            ..Default::default()
        })
        .collect()
}

/// The name a material is known by in `MaterialUses`: its file name
/// without the extension. It stays the same when the material is renamed.
pub fn material_key(entry: &MaterialEntry) -> String {
    entry
        .file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_owned()
}

/// What a material made for the 3D view was made from, so it is only
/// made again when something changed.
struct Built {
    material: Material,
    generation: u64,
    result: Result<SceneMaterial, String>,
}

#[derive(Default)]
pub struct UsesState {
    pub map: MaterialUses,
    /// As last recorded in History and saved.
    committed: MaterialUses,
    file: PathBuf,
    built: HashMap<PathBuf, Built>,
    /// What each object mesh is drawn with now, by library index.
    on_gpu: HashMap<u32, Option<u64>>,
    /// Problems already shown, so each is said once.
    reported: HashSet<String>,
    /// The ground layers last sent to the 3D view: layer index and material key.
    ground_on_gpu: Option<Vec<(usize, u64)>>,
}

impl UsesState {
    pub fn load(folder: &Path) -> (Self, Option<String>) {
        let file = folder.join(USES_FILE);
        let (map, problem) = match std::fs::read_to_string(&file) {
            Ok(text) => match serde_json::from_str::<MaterialUses>(&text) {
                Ok(map) => (map, None),
                Err(e) => (
                    MaterialUses::new(),
                    Some(format!("Could not read {}: {e}", file.display())),
                ),
            },
            Err(_) => (MaterialUses::new(), None),
        };
        let state = Self {
            committed: map.clone(),
            map,
            file,
            ..Default::default()
        };
        (state, problem)
    }

    fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.map).map_err(|e| e.to_string())?;
        if let Some(dir) = self.file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(&self.file, text)
            .map_err(|e| format!("Could not save {}: {e}", self.file.display()))
    }

    /// Set or clear (`None`) the material for one key, and save. The caller
    /// records the undo step with the map as it was before.
    pub fn set_use(&mut self, key: String, material: Option<String>) -> Result<(), String> {
        match material {
            Some(m) => self.map.insert(key, m),
            None => self.map.remove(&key),
        };
        self.committed = self.map.clone();
        self.save()
    }

    /// A ground layer was renamed or copied: give `to` the material `from`
    /// uses, if any, and save. With `keep_old` false, `from` loses it.
    pub fn copy_use(&mut self, from: &str, to: &str, keep_old: bool) -> Result<(), String> {
        let Some(m) = self.map.get(from).cloned() else {
            return Ok(());
        };
        if !keep_old {
            self.map.remove(from);
        }
        self.set_use(to.to_owned(), Some(m))
    }

    /// After undo or redo replaced `map`.
    pub fn after_undo(&mut self) -> Result<(), String> {
        self.committed = self.map.clone();
        self.save()
    }

    /// The material `object_key` uses, if it is in the library.
    pub fn material_for<'a>(
        &self,
        library: &'a [MaterialEntry],
        object_key: &str,
    ) -> Option<&'a MaterialEntry> {
        let wanted = self.map.get(object_key)?;
        library.iter().find(|e| material_key(e) == *wanted)
    }

    /// The 3D view's copy of `entry`, made again only when it changed.
    fn scene_material(
        &mut self,
        entry: &MaterialEntry,
        images: &mut ImageStore,
    ) -> &Result<SceneMaterial, String> {
        let fresh = self
            .built
            .get(&entry.file)
            .is_some_and(|b| b.material == entry.material && b.generation == images.generation);
        if !fresh {
            let result = scene_material(&entry.material, images);
            self.built.insert(
                entry.file.clone(),
                Built {
                    material: entry.material.clone(),
                    generation: images.generation,
                    result,
                },
            );
        }
        &self.built[&entry.file].result
    }
}

impl MaterialsState {
    /// The 3D view's copy of the material used by `use_key`, if any. A
    /// problem with it is added to `problems` once, naming `what`.
    pub fn scene_for(
        &mut self,
        use_key: &str,
        what: &str,
        problems: &mut Vec<String>,
    ) -> Option<&SceneMaterial> {
        let stem = self.uses.map.get(use_key)?.clone();
        self.scene_named(&stem, what, problems)
    }

    /// The 3D view's copy of the material whose file name without its
    /// extension is `stem` (what [`material_key`] gives, and what a modelled
    /// mesh's material slot keeps in `node_material`), if it is in the
    /// library. A problem with it is added to `problems` once, naming `what`.
    pub fn scene_named(
        &mut self,
        stem: &str,
        what: &str,
        problems: &mut Vec<String>,
    ) -> Option<&SceneMaterial> {
        let uses = &mut self.uses;
        let entry = self.library.iter().find(|e| material_key(e) == stem)?;
        let file = entry.file.clone();
        if let Err(e) = uses.scene_material(entry, &mut self.images) {
            let text = format!("{} cannot be shown on {what} yet: {e}", entry.material.name);
            if uses.reported.insert(text.clone()) {
                problems.push(text);
            }
            return None;
        }
        uses.built.get(&file)?.result.as_ref().ok()
    }

    /// Send the ground layers that use a material to the 3D view, with how
    /// much of each is painted where. Sent again when the paint changed
    /// (`paint_changed`) or the materials did.
    pub fn upload_ground(
        &mut self,
        paint: &tf_terrain::PaintLayers,
        renderer: &mut ViewportRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        paint_changed: bool,
    ) -> Vec<String> {
        let mut problems = Vec::new();
        let mut chosen: Vec<(usize, u64)> = Vec::new();
        for (i, layer) in paint.layers().iter().enumerate() {
            let what = format!("the {} ground layer", layer.name);
            if let Some(scene) = self.scene_for(&ground_key(&layer.name), &what, &mut problems) {
                chosen.push((i, scene.key));
            }
        }
        if !paint_changed && self.uses.ground_on_gpu.as_ref() == Some(&chosen) {
            return problems;
        }
        let layers: Vec<usize> = chosen.iter().map(|(i, _)| *i).collect();
        let covers = paint.material_cover(&layers);
        let mut scenes: Vec<&SceneMaterial> = Vec::new();
        for (i, _) in &chosen {
            let name = &paint.layers()[*i].name;
            let found = self
                .uses
                .material_for(&self.library, &ground_key(name))
                .and_then(|e| self.uses.built.get(&e.file))
                .and_then(|b| b.result.as_ref().ok());
            if let Some(scene) = found {
                scenes.push(scene);
            }
        }
        let list: Vec<(&SceneMaterial, &[u8])> = scenes
            .into_iter()
            .zip(covers.iter().map(|c| c.as_slice()))
            .collect();
        for e in renderer.set_ground_materials(
            device,
            queue,
            paint.width() as u32,
            paint.depth() as u32,
            &list,
        ) {
            if self.uses.reported.insert(e.clone()) {
                problems.push(e);
            }
        }
        self.uses.ground_on_gpu = Some(chosen);
        problems
    }

    /// Send each object's material to the 3D view, when it changed.
    /// Returns problems to show, each once.
    pub fn upload_to_objects(
        &mut self,
        objects: &Library,
        renderer: &mut ViewportRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Vec<String> {
        let mut problems = Vec::new();
        let uses = &mut self.uses;
        // Forget materials nothing uses any more.
        let wanted: HashSet<PathBuf> = uses
            .map
            .values()
            .filter_map(|m| self.library.iter().find(|e| material_key(e) == *m))
            .map(|e| e.file.clone())
            .collect();
        uses.built.retain(|file, _| wanted.contains(file));
        for asset in objects.iter() {
            let id = asset.id.0;
            if !renderer.has_object_mesh(id) {
                continue;
            }
            let entry = uses.material_for(&self.library, &asset.key);
            let key = match entry {
                None => None,
                Some(entry) => match uses.scene_material(entry, &mut self.images) {
                    Ok(scene) => Some(scene.key),
                    Err(e) => {
                        let text = format!(
                            "{} cannot be shown on {} yet: {e}",
                            entry.material.name, asset.name
                        );
                        if uses.reported.insert(text.clone()) {
                            problems.push(text);
                        }
                        None
                    }
                },
            };
            if uses.on_gpu.get(&id) == Some(&key) {
                continue;
            }
            let scene = entry
                .and_then(|e| uses.built.get(&e.file))
                .and_then(|b| b.result.as_ref().ok())
                .filter(|_| key.is_some());
            if let Err(e) = renderer.set_object_material(device, queue, id, scene) {
                let name = entry
                    .map(|e| e.material.name.as_str())
                    .unwrap_or("A material");
                let text = format!("{name} cannot be shown on {}: {e}", asset.name);
                if uses.reported.insert(text.clone()) {
                    problems.push(text);
                }
            }
            uses.on_gpu.insert(id, key);
        }
        problems
    }
}

impl EditorApp {
    /// "Use this material on": tick the placed objects, the character and
    /// the ground layers that should be drawn with the current material.
    pub fn material_uses_section(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(
                "Ticked parts of the scene are drawn with this material in the 3D view, and the \
                 Unity exports carry the choice. Each part uses one material at a time.",
            )
            .weak(),
        );
        let current = material_key(&self.materials.library[self.materials.current]);
        let current_name = self.materials.material().name.clone();

        // (group heading, key, name shown, what ticking does)
        let mut rows: Vec<(&str, String, String, String)> = Vec::new();
        for asset in self.scatter.library.iter() {
            rows.push((
                "Placed objects",
                asset.key.clone(),
                asset.name.clone(),
                format!("Draw every placed {} with {current_name}.", asset.name),
            ));
        }
        if let Some(ch) = &self.chars.doc.character {
            rows.push((
                "Character",
                character_key(&ch.name),
                ch.name.clone(),
                format!("Draw {} with {current_name}.", ch.name),
            ));
        }
        for layer in self.paint.layers() {
            rows.push((
                "Ground layers",
                ground_key(&layer.name),
                layer.name.clone(),
                format!(
                    "Draw the ground painted with {} with {current_name}.",
                    layer.name
                ),
            ));
        }

        let mut change: Option<(String, String, bool)> = None;
        // The copied material, if it is still in the library: (key, name).
        let copied_key = match &self.materials.copied {
            Some(Copied::Whole(c)) => self
                .materials
                .library
                .iter()
                .find(|e| material_key(e) == c.key)
                .map(|e| (c.key.clone(), e.material.name.clone())),
            _ => None,
        };
        let mut part_pick: Option<(String, String, PartAction)> = None;
        let mut heading = "";
        for (group, key, name, does) in &rows {
            if *group != heading {
                heading = group;
                ui.add_space(4.0);
                ui.label(RichText::new(*group).small());
            }
            let used = self.materials.uses.map.get(key);
            let mut on = used == Some(&current);
            let help = match used.filter(|u| **u != current) {
                Some(other) => {
                    let other = self
                        .materials
                        .library
                        .iter()
                        .find(|e| material_key(e) == *other)
                        .map(|e| e.material.name.clone())
                        .unwrap_or_else(|| format!("{other} (no longer in the library)"));
                    format!("Uses {other} now. Ticking moves it to {current_name}.")
                }
                None => does.clone(),
            };
            let row = ui
                .checkbox(&mut on, name)
                .note(format!("{help} Right-click to copy or paste its material."));
            if row.changed() {
                change = Some((key.clone(), name.clone(), on));
            }
            row.context_menu(|ui| {
                if let Some(a) = part_menu(ui, used.is_some(), copied_key.is_some()) {
                    part_pick = Some((key.clone(), name.clone(), a));
                    ui.close();
                }
            });
        }
        if self.chars.doc.character.is_none() {
            ui.label(
                RichText::new(
                    "A character shows here once one is loaded in Characters and Rigging.",
                )
                .small()
                .weak(),
            );
        }
        match part_pick {
            Some((key, part, PartAction::Copy)) => {
                let used = self.materials.uses.map.get(&key).cloned();
                match used.and_then(|k| {
                    self.materials
                        .library
                        .iter()
                        .position(|e| material_key(e) == k)
                }) {
                    Some(i) => self.copy_whole_material(ui.ctx(), i),
                    None => {
                        self.message =
                            format!("{part} uses a material that is no longer in the library.")
                    }
                }
            }
            Some((key, part, PartAction::Paste)) => {
                if let Some((material, material_name)) = copied_key.clone() {
                    self.use_material_on(key, &part, material, &material_name);
                }
            }
            None => {}
        }
        if let Some((key, part_name, on)) = change {
            let uses = &mut self.materials.uses;
            let before = uses.map.clone();
            let label = if on {
                uses.map.insert(key, current.clone());
                format!("Used {current_name} on {part_name}")
            } else {
                uses.map.remove(&key);
                format!("Stopped using {current_name} on {part_name}")
            };
            uses.committed = uses.map.clone();
            if let Err(e) = uses.save() {
                self.notices.push(e);
            }
            self.history.push(label, Snapshot::material_uses(before));
        }
        ui.label(
            RichText::new(
                "Pictures are laid onto objects and characters from the sides of a box, \
                 and onto the ground from above, repeating every metre (every 2 metres on the ground).",
            )
            .small()
            .weak(),
        );
    }
}

/// A pick from the right-click menu of a part under "Use this material on".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PartAction {
    Copy,
    Paste,
}

/// `has_material`: the part uses a material; `pasteable`: a material from
/// the library has been copied.
fn part_menu(ui: &mut egui::Ui, has_material: bool, pasteable: bool) -> Option<PartAction> {
    if ui
        .add_enabled(has_material, egui::Button::new("Copy its material"))
        .note(
            "Copies the material this part uses, to paste onto another part or as a new material.",
        )
        .disabled_note("This part uses no material yet.")
        .clicked()
    {
        return Some(PartAction::Copy);
    }
    if ui
        .add_enabled(pasteable, egui::Button::new("Paste material"))
        .note("Draws this part with the copied material. You can undo this.")
        .disabled_note(
            "Copy a material first: right-click one in the list, or a part that uses one.",
        )
        .clicked()
    {
        return Some(PartAction::Paste);
    }
    None
}

impl EditorApp {
    /// The Material slot of a picked object or character: which material
    /// it is drawn with, picked from the materials made in Materials mode,
    /// like a renderer's material slot in Unity's Inspector or Unreal's
    /// Details panel. `part` names what it changes ("every Rock").
    pub fn material_slot(&mut self, ui: &mut egui::Ui, key: String, part: &str) {
        let used = self.materials.uses.map.get(&key).cloned();
        let names: Vec<(String, String)> = self
            .materials
            .library
            .iter()
            .map(|e| (material_key(e), e.material.name.clone()))
            .collect();
        let shown = used
            .as_ref()
            .and_then(|k| names.iter().find(|(nk, _)| nk == k).map(|(_, n)| n.clone()))
            .unwrap_or_else(|| "Its own look".to_owned());
        let mut pick: Option<Option<(String, String)>> = None;
        ui.horizontal(|ui| {
            ui.label("Material");
            egui::ComboBox::from_id_salt(("material_slot", &key))
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(used.is_none(), "Its own look").clicked() {
                        pick = Some(None);
                    }
                    for (k, n) in &names {
                        if ui.selectable_label(used.as_deref() == Some(k), n).clicked() {
                            pick = Some(Some((k.clone(), n.clone())));
                        }
                    }
                })
                .response
                .note(format!("Material\nWhat {part} is drawn with in the 3D view and the Unity exports. Make materials in Materials mode; they show in this list. You can undo this."));
        });
        if names.is_empty() {
            ui.label(
                RichText::new("No materials yet. Make one in Materials mode and it shows here.")
                    .weak(),
            );
        }
        match pick {
            Some(Some((material, name))) => self.use_material_on(key, part, material, &name),
            Some(None) if used.is_some() => {
                let uses = &mut self.materials.uses;
                let before = uses.map.clone();
                uses.map.remove(&key);
                uses.committed = uses.map.clone();
                if let Err(e) = uses.save() {
                    self.notices.push(e);
                }
                self.history.push(
                    format!("{part}: own look again"),
                    Snapshot::material_uses(before),
                );
                self.message =
                    format!("{part} has its own look again. Ctrl+Z puts the material back.");
            }
            _ => {}
        }
    }

    /// Draw part `key` (shown as `part`) with library material `material`.
    pub fn use_material_on(&mut self, key: String, part: &str, material: String, name: &str) {
        let uses = &mut self.materials.uses;
        if uses.map.get(&key) == Some(&material) {
            self.message = format!("{part} already uses {name}.");
            return;
        }
        let before = uses.map.clone();
        uses.map.insert(key, material);
        uses.committed = uses.map.clone();
        if let Err(e) = uses.save() {
            self.notices.push(e);
        }
        self.history.push(
            format!("Used {name} on {part}"),
            Snapshot::material_uses(before),
        );
        self.message = format!("{part} now uses {name}. Ctrl+Z puts its old material back.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modelled_mesh_points_read_pictures_top_left_first() {
        let v = uv_mesh_vertices(
            &[[0.0, 1.0, 2.0]],
            &[[0.0, 1.0, 0.0]],
            &[[0.25, 0.0]],
            [1.0, 0.5, 0.0],
        );
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].position, [0.0, 1.0, 2.0]);
        // tf_model's v = 0 is the bottom of the picture, the material's v = 1.
        assert_eq!(v[0].uv, [0.25, 1.0]);
        // No box projection: the shader uses the mesh's own texture positions.
        assert_eq!(v[0].box_normal, [0.0; 3]);
    }

    #[test]
    fn keys_name_what_they_are_for() {
        assert_eq!(character_key("Knight"), "character:Knight");
        assert_eq!(ground_key("Grass"), "ground:Grass");
    }
}
