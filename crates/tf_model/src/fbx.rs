//! FBX export: binary FBX 7.4, the version Unity, Blender and Maya all read.
//!
//! Only what a static game prop needs: one model per object with its place,
//! turn and size, the faces as they are (four-sided and larger faces stay
//! whole; Unity cuts them into triangles), normals per face corner (so flat,
//! smooth and hard edges look the same as in the editor), one UV map and one
//! plain-colour material per material slot.
//!
//! Units are metres and Y is up, written into the file's settings so Unity
//! brings it in at the right size with no extra turn. Like Unity's glTF
//! importers, Unity's FBX importer turns (x, y, z) into (-x, y, z) itself.
//!
//! The layout (records, value codes, header and footer bytes) follows the
//! file format notes published with Blender's FBX exporter; the FBX SDK
//! itself is closed and is not used.

use std::collections::BTreeMap;

use glam::EulerRot;

use crate::export::{ExportObject, Hierarchy, corner_normals};
use crate::mesh::MaterialSlot;

const HEAD: &[u8] = b"Kaydara FBX Binary  \x00\x1a\x00";
const VERSION: u32 = 7400;
/// Fixed values Blender also writes; FBX readers check the footer against
/// them.
const FILE_ID: &[u8] = b"\x28\xb3\x2a\xeb\xb6\x24\xcc\xc2\xbf\xc8\xb0\x2a\xa9\x2b\xfc\xf1";
const TIME_ID: &str = "1970-01-01 10:00:00:000";
const FOOT_ID: &[u8] = b"\xfa\xbc\xab\x09\xd0\xc8\xd4\x66\xb1\x76\xfb\x83\x1c\xf7\x26\x7e";
const FOOT_MAGIC: &[u8] = b"\xf8\x5a\x8c\x6a\xde\xf5\xd9\x7e\xec\xe9\x0c\xe3\x75\x8f\x29\x0b";
const CREATOR: &str = "TerraForge";

/// One value in a record.
enum Val {
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    Str(String),
    Raw(Vec<u8>),
    F64s(Vec<f64>),
    I32s(Vec<i32>),
}

impl Val {
    fn write(&self, out: &mut Vec<u8>) {
        fn array<T: Copy>(out: &mut Vec<u8>, code: u8, items: &[T], bytes: impl Fn(T) -> Vec<u8>) {
            out.push(code);
            let data: Vec<u8> = items.iter().flat_map(|&x| bytes(x)).collect();
            out.extend((items.len() as u32).to_le_bytes());
            out.extend(0u32.to_le_bytes()); // not compressed
            out.extend((data.len() as u32).to_le_bytes());
            out.extend(data);
        }
        match self {
            Val::Bool(b) => {
                out.push(b'C');
                out.push(if *b { b'T' } else { b'F' });
            }
            Val::I32(v) => {
                out.push(b'I');
                out.extend(v.to_le_bytes());
            }
            Val::I64(v) => {
                out.push(b'L');
                out.extend(v.to_le_bytes());
            }
            Val::F64(v) => {
                out.push(b'D');
                out.extend(v.to_le_bytes());
            }
            Val::Str(s) => {
                out.push(b'S');
                out.extend((s.len() as u32).to_le_bytes());
                out.extend(s.as_bytes());
            }
            Val::Raw(r) => {
                out.push(b'R');
                out.extend((r.len() as u32).to_le_bytes());
                out.extend(r);
            }
            Val::F64s(v) => array(out, b'd', v, |x: f64| x.to_le_bytes().to_vec()),
            Val::I32s(v) => array(out, b'i', v, |x: i32| x.to_le_bytes().to_vec()),
        }
    }
}

impl From<&str> for Val {
    fn from(s: &str) -> Self {
        Val::Str(s.into())
    }
}
impl From<String> for Val {
    fn from(s: String) -> Self {
        Val::Str(s)
    }
}
impl From<i32> for Val {
    fn from(v: i32) -> Self {
        Val::I32(v)
    }
}
impl From<i64> for Val {
    fn from(v: i64) -> Self {
        Val::I64(v)
    }
}
impl From<f64> for Val {
    fn from(v: f64) -> Self {
        Val::F64(v)
    }
}

/// One named record with values and child records.
struct Rec {
    name: &'static str,
    vals: Vec<Val>,
    kids: Vec<Rec>,
}

impl Rec {
    fn new(name: &'static str, vals: Vec<Val>) -> Self {
        Self {
            name,
            vals,
            kids: Vec::new(),
        }
    }

    fn with(mut self, kids: Vec<Rec>) -> Self {
        self.kids = kids;
        self
    }

    fn one(name: &'static str, v: impl Into<Val>) -> Self {
        Self::new(name, vec![v.into()])
    }

    /// Append the record. Its end offset counts from the start of the
    /// file, so `out` must hold the whole file so far.
    fn write(&self, out: &mut Vec<u8>, last: bool) {
        let start = out.len();
        out.extend([0u8; 12]); // end offset, value count, value bytes: filled below
        out.push(self.name.len() as u8);
        out.extend(self.name.as_bytes());
        let vals_start = out.len();
        for v in &self.vals {
            v.write(out);
        }
        let vals_len = out.len() - vals_start;
        if !self.kids.is_empty() {
            for (i, k) in self.kids.iter().enumerate() {
                k.write(out, i + 1 == self.kids.len());
            }
            out.extend([0u8; 13]);
        } else if self.vals.is_empty() && !last {
            out.extend([0u8; 13]);
        }
        let end = out.len() as u32;
        out[start..start + 4].copy_from_slice(&end.to_le_bytes());
        out[start + 4..start + 8].copy_from_slice(&(self.vals.len() as u32).to_le_bytes());
        out[start + 8..start + 12].copy_from_slice(&(vals_len as u32).to_le_bytes());
    }
}

/// A `P` line in a `Properties70` block.
fn prop(name: &str, kind: &str, kind2: &str, flags: &str, vals: Vec<Val>) -> Rec {
    let mut all: Vec<Val> = vec![name.into(), kind.into(), kind2.into(), flags.into()];
    all.extend(vals);
    Rec::new("P", all)
}

fn prop_int(name: &str, v: i32) -> Rec {
    prop(name, "int", "Integer", "", vec![v.into()])
}

fn prop_double(name: &str, v: f64) -> Rec {
    prop(name, "double", "Number", "", vec![v.into()])
}

fn prop_vec(name: &str, kind: &str, v: [f64; 3]) -> Rec {
    prop(
        name,
        kind,
        "",
        "A",
        v.iter().map(|&x| Val::F64(x)).collect(),
    )
}

/// FBX names objects "Name", a zero byte, a 1 byte, then the class.
fn object_name(name: &str, class: &str) -> Val {
    Val::Str(format!("{name}\x00\x01{class}"))
}

/// Write the objects as a binary FBX file. Each object keeps its own place,
/// turn and size; the shape is written in the object's own space.
pub fn to_fbx(objects: &[ExportObject]) -> Vec<u8> {
    to_fbx_grouped(objects, &Hierarchy::default())
}

/// [`to_fbx`], with the objects under empty parent models (Unity shows them
/// as parents in the Hierarchy). A parent only moves; each object keeps its
/// world place, turn and size.
pub fn to_fbx_grouped(objects: &[ExportObject], hierarchy: &Hierarchy) -> Vec<u8> {
    let mut next_id: i64 = 1_000_000;
    let mut id = || {
        next_id += 1;
        next_id
    };

    let mut object_recs = Vec::new();
    let mut links = Vec::new();
    // Materials are shared between objects by name and colour.
    let mut materials: BTreeMap<String, (i64, MaterialSlot)> = BTreeMap::new();
    let (mut n_models, mut n_geoms) = (0, 0);

    // Parents first, so objects can link to them.
    let parent_ids: Vec<i64> = hierarchy.parents.iter().map(|_| id()).collect();
    let mut n_attributes = 0;
    for (p, parent) in hierarchy.parents.iter().enumerate() {
        let above = hierarchy.of_parent(p);
        let local = parent.position - hierarchy.position(above);
        let attr_id = id();
        n_models += 1;
        n_attributes += 1;
        object_recs.push(
            Rec::new(
                "NodeAttribute",
                vec![
                    attr_id.into(),
                    object_name(parent.name, "NodeAttribute"),
                    "Null".into(),
                ],
            )
            .with(vec![
                Rec::new("Properties70", vec![]),
                Rec::one("TypeFlags", "Null"),
            ]),
        );
        object_recs.push(
            Rec::new(
                "Model",
                vec![
                    parent_ids[p].into(),
                    object_name(parent.name, "Model"),
                    "Null".into(),
                ],
            )
            .with(vec![
                Rec::one("Version", 232),
                Rec::new("Properties70", vec![]).with(vec![
                    prop_vec(
                        "Lcl Translation",
                        "Lcl Translation",
                        [local.x as f64, local.y as f64, local.z as f64],
                    ),
                    prop_int("DefaultAttributeIndex", 0),
                    prop("InheritType", "enum", "", "", vec![1.into()]),
                ]),
                Rec::new("Shading", vec![Val::Bool(true)]),
                Rec::one("Culling", "CullingOff"),
            ]),
        );
        links.push((attr_id, parent_ids[p]));
        links.push((parent_ids[p], above.map_or(0, |q| parent_ids[q])));
    }

    for (i, o) in objects.iter().enumerate() {
        let parent = hierarchy.of_object(i);
        let parent_at = hierarchy.position(parent);
        let mesh = o.mesh;
        let model_id = id();
        let geom_id = id();
        n_models += 1;
        n_geoms += 1;

        let vertices: Vec<f64> = mesh
            .positions
            .iter()
            .flat_map(|p| [p.x as f64, p.y as f64, p.z as f64])
            .collect();
        let mut index = Vec::new();
        for f in &mesh.faces {
            for (i, &v) in f.verts.iter().enumerate() {
                let v = v as i32;
                // The last corner of each face is written as -(v + 1).
                index.push(if i + 1 == f.verts.len() { !v } else { v });
            }
        }
        let normals: Vec<f64> = corner_normals(mesh)
            .iter()
            .flatten()
            .flat_map(|n| [n.x as f64, n.y as f64, n.z as f64])
            .collect();
        let uvs: Vec<f64> = mesh
            .faces
            .iter()
            .flat_map(|f| f.uvs.iter())
            .flat_map(|uv| [uv.x as f64, uv.y as f64])
            .collect();
        let uv_index: Vec<i32> = (0..uvs.len() as i32 / 2).collect();
        let slots: Vec<MaterialSlot> = if mesh.materials.is_empty() {
            vec![MaterialSlot::default()]
        } else {
            mesh.materials.clone()
        };
        let face_material: Vec<i32> = mesh
            .faces
            .iter()
            .map(|f| (f.material as usize).min(slots.len() - 1) as i32)
            .collect();

        object_recs.push(
            Rec::new(
                "Geometry",
                vec![
                    geom_id.into(),
                    object_name(o.name, "Geometry"),
                    "Mesh".into(),
                ],
            )
            .with(vec![
                Rec::new("Properties70", vec![]),
                Rec::one("GeometryVersion", 124),
                Rec::new("Vertices", vec![Val::F64s(vertices)]),
                Rec::new("PolygonVertexIndex", vec![Val::I32s(index)]),
                Rec::new("LayerElementNormal", vec![0.into()]).with(vec![
                    Rec::one("Version", 101),
                    Rec::one("Name", ""),
                    Rec::one("MappingInformationType", "ByPolygonVertex"),
                    Rec::one("ReferenceInformationType", "Direct"),
                    Rec::new("Normals", vec![Val::F64s(normals)]),
                ]),
                Rec::new("LayerElementUV", vec![0.into()]).with(vec![
                    Rec::one("Version", 101),
                    Rec::one("Name", "UVMap"),
                    Rec::one("MappingInformationType", "ByPolygonVertex"),
                    Rec::one("ReferenceInformationType", "IndexToDirect"),
                    Rec::new("UV", vec![Val::F64s(uvs)]),
                    Rec::new("UVIndex", vec![Val::I32s(uv_index)]),
                ]),
                Rec::new("LayerElementMaterial", vec![0.into()]).with(vec![
                    Rec::one("Version", 101),
                    Rec::one("Name", ""),
                    Rec::one("MappingInformationType", "ByPolygon"),
                    Rec::one("ReferenceInformationType", "IndexToDirect"),
                    Rec::new("Materials", vec![Val::I32s(face_material)]),
                ]),
                Rec::new("Layer", vec![0.into()]).with(vec![
                    Rec::one("Version", 100),
                    layer_element("LayerElementNormal"),
                    layer_element("LayerElementUV"),
                    layer_element("LayerElementMaterial"),
                ]),
            ]),
        );

        let t = o.transform;
        let (z, y, x) = t.rotation.to_euler(EulerRot::ZYX);
        object_recs.push(
            Rec::new(
                "Model",
                vec![model_id.into(), object_name(o.name, "Model"), "Mesh".into()],
            )
            .with(vec![
                Rec::one("Version", 232),
                Rec::new("Properties70", vec![]).with(vec![
                    prop_vec(
                        "Lcl Translation",
                        "Lcl Translation",
                        [
                            (t.translation.x - parent_at.x) as f64,
                            (t.translation.y - parent_at.y) as f64,
                            (t.translation.z - parent_at.z) as f64,
                        ],
                    ),
                    prop_vec(
                        "Lcl Rotation",
                        "Lcl Rotation",
                        [
                            x.to_degrees() as f64,
                            y.to_degrees() as f64,
                            z.to_degrees() as f64,
                        ],
                    ),
                    prop_vec(
                        "Lcl Scaling",
                        "Lcl Scaling",
                        [t.scale.x as f64, t.scale.y as f64, t.scale.z as f64],
                    ),
                    prop_int("DefaultAttributeIndex", 0),
                    prop("InheritType", "enum", "", "", vec![1.into()]),
                ]),
                Rec::new("Shading", vec![Val::Bool(true)]),
                Rec::one("Culling", "CullingOff"),
            ]),
        );
        links.push((model_id, parent.map_or(0, |p| parent_ids[p])));
        links.push((geom_id, model_id));
        // Material order on the model is the slot order the faces use.
        for slot in slots {
            let key = format!("{}|{:?}", slot.name, slot.color);
            let mat_id = match materials.get(&key) {
                Some((mid, _)) => *mid,
                None => {
                    let mid = id();
                    materials.insert(key, (mid, slot));
                    mid
                }
            };
            links.push((mat_id, model_id));
        }
    }

    for (mat_id, slot) in materials.values() {
        let [r, g, b, a] = slot.color.map(|c| c as f64);
        object_recs.push(
            Rec::new(
                "Material",
                vec![
                    (*mat_id).into(),
                    object_name(&slot.name, "Material"),
                    "".into(),
                ],
            )
            .with(vec![
                Rec::one("Version", 102),
                Rec::one("ShadingModel", "Phong"),
                Rec::one("MultiLayer", 0),
                Rec::new("Properties70", vec![]).with(vec![
                    prop_vec("DiffuseColor", "Color", [r, g, b]),
                    prop_double("DiffuseFactor", 1.0),
                    prop_vec("Diffuse", "Vector3D", [r, g, b]),
                    prop_double("Opacity", a),
                    prop_double("TransparencyFactor", 1.0 - a),
                ]),
            ]),
        );
    }

    let doc_id = id();
    let root = vec![
        Rec::new("FBXHeaderExtension", vec![]).with(vec![
            Rec::one("FBXHeaderVersion", 1003),
            Rec::one("FBXVersion", VERSION as i32),
            Rec::one("EncryptionType", 0),
            Rec::new("CreationTimeStamp", vec![]).with(vec![
                Rec::one("Version", 1000),
                Rec::one("Year", 1970),
                Rec::one("Month", 1),
                Rec::one("Day", 1),
                Rec::one("Hour", 10),
                Rec::one("Minute", 0),
                Rec::one("Second", 0),
                Rec::one("Millisecond", 0),
            ]),
            Rec::one("Creator", CREATOR),
        ]),
        Rec::new("FileId", vec![Val::Raw(FILE_ID.to_vec())]),
        Rec::one("CreationTime", TIME_ID),
        Rec::one("Creator", CREATOR),
        Rec::new("GlobalSettings", vec![]).with(vec![
            Rec::one("Version", 1000),
            Rec::new("Properties70", vec![]).with(vec![
                prop_int("UpAxis", 1),
                prop_int("UpAxisSign", 1),
                prop_int("FrontAxis", 2),
                prop_int("FrontAxisSign", 1),
                prop_int("CoordAxis", 0),
                prop_int("CoordAxisSign", 1),
                prop_int("OriginalUpAxis", 1),
                prop_int("OriginalUpAxisSign", 1),
                // One file unit is 100 cm: the numbers are metres.
                prop_double("UnitScaleFactor", 100.0),
                prop_double("OriginalUnitScaleFactor", 100.0),
            ]),
        ]),
        Rec::new("Documents", vec![]).with(vec![
            Rec::one("Count", 1),
            Rec::new("Document", vec![doc_id.into(), "".into(), "Scene".into()]).with(vec![
                Rec::new("Properties70", vec![]),
                Rec::one("RootNode", 0i64),
            ]),
        ]),
        Rec::new("References", vec![]),
        Rec::new("Definitions", vec![]).with(vec![
            Rec::one("Version", 100),
            Rec::one(
                "Count",
                1 + n_models + n_geoms + n_attributes + materials.len() as i32,
            ),
            definition("GlobalSettings", 1),
            definition("Model", n_models),
            definition("NodeAttribute", n_attributes),
            definition("Geometry", n_geoms),
            definition("Material", materials.len() as i32),
        ]),
        Rec::new("Objects", vec![]).with(object_recs),
        Rec::new("Connections", vec![]).with(
            links
                .into_iter()
                .map(|(child, parent)| {
                    Rec::new("C", vec!["OO".into(), child.into(), parent.into()])
                })
                .collect(),
        ),
    ];

    let mut out = HEAD.to_vec();
    out.extend(VERSION.to_le_bytes());
    for (i, r) in root.iter().enumerate() {
        r.write(&mut out, i + 1 == root.len());
    }
    out.extend([0u8; 13]);
    // Footer.
    out.extend(FOOT_ID);
    out.extend([0u8; 4]);
    let pad = match out.len() % 16 {
        0 => 16,
        r => 16 - r,
    };
    out.extend(std::iter::repeat_n(0u8, pad));
    out.extend(VERSION.to_le_bytes());
    out.extend([0u8; 120]);
    out.extend(FOOT_MAGIC);
    out
}

fn layer_element(kind: &str) -> Rec {
    Rec::new("LayerElement", vec![]).with(vec![
        Rec::one("Type", kind.to_string()),
        Rec::one("TypedIndex", 0),
    ])
}

fn definition(kind: &str, count: i32) -> Rec {
    Rec::new("ObjectType", vec![kind.into()]).with(vec![Rec::one("Count", count)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Transform;
    use crate::primitives::{cone, cube};
    use glam::{Quat, Vec3};

    fn read_back(objects: &[ExportObject]) -> tf_anim::mesh::Mesh {
        let bytes = to_fbx(objects);
        assert!(bytes.starts_with(b"Kaydara FBX Binary  \0"));
        let (mesh, notes) = tf_anim::import::parse_fbx(&bytes).expect("reads back");
        assert!(notes.is_empty());
        mesh
    }

    #[test]
    fn a_cube_reads_back_with_its_place_and_size() {
        let m = cube(2.0);
        let t = Transform {
            translation: Vec3::new(3.0, 1.0, -2.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::splat(0.5),
        };
        let back = read_back(&[ExportObject {
            name: "Crate",
            mesh: &m,
            transform: t,
        }]);
        assert_eq!(back.triangle_count(), 12);
        let (lo, hi) = back.bounds();
        assert!(lo.distance(Vec3::new(2.5, 0.5, -2.5)) < 1e-4, "{lo}");
        assert!(hi.distance(Vec3::new(3.5, 1.5, -1.5)) < 1e-4, "{hi}");
    }

    #[test]
    fn objects_under_parents_read_back_in_the_same_place() {
        use crate::export::{ExportParent, Hierarchy};
        let m = cube(2.0);
        let t = Transform {
            translation: Vec3::new(3.0, 1.0, -2.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::splat(0.5),
        };
        let objects = [ExportObject {
            name: "Crate",
            mesh: &m,
            transform: t,
        }];
        let hierarchy = Hierarchy {
            parents: vec![
                ExportParent {
                    name: "Boxes",
                    position: Vec3::new(1.0, 0.0, 0.0),
                    parent: None,
                },
                ExportParent {
                    name: "Inner",
                    position: Vec3::new(2.0, 1.0, -1.0),
                    parent: Some(0),
                },
            ],
            object_parent: vec![Some(1)],
        };
        let bytes = to_fbx_grouped(&objects, &hierarchy);
        let (back, notes) = tf_anim::import::parse_fbx(&bytes).expect("reads back");
        assert!(notes.is_empty(), "{notes:?}");
        let (lo, hi) = back.bounds();
        assert!(lo.distance(Vec3::new(2.5, 0.5, -2.5)) < 1e-4, "{lo}");
        assert!(hi.distance(Vec3::new(3.5, 1.5, -1.5)) < 1e-4, "{hi}");
    }

    #[test]
    fn a_turn_survives_the_round_trip() {
        let m = cube(1.0);
        let turn = Quat::from_euler(EulerRot::YXZ, 0.7, 0.3, -0.2);
        let t = Transform {
            translation: Vec3::ZERO,
            rotation: turn,
            scale: Vec3::ONE,
        };
        let back = read_back(&[ExportObject {
            name: "Box",
            mesh: &m,
            transform: t,
        }]);
        let mut expected = m.clone();
        expected.transform(t.matrix());
        let (lo, hi) = expected.bounds().unwrap();
        let (blo, bhi) = back.bounds();
        assert!(
            lo.distance(blo) < 1e-3 && hi.distance(bhi) < 1e-3,
            "{lo} {blo} {hi} {bhi}"
        );
    }

    #[test]
    fn several_objects_and_four_sided_faces() {
        let a = cube(1.0);
        let b = cone(0.5, 0.5, 1.0, 8);
        let back = read_back(&[
            ExportObject {
                name: "A",
                mesh: &a,
                transform: Transform::default(),
            },
            ExportObject {
                name: "B",
                mesh: &b,
                transform: Transform::default(),
            },
        ]);
        assert_eq!(
            back.triangle_count(),
            a.triangle_count() + b.triangle_count()
        );
    }
}
