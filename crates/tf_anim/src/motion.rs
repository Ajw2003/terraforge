//! Root motion and loop tools.
//!
//! *Root motion* is the travel of the whole body through a clip: a walk that
//! moves forward 1.4 m per loop. A game can either let the clip carry the
//! character forward (Unity: Animator "Apply Root Motion") or keep the clip
//! walking in place and move the character in code. [`travel`] measures it,
//! [`remove_travel`] and [`add_travel`] switch between the two.
//!
//! Loop tools make the end of a clip meet its start so it repeats without a
//! hitch, move where the loop starts, and trim a clip.

use crate::clip::{Clip, Key, Track};
use crate::keys;
use crate::names;
use crate::pose::{Pose, rotation_of};
use crate::skeleton::Skeleton;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// The bone that carries the body: Hips (by Unity Humanoid name or a
/// common name), or else the first root bone.
pub fn body_bone(skeleton: &Skeleton) -> Option<usize> {
    skeleton
        .bones
        .iter()
        .position(|b| {
            b.unity.as_deref() == Some("Hips") || names::humanoid_name(&b.name) == Some("Hips")
        })
        .or_else(|| skeleton.bones.iter().position(|b| b.parent.is_none()))
}

fn body_position(clip: &Clip, skeleton: &Skeleton, bone: usize, t: f32) -> Vec3 {
    clip.sample(skeleton, &Pose::rest(skeleton), t)
        .joint_positions(skeleton)[bone]
}

/// How far the body travels from the start of the clip to its end, in
/// model space (metres). Zero for a clip that walks in place.
pub fn travel(clip: &Clip, skeleton: &Skeleton) -> Vec3 {
    let Some(bone) = body_bone(skeleton) else {
        return Vec3::ZERO;
    };
    body_position(clip, skeleton, bone, clip.length) - body_position(clip, skeleton, bone, 0.0)
}

/// Ground speed in metres per second (sideways and forward only).
pub fn ground_speed(clip: &Clip, skeleton: &Skeleton) -> f32 {
    if clip.length <= 0.0 {
        return 0.0;
    }
    let d = travel(clip, skeleton);
    Vec3::new(d.x, 0.0, d.z).length() / clip.length
}

/// How root motion goes to Unity. Written as `extras.rootMotion`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RootMotion {
    /// The clip walks in place; move the character from code.
    #[default]
    InPlace,
    /// The body travels in the clip; Unity's Animator can apply it.
    Travels,
}

impl RootMotion {
    pub fn of(clip: &Clip, skeleton: &Skeleton) -> Self {
        if ground_speed(clip, skeleton) > 0.02 {
            Self::Travels
        } else {
            Self::InPlace
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::InPlace => "in_place",
            Self::Travels => "travels",
        }
    }
}

/// Model-space move `delta` of `bone` as a change of its local translation.
fn to_local(skeleton: &Skeleton, bone: usize, delta: Vec3) -> Vec3 {
    match skeleton.bones[bone].parent {
        Some(p) => rotation_of(skeleton.rest_world()[p]).inverse() * delta,
        None => delta,
    }
}

/// Make sure the body bone's track has position keys at every key time of
/// the clip (and at both ends), so travel can be added or taken away.
fn body_track<'a>(clip: &'a mut Clip, skeleton: &Skeleton, bone: usize) -> &'a mut Track {
    let mut times = clip.key_times();
    times.push(0.0);
    times.push(clip.length);
    crate::clip::sort_unique(&mut times);
    let rest = Pose::rest(skeleton);
    let values: Vec<Vec3> = times
        .iter()
        .map(|&t| clip.sample(skeleton, &rest, t).local[bone].translation)
        .collect();
    let track = clip.track_mut(&skeleton.bones[bone].name);
    for (t, v) in times.into_iter().zip(values) {
        if !track
            .translation
            .iter()
            .any(|k| (k.time - t).abs() < keys::SAME_TIME)
        {
            keys::insert(&mut track.translation, Key::new(t, v));
        }
    }
    track
}

/// Take the forward and sideways travel out, so the clip walks in place.
/// Up and down bobbing stays. Returns the travel removed (metres).
pub fn remove_travel(clip: &mut Clip, skeleton: &Skeleton) -> Vec3 {
    let Some(bone) = body_bone(skeleton) else {
        return Vec3::ZERO;
    };
    let d = travel(clip, skeleton);
    let ground = Vec3::new(d.x, 0.0, d.z);
    if ground.length() < 1e-5 || clip.length <= 0.0 {
        return Vec3::ZERO;
    }
    let length = clip.length;
    let local = to_local(skeleton, bone, ground);
    let track = body_track(clip, skeleton, bone);
    for k in &mut track.translation {
        k.value -= local * (k.time / length);
    }
    ground
}

/// Make the body travel forward (+Z, the way the character faces) at
/// `speed` metres per second through the clip, on top of what it does now.
pub fn add_travel(clip: &mut Clip, skeleton: &Skeleton, speed: f32) {
    let Some(bone) = body_bone(skeleton) else {
        return;
    };
    let local = to_local(skeleton, bone, Vec3::Z * speed);
    let track = body_track(clip, skeleton, bone);
    for k in &mut track.translation {
        k.value += local * k.time;
    }
}

/// How far the end of a clip is from its start: the largest turn of any
/// bone, and how far the body is off (up and down only when it travels).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoopGap {
    /// Largest difference in turn, in degrees.
    pub degrees: f32,
    /// The bone with that difference.
    pub bone: Option<String>,
    /// Body position difference in metres, travel left out.
    pub metres: f32,
}

impl LoopGap {
    /// Small enough not to see.
    pub fn is_seamless(&self) -> bool {
        self.degrees < 1.0 && self.metres < 0.005
    }
}

pub fn loop_gap(clip: &Clip, skeleton: &Skeleton) -> LoopGap {
    let rest = Pose::rest(skeleton);
    let a = clip.sample(skeleton, &rest, 0.0);
    let b = clip.sample(skeleton, &rest, clip.length);
    let mut gap = LoopGap::default();
    for (i, bone) in skeleton.bones.iter().enumerate() {
        let d = a.local[i]
            .rotation
            .angle_between(b.local[i].rotation)
            .to_degrees();
        if d > gap.degrees {
            gap.degrees = d;
            gap.bone = Some(bone.label.clone());
        }
    }
    if let Some(body) = body_bone(skeleton) {
        let travel = travel(clip, skeleton);
        let d = b.joint_positions(skeleton)[body] - a.joint_positions(skeleton)[body] - travel;
        gap.metres = d.length();
    }
    gap
}

/// Make the end of the clip meet its start, spreading the fix over the last
/// `blend` seconds so nothing pops. Travel is kept: a walk still walks.
/// Every key at the start and end of each track is made to match.
pub fn close_loop(clip: &mut Clip, skeleton: &Skeleton, blend: f32) {
    let length = clip.length;
    if length <= 0.0 {
        return;
    }
    let blend = blend.clamp(1e-3, length);
    let body = body_bone(skeleton).map(|b| skeleton.bones[b].name.clone());
    let travel_local = body
        .as_ref()
        .and_then(|_| body_bone(skeleton))
        .map(|b| {
            let d = travel(clip, skeleton);
            to_local(skeleton, b, Vec3::new(d.x, 0.0, d.z))
        })
        .unwrap_or(Vec3::ZERO);
    let ramp = |t: f32| crate::clip::ease(((t - (length - blend)) / blend).clamp(0.0, 1.0));
    for track in &mut clip.tracks {
        let start_t = track.sample_translation(0.0);
        let end_t = track.sample_translation(length);
        let start_r = track.sample_rotation(0.0);
        let end_r = track.sample_rotation(length);
        if let (Some(s), Some(e)) = (start_r, end_r) {
            // The turn that takes the end onto the start, eased in.
            let fix = (s * e.inverse()).normalize();
            let fix = if fix.w < 0.0 { -fix } else { fix };
            ensure_end_key(&mut track.rotation, length, e);
            for k in &mut track.rotation {
                k.value = (Quat::IDENTITY.slerp(fix, ramp(k.time)) * k.value).normalize();
            }
        }
        if let (Some(s), Some(e)) = (start_t, end_t) {
            let keep = if Some(&track.bone) == body.as_ref() {
                travel_local
            } else {
                Vec3::ZERO
            };
            let fix = s + keep - e;
            ensure_end_key(&mut track.translation, length, e);
            for k in &mut track.translation {
                k.value += fix * ramp(k.time);
            }
        }
    }
    clip.looping = true;
}

fn ensure_end_key<T: Copy>(keys: &mut Vec<Key<T>>, length: f32, value: T) {
    if !keys
        .iter()
        .any(|k| (k.time - length).abs() < keys::SAME_TIME)
    {
        keys::insert(keys, Key::new(length, value));
    }
}

/// Start the loop `offset` seconds later: what played at `offset` now plays
/// at 0, and what was before it comes at the end. For walks, this picks
/// which foot leads. The clip should already loop cleanly.
pub fn shift_start(clip: &mut Clip, offset: f32) {
    let length = clip.length;
    if length <= 0.0 {
        return;
    }
    let offset = offset.rem_euclid(length);
    if offset < keys::SAME_TIME {
        return;
    }
    let remap = |t: f32| {
        if t >= offset - keys::SAME_TIME {
            t - offset
        } else {
            t + length - offset
        }
    };
    fn shift<T: Copy>(
        keys: &mut Vec<Key<T>>,
        at: Option<T>,
        length: f32,
        remap: &dyn Fn(f32) -> f32,
    ) {
        let Some(at) = at else { return };
        // The old last key matches the old first key, which moves to the seam.
        keys.retain(|k| (k.time - length).abs() >= keys::SAME_TIME);
        let mut out: Vec<Key<T>> = Vec::with_capacity(keys.len() + 2);
        for k in keys.iter() {
            keys::insert(
                &mut out,
                Key {
                    time: remap(k.time),
                    ..*k
                },
            );
        }
        keys::insert(&mut out, Key::new(0.0, at));
        keys::insert(&mut out, Key::new(length, at));
        *keys = out;
    }
    for track in &mut clip.tracks {
        let at_t = track.sample_translation(offset);
        let at_r = track.sample_rotation(offset);
        let at_s = track.sample_scale(offset);
        shift(&mut track.translation, at_t, length, &remap);
        shift(&mut track.rotation, at_r, length, &remap);
        shift(&mut track.scale, at_s, length, &remap);
    }
}

/// Keep only `from` to `to` seconds of the clip (with keys made at both cuts).
pub fn trim(clip: &mut Clip, from: f32, to: f32) {
    let (from, to) = (from.max(0.0).min(to), to.min(clip.length).max(from));
    if to - from < keys::SAME_TIME {
        return;
    }
    fn cut<T: Copy>(keys: &mut Vec<Key<T>>, a: Option<T>, b: Option<T>, from: f32, to: f32) {
        let (Some(a), Some(b)) = (a, b) else { return };
        keys::insert(keys, Key::new(from, a));
        keys::insert(keys, Key::new(to, b));
        keys.retain(|k| k.time >= from - keys::SAME_TIME && k.time <= to + keys::SAME_TIME);
        for k in keys.iter_mut() {
            k.time = (k.time - from).max(0.0);
        }
    }
    let all = |c: &mut Clip| {
        c.tracks
            .iter_mut()
            .chain(c.layers.iter_mut().flat_map(|l| l.tracks.iter_mut()))
            .for_each(|t| {
                let (ta, tb) = (t.sample_translation(from), t.sample_translation(to));
                let (ra, rb) = (t.sample_rotation(from), t.sample_rotation(to));
                let (sa, sb) = (t.sample_scale(from), t.sample_scale(to));
                cut(&mut t.translation, ta, tb, from, to);
                cut(&mut t.rotation, ra, rb, from, to);
                cut(&mut t.scale, sa, sb, from, to);
            });
    };
    all(clip);
    clip.length = to - from;
}
