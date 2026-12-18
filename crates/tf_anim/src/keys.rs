//! Editing keys: what the dope sheet and the curve editor do.
//!
//! The dope sheet shows one row per bone with a diamond at each key time; a
//! diamond stands for every part (position, turn, size) keyed at that time.
//! [`KeySel`] picks such a diamond. The curve editor shows each number of a
//! bone (for example "Left upper arm, turn around X") as a line over time;
//! [`Channel`] picks one. Turns are shown and edited as angles in degrees,
//! though clips keep them as quaternions.
//!
//! Every function takes `layer`: None for the clip's own tracks, or the
//! index of one of its layers.

use crate::clip::{Clip, Interpolation, Key, Track};
use crate::pose::Pose;
use crate::skeleton::Skeleton;
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Keys closer than this (seconds) are the same key.
pub const SAME_TIME: f32 = 1e-4;

/// One diamond in the dope sheet: the keys of `bone` at `time`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeySel {
    pub bone: String,
    pub time: f32,
}

impl KeySel {
    pub fn new(bone: &str, time: f32) -> Self {
        Self {
            bone: bone.into(),
            time,
        }
    }

    fn matches(&self, track: &Track, time: f32) -> bool {
        self.bone == track.bone && (self.time - time).abs() < SAME_TIME
    }
}

/// The tracks of the clip itself or of one of its layers.
pub fn tracks(clip: &Clip, layer: Option<usize>) -> &[Track] {
    match layer {
        None => &clip.tracks,
        Some(i) => clip.layers.get(i).map_or(&[], |l| &l.tracks),
    }
}

pub fn tracks_mut(clip: &mut Clip, layer: Option<usize>) -> Option<&mut Vec<Track>> {
    match layer {
        None => Some(&mut clip.tracks),
        Some(i) => clip.layers.get_mut(i).map(|l| &mut l.tracks),
    }
}

fn track_mut<'a>(tracks: &'a mut Vec<Track>, bone: &str) -> &'a mut Track {
    if let Some(i) = tracks.iter().position(|t| t.bone == bone) {
        &mut tracks[i]
    } else {
        tracks.push(Track::new(bone));
        tracks.last_mut().expect("just pushed")
    }
}

/// Put a key in a sorted list, replacing the value of a key at the same
/// time (and keeping that key's shape).
pub fn insert<T>(keys: &mut Vec<Key<T>>, key: Key<T>) {
    if let Some(k) = keys
        .iter_mut()
        .find(|k| (k.time - key.time).abs() < SAME_TIME)
    {
        k.value = key.value;
        if key.shape.is_some() {
            k.shape = key.shape;
        }
        return;
    }
    let at = keys.partition_point(|k| k.time < key.time);
    keys.insert(at, key);
}

fn take_at<T>(keys: &mut Vec<Key<T>>, time: f32) -> Option<Key<T>> {
    let i = keys
        .iter()
        .position(|k| (k.time - time).abs() < SAME_TIME)?;
    Some(keys.remove(i))
}

/// Every key time per bone, for drawing the dope sheet rows.
pub fn rows(clip: &Clip, layer: Option<usize>) -> Vec<(String, Vec<f32>)> {
    tracks(clip, layer)
        .iter()
        .filter(|t| !t.is_empty())
        .map(|t| (t.bone.clone(), t.key_times()))
        .collect()
}

/// F5 in Eden's keymap: make room for `dt` seconds after `at`. Every key
/// later than `at`, in the clip and all its layers, moves `dt` later, and
/// the clip grows by `dt`.
pub fn insert_time(clip: &mut Clip, at: f32, dt: f32) {
    let later = |t: &mut f32| {
        if *t > at + SAME_TIME {
            *t += dt;
        }
    };
    for track in all_tracks_mut(clip) {
        track
            .translation
            .iter_mut()
            .for_each(|k| later(&mut k.time));
        track.rotation.iter_mut().for_each(|k| later(&mut k.time));
        track.scale.iter_mut().for_each(|k| later(&mut k.time));
    }
    clip.length += dt;
}

/// Shift+F5 in Eden's keymap: take out the `dt` seconds from `at`. Keys in
/// that span go, later keys move `dt` earlier, and the clip shrinks by
/// `dt` (never below one span). Returns how many keys went.
pub fn remove_time(clip: &mut Clip, at: f32, dt: f32) -> usize {
    let mut gone = 0;
    for track in all_tracks_mut(clip) {
        gone += cut_span(&mut track.translation, at, dt);
        gone += cut_span(&mut track.rotation, at, dt);
        gone += cut_span(&mut track.scale, at, dt);
    }
    clip.length = (clip.length - dt).max(dt);
    gone
}

fn cut_span<T>(keys: &mut Vec<Key<T>>, at: f32, dt: f32) -> usize {
    let before = keys.len();
    keys.retain(|k| !(k.time > at - SAME_TIME && k.time < at + dt - SAME_TIME));
    for k in keys.iter_mut() {
        if k.time > at {
            k.time = (k.time - dt).max(at);
        }
    }
    before - keys.len()
}

/// The tracks of the clip and of every layer.
fn all_tracks_mut(clip: &mut Clip) -> impl Iterator<Item = &mut Track> {
    clip.tracks
        .iter_mut()
        .chain(clip.layers.iter_mut().flat_map(|l| l.tracks.iter_mut()))
}

/// The diamonds at `time` (one per bone keyed there). With `bones`, only
/// those bones. What Alt+I removes in Blender.
pub fn keys_at(
    clip: &Clip,
    layer: Option<usize>,
    time: f32,
    bones: Option<&[String]>,
) -> Vec<KeySel> {
    rows(clip, layer)
        .into_iter()
        .filter(|(bone, _)| bones.is_none_or(|b| b.contains(bone)))
        .filter_map(|(bone, times)| {
            times
                .iter()
                .find(|t| (**t - time).abs() < SAME_TIME)
                .map(|t| KeySel::new(&bone, *t))
        })
        .collect()
}

/// Every diamond in the clip (or layer): what A picks in Blender.
pub fn all_keys(clip: &Clip, layer: Option<usize>) -> Vec<KeySel> {
    rows(clip, layer)
        .into_iter()
        .flat_map(|(bone, times)| times.into_iter().map(move |t| KeySel::new(&bone, t)))
        .collect()
}

/// The nearest key time after `time` (or before it, when `forward` is
/// false), on any bone. What the Up and Down arrows jump to in Blender.
pub fn next_key_time(clip: &Clip, layer: Option<usize>, time: f32, forward: bool) -> Option<f32> {
    let times = rows(clip, layer).into_iter().flat_map(|(_, t)| t);
    if forward {
        times
            .filter(|t| *t > time + SAME_TIME)
            .min_by(f32::total_cmp)
    } else {
        times
            .filter(|t| *t < time - SAME_TIME)
            .max_by(f32::total_cmp)
    }
}

/// The diamonds whose time is between `from` and `to` on the given bones:
/// what a box drawn in the dope sheet picks.
pub fn select_range(
    clip: &Clip,
    layer: Option<usize>,
    bones: &[String],
    from: f32,
    to: f32,
) -> Vec<KeySel> {
    let (lo, hi) = (from.min(to), from.max(to));
    tracks(clip, layer)
        .iter()
        .filter(|t| bones.contains(&t.bone))
        .flat_map(|t| {
            t.key_times()
                .into_iter()
                .filter(move |&k| k >= lo - SAME_TIME && k <= hi + SAME_TIME)
                .map(move |k| KeySel::new(&t.bone, k))
        })
        .collect()
}

/// Slide the picked keys by `dt` seconds (not before 0). Keys they land on
/// are replaced. Makes the clip longer if keys move past its end. Returns
/// where the picked keys are now.
pub fn move_keys(clip: &mut Clip, layer: Option<usize>, sel: &[KeySel], dt: f32) -> Vec<KeySel> {
    let Some(tracks) = tracks_mut(clip, layer) else {
        return sel.to_vec();
    };
    let mut moved = Vec::new();
    for track in tracks.iter_mut() {
        let picked: Vec<f32> = track
            .key_times()
            .into_iter()
            .filter(|&t| sel.iter().any(|s| s.matches(track, t)))
            .collect();
        if picked.is_empty() {
            continue;
        }
        let mut pos = Vec::new();
        let mut rot = Vec::new();
        let mut scl = Vec::new();
        for &t in &picked {
            pos.extend(take_at(&mut track.translation, t));
            rot.extend(take_at(&mut track.rotation, t));
            scl.extend(take_at(&mut track.scale, t));
        }
        let shift = |t: f32| (t + dt).max(0.0);
        for mut k in pos {
            k.time = shift(k.time);
            insert(&mut track.translation, k);
        }
        for mut k in rot {
            k.time = shift(k.time);
            insert(&mut track.rotation, k);
        }
        for mut k in scl {
            k.time = shift(k.time);
            insert(&mut track.scale, k);
        }
        moved.extend(picked.iter().map(|&t| KeySel::new(&track.bone, shift(t))));
    }
    let last = moved.iter().map(|s| s.time).fold(0.0, f32::max);
    clip.length = clip.length.max(last);
    moved
}

/// Remove the picked keys. Tracks left with no keys are removed too.
pub fn delete_keys(clip: &mut Clip, layer: Option<usize>, sel: &[KeySel]) -> usize {
    let Some(tracks) = tracks_mut(clip, layer) else {
        return 0;
    };
    let mut removed = 0;
    for track in tracks.iter_mut() {
        for s in sel.iter().filter(|s| s.bone == track.bone) {
            removed += usize::from(take_at(&mut track.translation, s.time).is_some())
                + usize::from(take_at(&mut track.rotation, s.time).is_some())
                + usize::from(take_at(&mut track.scale, s.time).is_some());
        }
    }
    tracks.retain(|t| !t.is_empty());
    removed
}

/// Set how the picked keys travel to their next key.
pub fn set_shape(clip: &mut Clip, layer: Option<usize>, sel: &[KeySel], shape: Interpolation) {
    let Some(tracks) = tracks_mut(clip, layer) else {
        return;
    };
    for track in tracks.iter_mut() {
        for s in sel.iter().filter(|s| s.bone == track.bone) {
            let hit = |t: f32| (t - s.time).abs() < SAME_TIME;
            track
                .translation
                .iter_mut()
                .filter(|k| hit(k.time))
                .for_each(|k| k.shape = Some(shape));
            track
                .rotation
                .iter_mut()
                .filter(|k| hit(k.time))
                .for_each(|k| k.shape = Some(shape));
            track
                .scale
                .iter_mut()
                .filter(|k| hit(k.time))
                .for_each(|k| k.shape = Some(shape));
        }
    }
}

/// Set the shape of every key in the clip (or layer).
pub fn set_shape_all(clip: &mut Clip, layer: Option<usize>, shape: Interpolation) {
    if let Some(tracks) = tracks_mut(clip, layer) {
        for track in tracks {
            track.interpolation = shape;
            track.translation.iter_mut().for_each(|k| k.shape = None);
            track.rotation.iter_mut().for_each(|k| k.shape = None);
            track.scale.iter_mut().for_each(|k| k.shape = None);
        }
    }
}

/// Keys copied from the dope sheet. Times are from the first copied key.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CopiedKeys {
    pub tracks: Vec<Track>,
}

impl CopiedKeys {
    pub fn count(&self) -> usize {
        self.tracks.iter().map(|t| t.key_times().len()).sum()
    }
}

pub fn copy_keys(clip: &Clip, layer: Option<usize>, sel: &[KeySel]) -> CopiedKeys {
    let start = sel.iter().map(|s| s.time).fold(f32::MAX, f32::min);
    let mut out = Vec::new();
    for track in tracks(clip, layer) {
        let picked: Vec<&KeySel> = sel.iter().filter(|s| s.bone == track.bone).collect();
        if picked.is_empty() {
            continue;
        }
        let hit = |t: f32| picked.iter().any(|s| (s.time - t).abs() < SAME_TIME);
        fn pick<T: Copy>(keys: &[Key<T>], hit: &impl Fn(f32) -> bool, start: f32) -> Vec<Key<T>> {
            keys.iter()
                .filter(|k| hit(k.time))
                .map(|k| Key {
                    time: k.time - start,
                    ..*k
                })
                .collect()
        }
        out.push(Track {
            bone: track.bone.clone(),
            translation: pick(&track.translation, &hit, start),
            rotation: pick(&track.rotation, &hit, start),
            scale: pick(&track.scale, &hit, start),
            interpolation: track.interpolation,
        });
    }
    CopiedKeys { tracks: out }
}

/// Paste copied keys so the first lands at `at`. With `mirror`, each key
/// goes to the bone on the other side, flipped left to right (paste a left
/// step onto the right leg). Returns the pasted keys.
pub fn paste_keys(
    clip: &mut Clip,
    layer: Option<usize>,
    copied: &CopiedKeys,
    at: f32,
    mirror: Option<&Skeleton>,
) -> Vec<KeySel> {
    let Some(tracks) = tracks_mut(clip, layer) else {
        return Vec::new();
    };
    let mut pasted = Vec::new();
    for src in &copied.tracks {
        let (bone, flip) = match mirror {
            Some(skel) => {
                let name = skel
                    .find(&src.bone)
                    .and_then(|i| skel.mirror_of(i))
                    .map_or(src.bone.clone(), |m| skel.bones[m].name.clone());
                (name, true)
            }
            None => (src.bone.clone(), false),
        };
        let track = track_mut(tracks, &bone);
        let shape_of = |k: Option<Interpolation>| k.or(Some(src.interpolation));
        for k in &src.translation {
            let v = if flip { flip_vec(k.value) } else { k.value };
            insert(
                &mut track.translation,
                Key {
                    time: k.time + at,
                    value: v,
                    shape: shape_of(k.shape),
                },
            );
        }
        for k in &src.rotation {
            let q = if flip { flip_quat(k.value) } else { k.value };
            insert(
                &mut track.rotation,
                Key {
                    time: k.time + at,
                    value: q,
                    shape: shape_of(k.shape),
                },
            );
        }
        for k in &src.scale {
            insert(
                &mut track.scale,
                Key {
                    time: k.time + at,
                    value: k.value,
                    shape: shape_of(k.shape),
                },
            );
        }
        pasted.extend(
            src.key_times()
                .into_iter()
                .map(|t| KeySel::new(&bone, t + at)),
        );
    }
    let last = pasted.iter().map(|s| s.time).fold(0.0, f32::max);
    clip.length = clip.length.max(last);
    pasted
}

pub(crate) fn flip_vec(v: Vec3) -> Vec3 {
    Vec3::new(-v.x, v.y, v.z)
}

pub(crate) fn flip_quat(q: Quat) -> Quat {
    Quat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

/// The bones worth keying for a whole pose: those that differ from the
/// rest pose, plus those the clip already keys.
pub fn bones_to_key(
    clip: &Clip,
    layer: Option<usize>,
    skeleton: &Skeleton,
    pose: &Pose,
) -> Vec<usize> {
    let keyed = tracks(clip, layer);
    (0..skeleton.len())
        .filter(|&i| {
            let rest = skeleton.bones[i].rest;
            let p = pose.local[i];
            keyed.iter().any(|t| t.bone == skeleton.bones[i].name)
                || p.rotation.angle_between(rest.rotation) > 1e-4
                || p.translation.distance(rest.translation) > 1e-5
                || p.scale.distance(rest.scale) > 1e-5
        })
        .collect()
}

/// Record `pose` into the clip at `time` for `bones` (a key per bone). Turns
/// are always keyed; position when the bone is a root, already has position
/// keys, or has moved from rest; size likewise. On a layer, the key is what
/// the layer must add so the bone ends up as in `pose`. Returns how many
/// bones were keyed.
pub fn key_pose(
    clip: &mut Clip,
    layer: Option<usize>,
    skeleton: &Skeleton,
    pose: &Pose,
    time: f32,
    bones: &[usize],
) -> usize {
    key_parts(clip, layer, skeleton, pose, time, bones, None)
}

/// Like [`key_pose`], but keys only one part of each bone, always:
/// Shift+W (position), Shift+E (turn) and Shift+R (size) in Eden's keymap.
pub fn key_part(
    clip: &mut Clip,
    layer: Option<usize>,
    skeleton: &Skeleton,
    pose: &Pose,
    time: f32,
    bones: &[usize],
    part: Part,
) -> usize {
    key_parts(clip, layer, skeleton, pose, time, bones, Some(part))
}

fn key_parts(
    clip: &mut Clip,
    layer: Option<usize>,
    skeleton: &Skeleton,
    pose: &Pose,
    time: f32,
    bones: &[usize],
    only: Option<Part>,
) -> usize {
    if pose.local.len() != skeleton.len() {
        return 0;
    }
    // What a layer is laid over: the clip and the layers under it.
    let below = layer.map(|i| {
        let mut p = Pose::rest(skeleton);
        clip.apply_layers(skeleton, &mut p, time, 1.0, i);
        p
    });
    let layer_def = layer.and_then(|i| clip.layers.get(i).cloned());
    let Some(tracks) = tracks_mut(clip, layer) else {
        return 0;
    };
    let mut count = 0;
    for &bone in bones {
        let Some(b) = skeleton.bones.get(bone) else {
            continue;
        };
        let value = match (&below, &layer_def) {
            (Some(below), Some(l)) => {
                l.value_for(skeleton, bone, &below.local[bone], &pose.local[bone])
            }
            _ => pose.local[bone],
        };
        let rest = b.rest;
        let track = track_mut(tracks, &b.name);
        match only {
            Some(Part::Position) => {
                insert(&mut track.translation, Key::new(time, value.translation))
            }
            Some(Part::Turn) => insert(&mut track.rotation, Key::new(time, value.rotation)),
            Some(Part::Size) => insert(&mut track.scale, Key::new(time, value.scale)),
            None => {
                if b.parent.is_none()
                    || !track.translation.is_empty()
                    || value.translation.distance(rest.translation) > 1e-5
                {
                    insert(&mut track.translation, Key::new(time, value.translation));
                }
                insert(&mut track.rotation, Key::new(time, value.rotation));
                if !track.scale.is_empty() || value.scale.distance(rest.scale) > 1e-5 {
                    insert(&mut track.scale, Key::new(time, value.scale));
                }
            }
        }
        count += 1;
    }
    clip.length = clip.length.max(time);
    count
}

/// Pull the inner keys of each part toward their neighbours, `passes`
/// times, to calm jitter. `strength` 0 to 1. Only keys in `sel` move; an
/// empty `sel` smooths every key. The first and last key stay, so loops
/// still meet.
pub fn smooth_keys(
    clip: &mut Clip,
    layer: Option<usize>,
    sel: &[KeySel],
    strength: f32,
    passes: usize,
) {
    // Half way to the neighbours at most: further makes keys swap sides.
    let s = strength.clamp(0.0, 1.0) * 0.5;
    let Some(tracks) = tracks_mut(clip, layer) else {
        return;
    };
    for track in tracks.iter_mut() {
        let bone = track.bone.clone();
        let picked = |t: f32| {
            sel.is_empty()
                || sel
                    .iter()
                    .any(|k| k.bone == bone && (k.time - t).abs() < SAME_TIME)
        };
        for _ in 0..passes {
            relax(&mut track.translation, &picked, |a, b, c| {
                b.lerp((a + c) * 0.5, s)
            });
            relax(&mut track.scale, &picked, |a, b, c| {
                b.lerp((a + c) * 0.5, s)
            });
            relax(&mut track.rotation, &picked, |a, b, c| {
                let mid = a.slerp(c, 0.5);
                b.slerp(mid, s).normalize()
            });
        }
    }
}

fn relax<T: Copy>(keys: &mut [Key<T>], picked: &impl Fn(f32) -> bool, f: impl Fn(T, T, T) -> T) {
    if keys.len() < 3 {
        return;
    }
    let old: Vec<T> = keys.iter().map(|k| k.value).collect();
    for i in 1..keys.len() - 1 {
        if picked(keys[i].time) {
            keys[i].value = f(old[i - 1], old[i], old[i + 1]);
        }
    }
}

// ---------------------------------------------------------------- Curves

/// Which part of a bone a curve shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Part {
    Position,
    Turn,
    Size,
}

impl Part {
    pub fn label(self) -> &'static str {
        match self {
            Self::Position => "Position",
            Self::Turn => "Turn",
            Self::Size => "Size",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Position => "m",
            Self::Turn => "°",
            Self::Size => "×",
        }
    }
}

/// One number of one bone over time, as a line in the curve editor.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Channel {
    pub bone: String,
    pub part: Part,
    /// 0, 1 or 2: X, Y or Z (for turns, the turn around that axis).
    pub axis: usize,
}

impl Channel {
    pub fn label(&self) -> String {
        let axis = ["X", "Y", "Z"][self.axis.min(2)];
        match self.part {
            Part::Turn => format!("Turn around {axis}"),
            _ => format!("{} {axis}", self.part.label()),
        }
    }
}

/// The curves a track has: three per keyed part.
pub fn channels(track: &Track) -> Vec<Channel> {
    let mut out = Vec::new();
    for (part, keyed) in [
        (Part::Position, !track.translation.is_empty()),
        (Part::Turn, !track.rotation.is_empty()),
        (Part::Size, !track.scale.is_empty()),
    ] {
        if keyed {
            out.extend((0..3).map(|axis| Channel {
                bone: track.bone.clone(),
                part,
                axis,
            }));
        }
    }
    out
}

fn euler_deg(q: Quat) -> Vec3 {
    let (x, y, z) = q.to_euler(EulerRot::XYZ);
    Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI)
}

fn from_euler_deg(v: Vec3) -> Quat {
    let r = v * (std::f32::consts::PI / 180.0);
    Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z)
}

/// Bring `angle` to within 180° of `near` by whole turns, so a curve does
/// not jump from 179° to -179°.
pub fn unwrap_near(angle: f32, near: f32) -> f32 {
    angle - 360.0 * ((angle - near) / 360.0).round()
}

/// One point of a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveKey {
    pub time: f32,
    pub value: f32,
    pub shape: Interpolation,
}

/// The keys of one curve, in the units the editor shows (metres, degrees, times).
pub fn curve_keys(clip: &Clip, layer: Option<usize>, ch: &Channel) -> Vec<CurveKey> {
    let Some(track) = tracks(clip, layer).iter().find(|t| t.bone == ch.bone) else {
        return Vec::new();
    };
    let own = track.interpolation;
    let a = ch.axis.min(2);
    match ch.part {
        Part::Position => track
            .translation
            .iter()
            .map(|k| CurveKey {
                time: k.time,
                value: k.value[a],
                shape: k.shape.unwrap_or(own),
            })
            .collect(),
        Part::Size => track
            .scale
            .iter()
            .map(|k| CurveKey {
                time: k.time,
                value: k.value[a],
                shape: k.shape.unwrap_or(own),
            })
            .collect(),
        Part::Turn => {
            let mut prev: Option<f32> = None;
            track
                .rotation
                .iter()
                .map(|k| {
                    let mut v = euler_deg(k.value)[a];
                    if let Some(p) = prev {
                        v = unwrap_near(v, p);
                    }
                    prev = Some(v);
                    CurveKey {
                        time: k.time,
                        value: v,
                        shape: k.shape.unwrap_or(own),
                    }
                })
                .collect()
        }
    }
}

/// The curve as a line: `n` + 1 points from `from` to `to` seconds.
pub fn curve_line(
    clip: &Clip,
    layer: Option<usize>,
    ch: &Channel,
    from: f32,
    to: f32,
    n: usize,
) -> Vec<(f32, f32)> {
    let Some(track) = tracks(clip, layer).iter().find(|t| t.bone == ch.bone) else {
        return Vec::new();
    };
    let a = ch.axis.min(2);
    let n = n.max(1);
    let mut prev: Option<f32> = None;
    (0..=n)
        .filter_map(|i| {
            let t = from + (to - from) * i as f32 / n as f32;
            let v = match ch.part {
                Part::Position => track.sample_translation(t)?[a],
                Part::Size => track.sample_scale(t)?[a],
                Part::Turn => {
                    let mut v = euler_deg(track.sample_rotation(t)?)[a];
                    if let Some(p) = prev {
                        v = unwrap_near(v, p);
                    }
                    prev = Some(v);
                    v
                }
            };
            Some((t, v))
        })
        .collect()
}

/// Set the value of the curve's key at `time` (metres, degrees or times).
/// Returns false if there is no key there.
pub fn set_curve_value(
    clip: &mut Clip,
    layer: Option<usize>,
    ch: &Channel,
    time: f32,
    value: f32,
) -> bool {
    let Some(tracks) = tracks_mut(clip, layer) else {
        return false;
    };
    let Some(track) = tracks.iter_mut().find(|t| t.bone == ch.bone) else {
        return false;
    };
    let a = ch.axis.min(2);
    let hit = |k: f32| (k - time).abs() < SAME_TIME;
    match ch.part {
        Part::Position => track
            .translation
            .iter_mut()
            .find(|k| hit(k.time))
            .map(|k| k.value[a] = value),
        Part::Size => track
            .scale
            .iter_mut()
            .find(|k| hit(k.time))
            .map(|k| k.value[a] = value),
        Part::Turn => track.rotation.iter_mut().find(|k| hit(k.time)).map(|k| {
            let mut e = euler_deg(k.value);
            e[a] = value;
            let q = from_euler_deg(e);
            // Keep the same sign as before so neighbours still take the short way.
            k.value = if q.dot(k.value) < 0.0 { -q } else { q };
        }),
    }
    .is_some()
}

/// Snap a time to the nearest frame.
pub fn snap(time: f32, fps: f32) -> f32 {
    if fps <= 0.0 {
        time
    } else {
        (time * fps).round() / fps
    }
}
