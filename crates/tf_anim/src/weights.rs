//! Automatic skin weights: decides which bones move which part of the model.
//!
//! Each vertex follows the bones closest to it, with closer bones pulling
//! harder. Bones on one side of the body never pull on the other side, and
//! the result is smoothed across the surface so joints bend softly.

use crate::mesh::{Mesh, Skin, top_four};
use crate::pose::Pose;
use crate::rig::distance_to_segment;
use crate::skeleton::{Side, Skeleton};
use glam::Vec3;
use std::collections::HashMap;

/// Settings for [`auto_weights`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightOptions {
    /// How softly bones blend into each other, 0 (sharp) to 1 (very soft).
    pub softness: f32,
}

impl Default for WeightOptions {
    fn default() -> Self {
        Self { softness: 0.5 }
    }
}

/// Work out skin weights for `mesh` from the skeleton's rest pose.
pub fn auto_weights(mesh: &Mesh, skeleton: &Skeleton, options: WeightOptions) -> Skin {
    let n = mesh.vertex_count();
    let inverse_bind = skeleton.inverse_bind();
    if skeleton.is_empty() {
        return Skin::default();
    }
    let segments = Pose::rest(skeleton).bone_segments(skeleton);
    let (lo, hi) = mesh.bounds();
    let scale = (hi - lo).max_element().max(1e-3);
    let center_x = skeleton
        .bones
        .iter()
        .position(|b| b.parent.is_none())
        .map_or((lo.x + hi.x) * 0.5, |r| segments[r].0.x);
    let side_margin = 0.02 * scale;
    let eps = (0.01 * scale).powi(2);
    let deforming: Vec<usize> = (0..skeleton.len())
        .filter(|&i| skeleton.bones[i].deform)
        .collect();

    // Merge vertices that sit in the same spot (seams), so both halves of a
    // seam get the same weights.
    let (group_of, group_pos, groups) = weld(&mesh.positions, scale * 1e-5);
    let mut raw: Vec<Vec<(usize, f32)>> = group_pos
        .iter()
        .map(|&p| {
            let mut ws: Vec<(usize, f32)> = deforming
                .iter()
                .filter(|&&b| allowed_side(skeleton.bones[b].side, p.x, center_x, side_margin))
                .map(|&b| {
                    let d = distance_to_segment(p, segments[b].0, segments[b].1);
                    (b, 1.0 / (d * d + eps).powi(2))
                })
                .collect();
            if ws.is_empty() {
                ws = deforming.iter().map(|&b| (b, 1.0)).collect();
            }
            normalize_top(&mut ws, 6);
            ws
        })
        .collect();

    // Smooth across neighbouring vertices.
    let mut neighbours: Vec<Vec<usize>> = vec![Vec::new(); groups];
    for [a, b, c] in mesh.triangles() {
        let (a, b, c) = (group_of[a], group_of[b], group_of[c]);
        for (x, y) in [(a, b), (b, c), (c, a)] {
            if x != y {
                neighbours[x].push(y);
                neighbours[y].push(x);
            }
        }
    }
    for list in &mut neighbours {
        list.sort_unstable();
        list.dedup();
    }
    let passes = (options.softness.clamp(0.0, 1.0) * 6.0).round() as usize;
    for _ in 0..passes {
        let next: Vec<Vec<(usize, f32)>> = (0..groups)
            .map(|g| {
                if neighbours[g].is_empty() {
                    return raw[g].clone();
                }
                let mut sum: HashMap<usize, f32> = HashMap::new();
                for &(b, w) in &raw[g] {
                    *sum.entry(b).or_default() += w * 0.5;
                }
                let share = 0.5 / neighbours[g].len() as f32;
                for &nb in &neighbours[g] {
                    for &(b, w) in &raw[nb] {
                        *sum.entry(b).or_default() += w * share;
                    }
                }
                let p = group_pos[g];
                let mut ws: Vec<(usize, f32)> = sum
                    .into_iter()
                    .filter(|&(b, _)| {
                        allowed_side(skeleton.bones[b].side, p.x, center_x, side_margin)
                    })
                    .collect();
                if ws.is_empty() {
                    return raw[g].clone();
                }
                normalize_top(&mut ws, 6);
                ws
            })
            .collect();
        raw = next;
    }

    let mut joints = Vec::with_capacity(n);
    let mut weights = Vec::with_capacity(n);
    for g in group_of {
        let (j, w) = top_four(raw[g].iter().copied());
        joints.push(j);
        weights.push(w);
    }
    Skin {
        joints,
        weights,
        inverse_bind,
    }
}

fn allowed_side(side: Side, x: f32, center_x: f32, margin: f32) -> bool {
    match side {
        Side::Middle => true,
        Side::Left => x > center_x - margin,
        Side::Right => x < center_x + margin,
    }
}

fn normalize_top(ws: &mut Vec<(usize, f32)>, keep: usize) {
    ws.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    ws.truncate(keep);
    let sum: f32 = ws.iter().map(|w| w.1).sum();
    if sum > 0.0 {
        for w in ws.iter_mut() {
            w.1 /= sum;
        }
    }
}

/// Group vertices that share a position. Returns the group of each vertex,
/// each group's position, and the number of groups.
fn weld(positions: &[Vec3], tolerance: f32) -> (Vec<usize>, Vec<Vec3>, usize) {
    let cell = tolerance.max(1e-7);
    let mut map: HashMap<[i64; 3], usize> = HashMap::new();
    let mut group_of = Vec::with_capacity(positions.len());
    let mut group_pos = Vec::new();
    for p in positions {
        let key = [
            (p.x / cell).round() as i64,
            (p.y / cell).round() as i64,
            (p.z / cell).round() as i64,
        ];
        let g = *map.entry(key).or_insert_with(|| {
            group_pos.push(*p);
            group_pos.len() - 1
        });
        group_of.push(g);
    }
    let groups = group_pos.len();
    (group_of, group_pos, groups)
}
