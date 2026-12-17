//! Use fewer faces.
//!
//! `collapse` cuts the mesh into triangles and joins the edges whose loss
//! changes the shape least (quadric error, Garland and Heckbert), keeping
//! the outline of openings in place. `planar` joins neighbouring faces that
//! lie almost flat against each other.

use std::cmp::Ordering;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

use glam::{DMat3, DVec3, Vec2, Vec3};

use crate::mesh::{Edge, Face, Mesh};
use crate::ops;

/// 4x4 symmetric quadric, stored as 10 numbers.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: DVec3, d: f64, w: f64) -> Self {
        let (a, b, c) = (n.x, n.y, n.z);
        Quadric([
            a * a * w,
            a * b * w,
            a * c * w,
            a * d * w,
            b * b * w,
            b * c * w,
            b * d * w,
            c * c * w,
            c * d * w,
            d * d * w,
        ])
    }
    fn add(&mut self, o: &Quadric) {
        for i in 0..10 {
            self.0[i] += o.0[i];
        }
    }
    fn sum(a: &Quadric, b: &Quadric) -> Quadric {
        let mut q = *a;
        q.add(b);
        q
    }
    fn error(&self, p: DVec3) -> f64 {
        let q = &self.0;
        let (x, y, z) = (p.x, p.y, p.z);
        q[0] * x * x
            + 2.0 * q[1] * x * y
            + 2.0 * q[2] * x * z
            + 2.0 * q[3] * x
            + q[4] * y * y
            + 2.0 * q[5] * y * z
            + 2.0 * q[6] * y
            + q[7] * z * z
            + 2.0 * q[8] * z
            + q[9]
    }
    fn best(&self) -> Option<DVec3> {
        let q = &self.0;
        let m = DMat3::from_cols(
            DVec3::new(q[0], q[1], q[2]),
            DVec3::new(q[1], q[4], q[5]),
            DVec3::new(q[2], q[5], q[7]),
        );
        if m.determinant().abs() < 1e-12 {
            return None;
        }
        Some(m.inverse() * -DVec3::new(q[3], q[6], q[8]))
    }
}

#[derive(PartialEq)]
struct Cand {
    cost: f64,
    e: Edge,
    stamp: (u32, u32),
}
impl Eq for Cand {}
impl Ord for Cand {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost).then_with(|| o.e.cmp(&self.e))
    }
}
impl PartialOrd for Cand {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

struct Tri {
    v: [u32; 3],
    uv: [Vec2; 3],
    material: u16,
    smooth: bool,
    alive: bool,
}

/// Keep about `ratio` of the triangles (0 to 1).
pub fn collapse(mesh: &Mesh, ratio: f32) -> Mesh {
    let ratio = ratio.clamp(0.0, 1.0);
    let mut tris: Vec<Tri> = Vec::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        for t in mesh.triangulate_face(fi as u32) {
            tris.push(Tri {
                v: [f.verts[t[0]], f.verts[t[1]], f.verts[t[2]]],
                uv: [f.uvs[t[0]], f.uvs[t[1]], f.uvs[t[2]]],
                material: f.material,
                smooth: f.smooth,
                alive: true,
            });
        }
    }
    let target = ((tris.len() as f32) * ratio).round().max(1.0) as usize;
    let mut pos: Vec<DVec3> = mesh.positions.iter().map(|p| p.as_dvec3()).collect();
    let nv = pos.len();
    let mut quad = vec![Quadric::default(); nv];
    let mut vt: Vec<Vec<usize>> = vec![Vec::new(); nv];
    let mut edge_tris: HashMap<Edge, u32> = HashMap::new();
    for (ti, t) in tris.iter().enumerate() {
        let (a, b, c) = (
            pos[t.v[0] as usize],
            pos[t.v[1] as usize],
            pos[t.v[2] as usize],
        );
        let n = (b - a).cross(c - a);
        let area = n.length() * 0.5;
        if area > 0.0 {
            let n = n.normalize();
            let q = Quadric::plane(n, -n.dot(a), area);
            for &v in &t.v {
                quad[v as usize].add(&q);
            }
        }
        for &v in &t.v {
            vt[v as usize].push(ti);
        }
        for k in 0..3 {
            *edge_tris
                .entry(Edge::new(t.v[k], t.v[(k + 1) % 3]))
                .or_default() += 1;
        }
    }
    // Keep openings and material borders: add steep planes along them.
    let mut mat_of_edge: HashMap<Edge, BTreeSet<u16>> = HashMap::new();
    for t in &tris {
        for k in 0..3 {
            mat_of_edge
                .entry(Edge::new(t.v[k], t.v[(k + 1) % 3]))
                .or_default()
                .insert(t.material);
        }
    }
    for t in &tris {
        let (a, b, c) = (
            pos[t.v[0] as usize],
            pos[t.v[1] as usize],
            pos[t.v[2] as usize],
        );
        let fnrm = (b - a).cross(c - a).normalize_or_zero();
        for k in 0..3 {
            let e = Edge::new(t.v[k], t.v[(k + 1) % 3]);
            if edge_tris[&e] == 1 || mat_of_edge[&e].len() > 1 {
                let (p, q) = (pos[t.v[k] as usize], pos[t.v[(k + 1) % 3] as usize]);
                let n = (q - p).cross(fnrm).normalize_or_zero();
                let w = (q - p).length_squared() * 100.0;
                let qd = Quadric::plane(n, -n.dot(p), w);
                quad[t.v[k] as usize].add(&qd);
                quad[t.v[(k + 1) % 3] as usize].add(&qd);
            }
        }
    }
    let mut version = vec![0u32; nv];
    let mut alive_v = vec![true; nv];
    let place = |quad: &[Quadric], pos: &[DVec3], e: Edge| -> (f64, DVec3) {
        let q = Quadric::sum(&quad[e.0 as usize], &quad[e.1 as usize]);
        let (a, b) = (pos[e.0 as usize], pos[e.1 as usize]);
        let mut best = (q.error(a), a);
        for p in [b, (a + b) * 0.5].into_iter().chain(
            q.best()
                .filter(|p| p.distance(a) < 4.0 * a.distance(b) + 1e-9),
        ) {
            let err = q.error(p);
            if err < best.0 {
                best = (err, p);
            }
        }
        best
    };
    let mut heap = BinaryHeap::new();
    for &e in edge_tris.keys() {
        let (cost, _) = place(&quad, &pos, e);
        heap.push(Cand {
            cost,
            e,
            stamp: (0, 0),
        });
    }
    let mut live = tris.len();
    while live > target {
        let Some(c) = heap.pop() else { break };
        let (u, v) = (c.e.0 as usize, c.e.1 as usize);
        if !alive_v[u] || !alive_v[v] || (version[u], version[v]) != c.stamp {
            continue;
        }
        let (_, p) = place(&quad, &pos, c.e);
        // Would any remaining triangle turn over?
        let mut flips = false;
        for &w in &[u, v] {
            for &ti in &vt[w] {
                let t = &tris[ti];
                if !t.alive || (t.v.contains(&(u as u32)) && t.v.contains(&(v as u32))) {
                    continue;
                }
                let old: Vec<DVec3> = t.v.iter().map(|&x| pos[x as usize]).collect();
                let new: Vec<DVec3> =
                    t.v.iter()
                        .map(|&x| {
                            if x as usize == u || x as usize == v {
                                p
                            } else {
                                pos[x as usize]
                            }
                        })
                        .collect();
                let n0 = (old[1] - old[0]).cross(old[2] - old[0]);
                let n1 = (new[1] - new[0]).cross(new[2] - new[0]);
                if n0.normalize_or_zero().dot(n1.normalize_or_zero()) < 0.2 {
                    flips = true;
                }
            }
        }
        if flips {
            continue;
        }
        pos[u] = p;
        let qv = quad[v];
        quad[u].add(&qv);
        alive_v[v] = false;
        let moved: Vec<usize> = std::mem::take(&mut vt[v]);
        for ti in moved {
            let t = &mut tris[ti];
            if !t.alive {
                continue;
            }
            if t.v.contains(&(u as u32)) {
                t.alive = false;
                live -= 1;
                continue;
            }
            for x in &mut t.v {
                if *x as usize == v {
                    *x = u as u32;
                }
            }
            vt[u].push(ti);
        }
        version[u] += 1;
        // New candidates around u.
        let nbs: BTreeSet<u32> = vt[u]
            .iter()
            .filter(|&&ti| tris[ti].alive)
            .flat_map(|&ti| tris[ti].v)
            .filter(|&x| x as usize != u)
            .collect();
        for w in nbs {
            let e = Edge::new(u as u32, w);
            let (cost, _) = place(&quad, &pos, e);
            heap.push(Cand {
                cost,
                e,
                stamp: (version[e.0 as usize], version[e.1 as usize]),
            });
        }
    }
    let mut out = Mesh {
        materials: mesh.materials.clone(),
        ..Default::default()
    };
    out.positions = pos.iter().map(|p| p.as_vec3()).collect();
    for t in tris.into_iter().filter(|t| t.alive) {
        let mut f = Face::new(t.v.to_vec());
        f.uvs = t.uv.to_vec();
        f.material = t.material;
        f.smooth = t.smooth;
        out.faces.push(f);
    }
    out.sharp = mesh
        .sharp
        .iter()
        .filter(|e| alive_v[e.0 as usize] && alive_v[e.1 as usize])
        .copied()
        .collect();
    out.seams = mesh
        .seams
        .iter()
        .filter(|e| alive_v[e.0 as usize] && alive_v[e.1 as usize])
        .copied()
        .collect();
    ops::remove_duplicate_faces(&mut out);
    out.cleanup();
    out
}

/// Join neighbouring faces (same material) that lie within `angle` degrees
/// of flat against each other. A group of faces with one outline becomes
/// one face; groups with holes in them are left as they are.
pub fn planar(mesh: &Mesh, angle: f32) -> Mesh {
    let ef = mesh.edge_faces();
    let cos = angle.to_radians().cos();
    let normals: Vec<Vec3> = (0..mesh.faces.len() as u32)
        .map(|f| mesh.face_normal(f))
        .collect();
    let mut group = vec![usize::MAX; mesh.faces.len()];
    let mut groups: Vec<Vec<u32>> = Vec::new();
    for seed in 0..mesh.faces.len() {
        if group[seed] != usize::MAX {
            continue;
        }
        let g = groups.len();
        group[seed] = g;
        let mut list = vec![seed as u32];
        let mut i = 0;
        while i < list.len() {
            let f = list[i];
            i += 1;
            for e in mesh.faces[f as usize].edges() {
                if mesh.sharp.contains(&e) || mesh.seams.contains(&e) || ef[&e].len() != 2 {
                    continue;
                }
                for &o in &ef[&e] {
                    if group[o as usize] == usize::MAX
                        && mesh.faces[o as usize].material == mesh.faces[seed].material
                        && normals[o as usize].dot(normals[seed]) >= cos
                    {
                        group[o as usize] = g;
                        list.push(o);
                    }
                }
            }
        }
        groups.push(list);
    }
    let mut out = Mesh {
        faces: Vec::new(),
        ..mesh.clone()
    };
    for list in groups {
        if list.len() == 1 {
            out.faces.push(mesh.faces[list[0] as usize].clone());
            continue;
        }
        let in_group: BTreeSet<u32> = list.iter().copied().collect();
        // Outline: directed edges whose edge has only one face in the group.
        let mut next: HashMap<u32, (u32, Vec2)> = HashMap::new();
        let mut ok = true;
        for &f in &list {
            let face = &mesh.faces[f as usize];
            for (i, (a, b)) in face.directed_edges().enumerate() {
                if ef[&Edge::new(a, b)]
                    .iter()
                    .filter(|x| in_group.contains(x))
                    .count()
                    == 1
                    && next.insert(a, (b, face.uvs[i])).is_some()
                {
                    ok = false;
                }
            }
        }
        let mut cycle = Vec::new();
        if ok && let Some(&start) = next.keys().min() {
            let mut cur = start;
            loop {
                let Some(&(nb, uv)) = next.get(&cur) else {
                    ok = false;
                    break;
                };
                cycle.push((cur, uv));
                cur = nb;
                if cur == start || cycle.len() > next.len() {
                    break;
                }
            }
            ok &= cycle.len() == next.len();
        }
        if ok && cycle.len() >= 3 {
            let mut f = Face::like(
                &mesh.faces[list[0] as usize],
                cycle.iter().map(|c| c.0).collect(),
            );
            f.uvs = cycle.iter().map(|c| c.1).collect();
            out.faces.push(f);
        } else {
            out.faces
                .extend(list.iter().map(|&f| mesh.faces[f as usize].clone()));
        }
    }
    out.cleanup();
    remove_straight_points(&mut out, angle);
    out
}

fn remove_straight_points(m: &mut Mesh, angle: f32) {
    let nb = m.vertex_neighbours();
    let vf = m.vertex_faces();
    let cos = (angle.to_radians()).cos();
    let mut drop = BTreeSet::new();
    for v in 0..m.positions.len() {
        if nb[v].len() != 2 || vf[v].is_empty() {
            continue;
        }
        let mut it = nb[v].iter();
        let (a, b) = (*it.next().unwrap(), *it.next().unwrap());
        let p = m.positions[v];
        let (da, db) = (
            (m.positions[a as usize] - p).normalize_or_zero(),
            (m.positions[b as usize] - p).normalize_or_zero(),
        );
        if da.dot(-db) > cos {
            drop.insert(v as u32);
        }
    }
    if drop.is_empty() {
        return;
    }
    for f in &mut m.faces {
        if f.len() - f.verts.iter().filter(|v| drop.contains(v)).count() < 3 {
            continue;
        }
        let keep: Vec<bool> = f.verts.iter().map(|v| !drop.contains(v)).collect();
        let mut k = 0;
        f.verts.retain(|_| {
            k += 1;
            keep[k - 1]
        });
        let mut k = 0;
        f.uvs.retain(|_| {
            k += 1;
            keep[k - 1]
        });
    }
    m.cleanup();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{check_mesh, signed_volume};
    use crate::primitives::{cube, uv_sphere};
    use crate::subdiv::subdivide;

    #[test]
    fn collapse_halves_a_ball_and_keeps_its_shape() {
        let ball = uv_sphere(1.0, 32, 16);
        let before = ball.triangle_count();
        let out = collapse(&ball, 0.25);
        let after = out.triangle_count();
        assert!(after <= before / 4 + 2, "{before} -> {after}");
        assert!(
            check_mesh(&out)
                .iter()
                .all(|f| f.kind != crate::check::FindingKind::FlippedNeighbours)
        );
        let v = signed_volume(&out);
        assert!(v > 3.0 && v < 4.3, "{v}");
    }

    #[test]
    fn planar_joins_a_cut_up_cube_back_to_six_sides() {
        let fine = subdivide(&subdivide(&cube(1.0), false), false);
        assert_eq!(fine.faces.len(), 96);
        let out = planar(&fine, 5.0);
        assert_eq!(out.faces.len(), 6, "{}", out.faces.len());
        assert!(check_mesh(&out).is_empty(), "{:?}", check_mesh(&out));
    }
}
