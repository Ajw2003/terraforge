//! `timeline.json`: what Unity needs to rebuild a sequence as a Timeline.
//!
//! Format `terraforge-timeline`, version 1. Positions and angles are in
//! TerraForge space, like every TerraForge file; the Unity side flips them
//! (Unity = (-x, y, z), see export-notes.md 0.1a and docs/TIMELINE.md).
//!
//! Every curve key carries its value and its in and out slopes (value per
//! second), worked out from the key's ease, so a Unity `AnimationCurve`
//! with the same keys and tangents plays the same motion exactly. A key
//! whose ease is `hold` needs `outTangent = +Infinity` in Unity.

use crate::channel::{Blend, CameraPose, Channel, Place, Settings, nearest_angle};
use crate::ease::Ease;
use crate::sequence::{Sequence, Target, TrackKind};
use serde_json::{Map, Value, json};

pub const FORMAT: &str = "terraforge-timeline";
pub const VERSION: u32 = 1;
/// Folder next to `timeline.json` that holds the sound files of Sound tracks.
/// Sound tracks are written under "audio"; older readers ignore the key, so
/// the version stays 1.
pub const SOUND_FOLDER: &str = "sounds";

/// What the exporter knows about a target, from the editor.
#[derive(Clone, Debug, Default)]
pub struct TargetInfo {
    /// Shown name ("Practice person").
    pub name: String,
    /// The character's .glb, relative to the export folder, if written.
    pub file: Option<String>,
}

/// One curve: (time, value, ease) per key, value already a plain number.
fn curve(points: &[(f32, f32, Ease)]) -> Value {
    let mut keys = Vec::with_capacity(points.len());
    for (i, &(t, v, ease)) in points.iter().enumerate() {
        // Slope into this key: decided by the ease of the segment before.
        let slope_in = match i.checked_sub(1).map(|p| points[p]) {
            Some((t0, v0, e)) => e
                .slopes()
                .map_or(0.0, |(_, m1)| m1 * (v - v0) / (t - t0).max(1e-6)),
            None => 0.0,
        };
        let slope_out = match points.get(i + 1) {
            Some(&(t1, v1, _)) => ease
                .slopes()
                .map_or(0.0, |(m0, _)| m0 * (v1 - v) / (t1 - t).max(1e-6)),
            None => 0.0,
        };
        keys.push(json!({ "t": t, "v": v, "in": slope_in, "out": slope_out, "ease": ease.id() }));
    }
    Value::Array(keys)
}

/// A named number taken out of a key's value.
type Part<T> = (&'static str, fn(&T) -> f32);

fn curves<T: Blend>(ch: &Channel<T>, parts: &[Part<T>]) -> Value {
    let mut map = Map::new();
    for (name, get) in parts {
        let points: Vec<_> = ch
            .keys
            .iter()
            .map(|k| (k.time, get(&k.value), k.ease))
            .collect();
        map.insert((*name).into(), curve(&points));
    }
    Value::Object(map)
}

const CAMERA_PARTS: [Part<CameraPose>; 6] = [
    ("position.x", |c| c.position.x),
    ("position.y", |c| c.position.y),
    ("position.z", |c| c.position.z),
    ("turn", |c| c.turn),
    ("tilt", |c| c.tilt),
    ("fov", |c| c.fov),
];

const PLACE_PARTS: [Part<Place>; 5] = [
    ("position.x", |p| p.position.x),
    ("position.y", |p| p.position.y),
    ("position.z", |p| p.position.z),
    ("turn", |p| p.turn),
    ("size", |p| p.size),
];

/// Scene settings as one curve per setting. Values that go round (hours,
/// compass angles) are unwrapped along the keys so the curve takes the same
/// short way round as TerraForge; Unity should wrap the result again.
fn settings_curves(ch: &Channel<Settings>) -> (Value, Value) {
    let mut names: Vec<(String, f32)> = Vec::new();
    for k in &ch.keys {
        for s in &k.value.0 {
            if !names.iter().any(|n| n.0 == s.name) {
                names.push((s.name.clone(), s.wrap));
            }
        }
    }
    let mut map = Map::new();
    let mut wraps = Map::new();
    for (name, wrap) in names {
        let mut points: Vec<(f32, f32, Ease)> = Vec::new();
        for k in &ch.keys {
            let Some(mut v) = k.value.get(&name) else {
                continue;
            };
            if wrap > 0.0
                && let Some(prev) = points.last()
            {
                v = nearest_angle(prev.1, v, wrap);
            }
            points.push((k.time, v, k.ease));
        }
        if wrap > 0.0 {
            wraps.insert(name.clone(), json!(wrap));
        }
        map.insert(name, curve(&points));
    }
    (Value::Object(map), Value::Object(wraps))
}

fn target_json(t: &Target, info: &TargetInfo) -> Value {
    let (kind, id) = match t {
        Target::Character(id) => ("character", id),
        Target::Object(id) => ("object", id),
    };
    json!({ "kind": kind, "id": id, "name": info.name })
}

/// Build `timeline.json`. `info` tells the name and file of each target.
pub fn to_json(seq: &Sequence, info: impl Fn(&Target) -> TargetInfo) -> Value {
    let mut cameras = Vec::new();
    let mut places = Vec::new();
    let mut characters = Vec::new();
    let mut settings = Value::Null;
    let mut audio = Vec::new();
    for track in &seq.tracks {
        match &track.kind {
            TrackKind::Camera { keys } => cameras.push(json!({
                "id": track.id,
                "name": track.name,
                "curves": curves(keys, &CAMERA_PARTS),
            })),
            TrackKind::Place { target, keys } => places.push(json!({
                "track": track.id,
                "name": track.name,
                "target": target_json(target, &info(target)),
                "curves": curves(keys, &PLACE_PARTS),
            })),
            TrackKind::Clips { target, strips } => {
                let i = info(target);
                let list: Vec<Value> = strips
                    .iter()
                    .map(|s| {
                        json!({
                            "clip": s.clip,
                            "start": s.start,
                            "duration": s.length,
                            "clip_in": s.clip_in,
                            "speed": s.speed,
                            "loop": s.looping,
                            "ease_in": s.blend_in,
                            "ease_out": s.blend_out,
                        })
                    })
                    .collect();
                characters.push(json!({
                    "track": track.id,
                    "name": track.name,
                    "target": target_json(target, &i),
                    "file": i.file.unwrap_or_default(),
                    "clips": list,
                }));
            }
            TrackKind::Scene { keys } => {
                let (c, wraps) = settings_curves(keys);
                settings =
                    json!({ "track": track.id, "name": track.name, "curves": c, "wrap": wraps });
            }
            // Pose tracks are not sent to Unity yet.
            TrackKind::Pose { .. } => {}
            TrackKind::Sound { strips } => {
                let list: Vec<Value> = strips
                    .iter()
                    .map(|s| {
                        json!({
                            "file": format!("{SOUND_FOLDER}/{}", s.sound),
                            "start": s.start,
                            "duration": s.length,
                            "clip_in": s.trim,
                            "volume": s.volume,
                            "fade_in": s.fade_in,
                            "fade_out": s.fade_out,
                            "loop": s.looping,
                            "from": s.from,
                        })
                    })
                    .collect();
                audio.push(json!({ "track": track.id, "name": track.name, "clips": list }));
            }
        }
    }
    let shots: Vec<Value> = seq
        .shots()
        .into_iter()
        .map(|(camera, start, end)| json!({ "camera": camera, "start": start, "end": end }))
        .collect();
    json!({
        "format": FORMAT,
        "version": VERSION,
        "name": seq.name,
        "length": seq.length,
        "fps": seq.fps,
        "cameras": cameras,
        "shots": shots,
        "objects": places,
        "characters": characters,
        "settings": settings,
        "audio": audio,
    })
}
