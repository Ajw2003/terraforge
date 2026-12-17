use crate::MeshData;
use tf_core::glam::{Mat3, Vec3};

/// A small square picture, 8-bit RGBA, rows top to bottom. Colours are sRGB
/// and alpha is coverage: the background is see-through.
#[derive(Clone, Debug, PartialEq)]
pub struct Thumbnail {
    pub size: usize,
    pub rgba: Vec<u8>,
}

/// Each output pixel is the average of this many samples across and down,
/// which smooths jagged edges.
const SUPERSAMPLE: usize = 3;

/// Draw `mesh` from a three-quarter view above, filling a `size` x `size`
/// picture. Runs on the CPU, so it works without a graphics card and in tests.
pub fn render_thumbnail(mesh: &MeshData, size: usize) -> Thumbnail {
    render_thumbnail_with(mesh, size, false)
}

/// Like [`render_thumbnail`]; with `wireframe` each triangle's edges are drawn
/// darker, so you can see how many triangles a model has.
pub fn render_thumbnail_with(mesh: &MeshData, size: usize, wireframe: bool) -> Thumbnail {
    let size = size.max(1);
    let n = size * SUPERSAMPLE;
    // Turn the model 35 degrees and look down at it from 22 degrees.
    let view =
        Mat3::from_rotation_x(22f32.to_radians()) * Mat3::from_rotation_y(-35f32.to_radians());
    let light = Vec3::new(0.5, 0.8, 0.45).normalize();

    let points: Vec<Vec3> = mesh
        .vertices
        .iter()
        .map(|v| view * Vec3::from(v.position))
        .collect();
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &points {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let extent = (hi.x - lo.x).max(hi.y - lo.y).max(1e-4);
    let margin = 0.08;
    let scale = n as f32 * (1.0 - 2.0 * margin) / extent;
    let center = (lo + hi) * 0.5;
    // Screen: x right, y down. View space: x right, y up, z toward the viewer.
    let to_screen = |p: Vec3| {
        Vec3::new(
            (p.x - center.x) * scale + n as f32 * 0.5,
            (center.y - p.y) * scale + n as f32 * 0.5,
            p.z,
        )
    };

    let mut color = vec![[0f32; 3]; n * n];
    let mut depth = vec![f32::MIN; n * n];
    let mut covered = vec![false; n * n];
    for tri in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| to_screen(points[i as usize]));
        let area = edge(a, b, c);
        if area.abs() < 1e-9 {
            continue;
        }
        let vs = [tri[0], tri[1], tri[2]].map(|i| &mesh.vertices[i as usize]);
        // Shade each corner, then blend across the triangle.
        let shade = vs.map(|v| {
            let normal = (view * Vec3::from(v.normal)).normalize_or(Vec3::Z);
            // Light both sides so thin two-sided parts never go black.
            let lit = 0.45 + 0.7 * normal.dot(view * light).abs().max(0.0);
            Vec3::from(v.color) * lit
        });
        let min_x = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
        let max_x = (a.x.max(b.x).max(c.x).ceil() as usize).min(n - 1);
        let min_y = a.y.min(b.y).min(c.y).floor().max(0.0) as usize;
        let max_y = (a.y.max(b.y).max(c.y).ceil() as usize).min(n - 1);
        // Distance from a corner's opposite edge = weight * height of the triangle.
        let heights = [(b, c), (c, a), (a, b)]
            .map(|(p, q)| area.abs() / ((q.x - p.x).hypot(q.y - p.y)).max(1e-6));
        let line = SUPERSAMPLE as f32 * 0.55;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let p = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                let (w0, w1, w2) = (
                    edge(b, c, p) / area,
                    edge(c, a, p) / area,
                    edge(a, b, p) / area,
                );
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = a.z * w0 + b.z * w1 + c.z * w2;
                let i = y * n + x;
                if z > depth[i] {
                    depth[i] = z;
                    covered[i] = true;
                    let mut c = shade[0] * w0 + shade[1] * w1 + shade[2] * w2;
                    if wireframe
                        && (w0 * heights[0] < line
                            || w1 * heights[1] < line
                            || w2 * heights[2] < line)
                    {
                        c = c * 0.3 + Vec3::splat(0.02);
                    }
                    color[i] = c.to_array();
                }
            }
        }
    }

    // Average each block of samples into one pixel.
    let mut rgba = vec![0u8; size * size * 4];
    for py in 0..size {
        for px in 0..size {
            let mut sum = Vec3::ZERO;
            let mut hits = 0;
            for sy in 0..SUPERSAMPLE {
                for sx in 0..SUPERSAMPLE {
                    let i = (py * SUPERSAMPLE + sy) * n + px * SUPERSAMPLE + sx;
                    if covered[i] {
                        sum += Vec3::from(color[i]);
                        hits += 1;
                    }
                }
            }
            let o = (py * size + px) * 4;
            if hits > 0 {
                let c = sum / hits as f32;
                rgba[o] = to_srgb8(c.x);
                rgba[o + 1] = to_srgb8(c.y);
                rgba[o + 2] = to_srgb8(c.z);
                rgba[o + 3] = (255 * hits / (SUPERSAMPLE * SUPERSAMPLE)) as u8;
            }
        }
    }
    Thumbnail { size, rgba }
}

/// Twice the signed area of triangle a, b, p in screen space.
fn edge(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn to_srgb8(linear: f32) -> u8 {
    let l = linear.clamp(0.0, 1.0);
    let s = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin;

    #[test]
    fn thumbnail_has_object_in_middle_and_clear_corners() {
        for b in builtin::all() {
            let t = render_thumbnail(&b.mesh, 64);
            assert_eq!(t.rgba.len(), 64 * 64 * 4);
            let alpha = |x: usize, y: usize| t.rgba[(y * 64 + x) * 4 + 3];
            assert_eq!(alpha(0, 0), 0, "{} corner should be see-through", b.name);
            let filled = t.rgba.chunks(4).filter(|p| p[3] > 0).count();
            assert!(
                filled > 64 * 64 / 10,
                "{} covers too little: {filled}",
                b.name
            );
        }
    }

    #[test]
    fn wireframe_darkens_edges() {
        let mesh = &builtin::all()[0].mesh;
        let plain = render_thumbnail(mesh, 64);
        let wire = render_thumbnail_with(mesh, 64, true);
        let brightness = |t: &Thumbnail| {
            t.rgba
                .chunks(4)
                .map(|p| p[0] as u32 + p[1] as u32 + p[2] as u32)
                .sum::<u32>()
        };
        assert!(brightness(&wire) < brightness(&plain));
        // Same outline.
        let alpha = |t: &Thumbnail| t.rgba.chunks(4).map(|p| p[3]).collect::<Vec<_>>();
        assert_eq!(alpha(&wire), alpha(&plain));
    }

    #[test]
    fn empty_mesh_gives_blank_picture() {
        let t = render_thumbnail(&MeshData::default(), 16);
        assert!(t.rgba.iter().all(|&b| b == 0));
    }
}
