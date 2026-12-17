use bytemuck::{Pod, Zeroable};
use tf_core::glam::Vec3;

/// One plant mesh vertex, laid out to upload straight to the GPU.
/// Flat shaded: every triangle has its own three vertices.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default, Pod, Zeroable)]
pub struct FoliageVertex {
    /// Metres, the plant's root at (0, 0, 0), Y up.
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Linear RGB.
    pub color: [f32; 3],
    /// How freely this point moves in the wind: 0 at the root, 1 at the top.
    pub bend: f32,
}

/// Collects triangles with flat normals.
#[derive(Default)]
pub(crate) struct MeshBuilder {
    verts: Vec<FoliageVertex>,
}

impl MeshBuilder {
    /// A triangle whose normal follows the winding a -> b -> c
    /// (counter-clockwise seen from the side the normal points to).
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Vec3) {
        self.tri3(a, b, c, [color; 3]);
    }

    pub fn tri3(&mut self, a: Vec3, b: Vec3, c: Vec3, colors: [Vec3; 3]) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        for (p, col) in [a, b, c].into_iter().zip(colors) {
            self.verts.push(FoliageVertex {
                position: p.to_array(),
                normal: n.to_array(),
                color: col.to_array(),
                bend: 0.0,
            });
        }
    }

    /// A triangle on a closed shape: turned so its normal points away from `inside`.
    pub fn tri_out(&mut self, a: Vec3, b: Vec3, c: Vec3, inside: Vec3, color: Vec3) {
        let n = (b - a).cross(c - a);
        let centre = (a + b + c) / 3.0;
        if n.dot(centre - inside) < 0.0 {
            self.tri(a, c, b, color);
        } else {
            self.tri(a, b, c, color);
        }
    }

    /// Two triangles a-b-c-d, wound the same way.
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, colors: [Vec3; 4]) {
        self.tri3(a, b, c, [colors[0], colors[1], colors[2]]);
        self.tri3(a, c, d, [colors[0], colors[2], colors[3]]);
    }

    /// Set bend from height (0 at the root, 1 at the top) and return the vertices.
    pub fn finish(mut self) -> Vec<FoliageVertex> {
        let top = self
            .verts
            .iter()
            .map(|v| v.position[1])
            .fold(0.0f32, f32::max)
            .max(0.01);
        for v in &mut self.verts {
            v.bend = (v.position[1] / top).clamp(0.0, 1.0);
        }
        self.verts
    }
}

/// A small fixed random sequence, so meshes are the same on every run.
pub(crate) struct Lcg(u32);

impl Lcg {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453))
    }

    /// 0 to 1.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}
