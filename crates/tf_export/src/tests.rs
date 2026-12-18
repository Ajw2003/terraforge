//! Checks of the scene model, the glTF writer and timeline baking. Every
//! file written here is read back with the `gltf` crate, which checks the
//! file's structure the way engines read it.

use crate::scene::*;
use crate::timeline::{BakeTargets, CharacterTarget, bake, camera_transform, frame_times};
use crate::{add_character, clip_animations, gltf, terrain};
use glam::{Quat, Vec3};
use tf_anim::rig::{self, BodyType, FitOptions};
use tf_anim::samples::Sample;
use tf_anim::weights::WeightOptions;
use tf_anim::{Character, Pose};
use tf_timeline::{
    CameraPose, Channel as Keys, Ease, Place, PoseKey, Sequence, Setting, Settings, Strip, Target,
    TrackKind,
};

fn read(bytes: &[u8]) -> ::gltf::Gltf {
    ::gltf::Gltf::from_slice(bytes).expect("a .glb the gltf crate can read")
}

fn triangle(material: Option<MaterialId>) -> Mesh {
    Mesh {
        name: "Triangle".into(),
        positions: vec![Vec3::ZERO, Vec3::X, Vec3::Z],
        normals: vec![Vec3::Y; 3],
        colors: Some(vec![[1.0, 0.0, 0.0, 1.0]; 3]),
        uvs: None,
        joints: None,
        weights: None,
        indices: vec![0, 2, 1],
        material,
    }
}

fn rigged_person() -> Character {
    let mut c = Sample::Person.build();
    let m = rig::fit_markers(&c.mesh, BodyType::TwoLegs, FitOptions::default());
    c.rig(&m, WeightOptions::default());
    assert!(c.is_rigged());
    c
}

fn cam(x: f32, turn: f32, fov: f32) -> CameraPose {
    CameraPose {
        position: Vec3::new(x, 2.0, 0.0),
        turn,
        tilt: 0.0,
        fov,
    }
}

fn camera_node(scene: &mut Scene, name: &str) -> NodeId {
    let mut n = Node::new(name, None, Transform::IDENTITY);
    n.camera = Some(Camera {
        fov_degrees: 50.0,
        near: 0.1,
        far: Some(1000.0),
        aspect: None,
    });
    scene.add_node(n)
}

fn camera_keys(keys: &[(f32, CameraPose)]) -> TrackKind {
    let mut ch = Keys::default();
    for (t, v) in keys {
        ch.set(*t, *v, Ease::Steady);
    }
    TrackKind::Camera { keys: ch }
}

#[test]
fn empty_scene_is_a_valid_file() {
    let bytes = gltf::to_glb(&Scene::new("Empty")).unwrap();
    assert_eq!(&bytes[0..4], b"glTF");
    assert_eq!(bytes.len() % 4, 0);
    let g = read(&bytes);
    assert_eq!(g.scenes().count(), 1);
    assert_eq!(g.nodes().count(), 0);
}

#[test]
fn nodes_meshes_and_materials_keep_their_order() {
    let mut s = Scene::new("Test");
    let mat = s.add_material(Material::vertex_colours("Colours"));
    let mesh = s.add_mesh(triangle(Some(mat)));
    let group = s.add_group("Group", None);
    let mut child = Node::new(
        "Child",
        Some(group),
        Transform::from_translation(Vec3::new(1.0, 2.0, 3.0)),
    );
    child.mesh = Some(mesh);
    let child = s.add_node(child);
    let g = read(&gltf::to_glb(&s).unwrap());
    let nodes: Vec<_> = g.nodes().collect();
    assert_eq!(nodes[child.0].name(), Some("Child"));
    assert_eq!(
        nodes[group.0]
            .children()
            .map(|c| c.index())
            .collect::<Vec<_>>(),
        vec![child.0]
    );
    let (t, _, _) = nodes[child.0].transform().decomposed();
    assert_eq!(t, [1.0, 2.0, 3.0]);
    let prim = nodes[child.0].mesh().unwrap().primitives().next().unwrap();
    assert_eq!(prim.material().index(), Some(mat.0));
    assert!(prim.get(&::gltf::Semantic::Colors(0)).is_some());
    assert_eq!(prim.indices().unwrap().count(), 3);
    // Only the group is at the top of the scene.
    let top: Vec<usize> = g
        .scenes()
        .next()
        .unwrap()
        .nodes()
        .map(|n| n.index())
        .collect();
    assert_eq!(top, vec![group.0]);
}

#[test]
fn broken_scenes_are_refused() {
    let mut s = Scene::new("Broken");
    let mut bad = triangle(None);
    bad.indices.push(7);
    s.add_mesh(bad);
    assert!(
        gltf::to_glb(&s).is_err(),
        "a triangle points past the points"
    );

    let mut s = Scene::new("Broken");
    let n = s.add_group("N", None);
    s.add_animation(Animation {
        name: "Backwards".into(),
        channels: vec![Channel {
            node: n,
            times: vec![1.0, 0.5],
            values: Values::Translation(vec![Vec3::ZERO, Vec3::X]),
            interpolation: Interpolation::Linear,
        }],
        extras: None,
    });
    assert!(s.validate().is_err(), "key times must rise");
}

#[test]
fn copies_and_lights_use_their_extensions() {
    let mut s = Scene::new("Plants and sun");
    let mesh = s.add_mesh(triangle(None));
    let mut plants = Node::new("Grass", None, Transform::IDENTITY);
    plants.mesh = Some(mesh);
    plants.instances = (0..10)
        .map(|i| Transform::from_translation(Vec3::new(i as f32, 0.0, 0.0)))
        .collect();
    s.add_node(plants);
    let mut sun = Node::new("Sun", None, Transform::IDENTITY);
    sun.light = Some(Light {
        name: "Sun".into(),
        color: [1.0, 0.9, 0.8],
        intensity: 3.0,
        kind: LightKind::Directional,
    });
    s.add_node(sun);
    let (json, _) = gltf::to_json_and_bin(&s).unwrap();
    let used: Vec<&str> = json["extensionsUsed"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(used.contains(&gltf::INSTANCING_EXTENSION));
    assert!(used.contains(&gltf::LIGHTS_EXTENSION));
    assert!(
        json.get("extensionsRequired").is_none(),
        "nothing is required to open it"
    );
    let inst = &json["nodes"][0]["extensions"][gltf::INSTANCING_EXTENSION]["attributes"];
    let tr = inst["TRANSLATION"].as_u64().unwrap() as usize;
    assert_eq!(json["accessors"][tr]["count"], 10);
    assert_eq!(
        json["extensions"][gltf::LIGHTS_EXTENSION]["lights"][0]["type"],
        "directional"
    );
    // Still a file the gltf crate reads.
    read(&gltf::to_glb(&s).unwrap());
}

#[test]
fn terrain_mesh_follows_the_grid_and_can_be_thinned() {
    let mut hm = tf_terrain::Heightmap::flat(33, 17, 2.0);
    hm.set(4, 4, 3.0);
    let paint = tf_terrain::PaintLayers::for_heightmap(&hm);
    let full = terrain::terrain_mesh(&hm, &paint, 1, None);
    assert_eq!(full.positions.len(), 33 * 17);
    assert_eq!(full.indices.len(), 32 * 16 * 6);
    assert_eq!(full.positions[4 * 33 + 4], Vec3::new(8.0, 3.0, 8.0));
    assert_eq!(
        full.positions.last().copied(),
        Some(Vec3::new(64.0, 0.0, 32.0))
    );
    // Every other point, but the far edge is always kept.
    let thin = terrain::terrain_mesh(&hm, &paint, 2, None);
    assert_eq!(thin.positions.len(), 17 * 9);
    assert_eq!(
        thin.positions.last().copied(),
        Some(Vec3::new(64.0, 0.0, 32.0))
    );
    let step = terrain::step_for(&hm, 200);
    assert!(hm.width().div_ceil(step) * hm.depth().div_ceil(step) <= 200);
    // Triangles face up, like the editor's terrain.
    let [a, b, c] = [0, 1, 2].map(|k| full.positions[full.indices[k] as usize]);
    assert!((b - a).cross(c - a).y > 0.0);
    let mut s = Scene::new("Ground");
    let m = s.add_mesh(thin);
    let mut n = Node::new("Terrain", None, Transform::IDENTITY);
    n.mesh = Some(m);
    s.add_node(n);
    read(&gltf::to_glb(&s).unwrap());
}

#[test]
fn character_has_its_bones_skin_and_clips() {
    let ch = rigged_person();
    let skel = ch.skeleton.clone().unwrap();
    let mut s = Scene::new("Person");
    let mat = s.add_material(Material::vertex_colours("Person"));
    let place = Transform::from_translation(Vec3::new(10.0, 0.0, 5.0));
    let nodes = add_character(&mut s, &ch, None, place, None, Some(mat), None);
    assert_eq!(nodes.bones.len(), skel.len());
    let clips = clip_animations(&ch, &nodes, "Person: ");
    assert_eq!(clips.len(), ch.clips.len());
    for a in clips {
        s.add_animation(a);
    }
    let g = read(&gltf::to_glb(&s).unwrap());
    let skin = g.skins().next().expect("a skin");
    assert_eq!(skin.joints().count(), skel.len());
    let model = g.nodes().nth(nodes.model.0).unwrap();
    assert_eq!(model.skin().map(|k| k.index()), Some(0));
    let hips = g
        .nodes()
        .find(|n| n.name() == Some("Hips"))
        .expect("a Hips bone");
    assert_eq!(
        hips.extras()
            .as_ref()
            .map(|e| e.get().contains("unityHumanBone")),
        Some(true)
    );
    let names: Vec<String> = g
        .animations()
        .map(|a| a.name().unwrap_or("").into())
        .collect();
    assert!(
        names.iter().any(|n| n == "Person: Walk in place"),
        "{names:?}"
    );
    // Each bone's parent is its skeleton parent (or the character root).
    let all = s.all_children();
    for (i, b) in skel.bones.iter().enumerate() {
        let want = b.parent.map(|p| nodes.bones[p]).unwrap_or(nodes.root);
        assert!(all[want.0].contains(&nodes.bones[i]), "bone {}", b.name);
    }
}

#[test]
fn camera_transform_looks_where_the_key_looks() {
    for (turn, tilt) in [(0.0, 0.0), (90.0, 0.0), (35.0, -20.0), (-140.0, 40.0)] {
        let pose = CameraPose {
            position: Vec3::ONE,
            turn,
            tilt,
            fov: 50.0,
        };
        let t = camera_transform(&pose);
        let looks = t.rotation * Vec3::NEG_Z;
        assert!(
            looks.distance(pose.forward()) < 1e-5,
            "turn {turn} tilt {tilt}: {looks} vs {}",
            pose.forward()
        );
        let up = t.rotation * Vec3::Y;
        assert!(up.y > 0.0, "the camera is never upside down");
    }
}

#[test]
fn baked_camera_moves_and_cuts() {
    let mut seq = Sequence::default();
    seq.length = 4.0;
    seq.fps = 10;
    let a = seq.add_track(
        "Wide",
        camera_keys(&[(0.0, cam(0.0, 0.0, 40.0)), (4.0, cam(8.0, 0.0, 60.0))]),
    );
    let b = seq.add_track("Close", camera_keys(&[(0.0, cam(-5.0, 90.0, 30.0))]));
    seq.set_cut(0.0, a);
    seq.set_cut(2.0, b);
    let mut s = Scene::new("Shot");
    let wide = camera_node(&mut s, "Wide");
    let close = camera_node(&mut s, "Close");
    let shot = camera_node(&mut s, "Shot camera");
    let targets = BakeTargets {
        cameras: vec![(a, wide), (b, close)],
        shot_camera: Some(shot),
        characters: Vec::new(),
    };
    let anim = bake(&mut s, &seq, &targets, |_, _| None);
    // A steady move needs only its two ends.
    let moves = anim
        .channels
        .iter()
        .find(|c| c.node == wide && matches!(c.values, Values::Translation(_)))
        .expect("the wide camera moves");
    assert_eq!(moves.times, vec![0.0, 4.0]);
    // The close camera never moves: no channel; it opens where it stands.
    assert!(anim.channels.iter().all(|c| c.node != close));
    assert_eq!(
        s.node(close).transform.translation,
        Vec3::new(-5.0, 2.0, 0.0)
    );
    assert_eq!(s.node(wide).camera.unwrap().fov_degrees, 40.0);
    // The shot camera jumps at the cut.
    let shot_moves = anim
        .channels
        .iter()
        .find(|c| c.node == shot && matches!(c.values, Values::Translation(_)))
        .expect("the shot camera moves");
    let Values::Translation(v) = &shot_moves.values else {
        unreachable!()
    };
    let at = |t: f32| {
        let i = shot_moves
            .times
            .iter()
            .position(|x| (x - t).abs() < 1e-6)
            .unwrap_or_else(|| panic!("a key at {t}: {:?}", shot_moves.times));
        v[i]
    };
    assert!(
        (at(2.0 - crate::timeline::CUT_GAP).x - 4.0).abs() < 0.01,
        "wide just before"
    );
    assert_eq!(at(2.0).x, -5.0, "close from the cut");
    // Field of view per frame, and the shots, are in extras.
    let extra = &anim.extras.as_ref().unwrap()["terraforge"];
    assert_eq!(extra["frames"], frame_times(&seq).len());
    let fov = extra["fov"].as_array().unwrap();
    let wide_fov = fov.iter().find(|f| f["node"] == wide.0).unwrap()["degrees"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(wide_fov.len(), 41);
    assert_eq!(wide_fov[20], 50.0);
    let shot_fov = fov.iter().find(|f| f["node"] == shot.0).unwrap()["degrees"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(shot_fov[25], 30.0, "the close camera's lens after the cut");
    assert_eq!(extra["shots"].as_array().unwrap().len(), 2);
    assert_eq!(extra["shots"][1]["camera"], "Close");
    assert_eq!(extra["shots"][1]["node"], close.0);
    s.add_animation(anim);
    let g = read(&gltf::to_glb(&s).unwrap());
    assert_eq!(g.animations().count(), 1);
}

#[test]
fn baked_places_and_character_clips() {
    let ch = rigged_person();
    let mut s = Scene::new("Walk");
    let nodes = add_character(&mut s, &ch, None, Transform::IDENTITY, None, None, None);
    let mut rock = Node::new("Rock", None, Transform::IDENTITY);
    rock.mesh = Some(s.add_mesh(triangle(None)));
    let rock = s.add_node(rock);

    let mut seq = Sequence::default();
    seq.length = 2.0;
    let mut walk = Keys::default();
    walk.set(0.0, Place::default(), Ease::Steady);
    walk.set(
        2.0,
        Place {
            position: Vec3::new(0.0, 0.0, 4.0),
            turn: 90.0,
            size: 1.0,
        },
        Ease::Steady,
    );
    seq.add_track(
        "Person",
        TrackKind::Place {
            target: Target::Character(0),
            keys: walk,
        },
    );
    let mut lift = Keys::default();
    lift.set(
        1.0,
        Place {
            position: Vec3::new(3.0, 1.0, 3.0),
            turn: 0.0,
            size: 2.0,
        },
        Ease::Steady,
    );
    seq.add_track(
        "Rock",
        TrackKind::Place {
            target: Target::Object(7),
            keys: lift,
        },
    );
    seq.add_track(
        "Person: clips",
        TrackKind::Clips {
            target: Target::Character(0),
            strips: vec![Strip::new("Walk in place", 0.0, 2.0, true)],
        },
    );
    seq.add_track(
        "Weather",
        TrackKind::Scene {
            keys: {
                let mut k = Keys::default();
                k.set(
                    0.0,
                    Settings::new(vec![Setting {
                        name: "time_of_day".into(),
                        value: 23.0,
                        wrap: 24.0,
                    }]),
                    Ease::Steady,
                );
                k.set(
                    2.0,
                    Settings::new(vec![Setting {
                        name: "time_of_day".into(),
                        value: 1.0,
                        wrap: 24.0,
                    }]),
                    Ease::Steady,
                );
                k
            },
        },
    );
    let targets = BakeTargets {
        cameras: Vec::new(),
        shot_camera: None,
        characters: vec![CharacterTarget {
            target: Target::Character(0),
            character: &ch,
            base: ch.rest_pose().unwrap(),
            nodes: &nodes,
        }],
    };
    let root = nodes.root;
    let anim = bake(&mut s, &seq, &targets, |target, p| {
        let node = match target {
            Target::Character(0) => root,
            Target::Object(7) => rock,
            _ => return None,
        };
        Some((
            node,
            Transform {
                translation: p.position,
                rotation: Quat::from_rotation_y(p.turn.to_radians()),
                scale: Vec3::splat(p.size),
            },
        ))
    });
    let find = |node: NodeId, path: &str| {
        anim.channels
            .iter()
            .find(|c| c.node == node && c.values.path() == path)
    };
    let walk = find(root, "translation").expect("the person walks");
    assert_eq!(walk.times, vec![0.0, 2.0], "a steady walk is two keys");
    assert!(find(root, "rotation").is_some(), "and turns");
    assert!(find(root, "scale").is_none(), "but keeps its size");
    // One key for the rock: it stays where the key puts it.
    let lifted = find(rock, "translation").unwrap();
    assert_eq!(lifted.times.len(), 1);
    assert!(find(rock, "scale").is_some());
    // The walk clip bends the legs.
    let skel = ch.skeleton.as_ref().unwrap();
    let thigh = nodes.bones[skel.find("LeftUpperLeg").unwrap()];
    let bend = find(thigh, "rotation").expect("the thigh swings");
    assert!(bend.times.len() > 4);
    // Quaternions never flip sign between keys.
    let Values::Rotation(q) = &bend.values else {
        unreachable!()
    };
    assert!(q.windows(2).all(|w| w[0].dot(w[1]) >= 0.0));
    // The time of day goes round midnight in the extras.
    let extra = &anim.extras.as_ref().unwrap()["terraforge"];
    let tod = extra["settings"]["time_of_day"].as_array().unwrap();
    assert_eq!(tod.len(), frame_times(&seq).len());
    assert_eq!(tod[30], 0.0);
    assert_eq!(extra["settings_wrap"]["time_of_day"], 24.0);
    s.add_animation(anim);
    read(&gltf::to_glb(&s).unwrap());
}

#[test]
fn edited_pose_is_where_bones_rest() {
    let ch = rigged_person();
    let skel = ch.skeleton.as_ref().unwrap();
    let mut pose = Pose::rest(skel);
    let head = skel.find("Head").unwrap();
    pose.local[head].rotation = Quat::from_rotation_y(0.5);
    let mut s = Scene::new("Pose");
    let nodes = add_character(
        &mut s,
        &ch,
        None,
        Transform::IDENTITY,
        Some(&pose),
        None,
        None,
    );
    assert_eq!(
        s.node(nodes.bones[head]).transform.rotation,
        pose.local[head].rotation
    );
}

#[test]
fn unrigged_character_is_a_plain_mesh() {
    let ch = Sample::Lantern.build();
    let mut s = Scene::new("Lantern");
    let nodes = add_character(&mut s, &ch, None, Transform::IDENTITY, None, None, None);
    assert!(nodes.bones.is_empty());
    assert!(s.skins.is_empty());
    assert!(s.node(nodes.model).mesh.is_some());
    read(&gltf::to_glb(&s).unwrap());
}

#[test]
fn pose_track_is_baked() {
    let ch = rigged_person();
    let skel = ch.skeleton.as_ref().unwrap();
    let rest = Pose::rest(skel);
    let arm = skel.find("LeftUpperArm").unwrap();
    let mut raised = rest.clone();
    raised.local[arm].rotation = Quat::from_rotation_z(1.0) * rest.local[arm].rotation;
    let mut s = Scene::new("Wave");
    let nodes = add_character(&mut s, &ch, None, Transform::IDENTITY, None, None, None);
    let mut seq = Sequence::default();
    seq.length = 1.0;
    let mut keys = Keys::default();
    keys.set(0.0, PoseKey::from_pose(skel, &rest), Ease::Steady);
    keys.set(1.0, PoseKey::from_pose(skel, &raised), Ease::Steady);
    seq.add_track(
        "Person: pose",
        TrackKind::Pose {
            target: Target::Character(0),
            keys,
        },
    );
    assert!(
        seq.track_for(&Target::Character(0), true).is_none(),
        "no clips track"
    );
    let targets = BakeTargets {
        cameras: Vec::new(),
        shot_camera: None,
        characters: vec![CharacterTarget {
            target: Target::Character(0),
            character: &ch,
            base: rest,
            nodes: &nodes,
        }],
    };
    let anim = bake(&mut s, &seq, &targets, |_, _| None);
    let node = nodes.bones[arm];
    let turn = anim
        .channels
        .iter()
        .find(|c| c.node == node && c.values.path() == "rotation")
        .expect("the keyed arm turns");
    let Values::Rotation(q) = &turn.values else {
        unreachable!()
    };
    let last = q.last().unwrap();
    let want = raised.local[arm].rotation;
    assert!(last.dot(want).abs() > 0.9999, "{last} vs {want}");
    s.add_animation(anim);
    read(&gltf::to_glb(&s).unwrap());
}
