//! File > Export scene for Godot, Unreal or USD: the ground and every placed
//! object, written by `tf_engines` into `exports/<engine>_scene/`.

use std::collections::BTreeMap;

use tf_engines::{ObjectPhysics, Scene, SceneInstance, SceneObject, Written};

use crate::app::EditorApp;
use crate::export_objects::mesh_file_stem;
use crate::physics_ui::PhysicsState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Godot,
    Unreal,
    Usd,
}

impl Engine {
    pub const ALL: [Engine; 3] = [Engine::Godot, Engine::Unreal, Engine::Usd];

    pub fn menu_label(self) -> &'static str {
        match self {
            Engine::Godot => "Export scene for Godot",
            Engine::Unreal => "Export scene for Unreal",
            Engine::Usd => "Export scene as USD (.usda)",
        }
    }

    pub fn hover(self) -> &'static str {
        match self {
            Engine::Godot => {
                "Saves the ground and every placed object as a Godot 4 scene, with ground collision, to exports/godot_scene. Files from the last export there are written over."
            }
            Engine::Unreal => {
                "Saves a Landscape heightmap, paint layers and every placed object, with a script that places them in Unreal 5, to exports/unreal_scene. Files from the last export there are written over."
            }
            Engine::Usd => {
                "Saves the ground and every placed object as a USD stage for Omniverse, Houdini, Blender or usdview, to exports/usd_scene. Files from the last export there are written over."
            }
        }
    }

    fn folder(self) -> &'static str {
        match self {
            Engine::Godot => tf_engines::godot::FOLDER,
            Engine::Unreal => tf_engines::unreal::FOLDER,
            Engine::Usd => tf_engines::usd::FOLDER,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Engine::Godot => "Godot",
            Engine::Unreal => "Unreal",
            Engine::Usd => "USD",
        }
    }
}

/// The scene as the engine exports see it: each placed object's library
/// object once, with its physics, and every placed copy with its world
/// place, turn and size.
pub fn collect<'a>(
    library: &'a tf_assets::Library,
    placements: &tf_scatter::Placements,
    physics: &PhysicsState,
    terrain: &'a tf_terrain::Heightmap,
    paint: &'a tf_terrain::PaintLayers,
) -> Scene<'a> {
    let mut index: BTreeMap<u32, usize> = BTreeMap::new();
    let mut objects = Vec::new();
    let mut instances = Vec::new();
    for i in placements.iter() {
        let Some(asset) = library.get(tf_assets::AssetId(i.object)) else {
            continue;
        };
        let object = *index.entry(i.object).or_insert_with(|| {
            objects.push(SceneObject {
                key: asset.key.clone(),
                name: asset.name.clone(),
                stem: mesh_file_stem(asset),
                mesh: &asset.mesh,
                physics: ObjectPhysics::for_mesh(
                    &physics.get(&asset.key, Some(asset.category)),
                    &asset.mesh,
                ),
            });
            objects.len() - 1
        });
        let (position, rotation, scale) = i.placement(terrain);
        instances.push(SceneInstance {
            id: i.id,
            object,
            position,
            rotation,
            scale,
        });
    }
    Scene {
        terrain,
        paint,
        objects,
        instances,
        sounds: Vec::new(),
        ambience: Vec::new(),
    }
}

impl EditorApp {
    pub fn export_for_engine(&mut self, engine: Engine) {
        let dir = tf_engines::export_folder(engine.folder());
        // Godot places every sound; Unreal and USD leave sound out for now.
        let (sounds, ambience) = match engine {
            Engine::Godot => self.engine_sounds(),
            _ => (Vec::new(), Vec::new()),
        };
        let scene = collect(
            &self.scatter.library,
            &self.scatter.placements,
            &self.physics,
            &self.terrain,
            &self.paint,
        );
        let count = scene.instances.len();
        let scene = Scene {
            sounds,
            ambience,
            ..scene
        };
        let result: std::io::Result<Written> = match engine {
            Engine::Godot => tf_engines::godot::write(&scene, &dir),
            Engine::Unreal => tf_engines::unreal::write(&scene, &dir),
            Engine::Usd => tf_engines::usd::write(&scene, &dir),
        };
        self.message = match result {
            Ok(written) => {
                self.notices.extend(written.problems);
                format!(
                    "Saved the ground and {count} placed {} for {} to {}. {}",
                    if count == 1 { "object" } else { "objects" },
                    engine.name(),
                    dir.display(),
                    written.note
                )
            }
            Err(e) => {
                let text = format!("Could not save to {}: {e}", dir.display());
                self.notices.push(text.clone());
                text
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_scatter::{Instance, Placements};

    #[test]
    fn lists_each_object_once_with_world_placements() {
        let library = tf_assets::Library::with_builtins();
        let pine = library.by_key("builtin:pine_tree").unwrap().id.0;
        let mut terrain = tf_terrain::Heightmap::flat(11, 11, 1.0);
        terrain.set(3, 4, 2.0);
        let paint = tf_terrain::PaintLayers::for_heightmap(&terrain);
        let mut placements = Placements::default();
        let tree = |x, z| Instance {
            id: 0,
            object: pine,
            x,
            z,
            sink: 0.0,
            yaw: 0.0,
            follow_slope: 0.0,
            scale: 1.5,
        };
        placements.extend([tree(3.0, 4.0), tree(6.0, 6.0)]);
        let scene = collect(
            &library,
            &placements,
            &PhysicsState::default(),
            &terrain,
            &paint,
        );
        assert_eq!(scene.objects.len(), 1);
        let physics = scene.objects[0].physics.as_ref().expect("a solid trunk");
        assert!(physics.settings.solid, "trees default to a solid trunk");
        assert_eq!(scene.objects[0].stem, "pine_tree");
        assert_eq!(scene.instances.len(), 2);
        assert_eq!(scene.instances[0].position.y, 2.0, "stands on the ground");
        assert_eq!(scene.instances[1].scale, 1.5);
        assert_ne!(scene.instances[0].id, scene.instances[1].id);
    }
}
