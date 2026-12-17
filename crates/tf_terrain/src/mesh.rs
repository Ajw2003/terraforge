use crate::{Heightmap, PaintLayers};

/// One terrain vertex, laid out to upload straight to the GPU.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TerrainVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// rgb: ground colour from the paint layers, linear light (0..1).
    /// a: highlight (0..1). The editor sets it on points a preview would
    /// change, so they stand out before the change is applied.
    pub color: [f32; 4],
    /// Texture position across the whole terrain: (0, 0) at grid point
    /// (0, 0), (1, 1) at the far corner. It comes from the grid, never from
    /// heights, so sculpting and erosion can't stretch or break it.
    pub uv: [f32; 2],
}

/// Triangles for a heightmap: one vertex per grid point, two triangles per
/// cell, wound counter-clockwise when seen from above.
#[derive(Clone, Debug, Default)]
pub struct TerrainMesh {
    pub vertices: Vec<TerrainVertex>,
    pub indices: Vec<u32>,
}

///
/// `paint` must be the same size as `hm` (see [`PaintLayers::fits`]).
pub fn build_mesh(hm: &Heightmap, paint: &PaintLayers) -> TerrainMesh {
    assert!(paint.fits(hm), "paint layers and heightmap differ in size");
    let (w, d, s) = (hm.width(), hm.depth(), hm.spacing());
    let mut vertices = Vec::with_capacity(w * d);
    for z in 0..d {
        for x in 0..w {
            vertices.push(TerrainVertex {
                position: [x as f32 * s, hm.get(x, z), z as f32 * s],
                normal: hm.normal(x, z).to_array(),
                color: rgba(paint.color(x, z)),
                uv: grid_uv(x, z, w, d),
            });
        }
    }
    let mut indices = Vec::with_capacity((w - 1) * (d - 1) * 6);
    for z in 0..d - 1 {
        for x in 0..w - 1 {
            let i = (z * w + x) as u32;
            let right = i + 1;
            let below = i + w as u32;
            let diag = below + 1;
            indices.extend_from_slice(&[i, below, right, right, below, diag]);
        }
    }
    TerrainMesh { vertices, indices }
}

/// Texture position of grid point (x, z) on a `w` by `d` grid.
pub fn grid_uv(x: usize, z: usize, w: usize, d: usize) -> [f32; 2] {
    [
        x as f32 / (w - 1).max(1) as f32,
        z as f32 / (d - 1).max(1) as f32,
    ]
}

/// Refresh heights, normals and colours of a mesh built by [`build_mesh`]
/// after the terrain changed. Cheaper than rebuilding: indices stay as they are.
pub fn update_vertices(hm: &Heightmap, paint: &PaintLayers, vertices: &mut [TerrainVertex]) {
    let area = (0, 0, hm.width() - 1, hm.depth() - 1);
    update_vertices_in(hm, paint, vertices, area);
}

/// Like [`update_vertices`], but only for grid points in `(x0, z0, x1, z1)`
/// (inclusive) plus a one-point border, whose normals also change.
/// Use it while a brush is held so big terrains stay quick.
pub fn update_vertices_in(
    hm: &Heightmap,
    paint: &PaintLayers,
    vertices: &mut [TerrainVertex],
    (x0, z0, x1, z1): (usize, usize, usize, usize),
) {
    let w = hm.width();
    let x0 = x0.saturating_sub(1);
    let z0 = z0.saturating_sub(1);
    let x1 = (x1 + 1).min(w - 1);
    let z1 = (z1 + 1).min(hm.depth() - 1);
    for z in z0..=z1 {
        for x in x0..=x1 {
            let v = &mut vertices[z * w + x];
            v.position[1] = hm.get(x, z);
            v.normal = hm.normal(x, z).to_array();
            v.color = rgba(paint.color(x, z));
        }
    }
}

fn rgba([r, g, b]: [f32; 3]) -> [f32; 4] {
    [r, g, b, 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::glam::Vec3;

    fn mesh_of(hm: &Heightmap) -> TerrainMesh {
        build_mesh(hm, &PaintLayers::for_heightmap(hm))
    }

    #[test]
    fn counts_match_grid() {
        let mesh = mesh_of(&Heightmap::flat(4, 3, 1.0));
        assert_eq!(mesh.vertices.len(), 12);
        assert_eq!(mesh.indices.len(), 3 * 2 * 6);
        assert!(
            mesh.indices
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len())
        );
    }

    #[test]
    fn triangles_face_up() {
        let mesh = mesh_of(&Heightmap::flat(3, 3, 1.0));
        for tri in mesh.indices.chunks(3) {
            let p = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
            let n = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
            assert!(n.y > 0.0, "triangle {tri:?} faces down");
        }
    }

    #[test]
    fn update_follows_height_changes() {
        let mut hm = Heightmap::flat(3, 3, 1.0);
        let mut paint = PaintLayers::for_heightmap(&hm);
        let mut mesh = build_mesh(&hm, &paint);
        hm.set(1, 1, 5.0);
        paint.fill(2);
        update_vertices(&hm, &paint, &mut mesh.vertices);
        assert_eq!(mesh.vertices[4].position[1], 5.0);
        assert_eq!(mesh.vertices[4].color[..3], paint.color(1, 1));
    }

    #[test]
    fn region_update_touches_only_nearby_points() {
        let mut hm = Heightmap::flat(9, 9, 1.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let mut mesh = build_mesh(&hm, &paint);
        hm.set(4, 4, 3.0);
        hm.set(8, 8, 7.0);
        update_vertices_in(&hm, &paint, &mut mesh.vertices, (4, 4, 4, 4));
        assert_eq!(mesh.vertices[4 * 9 + 4].position[1], 3.0);
        // The neighbour's normal tilts too.
        assert_ne!(mesh.vertices[4 * 9 + 5].normal, [0.0, 1.0, 0.0]);
        // Far point not refreshed.
        assert_eq!(mesh.vertices[8 * 9 + 8].position[1], 0.0);
    }

    /// Checks a mesh the way the lighting and texturing rely on it.
    fn check_surface(hm: &Heightmap, mesh: &TerrainMesh) {
        let (w, d) = (hm.width(), hm.depth());
        let pos = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
        // Every triangle faces up (counter-clockwise seen from above).
        let mut face_sum = vec![Vec3::ZERO; mesh.vertices.len()];
        let mut angle_sq_sum = 0.0f32;
        for t in mesh.indices.chunks(3) {
            let n = (pos(t[1]) - pos(t[0])).cross(pos(t[2]) - pos(t[0]));
            assert!(n.y > 0.0, "a triangle faces down");
            for &i in t {
                face_sum[i as usize] += n.normalize();
            }
        }
        for (i, v) in mesh.vertices.iter().enumerate() {
            let (x, z) = (i % w, i / w);
            let n = Vec3::from(v.normal);
            assert!(n.is_finite(), "normal not a number at {x},{z}");
            assert!(
                (n.length() - 1.0).abs() < 1e-4,
                "normal not unit at {x},{z}"
            );
            assert!(n.y > 0.0, "normal points down at {x},{z}");
            // The smooth normal used for lighting must agree with the
            // triangles around it, or the shading looks wrong.
            let faces = face_sum[i].normalize();
            let angle = n.dot(faces).clamp(-1.0, 1.0).acos().to_degrees();
            assert!(angle < 45.0, "normal off by {angle:.0} degrees at {x},{z}");
            angle_sq_sum += angle * angle;
            assert_eq!(v.uv, grid_uv(x, z, w, d), "uv moved at {x},{z}");
            assert!(v.uv.iter().all(|c| (0.0..=1.0).contains(c)));
            assert_eq!(
                [v.position[0], v.position[2]],
                [x as f32 * hm.spacing(), z as f32 * hm.spacing()]
            );
        }
        // Across the whole terrain the shading normals sit close to the surface.
        let rms = (angle_sq_sum / mesh.vertices.len() as f32).sqrt();
        assert!(rms < 8.0, "normals are off by {rms:.1} degrees on average");
    }

    #[test]
    fn uv_corners() {
        let mesh = mesh_of(&Heightmap::flat(5, 3, 2.0));
        assert_eq!(mesh.vertices[0].uv, [0.0, 0.0]);
        assert_eq!(mesh.vertices[4].uv, [1.0, 0.0]);
        assert_eq!(mesh.vertices[14].uv, [1.0, 1.0]);
    }

    #[test]
    fn surface_stays_sound_after_heavy_erosion() {
        for seed in [1, 5, 9] {
            surface_after_erosion(seed);
        }
    }

    fn surface_after_erosion(seed: u32) {
        let mut hm = Heightmap::flat(65, 65, 1.0);
        crate::add_hills(&mut hm, 4, 25.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let mut mesh = build_mesh(&hm, &paint);
        check_surface(&hm, &mesh);
        let harsh = crate::ErosionSettings {
            rain: 4.0,
            channel_width: 1.0,
            digging: 1.0,
            carry: 16.0,
            soften: 0.0,
            seed,
            ..Default::default()
        };
        crate::erode_terrain(&mut hm, &harsh);
        // The brush too, many frames in one place.
        let brush = crate::Brush {
            mode: crate::BrushMode::Erode,
            radius: 10.0,
            strength: 40.0,
            erosion: harsh,
            ..Default::default()
        };
        for _ in 0..40 {
            brush.apply(&mut hm, tf_core::glam::Vec2::new(30.0, 30.0), 0.1, 0.0);
        }
        update_vertices(&hm, &paint, &mut mesh.vertices);
        check_surface(&hm, &mesh);
        assert_eq!(mesh.vertices, build_mesh(&hm, &paint).vertices);
    }

    #[test]
    fn edge_normals_match_inner_ones_on_a_slope() {
        let mut hm = Heightmap::flat(5, 5, 1.0);
        for z in 0..5 {
            for x in 0..5 {
                hm.set(x, z, x as f32);
            }
        }
        assert_eq!(hm.normal(0, 2), hm.normal(2, 2));
        assert_eq!(hm.normal(4, 0), hm.normal(2, 2));
        hm.set(1, 2, f32::NAN);
        assert_eq!(hm.normal(2, 2), Vec3::Y);
    }
}
