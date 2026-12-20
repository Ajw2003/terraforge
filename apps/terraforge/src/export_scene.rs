//! "Export whole scene (.glb)": the ground, water, placed objects, plants,
//! the character, the cameras, the sun and the timeline's animation in one
//! binary glTF file.
//!
//! [`EditorApp::export_scene_model`] gathers the scene into a neutral
//! `tf_export::Scene`; [`EditorApp::export_scene_gltf`] writes it with
//! `tf_export::gltf`. Writers for other formats can start from the same
//! `export_scene_model`. The file is described in docs/EXPORT-SCENE.md.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::json;
use tf_core::glam::{Quat, Vec3};
use tf_export::{
    AlphaMode, BakeTargets, Camera, CharacterTarget, Light, LightKind, Material, Mesh, Node,
    NodeId, Scene, Transform,
};
use tf_scatter::Instance;
use tf_timeline::{Place, Target, TrackKind};

use crate::app::EditorApp;
use crate::timeline::CHARACTER;

pub const FORMAT: &str = "terraforge-scene";
pub const VERSION: u32 = 1;
pub const FOLDER_PREFIX: &str = "scene_";
pub const MATERIAL_FOLDER: &str = "materials";
/// The ground is thinned to stay under this many points (about 1450 x 1450).
pub const MAX_TERRAIN_POINTS: usize = 2_100_000;
/// The sun's strength in the file: the editor's light colour times this.
pub const SUN_STRENGTH: f32 = 3.0;

pub const AXES: &str = "TerraForge axes: metres, +Y up, right-handed, as glTF has it. The \
    terrain's corner is at the origin and it grows along +X and +Z. Unity's glTF importers \
    turn this into Unity's axes by themselves.";

/// What goes into the file. Everything is on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneExportOptions {
    pub terrain: bool,
    pub water: bool,
    pub objects: bool,
    pub plants: bool,
    pub character: bool,
    /// Cameras, the shot camera and the timeline's animation.
    pub timeline: bool,
    pub sun: bool,
}

impl Default for SceneExportOptions {
    fn default() -> Self {
        Self {
            terrain: true,
            water: true,
            objects: true,
            plants: true,
            character: true,
            timeline: true,
            sun: true,
        }
    }
}

/// A gathered scene, what it holds, and problems that did not stop it.
pub struct GatheredScene {
    pub scene: Scene,
    /// Node-graph materials the file names, to export beside it.
    pub materials: Vec<tf_material::Material>,
    pub counts: SceneCounts,
    pub problems: Vec<String>,
}

/// How much of each thing went into the file, for the message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneCounts {
    pub water: usize,
    pub objects: usize,
    pub plants: usize,
    pub characters: usize,
    pub cameras: usize,
    /// Channels in the timeline's animation (0: no animation).
    pub animated: usize,
}

/// A node-graph material as a plain glTF material: named after it, with
/// what it stands for in `extras`.
fn named_material(name: &str, m: &tf_material::Material) -> Material {
    Material {
        extras: Some(json!({
            "terraforge_material": tf_material::material::file_stem(&m.name),
            "unity_shader": tf_material::urp::shader_name(m),
        })),
        ..Material::vertex_colours(name)
    }
}

/// Where a placed object stands when the Timeline gives it `place`: the
/// same maths the 3D view uses (it still leans with the slope).
fn moved(i: &Instance, p: &Place, ground: &tf_terrain::Heightmap) -> Instance {
    Instance {
        x: p.position.x,
        z: p.position.z,
        sink: ground.sample(p.position.x, p.position.z) - p.position.y,
        yaw: p.turn.to_radians(),
        scale: p.size,
        ..*i
    }
}

fn placement(i: &Instance, ground: &tf_terrain::Heightmap) -> Transform {
    let (translation, rotation, scale) = i.placement(ground);
    Transform {
        translation,
        rotation,
        scale: Vec3::splat(scale),
    }
}

/// The character's transform for a place key (same as the 3D view).
fn character_transform(p: &Place) -> Transform {
    Transform {
        translation: p.position,
        rotation: Quat::from_rotation_y(p.turn.to_radians()),
        scale: Vec3::splat(p.size.max(0.001)),
    }
}

impl EditorApp {
    /// Everything in the scene as a `tf_export::Scene`.
    pub fn export_scene_model(&mut self, options: SceneExportOptions) -> GatheredScene {
        let mut scene = Scene::new(self.project.name());
        let mut problems = Vec::new();
        let mut counts = SceneCounts::default();
        let mut node_materials: BTreeMap<String, tf_material::Material> = BTreeMap::new();

        // ---- Ground ----
        if options.terrain {
            let mat = scene.add_material(Material::vertex_colours("Terrain"));
            let step = tf_export::terrain::step_for(&self.terrain, MAX_TERRAIN_POINTS);
            if step > 1 {
                problems.push(format!(
                    "The ground is big, so the file keeps every {step}th point of it. The terrain export keeps every point."
                ));
            }
            let mesh = scene.add_mesh(tf_export::terrain::terrain_mesh(
                &self.terrain,
                &self.paint,
                step,
                Some(mat),
            ));
            let size = self.terrain.size();
            let mut n = Node::new("Terrain", None, Transform::IDENTITY);
            n.mesh = Some(mesh);
            n.extras = Some(json!({ "terraforge": {
                "kind": "terrain",
                "resolution_x": self.terrain.width(),
                "resolution_z": self.terrain.depth(),
                "size_x": size.x,
                "size_z": size.y,
                "step": step,
            }}));
            scene.add_node(n);
        }

        // ---- Water ----
        if options.water && !self.water.doc.bodies.is_empty() {
            let group = scene.add_group("Water", None);
            for body in &self.water.doc.bodies {
                let built = match tf_water::build_mesh(body, &self.terrain) {
                    Ok(m) if !m.is_empty() => m,
                    Ok(_) => continue,
                    Err(e) => {
                        problems.push(format!("{} was left out: {e}", body.name));
                        continue;
                    }
                };
                let look = &body.look;
                let c = look.shallow_color;
                let mat = scene.add_material(Material {
                    name: format!("{} water", body.name),
                    base_color: [c[0], c[1], c[2], 0.6],
                    metallic: 0.0,
                    roughness: 0.05,
                    double_sided: true,
                    alpha: AlphaMode::Blend,
                    extras: Some(json!({ "terraforge_water": {
                        "shallow_color": look.shallow_color,
                        "deep_color": look.deep_color,
                        "clearness": look.clearness,
                        "foam": look.foam,
                        "wave_height": look.wave_height,
                        "wave_length": look.wave_length,
                    }})),
                });
                let mesh = scene.add_mesh(Mesh {
                    name: body.name.clone(),
                    positions: built
                        .vertices
                        .iter()
                        .map(|v| Vec3::from(v.position))
                        .collect(),
                    normals: vec![Vec3::Y; built.vertices.len()],
                    indices: built.indices.clone(),
                    material: Some(mat),
                    ..Mesh::default()
                });
                let mut n = Node::new(body.name.clone(), Some(group), Transform::IDENTITY);
                n.mesh = Some(mesh);
                n.extras = Some(json!({ "terraforge": {
                    "kind": body.kind_word(),
                    "id": body.id,
                }}));
                scene.add_node(n);
                counts.water += 1;
            }
        }

        // ---- Placed objects: one mesh per kind of object, shared ----
        let mut object_nodes: BTreeMap<u64, NodeId> = BTreeMap::new();
        if options.objects && !self.scatter.placements.is_empty() {
            let group = scene.add_group("Objects", None);
            let mut meshes: BTreeMap<u32, Option<tf_export::MeshId>> = BTreeMap::new();
            let mut physics: BTreeMap<u32, serde_json::Value> = BTreeMap::new();
            let instances: Vec<Instance> = self.scatter.placements.iter().cloned().collect();
            // Groups from the In the scene list become nodes inside Objects.
            // They sit at the origin, so every object keeps its world place.
            let groups = self.models.doc.groups.clone();
            let mut group_nodes: BTreeMap<u64, NodeId> = BTreeMap::new();
            for i in &instances {
                let Some(asset) = self.scatter.library.get(tf_assets::AssetId(i.object)) else {
                    continue;
                };
                let mesh = *meshes.entry(i.object).or_insert_with(|| {
                    if asset.mesh.vertices.is_empty() {
                        return None;
                    }
                    let entry = self
                        .materials
                        .uses
                        .material_for(&self.materials.library, &asset.key);
                    let mut material = match entry {
                        Some(e) => {
                            node_materials.insert(e.material.name.clone(), e.material.clone());
                            named_material(&e.material.name, &e.material)
                        }
                        None => Material::vertex_colours(format!("{}_Colours", asset.name)),
                    };
                    // The editor draws objects from both sides (leaves, grass).
                    material.double_sided = true;
                    let mat = scene.add_material(material);
                    let v = &asset.mesh.vertices;
                    Some(
                        scene.add_mesh(Mesh {
                            name: asset.name.clone(),
                            positions: v.iter().map(|p| Vec3::from(p.position)).collect(),
                            normals: v.iter().map(|p| Vec3::from(p.normal)).collect(),
                            colors: Some(
                                v.iter()
                                    .map(|p| [p.color[0], p.color[1], p.color[2], 1.0])
                                    .collect(),
                            ),
                            indices: asset.mesh.indices.clone(),
                            material: Some(mat),
                            ..Mesh::default()
                        }),
                    )
                });
                let Some(mesh) = mesh else {
                    continue;
                };
                let parent = match groups.holder(crate::scene_groups::Member::Object(i.id)) {
                    Some(g) => group_node(&groups, &mut group_nodes, &mut scene, group, g),
                    None => group,
                };
                let mut n = Node::new(
                    format!("{} {}", asset.name, i.id),
                    Some(parent),
                    placement(i, &self.terrain),
                );
                n.mesh = Some(mesh);
                let mut extras = json!({ "terraforge": {
                    "kind": "object",
                    "instance_id": i.id,
                    "object_key": asset.key,
                }});
                // Solid objects and trigger zones carry their physics.
                let p = physics.entry(i.object).or_insert_with(|| {
                    crate::physics_export::PhysicsInfo::for_asset(&self.physics, asset)
                        .and_then(|p| serde_json::to_value(p).ok())
                        .unwrap_or_default()
                });
                if !p.is_null() {
                    extras["terraforge_physics"] = p.clone();
                }
                n.extras = Some(extras);
                object_nodes.insert(i.id, scene.add_node(n));
                counts.objects += 1;
            }
        }

        // ---- Plants: one node per kind, every plant a copy ----
        if options.plants {
            self.foliage_cache.rebuild(&self.foliage, &self.terrain);
            let (all, ranges) = self.foliage_cache.gather();
            if !all.is_empty() {
                let group = scene.add_group("Plants", None);
                for kind in tf_foliage::PlantKind::ALL {
                    let r = &ranges[kind.index()];
                    let plants = &all[r.start as usize..r.end as usize];
                    if plants.is_empty() {
                        continue;
                    }
                    let mut material =
                        Material::vertex_colours(format!("{}_Colours", kind.label()));
                    material.double_sided = true;
                    let mat = scene.add_material(material);
                    let v = kind.mesh();
                    let mesh = scene.add_mesh(Mesh {
                        name: kind.label().into(),
                        positions: v.iter().map(|p| Vec3::from(p.position)).collect(),
                        normals: v.iter().map(|p| Vec3::from(p.normal)).collect(),
                        colors: Some(
                            v.iter()
                                .map(|p| [p.color[0], p.color[1], p.color[2], 1.0])
                                .collect(),
                        ),
                        indices: (0..v.len() as u32).collect(),
                        material: Some(mat),
                        ..Mesh::default()
                    });
                    let mut n = Node::new(kind.label(), Some(group), Transform::IDENTITY);
                    n.mesh = Some(mesh);
                    // A plant's yaw turns mesh (x, z) into
                    // (x cos - z sin, x sin + z cos): the other way from glam.
                    n.instances = plants
                        .iter()
                        .map(|p| Transform {
                            translation: Vec3::from(p.position),
                            rotation: Quat::from_rotation_y(-p.yaw),
                            scale: Vec3::splat(p.scale),
                        })
                        .collect();
                    n.extras = Some(json!({ "terraforge": {
                        "kind": "plants",
                        "plant": kind.id(),
                        "count": plants.len(),
                    }}));
                    scene.add_node(n);
                    counts.plants += plants.len();
                }
            }
        }

        // ---- The character ----
        let character = self
            .chars
            .doc
            .character
            .clone()
            .filter(|_| options.character);
        let mut char_nodes = None;
        let mut char_for_timeline = None;
        if let Some(ch) = &character {
            let material = self.character_material(ch);
            let home = character_transform(&self.default_place());
            let pose = self.chars.doc.pose.clone();
            let (ch, uvs, mat) = match &material {
                Some(m) => {
                    let rest: Vec<[f32; 3]> =
                        ch.mesh.positions.iter().map(|p| p.to_array()).collect();
                    let unwrap = tf_material::box_unwrap(&rest, &ch.mesh.indices);
                    let cut = tf_anim::export::with_points_cut(ch, &unwrap.source, &unwrap.indices);
                    node_materials.insert(m.name.clone(), m.clone());
                    let mat = scene.add_material(named_material(&m.name, m));
                    (cut, Some(unwrap.uvs), mat)
                }
                None => {
                    let mut plain = Material::vertex_colours(format!("{}_Colours", ch.name));
                    plain.roughness = 0.9;
                    plain.double_sided = true;
                    let mat = scene.add_material(plain);
                    (ch.as_ref().clone(), None, mat)
                }
            };
            let nodes = tf_export::add_character(
                &mut scene,
                &ch,
                None,
                home,
                pose.as_ref(),
                Some(mat),
                uvs.as_deref(),
            );
            scene.node_mut(nodes.root).extras =
                Some(json!({ "terraforge": { "kind": "character", "id": 0 } }));
            for a in tf_export::clip_animations(&ch, &nodes, &format!("{}: ", ch.name)) {
                scene.add_animation(a);
            }
            counts.characters = 1;
            let base = pose.or_else(|| ch.rest_pose());
            char_for_timeline = base.map(|b| (ch, b));
            char_nodes = Some(nodes);
        }

        // ---- The sun (or the moon at night) ----
        if options.sun {
            let w = tf_weather::WeatherState::compute(&self.weather, 0.0);
            let strength = w.light_color.max_element();
            if strength > 0.0 && w.light_dir.length_squared() > 0.0 {
                let shines = -w.light_dir.normalize();
                let mut n = Node::new(
                    "Sun",
                    None,
                    Transform {
                        rotation: Quat::from_rotation_arc(Vec3::NEG_Z, shines),
                        ..Transform::IDENTITY
                    },
                );
                let c = w.light_color / strength;
                n.light = Some(Light {
                    name: "Sun".into(),
                    color: c.to_array(),
                    intensity: strength * SUN_STRENGTH,
                    kind: LightKind::Directional,
                });
                scene.add_node(n);
            }
        }

        // ---- Placed sounds: empty nodes with their settings in extras,
        // since glTF has no finished standard for sound yet ----
        for s in &self.sound.doc.sources {
            let mut n = Node::new(
                format!("Sound: {}", s.name),
                None,
                Transform {
                    translation: s.position,
                    ..Transform::IDENTITY
                },
            );
            n.extras = Some(json!({ "terraforgeSound": {
                "id": s.id,
                "file": s.sound,
                "volume": s.volume,
                "near": s.falloff.near,
                "far": s.falloff.far,
                "loop": s.looping,
            }}));
            scene.add_node(n);
        }

        // ---- Cameras and the timeline ----
        let seq = self.tl.seq.clone();
        let near = self.camera.near.max(0.01);
        let far = Some(self.camera.far.max(near * 2.0));
        let lens = |fov: f32| Camera {
            fov_degrees: fov,
            near,
            far,
            aspect: None,
        };
        let mut camera_nodes = Vec::new();
        let mut shot_camera = None;
        if options.timeline && seq.camera_count() > 0 {
            let group = scene.add_group("Cameras", None);
            for track in seq.cameras() {
                let mut n = Node::new(track.name.clone(), Some(group), Transform::IDENTITY);
                n.camera = Some(lens(50.0));
                n.extras = Some(json!({ "terraforge": { "kind": "camera", "track": track.id } }));
                camera_nodes.push((track.id, scene.add_node(n)));
            }
            let mut n = Node::new("Shot camera", Some(group), Transform::IDENTITY);
            n.camera = Some(lens(50.0));
            n.extras = Some(json!({ "terraforge": { "kind": "shot_camera" } }));
            shot_camera = Some(scene.add_node(n));
            counts.cameras = camera_nodes.len() + 1;
        } else {
            // No shot cameras: keep the view you are looking from.
            let cam = &self.camera;
            let pose = crate::timeline::pose_from_camera(cam, None);
            let mut n = Node::new(
                "Editor view",
                None,
                tf_export::timeline::camera_transform(&pose),
            );
            n.camera = Some(lens(cam.fov_y.to_degrees()));
            scene.add_node(n);
            counts.cameras = 1;
        }
        if options.timeline && !seq.tracks.is_empty() {
            let mut characters = Vec::new();
            if let (Some(nodes), Some((ch, base))) = (&char_nodes, &char_for_timeline) {
                characters.push(CharacterTarget {
                    target: CHARACTER,
                    character: ch,
                    base: base.clone(),
                    nodes,
                });
            }
            let targets = BakeTargets {
                cameras: camera_nodes,
                shot_camera,
                characters,
            };
            let terrain = &self.terrain;
            let placements = &self.scatter.placements;
            let root = char_nodes.as_ref().map(|n| n.root);
            let anim = tf_export::bake(&mut scene, &seq, &targets, |target, p| match target {
                Target::Character(0) => root.map(|r| (r, character_transform(p))),
                Target::Character(_) => None,
                Target::Object(id) => {
                    let node = object_nodes.get(id)?;
                    let i = placements.get(*id)?;
                    Some((*node, placement(&moved(i, p, terrain), terrain)))
                }
            });
            let missing: BTreeSet<String> = seq
                .tracks
                .iter()
                .filter_map(|t| match &t.kind {
                    TrackKind::Place {
                        target: Target::Object(id),
                        ..
                    } if !object_nodes.contains_key(id) => Some(t.name.clone()),
                    _ => None,
                })
                .collect();
            for name in missing {
                problems.push(format!(
                    "The track {name} moves an object that is not in the file, so it was left out."
                ));
            }
            counts.animated = anim.channels.len();
            scene.add_animation(anim);
        }

        // ---- About the whole scene ----
        let size = self.terrain.size();
        scene.extras = Some(json!({ "terraforge": {
            "format": FORMAT,
            "version": VERSION,
            "axes": AXES,
            "terrain": {
                "size_x": size.x,
                "size_z": size.y,
                "resolution_x": self.terrain.width(),
                "resolution_z": self.terrain.depth(),
            },
            "weather": serde_json::to_value(self.weather).unwrap_or_default(),
            "timeline": if options.timeline && !seq.tracks.is_empty() {
                json!(seq.name)
            } else {
                serde_json::Value::Null
            },
        }}));

        GatheredScene {
            scene,
            materials: node_materials.into_values().collect(),
            counts,
            problems,
        }
    }

    /// Write `exports/scene_<name>/<name>.glb`, and the node-graph
    /// materials it names beside it.
    pub fn export_scene_gltf(&mut self) {
        let gathered = self.export_scene_model(SceneExportOptions::default());
        let stem = crate::timeline::file_safe(&gathered.scene.name);
        let dir = export_folder(&stem);
        let path = dir.join(format!("{stem}.glb"));
        let mut problems = gathered.problems;
        let result = (|| -> Result<(), String> {
            let bytes = tf_export::gltf::to_glb(&gathered.scene).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            for m in &gathered.materials {
                match tf_material::export::export_unity(m, &dir.join(MATERIAL_FOLDER)) {
                    Ok(report) => {
                        problems.extend(report.problems.iter().map(|p| format!("{}: {p}", m.name)))
                    }
                    Err(e) => problems.push(format!("{}: {e}", m.name)),
                }
            }
            Ok(())
        })();
        self.message = match result {
            Ok(()) => {
                let c = gathered.counts;
                let mut parts = vec!["the ground".to_string()];
                if c.water > 0 {
                    parts.push(format!("{} water", c.water));
                }
                if c.objects > 0 {
                    parts.push(format!("{} objects", c.objects));
                }
                if c.plants > 0 {
                    parts.push(format!(
                        "{} plants",
                        crate::plants_ui::count(c.plants as u64)
                    ));
                }
                if c.characters > 0 {
                    parts.push("the character".into());
                }
                parts.push(format!(
                    "{} camera{}",
                    c.cameras,
                    if c.cameras == 1 { "" } else { "s" }
                ));
                if c.animated > 0 {
                    parts.push("the timeline's animation".into());
                }
                let extra = if problems.is_empty() {
                    String::new()
                } else {
                    format!(" {} note(s) in Notices.", problems.len())
                };
                self.notices.extend(problems);
                format!(
                    "Saved {} with {}. Blender, Godot, Unreal and Unity (glTFast) open it.{extra}",
                    path.display(),
                    parts.join(", ")
                )
            }
            Err(e) => {
                let text = format!("Could not save the scene as {}: {e}", path.display());
                self.notices.extend(problems);
                self.notices.push(text.clone());
                text
            }
        };
    }
}

pub fn export_folder(stem: &str) -> PathBuf {
    std::env::current_dir()
        .unwrap_or_default()
        .join("exports")
        .join(format!("{FOLDER_PREFIX}{stem}"))
}

#[cfg(test)]
mod tests;

/// The node for group `g` inside Objects, made the first time it is needed
/// (with the groups around it).
fn group_node(
    groups: &crate::scene_groups::Groups,
    nodes: &mut BTreeMap<u64, NodeId>,
    scene: &mut tf_export::Scene,
    objects: NodeId,
    g: u64,
) -> NodeId {
    if let Some(n) = nodes.get(&g) {
        return *n;
    }
    let chain = groups.chain(crate::scene_groups::Member::Group(g));
    let parent = match chain.first() {
        // A loop in a damaged file stops at Objects.
        Some(&p) if !nodes.contains_key(&g) && p != g => {
            group_node(groups, nodes, scene, objects, p)
        }
        _ => objects,
    };
    let name = groups
        .get(g)
        .map_or_else(|| "Group".to_string(), |grp| grp.name.clone());
    let id = scene.add_group(name, Some(parent));
    nodes.insert(g, id);
    id
}
