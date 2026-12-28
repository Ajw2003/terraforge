//! Round trips: change every part of a scene, save, open in a fresh editor,
//! and check each part came back.
//!
//! A new section adds a change to `change_everything` and a check to
//! `check_everything`, so this test keeps covering the whole scene.

use super::*;
use crate::app::EditorApp;
use crate::layout::{LayoutState, Mode};
use crate::left_off::LeftOff;
use crate::settings::Settings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use tf_core::glam::{Vec2, Vec3};

/// A folder of its own for each editor, so tests never share files.
fn temp_dir(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tf_project_{}_{}_{}",
        name,
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn editor(dir: &std::path::Path) -> EditorApp {
    EditorApp::start(
        dir.to_path_buf(),
        Settings::default(),
        LeftOff::default(),
        LayoutState::default(),
        None,
    )
}

/// A model file somewhere outside the editor's folders.
fn rock_file(dir: &std::path::Path) -> PathBuf {
    let mut b = tf_assets::MeshBuilder::new();
    b.triangle(Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ONE);
    let path = dir.join("my_rock.glb");
    std::fs::write(&path, tf_assets::write_glb(&b.finish(), "my rock")).unwrap();
    path
}

/// Touch every part a scene file holds.
fn change_everything(a: &mut EditorApp, rock: &std::path::Path) {
    // Terrain: another size, a raised point, painted rock and a new layer.
    let mut h = crate::app::hilly_terrain(129);
    h.set(10, 20, 55.5);
    a.terrain = h;
    a.paint = tf_terrain::PaintLayers::for_heightmap(&a.terrain);
    a.paint.paint(
        &tf_terrain::PaintBrush {
            layer: 2,
            ..Default::default()
        },
        Vec2::new(30.0, 30.0),
        1.0,
        1.0,
    );
    a.paint.layer_mut(1).name = "Mud".into();
    a.paint
        .add_layer(tf_terrain::PaintLayer::new("Moss", [10, 120, 20]));
    // Moved to the top, so layer ids are out of order and must come back.
    a.paint.move_layer(4, 0);
    // Objects: built-in trees, an imported model, and a pool with both.
    let pine = a.scatter.library.by_key("builtin:pine_tree").unwrap().id.0;
    let rock_id = a.scatter.import(rock).unwrap().0;
    let inst = |object, x| tf_scatter::Instance {
        id: 0,
        object,
        x,
        z: 12.0,
        sink: 0.1,
        yaw: 0.5,
        follow_slope: 0.3,
        scale: 1.2,
    };
    a.scatter
        .placements
        .extend([inst(pine, 5.0), inst(rock_id, 7.0), inst(pine, 9.0)]);
    let mut pool = tf_scatter::Pool::new("Rocky");
    pool.add(rock_id, 70.0);
    pool.add(pine, 30.0);
    a.scatter.pools.push(pool);
    // Plants.
    a.foliage =
        tf_foliage::FoliageMap::from_layers(4, 4, vec![vec![7; 16], vec![200; 16]]).unwrap();
    a.terrain_changed_shape();
    // Weather, water, character, models, effect, timeline.
    a.weather.time_of_day = 18.25;
    a.weather.rain = 0.4;
    a.look = tf_look::LookPreset::ALL[1].settings();
    a.water.doc.add(
        tf_water::WaterShape::Lake(tf_water::Lake {
            level: 3.0,
            seed: Vec2::new(4.0, 4.0),
        }),
        tf_water::WaterLook::default(),
    );
    a.restore_characters(crate::characters::CharacterDoc {
        character: Some(std::sync::Arc::new(tf_anim::samples::Sample::Snake.build())),
        place: Some(crate::characters::CharacterPlace {
            position: Vec3::new(30.0, 4.5, 20.0),
            turn: 135.0,
            size: 1.5,
        }),
        ..Default::default()
    });
    let id = a.models.doc.list.add(tf_model::Model::new(
        "Box",
        tf_model::Primitive::Cube { size: 2.0 }.build(),
    ));
    a.models.doc.active = Some(id);
    // Painting: a small painting on the box with one painted plane.
    let mut painting = tf_paint::Project::new(64);
    let layer = painting.add_layer(tf_paint::Layer::paint("Rust"));
    let part = tf_paint::Part::Channel(tf_paint::Channel::BaseColour);
    let mut plane = tf_paint::Plane::new(64, part.comps());
    plane.texel_mut(5).fill(200);
    painting.replace_plane(layer, part, Some(std::sync::Arc::new(plane)));
    a.texpaint.doc.projects.insert(id, painting);
    a.fx.effect = tf_fx::Preset::ALL[1].effect();
    a.tl.seq.length = 12.5;
    a.tl.seq.add_track(
        "Camera 1",
        tf_timeline::TrackKind::Camera {
            keys: Default::default(),
        },
    );
    // Sound: a placed sound, a Timeline sound, weather sound and the maker.
    let beep = tf_sound::SoundData::from_mono(&[0.0, 0.5, -0.5, 0.25]);
    a.sound.store.insert(
        "beep.wav",
        tf_sound::wav_bytes(&beep.frames, tf_sound::Channels::Mono),
    );
    a.sound.store.insert(
        "unused.wav",
        tf_sound::wav_bytes(&beep.frames, tf_sound::Channels::Mono),
    );
    a.sound.doc.add(tf_sound::SoundSource {
        name: "Campfire".into(),
        sound: "beep.wav".into(),
        position: Vec3::new(4.0, 5.0, 6.0),
        ..Default::default()
    });
    a.sound.doc.ambience.wind.volume = 0.25;
    a.sound.doc.maker = tf_sound::maker::randomise(tf_sound::Preset::Splash, 3);
    a.tl.seq.add_track(
        "Sound",
        tf_timeline::TrackKind::Sound {
            strips: vec![tf_timeline::SoundStrip::new("beep.wav", 1.0, 0.5)],
        },
    );
    // Materials, textures and which object uses which material.
    let stem = {
        let entry = crate::materials::MaterialEntry::new_in(
            &a.project.work_dir.join("materials"),
            "Wet bark",
        );
        let stem = crate::material_uses::material_key(&entry);
        a.materials.library.push(entry);
        stem
    };
    a.materials
        .uses
        .map
        .insert("builtin:pine_tree".into(), stem);
    a.flush_material_edits();
    let doc = tf_texture::presets::build(tf_texture::Preset::ALL[1], "Bricks");
    let file = a.textures.folder().join("Bricks.tftex");
    a.textures
        .library
        .push(crate::textures::TextureEntry { file, doc });
    a.flush_texture_edits();
    // Physics: every pine tree is pushed around and bouncy.
    a.add_behaviour("builtin:boulder");
    a.add_box(tf_logic::Op::ShowText);
    a.logic.controls = vec![tf_logic::input::Control {
        name: "Throttle".into(),
        keys: vec!["Up".into()],
        negative: vec!["Down".into()],
    }];
    a.logic.layers.names[8] = "Enemy".into();
    a.logic.layers.set_ignore(8, 8, true);
    a.physics.by_key.insert(
        "builtin:pine_tree".into(),
        tf_physics::Settings {
            moves: tf_physics::Moves::PushedByPhysics,
            bounce: 0.9,
            layer: 8,
            ..tf_physics::Settings::default()
        },
    );
    // Biomes and a record of what they made.
    a.biomes.doc.add((tf_biome::PRESETS[0].make)());
    a.biomes.doc.keep_up_to_date = true;
    a.biomes.doc.add_waiting([3, 1]);
    a.biomes.made.fit_to(a.terrain.width(), a.terrain.depth());
    a.biomes.made.chunks.insert(
        1,
        tf_biome::ChunkMade {
            plants: vec![tf_biome::MadePlant {
                kind: 1,
                x: 70,
                z: 2,
                before: 0,
                made: 153,
            }],
            ..Default::default()
        },
    );
    // The Terrain graph: a mountain step and a bigger picture size.
    a.terrain_graph.doc.graph.add(
        tf_terrain_graph::TerrainOp::shape(tf_terrain_graph::ShapeKind::Mountain),
        [0.0, 200.0],
    );
    a.terrain_graph.doc.picture_size = 513;
    a.flush_terrain_graph_edits();
    // The player: third-person, a higher jump, starting from the camera.
    a.play.player.kind = tf_play::PlayerKind::ThirdPerson;
    a.play.player.settings.walker.jump_height = 2.5;
    a.play.player.settings.camera_distance = 7.0;
    a.play.player.from_camera = true;
    // The view.
    a.set_mode(Mode::SkyWeather);
    a.camera.position = Vec3::new(1.0, 2.0, 3.0);
    a.camera.yaw = 0.7;
}

/// Check every part `change_everything` touched is in `b`.
fn check_everything(a: &EditorApp, b: &EditorApp) {
    assert_eq!(b.terrain, a.terrain, "terrain");
    assert_eq!(b.paint, a.paint, "ground paint");
    let keys = |e: &EditorApp, ids: Vec<u32>| -> Vec<String> {
        ids.iter()
            .map(|&i| {
                let key = &e.scatter.library.get(tf_assets::AssetId(i)).unwrap().key;
                // The model file was brought back into b's folder.
                key.rsplit(['/', '\\']).next().unwrap().to_string()
            })
            .collect()
    };
    let objs = |e: &EditorApp| e.scatter.placements.iter().map(|i| i.object).collect();
    assert_eq!(keys(b, objs(b)), keys(a, objs(a)), "placed objects");
    let strip = |e: &EditorApp| {
        let mut p = e.scatter.placements.clone();
        p.retain_mut(|i| {
            i.object = 0;
            true
        });
        p
    };
    assert_eq!(
        strip(b),
        strip(a),
        "places, sizes and ids of placed objects"
    );
    let pool_objs = |e: &EditorApp| {
        e.scatter
            .pools
            .iter()
            .flat_map(|p| p.entries.iter().map(|x| x.object))
            .collect()
    };
    assert_eq!(keys(b, pool_objs(b)), keys(a, pool_objs(a)), "pools");
    assert_eq!(b.scatter.pools.len(), a.scatter.pools.len());
    assert_eq!(b.foliage, a.foliage, "plants");
    assert_eq!(b.weather, a.weather, "weather");
    assert_eq!(b.look, a.look, "look");
    assert_eq!(b.physics.by_key, a.physics.by_key, "physics settings");
    assert!(!b.physics.by_key.is_empty());
    assert_eq!(b.logic.behaviours, a.logic.behaviours, "game rules");
    assert_eq!(b.logic.controls, a.logic.controls, "the game's controls");
    assert_eq!(b.logic.layers, a.logic.layers, "the game's layers");
    assert_ne!(b.logic.layers, tf_physics::Layers::default());
    assert_eq!(
        b.logic.behaviours["builtin:boulder"][0].graph.nodes().len(),
        2
    );
    assert_ne!(b.look, tf_look::LookSettings::default());
    assert_eq!(b.water.doc, a.water.doc, "water");
    assert_eq!(b.chars.doc, a.chars.doc, "character");
    assert_eq!(b.models.doc.list, a.models.doc.list, "models");
    assert_eq!(b.models.doc.active, a.models.doc.active);
    assert!(!a.texpaint.doc.projects.is_empty());
    assert_eq!(b.texpaint.doc, a.texpaint.doc, "painting");
    assert_eq!(b.fx.effect, a.fx.effect, "effect");
    assert_eq!(b.tl.seq, a.tl.seq, "timeline");
    assert_eq!(b.biomes.doc, a.biomes.doc, "biomes");
    assert_eq!(b.terrain_graph.doc, a.terrain_graph.doc, "terrain graph");
    assert_eq!(b.terrain_graph.doc.graph.nodes().len(), 3);
    assert!(!a.biomes.made.is_empty());
    assert_eq!(b.biomes.made, a.biomes.made, "what the biomes made");
    assert_eq!(b.sound.doc, a.sound.doc, "sound");
    assert!(
        b.sound.store.contains("beep.wav"),
        "the sound file goes with the scene"
    );
    assert!(
        !b.sound.store.contains("unused.wav"),
        "files nothing uses are left out"
    );
    for e in &a.materials.library {
        let key = crate::material_uses::material_key(e);
        let got = b
            .materials
            .library
            .iter()
            .find(|x| crate::material_uses::material_key(x) == key);
        assert_eq!(
            got.map(|x| &x.material),
            Some(&e.material),
            "material {key}"
        );
    }
    for (k, v) in &a.materials.uses.map {
        assert_eq!(b.materials.uses.map.get(k), Some(v), "material use {k}");
    }
    for e in &a.textures.library {
        let stem = e.file.file_stem().unwrap();
        let got = b
            .textures
            .library
            .iter()
            .find(|x| x.file.file_stem() == Some(stem));
        assert_eq!(got.map(|x| &x.doc), Some(&e.doc), "texture {stem:?}");
    }
    assert_eq!(b.play.player, a.play.player, "player");
    assert_eq!(b.mode, a.mode, "mode");
    assert_eq!(b.camera.position, a.camera.position, "camera");
    assert_eq!(b.camera.yaw, a.camera.yaw);
}

#[test]
fn every_part_of_a_scene_comes_back() {
    let (da, db, elsewhere) = (temp_dir("a"), temp_dir("b"), temp_dir("models"));
    let rock = rock_file(&elsewhere);
    let mut a = editor(&da);
    change_everything(&mut a, &rock);
    let path = da.join("Valley.tfscene");
    assert!(a.save_scene_to(&path), "{}", a.message);
    // The model file is gone: the copy in the scene file brings it back.
    std::fs::remove_file(&rock).unwrap();

    let mut b = editor(&db);
    assert!(b.open_scene(&path), "{}", b.message);
    assert!(b.notices.is_empty(), "{:?}", b.notices);
    check_everything(&a, &b);
    assert!(db.join("models").join("my_rock.glb").exists());
    assert_eq!(b.project.path.as_deref(), Some(path.as_path()));
    assert_eq!(b.save_state(), SaveState::Saved);
    assert!(!b.history.can_undo(), "opening starts a fresh history");

    // Saving the opened scene again writes the same parts (the model
    // file's place is the only difference).
    let fa = a.scene_file(None).unwrap();
    let fb = b.scene_file(None).unwrap();
    for (k, v) in &fa.entries {
        if k.starts_with("objects/") || k == "scene/info.json" {
            continue;
        }
        assert_eq!(
            fb.get(k),
            Some(v.as_slice()),
            "{k} differs after a round trip"
        );
    }
    for d in [da, db, elsewhere] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn a_part_that_cannot_be_read_starts_fresh_and_the_rest_opens() {
    let (da, db) = (temp_dir("bad_a"), temp_dir("bad_b"));
    let mut a = editor(&da);
    a.weather.time_of_day = 7.0;
    a.water.doc.add(
        tf_water::WaterShape::Lake(tf_water::Lake {
            level: 1.0,
            seed: Vec2::ZERO,
        }),
        tf_water::WaterLook::default(),
    );
    let mut file = a.scene_file(None).unwrap();
    file.put("water/water.json", b"not json".to_vec());
    // Parts from a newer TerraForge, and a part an older file does not have.
    file.put("future/thing.bin", vec![1, 2, 3]);
    file.entries.retain(|k, _| !k.starts_with("effect/"));

    let mut b = editor(&db);
    b.fx.effect = tf_fx::Preset::ALL[2].effect();
    let problems = b.load_scene_file(&file);
    assert_eq!(b.weather.time_of_day, 7.0);
    assert!(
        b.water.doc.bodies.is_empty(),
        "the unreadable part starts empty"
    );
    assert_eq!(
        b.fx.effect,
        tf_fx::Effect::default(),
        "a missing part starts fresh"
    );
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("lakes and rivers"));
    // The newer part is kept when saving again.
    let again = b.scene_file(None).unwrap();
    assert_eq!(again.get("future/thing.bin"), Some([1u8, 2, 3].as_slice()));
    for d in [da, db] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn old_character_json_has_no_place() {
    let (da, db) = (temp_dir("old_char_a"), temp_dir("old_char_b"));
    let mut a = editor(&da);
    a.restore_characters(crate::characters::CharacterDoc {
        character: Some(std::sync::Arc::new(tf_anim::samples::Sample::Snake.build())),
        ..Default::default()
    });
    let mut file = a.scene_file(None).unwrap();
    let key = file
        .entries
        .keys()
        .find(|k| k.ends_with("character.json"))
        .cloned()
        .unwrap();
    // Written the way files were before characters had a place.
    let mut json: serde_json::Value = serde_json::from_slice(file.get(&key).unwrap()).unwrap();
    json.as_object_mut().unwrap().remove("place");
    file.put(key, serde_json::to_vec(&json).unwrap());
    let mut b = editor(&db);
    let problems = b.load_scene_file(&file);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(b.chars.doc.character.is_some());
    assert_eq!(b.chars.doc.place, None);
    for d in [da, db] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn a_damaged_file_leaves_the_scene_alone() {
    let d = temp_dir("damaged");
    let mut a = editor(&d);
    a.weather.time_of_day = 9.5;
    let path = d.join("x.tfscene");
    a.save_scene_to(&path);
    let mut bytes = std::fs::read(&path).unwrap();
    let n = bytes.len();
    bytes[n / 2] ^= 0x55;
    std::fs::write(&path, bytes).unwrap();
    a.weather.time_of_day = 3.0;
    a.history.push(
        "Changed weather",
        crate::history::Snapshot::weather(a.weather),
    );
    assert!(!a.open_scene(&path));
    assert_eq!(a.weather.time_of_day, 3.0);
    assert!(a.history.can_undo());
    assert!(a.message.contains("Could not open"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn save_state_autosave_and_reopening_the_autosave() {
    let d = temp_dir("autosave");
    let mut a = editor(&d);
    assert_eq!(a.save_state(), SaveState::Saved);
    assert!(a.autosave_now().is_none(), "nothing changed: no autosave");

    let path = d.join("scenes").join("Hills.tfscene");
    a.save_scene_to(&path);
    assert_eq!(a.project.name(), "Hills");
    let before = a.weather;
    a.weather.time_of_day = 21.0;
    a.history.push(
        "Changed the time of day",
        crate::history::Snapshot::weather(before),
    );
    assert_eq!(a.save_state(), SaveState::Changed);

    let auto = a.autosave_now().expect("changes: autosave written");
    assert_eq!(auto, d.join(AUTOSAVE_DIR).join("Hills.tfscene"));
    assert!(a.autosave_now().is_none(), "already autosaved");
    assert_eq!(a.save_state(), SaveState::Changed, "autosave is not a save");

    // Opening the autosave: the changes are back, and Ctrl+S would save
    // over Hills.tfscene, not over the autosave.
    let mut b = editor(&temp_dir("autosave_b"));
    b.open_scene(&auto);
    assert_eq!(b.weather.time_of_day, 21.0);
    assert_eq!(b.project.path.as_deref(), Some(path.as_path()));
    assert_eq!(b.save_state(), SaveState::Changed);
    assert!(b.message.contains("autosave"), "{}", b.message);

    // Undo back to the saved point counts as saved.
    a.undo();
    assert_eq!(a.save_state(), SaveState::Saved);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn opening_another_scene_keeps_unsaved_changes_in_the_autosave() {
    let d = temp_dir("keep");
    let other = d.join("Other.tfscene");
    let mut a = editor(&d);
    a.save_scene_to(&other);
    a.project.path = None;
    let before = a.weather;
    a.weather.snow = 0.8;
    a.history
        .push("Changed snow", crate::history::Snapshot::weather(before));
    a.open_scene(&other);
    let kept = d.join(AUTOSAVE_DIR).join("Untitled.tfscene");
    assert!(kept.exists());
    assert!(a.message.contains("Untitled.tfscene"), "{}", a.message);
    assert_eq!(a.weather.snow, before.snow);
    // And the kept copy has the snow.
    let mut b = editor(&temp_dir("keep_b"));
    b.open_scene(&kept);
    assert_eq!(b.weather.snow, 0.8);
    assert_eq!(
        b.project.path, None,
        "it was never saved, so Ctrl+S asks where"
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_scene_saved_before_the_player_had_a_start_still_plays_from_the_camera() {
    let (da, db) = (temp_dir("old_player_a"), temp_dir("old_player_b"));
    let a = editor(&da);
    let mut file = a.scene_file(None).unwrap();
    assert!(file.get("player/player.json").is_some());
    file.entries.retain(|k, _| !k.starts_with("player/"));
    let mut b = editor(&db);
    let problems = b.load_scene_file(&file);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(b.play.player.from_camera);
    for d in [da, db] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn new_scene_starts_fresh() {
    let d = temp_dir("new");
    let mut a = editor(&d);
    let fresh = editor(&temp_dir("new_fresh"));
    a.weather.rain = 1.0;
    a.terrain.set(1, 1, 99.0);
    let id = a.models.doc.list.add(tf_model::Model::new(
        "Box",
        tf_model::Primitive::Cube { size: 1.0 }.build(),
    ));
    a.texpaint
        .doc
        .projects
        .insert(id, tf_paint::Project::new(64));
    a.project.path = Some(d.join("old.tfscene"));
    a.play.player.from_camera = true;
    a.play.player.settings.walker.height = 3.0;
    a.new_scene();
    assert_eq!(
        a.play.player,
        crate::player::PlayerDoc::default(),
        "a new scene's player starts at its spot with every value as new"
    );
    assert!(a.texpaint.doc.projects.is_empty(), "painting");
    assert_eq!(a.weather, fresh.weather);
    assert_eq!(a.terrain, fresh.terrain);
    assert!(a.models.doc.list.models.is_empty());
    assert_eq!(a.project.path, None);
    assert_eq!(a.save_state(), SaveState::Saved);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_big_terrain_saves_and_opens_quickly() {
    let d = temp_dir("big");
    let mut a = editor(&d);
    a.terrain = crate::app::hilly_terrain(1025);
    a.paint = tf_terrain::PaintLayers::for_heightmap(&a.terrain);
    a.paint.auto_paint(&a.terrain);
    let t = std::time::Instant::now();
    let bytes = a.scene_file(None).unwrap().to_bytes();
    let save = t.elapsed();
    let t = std::time::Instant::now();
    let file = SceneFile::from_bytes(&bytes).unwrap();
    let mut b = editor(&temp_dir("big_b"));
    assert!(b.load_scene_file(&file).is_empty());
    let open = t.elapsed();
    assert_eq!(b.terrain, a.terrain);
    eprintln!(
        "1025 x 1025 terrain: {:.1} MB, save {save:?}, open {open:?}",
        bytes.len() as f64 / 1e6
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_2049_terrain_saves_and_opens() {
    let (da, db) = (temp_dir("big_a"), temp_dir("big_b"));
    let mut a = editor(&da);
    let mut h = tf_terrain::Heightmap::flat(2049, 2049, 1.0);
    h.set(1500, 700, 42.0);
    a.paint = tf_terrain::PaintLayers::for_heightmap(&h);
    a.terrain = h;
    a.terrain_changed_shape();
    let path = da.join("Big.tfscene");
    assert!(a.save_scene_to(&path), "{}", a.message);

    let mut b = editor(&db);
    assert!(b.open_scene(&path), "{}", b.message);
    assert!(b.terrain == a.terrain, "heights come back");
    assert!(b.paint == a.paint, "paint comes back");
    assert_eq!(b.terrain_view.grid().count(), 1024);
}

#[test]
fn a_scene_saved_before_layer_ids_opens_with_numbered_layers() {
    let d = temp_dir("old_ids");
    let mut a = editor(&d);
    a.paint
        .add_layer(tf_terrain::PaintLayer::new("Moss", [10, 120, 20]));
    let mut file = a.scene_file(None).unwrap();
    // Take the ids out of grid.json, as an older TerraForge wrote it.
    let grid: serde_json::Value =
        serde_json::from_slice(file.get("terrain/grid.json").unwrap()).unwrap();
    let mut grid = grid.as_object().unwrap().clone();
    assert!(grid.remove("layer_ids").is_some(), "new files save ids");
    file.put(
        "terrain/grid.json",
        serde_json::to_vec(&serde_json::Value::Object(grid)).unwrap(),
    );
    let mut b = editor(&temp_dir("old_ids_b"));
    assert!(b.load_scene_file(&file).is_empty());
    let ids: Vec<u32> = b.paint.layers().iter().map(|l| l.id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5]);
    assert_eq!(b.paint.layers()[4].name, "Moss");
    let _ = std::fs::remove_dir_all(d);
}
