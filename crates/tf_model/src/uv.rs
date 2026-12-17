//! UV maps: how a flat picture (texture) is laid onto the model.
//!
//! - `smart_project` cuts the model where faces turn sharply and lays each
//!   piece flat. Quick, needs no seams.
//! - `unwrap` cuts along the seams you marked and flattens each piece with
//!   as little stretching as it can (least squares conformal maps).
//! - `pack` spreads the pieces over the square without overlap, all at the
//!   same scale.

use std::collections::{BTreeSet, HashMap};

use glam::{Vec2, Vec3};

use crate::mesh::{Edge, Mesh, plane_basis};

/// One face corner: (face, corner index).
pub type Corner = (u32, usize);

/// What unwrapping did, for the status bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnwrapReport {
    pub islands: usize,
    /// Pieces with no seam to open them; they were laid flat the quick way
    /// instead and will stretch. Mark seams on them and unwrap again.
    pub closed_pieces: usize,
}

impl UnwrapReport {
    pub fn message(&self) -> String {
        let mut s = format!("Laid the model flat in {} pieces.", self.islands);
        if self.closed_pieces > 0 {
            s.push_str(&format!(
                " {} closed pieces had no seam to open them, so they were laid flat the quick way; mark seams on them for a cleaner result.",
                self.closed_pieces
            ));
        }
        s
    }
}

fn face_set(mesh: &Mesh, faces: Option<&BTreeSet<u32>>) -> BTreeSet<u32> {
    match faces {
        Some(f) => f.clone(),
        None => (0..mesh.faces.len() as u32).collect(),
    }
}

/// Faces joined across edges that are not seams (and not cut by
/// `extra_cut`), as connected pieces.
pub fn islands(
    mesh: &Mesh,
    faces: &BTreeSet<u32>,
    cut: &dyn Fn(Edge, u32, u32) -> bool,
) -> Vec<Vec<u32>> {
    let ef = mesh.edge_faces();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &start in faces {
        if !seen.insert(start) {
            continue;
        }
        let mut list = vec![start];
        let mut i = 0;
        while i < list.len() {
            let f = list[i];
            i += 1;
            for e in mesh.faces[f as usize].edges() {
                let users = &ef[&e];
                if users.len() != 2 {
                    continue;
                }
                for &g in users {
                    if g != f && faces.contains(&g) && !cut(e, f, g) && seen.insert(g) {
                        list.push(g);
                    }
                }
            }
        }
        out.push(list);
    }
    out
}

/// Corners of one island that share a point in the UV map. Corners at the
/// same vertex are joined unless a seam runs between them.
fn corner_groups(mesh: &Mesh, island: &[u32]) -> (HashMap<Corner, usize>, usize) {
    let mut parent: HashMap<Corner, Corner> = HashMap::new();
    fn find(p: &mut HashMap<Corner, Corner>, c: Corner) -> Corner {
        let mut r = c;
        while p[&r] != r {
            r = p[&r];
        }
        let mut x = c;
        while p[&x] != r {
            let n = p[&x];
            p.insert(x, r);
            x = n;
        }
        r
    }
    for &f in island {
        for c in 0..mesh.faces[f as usize].len() {
            parent.insert((f, c), (f, c));
        }
    }
    let set: BTreeSet<u32> = island.iter().copied().collect();
    let ef = mesh.edge_faces();
    for &f in island {
        let face = &mesh.faces[f as usize];
        for (i, (a, b)) in face.directed_edges().enumerate() {
            let e = Edge::new(a, b);
            if mesh.seams.contains(&e) {
                continue;
            }
            for &g in &ef[&e] {
                if g == f || !set.contains(&g) || ef[&e].len() != 2 {
                    continue;
                }
                let gf = &mesh.faces[g as usize];
                let ga = gf.corner_of(a).unwrap();
                let gb = gf.corner_of(b).unwrap();
                for (c1, c2) in [((f, i), (g, ga)), ((f, (i + 1) % face.len()), (g, gb))] {
                    let (r1, r2) = (find(&mut parent, c1), find(&mut parent, c2));
                    if r1 != r2 {
                        parent.insert(r1, r2);
                    }
                }
            }
        }
    }
    let mut ids: HashMap<Corner, usize> = HashMap::new();
    let mut roots: HashMap<Corner, usize> = HashMap::new();
    // Sorted, so the same mesh always unwraps the same way.
    let mut keys: Vec<Corner> = parent.keys().copied().collect();
    keys.sort_unstable();
    for c in keys {
        let r = find(&mut parent, c);
        let n = roots.len();
        let id = *roots.entry(r).or_insert(n);
        ids.insert(c, id);
    }
    let n = roots.len();
    (ids, n)
}

/// Lay pieces flat by projecting each from the direction its faces mostly
/// face. Faces turning more than `angle_limit` degrees from a piece's
/// direction start a new piece. Then packs. `faces` None means all faces.
pub fn smart_project(
    mesh: &mut Mesh,
    faces: Option<&BTreeSet<u32>>,
    angle_limit: f32,
    margin: f32,
) -> usize {
    let set = face_set(mesh, faces);
    let cos = angle_limit.to_radians().cos();
    let mut order: Vec<u32> = set.iter().copied().collect();
    order.sort_by(|a, b| mesh.face_area(*b).total_cmp(&mesh.face_area(*a)));
    let mut dirs: Vec<Vec3> = Vec::new();
    let mut group: HashMap<u32, usize> = HashMap::new();
    for &f in &order {
        let n = mesh.face_normal(f);
        let best = dirs
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.dot(n)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let g = match best {
            Some((i, d)) if d >= cos => i,
            _ => {
                dirs.push(n);
                dirs.len() - 1
            }
        };
        group.insert(f, g);
    }
    let pieces = islands(mesh, &set, &|_, f, g| group[&f] != group[&g]);
    for piece in &pieces {
        let (u, v) = plane_basis(dirs[group[&piece[0]]]);
        for &f in piece {
            let face = &mut mesh.faces[f as usize];
            for (c, &vi) in face.verts.iter().enumerate() {
                let p = mesh.positions[vi as usize];
                face.uvs[c] = Vec2::new(p.dot(u), p.dot(v));
            }
        }
    }
    pack(mesh, &pieces, margin);
    pieces.len()
}

/// Cut along seams and flatten each piece with least stretching, then pack.
pub fn unwrap(mesh: &mut Mesh, faces: Option<&BTreeSet<u32>>, margin: f32) -> UnwrapReport {
    let set = face_set(mesh, faces);
    let pieces = islands(mesh, &set, &|e, _, _| mesh.seams.contains(&e));
    let mut report = UnwrapReport {
        islands: pieces.len(),
        closed_pieces: 0,
    };
    let mut final_pieces = Vec::new();
    for piece in pieces {
        let ef = mesh.edge_faces();
        let pset: BTreeSet<u32> = piece.iter().copied().collect();
        let open = piece.iter().any(|&f| {
            mesh.faces[f as usize].edges().any(|e| {
                mesh.seams.contains(&e) || ef[&e].iter().filter(|g| pset.contains(g)).count() != 2
            })
        });
        if !open {
            report.closed_pieces += 1;
            let sub: BTreeSet<u32> = piece.iter().copied().collect();
            // Quick fallback for this piece only, packed with the rest below.
            let mut tmp = mesh.clone();
            smart_project(&mut tmp, Some(&sub), 66.0, margin);
            let normal_groups = islands(&tmp, &sub, &|e, f, g| {
                let (a, b) = (
                    tmp.faces[f as usize].uv_of(e.0),
                    tmp.faces[g as usize].uv_of(e.0),
                );
                let (c, d) = (
                    tmp.faces[f as usize].uv_of(e.1),
                    tmp.faces[g as usize].uv_of(e.1),
                );
                a.zip(b).is_none_or(|(a, b)| a.distance(b) > 1e-6)
                    || c.zip(d).is_none_or(|(c, d)| c.distance(d) > 1e-6)
            });
            for &f in &piece {
                mesh.faces[f as usize].uvs = tmp.faces[f as usize].uvs.clone();
            }
            final_pieces.extend(normal_groups);
            continue;
        }
        lscm(mesh, &piece);
        final_pieces.push(piece);
    }
    report.islands = final_pieces.len();
    pack(mesh, &final_pieces, margin);
    report
}

/// Least squares conformal map for one piece (writes the face UVs).
fn lscm(mesh: &mut Mesh, piece: &[u32]) {
    let (ids, n) = corner_groups(mesh, piece);
    // 3D point for each UV point.
    let mut p3 = vec![Vec3::ZERO; n];
    for (&(f, c), &id) in &ids {
        p3[id] = mesh.positions[mesh.faces[f as usize].verts[c] as usize];
    }
    // Triangles in UV-point ids.
    let mut tris: Vec<[usize; 3]> = Vec::new();
    for &f in piece {
        for t in mesh.triangulate_face(f) {
            tris.push([ids[&(f, t[0])], ids[&(f, t[1])], ids[&(f, t[2])]]);
        }
    }
    // Start from a flat projection (also the fallback).
    let avg_n: Vec3 = piece
        .iter()
        .map(|&f| mesh.face_normal(f) * mesh.face_area(f))
        .sum::<Vec3>();
    let (bu, bv) = plane_basis(avg_n.normalize_or(Vec3::Y));
    let mut uv: Vec<Vec2> = p3.iter().map(|p| Vec2::new(p.dot(bu), p.dot(bv))).collect();
    if n >= 3 && !tris.is_empty() {
        // Pins: two points far apart. Some pin choices fold a piece over
        // itself, so try a few and keep the map with the fewest flipped
        // triangles.
        let far = |from: usize| {
            (0..n)
                .max_by(|&a, &b| {
                    p3[a]
                        .distance(p3[from])
                        .total_cmp(&p3[b].distance(p3[from]))
                })
                .unwrap()
        };
        let mut choices = vec![{
            let p0 = far(0);
            (p0, far(p0))
        }];
        let (lo, hi) = p3.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
        let axis = (hi - lo).max_position();
        let along = |i: usize| p3[i][axis];
        let amin = (0..n)
            .min_by(|&a, &b| along(a).total_cmp(&along(b)))
            .unwrap();
        let amax = (0..n)
            .max_by(|&a, &b| along(a).total_cmp(&along(b)))
            .unwrap();
        choices.push((amin, amax));
        let mut best: Option<(usize, Vec<Vec2>)> = None;
        for (p0, p1) in choices {
            if p0 == p1 {
                continue;
            }
            let d = p3[p0].distance(p3[p1]);
            let pins: HashMap<usize, Vec2> = [(p0, Vec2::ZERO), (p1, Vec2::new(d, 0.0))]
                .into_iter()
                .collect();
            let Some(mut sol) = solve_lscm(&p3, &tris, n, &pins, &uv) else {
                continue;
            };
            let signed = |sol: &[Vec2], t: &[usize; 3]| {
                (sol[t[1]] - sol[t[0]]).perp_dot(sol[t[2]] - sol[t[0]])
            };
            // Make sure the map is not a mirror image.
            let area: f32 = tris.iter().map(|t| signed(&sol, t)).sum();
            if area < 0.0 {
                for p in &mut sol {
                    p.y = -p.y;
                }
            }
            let flipped = tris.iter().filter(|t| signed(&sol, t) < 0.0).count();
            if best.as_ref().is_none_or(|(b, _)| flipped < *b) {
                best = Some((flipped, sol));
            }
            if flipped == 0 {
                break;
            }
        }
        if let Some((_, sol)) = best {
            uv = sol;
        }
    }
    for (&(f, c), &id) in &ids {
        mesh.faces[f as usize].uvs[c] = uv[id];
    }
}

/// Solve the LSCM least squares problem with conjugate gradients on the
/// normal equations. Unknowns: u0..un, v0..vn (pinned ones fixed).
fn solve_lscm(
    p3: &[Vec3],
    tris: &[[usize; 3]],
    n: usize,
    pins: &HashMap<usize, Vec2>,
    start: &[Vec2],
) -> Option<Vec<Vec2>> {
    // Column numbers for free unknowns.
    let mut col = vec![usize::MAX; 2 * n];
    let mut free = 0;
    for i in 0..n {
        if !pins.contains_key(&i) {
            col[i] = free;
            col[n + i] = free + 1;
            free += 2;
        }
    }
    // Rows as sparse lists, with the pinned part moved to the right side.
    let mut rows: Vec<Vec<(usize, f64)>> = Vec::with_capacity(tris.len() * 2);
    let mut rhs: Vec<f64> = Vec::with_capacity(tris.len() * 2);
    for t in tris {
        let (a, b, c) = (
            p3[t[0]].as_dvec3(),
            p3[t[1]].as_dvec3(),
            p3[t[2]].as_dvec3(),
        );
        let x = (b - a).normalize_or_zero();
        let nrm = (b - a).cross(c - a);
        let area2 = nrm.length();
        if area2 < 1e-14 {
            continue;
        }
        let y = nrm.normalize().cross(x);
        let z = [
            glam::DVec2::ZERO,
            glam::DVec2::new((b - a).dot(x), 0.0),
            glam::DVec2::new((c - a).dot(x), (c - a).dot(y)),
        ];
        // W_j = z_{j+2} - z_{j+1} (complex).
        let w = [z[2] - z[1], z[0] - z[2], z[1] - z[0]];
        let s = 1.0 / area2.sqrt();
        for imag in [false, true] {
            let mut row = Vec::with_capacity(6);
            let mut r = 0.0;
            for j in 0..3 {
                let (wr, wi) = (w[j].x * s, w[j].y * s);
                // real: wr*u - wi*v ; imag: wi*u + wr*v
                let (cu, cv) = if imag { (wi, wr) } else { (wr, -wi) };
                let v = t[j];
                match pins.get(&v) {
                    Some(p) => r -= cu * p.x as f64 + cv * p.y as f64,
                    None => {
                        row.push((col[v], cu));
                        row.push((col[n + v], cv));
                    }
                }
            }
            rows.push(row);
            rhs.push(r);
        }
    }
    let mut x = vec![0.0f64; free];
    for i in 0..n {
        if col[i] != usize::MAX {
            x[col[i]] = start[i].x as f64;
            x[col[n + i]] = start[i].y as f64;
        }
    }
    let mul_a = |x: &[f64]| -> Vec<f64> {
        rows.iter()
            .map(|r| r.iter().map(|&(c, v)| v * x[c]).sum())
            .collect()
    };
    let mul_at = |y: &[f64]| -> Vec<f64> {
        let mut out = vec![0.0; free];
        for (r, &yv) in rows.iter().zip(y) {
            for &(c, v) in r {
                out[c] += v * yv;
            }
        }
        out
    };
    // CGLS.
    let ax = mul_a(&x);
    let mut r: Vec<f64> = rhs.iter().zip(&ax).map(|(b, a)| b - a).collect();
    let mut s = mul_at(&r);
    let mut p = s.clone();
    let mut gamma: f64 = s.iter().map(|v| v * v).sum();
    let tol = gamma * 1e-16;
    for _ in 0..(free * 2).clamp(50, 5000) {
        if gamma <= tol || gamma < 1e-24 {
            break;
        }
        let q = mul_a(&p);
        let qq: f64 = q.iter().map(|v| v * v).sum();
        if qq <= 0.0 {
            break;
        }
        let alpha = gamma / qq;
        for i in 0..free {
            x[i] += alpha * p[i];
        }
        for i in 0..r.len() {
            r[i] -= alpha * q[i];
        }
        s = mul_at(&r);
        let g2: f64 = s.iter().map(|v| v * v).sum();
        let beta = g2 / gamma;
        gamma = g2;
        for i in 0..free {
            p[i] = s[i] + beta * p[i];
        }
    }
    if x.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some(
        (0..n)
            .map(|i| match pins.get(&i) {
                Some(p) => *p,
                None => Vec2::new(x[col[i]] as f32, x[col[n + i]] as f32),
            })
            .collect(),
    )
}

/// Lay the pieces side by side in the 0..1 square without overlap. Each
/// piece is scaled so a metre on the model is the same size in the map,
/// and turned to take the least room. `margin` is the gap between pieces
/// as a share of the square (0.01 = 1 %).
pub fn pack(mesh: &mut Mesh, pieces: &[Vec<u32>], margin: f32) {
    if pieces.is_empty() {
        return;
    }
    struct Piece {
        faces: Vec<u32>,
        lo: Vec2,
        size: Vec2,
    }
    let mut list = Vec::new();
    let mut total = 0.0f32;
    for faces in pieces {
        // Scale to match the 3D area.
        let mut uv_area = 0.0f32;
        let mut area3 = 0.0f32;
        for &f in faces {
            let face = &mesh.faces[f as usize];
            area3 += mesh.face_area(f);
            let k = face.len();
            let mut a = 0.0;
            for i in 0..k {
                a += face.uvs[i].perp_dot(face.uvs[(i + 1) % k]);
            }
            uv_area += a.abs() * 0.5;
        }
        let scale = if uv_area > 1e-12 {
            (area3 / uv_area).sqrt()
        } else {
            1.0
        };
        // Best turn (0 to 90 degrees in 3 degree steps).
        let pts: Vec<Vec2> = faces
            .iter()
            .flat_map(|&f| mesh.faces[f as usize].uvs.clone())
            .map(|p| p * scale)
            .collect();
        let mut best = (f32::MAX, 0.0f32);
        for step in 0..30 {
            let a = (step as f32 * 3.0).to_radians();
            let rot = Vec2::from_angle(a);
            let (lo, hi) = pts.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| {
                let q = rot.rotate(*p);
                (lo.min(q), hi.max(q))
            });
            let sz = hi - lo;
            // Prefer standing tall pieces upright (wider than tall).
            let area = sz.x * sz.y;
            if area < best.0 - 1e-9 {
                best = (area, a);
            }
        }
        let rot = Vec2::from_angle(best.1);
        for &f in faces {
            for uv in &mut mesh.faces[f as usize].uvs {
                *uv = rot.rotate(*uv * scale);
            }
        }
        let (lo, hi) = faces
            .iter()
            .flat_map(|&f| mesh.faces[f as usize].uvs.clone())
            .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let size = (hi - lo).max(Vec2::splat(1e-6));
        total += size.x * size.y;
        list.push(Piece {
            faces: faces.clone(),
            lo,
            size,
        });
    }
    let gap = margin.max(0.0) * total.sqrt();
    list.sort_by(|a, b| b.size.y.total_cmp(&a.size.y));
    let row_width = (total * 1.15)
        .sqrt()
        .max(list.iter().map(|p| p.size.x).fold(0.0, f32::max));
    // Shelf packing.
    let mut x = 0.0f32;
    let mut y = 0.0f32;
    let mut row_h = 0.0f32;
    let mut places = Vec::with_capacity(list.len());
    for p in &list {
        if x > 0.0 && x + p.size.x > row_width {
            x = 0.0;
            y += row_h + gap;
            row_h = 0.0;
        }
        places.push(Vec2::new(x, y));
        x += p.size.x + gap;
        row_h = row_h.max(p.size.y);
    }
    let used = Vec2::new(
        list.iter()
            .zip(&places)
            .map(|(p, at)| at.x + p.size.x)
            .fold(0.0, f32::max),
        y + row_h,
    );
    let side = used.x.max(used.y).max(1e-9);
    let inset = margin.max(0.0) * 0.5;
    let fit = (1.0 - 2.0 * inset) / side;
    for (p, at) in list.iter().zip(&places) {
        for &f in &p.faces {
            for uv in &mut mesh.faces[f as usize].uvs {
                *uv = Vec2::splat(inset) + (*uv - p.lo + *at) * fit;
            }
        }
    }
}

/// Give every face the whole square (quads get the four corners).
pub fn reset(mesh: &mut Mesh, faces: Option<&BTreeSet<u32>>) {
    for f in face_set(mesh, faces) {
        let face = &mut mesh.faces[f as usize];
        let k = face.len();
        face.uvs = if k == 4 {
            vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ]
        } else {
            (0..k)
                .map(|i| {
                    let a = i as f32 / k as f32 * std::f32::consts::TAU;
                    Vec2::new(0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin())
                })
                .collect()
        };
    }
}

/// Mark seams wherever the UV map is already cut (for example after smart
/// project), so a later unwrap keeps the same pieces.
pub fn seams_from_map(mesh: &mut Mesh) {
    let ef = mesh.edge_faces();
    for (e, fs) in &ef {
        if fs.len() != 2 {
            continue;
        }
        let (f, g) = (&mesh.faces[fs[0] as usize], &mesh.faces[fs[1] as usize]);
        let same = |v: u32| {
            f.uv_of(v)
                .zip(g.uv_of(v))
                .is_some_and(|(a, b)| a.distance(b) < 1e-6)
        };
        if !same(e.0) || !same(e.1) {
            mesh.seams.insert(*e);
        }
    }
}

fn uv_area(f: &crate::mesh::Face) -> f32 {
    let k = f.len();
    let mut a = 0.0;
    for i in 0..k {
        a += f.uvs[i].perp_dot(f.uvs[(i + 1) % k]);
    }
    a.abs() * 0.5
}

/// Faces that have real size but no room in the map (all their UV corners
/// on one spot or one line), such as faces added after unwrapping.
pub fn faces_without_room(mesh: &Mesh) -> usize {
    (0..mesh.faces.len())
        .filter(|&fi| uv_area(&mesh.faces[fi]) < 1e-9 && mesh.face_area(fi as u32) > 1e-9)
        .count()
}

/// How much the map stretches: 1.0 is none. Average over faces of the
/// ratio between the face's share of UV area and its share of 3D area.
/// Faces with no room in the map are left out (see [`faces_without_room`]).
pub fn stretch(mesh: &Mesh) -> f32 {
    let mut a3 = Vec::new();
    let mut a2 = Vec::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        let a = uv_area(f);
        if a < 1e-9 {
            continue;
        }
        a3.push(mesh.face_area(fi as u32));
        a2.push(a);
    }
    let (t3, t2): (f32, f32) = (a3.iter().sum(), a2.iter().sum());
    if t3 <= 0.0 || t2 <= 0.0 {
        return f32::MAX;
    }
    let mut s = 0.0;
    for (x, y) in a3.iter().zip(&a2) {
        let r = (y / t2) / (x / t3).max(1e-12);
        s += if r > 1.0 { r } else { 1.0 / r.max(1e-6) } * x / t3;
    }
    s
}

/// True if no two faces overlap in the map (checks triangle pairs; meant
/// for tests and small models).
pub fn has_overlap(mesh: &Mesh) -> bool {
    let mut tris: Vec<[Vec2; 3]> = Vec::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        for t in mesh.triangulate_face(fi as u32) {
            tris.push([f.uvs[t[0]], f.uvs[t[1]], f.uvs[t[2]]]);
        }
    }
    let inside = |p: Vec2, t: &[Vec2; 3]| {
        let s = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
        let (d1, d2, d3) = (s(t[0], t[1]), s(t[1], t[2]), s(t[2], t[0]));
        let e = 1e-7;
        (d1 > e && d2 > e && d3 > e) || (d1 < -e && d2 < -e && d3 < -e)
    };
    for i in 0..tris.len() {
        let ci = (tris[i][0] + tris[i][1] + tris[i][2]) / 3.0;
        for (j, t) in tris.iter().enumerate() {
            if i != j && inside(ci, t) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::{cone, cube, uv_sphere};

    fn in_square(m: &Mesh) -> bool {
        m.faces
            .iter()
            .flat_map(|f| f.uvs.iter())
            .all(|p| p.x >= -1e-5 && p.y >= -1e-5 && p.x <= 1.0 + 1e-5 && p.y <= 1.0 + 1e-5)
    }

    #[test]
    fn smart_project_cube_gives_six_pieces() {
        let mut m = cube(1.0);
        let n = smart_project(&mut m, None, 66.0, 0.02);
        assert_eq!(n, 6);
        assert!(in_square(&m));
        assert!(!has_overlap(&m));
        assert!(stretch(&m) < 1.01);
    }

    #[test]
    fn unwrap_cube_along_its_seams_is_one_piece_without_stretch() {
        let mut m = cube(1.0);
        let r = unwrap(&mut m, None, 0.02);
        assert_eq!(r.islands, 1, "{r:?}");
        assert_eq!(r.closed_pieces, 0);
        assert!(in_square(&m));
        assert!(!has_overlap(&m));
        assert!(stretch(&m) < 1.05, "{}", stretch(&m));
    }

    #[test]
    fn unwrap_cylinder_and_ball() {
        let mut c = cone(0.5, 0.5, 2.0, 12);
        let r = unwrap(&mut c, None, 0.02);
        assert_eq!(r.closed_pieces, 0);
        assert!(!has_overlap(&c));
        assert!(stretch(&c) < 1.2, "{}", stretch(&c));
        let mut b = uv_sphere(1.0, 16, 8);
        let r = unwrap(&mut b, None, 0.02);
        assert_eq!(r.closed_pieces, 0);
        assert!(in_square(&b));
        assert!(!has_overlap(&b));
    }

    #[test]
    fn unwrap_without_seams_falls_back_and_says_so() {
        let mut m = cube(1.0);
        m.seams.clear();
        let r = unwrap(&mut m, None, 0.02);
        assert_eq!(r.closed_pieces, 1);
        assert!(r.message().contains("mark seams"));
        assert!(!has_overlap(&m));
    }

    #[test]
    fn seams_from_map_matches_smart_project() {
        let mut m = cube(1.0);
        m.seams.clear();
        smart_project(&mut m, None, 66.0, 0.02);
        seams_from_map(&mut m);
        assert_eq!(m.seams.len(), 12);
    }

    #[test]
    fn a_face_added_after_unwrapping_has_no_room_and_no_wild_stretch() {
        let mut m = cube(1.0);
        let before = stretch(&m);
        m.faces.remove(0);
        crate::ops::fill_holes(&mut m);
        assert_eq!(faces_without_room(&m), 1);
        assert!(stretch(&m) < before + 0.5, "{}", stretch(&m));
    }
}
