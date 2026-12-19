//! A whole scene gathered from a real editor and written as a .glb.

use super::*;
use crate::layout::LayoutState;
use crate::left_off::LeftOff;
use crate::settings::Settings;
use std::sync::atomic::{AtomicU32, Ordering};
use tf_core::glam::Vec2;
use tf_timeline::{CameraPose, Channel as Keys, Ease};

fn editor(name: &str) -> EditorApp {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tf_scene_export_{}_{}_{}",
        name,
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    EditorApp::start(
        dir,
        Settings::default(),
        LeftOff::default(),
        LayoutState::default(),
        None,
    )
}

/// The JSON chunk of a .glb.
fn json_of(bytes: &[u8]) -> serde_json::Value {
    assert_eq!(&bytes[0..4], b"glTF");
    let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + len]).unwrap()
}

fn names(json: &serde_json::Value) -> Vec<String> {
    json["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["name"].as_str().unwrap_or("").to_string())
        .collect()
}

fn full_scene() -> (EditorApp, u64) {
    let mut a = editor("full");
    let pine = a.scatter.library.by_key("builtin:pine_tree").unwrap().id.0;
    let ids = a.scatter.placements.extend([tf_scatter::Instance {
        id: 0,
        object: pine,
        x: 5.0,
        z: 12.0,
        sink: 0.1,
        yaw: 0.5,
        follow_slope: 0.0,
        scale: 1.2,
    }]);
    a.foliage =
        tf_foliage::FoliageMap::from_layers(4, 4, vec![vec![7; 16], vec![200; 16]]).unwrap();
    a.terrain_changed_shape();
    a.water.doc.add(
        tf_water::WaterShape::Lake(tf_water::Lake {
            level: 3.0,
            seed: Vec2::new(4.0, 4.0),
        }),
        tf_water::WaterLook::default(),
    );
    a.restore_characters(crate::characters::CharacterDoc {
        character: Some(std::sync::Arc::new(tf_anim::samples::Sample::Snake.build())),
        ..Default::default()
    });
    (a, ids[0])
}

#[test]
fn a_still_scene_keeps_its_parts() {
    let (mut a, tree) = full_scene();
    let g = a.export_scene_model(SceneExportOptions::default());
    g.scene.validate().unwrap();
    assert_eq!(g.counts.objects, 1);
    assert_eq!(g.counts.characters, 1);
    // No camera tracks: the view you look from is kept.
    assert_eq!(g.counts.cameras, 1);
    assert_eq!(g.counts.animated, 0);
    let json = json_of(&tf_export::gltf::to_glb(&g.scene).unwrap());
    let names = names(&json);
    for want in ["Terrain", "Objects", "Editor view"] {
        assert!(
            names.iter().any(|n| n == want),
            "{want} missing in {names:?}"
        );
    }
    assert!(names.iter().any(|n| n.ends_with(&format!(" {tree}"))));
    assert_eq!(json["scenes"][0]["extras"]["terraforge"]["format"], FORMAT);
    // Turning parts off leaves them out.
    let bare = a.export_scene_model(SceneExportOptions {
        objects: false,
        character: false,
        plants: false,
        water: false,
        ..SceneExportOptions::default()
    });
    assert_eq!(bare.counts.objects, 0);
    assert_eq!(bare.counts.characters, 0);
    assert!(bare.scene.find("Objects").is_none());
}

#[test]
fn the_timeline_moves_cameras_and_objects() {
    let (mut a, tree) = full_scene();
    a.tl.seq.length = 2.0;
    let mut keys = Keys::default();
    for (t, x) in [(0.0, 0.0), (2.0, 10.0)] {
        keys.set(
            t,
            CameraPose {
                position: Vec3::new(x, 5.0, 0.0),
                turn: 0.0,
                tilt: 0.0,
                fov: 45.0,
            },
            Ease::Steady,
        );
    }
    a.tl.seq.add_track("Camera 1", TrackKind::Camera { keys });
    let mut lift = Keys::default();
    lift.set(
        0.0,
        Place {
            position: Vec3::new(5.0, 0.0, 12.0),
            turn: 0.0,
            size: 1.0,
        },
        Ease::Steady,
    );
    lift.set(
        2.0,
        Place {
            position: Vec3::new(8.0, 0.0, 12.0),
            turn: 0.0,
            size: 1.0,
        },
        Ease::Steady,
    );
    a.tl.seq.add_track(
        "Tree",
        TrackKind::Place {
            target: Target::Object(tree),
            keys: lift,
        },
    );
    let g = a.export_scene_model(SceneExportOptions::default());
    g.scene.validate().unwrap();
    assert_eq!(g.counts.cameras, 2, "Camera 1 and the shot camera");
    assert!(g.counts.animated >= 3, "{} channels", g.counts.animated);
    let json = json_of(&tf_export::gltf::to_glb(&g.scene).unwrap());
    let names = names(&json);
    assert!(names.iter().any(|n| n == "Shot camera"));
    let anims = json["animations"].as_array().unwrap();
    let timeline = anims
        .iter()
        .find(|x| x["extras"]["terraforge"]["fps"].is_number())
        .expect("the timeline's animation");
    let tree_node = names
        .iter()
        .position(|n| n.ends_with(&format!(" {tree}")))
        .unwrap();
    assert!(
        timeline["channels"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["target"]["node"] == tree_node && c["target"]["path"] == "translation"),
        "the tree moves"
    );
}

#[test]
fn moved_objects_land_where_the_key_says() {
    let ground = tf_terrain::Heightmap::flat(8, 8, 1.0);
    let i = tf_scatter::Instance {
        id: 1,
        object: 0,
        x: 1.0,
        z: 1.0,
        sink: 0.0,
        yaw: 0.0,
        follow_slope: 0.0,
        scale: 1.0,
    };
    let p = Place {
        position: Vec3::new(3.0, 2.0, 4.0),
        turn: 90.0,
        size: 2.0,
    };
    let t = placement(&moved(&i, &p, &ground), &ground);
    assert!((t.translation - p.position).length() < 1e-4);
    assert!((t.scale - Vec3::splat(2.0)).length() < 1e-6);
    let turned = t.rotation * Vec3::X;
    assert!((turned - Vec3::NEG_Z).length() < 1e-4, "{turned}");
}

#[test]
fn solid_objects_carry_their_physics() {
    let (mut a, tree) = full_scene();
    let json = json_of(
        &tf_export::gltf::to_glb(&a.export_scene_model(SceneExportOptions::default()).scene)
            .unwrap(),
    );
    let node = json["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["extras"]["terraforge"]["instance_id"] == tree)
        .expect("the pine's node");
    // Trees have a solid trunk by default.
    let p = &node["extras"]["terraforge_physics"];
    assert_eq!(p["solid"], true, "{node}");
    assert_eq!(p["shape"]["kind"], "capsule");
    // Made walk-through, the pine carries no physics.
    a.physics.by_key.insert(
        "builtin:pine_tree".into(),
        tf_physics::Settings {
            solid: false,
            ..Default::default()
        },
    );
    let json = json_of(
        &tf_export::gltf::to_glb(&a.export_scene_model(SceneExportOptions::default()).scene)
            .unwrap(),
    );
    let node = json["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["extras"]["terraforge"]["instance_id"] == tree)
        .unwrap();
    assert!(node["extras"].get("terraforge_physics").is_none());
}
