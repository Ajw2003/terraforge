//! Characters written as .glb read back the same way.

use tf_anim::export::{CURRENT_POSE_CLIP, GlbExtras, to_glb, to_glb_with, with_points_cut};
use tf_anim::import::from_gltf_bytes;
use tf_anim::library;
use tf_anim::rig::{FitOptions, fit_markers};
use tf_anim::samples::Sample;
use tf_anim::weights::WeightOptions;
use tf_anim::{BodyType, Character, Pose};

fn rigged_person() -> Character {
    let mut ch = Sample::Person.build();
    let markers = fit_markers(&ch.mesh, BodyType::TwoLegs, FitOptions::default());
    ch.rig(&markers, WeightOptions::default());
    ch
}

#[test]
fn rigged_person_round_trips() {
    let ch = rigged_person();
    let bytes = to_glb(&ch, None);
    assert_eq!(&bytes[..4], b"glTF");
    let back = from_gltf_bytes(&bytes, "Person")
        .expect("reads back")
        .character;

    assert_eq!(back.mesh.vertex_count(), ch.mesh.vertex_count());
    assert_eq!(back.mesh.indices, ch.mesh.indices);
    assert!(back.is_rigged());
    let (a, b) = (
        ch.skeleton.as_ref().unwrap(),
        back.skeleton.as_ref().unwrap(),
    );
    assert_eq!(b.len(), a.len());
    // Unity Humanoid names survive, so Unity can map the avatar by itself.
    for name in [
        "Hips",
        "Spine",
        "Head",
        "LeftUpperArm",
        "RightLowerLeg",
        "LeftFoot",
    ] {
        assert!(b.find(name).is_some(), "{name} missing");
    }
    assert_eq!(back.clips.len(), ch.clips.len());
    for (a, b) in ch.clips.iter().zip(&back.clips) {
        assert_eq!((&a.name, a.looping), (&b.name, b.looping));
    }

    // Every clip looks the same after the trip, at a few times.
    for clip in &ch.clips {
        let other = back
            .clips
            .iter()
            .find(|c| c.name == clip.name)
            .expect("clip kept");
        for t in [0.0, clip.length * 0.37, clip.length * 0.8] {
            let p1 = clip.sample(a, &Pose::rest(a), t).joint_positions(a);
            let p2 = other.sample(b, &Pose::rest(b), t);
            for (i, bone) in a.bones.iter().enumerate() {
                let j = b.find(&bone.name).unwrap();
                let q = p2.joint_positions(b)[j];
                assert!(
                    p1[i].distance(q) < 1e-3,
                    "{} {} at {t}",
                    clip.name,
                    bone.name
                );
            }
        }
    }
}

#[test]
fn current_pose_goes_out_as_a_clip() {
    let ch = rigged_person();
    let skel = ch.skeleton.as_ref().unwrap();
    let recipe = &library::poses(BodyType::TwoLegs)[2];
    let pose = library::apply_pose(skel, &Pose::rest(skel), BodyType::TwoLegs, recipe);
    let back = from_gltf_bytes(&to_glb(&ch, Some(&pose)), "Person")
        .unwrap()
        .character;
    let clip = back
        .clips
        .iter()
        .find(|c| c.name == CURRENT_POSE_CLIP)
        .expect("pose clip");
    let s = back.skeleton.as_ref().unwrap();
    let shown = clip.sample(s, &Pose::rest(s), 0.0).joint_positions(s);
    let want = pose.joint_positions(skel);
    for (i, bone) in skel.bones.iter().enumerate() {
        assert!(want[i].distance(shown[s.find(&bone.name).unwrap()]) < 1e-3);
    }
}

#[test]
fn unrigged_model_exports_shape_only() {
    let ch = Sample::Lantern.build();
    let back = from_gltf_bytes(&to_glb(&ch, None), "Lantern")
        .unwrap()
        .character;
    assert_eq!(back.mesh.vertex_count(), ch.mesh.vertex_count());
    assert!(back.skeleton.is_none());
    assert!(back.clips.is_empty());
}

/// The JSON part of a .glb file.
fn glb_json(bytes: &[u8]) -> serde_json::Value {
    let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + len]).unwrap()
}

#[test]
fn cut_character_carries_texture_positions_and_its_material() {
    let ch = rigged_person();
    // Give every triangle points of its own, as the material's box
    // projection does.
    let source: Vec<u32> = ch.mesh.indices.clone();
    let indices: Vec<u32> = (0..source.len() as u32).collect();
    let cut = with_points_cut(&ch, &source, &indices);
    assert_eq!(cut.mesh.vertex_count(), source.len());
    assert_eq!(cut.skin.as_ref().unwrap().weights.len(), source.len());
    let uvs: Vec<[f32; 2]> = (0..source.len()).map(|i| [i as f32 * 0.01, 0.5]).collect();
    let extras = GlbExtras {
        uvs: Some(&uvs),
        material: Some((
            "Skin".into(),
            serde_json::json!({ "terraforge_material": "Skin" }),
        )),
    };
    let bytes = to_glb_with(&cut, None, &extras);
    let json = glb_json(&bytes);
    let prim = &json["meshes"][0]["primitives"][0];
    assert!(prim["attributes"]["TEXCOORD_0"].is_number());
    assert_eq!(json["materials"][0]["name"], "Skin");
    assert_eq!(
        json["materials"][0]["extras"]["terraforge_material"],
        "Skin"
    );

    let back = from_gltf_bytes(&bytes, "Person")
        .expect("reads back")
        .character;
    assert_eq!(back.mesh.vertex_count(), source.len());
    assert!(back.is_rigged());
}
