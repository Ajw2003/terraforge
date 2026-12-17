//! Write a [`MeshData`] as a binary glTF (`.glb`) file, so other tools
//! (Unity, Blender, a viewer) can load exactly the mesh the editor draws.

use crate::MeshData;

/// Pack the mesh into `.glb` bytes: positions, normals, vertex colours
/// (`COLOR_0`, linear, like the editor) and 32-bit triangle indices, with one
/// plain white material so the vertex colours show as they are.
pub fn write_glb(mesh: &MeshData, name: &str) -> Vec<u8> {
    let n = mesh.vertices.len();
    let mut bin = Vec::with_capacity(n * 36 + mesh.indices.len() * 4);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in &mesh.vertices {
        for (i, c) in v.position.iter().enumerate() {
            lo[i] = lo[i].min(*c);
            hi[i] = hi[i].max(*c);
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    if n == 0 {
        (lo, hi) = ([0.0; 3], [0.0; 3]);
    }
    for v in &mesh.vertices {
        for c in v.normal {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    for v in &mesh.vertices {
        for c in v.color {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    for i in &mesh.indices {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let vec3_len = n * 12;
    let index_len = mesh.indices.len() * 4;
    let name = json_string(name);
    let json = format!(
        r#"{{"asset":{{"version":"2.0","generator":"TerraForge"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0,"name":{name}}}],"meshes":[{{"name":{name},"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"COLOR_0":2}},"indices":3,"material":0}}]}}],"materials":[{{"name":"Vertex colour","pbrMetallicRoughness":{{"baseColorFactor":[1,1,1,1],"metallicFactor":0,"roughnessFactor":1}}}}],"buffers":[{{"byteLength":{total}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{vec3_len},"target":34962}},{{"buffer":0,"byteOffset":{o1},"byteLength":{vec3_len},"target":34962}},{{"buffer":0,"byteOffset":{o2},"byteLength":{vec3_len},"target":34962}},{{"buffer":0,"byteOffset":{o3},"byteLength":{index_len},"target":34963}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":{n},"type":"VEC3","min":[{l0},{l1},{l2}],"max":[{h0},{h1},{h2}]}},{{"bufferView":1,"componentType":5126,"count":{n},"type":"VEC3"}},{{"bufferView":2,"componentType":5126,"count":{n},"type":"VEC3"}},{{"bufferView":3,"componentType":5125,"count":{ic},"type":"SCALAR"}}]}}"#,
        total = bin.len(),
        o1 = vec3_len,
        o2 = vec3_len * 2,
        o3 = vec3_len * 3,
        ic = mesh.indices.len(),
        l0 = lo[0],
        l1 = lo[1],
        l2 = lo[2],
        h0 = hi[0],
        h1 = hi[1],
        h2 = hi[2],
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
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
    out.extend_from_slice(&bin);
    out
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{builtin, import_gltf};

    #[test]
    fn round_trips_through_the_importer() {
        for b in builtin::all() {
            let bytes = write_glb(&b.mesh, b.name);
            assert_eq!(&bytes[0..4], b"glTF");
            let path = std::env::temp_dir().join(format!("tf_glb_{}.glb", b.key));
            std::fs::write(&path, &bytes).unwrap();
            let back = import_gltf(&path).unwrap();
            let _ = std::fs::remove_file(&path);
            // The importer centres models on their base, so compare with that.
            let mut want = b.mesh.clone();
            want.sit_on_ground();
            assert_eq!(back.triangle_count(), b.mesh.triangle_count(), "{}", b.key);
            assert_eq!(back.vertices.len(), b.mesh.vertices.len());
            for (a, c) in back.vertices.iter().zip(&want.vertices) {
                for i in 0..3 {
                    assert!((a.position[i] - c.position[i]).abs() < 1e-5);
                    assert!((a.color[i] - c.color[i]).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn names_are_escaped() {
        assert_eq!(json_string("a\"b\\c"), r#""a\"b\\c""#);
    }
}
