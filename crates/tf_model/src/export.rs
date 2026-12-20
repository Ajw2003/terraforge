//! Export for game engines.
//!
//! - **glTF binary (.glb)**: the main format. Unity reads it with the
//!   glTFast or UnityGLTF package, Godot and Blender read it directly.
//! - **OBJ + MTL**: a plain fallback every tool reads (shape, UVs, material
//!   colours; no place/turn/size, so models are written in world space).
//!
//! Axes: TerraForge and glTF are both right-handed with Y up and metres,
//! so nothing is flipped here. Unity's importers turn glTF into Unity space
//! themselves (Unity = (-x, y, z), see export-notes 0.1a).
//!
//! Faces are cut into triangles. Each material slot becomes its own
//! primitive (sub-mesh in Unity), so the slot order is the Unity material
//! order. Hard edges, flat faces and UV seams split points as engines need.

use std::collections::{BTreeMap, HashMap};

use glam::{Vec2, Vec3};
use serde_json::{Value, json};

use crate::mesh::{MaterialSlot, Mesh};
use crate::model::Transform;

/// One model to export.
pub struct ExportObject<'a> {
    pub name: &'a str,
    /// The finished shape (modifiers already applied).
    pub mesh: &'a Mesh,
    pub transform: Transform,
}

/// An empty node that holds other nodes: a group from the scene list.
/// Unity shows it as a parent in the Hierarchy.
pub struct ExportParent<'a> {
    pub name: &'a str,
    /// Where the node is in the world: the middle of what it holds. It has
    /// no turn or size, so what it holds keeps its own.
    pub position: Vec3,
    /// The parent it is inside, by place in [`Hierarchy::parents`]; None at the top.
    pub parent: Option<usize>,
}

/// Parent nodes to write, and which one each object sits under. The
/// default has none, so every object is at the top of the file.
#[derive(Default)]
pub struct Hierarchy<'a> {
    pub parents: Vec<ExportParent<'a>>,
    /// One per object, in the same order: the parent it sits under.
    /// Missing entries mean the top.
    pub object_parent: Vec<Option<usize>>,
}

impl Hierarchy<'_> {
    /// The parent of object `i`, if it names one that exists.
    pub fn of_object(&self, i: usize) -> Option<usize> {
        self.object_parent
            .get(i)
            .copied()
            .flatten()
            .filter(|p| *p < self.parents.len())
    }

    /// Parent `p`'s parent, if it names an earlier one (so there can be no loop).
    pub fn of_parent(&self, p: usize) -> Option<usize> {
        self.parents[p].parent.filter(|q| *q < p)
    }

    /// World position of a parent, or zero for the top.
    pub fn position(&self, p: Option<usize>) -> Vec3 {
        p.map_or(Vec3::ZERO, |p| self.parents[p].position)
    }
}

/// Move the objects together so the middle of their base sits at 0, 0, 0:
/// centred on x and z, resting on y = 0. Their places relative to each
/// other stay the same. Returns how far they moved.
pub fn move_to_origin(objects: &mut [ExportObject]) -> Vec3 {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for o in objects.iter() {
        let m = o.transform.matrix();
        for p in &o.mesh.positions {
            let w = m.transform_point3(*p);
            lo = lo.min(w);
            hi = hi.max(w);
        }
    }
    if !lo.is_finite() || !hi.is_finite() {
        return Vec3::ZERO;
    }
    let shift = Vec3::new(-(lo.x + hi.x) * 0.5, -lo.y, -(lo.z + hi.z) * 0.5);
    for o in objects.iter_mut() {
        o.transform.translation += shift;
    }
    shift
}

/// Points as an engine wants them: one per distinct (position, normal, UV).
#[derive(Clone, Debug, Default)]
pub struct RenderMesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    /// Triangles for each material slot.
    pub indices: Vec<Vec<u32>>,
}

/// Normal for every face corner: flat faces use the face normal; smooth
/// faces blend with smooth neighbours around the point, but not across hard
/// edges.
pub fn corner_normals(mesh: &Mesh) -> Vec<Vec<Vec3>> {
    let face_n: Vec<Vec3> = (0..mesh.faces.len() as u32)
        .map(|f| mesh.face_normal(f))
        .collect();
    let face_w: Vec<Vec3> = (0..mesh.faces.len() as u32)
        .map(|f| face_n[f as usize] * mesh.face_area(f).max(1e-12))
        .collect();
    let ef = mesh.edge_faces();
    // Group corners around each point: smooth faces that share a non-hard
    // edge at that point are in the same group.
    let mut parent: HashMap<(u32, usize), (u32, usize)> = HashMap::new();
    fn find(p: &mut HashMap<(u32, usize), (u32, usize)>, c: (u32, usize)) -> (u32, usize) {
        let mut r = c;
        while let Some(&n) = p.get(&r) {
            if n == r {
                break;
            }
            r = n;
        }
        r
    }
    for (fi, f) in mesh.faces.iter().enumerate() {
        for c in 0..f.len() {
            parent.insert((fi as u32, c), (fi as u32, c));
        }
    }
    for (e, fs) in &ef {
        if fs.len() != 2 || mesh.sharp.contains(e) {
            continue;
        }
        let (f, g) = (fs[0], fs[1]);
        if !mesh.faces[f as usize].smooth || !mesh.faces[g as usize].smooth {
            continue;
        }
        for v in [e.0, e.1] {
            let cf = (f, mesh.faces[f as usize].corner_of(v).unwrap());
            let cg = (g, mesh.faces[g as usize].corner_of(v).unwrap());
            let (a, b) = (find(&mut parent, cf), find(&mut parent, cg));
            if a != b {
                parent.insert(a, b);
            }
        }
    }
    let mut sums: HashMap<(u32, usize), Vec3> = HashMap::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        for c in 0..f.len() {
            let r = find(&mut parent, (fi as u32, c));
            *sums.entry(r).or_default() += face_w[fi];
        }
    }
    mesh.faces
        .iter()
        .enumerate()
        .map(|(fi, f)| {
            (0..f.len())
                .map(|c| {
                    if !f.smooth {
                        return face_n[fi];
                    }
                    let r = find(&mut parent, (fi as u32, c));
                    sums[&r].normalize_or(face_n[fi])
                })
                .collect()
        })
        .collect()
}

/// Cut into triangles and split points where normals or UVs differ.
pub fn render_mesh(mesh: &Mesh) -> RenderMesh {
    let normals = corner_normals(mesh);
    let slots = mesh.materials.len().max(1);
    let mut out = RenderMesh {
        indices: vec![Vec::new(); slots],
        ..Default::default()
    };
    let mut seen: HashMap<(u32, [u32; 3], [u32; 2]), u32> = HashMap::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        let ids: Vec<u32> = (0..f.len())
            .map(|c| {
                let n = normals[fi][c];
                let uv = f.uvs[c];
                let key = (
                    f.verts[c],
                    [n.x.to_bits(), n.y.to_bits(), n.z.to_bits()],
                    [uv.x.to_bits(), uv.y.to_bits()],
                );
                *seen.entry(key).or_insert_with(|| {
                    out.positions.push(mesh.positions[f.verts[c] as usize]);
                    out.normals.push(n);
                    out.uvs.push(uv);
                    (out.positions.len() - 1) as u32
                })
            })
            .collect();
        let slot = (f.material as usize).min(slots - 1);
        for t in mesh.triangulate_face(fi as u32) {
            out.indices[slot].extend([ids[t[0]], ids[t[1]], ids[t[2]]]);
        }
    }
    out
}

/// Things worth telling the user after an export.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportSummary {
    pub models: usize,
    pub triangles: usize,
    pub materials: usize,
    pub bytes: usize,
}

impl ExportSummary {
    pub fn message(&self, file: &str) -> String {
        let n = |count: usize, word: &str| {
            if count == 1 {
                format!("1 {word}")
            } else {
                format!("{count} {word}s")
            }
        };
        format!(
            "Saved {file}: {}, {}, {}. In Unity, add the glTFast package, then drag the file into Assets.",
            n(self.models, "model"),
            n(self.triangles, "triangle"),
            n(self.materials, "material")
        )
    }
}

/// Painted maps for one model, as PNG files, to carry inside a .glb.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlbTextures {
    /// sRGB colour.
    pub base_color: Vec<u8>,
    /// Occlusion in red, roughness in green, metallic in blue.
    pub orm: Vec<u8>,
    /// Tangent-space normal, green up.
    pub normal: Vec<u8>,
    /// sRGB glow, if anything glows.
    pub emissive: Option<Vec<u8>>,
}

/// Write models as one binary glTF (.glb) file.
pub fn to_glb(objects: &[ExportObject]) -> (Vec<u8>, ExportSummary) {
    to_glb_textured(objects, &[])
}

/// Write models as one .glb. `textures[i]`, when given, is painted onto
/// `objects[i]`: the model gets one material that uses the maps, in place
/// of its material slots.
pub fn to_glb_textured(
    objects: &[ExportObject],
    textures: &[Option<&GlbTextures>],
) -> (Vec<u8>, ExportSummary) {
    to_glb_grouped(objects, textures, &Hierarchy::default())
}

/// [`to_glb_textured`], with the objects under parent nodes. A parent
/// only moves; each object keeps its world place, turn and size.
pub fn to_glb_grouped(
    objects: &[ExportObject],
    textures: &[Option<&GlbTextures>],
    hierarchy: &Hierarchy,
) -> (Vec<u8>, ExportSummary) {
    let mut images: Vec<Value> = Vec::new();
    let mut gl_textures: Vec<Value> = Vec::new();
    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    let mut material_index: BTreeMap<String, usize> = BTreeMap::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut summary = ExportSummary {
        models: objects.len(),
        ..Default::default()
    };

    let mut push_view = |bin: &mut Vec<u8>, bytes: &[u8], target: u32| -> usize {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        let mut view = json!({"buffer": 0, "byteOffset": offset, "byteLength": bytes.len()});
        if target != 0 {
            view["target"] = json!(target);
        }
        views.push(view);
        views.len() - 1
    };

    for (oi, obj) in objects.iter().enumerate() {
        let painted = textures.get(oi).copied().flatten();
        let rm = render_mesh(obj.mesh);
        let mut prims = Vec::new();
        let parent_at = hierarchy.position(hierarchy.of_object(oi));
        if rm.positions.is_empty() {
            nodes.push(node_json(obj, parent_at));
            continue;
        }
        let f32s = |v: &[f32]| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
        let pos: Vec<f32> = rm.positions.iter().flat_map(|p| p.to_array()).collect();
        let nrm: Vec<f32> = rm.normals.iter().flat_map(|p| p.to_array()).collect();
        // glTF puts UV (0, 0) at the top left of the picture; TerraForge, like
        // Blender, at the bottom left.
        let uv: Vec<f32> = rm.uvs.iter().flat_map(|p| [p.x, 1.0 - p.y]).collect();
        let (lo, hi) = rm
            .positions
            .iter()
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
                (lo.min(*p), hi.max(*p))
            });
        let vp = push_view(&mut bin, &f32s(&pos), 34962);
        accessors.push(json!({"bufferView": vp, "componentType": 5126, "count": rm.positions.len(), "type": "VEC3",
            "min": lo.to_array(), "max": hi.to_array()}));
        let a_pos = accessors.len() - 1;
        let vn = push_view(&mut bin, &f32s(&nrm), 34962);
        accessors.push(json!({"bufferView": vn, "componentType": 5126, "count": rm.normals.len(), "type": "VEC3"}));
        let a_nrm = accessors.len() - 1;
        let vu = push_view(&mut bin, &f32s(&uv), 34962);
        accessors.push(
            json!({"bufferView": vu, "componentType": 5126, "count": rm.uvs.len(), "type": "VEC2"}),
        );
        let a_uv = accessors.len() - 1;
        let small = rm.positions.len() <= u16::MAX as usize;
        for (slot, idx) in rm.indices.iter().enumerate() {
            if idx.is_empty() {
                continue;
            }
            summary.triangles += idx.len() / 3;
            let bytes: Vec<u8> = if small {
                idx.iter().flat_map(|&i| (i as u16).to_le_bytes()).collect()
            } else {
                idx.iter().flat_map(|&i| i.to_le_bytes()).collect()
            };
            let vi = push_view(&mut bin, &bytes, 34963);
            accessors.push(json!({"bufferView": vi, "componentType": if small { 5123 } else { 5125 }, "count": idx.len(), "type": "SCALAR"}));
            let a_idx = accessors.len() - 1;
            let mi = if let Some(tex) = painted {
                let key = format!("\u{0}painted {oi}");
                if let Some(mi) = material_index.get(&key) {
                    *mi
                } else {
                    let mut image = |bytes: &[u8]| -> usize {
                        let v = push_view(&mut bin, bytes, 0);
                        images.push(json!({"bufferView": v, "mimeType": "image/png"}));
                        gl_textures.push(json!({"sampler": 0, "source": images.len() - 1}));
                        gl_textures.len() - 1
                    };
                    let t_base = image(&tex.base_color);
                    let t_orm = image(&tex.orm);
                    let t_normal = image(&tex.normal);
                    let t_glow = tex.emissive.as_deref().map(&mut image);
                    let mut m = json!({
                        "name": format!("{} painted", obj.name),
                        "pbrMetallicRoughness": {
                            "baseColorTexture": {"index": t_base},
                            "metallicRoughnessTexture": {"index": t_orm},
                            "metallicFactor": 1.0,
                            "roughnessFactor": 1.0
                        },
                        "normalTexture": {"index": t_normal},
                        "occlusionTexture": {"index": t_orm},
                    });
                    if let Some(t) = t_glow {
                        m["emissiveTexture"] = json!({"index": t});
                        m["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                    }
                    materials.push(m);
                    material_index.insert(key, materials.len() - 1);
                    materials.len() - 1
                }
            } else {
                let slot_def = obj.mesh.materials.get(slot).cloned().unwrap_or_default();
                *material_index
                    .entry(slot_def.name.clone())
                    .or_insert_with(|| {
                        materials.push(material_json(&slot_def));
                        materials.len() - 1
                    })
            };
            prims.push(json!({
                "attributes": {"POSITION": a_pos, "NORMAL": a_nrm, "TEXCOORD_0": a_uv},
                "indices": a_idx,
                "material": mi,
                "mode": 4
            }));
        }
        meshes.push(json!({"name": obj.name, "primitives": prims}));
        let mut node = node_json(obj, parent_at);
        node["mesh"] = json!(meshes.len() - 1);
        nodes.push(node);
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    summary.materials = materials.len();
    // Parent nodes come after the objects, each placed inside its own parent.
    let first_parent = nodes.len();
    let mut roots: Vec<usize> = Vec::new();
    for i in 0..objects.len() {
        if hierarchy.of_object(i).is_none() {
            roots.push(i);
        }
    }
    for (p, parent) in hierarchy.parents.iter().enumerate() {
        let above = hierarchy.of_parent(p);
        let local = parent.position - hierarchy.position(above);
        let mut children: Vec<usize> = (0..objects.len())
            .filter(|&i| hierarchy.of_object(i) == Some(p))
            .collect();
        children.extend(
            (0..hierarchy.parents.len())
                .filter(|&q| hierarchy.of_parent(q) == Some(p))
                .map(|q| first_parent + q),
        );
        let mut node = json!({"name": parent.name, "extras": {"terraforge_group": true}});
        if local != Vec3::ZERO {
            node["translation"] = json!(local.to_array());
        }
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        nodes.push(node);
        if above.is_none() {
            roots.push(first_parent + p);
        }
    }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "TerraForge modeling"},
        "scene": 0,
        "scenes": [{"name": "TerraForge models", "nodes": roots}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
    });
    if !images.is_empty() {
        doc["images"] = json!(images);
        doc["textures"] = json!(gl_textures);
        // Smooth, mipmapped, repeating.
        doc["samplers"] =
            json!([{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]);
    }
    if !bin.is_empty() {
        doc["buffers"] = json!([{"byteLength": bin.len()}]);
    }
    let mut json_bytes = serde_json::to_vec(&doc).expect("glTF JSON");
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let total = 12 + 8 + json_bytes.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json_bytes);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
    }
    summary.bytes = out.len();
    (out, summary)
}

/// An object's node. `parent_at` is where its parent node is in the world
/// (zero at the top); parents only move, so only the place changes.
fn node_json(obj: &ExportObject, parent_at: Vec3) -> Value {
    let t = obj.transform;
    let mut node = json!({"name": obj.name});
    let place = t.translation - parent_at;
    if place != Vec3::ZERO {
        node["translation"] = json!(place.to_array());
    }
    if t.rotation != glam::Quat::IDENTITY {
        node["rotation"] = json!(t.rotation.normalize().to_array());
    }
    if t.scale != Vec3::ONE {
        node["scale"] = json!(t.scale.to_array());
    }
    node
}

fn material_json(m: &MaterialSlot) -> Value {
    let mut v = json!({
        "name": m.name,
        "pbrMetallicRoughness": {"baseColorFactor": m.color, "metallicFactor": 0.0, "roughnessFactor": 0.8},
    });
    if m.color[3] < 0.999 {
        v["alphaMode"] = json!("BLEND");
    }
    if let Some(node) = &m.node_material {
        v["extras"] = json!({"terraforge_material": node});
    }
    v
}

/// Write models as OBJ text plus an MTL text (material colours). Models
/// are written in world space. `mtl_name` is the file name the OBJ points
/// at (for example "crate.mtl").
pub fn to_obj(objects: &[ExportObject], mtl_name: &str) -> (String, String) {
    use std::fmt::Write;
    let mut obj = String::new();
    let mut mtl = String::new();
    let _ = writeln!(
        obj,
        "# TerraForge modeling export. Metres, Y up, right-handed."
    );
    let _ = writeln!(obj, "mtllib {mtl_name}");
    let mut written: BTreeMap<String, ()> = BTreeMap::new();
    let (mut vo, mut to, mut no) = (1usize, 1usize, 1usize);
    for o in objects {
        let mut world = o.mesh.clone();
        world.transform(o.transform.matrix());
        let rm = render_mesh(&world);
        let _ = writeln!(obj, "o {}", o.name.replace(char::is_whitespace, "_"));
        for p in &rm.positions {
            let _ = writeln!(obj, "v {} {} {}", p.x, p.y, p.z);
        }
        for t in &rm.uvs {
            let _ = writeln!(obj, "vt {} {}", t.x, t.y);
        }
        for n in &rm.normals {
            let _ = writeln!(obj, "vn {} {} {}", n.x, n.y, n.z);
        }
        for (slot, idx) in rm.indices.iter().enumerate() {
            if idx.is_empty() {
                continue;
            }
            let m = world.materials.get(slot).cloned().unwrap_or_default();
            let name = m.name.replace(char::is_whitespace, "_");
            if written.insert(name.clone(), ()).is_none() {
                let _ = writeln!(
                    mtl,
                    "newmtl {name}\nKd {} {} {}\nd {}\n",
                    m.color[0], m.color[1], m.color[2], m.color[3]
                );
            }
            let _ = writeln!(obj, "usemtl {name}");
            for t in idx.chunks(3) {
                let f = |i: u32| {
                    let (a, b, c) = (i as usize + vo, i as usize + to, i as usize + no);
                    format!("{a}/{b}/{c}")
                };
                let _ = writeln!(obj, "f {} {} {}", f(t[0]), f(t[1]), f(t[2]));
            }
        }
        vo += rm.positions.len();
        to += rm.uvs.len();
        no += rm.normals.len();
    }
    (obj, mtl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::{cube, uv_sphere};

    /// The JSON part of a .glb.
    fn glb_json(bytes: &[u8]) -> Value {
        let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&bytes[20..20 + len]).unwrap()
    }

    #[test]
    fn groups_become_parent_nodes_and_objects_keep_their_world_place() {
        let m = cube(1.0);
        let at = |x: f32| Transform {
            translation: Vec3::new(x, 1.0, 5.0),
            ..Transform::default()
        };
        let objects = [
            ExportObject {
                name: "Ball",
                mesh: &m,
                transform: at(2.0),
            },
            ExportObject {
                name: "Ball 2",
                mesh: &m,
                transform: at(4.0),
            },
            ExportObject {
                name: "Tower",
                mesh: &m,
                transform: at(9.0),
            },
        ];
        let hierarchy = Hierarchy {
            parents: vec![
                ExportParent {
                    name: "Balls",
                    position: Vec3::new(3.0, 1.0, 5.0),
                    parent: None,
                },
                ExportParent {
                    name: "Inner",
                    position: Vec3::new(4.0, 1.0, 5.0),
                    parent: Some(0),
                },
            ],
            object_parent: vec![Some(0), Some(1), None],
        };
        let (bytes, _) = to_glb_grouped(&objects, &[], &hierarchy);
        let doc = glb_json(&bytes);
        let nodes = doc["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 5);
        assert_eq!(
            doc["scenes"][0]["nodes"],
            json!([2, 3]),
            "Tower and Balls at the top"
        );
        assert_eq!(nodes[3]["name"], "Balls");
        assert_eq!(nodes[3]["children"], json!([0, 4]));
        assert_eq!(nodes[4]["name"], "Inner");
        assert_eq!(nodes[4]["children"], json!([1]));
        // Each object's place inside its parents adds up to its world place.
        let v = |n: &Value| {
            n.get("translation")
                .map(|t| {
                    Vec3::new(
                        t[0].as_f64().unwrap() as f32,
                        t[1].as_f64().unwrap() as f32,
                        t[2].as_f64().unwrap() as f32,
                    )
                })
                .unwrap_or(Vec3::ZERO)
        };
        assert!((v(&nodes[3]) + v(&nodes[0]) - at(2.0).translation).length() < 1e-5);
        assert!((v(&nodes[3]) + v(&nodes[4]) + v(&nodes[1]) - at(4.0).translation).length() < 1e-5);
        assert!((v(&nodes[2]) - at(9.0).translation).length() < 1e-5);
        // With no groups the file is as before: every object at the top.
        let (plain, _) = to_glb(&objects);
        assert_eq!(glb_json(&plain)["scenes"][0]["nodes"], json!([0, 1, 2]));
    }

    #[test]
    fn move_to_origin_puts_the_base_centre_at_zero() {
        let a = cube(1.0);
        let b = cube(1.0);
        let at = |x: f32, y: f32, z: f32| Transform {
            translation: Vec3::new(x, y, z),
            ..Transform::default()
        };
        let mut objects = vec![
            ExportObject {
                name: "a",
                mesh: &a,
                transform: at(128.0, 14.0, 128.0),
            },
            ExportObject {
                name: "b",
                mesh: &b,
                transform: at(131.0, 14.0, 128.0),
            },
        ];
        let shift = move_to_origin(&mut objects);
        assert!(
            shift.distance(Vec3::new(-129.5, -13.5, -128.0)) < 1e-4,
            "{shift}"
        );
        assert!(
            objects[0]
                .transform
                .translation
                .distance(Vec3::new(-1.5, 0.5, 0.0))
                < 1e-4
        );
        assert!(
            objects[1]
                .transform
                .translation
                .distance(Vec3::new(1.5, 0.5, 0.0))
                < 1e-4
        );
    }

    #[test]
    fn flat_cube_has_24_points_smooth_ball_shares_them() {
        let rm = render_mesh(&cube(1.0));
        assert_eq!(rm.positions.len(), 24);
        assert_eq!(rm.indices[0].len(), 36);
        let mut ball = uv_sphere(1.0, 8, 4);
        ball.seams.clear();
        crate::uv::reset(&mut ball, None);
        for f in &mut ball.faces {
            f.uvs.iter_mut().for_each(|u| *u = Vec2::ZERO);
        }
        let rm = render_mesh(&ball);
        assert_eq!(rm.positions.len(), ball.positions.len());
        // Smooth normals point outwards from the centre.
        for (p, n) in rm.positions.iter().zip(&rm.normals) {
            assert!(p.normalize().dot(*n) > 0.9);
        }
    }

    #[test]
    fn hard_edges_split_smooth_normals() {
        let mut c = cube(1.0);
        for f in &mut c.faces {
            f.smooth = true;
        }
        let soft = render_mesh(&c);
        c.sharp = c.all_edges();
        let hard = render_mesh(&c);
        // Without hard edges the corners blend; with them every side is flat.
        assert!(
            soft.normals
                .iter()
                .any(|n| n.x.abs() > 0.1 && n.y.abs() > 0.1)
        );
        assert!(hard.normals.iter().all(|n| n.abs().max_element() > 0.999));
    }

    #[test]
    fn glb_opens_in_a_gltf_reader_with_materials_and_place() {
        let mut crate_mesh = cube(1.0);
        crate_mesh.materials = vec![
            MaterialSlot {
                name: "Wood".into(),
                color: [0.6, 0.4, 0.2, 1.0],
                node_material: None,
            },
            MaterialSlot {
                name: "Metal".into(),
                color: [0.5, 0.5, 0.55, 1.0],
                node_material: Some("brushed".into()),
            },
        ];
        crate_mesh.faces[0].material = 1;
        let ball = uv_sphere(0.5, 12, 6);
        let objs = [
            ExportObject {
                name: "Crate",
                mesh: &crate_mesh,
                transform: Transform {
                    translation: Vec3::new(2.0, 0.0, 0.0),
                    ..Default::default()
                },
            },
            ExportObject {
                name: "Ball",
                mesh: &ball,
                transform: Transform::default(),
            },
        ];
        let (bytes, summary) = to_glb(&objs);
        assert_eq!(summary.models, 2);
        assert_eq!(summary.materials, 3);
        let glb = gltf::Gltf::from_slice(&bytes).expect("valid glb");
        let blob = glb.blob.clone().expect("binary chunk");
        let doc = glb.document;
        let names: Vec<_> = doc.nodes().map(|n| n.name().unwrap().to_string()).collect();
        assert_eq!(names, ["Crate", "Ball"]);
        let crate_node = doc.nodes().next().unwrap();
        assert_eq!(crate_node.transform().decomposed().0, [2.0, 0.0, 0.0]);
        let prims: Vec<_> = crate_node.mesh().unwrap().primitives().collect();
        assert_eq!(prims.len(), 2);
        let mut tris = 0;
        for p in &prims {
            let r = p.reader(|_| Some(&blob[..]));
            tris += r.read_indices().unwrap().into_u32().count() / 3;
            assert!(r.read_normals().is_some());
            assert!(r.read_tex_coords(0).is_some());
        }
        assert_eq!(tris, 12);
        let metal = doc.materials().find(|m| m.name() == Some("Metal")).unwrap();
        assert!(metal.extras().as_ref().unwrap().get().contains("brushed"));
    }

    #[test]
    fn painted_maps_ride_inside_the_glb() {
        let mut m = cube(1.0);
        m.materials = vec![MaterialSlot::default(), MaterialSlot::default()];
        m.faces[0].material = 1;
        // A tiny valid PNG (1x1).
        let png = image_png_1x1();
        let tex = GlbTextures {
            base_color: png.clone(),
            orm: png.clone(),
            normal: png.clone(),
            emissive: Some(png),
        };
        let objs = [
            ExportObject {
                name: "Rock",
                mesh: &m,
                transform: Transform::default(),
            },
            ExportObject {
                name: "Plain",
                mesh: &m,
                transform: Transform::default(),
            },
        ];
        let (bytes, summary) = to_glb_textured(&objs, &[Some(&tex), None]);
        let glb = gltf::Gltf::from_slice(&bytes).expect("valid glb");
        let doc = glb.document;
        assert_eq!(doc.images().count(), 4);
        // One painted material for the rock, its slots for the plain copy.
        assert_eq!(summary.materials, 2);
        let painted = doc
            .materials()
            .find(|m| m.name() == Some("Rock painted"))
            .unwrap();
        let pbr = painted.pbr_metallic_roughness();
        assert!(pbr.base_color_texture().is_some());
        assert!(pbr.metallic_roughness_texture().is_some());
        assert!(painted.normal_texture().is_some());
        assert!(painted.occlusion_texture().is_some());
        assert!(painted.emissive_texture().is_some());
        let rock = doc.nodes().next().unwrap().mesh().unwrap();
        assert!(
            rock.primitives()
                .all(|p| p.material().name() == Some("Rock painted"))
        );
        for img in doc.images() {
            match img.source() {
                gltf::image::Source::View { mime_type, .. } => assert_eq!(mime_type, "image/png"),
                _ => panic!("image should be inside the file"),
            }
        }
    }

    /// The bytes of a 1x1 white PNG.
    fn image_png_1x1() -> Vec<u8> {
        vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08,
            0xD7, 0x63, 0xF8, 0xFF, 0xFF, 0x3F, 0x00, 0x05, 0xFE, 0x02, 0xFE, 0xDC, 0xCC, 0x59,
            0xE7, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ]
    }

    #[test]
    fn obj_has_faces_and_materials() {
        let c = cube(1.0);
        let (obj, mtl) = to_obj(
            &[ExportObject {
                name: "Box one",
                mesh: &c,
                transform: Transform::default(),
            }],
            "box.mtl",
        );
        assert_eq!(obj.lines().filter(|l| l.starts_with("f ")).count(), 12);
        assert!(obj.contains("o Box_one"));
        assert!(mtl.contains("newmtl Material"));
    }
}
