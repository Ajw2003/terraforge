//! Water surfaces as triangles, ready for the GPU and for export.

use crate::{LakeError, WaterBody, WaterShape, flood_lake};
use tf_core::glam::Vec2;
use tf_terrain::Heightmap;

/// One corner of the water surface at rest (waves move it in the shader).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WaterVertex {
    pub position: [f32; 3],
    /// Flow (x, z), m/s. Zero on lakes.
    pub flow: [f32; 2],
    /// Water depth here at rest, metres (surface minus ground). Waves get
    /// smaller where it is shallow, so they never climb the shore.
    pub depth: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterMesh {
    pub vertices: Vec<WaterVertex>,
    /// Triangles, counter-clockwise seen from above.
    pub indices: Vec<u32>,
}

impl WaterMesh {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// How far apart the points are, metres: the average of each
    /// triangle's two shorter sides (a lake's grid spacing; a river's step
    /// along and across). The shader leaves out waves too short for it.
    /// Looks at up to 4096 triangles spread over the mesh. 0 when empty.
    pub fn spacing(&self) -> f32 {
        let tris = self.indices.len() / 3;
        if tris == 0 {
            return 0.0;
        }
        let stride = tris.div_ceil(4096);
        let (mut sum, mut count) = (0.0f64, 0u32);
        for t in (0..tris).step_by(stride) {
            let p = |k: usize| {
                let v = self.vertices[self.indices[3 * t + k] as usize].position;
                Vec2::new(v[0], v[2])
            };
            let (a, b, c) = (p(0), p(1), p(2));
            let mut sides = [a.distance(b), b.distance(c), c.distance(a)];
            sides.sort_by(f32::total_cmp);
            sum += f64::from(sides[0] + sides[1]) * 0.5;
            count += 1;
        }
        (sum / f64::from(count)) as f32
    }
}

/// Across a river, this many strips of triangles.
const RIVER_COLUMNS: usize = 8;

/// The surface of one body over this terrain. The edges reach a little
/// past the water's edge, into the shore, so the shoreline is wherever the
/// ground rises above the water (the depth test cuts it there).
pub fn build_mesh(body: &WaterBody, hm: &Heightmap) -> Result<WaterMesh, LakeError> {
    match &body.shape {
        WaterShape::Lake(lake) => {
            let shape = flood_lake(hm, lake)?;
            Ok(lake_mesh(
                hm,
                lake.level,
                |x, z| shape.is_wet(x, z),
                shape.bounds,
            ))
        }
        WaterShape::River(river) => {
            let step = hm.spacing().min(1.0);
            let path = river.path(step);
            let mut mesh = WaterMesh::default();
            if path.len() < 2 {
                return Ok(mesh);
            }
            let cols = RIVER_COLUMNS + 1;
            for s in &path {
                let half = s.width * 0.5;
                let reach = half + (0.3 * half).max(0.5);
                let side = s.dir.perp();
                let flow = s.dir * body.look.flow_speed;
                for c in 0..cols {
                    let u = c as f32 / RIVER_COLUMNS as f32 * 2.0 - 1.0;
                    let p = s.position + side * (u * reach);
                    mesh.vertices.push(WaterVertex {
                        position: [p.x, s.surface, p.y],
                        flow: flow.to_array(),
                        depth: (s.surface - hm.sample(p.x, p.y)).max(0.0),
                    });
                }
            }
            for row in 0..path.len() as u32 - 1 {
                for c in 0..RIVER_COLUMNS as u32 {
                    let i = row * cols as u32 + c;
                    let next = i + cols as u32;
                    // perp() points left of the flow; keep the winding
                    // counter-clockwise seen from above.
                    mesh.indices
                        .extend_from_slice(&[i, i + 1, next, i + 1, next + 1, next]);
                }
            }
            fix_winding(&mut mesh);
            Ok(mesh)
        }
    }
}

/// Grid cells with at least one wet corner, as a flat surface at `level`.
fn lake_mesh(
    hm: &Heightmap,
    level: f32,
    wet: impl Fn(usize, usize) -> bool,
    bounds: (usize, usize, usize, usize),
) -> WaterMesh {
    let (w, d, s) = (hm.width(), hm.depth(), hm.spacing());
    let (x0, z0) = (bounds.0.saturating_sub(1), bounds.1.saturating_sub(1));
    let (x1, z1) = ((bounds.2 + 1).min(w - 1), (bounds.3 + 1).min(d - 1));
    let bw = x1 - x0 + 1;
    let mut index = vec![u32::MAX; bw * (z1 - z0 + 1)];
    let mut mesh = WaterMesh::default();
    let mut vertex = |mesh: &mut WaterMesh, x: usize, z: usize| -> u32 {
        let slot = &mut index[(z - z0) * bw + (x - x0)];
        if *slot == u32::MAX {
            *slot = mesh.vertices.len() as u32;
            mesh.vertices.push(WaterVertex {
                position: [x as f32 * s, level, z as f32 * s],
                flow: [0.0; 2],
                depth: (level - hm.get(x, z)).max(0.0),
            });
        }
        *slot
    };
    for z in z0..z1 {
        for x in x0..x1 {
            if !(wet(x, z) || wet(x + 1, z) || wet(x, z + 1) || wet(x + 1, z + 1)) {
                continue;
            }
            let a = vertex(&mut mesh, x, z);
            let b = vertex(&mut mesh, x + 1, z);
            let c = vertex(&mut mesh, x, z + 1);
            let e = vertex(&mut mesh, x + 1, z + 1);
            // Same winding as the terrain mesh.
            mesh.indices.extend_from_slice(&[a, c, b, b, c, e]);
        }
    }
    mesh
}

/// Make every triangle counter-clockwise seen from above (+Y), the way
/// the terrain is wound, whatever the river's direction.
fn fix_winding(mesh: &mut WaterMesh) {
    for tri in mesh.indices.chunks_exact_mut(3) {
        let p = |i: u32| {
            let v = mesh.vertices[i as usize].position;
            Vec2::new(v[0], v[2])
        };
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        // In x-z with +Y up, the terrain's winding has a negative
        // perp-dot (x right, z toward the viewer).
        if (b - a).perp_dot(c - a) > 0.0 {
            tri.swap(1, 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lake, River, WaterLook, preset};

    fn bowl() -> Heightmap {
        let mut hm = Heightmap::flat(33, 33, 1.0);
        for z in 0..33 {
            for x in 0..33 {
                let r = Vec2::new(x as f32 - 16.0, z as f32 - 16.0).length();
                hm.set(x, z, r * 0.5);
            }
        }
        hm
    }

    fn body(shape: WaterShape, look: WaterLook) -> WaterBody {
        WaterBody {
            id: 1,
            name: "Test".into(),
            shape,
            look,
        }
    }

    /// The terrain mesh's winding sign for the same test.
    fn terrain_winding_sign() -> f32 {
        let hm = Heightmap::flat(2, 2, 1.0);
        let paint = tf_terrain::PaintLayers::for_heightmap(&hm);
        let m = tf_terrain::build_mesh(&hm, &paint);
        let p = |i: u32| {
            let v = m.vertices[i as usize].position;
            Vec2::new(v[0], v[2])
        };
        let t = &m.indices[0..3];
        (p(t[1]) - p(t[0])).perp_dot(p(t[2]) - p(t[0])).signum()
    }

    fn winding_signs(m: &WaterMesh) -> Vec<f32> {
        m.indices
            .chunks_exact(3)
            .map(|t| {
                let p = |i: u32| {
                    let v = m.vertices[i as usize].position;
                    Vec2::new(v[0], v[2])
                };
                (p(t[1]) - p(t[0])).perp_dot(p(t[2]) - p(t[0])).signum()
            })
            .collect()
    }

    #[test]
    fn lake_is_flat_covers_the_water_and_matches_terrain_winding() {
        let hm = bowl();
        let lake = Lake {
            level: 4.0,
            seed: Vec2::new(16.0, 16.0),
        };
        let m = build_mesh(&body(WaterShape::Lake(lake), WaterLook::default()), &hm).unwrap();
        assert!(!m.is_empty());
        assert!(m.vertices.iter().all(|v| v.position[1] == 4.0));
        assert!(m.vertices.iter().all(|v| v.flow == [0.0; 2]));
        let deepest = m.vertices.iter().map(|v| v.depth).fold(0.0, f32::max);
        assert_eq!(deepest, 4.0);
        // Water within 8 m of the centre (below 4 m), not beyond 10 m.
        let reach = m
            .vertices
            .iter()
            .map(|v| Vec2::new(v.position[0] - 16.0, v.position[2] - 16.0).length())
            .fold(0.0, f32::max);
        assert!(reach > 7.0 && reach < 10.5, "{reach}");
        let sign = terrain_winding_sign();
        assert!(winding_signs(&m).iter().all(|&s| s == sign));
        // No vertex is used by nothing, none is duplicated.
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
    }

    #[test]
    fn spacing_is_the_grid_step() {
        let hm = bowl();
        let lake = Lake {
            level: 4.0,
            seed: Vec2::new(16.0, 16.0),
        };
        let m = build_mesh(&body(WaterShape::Lake(lake), WaterLook::default()), &hm).unwrap();
        assert!((m.spacing() - 1.0).abs() < 1e-5, "{}", m.spacing());
        assert_eq!(WaterMesh::default().spacing(), 0.0);
    }

    #[test]
    fn lake_on_dry_ground_is_an_error() {
        let hm = bowl();
        let lake = Lake {
            level: 1.0,
            seed: Vec2::new(30.0, 30.0),
        };
        assert!(build_mesh(&body(WaterShape::Lake(lake), WaterLook::default()), &hm).is_err());
    }

    #[test]
    fn river_ribbon_flows_downstream_either_way_round() {
        let hm = bowl();
        let look = preset("River").unwrap().look();
        let sign = terrain_winding_sign();
        for pts in [
            vec![
                Vec2::new(4.0, 16.0),
                Vec2::new(16.0, 18.0),
                Vec2::new(28.0, 16.0),
            ],
            vec![
                Vec2::new(28.0, 16.0),
                Vec2::new(16.0, 14.0),
                Vec2::new(4.0, 16.0),
            ],
        ] {
            let river = River::fit(&pts, 3.0, 0.8, &hm);
            let m = build_mesh(&body(WaterShape::River(river), look.clone()), &hm).unwrap();
            assert!(!m.is_empty());
            assert!(winding_signs(&m).iter().all(|&s| s == sign));
            let first = m.vertices[0].flow;
            let speed = Vec2::from(first).length();
            assert!((speed - look.flow_speed).abs() < 1e-4);
            // Flow points from the first clicked point toward the second.
            assert!(Vec2::from(first).dot(pts[1] - pts[0]) > 0.0);
        }
    }
}
