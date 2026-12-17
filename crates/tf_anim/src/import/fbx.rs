//! FBX, binary version 7.x (what Blender, Maya, 3ds Max and most stores
//! export). Shapes only for now: skeletons and animations from FBX are left
//! out, and the model can be auto-rigged instead.
//!
//! The binary layout is a tree of named records, each with a list of values.
//! Big number lists may be zlib-compressed.

use super::ImportError;
use crate::mesh::{DEFAULT_COLOR, Mesh};
use glam::{EulerRot, Mat4, Quat, Vec3};
use std::collections::HashMap;

const MAGIC: &[u8] = b"Kaydara FBX Binary  \0";

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    Ints(Vec<i64>),
    Floats(Vec<f64>),
    Raw,
}

#[derive(Debug, Default)]
struct Node {
    name: String,
    values: Vec<Value>,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }

    fn int(&self, i: usize) -> Option<i64> {
        match self.values.get(i)? {
            Value::Int(v) => Some(*v),
            _ => None,
        }
    }

    fn text(&self, i: usize) -> Option<&str> {
        match self.values.get(i)? {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    fn floats(&self) -> Option<Vec<f64>> {
        match self.values.first()? {
            Value::Floats(v) => Some(v.clone()),
            Value::Ints(v) => Some(v.iter().map(|&x| x as f64).collect()),
            _ => None,
        }
    }

    fn ints(&self) -> Option<&[i64]> {
        match self.values.first()? {
            Value::Ints(v) => Some(v),
            _ => None,
        }
    }

    /// A named setting inside a `Properties70` block, as numbers.
    fn property(&self, name: &str) -> Option<Vec<f64>> {
        let p70 = self.child("Properties70")?;
        let p = p70.all("P").find(|p| p.text(0) == Some(name))?;
        Some(
            p.values
                .iter()
                .skip(4)
                .filter_map(|v| match v {
                    Value::Float(f) => Some(*f),
                    Value::Int(i) => Some(*i as f64),
                    _ => None,
                })
                .collect(),
        )
    }
}

/// Read a binary FBX file. Returns the merged shape and notes for the user.
pub fn parse(bytes: &[u8]) -> Result<(Mesh, Vec<String>), ImportError> {
    if !bytes.starts_with(MAGIC) {
        if bytes.starts_with(b"; FBX") || bytes.windows(9).take(4096).any(|w| w == b"FBXHeader") {
            return Err(ImportError::Broken(
                "this is a text FBX. Export it again as binary FBX, or as glTF (.glb)".into(),
            ));
        }
        return Err(ImportError::Broken("not an FBX file".into()));
    }
    let mut r = Reader { bytes, pos: 23 };
    let version = r.u32()?;
    let wide = version >= 7500;
    let mut root = Node::default();
    while let Some(node) = r.node(wide)? {
        root.children.push(node);
    }

    // Unit and axis settings.
    let settings = root.child("GlobalSettings");
    let setting = |n: &str| {
        settings
            .and_then(|s| s.property(n))
            .and_then(|v| v.first().copied())
    };
    let unit_m = setting("UnitScaleFactor").unwrap_or(1.0) as f32 / 100.0;
    let up_axis = setting("UpAxis").unwrap_or(1.0) as i32;
    let up_sign = setting("UpAxisSign").unwrap_or(1.0) as f32;

    let objects = root
        .child("Objects")
        .ok_or_else(|| ImportError::Broken("no objects".into()))?;
    let mut models: HashMap<i64, &Node> = HashMap::new();
    let mut geometries: HashMap<i64, &Node> = HashMap::new();
    let mut materials: HashMap<i64, [f32; 3]> = HashMap::new();
    let mut has_skin = false;
    let mut has_anim = false;
    for o in &objects.children {
        let Some(id) = o.int(0) else { continue };
        match o.name.as_str() {
            "Model" => {
                models.insert(id, o);
            }
            "Geometry" if o.text(2) == Some("Mesh") => {
                geometries.insert(id, o);
            }
            "Material" => {
                if let Some(c) = o.property("DiffuseColor").filter(|c| c.len() >= 3) {
                    materials.insert(id, [c[0] as f32, c[1] as f32, c[2] as f32]);
                }
            }
            "Deformer" => has_skin = true,
            "AnimationCurve" => has_anim = true,
            _ => {}
        }
    }

    // Links: child -> parent object.
    let mut parent_of: HashMap<i64, i64> = HashMap::new();
    let mut geometry_owner: HashMap<i64, i64> = HashMap::new();
    let mut model_materials: HashMap<i64, Vec<i64>> = HashMap::new();
    if let Some(conns) = root.child("Connections") {
        for c in conns.all("C") {
            let (Some(kind), Some(child), Some(parent)) = (c.text(0), c.int(1), c.int(2)) else {
                continue;
            };
            if kind != "OO" {
                continue;
            }
            if geometries.contains_key(&child) && models.contains_key(&parent) {
                geometry_owner.insert(child, parent);
            } else if models.contains_key(&child) {
                parent_of.insert(child, parent);
            } else if materials.contains_key(&child) && models.contains_key(&parent) {
                model_materials.entry(parent).or_default().push(child);
            }
        }
    }

    let world_of = |mut id: i64| {
        let mut m = Mat4::IDENTITY;
        let mut guard = 0;
        while let Some(model) = models.get(&id) {
            m = local_matrix(model) * m;
            match parent_of.get(&id) {
                Some(&p) if guard < 256 => {
                    id = p;
                    guard += 1;
                }
                _ => break,
            }
        }
        m
    };

    let axis_fix = match (up_axis, up_sign < 0.0) {
        (2, false) => Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        (2, true) => Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
        (1, true) => Mat4::from_rotation_x(std::f32::consts::PI),
        _ => Mat4::IDENTITY,
    };
    let fix = axis_fix * Mat4::from_scale(Vec3::splat(unit_m));

    let mut mesh = Mesh::default();
    let mut ids: Vec<&i64> = geometries.keys().collect();
    ids.sort();
    for id in ids {
        let geo = geometries[id];
        let owner = geometry_owner.get(id).copied();
        let color = owner
            .and_then(|m| model_materials.get(&m))
            .and_then(|ms| ms.first())
            .and_then(|m| materials.get(m))
            .copied()
            .unwrap_or(DEFAULT_COLOR);
        let mut part = geometry(geo, color)?;
        let world = owner.map_or(Mat4::IDENTITY, world_of);
        part.transform(fix * world);
        mesh.append(&part);
    }
    if mesh.triangle_count() == 0 {
        return Err(ImportError::Empty);
    }
    let mut notes = Vec::new();
    if has_skin {
        notes.push(
            "The FBX skeleton was left out: FBX skeletons are not read yet. Use auto-rig, or export the file as glTF (.glb) to keep its skeleton."
                .into(),
        );
    }
    if has_anim {
        notes.push(
            "The FBX animations were left out. Export the file as glTF (.glb) to bring animations in."
                .into(),
        );
    }
    Ok((mesh, notes))
}

/// One FBX Geometry: points, faces and (when present) normals.
fn geometry(geo: &Node, color: [f32; 3]) -> Result<Mesh, ImportError> {
    let points = geo
        .child("Vertices")
        .and_then(Node::floats)
        .ok_or_else(|| ImportError::Broken("a shape has no points".into()))?;
    let faces = geo
        .child("PolygonVertexIndex")
        .and_then(Node::ints)
        .ok_or_else(|| ImportError::Broken("a shape has no faces".into()))?;
    let point = |i: i64| {
        let i = i as usize * 3;
        points
            .get(i..i + 3)
            .map(|p| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32))
    };

    // Normals, if stored one per face corner or one per point.
    let normals = geo.child("LayerElementNormal").and_then(|layer| {
        let mapping = layer.child("MappingInformationType")?.text(0)?.to_string();
        let reference = layer
            .child("ReferenceInformationType")?
            .text(0)?
            .to_string();
        let values = layer.child("Normals")?.floats()?;
        let index = layer
            .child("NormalsIndex")
            .and_then(|n| n.ints().map(<[i64]>::to_vec));
        Some((mapping, reference, values, index))
    });
    let normal_at = |corner: usize, point_index: i64| -> Option<Vec3> {
        let (mapping, reference, values, index) = normals.as_ref()?;
        let slot = match mapping.as_str() {
            "ByPolygonVertex" => corner,
            "ByVertice" | "ByVertex" => point_index as usize,
            _ => return None,
        };
        let slot = if reference == "IndexToDirect" {
            *index.as_ref()?.get(slot)? as usize
        } else {
            slot
        };
        values
            .get(slot * 3..slot * 3 + 3)
            .map(|n| Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32))
    };

    let mut mesh = Mesh::default();
    let mut polygon: Vec<u32> = Vec::new();
    let mut have_normals = normals.is_some();
    for (corner, &raw) in faces.iter().enumerate() {
        let last = raw < 0;
        let pi = if last { !raw } else { raw };
        let p =
            point(pi).ok_or_else(|| ImportError::Broken("a face uses a missing point".into()))?;
        let n = normal_at(corner, pi);
        have_normals &= n.is_some();
        mesh.positions.push(p);
        mesh.normals.push(n.unwrap_or(Vec3::ZERO));
        mesh.colors.push(color);
        polygon.push((mesh.positions.len() - 1) as u32);
        if last {
            for k in 1..polygon.len().saturating_sub(1) {
                mesh.indices
                    .extend_from_slice(&[polygon[0], polygon[k], polygon[k + 1]]);
            }
            polygon.clear();
        }
    }
    if !have_normals {
        mesh.normals.clear();
    }
    mesh.tidy();
    Ok(mesh)
}

/// A model's own move, turn and size, plus its pre-turn.
fn local_matrix(model: &Node) -> Mat4 {
    let v3 = |name: &str, default: Vec3| {
        model
            .property(name)
            .filter(|v| v.len() >= 3)
            .map_or(default, |v| {
                Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
            })
    };
    let euler = |d: Vec3| {
        Quat::from_euler(
            EulerRot::ZYX,
            d.z.to_radians(),
            d.y.to_radians(),
            d.x.to_radians(),
        )
    };
    let t = v3("Lcl Translation", Vec3::ZERO);
    let r = euler(v3("Lcl Rotation", Vec3::ZERO));
    let s = v3("Lcl Scaling", Vec3::ONE);
    let pre = euler(v3("PreRotation", Vec3::ZERO));
    Mat4::from_translation(t) * Mat4::from_quat(pre * r) * Mat4::from_scale(s)
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], ImportError> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.bytes.len())
            .ok_or_else(|| ImportError::Broken("the file ends too early".into()))?;
        let s = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, ImportError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, ImportError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }

    fn u64(&mut self) -> Result<u64, ImportError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("8 bytes"),
        ))
    }

    fn node(&mut self, wide: bool) -> Result<Option<Node>, ImportError> {
        let (end, count, _list_len) = if wide {
            (self.u64()? as usize, self.u64()? as usize, self.u64()?)
        } else {
            (
                self.u32()? as usize,
                self.u32()? as usize,
                self.u32()? as u64,
            )
        };
        let name_len = self.u8()? as usize;
        if end == 0 {
            return Ok(None); // end-of-list marker
        }
        if end > self.bytes.len() || end < self.pos {
            return Err(ImportError::Broken(
                "a record points outside the file".into(),
            ));
        }
        let name = String::from_utf8_lossy(self.take(name_len)?).into_owned();
        let mut values = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            values.push(self.value()?);
        }
        let mut children = Vec::new();
        while self.pos < end {
            match self.node(wide)? {
                Some(child) => children.push(child),
                None => break,
            }
        }
        self.pos = end;
        Ok(Some(Node {
            name,
            values,
            children,
        }))
    }

    fn value(&mut self) -> Result<Value, ImportError> {
        let kind = self.u8()?;
        Ok(match kind {
            b'Y' => Value::Int(i16::from_le_bytes(self.take(2)?.try_into().expect("2")) as i64),
            b'C' => Value::Bool(self.u8()? != 0),
            b'I' => Value::Int(self.u32()? as i32 as i64),
            b'L' => Value::Int(self.u64()? as i64),
            b'F' => Value::Float(f32::from_le_bytes(self.take(4)?.try_into().expect("4")) as f64),
            b'D' => Value::Float(f64::from_le_bytes(self.take(8)?.try_into().expect("8"))),
            b'S' => {
                let n = self.u32()? as usize;
                let raw = self.take(n)?;
                // Names are stored as "name\0\x01Class"; keep the name part.
                let cut = raw
                    .windows(2)
                    .position(|w| w == b"\0\x01")
                    .unwrap_or(raw.len());
                Value::Text(String::from_utf8_lossy(&raw[..cut]).into_owned())
            }
            b'R' => {
                let n = self.u32()? as usize;
                self.take(n)?;
                Value::Raw
            }
            b'f' | b'd' | b'i' | b'l' | b'b' => {
                let count = self.u32()? as usize;
                let encoding = self.u32()?;
                let stored = self.u32()? as usize;
                let raw = self.take(stored)?;
                let data = if encoding == 1 {
                    miniz_oxide::inflate::decompress_to_vec_zlib(raw).map_err(|_| {
                        ImportError::Broken("a packed list could not be unpacked".into())
                    })?
                } else {
                    raw.to_vec()
                };
                let width = match kind {
                    b'f' | b'i' => 4,
                    b'd' | b'l' => 8,
                    _ => 1,
                };
                if data.len() < count * width {
                    return Err(ImportError::Broken("a list is shorter than it says".into()));
                }
                let chunks = data.chunks_exact(width).take(count);
                match kind {
                    b'f' => Value::Floats(
                        chunks
                            .map(|c| f32::from_le_bytes(c.try_into().expect("4")) as f64)
                            .collect(),
                    ),
                    b'd' => Value::Floats(
                        chunks
                            .map(|c| f64::from_le_bytes(c.try_into().expect("8")))
                            .collect(),
                    ),
                    b'i' => Value::Ints(
                        chunks
                            .map(|c| i32::from_le_bytes(c.try_into().expect("4")) as i64)
                            .collect(),
                    ),
                    b'l' => Value::Ints(
                        chunks
                            .map(|c| i64::from_le_bytes(c.try_into().expect("8")))
                            .collect(),
                    ),
                    _ => Value::Ints(chunks.map(|c| c[0] as i64).collect()),
                }
            }
            other => {
                return Err(ImportError::Broken(format!(
                    "unknown value type {:?}",
                    other as char
                )));
            }
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    struct T {
        name: &'static str,
        values: Vec<Vec<u8>>,
        children: Vec<T>,
    }

    fn t(name: &'static str, values: Vec<Vec<u8>>, children: Vec<T>) -> T {
        T {
            name,
            values,
            children,
        }
    }

    /// Write one record (FBX 7.4 layout) at the end of `out`.
    fn write(out: &mut Vec<u8>, n: &T) {
        let start = out.len();
        out.extend_from_slice(&[0; 12]);
        out.push(n.name.len() as u8);
        out.extend_from_slice(n.name.as_bytes());
        let list_start = out.len();
        for v in &n.values {
            out.extend_from_slice(v);
        }
        let list_len = (out.len() - list_start) as u32;
        for c in &n.children {
            write(out, c);
        }
        if !n.children.is_empty() {
            out.extend_from_slice(&[0; 13]);
        }
        let end = out.len() as u32;
        out[start..start + 4].copy_from_slice(&end.to_le_bytes());
        out[start + 4..start + 8].copy_from_slice(&(n.values.len() as u32).to_le_bytes());
        out[start + 8..start + 12].copy_from_slice(&list_len.to_le_bytes());
    }

    fn s(text: &str) -> Vec<u8> {
        let mut v = vec![b'S'];
        v.extend_from_slice(&(text.len() as u32).to_le_bytes());
        v.extend_from_slice(text.as_bytes());
        v
    }

    fn l(x: i64) -> Vec<u8> {
        let mut v = vec![b'L'];
        v.extend_from_slice(&x.to_le_bytes());
        v
    }

    fn d(x: f64) -> Vec<u8> {
        let mut v = vec![b'D'];
        v.extend_from_slice(&x.to_le_bytes());
        v
    }

    fn arr(kind: u8, data: Vec<u8>, count: usize, compress: bool) -> Vec<u8> {
        let (enc, payload) = if compress {
            (1u32, miniz_oxide::deflate::compress_to_vec_zlib(&data, 6))
        } else {
            (0u32, data)
        };
        let mut v = vec![kind];
        v.extend_from_slice(&(count as u32).to_le_bytes());
        v.extend_from_slice(&enc.to_le_bytes());
        v.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        v.extend_from_slice(&payload);
        v
    }

    /// A tiny binary FBX: one 100 cm square, Z up.
    pub fn square_fbx(compress: bool) -> Vec<u8> {
        let verts: Vec<u8> = [0., 0., 0., 100., 0., 0., 100., 100., 0., 0., 100., 0.]
            .iter()
            .flat_map(|x: &f64| x.to_le_bytes())
            .collect();
        let faces: Vec<u8> = [0i32, 1, 2, !3]
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        let prop = |name: &str, v: f64| {
            t(
                "P",
                vec![s(name), s("double"), s("Number"), s(""), d(v)],
                vec![],
            )
        };
        let doc = vec![
            t(
                "GlobalSettings",
                vec![],
                vec![t(
                    "Properties70",
                    vec![],
                    vec![prop("UnitScaleFactor", 1.0), prop("UpAxis", 2.0)],
                )],
            ),
            t(
                "Objects",
                vec![],
                vec![t(
                    "Geometry",
                    vec![l(7), s("sq\0\x01Geometry"), s("Mesh")],
                    vec![
                        t("Vertices", vec![arr(b'd', verts, 12, compress)], vec![]),
                        t(
                            "PolygonVertexIndex",
                            vec![arr(b'i', faces, 4, compress)],
                            vec![],
                        ),
                    ],
                )],
            ),
        ];
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&[0x1A, 0x00]);
        out.extend_from_slice(&7400u32.to_le_bytes());
        for n in &doc {
            write(&mut out, n);
        }
        out.extend_from_slice(&[0; 13]);
        out
    }

    #[test]
    fn reads_a_hand_made_square() {
        for compress in [false, true] {
            let (mesh, notes) = parse(&square_fbx(compress)).expect("parses");
            assert_eq!(mesh.triangle_count(), 2);
            let (lo, hi) = mesh.bounds();
            // 100 cm becomes 1 m, and the Z-up square now stands in X and Z... lying flat.
            let size = hi - lo;
            assert!((size.x - 1.0).abs() < 1e-4, "{size}");
            assert!(size.y.abs() < 1e-4, "Z up turned to Y up: {size}");
            assert!((size.z - 1.0).abs() < 1e-4, "{size}");
            assert!(notes.is_empty());
        }
    }

    #[test]
    fn explains_text_fbx() {
        let err = parse(b"; FBX 7.4.0 project file\nFBXHeaderExtension: {").unwrap_err();
        assert!(err.to_string().contains("text FBX"));
    }

    #[test]
    fn refuses_cut_off_files() {
        let mut bytes = square_fbx(true);
        bytes.truncate(bytes.len() / 2);
        assert!(parse(&bytes).is_err());
    }
}
