//! Shared helpers for the mesh tools: join corners that sit at the same place
//! into one point, and build a drawable mesh back from points and triangles.
//!
//! [`MeshData`] stores a separate vertex for every normal and colour, so two
//! triangles that touch often do not share a vertex. The tools need to know
//! which triangles touch, so they work on [`Welded`] points instead and keep
//! each triangle's own corner colours on the side.

use crate::{MeshData, ObjectVertex};
use std::collections::HashMap;
use tf_core::glam::Vec3;

/// Corners closer than this (metres) count as the same point.
pub(crate) const SAME_POINT: f32 = 1e-5;

/// Triangles over shared points, with each corner's colour kept.
#[derive(Clone, Debug, Default)]
pub(crate) struct Welded {
    pub points: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
    /// Linear RGB colour of each triangle's three corners.
    pub colors: Vec<[Vec3; 3]>,
}

fn grid_key(p: Vec3, cell: f32) -> (i64, i64, i64) {
    (
        (p.x / cell).round() as i64,
        (p.y / cell).round() as i64,
        (p.z / cell).round() as i64,
    )
}

impl Welded {
    /// Join corners at the same place. Triangles whose corners land on fewer
    /// than three different points are left out.
    pub fn from_mesh(mesh: &MeshData) -> Self {
        let mut index: HashMap<(i64, i64, i64), u32> = HashMap::new();
        let mut points = Vec::new();
        let remap: Vec<u32> = mesh
            .vertices
            .iter()
            .map(|v| {
                let p = Vec3::from(v.position);
                *index.entry(grid_key(p, SAME_POINT)).or_insert_with(|| {
                    points.push(p);
                    points.len() as u32 - 1
                })
            })
            .collect();
        let mut out = Welded {
            points,
            ..Default::default()
        };
        for tri in mesh.indices.chunks_exact(3) {
            let t = [tri[0], tri[1], tri[2]].map(|i| remap[i as usize]);
            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                continue;
            }
            out.tris.push(t);
            out.colors.push(
                [tri[0], tri[1], tri[2]].map(|i| Vec3::from(mesh.vertices[i as usize].color)),
            );
        }
        out
    }

    /// Area-weighted face normal (length is twice the area).
    pub fn face_normal(&self, t: usize) -> Vec3 {
        let [a, b, c] = self.tris[t].map(|i| self.points[i as usize]);
        (b - a).cross(c - a)
    }

    /// For each point, the triangles that use it.
    pub fn point_tris(&self) -> Vec<Vec<u32>> {
        let mut out = vec![Vec::new(); self.points.len()];
        for (t, tri) in self.tris.iter().enumerate() {
            for &p in tri {
                out[p as usize].push(t as u32);
            }
        }
        out
    }
}

/// How to give a rebuilt mesh its normals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shading {
    /// One normal per triangle: the sharp low-poly look.
    Flat,
    /// Average the normals of neighbouring triangles that meet at less than
    /// this angle (degrees); sharper edges stay sharp.
    Smooth(f32),
}

/// True when nearly every triangle's corners use the triangle's own normal,
/// as in the built-in low-poly objects.
pub(crate) fn looks_flat(mesh: &MeshData) -> bool {
    let mut flat = 0usize;
    let mut total = 0usize;
    for tri in mesh.indices.chunks_exact(3) {
        let v = [tri[0], tri[1], tri[2]].map(|i| &mesh.vertices[i as usize]);
        let p = v.map(|v| Vec3::from(v.position));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.length_squared() < 1e-20 {
            continue;
        }
        let n = n.normalize();
        total += 1;
        if v.iter().all(|v| Vec3::from(v.normal).dot(n) > 0.999) {
            flat += 1;
        }
    }
    total == 0 || flat * 10 >= total * 9
}

/// The shading that keeps a mesh looking as it does now.
pub(crate) fn shading_of(mesh: &MeshData) -> Shading {
    if looks_flat(mesh) {
        Shading::Flat
    } else {
        Shading::Smooth(60.0)
    }
}

/// Build a drawable mesh. Corners that share a point, a normal and a colour
/// become one vertex. Triangles with no area are left out.
pub(crate) fn build_mesh(w: &Welded, shading: Shading) -> MeshData {
    let normals: Vec<Vec3> = (0..w.tris.len()).map(|t| w.face_normal(t)).collect();
    let units: Vec<Vec3> = normals.iter().map(|n| n.normalize_or_zero()).collect();
    let around = match shading {
        Shading::Smooth(_) => w.point_tris(),
        Shading::Flat => Vec::new(),
    };
    let mut mesh = MeshData::default();
    let mut seen: HashMap<(u32, [i32; 3], [u32; 3]), u32> = HashMap::new();
    for (t, tri) in w.tris.iter().enumerate() {
        if units[t] == Vec3::ZERO {
            continue;
        }
        for (k, &p) in tri.iter().enumerate() {
            let normal = match shading {
                Shading::Flat => units[t],
                Shading::Smooth(angle) => {
                    let cos = angle.to_radians().cos();
                    around[p as usize]
                        .iter()
                        .filter(|&&s| units[s as usize].dot(units[t]) >= cos - 1e-6)
                        .map(|&s| normals[s as usize])
                        .sum::<Vec3>()
                        .normalize_or(units[t])
                }
            };
            let color = w.colors[t][k];
            let key = (
                p,
                (normal * 1000.0).round().as_ivec3().to_array(),
                color.to_array().map(f32::to_bits),
            );
            let index = *seen.entry(key).or_insert_with(|| {
                mesh.vertices.push(ObjectVertex {
                    position: w.points[p as usize].to_array(),
                    normal: normal.to_array(),
                    color: color.to_array(),
                });
                mesh.vertices.len() as u32 - 1
            });
            mesh.indices.push(index);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MeshBuilder;

    #[test]
    fn welding_joins_touching_triangles() {
        let mut b = MeshBuilder::new();
        b.cone(Vec3::ZERO, 1.0, 2.0, 6, Vec3::ONE);
        let mesh = b.finish();
        assert_eq!(mesh.vertices.len(), 36);
        let w = Welded::from_mesh(&mesh);
        // Base centre, tip and six around the rim.
        assert_eq!(w.points.len(), 8);
        assert_eq!(w.tris.len(), 12);
    }

    #[test]
    fn flat_rebuild_keeps_the_look() {
        let mut b = MeshBuilder::new();
        b.blob(Vec3::ZERO, Vec3::ONE, 0.2, 3, Vec3::new(0.3, 0.5, 0.2));
        let mesh = b.finish();
        assert!(looks_flat(&mesh));
        let again = build_mesh(&Welded::from_mesh(&mesh), Shading::Flat);
        assert_eq!(again.triangle_count(), mesh.triangle_count());
        assert!(looks_flat(&again));
        // Colours per corner are kept.
        let mut a: Vec<_> = mesh.vertices.iter().map(|v| v.color).collect();
        let mut b: Vec<_> = again.vertices.iter().map(|v| v.color).collect();
        a.sort_by(|x, y| x.partial_cmp(y).unwrap());
        a.dedup();
        b.sort_by(|x, y| x.partial_cmp(y).unwrap());
        b.dedup();
        assert_eq!(a, b);
    }

    #[test]
    fn smooth_rebuild_shares_vertices_on_round_parts() {
        let mut b = MeshBuilder::new();
        b.blob(Vec3::ZERO, Vec3::ONE, 0.0, 1, Vec3::ONE);
        let mut mesh = b.finish();
        // One colour all over, so nothing but shading splits the corners.
        for v in &mut mesh.vertices {
            v.color = [1.0; 3];
        }
        let smooth = build_mesh(&Welded::from_mesh(&mesh), Shading::Smooth(60.0));
        assert_eq!(smooth.vertices.len(), 42);
        assert!(!looks_flat(&smooth));
        for v in &smooth.vertices {
            let p = Vec3::from(v.position).normalize();
            assert!(Vec3::from(v.normal).dot(p) > 0.95);
        }
    }
}
