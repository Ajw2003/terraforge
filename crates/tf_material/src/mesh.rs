//! Preview shapes: ball, box and flat square, with texture positions and
//! tangents laid out the way glTF does (texture position (0, 0) at the
//! top-left of a picture, normal maps green up).

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
pub struct PreviewVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// xyz: direction of increasing u. w: 1 or -1, so that
    /// cross(normal, tangent) * w points up the picture.
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
    pub color: [f32; 3],
}

#[derive(Clone, Debug, Default)]
pub struct PreviewMesh {
    pub vertices: Vec<PreviewVertex>,
    pub indices: Vec<u32>,
}

fn v(pos: [f32; 3], normal: [f32; 3], tangent: [f32; 3], uv: [f32; 2]) -> PreviewVertex {
    PreviewVertex {
        pos,
        normal,
        tangent: [tangent[0], tangent[1], tangent[2], 1.0],
        uv,
        color: [1.0; 3],
    }
}

/// Add a grid of quads whose rows run down the picture. Front faces are
/// counter-clockwise as seen from outside.
fn grid(mesh: &mut PreviewMesh, cols: u32, rows: u32, first: u32) {
    for j in 0..rows {
        for i in 0..cols {
            let tl = first + j * (cols + 1) + i;
            let tr = tl + 1;
            let bl = tl + cols + 1;
            let br = bl + 1;
            mesh.indices.extend_from_slice(&[tl, bl, tr, tr, bl, br]);
        }
    }
}

/// A ball of radius 1. Texture position wraps once around and runs from the
/// top pole to the bottom pole.
pub fn sphere(cols: u32, rows: u32) -> PreviewMesh {
    use std::f32::consts::{PI, TAU};
    let mut m = PreviewMesh::default();
    for j in 0..=rows {
        let vv = j as f32 / rows as f32;
        let theta = vv * PI;
        for i in 0..=cols {
            let u = i as f32 / cols as f32;
            let phi = u * TAU;
            let p = [
                theta.sin() * phi.sin(),
                theta.cos(),
                theta.sin() * phi.cos(),
            ];
            let t = [phi.cos(), 0.0, -phi.sin()];
            m.vertices.push(v(p, p, t, [u, vv]));
        }
    }
    grid(&mut m, cols, rows, 0);
    m
}

/// A box from -h to h on every side, each face showing the whole picture.
pub fn cube(h: f32) -> PreviewMesh {
    let mut m = PreviewMesh::default();
    // (normal, tangent = picture right, up = picture top); cross(n, t) = up.
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ];
    for (n, t, up) in faces {
        let first = m.vertices.len() as u32;
        for row in 0..=1 {
            for col in 0..=1 {
                let (u, vv) = (col as f32, row as f32);
                let a = u * 2.0 - 1.0;
                let b = 1.0 - vv * 2.0;
                let p = std::array::from_fn(|k| (n[k] + t[k] * a + up[k] * b) * h);
                m.vertices.push(v(p, n, t, [u, vv]));
            }
        }
        grid(&mut m, 1, 1, first);
    }
    m
}

/// A flat square facing the camera (+Z), reaching `h` from the middle to
/// each edge.
pub fn plane(h: f32) -> PreviewMesh {
    let mut m = PreviewMesh::default();
    for row in 0..=1 {
        for col in 0..=1 {
            let (u, vv) = (col as f32, row as f32);
            m.vertices.push(v(
                [(u * 2.0 - 1.0) * h, (1.0 - vv * 2.0) * h, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                [u, vv],
            ));
        }
    }
    grid(&mut m, 1, 1, 0);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }
    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// Every triangle faces outward (counter-clockwise from outside), its
    /// tangent points along increasing u, and cross(normal, tangent) points
    /// toward decreasing v (up the picture).
    fn check(m: &PreviewMesh) {
        assert_eq!(std::mem::size_of::<PreviewVertex>(), 60);
        for tri in m.indices.chunks(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| m.vertices[i as usize]);
            let face = cross(sub(b.pos, a.pos), sub(c.pos, a.pos));
            if dot(face, face) < 1e-12 {
                continue; // squashed triangle at a pole
            }
            assert!(dot(face, a.normal) > 0.0, "triangle faces inward");
            let up = cross(a.normal, [a.tangent[0], a.tangent[1], a.tangent[2]]);
            // Moving down the picture (bigger v) goes against `up`.
            for (p, q) in [(a, b), (a, c), (b, c)] {
                let dv = q.uv[1] - p.uv[1];
                let du = q.uv[0] - p.uv[0];
                let d = sub(q.pos, p.pos);
                if dv.abs() > 1e-6 && du.abs() < 1e-6 {
                    assert!(dot(d, up) * dv < 0.0, "picture is upside down");
                }
                if du.abs() > 1e-6 && dv.abs() < 1e-6 {
                    let t = [a.tangent[0], a.tangent[1], a.tangent[2]];
                    assert!(dot(d, t) * du > 0.0, "picture is mirrored");
                }
            }
        }
    }

    #[test]
    fn shapes_face_out_with_upright_pictures() {
        check(&sphere(32, 16));
        check(&cube(0.75));
        check(&plane(0.8));
    }
}
