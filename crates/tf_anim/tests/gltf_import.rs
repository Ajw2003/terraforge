//! Builds a tiny skinned, animated glTF in memory and reads it back.

use base64::Engine;
use glam::{Mat4, Quat, Vec3};
use tf_anim::Pose;

fn bytes_of<T: Copy>(v: &[T]) -> Vec<u8> {
    let n = std::mem::size_of_val(v);
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, n) }.to_vec()
}

/// Two bones standing up: "mixamorig:Hips" at y=1 and "mixamorig:Spine" 0.5 above,
/// a thin triangle up the spine, and an animation that bends the spine 90 degrees.
fn tiny_gltf() -> String {
    let positions: [[f32; 3]; 3] = [[-0.1, 1.0, 0.0], [0.1, 1.0, 0.0], [0.0, 2.0, 0.0]];
    let joints: [[u16; 4]; 3] = [[0, 0, 0, 0], [0, 0, 0, 0], [1, 0, 0, 0]];
    let weights: [[f32; 4]; 3] = [[1.0, 0.0, 0.0, 0.0]; 3];
    let ibm = [
        Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0)).to_cols_array(),
        Mat4::from_translation(Vec3::new(0.0, -1.5, 0.0)).to_cols_array(),
    ];
    let times: [f32; 2] = [0.0, 1.0];
    let q = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let rots: [[f32; 4]; 2] = [[0.0, 0.0, 0.0, 1.0], q.to_array()];
    let parts = [
        bytes_of(&positions),
        bytes_of(&joints),
        bytes_of(&weights),
        bytes_of(&ibm),
        bytes_of(&times),
        bytes_of(&rots),
    ];
    let mut buffer = Vec::new();
    let mut views = Vec::new();
    for p in &parts {
        views.push(
            serde_json::json!({"buffer": 0, "byteOffset": buffer.len(), "byteLength": p.len()}),
        );
        buffer.extend_from_slice(p);
    }
    let uri = format!(
        "data:application/octet-stream;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&buffer)
    );
    serde_json::json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0, 2]}],
        "nodes": [
            {"name": "mixamorig:Hips", "translation": [0.0, 1.0, 0.0], "children": [1]},
            {"name": "mixamorig:Spine", "translation": [0.0, 0.5, 0.0]},
            {"name": "Body", "mesh": 0, "skin": 0}
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2}, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [1.0, 0.0, 0.0, 1.0]}}],
        "skins": [{"joints": [0, 1], "inverseBindMatrices": 3}],
        "animations": [{
            "name": "Bend",
            "samplers": [{"input": 4, "output": 5, "interpolation": "LINEAR"}],
            "channels": [{"sampler": 0, "target": {"node": 1, "path": "rotation"}}]
        }],
        "buffers": [{"byteLength": buffer.len(), "uri": uri}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [-0.1, 1.0, 0.0], "max": [0.1, 2.0, 0.0]},
            {"bufferView": 1, "componentType": 5123, "count": 3, "type": "VEC4"},
            {"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC4"},
            {"bufferView": 3, "componentType": 5126, "count": 2, "type": "MAT4"},
            {"bufferView": 4, "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0.0], "max": [1.0]},
            {"bufferView": 5, "componentType": 5126, "count": 2, "type": "VEC4"}
        ]
    })
    .to_string()
}

#[test]
fn reads_skeleton_skin_and_animation() {
    let dir = std::env::temp_dir().join(format!("tf_anim_gltf_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tiny.gltf");
    std::fs::write(&path, tiny_gltf()).unwrap();
    let imported = tf_anim::import::load(&path).expect("loads");
    let c = imported.character;
    assert!(c.is_rigged());
    assert!(c.skeleton_from_file);
    let sk = c.skeleton.as_ref().unwrap();
    assert_eq!(sk.len(), 2);
    assert_eq!(sk.bones[1].parent, Some(0));
    assert_eq!(sk.bones[0].unity.as_deref(), Some("Hips"));
    assert_eq!(sk.bones[1].label, "Spine");
    assert_eq!(c.mesh.colors[0], [1.0, 0.0, 0.0]);

    // Rest pose matches the file.
    let (rest, _) = c.deformed(c.rest_pose().as_ref());
    assert!(rest[2].distance(Vec3::new(0.0, 2.0, 0.0)) < 1e-4);

    // The animation bends the spine: halfway, the top point has swung 45 degrees to -X.
    let clip = c.clips.iter().find(|k| k.name == "Bend").expect("clip");
    assert!((clip.length - 1.0).abs() < 1e-6);
    let pose = clip.sample(sk, &Pose::rest(sk), 0.5);
    let (bent, _) = c.deformed(Some(&pose));
    let s = std::f32::consts::FRAC_1_SQRT_2 * 0.5;
    assert!(
        bent[2].distance(Vec3::new(-s, 1.5 + s, 0.0)) < 1e-3,
        "{}",
        bent[2]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unknown_types_get_a_plain_message() {
    let err = tf_anim::import::load(std::path::Path::new("model.blend"))
        .err()
        .unwrap();
    assert!(err.to_string().contains(".glb"));
}

/// A triangle whose colour picture is red on the left half and blue on the
/// right: each point takes the colour under it.
#[test]
fn points_take_their_colour_from_the_colour_picture() {
    let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let uvs: [[f32; 2]; 3] = [[0.1, 0.5], [0.9, 0.5], [0.1, 0.1]];
    let mut picture = image::RgbaImage::new(8, 8);
    for (x, _, p) in picture.enumerate_pixels_mut() {
        *p = if x < 4 {
            image::Rgba([255, 0, 0, 255])
        } else {
            image::Rgba([0, 0, 255, 255])
        };
    }
    let mut png = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let p = bytes_of(&positions);
    let u = bytes_of(&uvs);
    let mut buffer = p.clone();
    buffer.extend_from_slice(&u);
    let doc = serde_json::json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
        "textures": [{"source": 0}],
        "images": [{"uri": format!("data:image/png;base64,{}", b64(&png))}],
        "buffers": [{"byteLength": buffer.len(), "uri": format!("data:application/octet-stream;base64,{}", b64(&buffer))}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": p.len()},
            {"buffer": 0, "byteOffset": p.len(), "byteLength": u.len()}
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]},
            {"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2"}
        ]
    });
    let imported = tf_anim::import::from_gltf_bytes(doc.to_string().as_bytes(), "Painted").unwrap();
    let colours = &imported.character.mesh.colors;
    let at = |x: f32| {
        let i = imported
            .character
            .mesh
            .positions
            .iter()
            .position(|p| (p.x - x).abs() < 1e-4 && p.y.abs() < 1e-4)
            .unwrap();
        colours[i]
    };
    assert!(at(0.0)[0] > 0.9 && at(0.0)[2] < 0.1, "red: {:?}", at(0.0));
    assert!(at(1.0)[2] > 0.9 && at(1.0)[0] < 0.1, "blue: {:?}", at(1.0));
    assert!(imported.notes.iter().any(|n| n.contains("colour picture")));
}
