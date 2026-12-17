//! Materials on placed objects: which library object uses which material,
//! the "Use on placed objects" list in Materials mode, and sending the
//! materials to the 3D view.
//!
//! A choice covers every placed copy of that object. It is kept in
//! `materials/object_materials.json` (object key to material file name), goes
//! into the one undo list, and is written into the Unity objects export.
//! The 3D view draws the material with box-projected texture coordinates,
//! because imported models carry no texture coordinates of their own.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};
use tf_assets::Library;
use tf_material::{ImageStore, Material, SceneMaterial, scene_material};
use tf_render::ViewportRenderer;
use tf_render::wgpu;

use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::materials::{MaterialEntry, MaterialsState};

/// Library object key (like `builtin:rock`) to material file name without
/// its extension (like `Mossy_rock`).
pub type MaterialUses = BTreeMap<String, String>;

pub const USES_FILE: &str = "object_materials.json";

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
        // Forget materials no object uses any more.
        let wanted: HashSet<PathBuf> = objects
            .iter()
            .filter_map(|a| uses.material_for(&self.library, &a.key))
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
    /// "Use on placed objects": tick the library objects that should be
    /// drawn with the current material.
    pub fn material_uses_section(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Use on placed objects").strong()).on_hover_text(
            "Every placed copy of a ticked object is drawn with this material in the 3D view, \
             and the Unity objects export carries the choice. An object uses one material at a time.",
        );
        let current = material_key(&self.materials.library[self.materials.current]);
        let current_name = self.materials.material().name.clone();
        let mut change: Option<(String, String, bool)> = None;
        for asset in self.scatter.library.iter() {
            let used = self.materials.uses.map.get(&asset.key);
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
                None => format!("Draw every placed {} with {current_name}.", asset.name),
            };
            if ui
                .checkbox(&mut on, &asset.name)
                .on_hover_text(help)
                .changed()
            {
                change = Some((asset.key.clone(), asset.name.clone(), on));
            }
        }
        if let Some((key, object_name, on)) = change {
            let uses = &mut self.materials.uses;
            let before = uses.map.clone();
            let label = if on {
                uses.map.insert(key, current.clone());
                format!("Used {current_name} on {object_name}")
            } else {
                uses.map.remove(&key);
                format!("Stopped using {current_name} on {object_name}")
            };
            uses.committed = uses.map.clone();
            if let Err(e) = uses.save() {
                self.notices.push(e);
            }
            self.history.push(label, Snapshot::material_uses(before));
        }
        ui.label(
            RichText::new(
                "Pictures are laid onto objects from the sides of a box, repeating once per metre.",
            )
            .small()
            .weak(),
        );
    }
}
