//! Retargeting: playing a clip made for one character on another, whose
//! bones may have other names, other lengths and another rest pose.
//!
//! 1. [`auto_map`] pairs the bones: same name first, then the same Unity
//!    Humanoid slot (so Mixamo's `mixamorig:LeftForeArm` meets TerraForge's
//!    `LeftLowerArm`), then the same plain label.
//! 2. [`retarget_clip`] samples the source clip and, for every paired bone,
//!    copies how far the bone has turned from its rest pose *in model space*.
//!    So it does not matter how each skeleton's bones are turned inside.
//!    With `match_rest`, each target bone is first turned to point the way
//!    the source bone points at rest, so an A-pose rig plays a T-pose clip
//!    with its arms where the clip means them.
//! 3. The body's travel and bob are scaled by the ratio of hip heights, so a
//!    child-sized character takes child-sized steps.

use crate::bake;
use crate::clip::{Clip, Interpolation, Key, Track};
use crate::motion::body_bone;
use crate::names;
use crate::pose::{Pose, rotation_of};
use crate::skeleton::Skeleton;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Which source bone drives which target bone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BoneMap {
    /// (source bone index, target bone index)
    pub pairs: Vec<(usize, usize)>,
}

impl BoneMap {
    pub fn source_of(&self, target: usize) -> Option<usize> {
        self.pairs.iter().find(|p| p.1 == target).map(|p| p.0)
    }

    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Target bones nothing drives (they follow their parent).
    pub fn unmatched(&self, target: &Skeleton) -> Vec<usize> {
        (0..target.len())
            .filter(|&i| self.source_of(i).is_none())
            .collect()
    }
}

fn humanoid(skel: &Skeleton, i: usize) -> Option<String> {
    let b = &skel.bones[i];
    b.unity
        .clone()
        .or_else(|| names::humanoid_name(&b.name).map(String::from))
}

fn simple(s: &str) -> String {
    s.rsplit([':', '|'])
        .next()
        .unwrap_or(s)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Pair the bones of two skeletons.
pub fn auto_map(source: &Skeleton, target: &Skeleton) -> BoneMap {
    let mut pairs = Vec::new();
    let mut used = vec![false; source.len()];
    for t in 0..target.len() {
        let tb = &target.bones[t];
        let by = |f: &dyn Fn(usize) -> bool| (0..source.len()).find(|&s| !used[s] && f(s));
        let found = by(&|s| source.bones[s].name == tb.name)
            .or_else(|| {
                let h = humanoid(target, t)?;
                by(&|s| humanoid(source, s).as_deref() == Some(h.as_str()))
            })
            .or_else(|| {
                let n = simple(&tb.name);
                by(&|s| simple(&source.bones[s].name) == n)
            })
            .or_else(|| by(&|s| !tb.label.is_empty() && source.bones[s].label == tb.label));
        if let Some(s) = found {
            used[s] = true;
            pairs.push((s, t));
        }
    }
    BoneMap { pairs }
}

/// Settings for [`retarget_clip`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RetargetOptions {
    /// Keys per second in the new clip, on top of the source clip's own keys.
    pub fps: f32,
    /// Turn each target bone to point like the source bone at rest first.
    pub match_rest: bool,
    /// Scale the body's travel and bob by the ratio of hip heights.
    pub scale_travel: bool,
}

impl Default for RetargetOptions {
    fn default() -> Self {
        Self {
            fps: 30.0,
            match_rest: true,
            scale_travel: true,
        }
    }
}

/// Model-space direction each bone points at rest (start to tip), if it has length.
fn rest_directions(skel: &Skeleton) -> Vec<Option<Vec3>> {
    Pose::rest(skel)
        .bone_segments(skel)
        .iter()
        .map(|(a, b)| (*b - *a).try_normalize())
        .collect()
}

fn hip_height(skel: &Skeleton) -> Option<f32> {
    let hips = body_bone(skel)?;
    let h = Pose::rest(skel).joint_positions(skel)[hips].y;
    (h > 1e-4).then_some(h)
}

/// The pose of `target` that matches `source_pose` of `source`.
pub fn retarget_pose(
    source: &Skeleton,
    source_pose: &Pose,
    target: &Skeleton,
    map: &BoneMap,
    options: &RetargetOptions,
) -> Pose {
    Retargeter::new(source, target, map, options).pose(source_pose)
}

struct Retargeter<'a> {
    source: &'a Skeleton,
    target: &'a Skeleton,
    map: &'a BoneMap,
    src_rest_rot: Vec<Quat>,
    src_rest_pos: Vec<Vec3>,
    dst_rest_rot: Vec<Quat>,
    dst_rest_world: Vec<glam::Mat4>,
    /// Per target bone: turn that points it like its source bone at rest.
    fix: Vec<Quat>,
    scale: f32,
    src_body: Option<usize>,
    dst_body: Option<usize>,
}

impl<'a> Retargeter<'a> {
    fn new(
        source: &'a Skeleton,
        target: &'a Skeleton,
        map: &'a BoneMap,
        options: &RetargetOptions,
    ) -> Self {
        let src_rest = source.rest_world();
        let dst_rest_world = target.rest_world();
        let src_dirs = rest_directions(source);
        let dst_dirs = rest_directions(target);
        let fix = (0..target.len())
            .map(|t| {
                if !options.match_rest {
                    return Quat::IDENTITY;
                }
                let Some(s) = map.source_of(t) else {
                    return Quat::IDENTITY;
                };
                match (dst_dirs[t], src_dirs[s]) {
                    (Some(d), Some(sd)) => Quat::from_rotation_arc(d, sd),
                    _ => Quat::IDENTITY,
                }
            })
            .collect();
        let scale = if options.scale_travel {
            match (hip_height(source), hip_height(target)) {
                (Some(s), Some(t)) => t / s,
                _ => 1.0,
            }
        } else {
            1.0
        };
        Self {
            source,
            target,
            map,
            src_rest_rot: src_rest.iter().map(|m| rotation_of(*m)).collect(),
            src_rest_pos: src_rest.iter().map(|m| m.w_axis.truncate()).collect(),
            dst_rest_rot: dst_rest_world.iter().map(|m| rotation_of(*m)).collect(),
            dst_rest_world,
            fix,
            scale,
            src_body: body_bone(source),
            dst_body: body_bone(target),
        }
    }

    fn pose(&self, src: &Pose) -> Pose {
        let src_world = src.world(self.source);
        let mut out = Pose::rest(self.target);
        // World rotations of the target as they are worked out, parents first.
        let mut world_rot: Vec<Quat> = Vec::with_capacity(self.target.len());
        let mut world_mat: Vec<glam::Mat4> = Vec::with_capacity(self.target.len());
        for t in 0..self.target.len() {
            let bone = &self.target.bones[t];
            let parent_rot = bone.parent.map_or(Quat::IDENTITY, |p| world_rot[p]);
            let rot = match self.map.source_of(t) {
                Some(s) => {
                    let turned = rotation_of(src_world[s]) * self.src_rest_rot[s].inverse();
                    (turned * self.fix[t] * self.dst_rest_rot[t]).normalize()
                }
                None => (parent_rot * bone.rest.rotation).normalize(),
            };
            out.local[t].rotation = (parent_rot.inverse() * rot).normalize();
            // Body travel and bob, scaled.
            if Some(t) == self.dst_body
                && let Some(sb) = self.src_body
            {
                let moved = (src_world[sb].w_axis.truncate() - self.src_rest_pos[sb]) * self.scale;
                let goal = self.dst_rest_world[t].w_axis.truncate() + moved;
                let parent_mat = bone.parent.map_or(glam::Mat4::IDENTITY, |p| world_mat[p]);
                out.local[t].translation = parent_mat.inverse().transform_point3(goal);
            }
            let local = out.local[t].matrix();
            let m = bone.parent.map_or(local, |p| world_mat[p] * local);
            world_mat.push(m);
            world_rot.push(rot);
        }
        out
    }
}

/// `clip` (made for `source`) as a new clip for `target`. Keys are made at
/// the source clip's key times plus `options.fps` per second, as straight
/// lines, for every target bone that is driven. Layers are merged in first.
pub fn retarget_clip(
    clip: &Clip,
    source: &Skeleton,
    target: &Skeleton,
    map: &BoneMap,
    options: &RetargetOptions,
) -> Clip {
    let r = Retargeter::new(source, target, map, options);
    let times = bake::sample_times(clip, options.fps);
    let src_rest = Pose::rest(source);
    let poses: Vec<Pose> = times
        .iter()
        .map(|&t| r.pose(&clip.sample(source, &src_rest, t)))
        .collect();
    let mut tracks = Vec::new();
    for (t, bone) in target.bones.iter().enumerate() {
        if map.source_of(t).is_none() {
            continue;
        }
        let rotation: Vec<Key<Quat>> = times
            .iter()
            .zip(&poses)
            .map(|(&time, p)| Key::new(time, p.local[t].rotation))
            .collect();
        let translation = if Some(t) == r.dst_body {
            times
                .iter()
                .zip(&poses)
                .map(|(&time, p)| Key::new(time, p.local[t].translation))
                .collect()
        } else {
            Vec::new()
        };
        tracks.push(Track {
            bone: bone.name.clone(),
            translation,
            rotation,
            scale: Vec::new(),
            interpolation: Interpolation::Linear,
        });
    }
    Clip {
        name: clip.name.clone(),
        length: clip.length,
        looping: clip.looping,
        tracks,
        layers: Vec::new(),
    }
}
