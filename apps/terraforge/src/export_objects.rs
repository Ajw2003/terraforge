//! "Export objects for Unity": every placed object, its mesh and the pools,
//! written to one folder a Unity importer can rebuild them from.
//!
//! The format is described in `docs/export-objects.md`. Positions are world
//! positions in TerraForge's own axes; the doc says how to turn them into Unity's.
//! The ground itself is exported separately (heightmap export).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use tf_assets::{Asset, Category, Library, Source, write_glb};
use tf_material::Material;
use tf_material::material::file_stem;
use tf_scatter::{Instance, Placements, Pool};
use tf_terrain::Heightmap;

use crate::app::EditorApp;
use crate::physics_export::PhysicsInfo;
use crate::physics_ui::PhysicsState;

pub const FORMAT: &str = "terraforge.objects";
/// 2 added `objects[].physics`. Version 1 readers can ignore it.
pub const VERSION: u32 = 2;
pub const FOLDER: &str = "unity_objects";
pub const OBJECTS_FILE: &str = "objects.json";
pub const MESH_FOLDER: &str = "meshes";
pub const MATERIAL_FOLDER: &str = "materials";

#[derive(Serialize)]
pub struct SceneObjects {
    pub format: &'static str,
    pub version: u32,
    pub axes: &'static str,
    pub terrain: TerrainInfo,
    pub objects: Vec<ObjectInfo>,
    pub pools: Vec<PoolInfo>,
    pub instances: Vec<InstanceInfo>,
}

#[derive(Serialize)]
pub struct TerrainInfo {
    pub resolution_x: usize,
    pub resolution_z: usize,
    pub size_x: f32,
    pub size_z: f32,
    /// Lowest and highest ground height when exported, for checking the ground lines up.
    pub min_height: f32,
    pub max_height: f32,
}

#[derive(Serialize)]
pub struct ObjectInfo {
    /// What `instances[].object` and `pools[].entries[].object` refer to.
    pub id: u32,
    /// Stable name, like `builtin:pine_tree` or `file:C:/models/oak.glb`.
    pub key: String,
    pub name: String,
    pub category: &'static str,
    /// The mesh exactly as the editor draws it, relative to this file.
    pub mesh_file: String,
    /// For your own models: the file it was loaded from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
    /// Height of the mesh at size 1, in metres.
    pub height: f32,
    /// The node-graph material chosen for this object in Materials mode.
    /// Without one, the object uses its vertex colours as before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<ObjectMaterialInfo>,
    /// How the object takes part in physics (docs/PHYSICS.md). Left out when
    /// it is neither solid nor a trigger zone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physics: Option<PhysicsInfo>,
}

#[derive(Serialize)]
pub struct ObjectMaterialInfo {
    pub name: String,
    /// The Unity shader, `TerraForge/Materials/<name>`.
    pub shader: String,
    /// The exported material (shader, pictures, settings, README), relative to this file.
    pub folder: String,
    /// The material's settings file (format in export-notes.md), relative to this file.
    pub settings_file: String,
    /// Shader toggle to turn on for this object: its mesh has no texture
    /// coordinates, so the material projects pictures from the sides of a box.
    /// Set the float to 1 and enable the keyword `_TF_BOX_UV`.
    pub box_uv_toggle: &'static str,
}

#[derive(Serialize)]
pub struct PoolInfo {
    pub name: String,
    pub entries: Vec<PoolEntryInfo>,
}

#[derive(Serialize)]
pub struct PoolEntryInfo {
    pub object: u32,
    /// The chance slider value, 0 to 100.
    pub chance: f32,
    /// This object's share of the pool, 0 to 100. Shares add up to 100.
    pub percent: f32,
}

#[derive(Serialize)]
pub struct InstanceInfo {
    pub id: u64,
    pub object: u32,
    /// Where the base of the object sits, in metres.
    pub position: [f32; 3],
    /// Quaternion x, y, z, w.
    pub rotation: [f32; 4],
    /// Same on every axis.
    pub scale: f32,
    /// How the object was placed, so it can be put back on changed ground.
    pub ground: GroundInfo,
}

#[derive(Serialize)]
pub struct GroundInfo {
    pub x: f32,
    pub z: f32,
    /// Metres pushed down into the ground.
    pub sink: f32,
    /// Turn around the up axis, in degrees.
    pub turn_degrees: f32,
    /// 0 stands straight up, 1 leans fully with the slope.
    pub lean_with_slope: f32,
}

pub const AXES: &str = "TerraForge axes: metres, +Y up, right-handed. The terrain runs from \
    x = 0 to size_x and z = 0 to size_z, and heights are world heights. Unity is left-handed; \
    see docs/export-objects.md for the conversion.";

/// Collect everything for the file. Only objects that are placed or in a pool are listed.
/// `materials`: object key to the material it uses.
pub fn collect(
    library: &Library,
    placements: &Placements,
    pools: &[Pool],
    terrain: &Heightmap,
    materials: &BTreeMap<String, Material>,
    physics: &PhysicsState,
) -> SceneObjects {
    let mut used: BTreeSet<u32> = placements.iter().map(|i| i.object).collect();
    used.extend(
        pools
            .iter()
            .flat_map(|p| p.entries.iter().map(|e| e.object)),
    );
    let objects = used
        .iter()
        .filter_map(|&id| library.get(tf_assets::AssetId(id)))
        .map(|a| object_info(a, materials.get(&a.key), physics))
        .collect();
    let pools = pools
        .iter()
        .map(|p| PoolInfo {
            name: p.name.clone(),
            entries: p
                .entries
                .iter()
                .enumerate()
                .map(|(i, e)| PoolEntryInfo {
                    object: e.object,
                    chance: e.chance,
                    percent: (p.percent(i) * 100.0).round() / 100.0,
                })
                .collect(),
        })
        .collect();
    let instances = placements
        .iter()
        .map(|i| instance_info(i, terrain))
        .collect();
    let (lo, hi) = terrain.range();
    let size = terrain.size();
    SceneObjects {
        format: FORMAT,
        version: VERSION,
        axes: AXES,
        terrain: TerrainInfo {
            resolution_x: terrain.width(),
            resolution_z: terrain.depth(),
            size_x: size.x,
            size_z: size.y,
            min_height: lo,
            max_height: hi,
        },
        objects,
        pools,
        instances,
    }
}

fn object_info(a: &Asset, material: Option<&Material>, physics: &PhysicsState) -> ObjectInfo {
    ObjectInfo {
        id: a.id.0,
        key: a.key.clone(),
        name: a.name.clone(),
        category: category_key(a.category),
        mesh_file: format!("{MESH_FOLDER}/{}.glb", mesh_file_stem(a)),
        source_file: match &a.source {
            Source::File(p) => Some(p.display().to_string()),
            Source::BuiltIn => None,
        },
        height: a.mesh.height(),
        material: material.map(|m| {
            let stem = file_stem(&m.name);
            ObjectMaterialInfo {
                name: m.name.clone(),
                shader: tf_material::urp::shader_name(m),
                folder: format!("{MATERIAL_FOLDER}/{stem}"),
                settings_file: format!("{MATERIAL_FOLDER}/{stem}/{stem}.tfmaterial.json"),
                box_uv_toggle: "_TFBoxUV",
            }
        }),
        physics: PhysicsInfo::for_asset(physics, a),
    }
}

fn instance_info(i: &Instance, terrain: &Heightmap) -> InstanceInfo {
    let (pos, rot, scale) = i.placement(terrain);
    InstanceInfo {
        id: i.id,
        object: i.object,
        position: pos.to_array(),
        rotation: rot.to_array(),
        scale,
        ground: GroundInfo {
            x: i.x,
            z: i.z,
            sink: i.sink,
            turn_degrees: i.yaw.to_degrees(),
            lean_with_slope: i.follow_slope,
        },
    }
}

fn category_key(c: Category) -> &'static str {
    match c {
        Category::Trees => "trees",
        Category::Plants => "plants",
        Category::Rocks => "rocks",
        Category::MyModels => "my_models",
    }
}

/// A file name that is safe on Windows and unique per object. The engine
/// exports use it too, so every export names a model's file the same way.
pub fn mesh_file_stem(a: &Asset) -> String {
    let base = match &a.source {
        Source::BuiltIn => a.key.trim_start_matches("builtin:").to_owned(),
        Source::File(p) => format!(
            "model_{}_{}",
            p.file_stem().and_then(|s| s.to_str()).unwrap_or("object"),
            a.id.0
        ),
    };
    base.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Write objects.json, one .glb per object and the materials they use into `dir`.
/// Returns how many objects were written, and problems with materials
/// (such as a missing picture) that did not stop the export.
pub fn write_all(
    dir: &Path,
    library: &Library,
    placements: &Placements,
    pools: &[Pool],
    terrain: &Heightmap,
    materials: &BTreeMap<String, Material>,
    physics: &PhysicsState,
) -> std::io::Result<(usize, Vec<String>)> {
    let scene = collect(library, placements, pools, terrain, materials, physics);
    std::fs::create_dir_all(dir.join(MESH_FOLDER))?;
    let mut problems = Vec::new();
    let mut exported = BTreeSet::new();
    for o in &scene.objects {
        if let Some(a) = library.get(tf_assets::AssetId(o.id)) {
            std::fs::write(dir.join(&o.mesh_file), write_glb(&a.mesh, &a.name))?;
            if let Some(m) = materials.get(&a.key)
                && exported.insert(m.name.clone())
            {
                match tf_material::export::export_unity(m, &dir.join(MATERIAL_FOLDER)) {
                    Ok(report) => {
                        problems.extend(report.problems.iter().map(|p| format!("{}: {p}", m.name)))
                    }
                    Err(e) => problems.push(format!("{}: {e}", m.name)),
                }
            }
        }
    }
    let json = serde_json::to_string_pretty(&scene).map_err(std::io::Error::other)?;
    std::fs::write(dir.join(OBJECTS_FILE), json)?;
    Ok((scene.instances.len(), problems))
}

pub fn export_folder() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_default()
        .join("exports")
        .join(FOLDER)
}

impl EditorApp {
    pub fn export_objects_for_unity(&mut self) {
        let dir = export_folder();
        let s = &self.scatter;
        let m = &self.materials;
        let materials: BTreeMap<String, Material> = s
            .library
            .iter()
            .filter_map(|a| {
                let entry = m.uses.material_for(&m.library, &a.key)?;
                Some((a.key.clone(), entry.material.clone()))
            })
            .collect();
        let result = write_all(
            &dir,
            &s.library,
            &s.placements,
            &s.pools,
            &self.terrain,
            &materials,
            &self.physics,
        );
        self.message = match result {
            Ok((n, problems)) => {
                let extra = if problems.is_empty() {
                    String::new()
                } else {
                    format!(" {} material problem(s); see Notices.", problems.len())
                };
                self.notices.extend(problems);
                format!(
                    "Saved {n} placed {} and their models to {}. Unity can rebuild them from {OBJECTS_FILE} there.{extra}",
                    if n == 1 { "object" } else { "objects" },
                    dir.display()
                )
            }
            Err(e) => format!("Could not save to {}: {e}", dir.display()),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_scatter::PoolEntry;

    fn tree(x: f32, z: f32) -> Instance {
        Instance {
            id: 0,
            object: 0,
            x,
            z,
            sink: 0.0,
            yaw: std::f32::consts::FRAC_PI_2,
            follow_slope: 0.0,
            scale: 2.0,
        }
    }

    #[test]
    fn lists_placed_and_pooled_objects_with_their_meshes() {
        let library = Library::with_builtins();
        let pine = library.by_key("builtin:pine_tree").unwrap().id;
        let bush = library.by_key("builtin:bush").unwrap().id;
        let mut placements = Placements::default();
        placements.extend([Instance {
            object: pine.0,
            ..tree(3.0, 4.0)
        }]);
        let pool = Pool {
            name: "Edge".into(),
            entries: vec![
                PoolEntry {
                    object: pine.0,
                    chance: 30.0,
                },
                PoolEntry {
                    object: bush.0,
                    chance: 10.0,
                },
            ],
        };
        let terrain = Heightmap::flat(11, 11, 1.0);
        let scene = collect(
            &library,
            &placements,
            &[pool],
            &terrain,
            &BTreeMap::new(),
            &PhysicsState::default(),
        );
        assert_eq!(scene.objects.len(), 2);
        assert_eq!(scene.objects[0].mesh_file, "meshes/pine_tree.glb");
        assert_eq!(scene.pools[0].entries[0].percent, 75.0);
        let i = &scene.instances[0];
        assert_eq!(i.id, 1);
        assert_eq!(i.position, [3.0, 0.0, 4.0]);
        assert_eq!(i.scale, 2.0);
        assert!((i.ground.turn_degrees - 90.0).abs() < 1e-4);
        let json = serde_json::to_value(&scene).unwrap();
        assert_eq!(json["format"], FORMAT);
        assert_eq!(json["terrain"]["size_x"], 10.0);
        assert!(json["objects"][0].get("material").is_none());
        assert_eq!(json["version"], 2);
        // The pine's trunk is solid by default; the bush is walked through.
        assert_eq!(json["objects"][0]["physics"]["solid"], true);
        assert_eq!(json["objects"][0]["physics"]["shape"]["kind"], "capsule");
        assert_eq!(json["objects"][0]["physics"]["moves"], "stays_still");
        assert!(json["objects"][1].get("physics").is_none());
    }

    #[test]
    fn writes_every_file() {
        let library = Library::with_builtins();
        let pine = library.by_key("builtin:pine_tree").unwrap().id;
        let mut placements = Placements::default();
        placements.extend([Instance {
            object: pine.0,
            ..tree(1.0, 1.0)
        }]);
        let dir = std::env::temp_dir().join(format!("tf_export_{}", std::process::id()));
        let materials =
            BTreeMap::from([("builtin:pine_tree".to_string(), Material::new("Pine bark"))]);
        let (n, problems) = write_all(
            &dir,
            &library,
            &placements,
            &[],
            &Heightmap::flat(5, 5, 1.0),
            &materials,
            &PhysicsState::default(),
        )
        .unwrap();
        assert_eq!(n, 1);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(dir.join("objects.json").exists());
        assert!(dir.join("meshes/pine_tree.glb").exists());
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("objects.json")).unwrap())
                .unwrap();
        let material = &json["objects"][0]["material"];
        assert_eq!(material["shader"], "TerraForge/Materials/Pine bark");
        assert_eq!(material["box_uv_toggle"], "_TFBoxUV");
        let settings = material["settings_file"].as_str().unwrap();
        assert!(dir.join(settings).exists(), "{settings}");
        assert!(dir.join("materials/Pine_bark/Pine_bark.shader").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
