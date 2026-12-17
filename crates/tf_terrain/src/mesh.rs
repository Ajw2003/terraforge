use crate::Heightmap;

/// One terrain vertex, laid out to upload straight to the GPU.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TerrainVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

/// Triangles for a heightmap: one vertex per grid point, two triangles per
/// cell, wound counter-clockwise when seen from above.
#[derive(Clone, Debug, Default)]
pub struct TerrainMesh {
    pub vertices: Vec<TerrainVertex>,
    pub indices: Vec<u32>,
}

pub fn build_mesh(hm: &Heightmap) -> TerrainMesh {
    let (w, d, s) = (hm.width(), hm.depth(), hm.spacing());
    let mut vertices = Vec::with_capacity(w * d);
    for z in 0..d {
        for x in 0..w {
            vertices.push(TerrainVertex {
                position: [x as f32 * s, hm.get(x, z), z as f32 * s],
                normal: hm.normal(x, z).to_array(),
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

/// Refresh heights and normals of a mesh built by [`build_mesh`] after the
/// heightmap changed. Cheaper than rebuilding: indices stay as they are.
pub fn update_vertices(hm: &Heightmap, vertices: &mut [TerrainVertex]) {
    for (i, v) in vertices.iter_mut().enumerate() {
        let (x, z) = (i % hm.width(), i / hm.width());
        v.position[1] = hm.get(x, z);
        v.normal = hm.normal(x, z).to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::glam::Vec3;

    #[test]
    fn counts_match_grid() {
        let mesh = build_mesh(&Heightmap::flat(4, 3, 1.0));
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
        let mesh = build_mesh(&Heightmap::flat(3, 3, 1.0));
        for tri in mesh.indices.chunks(3) {
            let p = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
            let n = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
            assert!(n.y > 0.0, "triangle {tri:?} faces down");
        }
    }

    #[test]
    fn update_follows_height_changes() {
        let mut hm = Heightmap::flat(3, 3, 1.0);
        let mut mesh = build_mesh(&hm);
        hm.set(1, 1, 5.0);
        update_vertices(&hm, &mut mesh.vertices);
        assert_eq!(mesh.vertices[4].position[1], 5.0);
    }
}
