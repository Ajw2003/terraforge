use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

/// A triangle mesh in model space (metres, Y up, facing +Z).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Linear RGB, one per vertex. Comes from vertex colours or material colours.
    pub colors: Vec<[f32; 3]>,
    /// Three per triangle.
    pub indices: Vec<u32>,
}

/// Which bones pull on each vertex, and how much. Up to four bones per vertex,
/// as glTF and Unity expect.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Skin {
    pub joints: Vec<[u16; 4]>,
    /// Each row adds up to 1.
    pub weights: Vec<[f32; 4]>,
    /// One per bone: model space to bone rest space.
    pub inverse_bind: Vec<Mat4>,
}

pub const DEFAULT_COLOR: [f32; 3] = [0.62, 0.60, 0.56];

impl Mesh {
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn triangles(&self) -> impl Iterator<Item = [usize; 3]> + '_ {
        self.indices
            .chunks_exact(3)
            .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
    }

    /// Smallest box around the mesh: (min, max).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.positions.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        )
    }

    /// Fill in missing colours and normals, and drop broken triangles.
    pub fn tidy(&mut self) {
        let n = self.positions.len();
        self.indices = self
            .triangles()
            .filter(|t| t.iter().all(|&i| i < n))
            .flatten()
            .map(|i| i as u32)
            .collect();
        if self.colors.len() != n {
            self.colors = vec![DEFAULT_COLOR; n];
        }
        if self.normals.len() != n || self.normals.iter().any(|v| !v.is_finite()) {
            self.recompute_normals();
        }
    }

    /// Smooth normals, averaged from the triangles around each vertex.
    pub fn recompute_normals(&mut self) {
        let mut normals = vec![Vec3::ZERO; self.positions.len()];
        for [a, b, c] in self.triangles() {
            let n = (self.positions[b] - self.positions[a])
                .cross(self.positions[c] - self.positions[a]);
            normals[a] += n;
            normals[b] += n;
            normals[c] += n;
        }
        self.normals = normals
            .into_iter()
            .map(|n| n.normalize_or(Vec3::Y))
            .collect();
    }

    /// Move and scale every vertex.
    pub fn transform(&mut self, m: Mat4) {
        for p in &mut self.positions {
            *p = m.transform_point3(*p);
        }
        let nm = m.inverse().transpose();
        for n in &mut self.normals {
            *n = nm.transform_vector3(*n).normalize_or(Vec3::Y);
        }
        if m.determinant() < 0.0 {
            for t in self.indices.chunks_exact_mut(3) {
                t.swap(1, 2);
            }
        }
    }

    /// Add another mesh's triangles to this one.
    pub fn append(&mut self, other: &Mesh) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.colors.extend_from_slice(&other.colors);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// Evenly spread points over the surface, `count` of them, always the same
    /// for the same mesh. Low-poly models have few vertices, so shape guesses
    /// use these points instead.
    pub fn surface_samples(&self, count: usize) -> Vec<Vec3> {
        let tris: Vec<[usize; 3]> = self.triangles().collect();
        let areas: Vec<f32> = tris
            .iter()
            .map(|&[a, b, c]| {
                (self.positions[b] - self.positions[a])
                    .cross(self.positions[c] - self.positions[a])
                    .length()
                    * 0.5
            })
            .collect();
        let total: f32 = areas.iter().sum();
        if total <= 0.0 || !total.is_finite() {
            return self.positions.clone();
        }
        let mut out = Vec::with_capacity(count + tris.len());
        let mut rng = 0x9E37_79B9u32;
        let mut next = move || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng as f32) / (u32::MAX as f32)
        };
        let mut carry = 0.0;
        for (&[a, b, c], area) in tris.iter().zip(&areas) {
            carry += area / total * count as f32;
            while carry >= 1.0 {
                carry -= 1.0;
                let (mut u, mut v) = (next(), next());
                if u + v > 1.0 {
                    u = 1.0 - u;
                    v = 1.0 - v;
                }
                let (pa, pb, pc) = (self.positions[a], self.positions[b], self.positions[c]);
                out.push(pa + (pb - pa) * u + (pc - pa) * v);
            }
        }
        out.extend_from_slice(&self.positions);
        out
    }
}

impl Skin {
    pub fn is_valid_for(&self, mesh: &Mesh, bone_count: usize) -> bool {
        self.joints.len() == mesh.vertex_count()
            && self.weights.len() == mesh.vertex_count()
            && self.inverse_bind.len() == bone_count
            && self
                .joints
                .iter()
                .flatten()
                .all(|&j| (j as usize) < bone_count)
    }

    /// Positions and normals of `mesh` moved by the bones.
    /// `skin_matrices` comes from [`crate::Pose::skin_matrices`].
    pub fn deform(&self, mesh: &Mesh, skin_matrices: &[Mat4]) -> (Vec<Vec3>, Vec<Vec3>) {
        let mut positions = Vec::with_capacity(mesh.vertex_count());
        let mut normals = Vec::with_capacity(mesh.vertex_count());
        for (i, (p, n)) in mesh.positions.iter().zip(&mesh.normals).enumerate() {
            let mut m = Mat4::ZERO;
            for k in 0..4 {
                let w = self.weights[i][k];
                if w > 0.0 {
                    m += skin_matrices[self.joints[i][k] as usize] * w;
                }
            }
            positions.push(m.transform_point3(*p));
            normals.push(m.transform_vector3(*n).normalize_or(*n));
        }
        (positions, normals)
    }

    /// The bone that pulls hardest on each vertex.
    pub fn strongest_bone(&self) -> Vec<usize> {
        self.joints
            .iter()
            .zip(&self.weights)
            .map(|(j, w)| {
                let k = (0..4).max_by(|&a, &b| w[a].total_cmp(&w[b])).unwrap_or(0);
                j[k] as usize
            })
            .collect()
    }

    /// How much `bone` pulls on each vertex, 0 to 1.
    pub fn influence_of(&self, bone: usize) -> Vec<f32> {
        self.joints
            .iter()
            .zip(&self.weights)
            .map(|(j, w)| {
                (0..4)
                    .filter(|&k| j[k] as usize == bone)
                    .map(|k| w[k])
                    .sum()
            })
            .collect()
    }
}

/// Keep the four biggest weights and make them add up to 1.
pub fn top_four(weights: impl Iterator<Item = (usize, f32)>) -> ([u16; 4], [f32; 4]) {
    let mut best: [(usize, f32); 4] = [(0, 0.0); 4];
    for (j, w) in weights {
        // Also skips NaN weights.
        if w.is_nan() || w <= best[3].1 {
            continue;
        }
        best[3] = (j, w);
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
    }
    let sum: f32 = best.iter().map(|b| b.1).sum();
    let mut joints = [0u16; 4];
    let mut out = [0.0f32; 4];
    if sum <= 0.0 {
        out[0] = 1.0;
        joints[0] = best[0].0 as u16;
        return (joints, out);
    }
    for k in 0..4 {
        joints[k] = best[k].0 as u16;
        out[k] = best[k].1 / sum;
    }
    (joints, out)
}
