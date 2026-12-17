//! Subdivision: every face is cut into one four-sided face per corner.
//! With `smooth` the points are moved Catmull-Clark style, which rounds the
//! shape; hard edges and open edges stay crisp.

use std::collections::HashMap;

use glam::{Vec2, Vec3};

use crate::mesh::{Edge, Face, Mesh};

pub fn subdivide(mesh: &Mesh, smooth: bool) -> Mesh {
    let ef = mesh.edge_faces();
    let nv = mesh.positions.len();
    let face_pts: Vec<Vec3> = (0..mesh.faces.len() as u32)
        .map(|f| mesh.face_center(f))
        .collect();
    let crease = |e: &Edge| ef.get(e).is_none_or(|f| f.len() != 2) || mesh.sharp.contains(e);

    let mut out = Mesh {
        materials: mesh.materials.clone(),
        ..Default::default()
    };
    // Vertex points.
    let mut new_pos = mesh.positions.clone();
    if smooth {
        let mut face_sum = vec![Vec3::ZERO; nv];
        let mut face_cnt = vec![0u32; nv];
        for (fi, f) in mesh.faces.iter().enumerate() {
            for &v in &f.verts {
                face_sum[v as usize] += face_pts[fi];
                face_cnt[v as usize] += 1;
            }
        }
        let mut edge_mid_sum = vec![Vec3::ZERO; nv];
        let mut valence = vec![0u32; nv];
        let mut crease_nb: Vec<Vec<u32>> = vec![Vec::new(); nv];
        for e in ef.keys() {
            let mid = mesh.edge_center(*e);
            for v in [e.0, e.1] {
                edge_mid_sum[v as usize] += mid;
                valence[v as usize] += 1;
                if crease(e) {
                    crease_nb[v as usize].push(e.other(v));
                }
            }
        }
        for v in 0..nv {
            let p = mesh.positions[v];
            if face_cnt[v] == 0 {
                continue;
            }
            new_pos[v] = match crease_nb[v].len() {
                0 => {
                    let n = valence[v] as f32;
                    let f = face_sum[v] / face_cnt[v] as f32;
                    let r = edge_mid_sum[v] / n;
                    (f + 2.0 * r + (n - 3.0) * p) / n
                }
                2 => {
                    let (a, b) = (
                        mesh.positions[crease_nb[v][0] as usize],
                        mesh.positions[crease_nb[v][1] as usize],
                    );
                    (6.0 * p + a + b) / 8.0
                }
                _ => p,
            };
        }
    }
    out.positions = new_pos;
    // Edge points.
    let mut edge_pt: HashMap<Edge, u32> = HashMap::new();
    for (e, fs) in &ef {
        let p = if smooth && !crease(e) {
            (mesh.positions[e.0 as usize]
                + mesh.positions[e.1 as usize]
                + face_pts[fs[0] as usize]
                + face_pts[fs[1] as usize])
                * 0.25
        } else {
            mesh.edge_center(*e)
        };
        edge_pt.insert(*e, out.add_vertex(p));
    }
    // Faces.
    for (fi, f) in mesh.faces.iter().enumerate() {
        let c = out.add_vertex(face_pts[fi]);
        let n = f.len();
        let cuv = f.uvs.iter().copied().sum::<Vec2>() / n as f32;
        for i in 0..n {
            let prev = (i + n - 1) % n;
            let next = (i + 1) % n;
            let e_next = Edge::new(f.verts[i], f.verts[next]);
            let e_prev = Edge::new(f.verts[prev], f.verts[i]);
            let mut q = Face::like(f, vec![f.verts[i], edge_pt[&e_next], c, edge_pt[&e_prev]]);
            q.uvs = vec![
                f.uvs[i],
                (f.uvs[i] + f.uvs[next]) * 0.5,
                cuv,
                (f.uvs[prev] + f.uvs[i]) * 0.5,
            ];
            out.faces.push(q);
        }
    }
    // Hard edges and seams carry over to both halves.
    for (src, dst) in [(&mesh.sharp, &mut out.sharp), (&mesh.seams, &mut out.seams)] {
        for e in src {
            if let Some(&m) = edge_pt.get(e) {
                dst.insert(Edge::new(e.0, m));
                dst.insert(Edge::new(m, e.1));
            }
        }
    }
    out.loose_edges = mesh.loose_edges.clone();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{check_mesh, signed_volume};
    use crate::primitives::cube;

    #[test]
    fn smooth_cube_rounds_and_stays_closed() {
        let m = subdivide(&subdivide(&cube(2.0), true), true);
        assert_eq!(m.faces.len(), 96);
        assert!(check_mesh(&m).is_empty());
        let v = signed_volume(&m);
        // The smooth limit of a cube is much smaller than the cube.
        assert!(v < 8.0 && v > 2.0, "{v}");
        // Points move inwards towards a ball.
        let far = m.positions.iter().map(|p| p.length()).fold(0.0, f32::max);
        assert!(far < 3f32.sqrt());
    }

    #[test]
    fn hard_edges_keep_the_box() {
        let mut c = cube(2.0);
        c.sharp = c.all_edges();
        let m = subdivide(&c, true);
        let v = signed_volume(&m);
        assert!((v - 8.0).abs() < 1e-3, "{v}");
    }
}
