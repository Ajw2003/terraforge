//! Boolean (join, cut, overlap) between two closed meshes, using a BSP
//! tree in the style of csg.js. Faces are split where the shapes cross;
//! afterwards points that touch are welded and the T-shaped joins this
//! leaves are stitched, so the result is closed again.
//!
//! Works best on closed shapes. Open shapes give a result, but parts of it
//! may be missing.

use std::collections::{BTreeSet, HashMap};

use glam::{Vec2, Vec3};

use crate::mesh::{Edge, Face, Mesh, plane_basis, polygon_normal, triangulate_polygon};
use crate::modifiers::BoolOp;
use crate::ops;

const EPS: f32 = 1e-5;

#[derive(Clone, Copy, Debug)]
struct Plane {
    n: Vec3,
    w: f32,
}

impl Plane {
    fn flip(&mut self) {
        self.n = -self.n;
        self.w = -self.w;
    }
}

#[derive(Clone, Copy, Debug)]
struct Vert {
    p: Vec3,
    uv: Vec2,
}

#[derive(Clone, Debug)]
struct Poly {
    verts: Vec<Vert>,
    plane: Plane,
    material: u16,
    smooth: bool,
}

impl Poly {
    fn flip(&mut self) {
        self.verts.reverse();
        self.plane.flip();
    }
}

enum Side {
    Coplanar,
    Front,
    Back,
    Spanning,
}

/// Split `poly` by `plane`.
fn split(
    plane: &Plane,
    poly: Poly,
    co_front: &mut Vec<Poly>,
    co_back: &mut Vec<Poly>,
    front: &mut Vec<Poly>,
    back: &mut Vec<Poly>,
) {
    const COPLANAR: u8 = 0;
    const FRONT: u8 = 1;
    const BACK: u8 = 2;
    let mut kind = 0u8;
    let types: Vec<u8> = poly
        .verts
        .iter()
        .map(|v| {
            let t = plane.n.dot(v.p) - plane.w;
            let k = if t < -EPS {
                BACK
            } else if t > EPS {
                FRONT
            } else {
                COPLANAR
            };
            kind |= k;
            k
        })
        .collect();
    let side = match kind {
        0 => Side::Coplanar,
        1 => Side::Front,
        2 => Side::Back,
        _ => Side::Spanning,
    };
    match side {
        Side::Coplanar => {
            if plane.n.dot(poly.plane.n) > 0.0 {
                co_front.push(poly)
            } else {
                co_back.push(poly)
            }
        }
        Side::Front => front.push(poly),
        Side::Back => back.push(poly),
        Side::Spanning => {
            let mut f = Vec::new();
            let mut b = Vec::new();
            let n = poly.verts.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let (ti, tj) = (types[i], types[j]);
                let (vi, vj) = (poly.verts[i], poly.verts[j]);
                if ti != BACK {
                    f.push(vi);
                }
                if ti != FRONT {
                    b.push(vi);
                }
                if (ti | tj) == 3 {
                    let t = (plane.w - plane.n.dot(vi.p)) / plane.n.dot(vj.p - vi.p);
                    let v = Vert {
                        p: vi.p.lerp(vj.p, t),
                        uv: vi.uv.lerp(vj.uv, t),
                    };
                    f.push(v);
                    b.push(v);
                }
            }
            if f.len() >= 3 {
                front.push(Poly {
                    verts: f,
                    ..poly.clone()
                });
            }
            if b.len() >= 3 {
                back.push(Poly { verts: b, ..poly });
            }
        }
    }
}

/// A BSP tree kept in a flat list, so deep trees need no deep recursion.
#[derive(Default)]
struct Tree {
    nodes: Vec<Node>,
}

#[derive(Default)]
struct Node {
    plane: Option<Plane>,
    front: Option<usize>,
    back: Option<usize>,
    polys: Vec<Poly>,
}

impl Tree {
    fn new(polys: Vec<Poly>) -> Tree {
        let mut t = Tree {
            nodes: vec![Node::default()],
        };
        t.build(polys);
        t
    }

    fn build(&mut self, polys: Vec<Poly>) {
        let mut stack = vec![(0usize, polys)];
        while let Some((at, polys)) = stack.pop() {
            if polys.is_empty() {
                continue;
            }
            let mut polys = polys.into_iter();
            let mut co_f = Vec::new();
            let plane = match self.nodes[at].plane {
                Some(plane) => plane,
                None => {
                    // The first face gives the node its plane and stays at
                    // the node. Splitting it by its own plane could send it
                    // (or a piece of it) down to a child that picks the same
                    // plane again, for ever, if rounding put a point of it a
                    // hair off that plane.
                    let first = polys.next().expect("polys is not empty");
                    let plane = first.plane;
                    self.nodes[at].plane = Some(plane);
                    co_f.push(first);
                    plane
                }
            };
            let mut co_b = Vec::new();
            let mut front = Vec::new();
            let mut back = Vec::new();
            for p in polys {
                split(&plane, p, &mut co_f, &mut co_b, &mut front, &mut back);
            }
            self.nodes[at].polys.extend(co_f);
            self.nodes[at].polys.extend(co_b);
            if !front.is_empty() {
                let child = match self.nodes[at].front {
                    Some(c) => c,
                    None => {
                        self.nodes.push(Node::default());
                        let c = self.nodes.len() - 1;
                        self.nodes[at].front = Some(c);
                        c
                    }
                };
                stack.push((child, front));
            }
            if !back.is_empty() {
                let child = match self.nodes[at].back {
                    Some(c) => c,
                    None => {
                        self.nodes.push(Node::default());
                        let c = self.nodes.len() - 1;
                        self.nodes[at].back = Some(c);
                        c
                    }
                };
                stack.push((child, back));
            }
        }
    }

    /// Swap inside and outside.
    fn invert(&mut self) {
        for n in &mut self.nodes {
            for p in &mut n.polys {
                p.flip();
            }
            if let Some(pl) = &mut n.plane {
                pl.flip();
            }
            std::mem::swap(&mut n.front, &mut n.back);
        }
    }

    /// Remove the parts of `polys` that are inside this tree's shape.
    fn clip_polys(&self, polys: Vec<Poly>) -> Vec<Poly> {
        let mut out = Vec::new();
        let mut stack = vec![(0usize, polys)];
        while let Some((at, polys)) = stack.pop() {
            let node = &self.nodes[at];
            let Some(plane) = node.plane else {
                out.extend(polys);
                continue;
            };
            let mut front = Vec::new();
            let mut back = Vec::new();
            for p in polys {
                // Coplanar faces go with the side they face.
                let mut cf = Vec::new();
                let mut cb = Vec::new();
                split(&plane, p, &mut cf, &mut cb, &mut front, &mut back);
                front.extend(cf);
                back.extend(cb);
            }
            match node.front {
                Some(c) => stack.push((c, front)),
                None => out.extend(front),
            }
            if let Some(c) = node.back {
                stack.push((c, back));
            }
        }
        out
    }

    /// Remove every part of this tree's faces inside `other`'s shape.
    fn clip_to(&mut self, other: &Tree) {
        for i in 0..self.nodes.len() {
            let polys = std::mem::take(&mut self.nodes[i].polys);
            self.nodes[i].polys = other.clip_polys(polys);
        }
    }

    fn all_polys(&self) -> Vec<Poly> {
        self.nodes
            .iter()
            .flat_map(|n| n.polys.iter().cloned())
            .collect()
    }
}

fn to_polys(mesh: &Mesh) -> Vec<Poly> {
    let mut out = Vec::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        let ps = mesh.face_positions(fi as u32);
        let pieces: Vec<Vec<usize>> = if is_convex(&ps) {
            vec![(0..ps.len()).collect()]
        } else {
            triangulate_polygon(&ps)
                .into_iter()
                .map(|t| t.to_vec())
                .collect()
        };
        // A face whose corners are not all on one plane (a bent four-sided
        // face on a rounded shape) is cut into triangles, which always are,
        // so splitting it never leaves a piece that is off its own plane.
        let pieces = if pieces.len() == 1 && ps.len() > 3 && !is_flat(&ps) {
            (1..ps.len() - 1).map(|i| vec![0, i, i + 1]).collect()
        } else {
            pieces
        };
        for piece in pieces {
            let verts: Vec<Vert> = piece
                .iter()
                .map(|&c| Vert {
                    p: ps[c],
                    uv: f.uvs[c],
                })
                .collect();
            let pts: Vec<Vec3> = verts.iter().map(|v| v.p).collect();
            let n = polygon_normal(&pts);
            if n.length_squared() < 0.5 {
                continue;
            }
            let plane = Plane {
                n,
                w: n.dot(pts[0]),
            };
            out.push(Poly {
                verts,
                plane,
                material: f.material,
                smooth: f.smooth,
            });
        }
    }
    out
}

/// Whether every corner is on the face's plane, as `split` tells it.
fn is_flat(ps: &[Vec3]) -> bool {
    let n = polygon_normal(ps);
    if n.length_squared() < 0.5 {
        return true;
    }
    let w = n.dot(ps[0]);
    ps.iter().all(|p| (n.dot(*p) - w).abs() <= EPS * 0.5)
}

fn is_convex(ps: &[Vec3]) -> bool {
    if ps.len() <= 3 {
        return true;
    }
    let n = polygon_normal(ps);
    let (u, v) = plane_basis(n);
    let pts: Vec<Vec2> = ps.iter().map(|p| Vec2::new(p.dot(u), p.dot(v))).collect();
    let k = pts.len();
    (0..k).all(|i| {
        let (a, b, c) = (pts[i], pts[(i + 1) % k], pts[(i + 2) % k]);
        (b - a).perp_dot(c - b) >= -1e-9
    })
}

/// Join, cut or overlap `a` with `b` (both in the same space). Materials of
/// `b` are added to `a`'s list by name.
pub fn boolean(a: &Mesh, b: &Mesh, op: BoolOp) -> Mesh {
    // Put b's material numbers into a's list.
    let mut result = Mesh {
        materials: a.materials.clone(),
        ..Default::default()
    };
    if result.materials.is_empty() {
        result.materials.push(Default::default());
    }
    let mut b_fixed = b.clone();
    let mat_map: Vec<u16> = b
        .materials
        .iter()
        .map(
            |m| match result.materials.iter().position(|s| s.name == m.name) {
                Some(i) => i as u16,
                None => {
                    result.materials.push(m.clone());
                    (result.materials.len() - 1) as u16
                }
            },
        )
        .collect();
    for f in &mut b_fixed.faces {
        f.material = mat_map.get(f.material as usize).copied().unwrap_or(0);
    }
    let mut ta = Tree::new(to_polys(a));
    let mut tb = Tree::new(to_polys(&b_fixed));
    let polys = match op {
        BoolOp::Join => {
            ta.clip_to(&tb);
            tb.clip_to(&ta);
            tb.invert();
            tb.clip_to(&ta);
            tb.invert();
            ta.build(tb.all_polys());
            ta.all_polys()
        }
        BoolOp::Cut => {
            ta.invert();
            ta.clip_to(&tb);
            tb.clip_to(&ta);
            tb.invert();
            tb.clip_to(&ta);
            tb.invert();
            ta.build(tb.all_polys());
            ta.invert();
            ta.all_polys()
        }
        BoolOp::Overlap => {
            ta.invert();
            tb.clip_to(&ta);
            tb.invert();
            ta.clip_to(&tb);
            tb.clip_to(&ta);
            ta.build(tb.all_polys());
            ta.invert();
            ta.all_polys()
        }
    };
    for p in polys {
        let start = result.positions.len() as u32;
        let mut f = Face::new((start..start + p.verts.len() as u32).collect());
        f.uvs = p.verts.iter().map(|v| v.uv).collect();
        f.material = p.material;
        f.smooth = p.smooth;
        result.positions.extend(p.verts.iter().map(|v| v.p));
        result.faces.push(f);
    }
    let scale = result
        .bounds()
        .map(|(lo, hi)| (hi - lo).length())
        .unwrap_or(1.0)
        .max(1e-3);
    ops::merge_by_distance(&mut result, None, 1e-5 * scale.max(1.0));
    stitch_t_joins(&mut result, 1e-5 * scale.max(1.0));
    result.cleanup();
    // Keep hard edges where the original meshes had them (by position).
    let sharp_at: BTreeSet<(IVec, IVec)> = [a, b]
        .iter()
        .flat_map(|m| {
            m.sharp
                .iter()
                .map(|e| key_pair(m.positions[e.0 as usize], m.positions[e.1 as usize]))
                .collect::<Vec<_>>()
        })
        .collect();
    if !sharp_at.is_empty() {
        for e in result.all_edges() {
            if sharp_at.contains(&key_pair(
                result.positions[e.0 as usize],
                result.positions[e.1 as usize],
            )) {
                result.sharp.insert(e);
            }
        }
    }
    result
}

type IVec = (i64, i64, i64);

fn key_pair(a: Vec3, b: Vec3) -> (IVec, IVec) {
    let k = |p: Vec3| {
        (
            (p.x * 1e4).round() as i64,
            (p.y * 1e4).round() as i64,
            (p.z * 1e4).round() as i64,
        )
    };
    let (x, y) = (k(a), k(b));
    if x <= y { (x, y) } else { (y, x) }
}

/// Where a point lies in the middle of another face's edge, put it into that
/// edge so the two faces share it (closes hairline cracks).
pub fn stitch_t_joins(mesh: &mut Mesh, eps: f32) {
    let n = mesh.positions.len();
    if n == 0 {
        return;
    }
    let edges: Vec<Edge> = mesh
        .faces
        .iter()
        .flat_map(|f| f.edges().collect::<Vec<_>>())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let avg = edges.iter().map(|e| mesh.edge_length(*e)).sum::<f32>() / edges.len().max(1) as f32;
    let cell = avg.max(eps * 10.0);
    let key = |p: Vec3| {
        (
            (p.x / cell).floor() as i64,
            (p.y / cell).floor() as i64,
            (p.z / cell).floor() as i64,
        )
    };
    let mut grid: HashMap<IVec, Vec<u32>> = HashMap::new();
    for (i, p) in mesh.positions.iter().enumerate() {
        grid.entry(key(*p)).or_default().push(i as u32);
    }
    // For every edge, the points lying on it, sorted by distance from e.0.
    let mut on_edge: HashMap<Edge, Vec<(f32, u32)>> = HashMap::new();
    for e in edges {
        let (a, b) = (mesh.positions[e.0 as usize], mesh.positions[e.1 as usize]);
        let len = a.distance(b);
        if len < eps * 2.0 {
            continue;
        }
        let dir = (b - a) / len;
        let (lo, hi) = (
            key(a.min(b) - Vec3::splat(eps)),
            key(a.max(b) + Vec3::splat(eps)),
        );
        // Skip very long edges crossing many cells only if the grid would be
        // huge; low-poly meshes are fine.
        let cells = ((hi.0 - lo.0 + 1) * (hi.1 - lo.1 + 1) * (hi.2 - lo.2 + 1)) as usize;
        let candidates: Vec<u32> = if cells > 4096 {
            (0..n as u32).collect()
        } else {
            let mut c = Vec::new();
            for x in lo.0..=hi.0 {
                for y in lo.1..=hi.1 {
                    for z in lo.2..=hi.2 {
                        if let Some(l) = grid.get(&(x, y, z)) {
                            c.extend_from_slice(l);
                        }
                    }
                }
            }
            c
        };
        for v in candidates {
            if v == e.0 || v == e.1 {
                continue;
            }
            let p = mesh.positions[v as usize];
            let t = (p - a).dot(dir);
            if t <= eps || t >= len - eps {
                continue;
            }
            if (a + dir * t).distance(p) <= eps {
                on_edge.entry(e).or_default().push((t, v));
            }
        }
    }
    if on_edge.is_empty() {
        return;
    }
    for list in on_edge.values_mut() {
        list.sort_by(|x, y| x.0.total_cmp(&y.0));
        list.dedup_by_key(|x| x.1);
    }
    for f in &mut mesh.faces {
        let k = f.len();
        let mut verts = Vec::with_capacity(k);
        let mut uvs = Vec::with_capacity(k);
        for i in 0..k {
            let (a, b) = (f.verts[i], f.verts[(i + 1) % k]);
            verts.push(a);
            uvs.push(f.uvs[i]);
            if let Some(list) = on_edge.get(&Edge::new(a, b)) {
                let len = mesh.positions[a as usize].distance(mesh.positions[b as usize]);
                let iter: Box<dyn Iterator<Item = &(f32, u32)>> = if a < b {
                    Box::new(list.iter())
                } else {
                    Box::new(list.iter().rev())
                };
                for &(t, v) in iter {
                    let tt = if a < b { t / len } else { 1.0 - t / len };
                    verts.push(v);
                    uvs.push(f.uvs[i].lerp(f.uvs[(i + 1) % k], tt));
                }
            }
        }
        f.verts = verts;
        f.uvs = uvs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{check_mesh, signed_volume};
    use crate::primitives::cube;
    use glam::Mat4;

    fn moved(mut m: Mesh, by: Vec3) -> Mesh {
        m.transform(Mat4::from_translation(by));
        m
    }

    #[test]
    fn join_cut_overlap_volumes() {
        let a = cube(2.0);
        let b = moved(cube(2.0), Vec3::new(1.0, 1.0, 1.0));
        let cases = [
            (BoolOp::Join, 15.0),
            (BoolOp::Cut, 7.0),
            (BoolOp::Overlap, 1.0),
        ];
        for (op, want) in cases {
            let r = boolean(&a, &b, op);
            let v = signed_volume(&r);
            assert!((v - want).abs() < 1e-3, "{op:?}: {v}");
            let problems: Vec<_> = check_mesh(&r)
                .into_iter()
                .filter(|f| f.kind != crate::check::FindingKind::NotFlat)
                .collect();
            assert!(
                problems.is_empty(),
                "{op:?}: {:?}",
                problems.iter().map(|p| &p.message).collect::<Vec<_>>()
            );
            assert!(crate::check::open_edges(&r).is_empty(), "{op:?} has holes");
        }
    }

    #[test]
    fn hole_through_a_block() {
        let a = cube(2.0);
        let mut drill = crate::primitives::cone(0.5, 0.5, 4.0, 12);
        drill.transform(Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2));
        let r = boolean(&a, &drill, BoolOp::Cut);
        assert!(crate::check::open_edges(&r).is_empty());
        let v = signed_volume(&r);
        assert!(v < 8.0 - 1.4 && v > 8.0 - 1.6, "{v}");
    }

    #[test]
    fn bent_faces_do_not_hang() {
        // A subdivided sphere's four-sided faces are slightly bent. Before
        // they were cut into triangles, building the tree from them never
        // finished.
        let sphere = crate::subdiv::subdivide(&crate::primitives::uv_sphere(1.0, 32, 16), true);
        assert!(sphere.faces.iter().any(|f| f.len() == 4));
        let r = boolean(&sphere, &cube(1.2), BoolOp::Cut);
        assert!(crate::check::open_edges(&r).is_empty());
        let v = signed_volume(&r);
        // The sphere (a little under 4.19) less the cube inside it (1.728).
        assert!(v > 2.2 && v < 2.5, "{v}");
    }
}
