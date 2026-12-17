//! Writing characters out for Unity and other engines, as binary glTF (.glb).
//!
//! What goes in the file:
//! - the model (positions, normals, vertex colours, triangles), in metres,
//!   Y up, facing +Z, as glTF asks;
//! - the skeleton as a node tree, bone names kept as they are. Auto-rigged
//!   bones already use Unity's Humanoid names (Hips, Spine, LeftUpperArm...),
//!   so Unity's Humanoid avatar maps them by itself. Each bone node also has
//!   `extras.unityHumanBone` when it fits a Humanoid slot;
//! - the skin (4 bones per point) and inverse bind matrices;
//! - every clip as a glTF animation, with Linear or Step keys;
//! - the current pose as one more short clip named "Current pose", when it
//!   differs from the rest pose.
//!
//! Unity reads .glb with the glTFast or UnityGLTF packages.

use crate::character::Character;
use crate::clip::{Clip, Key};
use crate::pose::Pose;
use glam::{Mat4, Quat, Vec3};
use serde_json::{Value, json};

/// Name of the extra clip that holds the pose being edited.
pub const CURRENT_POSE_CLIP: &str = "Current pose";

const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
const FLOAT: u32 = 5126;
const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;

/// Collects the binary data and the JSON that describes it.
struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Builder {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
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

/// More to write with [`to_glb_with`].
#[derive(Clone, Debug, Default)]
pub struct GlbExtras<'a> {
    /// Texture positions (`TEXCOORD_0`), one per point of the mesh, (0, 0) at
    /// the top-left of a picture as glTF has it.
    pub uvs: Option<&'a [[f32; 2]]>,
    /// The model's material in place of the plain vertex-colour one: its
    /// name and the glTF `extras` to give it (for example the node-graph
    /// material it stands for).
    pub material: Option<(String, serde_json::Value)>,
}

/// A copy of the character whose points are cut apart as `source` says:
/// new point `k` copies point `source[k]` of the original (position, normal,
/// colour and skin weights), and `indices` are the new triangles. Used to give
/// each triangle texture positions of its own before [`to_glb_with`].
pub fn with_points_cut(ch: &Character, source: &[u32], indices: &[u32]) -> Character {
    fn pick<T: Clone>(from: &[T], source: &[u32]) -> Vec<T> {
        source
            .iter()
            .filter_map(|&i| from.get(i as usize).cloned())
            .collect()
    }
    let mut out = ch.clone();
    out.mesh.positions = pick(&ch.mesh.positions, source);
    out.mesh.normals = pick(&ch.mesh.normals, source);
    out.mesh.colors = pick(&ch.mesh.colors, source);
    out.mesh.indices = indices.to_vec();
    if let (Some(skin), Some(old)) = (&mut out.skin, &ch.skin) {
        skin.joints = pick(&old.joints, source);
        skin.weights = pick(&old.weights, source);
    }
    out
}

/// The character as a .glb file.
pub fn to_glb(ch: &Character, current_pose: Option<&Pose>) -> Vec<u8> {
    to_glb_with(ch, current_pose, &GlbExtras::default())
}

/// The character as a .glb file, with texture positions or a named
/// material when `extras` has them.
pub fn to_glb_with(ch: &Character, current_pose: Option<&Pose>, extras: &GlbExtras) -> Vec<u8> {
    let mut b = Builder {
        bin: Vec::new(),
        views: Vec::new(),
        accessors: Vec::new(),
    };
    let mesh = &ch.mesh;
    let rigged = ch.is_rigged();

    // ---- Model ----
    let mut attributes = serde_json::Map::new();
    attributes.insert(
        "POSITION".into(),
        json!(b.vec3s(&mesh.positions, Some(ARRAY_BUFFER), true)),
    );
    attributes.insert(
        "NORMAL".into(),
        json!(b.vec3s(&mesh.normals, Some(ARRAY_BUFFER), false)),
    );
    let colours: Vec<f32> = mesh.colors.iter().flatten().copied().collect();
    attributes.insert(
        "COLOR_0".into(),
        json!(b.floats(&colours, "VEC3", 3, Some(ARRAY_BUFFER))),
    );
    if let Some(uvs) = extras.uvs.filter(|u| u.len() == mesh.positions.len()) {
        let flat: Vec<f32> = uvs.iter().flatten().copied().collect();
        attributes.insert(
            "TEXCOORD_0".into(),
            json!(b.floats(&flat, "VEC2", 2, Some(ARRAY_BUFFER))),
        );
    }
    if let (true, Some(skin)) = (rigged, &ch.skin) {
        let joints: Vec<u16> = skin.joints.iter().flatten().copied().collect();
        let view = b.view(&le_bytes(&joints, u16::to_le_bytes), Some(ARRAY_BUFFER));
        let a = b.accessor(view, UNSIGNED_SHORT, skin.joints.len(), "VEC4");
        attributes.insert("JOINTS_0".into(), json!(a));
        let weights: Vec<f32> = skin.weights.iter().flatten().copied().collect();
        attributes.insert(
            "WEIGHTS_0".into(),
            json!(b.floats(&weights, "VEC4", 4, Some(ARRAY_BUFFER))),
        );
    }
    let view = b.view(
        &le_bytes(&mesh.indices, u32::to_le_bytes),
        Some(ELEMENT_ARRAY_BUFFER),
    );
    let indices = b.accessor(view, UNSIGNED_INT, mesh.indices.len(), "SCALAR");

    let mut nodes = vec![
        json!({ "name": ch.name, "children": [1] }),
        json!({ "name": format!("{}_Model", ch.name), "mesh": 0 }),
    ];
    let mut skins = Vec::new();
    let mut animations = Vec::new();

    // ---- Skeleton, skin and clips ----
    if let (true, Some(skel), Some(skin)) = (rigged, &ch.skeleton, &ch.skin) {
        let first = nodes.len();
        for (i, bone) in skel.bones.iter().enumerate() {
            let r = bone.rest;
            let mut node = json!({
                "name": bone.name,
                "translation": r.translation.to_array(),
                "rotation": r.rotation.normalize().to_array(),
                "scale": r.scale.to_array(),
            });
            let children: Vec<usize> = skel.children(i).map(|c| first + c).collect();
            if !children.is_empty() {
                node["children"] = json!(children);
            }
            if let Some(u) = &bone.unity {
                node["extras"] = json!({ "unityHumanBone": u });
            }
            nodes.push(node);
        }
        let roots: Vec<usize> = (0..skel.len())
            .filter(|&i| skel.bones[i].parent.is_none())
            .map(|i| first + i)
            .collect();
        if let Some(children) = nodes[0]["children"].as_array_mut() {
            children.extend(roots.iter().map(|r| json!(r)));
        }
        let ibm: Vec<f32> = skin
            .inverse_bind
            .iter()
            .flat_map(Mat4::to_cols_array)
            .collect();
        let ibm = b.floats(&ibm, "MAT4", 16, None);
        skins.push(json!({
            "inverseBindMatrices": ibm,
            "joints": (first..first + skel.len()).collect::<Vec<_>>(),
            "skeleton": roots.first().copied().unwrap_or(first),
        }));
        nodes[1]["skin"] = json!(0);

        let mut clips: Vec<Clip> = ch.clips.clone();
        if let Some(pose) = current_pose.filter(|p| p.local.len() == skel.len())
            && *pose != Pose::rest(skel)
        {
            clips.push(Clip::from_poses(
                CURRENT_POSE_CLIP,
                skel,
                &[(0.0, pose.clone()), (1.0 / 30.0, pose.clone())],
                false,
            ));
        }
        for clip in &clips {
            let (clip, shapes) = crate::bake::for_gltf(clip, skel);
            let mut samplers = Vec::new();
            let mut channels = Vec::new();
            for (track, &interpolation) in clip.tracks.iter().zip(&shapes) {
                let Some(bone) = skel.find(&track.bone) else {
                    continue;
                };
                let node = first + bone;
                let mut add = |path: &str, input: usize, output: usize| {
                    samplers.push(json!({
                        "input": input, "output": output, "interpolation": interpolation,
                    }));
                    channels.push(json!({
                        "sampler": samplers.len() - 1,
                        "target": { "node": node, "path": path },
                    }));
                };
                if !track.translation.is_empty() {
                    let (t, v) = split(&track.translation, |v: Vec3| v.to_array());
                    add("translation", b.times(&t), b.floats(&v, "VEC3", 3, None));
                }
                if !track.rotation.is_empty() {
                    let (t, v) = split(&track.rotation, |q: Quat| q.normalize().to_array());
                    add("rotation", b.times(&t), b.floats(&v, "VEC4", 4, None));
                }
                if !track.scale.is_empty() {
                    let (t, v) = split(&track.scale, |v: Vec3| v.to_array());
                    add("scale", b.times(&t), b.floats(&v, "VEC3", 3, None));
                }
            }
            if !channels.is_empty() {
                animations.push(json!({
                    "name": clip.name,
                    "samplers": samplers,
                    "channels": channels,
                    "extras": {
                        "loop": clip.looping,
                        "length": clip.length,
                        "rootMotion": crate::motion::RootMotion::of(&clip, skel).id(),
                    },
                }));
            }
        }
    }

    while !b.bin.len().is_multiple_of(4) {
        b.bin.push(0);
    }
    let mut root = json!({
        "asset": { "version": "2.0", "generator": "TerraForge" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "meshes": [{
            "name": ch.name,
            "primitives": [{ "attributes": attributes, "indices": indices, "material": 0 }],
        }],
        "materials": [{
            "name": format!("{}_Colours", ch.name),
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "metallicFactor": 0.0,
                "roughnessFactor": 0.9,
            },
        }],
        "buffers": [{ "byteLength": b.bin.len() }],
        "bufferViews": b.views,
        "accessors": b.accessors,
    });
    if let Some((name, material_extras)) = &extras.material {
        root["materials"][0]["name"] = json!(name);
        root["materials"][0]["extras"] = material_extras.clone();
    }
    if !skins.is_empty() {
        root["skins"] = json!(skins);
    }
    if !animations.is_empty() {
        root["animations"] = json!(animations);
    }
    glb(
        &serde_json::to_vec(&root).expect("JSON from plain values"),
        &b.bin,
    )
}

fn split<T: Copy, const N: usize>(
    keys: &[Key<T>],
    to: impl Fn(T) -> [f32; N],
) -> (Vec<f32>, Vec<f32>) {
    let times = keys.iter().map(|k| k.time).collect();
    let values = keys.iter().flat_map(|k| to(k.value)).collect();
    (times, values)
}

/// Pack JSON and binary data into the GLB container.
fn glb(json: &[u8], bin: &[u8]) -> Vec<u8> {
    let mut json = json.to_vec();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(bin);
    out
}
