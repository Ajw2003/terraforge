//! Sound in the editor: undo steps, moving with the handles, the sound
//! maker, and a movie's sound. Nothing here opens a sound card.

use super::*;
use crate::layout::LayoutState;
use crate::left_off::LeftOff;
use crate::settings::Settings;
use crate::things::Thing;
use std::sync::atomic::{AtomicU32, Ordering};
use tf_sound::{Channels, Preset, wav_bytes};
use tf_timeline::SoundStrip;

fn temp_dir(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tf_sound_{}_{}_{}",
        name,
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn editor(dir: &Path) -> EditorApp {
    EditorApp::start(
        dir.to_path_buf(),
        Settings::default(),
        LeftOff::default(),
        LayoutState::default(),
        None,
    )
}

/// A one-second tone file on disk.
fn tone_file(dir: &Path, name: &str) -> PathBuf {
    let n = tf_sound::RATE as usize;
    let s: Vec<f32> = (0..n)
        .map(|i| (i as f32 / n as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.5)
        .collect();
    let path = dir.join(name);
    std::fs::write(
        &path,
        wav_bytes(&SoundData::from_mono(&s).frames, Channels::Mono),
    )
    .unwrap();
    path
}

#[test]
fn placing_a_sound_is_one_undo_step_and_picks_it() {
    let dir = temp_dir("place");
    let mut a = editor(&dir);
    let name = a
        .bring_in_sound_file(&tone_file(&dir, "campfire_night.wav"))
        .unwrap();
    let id = a.add_placed_sound(&name);
    let s = a.sound.doc.source(id).unwrap();
    assert_eq!(s.name, "Campfire night");
    assert_eq!(a.active_thing(), Some(Thing::Sound(id)));
    assert!(
        a.history
            .recent()
            .any(|l| l.contains("Placed the sound Campfire night"))
    );
    // Undo takes away the picking step, then the sound.
    a.undo();
    a.undo();
    assert!(a.sound.doc.source(id).is_none());
    a.redo();
    assert!(a.sound.doc.source(id).is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bringing_in_the_same_file_twice_keeps_one_copy() {
    let dir = temp_dir("same");
    let mut a = editor(&dir);
    let path = tone_file(&dir, "rain.wav");
    let one = a.bring_in_sound_file(&path).unwrap();
    let two = a.bring_in_sound_file(&path).unwrap();
    assert_eq!(one, two);
    // A different file with the same name gets its own name.
    let other = dir.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[60] ^= 1;
    std::fs::write(other.join("rain.wav"), bytes).unwrap();
    assert_eq!(
        a.bring_in_sound_file(&other.join("rain.wav")).unwrap(),
        "rain_2.wav"
    );
    // A file that is not sound is turned away with a reason.
    std::fs::write(dir.join("notes.wav"), b"hello").unwrap();
    assert!(a.bring_in_sound_file(&dir.join("notes.wav")).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn moving_a_sound_with_the_handles_is_one_step() {
    let dir = temp_dir("move");
    let mut a = editor(&dir);
    let name = a.bring_in_sound_file(&tone_file(&dir, "drip.wav")).unwrap();
    let id = a.add_placed_sound(&name);
    let start = a.sound.doc.source(id).unwrap().position;
    let before = a.models.doc.clone();
    let drag = a.things_drag_start();
    assert!(drag.sounds.is_some());
    a.apply_things_change(
        &drag,
        &before,
        start,
        crate::gizmo::Change::Move(Vec3::X * 3.0),
    );
    assert_eq!(
        a.sound.doc.source(id).unwrap().position,
        start + Vec3::X * 3.0
    );
    let steps = a.history.recent().count();
    a.finish_things_drag(before, drag, "Moved");
    assert_eq!(a.history.recent().count(), steps + 1);
    // No extra step from the Inspector's change check.
    a.commit_sound_change(&eframe::egui::Context::default());
    assert_eq!(a.history.recent().count(), steps + 1);
    a.undo();
    assert_eq!(a.sound.doc.source(id).unwrap().position, start);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn maker_steps_undo_and_save_to_the_library() {
    let dir = temp_dir("maker");
    let mut a = editor(&dir);
    a.sound_step("Started from the Jump sound", |doc| {
        doc.maker = Preset::Jump.settings();
        doc.maker_name = "jump".into();
    });
    let jump = a.sound.doc.maker.clone();
    a.sound_step("Varied the sound", |doc| {
        doc.maker = tf_sound::maker::vary(&doc.maker, 5);
    });
    assert_ne!(a.sound.doc.maker, jump);
    a.undo();
    assert_eq!(a.sound.doc.maker, jump);

    a.save_maker_sound();
    let wav = dir.join(SOUNDS_DIR).join("jump.wav");
    assert!(wav.exists(), "{}", a.message);
    assert_eq!(a.sound.library.len(), 1);
    assert_eq!(a.sound.library[0].settings.as_ref(), Some(&jump));
    // Saving again keeps the old file, never loses it.
    a.save_maker_sound();
    let replaced = std::fs::read_dir(dir.join(SOUNDS_DIR).join("replaced"))
        .unwrap()
        .count();
    assert_eq!(replaced, 1);
    // A Library sound goes on a placed sound.
    let name = a.library_sound_to_scene("jump.wav").unwrap();
    let id = a.add_placed_sound(&name);
    assert_eq!(a.sound.doc.source(id).unwrap().sound, "jump.wav");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn movie_sound_has_timeline_strips_in_time() {
    let dir = temp_dir("movie");
    let mut a = editor(&dir);
    a.sound.doc.ambience.on = false;
    let name = a.bring_in_sound_file(&tone_file(&dir, "door.wav")).unwrap();
    a.tl.seq.fps = 10;
    a.tl.seq.length = 4.0;
    let mut strip = SoundStrip::new(&name, 2.0, 0.5);
    strip.volume = 1.0;
    a.tl.seq.add_track(
        "Sound",
        TrackKind::Sound {
            strips: vec![strip],
        },
    );
    // Frames 10 to 29: 1.0 s to 3.0 s.
    let s = a.movie_sound(10, 29);
    assert_eq!(s.len(), 2 * tf_sound::RATE as usize);
    let rate = tf_sound::RATE as usize;
    let loud = |from: f32, to: f32| {
        s.frames[(from * rate as f32) as usize..(to * rate as f32) as usize]
            .iter()
            .fold(0.0f32, |m, f| m.max(f[0].abs()))
    };
    assert_eq!(loud(0.0, 0.99), 0.0, "silent before the strip");
    assert!(
        loud(1.0, 1.5) > 0.3,
        "the strip plays at 2.0 s on the Timeline"
    );
    assert_eq!(loud(1.51, 2.0), 0.0, "and stops after 0.5 s");
    // The same movie sound every time.
    assert_eq!(a.movie_sound(10, 29), s);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn weather_sound_follows_the_weather_in_movies() {
    let dir = temp_dir("weather");
    let mut a = editor(&dir);
    a.tl.seq.fps = 10;
    a.tl.seq.length = 2.0;
    a.weather.rain = 0.0;
    a.weather.snow = 0.0;
    a.weather.wind_speed = 0.0;
    a.weather.time_of_day = 12.0;
    let calm = a.movie_sound(0, 9);
    a.weather.rain = 1.0;
    a.weather.wind_speed = 12.0;
    let storm = a.movie_sound(0, 9);
    assert!(storm.peak() > calm.peak(), "rain and wind are louder");
    a.sound.doc.ambience.on = false;
    assert_eq!(
        a.movie_sound(0, 9).peak(),
        0.0,
        "weather sound off is silent"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn water_nearness_comes_from_rivers() {
    let dir = temp_dir("water");
    let mut a = editor(&dir);
    let river = tf_water::River {
        points: vec![
            tf_water::RiverPoint {
                position: Vec2::new(0.0, 0.0),
                width: 4.0,
                surface: 1.0,
            },
            tf_water::RiverPoint {
                position: Vec2::new(40.0, 0.0),
                width: 4.0,
                surface: 1.0,
            },
        ],
        depth: 1.0,
    };
    a.water
        .doc
        .add(WaterShape::River(river), tf_water::WaterLook::default());
    assert_eq!(a.water_nearness(Vec3::new(20.0, 3.0, 1.0)).river, 1.0);
    assert_eq!(a.water_nearness(Vec3::new(20.0, 3.0, 200.0)).river, 0.0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn nice_names_read_well() {
    assert_eq!(nice_name("campfire_night"), "Campfire night");
    assert_eq!(nice_name(""), "Sound");
    assert_eq!(maker_ui::file_stem("Big Splash!"), "big_splash");
}

#[test]
fn exports_carry_every_sound() {
    let dir = temp_dir("export");
    let mut a = editor(&dir);
    let name = a.bring_in_sound_file(&tone_file(&dir, "fire.wav")).unwrap();
    let id = a.add_placed_sound(&name);
    // Unity: every placed sound, all five weather layers and their files.
    let (text, files) = a.unity_sound();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["format"], "terraforge-sound");
    assert_eq!(v["sounds"][0]["id"], id);
    assert_eq!(v["sounds"][0]["file"], "sounds/fire.wav");
    assert_eq!(v["ambience"]["layers"].as_array().unwrap().len(), 5);
    assert!(files.iter().any(|(n, _)| n == "fire.wav"));
    assert!(files.iter().any(|(n, _)| n == "weather_rain.wav"));
    // Godot: the placed sound with its file.
    let (sounds, _) = a.engine_sounds();
    assert_eq!(sounds.len(), 1);
    assert_eq!(sounds[0].file, "fire.wav");
    // glTF: an empty node with the sound's settings in extras.
    let gathered = a.export_scene_model(Default::default());
    let node = gathered
        .scene
        .nodes
        .iter()
        .find(|n| n.name == "Sound: Fire")
        .expect("a node for the sound");
    assert_eq!(
        node.extras.as_ref().unwrap()["terraforgeSound"]["file"],
        "fire.wav"
    );
    let _ = std::fs::remove_dir_all(dir);
}
