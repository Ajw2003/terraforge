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
}
