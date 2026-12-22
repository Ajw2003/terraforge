use std::sync::Arc;

use tf_core::glam::Vec3;
use tf_weather::{WeatherSettings, WeatherState};

use crate::ambience::{self, Layer, WaterNearness};
use crate::maker::{self, Preset, Slider};
use crate::*;

fn tone(seconds: f32, freq: f32) -> SoundData {
    let n = (seconds * RATE as f32) as usize;
    SoundData::from_mono(
        &(0..n)
            .map(|i| (i as f32 / RATE as f32 * freq * std::f32::consts::TAU).sin() * 0.5)
            .collect::<Vec<_>>(),
    )
}

// ---- Files

#[test]
fn wav_round_trip_keeps_the_sound() {
    let s = tone(0.1, 440.0);
    let bytes = wav_bytes(&s.frames, Channels::Stereo);
    let back = decode(&bytes, Some("wav")).unwrap();
    assert_eq!(back.len(), s.len());
    for (a, b) in s.frames.iter().zip(&back.frames) {
        assert!((a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3);
    }
}

#[test]
fn mono_wav_plays_in_both_ears() {
    let s = tone(0.05, 300.0);
    let back = decode(&wav_bytes(&s.frames, Channels::Mono), None).unwrap();
    assert!(back.frames.iter().all(|f| (f[0] - f[1]).abs() < 1e-6));
    assert!(back.peak() > 0.4);
}

fn check_tone_file(bytes: &[u8], ext: &str) {
    let s = decode(bytes, Some(ext)).unwrap_or_else(|e| panic!("{ext}: {e}"));
    // 0.25 s at 44.1 kHz, turned into 48 kHz (encoders may pad a little).
    let secs = s.seconds();
    assert!((0.24..0.32).contains(&secs), "{ext}: {secs} s");
    // The test files are a sine at ffmpeg's usual 1/8 loudness.
    assert!(s.peak() > 0.1, "{ext}: too quiet ({})", s.peak());
}

#[test]
fn reads_ogg_flac_and_mp3() {
    check_tone_file(include_bytes!("../tests/data/tone.ogg"), "ogg");
    check_tone_file(include_bytes!("../tests/data/tone.flac"), "flac");
    check_tone_file(include_bytes!("../tests/data/tone.mp3"), "mp3");
}

#[test]
fn a_file_that_is_not_sound_says_so() {
    let e = decode(b"hello, not a sound", None).unwrap_err();
    assert!(e.contains("not a sound file"), "{e}");
}

#[test]
fn resample_keeps_length_in_seconds() {
    let frames = vec![[0.5f32, -0.5]; 44_100];
    let out = data::resample(&frames, 44_100);
    assert_eq!(out.len(), 48_000);
    assert!(out.iter().all(|f| (f[0] - 0.5).abs() < 1e-6));
}

// ---- Space

#[test]
fn falloff_is_full_near_and_silent_far() {
    let f = Falloff {
        near: 2.0,
        far: 12.0,
    };
    assert_eq!(f.gain(0.0), 1.0);
    assert_eq!(f.gain(2.0), 1.0);
    assert!((f.gain(7.0) - 0.25).abs() < 1e-6);
    assert_eq!(f.gain(12.0), 0.0);
    assert_eq!(f.gain(100.0), 0.0);
    let curve = f.curve(5);
    assert_eq!(curve.first().unwrap(), &(0.0, 1.0));
    assert_eq!(curve.last().unwrap().1, 0.0);
}

#[test]
fn turning_does_not_change_loudness() {
    let f = Falloff {
        near: 50.0,
        far: 100.0,
    };
    for deg in (0..360).step_by(15) {
        let a = (deg as f32).to_radians();
        let pos = Vec3::new(a.cos() * 5.0, 0.0, a.sin() * 5.0);
        let g = ear_gains(Place::At(pos, f), &Listener::default());
        let power = g[0] * g[0] + g[1] * g[1];
        assert!((power - 2.0).abs() < 1e-4, "{deg}: {power}");
    }
    // Right of the listener is louder in the right ear.
    let g = ear_gains(Place::At(Vec3::X * 5.0, f), &Listener::default());
    assert!(g[1] > g[0]);
    assert_eq!(
        ear_gains(Place::Everywhere, &Listener::default()),
        [1.0, 1.0]
    );
}

// ---- Mixer

#[test]
fn mixer_adds_voices_and_limiter_keeps_peaks_under_one() {
    let loud = Arc::new(SoundData::new(vec![[0.9, 0.9]; 4800]));
    let mut m = Mixer::new();
    for _ in 0..4 {
        m.play(loud.clone(), Play::looped(Place::Everywhere));
    }
    let mut out = vec![[0.0; 2]; 4800];
    m.mix(&mut out);
    assert!(out.iter().all(|f| f[0] < 1.0 && f[1] < 1.0));
    assert!(out[100][0] > 0.9);

    // Quiet sounds add up exactly.
    let quiet = Arc::new(SoundData::new(vec![[0.1, 0.1]; 100]));
    let mut m = Mixer::new();
    m.play(quiet.clone(), Play::once(Place::Everywhere));
    m.play(quiet, Play::once(Place::Everywhere));
    let mut out = vec![[0.0; 2]; 200];
    m.mix(&mut out);
    assert!((out[50][0] - 0.2).abs() < 1e-6);
    assert_eq!(out[150], [0.0, 0.0]);
    assert_eq!(m.count(), 0, "finished one-shot sounds are removed");
}

#[test]
fn master_volume_and_stop_fade() {
    let s = Arc::new(SoundData::new(vec![[0.5, 0.5]; 48_000]));
    let mut m = Mixer::new();
    m.master = 0.5;
    let id = m.play(s, Play::looped(Place::Everywhere));
    let mut out = vec![[0.0; 2]; 10];
    m.mix(&mut out);
    assert!((out[5][0] - 0.25).abs() < 1e-6);
    m.stop(id, 0.01);
    let mut out = vec![[0.0; 2]; 1000];
    m.mix(&mut out);
    assert_eq!(out[999], [0.0, 0.0]);
    assert!(!m.is_playing(id));
}

#[test]
fn delay_trim_length_and_fades() {
    // A ramp so we can see which part plays.
    let ramp = Arc::new(SoundData::new(
        (0..48_000).map(|i| [i as f32 / 48_000.0; 2]).collect(),
    ));
    let mut m = Mixer::new();
    m.play(
        ramp,
        Play {
            delay: 0.5,
            trim: 0.25,
            length: Some(0.1),
            fade_in: 0.0,
            fade_out: 0.0,
            ..Play::once(Place::Everywhere)
        },
    );
    let mut out = vec![[0.0; 2]; 48_000];
    m.mix(&mut out);
    assert_eq!(out[23_999], [0.0, 0.0]);
    assert!((out[24_000][0] - 0.25).abs() < 1e-3);
    assert!(out[24_000 + 4_799][0] > 0.0);
    assert_eq!(out[24_000 + 4_800], [0.0, 0.0]);
}

#[test]
fn render_is_the_same_every_time() {
    let make = || {
        let mut m = Mixer::new();
        m.play(
            Arc::new(ambience::make_loop(Layer::Wind)),
            Play::looped(Place::Everywhere),
        );
        render(m, 0.5, |t, mixer| {
            mixer.listener = Listener::looking(Vec3::new(t, 0.0, 0.0), Vec3::Z);
        })
    };
    let a = make();
    let b = make();
    assert_eq!(a.len(), 24_000);
    assert_eq!(
        wav_bytes(&a.frames, Channels::Stereo),
        wav_bytes(&b.frames, Channels::Stereo)
    );
}

// ---- Weather sound

fn state(f: impl FnOnce(&mut WeatherSettings)) -> WeatherState {
    let mut s = WeatherSettings::default();
    f(&mut s);
    WeatherState::compute(&s, 0.0)
}

#[test]
fn each_layer_is_silent_when_its_weather_is_absent() {
    let calm_day = state(|s| {
        s.rain = 0.0;
        s.snow = 0.0;
        s.wind_speed = 0.0;
        s.gusts = 0.0;
        s.time_of_day = 12.0;
    });
    let l = ambience::levels(&calm_day, WaterNearness::default());
    assert_eq!(l.get(Layer::Rain), 0.0);
    assert_eq!(l.get(Layer::Wind), 0.0);
    assert_eq!(l.get(Layer::Water), 0.0);
    assert!(l.get(Layer::Birds) > 0.5);
    assert!(l.get(Layer::Insects) < 0.05);

    let night = state(|s| {
        s.rain = 0.0;
        s.snow = 0.0;
        s.wind_speed = 0.0;
        s.time_of_day = 0.0;
    });
    let l = ambience::levels(&night, WaterNearness::default());
    assert!(l.get(Layer::Insects) > 0.5);
    assert!(l.get(Layer::Birds) < 0.05);

    let rain = state(|s| {
        s.rain = 1.0;
        s.snow = 0.0;
    });
    let snow = state(|s| {
        s.rain = 1.0;
        s.snow = 1.0;
    });
    let r = ambience::levels(&rain, WaterNearness::default()).get(Layer::Rain);
    let sn = ambience::levels(&snow, WaterNearness::default()).get(Layer::Rain);
    assert!(r > 0.8 && sn < r * 0.2, "rain {r}, rain in snow {sn}");

    let river = ambience::levels(
        &calm_day,
        WaterNearness {
            river: ambience::nearness(0.0),
            lake: 0.0,
        },
    );
    assert_eq!(river.get(Layer::Water), 1.0);
    assert_eq!(ambience::nearness(ambience::WATER_REACH + 1.0), 0.0);
}

#[test]
fn weather_sound_off_is_silent() {
    let mut a = AmbienceSettings::default();
    let levels = Levels([1.0; 5]);
    assert!(a.gains(&levels).0.iter().all(|&g| g > 0.0));
    a.on = false;
    assert!(a.gains(&levels).0.iter().all(|&g| g == 0.0));
    assert_eq!(a.summary(&levels), "Off");
}

#[test]
fn weather_loops_join_without_a_click() {
    for layer in Layer::ALL {
        let s = ambience::make_loop(layer);
        assert!(s.peak() > 0.02, "{layer:?} is silent");
        assert!(s.peak() < 1.0, "{layer:?} clips");
        // The jump from the last frame back to the first is no bigger than
        // the biggest step inside the loop.
        let biggest = s
            .frames
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs()))
            .fold(0.0f32, f32::max);
        let first = s.frames[0];
        let last = *s.frames.last().unwrap();
        let join = (first[0] - last[0]).abs().max((first[1] - last[1]).abs());
        assert!(
            join <= biggest * 1.01,
            "{layer:?}: join {join}, biggest step {biggest}"
        );
        assert_eq!(s, ambience::make_loop(layer), "{layer:?} is not repeatable");
    }
}

// ---- Sound maker

#[test]
fn every_preset_makes_a_sound_that_does_not_clip() {
    for p in Preset::ALL {
        let st = p.settings();
        let s = maker::make(&st);
        let want = st.start + st.hold + st.fade;
        assert!(
            (s.seconds() - want.max(0.01)).abs() < 0.01,
            "{p:?}: {} s",
            s.seconds()
        );
        assert!(s.peak() > 0.3, "{p:?} is too quiet");
        assert!(s.peak() <= 1.0, "{p:?} clips");
        // No click at either end.
        assert!(s.frames[0][0].abs() < 0.01 && s.frames.last().unwrap()[0].abs() < 0.01);
    }
}

#[test]
fn same_settings_make_the_same_bytes() {
    for p in Preset::ALL {
        let a = wav_bytes(&maker::make(&p.settings()).frames, Channels::Mono);
        let b = wav_bytes(&maker::make(&p.settings()).frames, Channels::Mono);
        assert_eq!(a, b, "{p:?}");
    }
}

#[test]
fn randomise_and_vary_stay_in_range_and_repeat() {
    for p in Preset::ALL {
        for seed in 0..20 {
            let r = maker::randomise(p, seed);
            let v = maker::vary(&r, seed + 99);
            for s in [&r, &v] {
                for slider in Slider::ALL {
                    let (a, b) = slider.range();
                    let x = slider.get(s);
                    assert!((a..=b).contains(&x), "{p:?} {slider:?} = {x}");
                }
                assert!(maker::make(s).peak() <= 1.0);
            }
            assert_eq!(r, maker::randomise(p, seed));
            assert_eq!(v, maker::vary(&r, seed + 99));
            assert_ne!(v, r);
        }
    }
}

#[test]
fn maker_settings_save_and_open() {
    let s = maker::randomise(Preset::Splash, 7);
    let json = serde_json::to_string(&s).unwrap();
    let back: MakerSettings = serde_json::from_str(&json).unwrap();
    assert_eq!(s, back);
    // Older files with fewer fields still open.
    let old: MakerSettings = serde_json::from_str(r#"{"pitch": 500.0}"#).unwrap();
    assert_eq!(old.pitch, 500.0);
}

// ---- Scene

#[test]
fn scene_sound_saves_and_opens() {
    let mut s = SceneSound::default();
    let id = s.add(SoundSource {
        name: "Campfire".into(),
        sound: "fire.wav".into(),
        position: Vec3::new(1.0, 2.0, 3.0),
        ..Default::default()
    });
    assert_eq!(s.add(SoundSource::default()), id + 1);
    s.ambience.rain.own_sound = Some("my_rain.ogg".into());
    let back: SceneSound = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(back, s);
    assert_eq!(
        back.used_sounds(),
        vec!["fire.wav".to_string(), "my_rain.ogg".to_string()]
    );
}

#[test]
fn store_reads_each_file_once_and_names_do_not_clash() {
    let mut store = SoundStore::default();
    let bytes = wav_bytes(&tone(0.05, 500.0).frames, Channels::Mono);
    store.insert("beep.wav", bytes);
    assert_eq!(store.free_name("beep.wav"), "beep_2.wav");
    assert_eq!(store.free_name("new.wav"), "new.wav");
    let a = store.sound("beep.wav").unwrap();
    let b = store.sound("beep.wav").unwrap();
    assert!(Arc::ptr_eq(&a, &b));
    assert!(store.sound("missing.wav").is_err());
}

#[test]
fn pitch_plays_faster_and_between_frames() {
    let ramp = Arc::new(SoundData::new(
        (0..100).map(|i| [i as f32 / 100.0; 2]).collect(),
    ));
    let mut m = Mixer::new();
    let id = m.play(
        ramp.clone(),
        Play {
            pitch: 2.0,
            ..Play::once(Place::Everywhere)
        },
    );
    let mut out = vec![[0.0f32; 2]; 60];
    m.mix(&mut out);
    // Twice as fast: every other frame, and done in half the frames.
    assert!((out[3][0] - 0.06).abs() < 1e-3, "{}", out[3][0]);
    assert!(!m.is_playing(id));
    let id = m.play(ramp, Play::once(Place::Everywhere));
    m.set_pitch(id, 0.5);
    let mut out = vec![[0.0f32; 2]; 4];
    m.mix(&mut out);
    // Half as fast: halfway between frames 1 and 2.
    assert!((out[3][0] - 0.015).abs() < 1e-3, "{}", out[3][0]);
}
