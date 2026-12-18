//! Writing a [`Scene`] as one binary glTF 2.0 file (.glb).
//!
//! Everything goes into one file: the node tree, meshes, materials, skins,
//! cameras, lights and every animation. Blender, Godot, Unreal, three.js and
//! Unity (with the glTFast or UnityGLTF packages) read it.
//!
//! Two optional glTF extensions are used, only when the scene needs them,
//! and neither is required to open the file:
//! - `KHR_lights_punctual` for lights (the sun);
//! - `EXT_mesh_gpu_instancing` for nodes with many copies of one mesh
//!   (plants). A viewer without it shows one copy.
//!
//! Node `i` of the scene is node `i` of the file, so node numbers kept in
//! `extras` stay right.

use crate::scene::{AlphaMode, Interpolation, LightKind, Scene, SceneError, Values};
use glam::{Quat, Vec3};
use serde_json::{Map, Value, json};

const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
const FLOAT: u32 = 5126;
const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;

pub const LIGHTS_EXTENSION: &str = "KHR_lights_punctual";
pub const INSTANCING_EXTENSION: &str = "EXT_mesh_gpu_instancing";

/// The scene as a .glb file. Fails when [`Scene::validate`] does.
pub fn to_glb(scene: &Scene) -> Result<Vec<u8>, SceneError> {
    let (json, bin) = to_json_and_bin(scene)?;
    // A .glb counts its length in 32 bits; leave room for the JSON.
    if bin.len() as u64 > u64::from(u32::MAX) - (64 << 20) {
        return Err(SceneError(format!(
            "the scene is too big for one .glb file ({} MB of data; the limit is about 4000 MB)",
            bin.len() >> 20
        )));
    }
    Ok(glb(
        &serde_json::to_vec(&json).expect("JSON from plain values"),
        &bin,
    ))
}

/// The glTF JSON and its binary buffer, before they are packed together.
/// The JSON's one buffer has no `uri`: it is the GLB's binary chunk.
pub fn to_json_and_bin(scene: &Scene) -> Result<(Value, Vec<u8>), SceneError> {
    scene.validate()?;
    let mut b = Builder::default();
    let mut extensions_used: Vec<&str> = Vec::new();

    // ---- Materials ----
    let materials: Vec<Value> = scene
        .materials
        .iter()
        .map(|m| {
            let mut v = json!({
                "name": m.name,
                "pbrMetallicRoughness": {
                    "baseColorFactor": m.base_color,
                    "metallicFactor": m.metallic.clamp(0.0, 1.0),
                    "roughnessFactor": m.roughness.clamp(0.0, 1.0),
                },
            });
            if m.double_sided {
                v["doubleSided"] = json!(true);
            }
            if m.alpha == AlphaMode::Blend {
                v["alphaMode"] = json!("BLEND");
            }
            if let Some(e) = &m.extras {
                v["extras"] = e.clone();
            }
            v
        })
        .collect();

    // ---- Meshes ----
    let meshes: Vec<Value> = scene
        .meshes
        .iter()
        .map(|m| {
            let mut attributes = Map::new();
            attributes.insert(
                "POSITION".into(),
                json!(b.vec3s(&m.positions, Some(ARRAY_BUFFER), true)),
            );
            if !m.normals.is_empty() {
                let normals: Vec<Vec3> =
                    m.normals.iter().map(|n| n.normalize_or(Vec3::Y)).collect();
                attributes.insert(
                    "NORMAL".into(),
                    json!(b.vec3s(&normals, Some(ARRAY_BUFFER), false)),
                );
            }
            if let Some(uvs) = &m.uvs {
                let flat: Vec<f32> = uvs.iter().flatten().copied().collect();
                attributes.insert(
                    "TEXCOORD_0".into(),
                    json!(b.floats(&flat, "VEC2", 2, Some(ARRAY_BUFFER))),
                );
            }
            if let Some(colors) = &m.colors {
                let flat: Vec<f32> = colors
                    .iter()
                    .flat_map(|c| c.map(|x| x.clamp(0.0, 1.0)))
                    .collect();
                attributes.insert(
                    "COLOR_0".into(),
                    json!(b.floats(&flat, "VEC4", 4, Some(ARRAY_BUFFER))),
                );
            }
            if let (Some(joints), Some(weights)) = (&m.joints, &m.weights) {
                let flat: Vec<u16> = joints.iter().flatten().copied().collect();
                let view = b.view(&le_bytes(&flat, u16::to_le_bytes), Some(ARRAY_BUFFER));
                let a = b.accessor(view, UNSIGNED_SHORT, joints.len(), "VEC4");
                attributes.insert("JOINTS_0".into(), json!(a));
                let flat: Vec<f32> = weights
                    .iter()
                    .flat_map(|w| normalized_weights(*w))
                    .collect();
                attributes.insert(
                    "WEIGHTS_0".into(),
                    json!(b.floats(&flat, "VEC4", 4, Some(ARRAY_BUFFER))),
                );
            }
            let view = b.view(
                &le_bytes(&m.indices, u32::to_le_bytes),
                Some(ELEMENT_ARRAY_BUFFER),
            );
            let indices = b.accessor(view, UNSIGNED_INT, m.indices.len(), "SCALAR");
            let mut primitive = json!({ "attributes": attributes, "indices": indices });
            if let Some(mat) = m.material {
                primitive["material"] = json!(mat.0);
            }
            json!({ "name": m.name, "primitives": [primitive] })
        })
        .collect();

    // ---- Nodes, cameras and lights ----
    let children = scene.all_children();
    let mut cameras = Vec::new();
    let mut lights = Vec::new();
    let mut nodes = Vec::with_capacity(scene.nodes.len());
    for (i, n) in scene.nodes.iter().enumerate() {
        let mut v = json!({ "name": n.name });
        let t = &n.transform;
        if t.translation != Vec3::ZERO {
            v["translation"] = json!(t.translation.to_array());
        }
        let r = t.rotation.normalize();
        if r != Quat::IDENTITY {
            v["rotation"] = json!(r.to_array());
        }
        if t.scale != Vec3::ONE {
            v["scale"] = json!(t.scale.to_array());
        }
        if !children[i].is_empty() {
            v["children"] = json!(children[i].iter().map(|c| c.0).collect::<Vec<_>>());
        }
        if let Some(m) = n.mesh {
            v["mesh"] = json!(m.0);
        }
        if let Some(s) = n.skin {
            v["skin"] = json!(s.0);
        }
        if let Some(c) = &n.camera {
            let mut p = json!({
                "yfov": c.fov_degrees.to_radians(),
                "znear": c.near,
            });
            if let Some(far) = c.far {
                p["zfar"] = json!(far.max(c.near * 1.001));
            }
            if let Some(aspect) = c.aspect {
                p["aspectRatio"] = json!(aspect);
            }
            cameras.push(json!({ "name": n.name, "type": "perspective", "perspective": p }));
            v["camera"] = json!(cameras.len() - 1);
        }
        let mut node_ext = Map::new();
        if let Some(l) = &n.light {
            let kind = match l.kind {
                LightKind::Directional => "directional",
            };
            lights.push(json!({
                "name": l.name,
                "type": kind,
                "color": l.color.map(|x| x.max(0.0)),
                "intensity": l.intensity.max(0.0),
            }));
            node_ext.insert(
                LIGHTS_EXTENSION.into(),
                json!({ "light": lights.len() - 1 }),
            );
        }
        if !n.instances.is_empty() {
            let translations: Vec<Vec3> = n.instances.iter().map(|t| t.translation).collect();
            let rotations: Vec<f32> = n
                .instances
                .iter()
                .flat_map(|t| t.rotation.normalize().to_array())
                .collect();
            let scales: Vec<Vec3> = n.instances.iter().map(|t| t.scale).collect();
            let tr = b.vec3s(&translations, None, false);
            let ro = b.floats(&rotations, "VEC4", 4, None);
            let sc = b.vec3s(&scales, None, false);
            node_ext.insert(
                INSTANCING_EXTENSION.into(),
                json!({ "attributes": { "TRANSLATION": tr, "ROTATION": ro, "SCALE": sc } }),
            );
            if !extensions_used.contains(&INSTANCING_EXTENSION) {
                extensions_used.push(INSTANCING_EXTENSION);
            }
        }
        if !node_ext.is_empty() {
            v["extensions"] = Value::Object(node_ext);
        }
        if let Some(e) = &n.extras {
            v["extras"] = e.clone();
        }
        nodes.push(v);
    }
    if !lights.is_empty() {
        extensions_used.push(LIGHTS_EXTENSION);
    }

    // ---- Skins ----
    let skins: Vec<Value> = scene
        .skins
        .iter()
        .map(|s| {
            let flat: Vec<f32> = s
                .inverse_bind
                .iter()
                .flat_map(glam::Mat4::to_cols_array)
                .collect();
            let ibm = b.floats(&flat, "MAT4", 16, None);
            let mut v = json!({
                "name": s.name,
                "inverseBindMatrices": ibm,
                "joints": s.joints.iter().map(|j| j.0).collect::<Vec<_>>(),
            });
            if let Some(top) = s.skeleton {
                v["skeleton"] = json!(top.0);
            }
            v
        })
        .collect();

    // ---- Animations ----
    let animations: Vec<Value> = scene
        .animations
        .iter()
        .filter(|a| !a.channels.is_empty())
        .map(|a| {
            let mut samplers = Vec::new();
            let mut channels = Vec::new();
            for c in &a.channels {
                let input = b.times(&c.times);
                let output = match &c.values {
                    Values::Translation(v) | Values::Scale(v) => b.vec3s(v, None, false),
                    Values::Rotation(q) => {
                        let flat: Vec<f32> =
                            q.iter().flat_map(|q| q.normalize().to_array()).collect();
                        b.floats(&flat, "VEC4", 4, None)
                    }
                };
                let interpolation = match c.interpolation {
                    Interpolation::Linear => "LINEAR",
                    Interpolation::Step => "STEP",
                };
                samplers.push(json!({
                    "input": input, "output": output, "interpolation": interpolation,
                }));
                channels.push(json!({
                    "sampler": samplers.len() - 1,
                    "target": { "node": c.node.0, "path": c.values.path() },
                }));
            }
            let mut v = json!({ "name": a.name, "samplers": samplers, "channels": channels });
            if let Some(e) = &a.extras {
                v["extras"] = e.clone();
            }
            v
        })
        .collect();

    b.pad();
    let mut gltf_scene = json!({
        "name": scene.name,
        "nodes": scene.roots().iter().map(|r| r.0).collect::<Vec<_>>(),
    });
    if let Some(e) = &scene.extras {
        gltf_scene["extras"] = e.clone();
    }
    let mut root = json!({
        "asset": { "version": "2.0", "generator": "TerraForge" },
        "scene": 0,
        "scenes": [gltf_scene],
    });
    let mut put = |key: &str, list: Vec<Value>| {
        if !list.is_empty() {
            root[key] = Value::Array(list);
        }
    };
    put("nodes", nodes);
    put("meshes", meshes);
    put("materials", materials);
    put("skins", skins);
    put("cameras", cameras);
    put("animations", animations);
    if !b.bin.is_empty() {
        root["buffers"] = json!([{ "byteLength": b.bin.len() }]);
        root["bufferViews"] = Value::Array(b.views);
        root["accessors"] = Value::Array(b.accessors);
    }
    if !lights.is_empty() {
        root["extensions"] = json!({ LIGHTS_EXTENSION: { "lights": lights } });
    }
    if !extensions_used.is_empty() {
        root["extensionsUsed"] = json!(extensions_used);
    }
    Ok((root, b.bin))
}

/// Weights that add up to 1, as glTF asks. All-zero weights go to the
/// first bone.
fn normalized_weights(w: [f32; 4]) -> [f32; 4] {
    let w = w.map(|x| if x.is_finite() { x.max(0.0) } else { 0.0 });
    let sum: f32 = w.iter().sum();
    if sum <= 0.0 {
        [1.0, 0.0, 0.0, 0.0]
    } else {
        w.map(|x| x / sum)
    }
}

/// Collects the binary data and the JSON that describes it.
#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Builder {
    fn pad(&mut self) {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
    }

    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.pad();
        let mut v = json!({
            "buffer": 0,
            "byteOffset": self.bin.len(),
            "byteLength": bytes.len(),
        });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(v);
        self.views.len() - 1
    }

    fn accessor(&mut self, view: usize, component: u32, count: usize, kind: &str) -> usize {
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": component,
            "count": count,
            "type": kind,
        }));
        self.accessors.len() - 1
    }

    fn floats(&mut self, data: &[f32], kind: &str, per: usize, target: Option<u32>) -> usize {
        let view = self.view(&le_bytes(data, f32::to_le_bytes), target);
        self.accessor(view, FLOAT, data.len() / per, kind)
    }

    fn vec3s(&mut self, data: &[Vec3], target: Option<u32>, bounds: bool) -> usize {
        let flat: Vec<f32> = data.iter().flat_map(|v| v.to_array()).collect();
        let a = self.floats(&flat, "VEC3", 3, target);
        if bounds && !data.is_empty() {
            let (lo, hi) = data.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(lo, hi), p| (lo.min(*p), hi.max(*p)),
            );
            self.accessors[a]["min"] = json!(lo.to_array());
            self.accessors[a]["max"] = json!(hi.to_array());
        }
        a
    }

    /// Key times. glTF needs their smallest and largest value.
    fn times(&mut self, times: &[f32]) -> usize {
        let a = self.floats(times, "SCALAR", 1, None);
        let lo = times.iter().copied().fold(f32::MAX, f32::min);
        let hi = times.iter().copied().fold(f32::MIN, f32::max);
        self.accessors[a]["min"] = json!([lo]);
        self.accessors[a]["max"] = json!([hi]);
        a
    }
}

fn le_bytes<T: Copy, const N: usize>(data: &[T], to: impl Fn(T) -> [u8; N]) -> Vec<u8> {
    data.iter().flat_map(|v| to(*v)).collect()
}

/// Pack JSON and binary data into the GLB container.
pub fn glb(json: &[u8], bin: &[u8]) -> Vec<u8> {
    let mut json = json.to_vec();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut bin = bin.to_vec();
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let with_bin = !bin.is_empty();
    let total = 12 + 8 + json.len() + if with_bin { 8 + bin.len() } else { 0 };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    if with_bin {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
    }
    out
}
