//! Animation clips: poses over time.
//!
//! A clip keeps keyframes per bone, found by bone *name*, so the same clip
//! can play on any skeleton that uses the same names. Values are the bone's
//! local transform, like glTF animation channels, so clips export to glTF
//! and Unity without conversion. The timeline places clips on tracks and
//! asks [`Clip::sample`] for the pose at any time.
//!
//! Each key can say how the value travels to the next key (its *shape*, see
//! [`Interpolation`]); a key without its own shape uses the track's. A clip
//! can also carry [`Layer`]s: extra keys laid on top of the clip, either
//! added to it (good for a breathing or looking-around layer over a walk) or
//! replacing it for some bones.

use crate::pose::Pose;
use crate::skeleton::Skeleton;
use crate::transform::Transform;
use glam::{Quat, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// How a value travels from one key to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Interpolation {
    /// Straight line between keys, same speed the whole way.
    #[default]
    Linear,
    /// Jump to each key and hold it.
    Step,
    /// A smooth curve that flows through the keys on both sides, without a
    /// stop at each key (Catmull-Rom). Good for most body motion.
    Smooth,
    /// Slow out of this key and slow into the next one: each key is a
    /// resting point. Good for holds and big moves.
    Ease,
}

impl Interpolation {
    /// In the order the editor shows them, the usual choice first.
    pub const ALL: [Interpolation; 4] = [Self::Smooth, Self::Linear, Self::Ease, Self::Step];

    pub fn label(self) -> &'static str {
        match self {
            Self::Smooth => "Smooth",
            Self::Linear => "Steady (straight)",
            Self::Ease => "Ease in and out",
            Self::Step => "Hold, then jump",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Smooth => {
                "Flows through each key without stopping, like a hand-drawn curve. Good for most body motion."
            }
            Self::Linear => {
                "Moves in a straight line at the same speed from this key to the next. Can look mechanical."
            }
            Self::Ease => {
                "Slows out of this key and slows into the next, so each key is a resting point. Good for holds."
            }
            Self::Step => {
                "Stays exactly as this key until the next key, then jumps. Good for blocking out poses."
            }
        }
    }

    /// The shape in glTF, if glTF has it. Smooth and Ease are written as
    /// many straight-line keys instead (see `export.rs`).
    pub fn gltf(self) -> Option<&'static str> {
        match self {
            Self::Linear => Some("LINEAR"),
            Self::Step => Some("STEP"),
            Self::Smooth | Self::Ease => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key<T> {
    /// Seconds from the start of the clip.
    pub time: f32,
    pub value: T,
    /// How the value travels from this key to the next. None uses the
    /// track's [`Track::interpolation`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Interpolation>,
}

impl<T> Key<T> {
    pub fn new(time: f32, value: T) -> Self {
        Self {
            time,
            value,
            shape: None,
        }
    }
}

/// Keyframes for one bone. Empty lists leave that part of the bone alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub bone: String,
    pub translation: Vec<Key<Vec3>>,
    pub rotation: Vec<Key<Quat>>,
    pub scale: Vec<Key<Vec3>>,
    /// Shape for keys that do not choose their own.
    pub interpolation: Interpolation,
}

impl Track {
    pub fn new(bone: &str) -> Self {
        Self {
            bone: bone.into(),
            ..Default::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.translation.is_empty() && self.rotation.is_empty() && self.scale.is_empty()
    }

    pub fn sample_translation(&self, t: f32) -> Option<Vec3> {
        sample_vec(&self.translation, t, self.interpolation)
    }

    pub fn sample_rotation(&self, t: f32) -> Option<Quat> {
        sample_quat(&self.rotation, t, self.interpolation)
    }

    pub fn sample_scale(&self, t: f32) -> Option<Vec3> {
        sample_vec(&self.scale, t, self.interpolation)
    }

    /// Every distinct key time in this track, sorted.
    pub fn key_times(&self) -> Vec<f32> {
        let mut times: Vec<f32> = self
            .translation
            .iter()
            .map(|k| k.time)
            .chain(self.rotation.iter().map(|k| k.time))
            .chain(self.scale.iter().map(|k| k.time))
            .collect();
        sort_unique(&mut times);
        times
    }

    /// The shape of every segment (each key but the last, in each part), so
    /// the exporter can tell whether glTF can hold them as they are.
    pub fn shapes(&self) -> Vec<Interpolation> {
        fn segs<T>(keys: &[Key<T>], own: Interpolation, out: &mut Vec<Interpolation>) {
            let n = keys.len().saturating_sub(1);
            out.extend(keys[..n].iter().map(|k| k.shape.unwrap_or(own)));
        }
        let mut out = Vec::new();
        segs(&self.translation, self.interpolation, &mut out);
        segs(&self.rotation, self.interpolation, &mut out);
        segs(&self.scale, self.interpolation, &mut out);
        out
    }
}

/// How a layer is laid over the clip below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerBlend {
    /// The layer's turn away from the rest pose is added on top of the clip.
    /// A layer that nods the head keeps the walk underneath.
    #[default]
    Add,
    /// The layer's bones take over from the clip, by the layer's weight.
    Replace,
}

impl LayerBlend {
    pub const ALL: [LayerBlend; 2] = [Self::Add, Self::Replace];

    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "Add on top",
            Self::Replace => "Replace",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Add => {
                "Adds this layer's movement to the clip underneath (an additive layer). A nod here keeps the walk below it."
            }
            Self::Replace => {
                "This layer's bones take over from the clip underneath, by the layer's strength."
            }
        }
    }
}

/// Keys laid on top of a clip. Times are the clip's times.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub blend: LayerBlend,
    /// How strongly the layer counts, 0 to 1.
    pub weight: f32,
    /// Only these bones (by name) are touched. Empty means every bone.
    #[serde(default)]
    pub bones: Vec<String>,
    /// Switched off for now: kept, but not played or exported.
    #[serde(default)]
    pub muted: bool,
    pub tracks: Vec<Track>,
}

impl Layer {
    pub fn new(name: &str, blend: LayerBlend) -> Self {
        Self {
            name: name.into(),
            blend,
            weight: 1.0,
            bones: Vec::new(),
            muted: false,
            tracks: Vec::new(),
        }
    }

    pub fn touches(&self, bone: &str) -> bool {
        self.bones.is_empty() || self.bones.iter().any(|b| b == bone)
    }

    pub fn track_mut(&mut self, bone: &str) -> &mut Track {
        if let Some(i) = self.tracks.iter().position(|t| t.bone == bone) {
            &mut self.tracks[i]
        } else {
            self.tracks.push(Track::new(bone));
            self.tracks.last_mut().expect("just pushed")
        }
    }

    /// Lay this layer over `pose` at clip time `t`.
    pub fn apply(&self, skeleton: &Skeleton, pose: &mut Pose, t: f32) {
        if self.muted || self.weight <= 0.0 {
            return;
        }
        let w = self.weight.min(1.0);
        for track in &self.tracks {
            if !self.touches(&track.bone) {
                continue;
            }
            let Some(bone) = skeleton.find(&track.bone) else {
                continue;
            };
            let rest = skeleton.bones[bone].rest;
            let local = &mut pose.local[bone];
            match self.blend {
                LayerBlend::Replace => apply_track(track, local, t, w),
                LayerBlend::Add => {
                    if let Some(v) = track.sample_translation(t) {
                        local.translation += (v - rest.translation) * w;
                    }
                    if let Some(q) = track.sample_rotation(t) {
                        let d = rest.rotation.inverse() * q;
                        local.rotation = (local.rotation * Quat::IDENTITY.slerp(d, w)).normalize();
                    }
                    if let Some(s) = track.sample_scale(t) {
                        let ratio = s / rest.scale.max(Vec3::splat(1e-6));
                        local.scale *= Vec3::ONE.lerp(ratio, w);
                    }
                }
            }
        }
    }

    /// The value this layer must hold at `bone` so that, laid over `below`
    /// at full weight, the bone ends up as `wanted`. Used when keying a pose
    /// into a layer.
    pub fn value_for(
        &self,
        skeleton: &Skeleton,
        bone: usize,
        below: &Transform,
        wanted: &Transform,
    ) -> Transform {
        match self.blend {
            LayerBlend::Replace => *wanted,
            LayerBlend::Add => {
                let rest = skeleton.bones[bone].rest;
                Transform {
                    translation: rest.translation + (wanted.translation - below.translation),
                    rotation: (rest.rotation * below.rotation.inverse() * wanted.rotation)
                        .normalize(),
                    scale: rest.scale * wanted.scale / below.scale.max(Vec3::splat(1e-6)),
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub name: String,
    /// Length in seconds.
    pub length: f32,
    /// Starts again from the beginning when it reaches the end.
    pub looping: bool,
    pub tracks: Vec<Track>,
    /// Layers on top of the tracks, bottom first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
}

impl Clip {
    /// The clip's pose at `time` seconds, laid over `base` (bones without a
    /// track keep their `base` transform).
    pub fn sample(&self, skeleton: &Skeleton, base: &Pose, time: f32) -> Pose {
        let mut pose = base.clone();
        self.apply(skeleton, &mut pose, time, 1.0);
        pose
    }

    /// Blend this clip, with its layers, into `pose` at `time`, by `weight` (0 to 1).
    pub fn apply(&self, skeleton: &Skeleton, pose: &mut Pose, time: f32, weight: f32) {
        self.apply_layers(skeleton, pose, time, weight, self.layers.len());
    }

    /// Like [`Clip::apply`] with only the first `layers` layers. The editor
    /// uses it to know what a layer is laid over.
    pub fn apply_layers(
        &self,
        skeleton: &Skeleton,
        pose: &mut Pose,
        time: f32,
        weight: f32,
        layers: usize,
    ) {
        let t = self.wrap(time);
        let layers = &self.layers[..layers.min(self.layers.len())];
        if layers.iter().all(|l| l.muted) {
            self.apply_tracks(skeleton, pose, t, weight);
            return;
        }
        let mut full = pose.clone();
        self.apply_tracks(skeleton, &mut full, t, 1.0);
        for layer in layers {
            layer.apply(skeleton, &mut full, t);
        }
        if weight >= 1.0 {
            *pose = full;
        } else {
            *pose = pose.lerp(&full, weight.max(0.0));
        }
    }

    fn apply_tracks(&self, skeleton: &Skeleton, pose: &mut Pose, t: f32, weight: f32) {
        for track in &self.tracks {
            if let Some(bone) = skeleton.find(&track.bone) {
                apply_track(track, &mut pose.local[bone], t, weight);
            }
        }
    }

    /// Time inside the clip: loops around, or holds the last frame.
    pub fn wrap(&self, time: f32) -> f32 {
        if self.length <= 0.0 {
            return 0.0;
        }
        if self.looping {
            // A whole number of loops shows the last key, so the very end of
            // a clip is still reachable (and equals the start in a clean loop).
            let t = time.rem_euclid(self.length);
            if t == 0.0 && time > 0.0 {
                self.length
            } else {
                t
            }
        } else {
            time.clamp(0.0, self.length)
        }
    }

    pub fn track(&self, bone: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.bone == bone)
    }

    /// The track for `bone`, made if missing.
    pub fn track_mut(&mut self, bone: &str) -> &mut Track {
        if let Some(i) = self.tracks.iter().position(|t| t.bone == bone) {
            &mut self.tracks[i]
        } else {
            self.tracks.push(Track::new(bone));
            self.tracks.last_mut().expect("just pushed")
        }
    }

    /// Every distinct key time in the clip (tracks and layers), sorted.
    pub fn key_times(&self) -> Vec<f32> {
        let mut times: Vec<f32> = self
            .tracks
            .iter()
            .chain(self.layers.iter().flat_map(|l| &l.tracks))
            .flat_map(|t| t.key_times())
            .collect();
        sort_unique(&mut times);
        times
    }

    /// Build a clip from whole poses at given times. Each bone that ever moves
    /// away from `rest` gets a rotation track; the root also gets position.
    pub fn from_poses(
        name: &str,
        skeleton: &Skeleton,
        keys: &[(f32, Pose)],
        looping: bool,
    ) -> Clip {
        let length = keys.iter().map(|k| k.0).fold(0.0, f32::max);
        let rest = Pose::rest(skeleton);
        let mut tracks = Vec::new();
        for (i, bone) in skeleton.bones.iter().enumerate() {
            let moves_rot = keys
                .iter()
                .any(|(_, p)| p.local[i].rotation.angle_between(rest.local[i].rotation) > 1e-4);
            let moves_pos = keys
                .iter()
                .any(|(_, p)| p.local[i].translation.distance(rest.local[i].translation) > 1e-5);
            if !moves_rot && !moves_pos {
                continue;
            }
            tracks.push(Track {
                bone: bone.name.clone(),
                rotation: keys
                    .iter()
                    .map(|(t, p)| Key::new(*t, p.local[i].rotation))
                    .collect(),
                translation: if moves_pos {
                    keys.iter()
                        .map(|(t, p)| Key::new(*t, p.local[i].translation))
                        .collect()
                } else {
                    Vec::new()
                },
                scale: Vec::new(),
                interpolation: Interpolation::Linear,
            });
        }
        Clip {
            name: name.into(),
            length,
            looping,
            tracks,
            layers: Vec::new(),
        }
    }

    /// How many bones of `skeleton` this clip moves.
    pub fn matching_bones(&self, skeleton: &Skeleton) -> usize {
        self.tracks
            .iter()
            .filter(|t| skeleton.find(&t.bone).is_some())
            .count()
    }
}

fn apply_track(track: &Track, local: &mut Transform, t: f32, weight: f32) {
    if let Some(v) = track.sample_translation(t) {
        local.translation = local.translation.lerp(v, weight);
    }
    if let Some(q) = track.sample_rotation(t) {
        local.rotation = local.rotation.slerp(q, weight).normalize();
    }
    if let Some(v) = track.sample_scale(t) {
        local.scale = local.scale.lerp(v, weight);
    }
}

pub(crate) fn sort_unique(times: &mut Vec<f32>) {
    times.sort_by(f32::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
}

fn span<T>(keys: &[Key<T>], t: f32) -> Option<(usize, usize, f32)> {
    if keys.is_empty() {
        return None;
    }
    let last = keys.len() - 1;
    if t <= keys[0].time {
        return Some((0, 0, 0.0));
    }
    if t >= keys[last].time {
        return Some((last, last, 0.0));
    }
    let next = keys.partition_point(|k| k.time <= t);
    let prev = next - 1;
    let gap = keys[next].time - keys[prev].time;
    let f = if gap > 0.0 {
        (t - keys[prev].time) / gap
    } else {
        0.0
    };
    Some((prev, next, f))
}

/// Ease in and out from 0 to 1: slopes of 0 at both ends.
pub fn ease(f: f32) -> f32 {
    f * f * (3.0 - 2.0 * f)
}

/// Cubic Hermite weights at `f` for p0, m0, p1, m1 (slopes already scaled
/// to the gap between the keys).
fn hermite(f: f32) -> [f32; 4] {
    let f2 = f * f;
    let f3 = f2 * f;
    [
        2.0 * f3 - 3.0 * f2 + 1.0,
        f3 - 2.0 * f2 + f,
        -2.0 * f3 + 3.0 * f2,
        f3 - f2,
    ]
}

/// Slope (value per second) through a Smooth key: the line through its two
/// neighbours. The first and last key are flat.
fn smooth_slope<V>(keys: &[Key<V>], i: usize, value: &impl Fn(&V) -> Vec4) -> Vec4 {
    if i == 0 || i + 1 >= keys.len() {
        return Vec4::ZERO;
    }
    let dt = keys[i + 1].time - keys[i - 1].time;
    if dt <= 1e-6 {
        return Vec4::ZERO;
    }
    (value(&keys[i + 1].value) - value(&keys[i - 1].value)) / dt
}

fn curve4<V>(
    keys: &[Key<V>],
    a: usize,
    b: usize,
    f: f32,
    shape: Interpolation,
    value: impl Fn(&V) -> Vec4,
) -> Vec4 {
    let (p0, p1) = (value(&keys[a].value), value(&keys[b].value));
    match shape {
        Interpolation::Step => p0,
        Interpolation::Linear => p0.lerp(p1, f),
        Interpolation::Ease => p0.lerp(p1, ease(f)),
        Interpolation::Smooth => {
            let dt = keys[b].time - keys[a].time;
            let m0 = smooth_slope(keys, a, &value) * dt;
            let m1 = smooth_slope(keys, b, &value) * dt;
            let h = hermite(f);
            p0 * h[0] + m0 * h[1] + p1 * h[2] + m1 * h[3]
        }
    }
}

pub(crate) fn sample_vec(keys: &[Key<Vec3>], t: f32, own: Interpolation) -> Option<Vec3> {
    let (a, b, f) = span(keys, t)?;
    if a == b {
        return Some(keys[a].value);
    }
    let shape = keys[a].shape.unwrap_or(own);
    Some(curve4(keys, a, b, f, shape, |v| v.extend(0.0)).truncate())
}

pub(crate) fn sample_quat(keys: &[Key<Quat>], t: f32, own: Interpolation) -> Option<Quat> {
    let (a, b, f) = span(keys, t)?;
    if a == b {
        return Some(keys[a].value);
    }
    let shape = keys[a].shape.unwrap_or(own);
    Some(match shape {
        Interpolation::Step => keys[a].value,
        Interpolation::Linear => keys[a].value.slerp(keys[b].value, f).normalize(),
        Interpolation::Ease => keys[a].value.slerp(keys[b].value, ease(f)).normalize(),
        Interpolation::Smooth => {
            // Catmull-Rom on the nearby keys, each flipped to the same side
            // as key `a` so the curve takes the short way round.
            let lo = a.saturating_sub(1);
            let hi = (b + 1).min(keys.len() - 1);
            let reference = Vec4::from(keys[a].value);
            let near: Vec<Key<Vec4>> = keys[lo..=hi]
                .iter()
                .map(|k| {
                    let v = Vec4::from(k.value);
                    Key::new(k.time, if v.dot(reference) < 0.0 { -v } else { v })
                })
                .collect();
            let v = curve4(&near, a - lo, b - lo, f, shape, |v| *v);
            let len = v.length();
            if len > 1e-6 {
                Quat::from_vec4(v / len)
            } else {
                keys[a].value
            }
        }
    })
}
