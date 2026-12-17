use tf_core::glam::{Mat4, Vec3};

/// One object vertex, laid out to upload straight to the GPU.
/// Colours are linear RGB (not sRGB).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ObjectVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

/// A triangle mesh with a colour per vertex. Units are metres, +Y is up, and
/// the origin is the point that sits on the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub vertices: Vec<ObjectVertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Smallest box around the mesh, as (min, max). Zero for an empty mesh.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        if self.vertices.is_empty() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        self.vertices.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(lo, hi), v| {
                let p = Vec3::from(v.position);
                (lo.min(p), hi.max(p))
            },
        )
    }

    /// Height from the lowest to the highest point, in metres.
    pub fn height(&self) -> f32 {
        let (lo, hi) = self.bounds();
        hi.y - lo.y
    }

    /// Move the mesh so its lowest point is at y = 0 and it is centred on x and z.
    pub fn sit_on_ground(&mut self) {
        let (lo, hi) = self.bounds();
        let shift = Vec3::new(-(lo.x + hi.x) * 0.5, -lo.y, -(lo.z + hi.z) * 0.5);
        for v in &mut self.vertices {
            v.position = (Vec3::from(v.position) + shift).to_array();
        }
    }
}

/// Builds low-poly meshes out of flat-shaded triangles.
#[derive(Clone, Default)]
pub struct MeshBuilder {
    mesh: MeshData,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn finish(self) -> MeshData {
        self.mesh
    }

    /// One flat triangle, counter-clockwise when seen from the front.
    pub fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Vec3) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let base = self.mesh.vertices.len() as u32;
        for p in [a, b, c] {
            self.mesh.vertices.push(ObjectVertex {
                position: p.to_array(),
                normal: n.to_array(),
                color: color.to_array(),
            });
        }
        self.mesh
            .indices
            .extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// A triangle visible from both sides (for thin things like grass blades).
    pub fn two_sided(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Vec3) {
        self.triangle(a, b, c, color);
        self.triangle(a, c, b, color);
    }

    /// A cone with its base centred on `base`, pointing up.
    pub fn cone(&mut self, base: Vec3, radius: f32, height: f32, sides: u32, color: Vec3) {
        let tip = base + Vec3::Y * height;
        for i in 0..sides {
            let (p0, p1) = (
                ring(base, radius, i, sides),
                ring(base, radius, i + 1, sides),
            );
            self.triangle(p0, p1, tip, color);
            self.triangle(base, p1, p0, color * 0.8);
        }
    }

    /// An upright cylinder (or a tapered one when the radii differ).
    #[allow(clippy::too_many_arguments)]
    pub fn cylinder(
        &mut self,
        base: Vec3,
        bottom_radius: f32,
        top_radius: f32,
        height: f32,
        sides: u32,
        side_color: Vec3,
        top_color: Vec3,
    ) {
        let top = base + Vec3::Y * height;
        for i in 0..sides {
            let b0 = ring(base, bottom_radius, i, sides);
            let b1 = ring(base, bottom_radius, i + 1, sides);
            let t0 = ring(top, top_radius, i, sides);
            let t1 = ring(top, top_radius, i + 1, sides);
            self.triangle(b0, b1, t1, side_color);
            self.triangle(b0, t1, t0, side_color);
            self.triangle(top, t0, t1, top_color);
        }
    }

    /// A rounded low-poly lump: a once-divided icosahedron, squashed by
    /// `scale` and roughened by `jitter` (0 = smooth ball).
    pub fn blob(&mut self, center: Vec3, scale: Vec3, jitter: f32, seed: u64, color: Vec3) {
        let (points, faces) = icosphere();
        let mut rng = tf_core::Rng::new(seed);
        let points: Vec<Vec3> = points
            .iter()
            .map(|p| center + *p * scale * (1.0 + rng.range(-jitter, jitter)))
            .collect();
        for [a, b, c] in faces {
            // Slight colour variation per face reads well in low poly.
            let shade = 1.0 + rng.range(-0.06, 0.06);
            self.triangle(points[a], points[b], points[c], color * shade);
        }
    }

    /// Add another mesh, moved by `transform`.
    pub fn append(&mut self, other: &MeshData, transform: Mat4) {
        let base = self.mesh.vertices.len() as u32;
        for v in &other.vertices {
            self.mesh.vertices.push(ObjectVertex {
                position: transform
                    .transform_point3(Vec3::from(v.position))
                    .to_array(),
                normal: transform
                    .transform_vector3(Vec3::from(v.normal))
                    .normalize_or(Vec3::Y)
                    .to_array(),
                color: v.color,
            });
        }
        self.mesh
            .indices
            .extend(other.indices.iter().map(|i| i + base));
    }
}

fn ring(center: Vec3, radius: f32, i: u32, sides: u32) -> Vec3 {
    let a = i as f32 / sides as f32 * std::f32::consts::TAU;
    center + Vec3::new(a.cos(), 0.0, -a.sin()) * radius
}

/// Unit sphere: an icosahedron with each face split into four.
fn icosphere() -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut points: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let faces: [[usize; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let mut cache = std::collections::HashMap::new();
    let mut midpoint = |a: usize, b: usize, points: &mut Vec<Vec3>| {
        *cache.entry((a.min(b), a.max(b))).or_insert_with(|| {
            points.push(((points[a] + points[b]) * 0.5).normalize());
            points.len() - 1
        })
    };
    let mut out = Vec::with_capacity(80);
    for [a, b, c] in faces {
        let ab = midpoint(a, b, &mut points);
        let bc = midpoint(b, c, &mut points);
        let ca = midpoint(c, a, &mut points);
        out.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
    }
    (points, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_faces_point_outward() {
        let mut b = MeshBuilder::new();
        b.blob(Vec3::ZERO, Vec3::ONE, 0.0, 1, Vec3::ONE);
        let mesh = b.finish();
        assert_eq!(mesh.triangle_count(), 80);
        for tri in mesh.indices.chunks(3) {
            let v = &mesh.vertices[tri[0] as usize];
            assert!(Vec3::from(v.normal).dot(Vec3::from(v.position)) > 0.0);
        }
    }

    #[test]
    fn cone_sides_face_outward() {
        let mut b = MeshBuilder::new();
        b.cone(Vec3::ZERO, 1.0, 2.0, 6, Vec3::ONE);
        let mesh = b.finish();
        // Side triangles come first in each pair.
        for tri in mesh.indices.chunks(6) {
            let v = &mesh.vertices[tri[0] as usize];
            let n = Vec3::from(v.normal);
            let p = Vec3::from(v.position);
            assert!(n.dot(Vec3::new(p.x, 0.0, p.z)) > 0.0, "side faces inward");
        }
    }

    #[test]
    fn sit_on_ground_moves_base_to_origin() {
        let mut b = MeshBuilder::new();
        b.blob(Vec3::new(5.0, 3.0, -2.0), Vec3::ONE, 0.0, 1, Vec3::ONE);
        let mut mesh = b.finish();
        mesh.sit_on_ground();
        let (lo, hi) = mesh.bounds();
        assert!(lo.y.abs() < 1e-5);
        assert!((lo.x + hi.x).abs() < 1e-5 && (lo.z + hi.z).abs() < 1e-5);
    }
}
