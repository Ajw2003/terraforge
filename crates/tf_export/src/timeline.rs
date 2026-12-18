//! Turning a timeline [`Sequence`] into one [`Animation`] of the scene.
//!
//! The animation is sampled once per frame of the sequence (its `fps`), so
//! every ease, clip strip, cross-fade and loop plays back exactly as the
//! editor shows it at each frame. Keys that a straight line between their
//! neighbours already gives are then dropped, so slow, simple moves stay
//! small in the file.
//!
//! What moves:
//! - every camera track's camera node (position and rotation);
//! - a "shot camera" node that follows the camera cuts, jumping at each cut,
//!   so one camera plays the whole film;
//! - every node a place track moves (placed objects and characters);
//! - every bone of every character that has clip strips or a Pose track.
//!
//! glTF cannot animate a camera's field of view without an extension, so the
//! field of view per frame, the cuts and the weather curves go in the
//! animation's `extras.terraforge` (see docs/EXPORT-SCENE.md).

use crate::character::CharacterNodes;
use crate::scene::{Animation, Channel, Interpolation, NodeId, Scene, Transform, Values};
use glam::{Quat, Vec3};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use tf_anim::{Character, Pose};
use tf_timeline::{CameraPose, Place, Sequence, Target, TrackKind};

/// Seconds before a cut where the shot camera still shows the old camera.
/// Bigger than `tf_timeline`'s `SAME_TIME`, smaller than one frame.
pub const CUT_GAP: f32 = 1e-3;

/// The same limits the 3D view uses for a camera key.
pub const MAX_TILT_DEGREES: f32 = 88.8;
pub const FOV_RANGE: (f32, f32) = (5.0, 120.0);

/// A character the timeline can pose.
pub struct CharacterTarget<'a> {
    /// How the timeline names it (`Target::Character(0)` for the one open).
    pub target: Target,
    pub character: &'a Character,
    /// The pose clips are laid over (the pose being edited, or the rest pose).
    pub base: Pose,
    pub nodes: &'a CharacterNodes,
}

/// Which scene nodes the timeline moves.
pub struct BakeTargets<'a> {
    /// Camera track id and the camera node it moves.
    pub cameras: Vec<(u32, NodeId)>,
    /// The node that follows the camera cuts, if wanted.
    pub shot_camera: Option<NodeId>,
    pub characters: Vec<CharacterTarget<'a>>,
}

/// A camera node's transform for a camera key: at `position`, turned by
/// `turn` about +Y, then tilted by `tilt` about its own X. A turn of 0 and a
/// tilt of 0 look along -Z, as in the editor and in glTF.
pub fn camera_transform(pose: &CameraPose) -> Transform {
    let tilt = pose.tilt.clamp(-MAX_TILT_DEGREES, MAX_TILT_DEGREES);
    Transform {
        translation: pose.position,
        rotation: Quat::from_rotation_y(pose.turn.to_radians())
            * Quat::from_rotation_x(tilt.to_radians()),
        scale: Vec3::ONE,
    }
}

/// A camera key's field of view, kept to what the editor allows.
pub fn camera_fov(pose: &CameraPose) -> f32 {
    pose.fov.clamp(FOV_RANGE.0, FOV_RANGE.1)
}

/// Bake `seq` into one animation named after it. `place` says which node a
/// place track moves and that node's transform for a place (None skips
/// it). Camera nodes and the shot camera are also set to where they are at
/// the start, so the file opens on the first frame.
pub fn bake(
    scene: &mut Scene,
    seq: &Sequence,
    targets: &BakeTargets,
    place: impl Fn(&Target, &Place) -> Option<(NodeId, Transform)>,
) -> Animation {
    let clip_length = |target: &Target, name: &str| {
        targets
            .characters
            .iter()
            .find(|c| c.target == *target)
            .and_then(|c| tf_timeline::pose::clip_length(c.character, name))
    };
    let frames = frame_times(seq);
    let shots = seq.shots();
    let cuts: Vec<f32> = shots.iter().skip(1).map(|s| s.1).collect();

    // ---- Sample every frame ----
    // (node, 0 move / 1 turn / 2 size) -> (times, values)
    type Samples = (Vec<f32>, Vec<[f32; 4]>);
    let mut tracks: BTreeMap<(usize, u8), Samples> = BTreeMap::new();
    let mut push = |node: NodeId, t: f32, tr: &Transform| {
        let r = tr.rotation.normalize();
        for (kind, v) in [
            (
                0u8,
                [tr.translation.x, tr.translation.y, tr.translation.z, 0.0],
            ),
            (1, [r.x, r.y, r.z, r.w]),
            (2, [tr.scale.x, tr.scale.y, tr.scale.z, 0.0]),
        ] {
            let e = tracks.entry((node.0, kind)).or_default();
            e.0.push(t);
            e.1.push(v);
        }
    };
    let mut fov: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
    let mut settings: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut wraps: BTreeMap<String, f32> = BTreeMap::new();
    let mut start_camera: BTreeMap<usize, CameraPose> = BTreeMap::new();
    for (frame, &t) in frames.iter().enumerate() {
        let sample = seq.sample(t, clip_length);
        for &(track, node) in &targets.cameras {
            if let Some((_, pose)) = sample.cameras.iter().find(|c| c.0 == track) {
                push(node, t, &camera_transform(pose));
                fov.entry(node.0)
                    .or_default()
                    .push(round3(camera_fov(pose)));
                start_camera.entry(node.0).or_insert(*pose);
            }
        }
        for (target, p) in &sample.places {
            if let Some((node, tr)) = place(target, p) {
                push(node, t, &tr);
            }
        }
        for c in &targets.characters {
            let playing = sample
                .clips
                .iter()
                .find(|(x, _)| *x == c.target)
                .map(|(_, list)| list.as_slice())
                .unwrap_or(&[]);
            if seq.track_for(&c.target, true).is_none() && seq.pose_track_for(&c.target).is_none() {
                continue;
            }
            // A Pose track's key is the base the clips are laid over.
            let keyed = sample
                .poses
                .iter()
                .find(|(x, _)| *x == c.target)
                .zip(c.character.skeleton.as_ref())
                .map(|((_, key), skel)| key.apply(skel, &c.base).0);
            let base = keyed.as_ref().unwrap_or(&c.base);
            if let Some(pose) = tf_timeline::pose::character_pose(c.character, base, playing) {
                for (i, local) in pose.local.iter().enumerate() {
                    if let Some(&node) = c.nodes.bones.get(i) {
                        push(node, t, local);
                    }
                }
            }
        }
        if let Some(s) = &sample.settings {
            for setting in &s.0 {
                let list = settings.entry(setting.name.clone()).or_default();
                // A setting keyed only later holds its first value before.
                while list.len() < frame {
                    list.push(Value::Null);
                }
                list.push(json!(round3(setting.value)));
                if setting.wrap > 0.0 {
                    wraps.insert(setting.name.clone(), setting.wrap);
                }
            }
        }
    }

    // ---- The shot camera: frames, plus a jump at each cut ----
    let mut shot_info = Vec::new();
    if let Some(node) = targets.shot_camera {
        let camera_at = |id: u32, t: f32| match seq.track(id).map(|tr| &tr.kind) {
            Some(TrackKind::Camera { keys }) => keys.sample(t),
            _ => None,
        };
        let shot_at = |t: f32| {
            shots
                .iter()
                .rev()
                .find(|s| s.1 <= t)
                .or(shots.first())
                .map(|s| s.0)
        };
        let mut times: Vec<f32> = frames
            .iter()
            .copied()
            .filter(|t| !cuts.iter().any(|c| *t > c - CUT_GAP && *t < *c))
            .collect();
        for &c in &cuts {
            if c - CUT_GAP > 0.0 {
                times.push(c - CUT_GAP);
            }
            times.push(c);
        }
        times.sort_by(f32::total_cmp);
        times.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        let mut fovs = Vec::new();
        for &t in &times {
            // Just before a cut, still the camera before it.
            let looking = if cuts.iter().any(|c| (t - (c - CUT_GAP)).abs() < 1e-6) {
                shot_at(t - CUT_GAP)
            } else {
                shot_at(t)
            };
            if let Some(pose) = looking.and_then(|id| camera_at(id, t)) {
                push(node, t, &camera_transform(&pose));
                start_camera.entry(node.0).or_insert(pose);
            }
        }
        for &t in &frames {
            if let Some(pose) = shot_at(t).and_then(|id| camera_at(id, t)) {
                fovs.push(round3(camera_fov(&pose)));
            }
        }
        if fovs.len() == frames.len() {
            fov.insert(node.0, fovs);
        }
        let camera_nodes: BTreeMap<u32, NodeId> = targets.cameras.iter().copied().collect();
        for (camera, start, end) in &shots {
            let mut s = json!({
                "camera": seq.track(*camera).map(|t| t.name.clone()).unwrap_or_default(),
                "start": start,
                "end": end,
            });
            if let Some(n) = camera_nodes.get(camera) {
                s["node"] = json!(n.0);
            }
            shot_info.push(s);
        }
    }

    // Cameras open on their first frame.
    for (node, pose) in &start_camera {
        let n = scene.node_mut(NodeId(*node));
        n.transform = camera_transform(pose);
        if let Some(c) = &mut n.camera {
            c.fov_degrees = camera_fov(pose);
        }
    }

    // ---- Channels, with the keys a straight line gives dropped ----
    let mut channels = Vec::new();
    for ((node, kind), (times, values)) in tracks {
        let at_rest = scene.nodes[node].transform;
        let channel = match kind {
            0 => {
                let v: Vec<Vec3> = values.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect();
                let keep = reduce(
                    &times,
                    &v,
                    |a, b, t| a.lerp(*b, t),
                    |a, b| a.distance(*b),
                    1e-4,
                );
                trim(
                    NodeId(node),
                    &times,
                    &v,
                    &keep,
                    |x| *x == at_rest.translation,
                    Values::Translation,
                )
            }
            1 => {
                let q = continuous(values.iter().map(|v| Quat::from_array(*v)).collect());
                let keep = reduce(
                    &times,
                    &q,
                    |a, b, t| a.slerp(*b, t),
                    |a, b| a.angle_between(*b),
                    2e-4,
                );
                trim(
                    NodeId(node),
                    &times,
                    &q,
                    &keep,
                    |x| x.angle_between(at_rest.rotation) < 1e-5,
                    Values::Rotation,
                )
            }
            _ => {
                let v: Vec<Vec3> = values.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect();
                let keep = reduce(
                    &times,
                    &v,
                    |a, b, t| a.lerp(*b, t),
                    |a, b| a.distance(*b),
                    1e-4,
                );
                trim(
                    NodeId(node),
                    &times,
                    &v,
                    &keep,
                    |x| x.distance(at_rest.scale) < 1e-6,
                    Values::Scale,
                )
            }
        };
        channels.extend(channel);
    }

    // ---- What glTF has no place for ----
    let mut extra = Map::new();
    extra.insert("fps".into(), json!(seq.fps.max(1)));
    extra.insert("length".into(), json!(seq.length));
    extra.insert("frames".into(), json!(frames.len()));
    if !shot_info.is_empty() {
        extra.insert("shots".into(), Value::Array(shot_info));
    }
    if !fov.is_empty() {
        let list: Vec<Value> = fov
            .into_iter()
            .map(|(node, degrees)| json!({ "node": node, "degrees": degrees }))
            .collect();
        extra.insert("fov".into(), Value::Array(list));
    }
    if !settings.is_empty() {
        for list in settings.values_mut() {
            // Fill the gaps before a setting's first key with that key.
            if let Some(first) = list.iter().find(|v| !v.is_null()).cloned() {
                for v in list.iter_mut() {
                    if v.is_null() {
                        *v = first.clone();
                    } else {
                        break;
                    }
                }
            }
        }
        extra.insert("settings".into(), json!(settings));
        if !wraps.is_empty() {
            extra.insert("settings_wrap".into(), json!(wraps));
        }
    }
    Animation {
        name: seq.name.clone(),
        channels,
        extras: Some(json!({ "terraforge": extra })),
    }
}

/// Times of every frame from 0 to the sequence's length, rising.
pub fn frame_times(seq: &Sequence) -> Vec<f32> {
    let mut out: Vec<f32> = (0..seq.frame_count())
        .map(|f| seq.frame_time(f).min(seq.length.max(0.0)))
        .collect();
    out.dedup_by(|a, b| *a <= *b);
    if out.is_empty() {
        out.push(0.0);
    }
    out
}

/// Quaternions flipped where needed so each is on the same side as the one
/// before, so playback never turns the long way round.
pub fn continuous(mut q: Vec<Quat>) -> Vec<Quat> {
    for i in 1..q.len() {
        if q[i].dot(q[i - 1]) < 0.0 {
            q[i] = -q[i];
        }
    }
    q
}

/// Indexes of the keys to keep: the first, the last, and every key a
/// straight line between its kept neighbours does not give to within
/// `tolerance`. A stretch is never longer than 256 keys, to keep this quick.
fn reduce<T>(
    times: &[f32],
    values: &[T],
    lerp: impl Fn(&T, &T, f32) -> T,
    distance: impl Fn(&T, &T) -> f32,
    tolerance: f32,
) -> Vec<usize> {
    let n = values.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let mut keep = vec![0];
    let mut anchor = 0;
    for next in 2..n {
        let span = times[next] - times[anchor];
        let fits = next - anchor <= 256
            && span > 0.0
            && (anchor + 1..next).all(|k| {
                let t = (times[k] - times[anchor]) / span;
                distance(&lerp(&values[anchor], &values[next], t), &values[k]) <= tolerance
            });
        if !fits {
            keep.push(next - 1);
            anchor = next - 1;
        }
    }
    keep.push(n - 1);
    keep
}

/// The kept keys as a channel. A channel whose values never change and
/// already match the node at rest is left out.
fn trim<T: Copy + PartialEq>(
    node: NodeId,
    times: &[f32],
    values: &[T],
    keep: &[usize],
    matches_rest: impl Fn(&T) -> bool,
    wrap: impl Fn(Vec<T>) -> Values,
) -> Option<Channel> {
    let first = *values.first()?;
    let constant = keep.len() <= 2 && values.iter().all(|v| *v == first);
    if constant && matches_rest(&first) {
        return None;
    }
    let (times, values): (Vec<f32>, Vec<T>) = if constant {
        (vec![times[0]], vec![first])
    } else {
        keep.iter().map(|&i| (times[i], values[i])).unzip()
    };
    Some(Channel {
        node,
        times,
        values: wrap(values),
        interpolation: Interpolation::Linear,
    })
}

fn round3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}
