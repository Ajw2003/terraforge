//! Turning clips into plain keys: layers merged in, and Smooth or Ease
//! shapes written as many straight-line keys. glTF (and so Unity's import)
//! only knows straight lines and jumps, and has no layers.

use crate::clip::{Clip, Interpolation, Key, Track, sort_unique};
use crate::pose::Pose;
use crate::skeleton::Skeleton;
use glam::{Quat, Vec3};

/// Keys per second used when a curve has to be written as straight lines.
pub const EXPORT_FPS: f32 = 30.0;

/// A clip with nothing glTF cannot hold: layers merged into the tracks, and
/// each track's keys either all straight lines or all jumps. The second
/// value of each pair is the glTF name of the track's shape.
pub fn for_gltf(clip: &Clip, skeleton: &Skeleton) -> (Clip, Vec<&'static str>) {
    let flat = merge_layers(clip, skeleton, EXPORT_FPS);
    let mut shapes = Vec::with_capacity(flat.tracks.len());
    let tracks = flat
        .tracks
        .iter()
        .map(|t| {
            let (track, shape) = plain_track(t, EXPORT_FPS);
            shapes.push(shape);
            track
        })
        .collect();
    (Clip { tracks, ..flat }, shapes)
}

/// One track with keys glTF can hold, and the glTF name of its shape.
pub fn plain_track(track: &Track, fps: f32) -> (Track, &'static str) {
    let shapes = track.shapes();
    if shapes.iter().all(|s| *s == Interpolation::Step) && !shapes.is_empty() {
        return (cleared(track, Interpolation::Step), "STEP");
    }
    if shapes.iter().all(|s| *s == Interpolation::Linear) {
        return (cleared(track, Interpolation::Linear), "LINEAR");
    }
    let own = track.interpolation;
    let out = Track {
        bone: track.bone.clone(),
        translation: plain_keys(&track.translation, own, fps, |t| {
            track.sample_translation(t).unwrap_or(Vec3::ZERO)
        }),
        rotation: plain_keys(&track.rotation, own, fps, |t| {
            track.sample_rotation(t).unwrap_or(Quat::IDENTITY)
        }),
        scale: plain_keys(&track.scale, own, fps, |t| {
            track.sample_scale(t).unwrap_or(Vec3::ONE)
        }),
        interpolation: Interpolation::Linear,
    };
    (out, "LINEAR")
}

fn cleared(track: &Track, shape: Interpolation) -> Track {
    fn clear<T: Copy>(keys: &[Key<T>]) -> Vec<Key<T>> {
        keys.iter().map(|k| Key::new(k.time, k.value)).collect()
    }
    Track {
        bone: track.bone.clone(),
        translation: clear(&track.translation),
        rotation: clear(&track.rotation),
        scale: clear(&track.scale),
        interpolation: shape,
    }
}

/// Straight-line keys that follow `keys`: each key, plus in-between keys at
/// `fps` along curved stretches, plus a key just before the next one after
/// a jump.
fn plain_keys<T: Copy>(
    keys: &[Key<T>],
    own: Interpolation,
    fps: f32,
    sample: impl Fn(f32) -> T,
) -> Vec<Key<T>> {
    let mut out = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        out.push(Key::new(k.time, k.value));
        let Some(next) = keys.get(i + 1) else { break };
        let gap = next.time - k.time;
        match k.shape.unwrap_or(own) {
            Interpolation::Linear => {}
            Interpolation::Step => {
                let just_before = next.time - (gap * 0.01).min(1e-3);
                if just_before > k.time {
                    out.push(Key::new(just_before, k.value));
                }
            }
            Interpolation::Smooth | Interpolation::Ease => {
                let steps = (gap * fps).ceil().max(1.0) as usize;
                for s in 1..steps {
                    let t = k.time + gap * s as f32 / steps as f32;
                    out.push(Key::new(t, sample(t)));
                }
            }
        }
    }
    out
}

/// Times to sample a clip at: every key, plus a grid at `fps`, plus the end.
pub fn sample_times(clip: &Clip, fps: f32) -> Vec<f32> {
    let mut times = clip.key_times();
    if clip.length > 0.0 && fps > 0.0 {
        let n = (clip.length * fps).round() as usize;
        times.extend((0..=n).map(|i| (i as f32 / fps).min(clip.length)));
        times.push(clip.length);
    }
    sort_unique(&mut times);
    times
}

/// The clip with its layers merged into its tracks (muted layers dropped).
/// A clip with no layers comes back unchanged.
pub fn merge_layers(clip: &Clip, skeleton: &Skeleton, fps: f32) -> Clip {
    if clip.layers.is_empty() {
        return clip.clone();
    }
    if clip.layers.iter().all(|l| l.muted) {
        return Clip {
            layers: Vec::new(),
            ..clip.clone()
        };
    }
    let times = sample_times(clip, fps);
    let rest = Pose::rest(skeleton);
    let poses: Vec<Pose> = times
        .iter()
        .map(|&t| clip.sample(skeleton, &rest, t))
        .collect();
    // Which parts any source keys, per bone.
    let mut parts: Vec<(usize, [bool; 3])> = Vec::new();
    let active = clip
        .layers
        .iter()
        .filter(|l| !l.muted)
        .flat_map(|l| &l.tracks);
    for track in clip.tracks.iter().chain(active) {
        let Some(bone) = skeleton.find(&track.bone) else {
            continue;
        };
        let has = [
            !track.translation.is_empty(),
            !track.rotation.is_empty(),
            !track.scale.is_empty(),
        ];
        match parts.iter_mut().find(|(b, _)| *b == bone) {
            Some((_, p)) => (0..3).for_each(|i| p[i] |= has[i]),
            None => parts.push((bone, has)),
        }
    }
    parts.sort_by_key(|(b, _)| *b);
    let tracks = parts
        .into_iter()
        .map(|(bone, [pos, rot, scale])| Track {
            bone: skeleton.bones[bone].name.clone(),
            translation: if pos {
                keyed(&times, &poses, |p| p.local[bone].translation)
            } else {
                Vec::new()
            },
            rotation: if rot {
                keyed(&times, &poses, |p| p.local[bone].rotation)
            } else {
                Vec::new()
            },
            scale: if scale {
                keyed(&times, &poses, |p| p.local[bone].scale)
            } else {
                Vec::new()
            },
            interpolation: Interpolation::Linear,
        })
        .collect();
    Clip {
        name: clip.name.clone(),
        length: clip.length,
        looping: clip.looping,
        tracks,
        layers: Vec::new(),
    }
}

fn keyed<T: Copy>(times: &[f32], poses: &[Pose], get: impl Fn(&Pose) -> T) -> Vec<Key<T>> {
    times
        .iter()
        .zip(poses)
        .map(|(&t, p)| Key::new(t, get(p)))
        .collect()
}
