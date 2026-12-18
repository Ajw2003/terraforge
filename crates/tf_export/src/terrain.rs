//! The ground as a mesh for a [`Scene`].

use crate::scene::{MaterialId, Mesh};
use glam::Vec3;
use tf_terrain::{Heightmap, PaintLayers};

/// The terrain as triangles: one point per grid point (every `step`th
/// point, and always the last row and column), coloured by the paint
/// layers as the editor shows them, with texture positions across the
/// whole terrain ((0, 0) at the first grid point). The corner of the
/// terrain is at the origin and it grows along +X and +Z.
pub fn terrain_mesh(
    hm: &Heightmap,
    paint: &PaintLayers,
    step: usize,
    material: Option<MaterialId>,
) -> Mesh {
    let step = step.max(1);
    let (w, d, s) = (hm.width(), hm.depth(), hm.spacing());
    let picks = |n: usize| -> Vec<usize> {
        let mut v: Vec<usize> = (0..n).step_by(step).collect();
        if v.last() != Some(&(n - 1)) && n > 0 {
            v.push(n - 1);
        }
        v
    };
    let xs = picks(w);
    let zs = picks(d);
    let painted = paint.fits(hm);
    let mut mesh = Mesh {
        name: "Terrain".into(),
        material,
        ..Mesh::default()
    };
    let mut colors = Vec::with_capacity(xs.len() * zs.len());
    let mut uvs = Vec::with_capacity(xs.len() * zs.len());
    for &z in &zs {
        for &x in &xs {
            mesh.positions
                .push(Vec3::new(x as f32 * s, hm.get(x, z), z as f32 * s));
            mesh.normals.push(hm.normal(x, z));
            let c = if painted {
                paint.color(x, z)
            } else {
                [0.5, 0.5, 0.5]
            };
            colors.push([c[0], c[1], c[2], 1.0]);
            uvs.push([
                x as f32 / (w - 1).max(1) as f32,
                z as f32 / (d - 1).max(1) as f32,
            ]);
        }
    }
    let cols = xs.len() as u32;
    for zi in 0..zs.len().saturating_sub(1) as u32 {
        for xi in 0..cols.saturating_sub(1) {
            let i = zi * cols + xi;
            let right = i + 1;
            let below = i + cols;
            let diag = below + 1;
            mesh.indices
                .extend_from_slice(&[i, below, right, right, below, diag]);
        }
    }
    mesh.colors = Some(colors);
    mesh.uvs = Some(uvs);
    mesh
}

/// The smallest `step` that keeps the terrain under `max_points` points.
pub fn step_for(hm: &Heightmap, max_points: usize) -> usize {
    let mut step = 1;
    let count = |step: usize| hm.width().div_ceil(step) * hm.depth().div_ceil(step);
    while count(step) > max_points.max(4) && step < hm.width().max(hm.depth()) {
        step += 1;
    }
    step
}
