//! Scene exports for engines other than Unity: Godot, Unreal and USD.
//!
//! Each export writes one folder with the ground and every placed object,
//! laid out the way that engine expects, plus a short text file that says how
//! to bring it in. The formats and axis rules are described in
//! `docs/ENGINE-EXPORTS.md`; change that note with this crate.
//!
//! - [`godot::write`]: a `.tscn` scene that instances the ground and objects,
//!   ground collision, and a heightmap for terrain plugins.
//! - [`unreal::write`]: a Landscape heightmap and weight maps at a size
//!   Unreal accepts, the objects' meshes, and an editor Python script that
//!   imports the meshes and places them.
//! - [`usd::write`]: a `.usda` stage with the ground and the objects, for film
//!   tools, Omniverse, Houdini and Blender.
//!
//! The whole-scene glTF export is the other way into Godot and Unreal; these
//! exports add what glTF cannot carry, such as a Godot scene with ground
//! collision or an Unreal Landscape.
//!
//! No window or GPU code lives here, so every file can be checked in tests.

pub mod godot;
mod grid;
pub mod unreal;
pub mod usd;

use std::path::{Path, PathBuf};

use tf_assets::MeshData;
use tf_core::glam::{Quat, Vec3};
use tf_terrain::{Heightmap, PaintLayers};

pub use grid::{ground_mesh, layer_masks_grid};

/// Everything an engine export writes: the ground, its paint, the objects
/// that are placed and where each copy stands.
pub struct Scene<'a> {
    pub terrain: &'a Heightmap,
    pub paint: &'a PaintLayers,
    /// Each object used by at least one placed copy, once.
    pub objects: Vec<SceneObject<'a>>,
    pub instances: Vec<SceneInstance>,
    /// Placed sounds. Written by the Godot export; the others leave them out.
    pub sounds: Vec<SceneSound>,
    /// Weather sound layers at the scene's current weather.
    pub ambience: Vec<AmbienceLayer>,
}

/// A sound placed in the world, in TerraForge's axes.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneSound {
    /// Never changes while the sound exists; used in node names.
    pub id: u64,
    pub name: String,
    /// File name inside the export's `sounds/` folder (WAV, OGG or MP3).
    pub file: String,
    pub bytes: Vec<u8>,
    pub position: Vec3,
    /// 0 to 1.
    pub volume: f32,
    /// Full volume within this many metres.
    pub near: f32,
    /// Silent beyond this many metres.
    pub far: f32,
    pub looping: bool,
}

/// One weather sound layer (rain, wind...), as one loop at one loudness.
#[derive(Clone, Debug, PartialEq)]
pub struct AmbienceLayer {
    /// "Rain", "Wind"...
    pub name: String,
    /// File name inside the export's `sounds/` folder.
    pub file: String,
    pub bytes: Vec<u8>,
    /// 0 to 1: what the weather says now, times the layer's volume.
    pub volume: f32,
}

/// One object from the Library.
pub struct SceneObject<'a> {
    /// Stable name, like `builtin:pine_tree`.
    pub key: String,
    /// The name people see, like "Pine tree".
    pub name: String,
    /// A file name without extension that is safe on every system and
    /// unique in this scene, like `pine_tree`.
    pub stem: String,
    pub mesh: &'a MeshData,
    /// How the object takes part in physics. `None` when it is neither solid
    /// nor a trigger zone: it is then only something to look at.
    pub physics: Option<ObjectPhysics>,
}

/// A library object's physics settings and the shape they give its model.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectPhysics {
    pub settings: tf_physics::Settings,
    /// In the model's own space, before a placed copy's size.
    pub shape: tf_physics::Resolved,
}

impl ObjectPhysics {
    /// The physics for a model, or `None` when it takes no part in physics
    /// or no shape fits its points (a model with nothing in it, or a flat one).
    pub fn for_mesh(settings: &tf_physics::Settings, mesh: &MeshData) -> Option<Self> {
        if !settings.is_active() {
            return None;
        }
        let points: Vec<Vec3> = mesh
            .vertices
            .iter()
            .map(|v| Vec3::from_array(v.position))
            .collect();
        let shape = tf_physics::resolve(settings, &points, &mesh.indices).ok()?;
        Some(Self {
            settings: *settings,
            shape,
        })
    }
}

/// One placed copy of an object, in TerraForge's axes (metres, +Y up,
/// right-handed): `world = position + rotation * (scale * vertex)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneInstance {
    /// Never changes while the copy exists; used in names so a new export
    /// can be matched with an old one.
    pub id: u64,
    /// Index into [`Scene::objects`].
    pub object: usize,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: f32,
}

/// What an export wrote.
#[derive(Debug, Default)]
pub struct Written {
    /// Every file, so tests and the editor can list them.
    pub files: Vec<PathBuf>,
    /// One or two sentences for the bottom bar: what to do next in the engine.
    pub note: String,
    /// Problems that did not stop the export.
    pub problems: Vec<String>,
}

impl Written {
    fn save(&mut self, path: PathBuf, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, bytes)?;
        self.files.push(path);
        Ok(())
    }
}

/// A file name made of letters, digits, `_` and `-` only.
pub fn file_safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "object".into() } else { s }
}

/// A number written the shortest way that reads back the same, with
/// anything that is not a number written as 0 so no file is broken by it.
pub(crate) fn num(v: f32) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".into()
    }
}

/// `exports/<folder>` under the folder the editor was started in, like the
/// Unity exports.
pub fn export_folder(folder: &str) -> PathBuf {
    std::env::current_dir()
        .unwrap_or_default()
        .join("exports")
        .join(folder)
}

pub(crate) fn rel(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
pub(crate) mod test_scene {
    use super::*;
    use tf_assets::Library;

    pub struct Owned {
        pub terrain: Heightmap,
        pub paint: PaintLayers,
        pub library: Library,
    }

    impl Owned {
        pub fn new() -> Self {
            let mut terrain = Heightmap::flat(9, 5, 2.0);
            terrain.set(8, 4, 6.0);
            terrain.set(0, 0, -2.0);
            let paint = PaintLayers::for_heightmap(&terrain);
            Self {
                terrain,
                paint,
                library: Library::with_builtins(),
            }
        }

        /// Two pine trees and a bush; the second pine is turned 90 degrees.
        pub fn scene(&self) -> Scene<'_> {
            let pine = self.library.by_key("builtin:pine_tree").unwrap();
            let bush = self.library.by_key("builtin:bush").unwrap();
            Scene {
                terrain: &self.terrain,
                paint: &self.paint,
                objects: vec![
                    SceneObject {
                        key: pine.key.clone(),
                        name: pine.name.clone(),
                        stem: "pine_tree".into(),
                        mesh: &pine.mesh,
                        physics: ObjectPhysics::for_mesh(
                            &tf_physics::Settings::for_plant(true),
                            &pine.mesh,
                        ),
                    },
                    SceneObject {
                        key: bush.key.clone(),
                        name: bush.name.clone(),
                        stem: "bush".into(),
                        mesh: &bush.mesh,
                        physics: ObjectPhysics::for_mesh(
                            &tf_physics::Settings::for_plant(false),
                            &bush.mesh,
                        ),
                    },
                ],
                instances: vec![
                    SceneInstance {
                        id: 1,
                        object: 0,
                        position: Vec3::new(3.0, 1.0, 4.0),
                        rotation: Quat::IDENTITY,
                        scale: 1.0,
                    },
                    SceneInstance {
                        id: 2,
                        object: 0,
                        position: Vec3::new(10.0, 2.0, 6.0),
                        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                        scale: 2.0,
                    },
                    SceneInstance {
                        id: 5,
                        object: 1,
                        position: Vec3::new(1.0, 0.0, 1.0),
                        rotation: Quat::IDENTITY,
                        scale: 0.5,
                    },
                ],
                sounds: vec![SceneSound {
                    id: 7,
                    name: "Campfire".into(),
                    file: "fire.ogg".into(),
                    bytes: b"OggS not really".to_vec(),
                    position: Vec3::new(5.0, 1.0, 5.0),
                    volume: 0.5,
                    near: 2.0,
                    far: 20.0,
                    looping: true,
                }],
                ambience: vec![AmbienceLayer {
                    name: "Wind".into(),
                    file: "weather_wind.wav".into(),
                    bytes: b"RIFF not really".to_vec(),
                    volume: 0.25,
                }],
            }
        }
    }

    pub fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tf_engines_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_safe("Pine tree (big)"), "Pine_tree__big_");
        assert_eq!(file_safe(""), "object");
    }

    #[test]
    fn numbers_never_break_files() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(-0.25), "-0.25");
        assert_eq!(num(f32::NAN), "0");
        assert_eq!(num(f32::INFINITY), "0");
    }
}
