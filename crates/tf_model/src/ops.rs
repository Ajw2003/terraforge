//! Edit tools: the things Blender's Edit mode does to vertices, edges and
//! faces. Every tool changes the mesh in place and returns what should be
//! selected afterwards (usually the new parts, so they can be moved next).
//!
//! The tools never leave half-made faces: a mesh that was closed stays
//! closed and faces keep pointing the same way as their neighbours.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::mesh::{Edge, Face, Mesh, clean_face, polygon_normal};
use crate::select::{MeshSelection, edge_ring};

/// Why a tool did nothing. The text is shown to the user as is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditError(pub String);

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EditError {}

fn err<T>(msg: &str) -> Result<T, EditError> {
    Err(EditError(msg.to_string()))
}

pub type EditResult = Result<MeshSelection, EditError>;

// ---------------------------------------------------------------------
// Move, turn, resize
// ---------------------------------------------------------------------

/// Move the given points by a matrix (move, turn or resize around a pivot).
pub fn transform_verts(mesh: &mut Mesh, verts: &BTreeSet<u32>, m: Mat4) {
    for &v in verts {
        if let Some(p) = mesh.positions.get_mut(v as usize) {
            *p = m.transform_point3(*p);
        }
    }
}

/// Average position of some points.
pub fn centre_of(mesh: &Mesh, verts: &BTreeSet<u32>) -> Vec3 {
    if verts.is_empty() {
        return Vec3::ZERO;
    }
    verts
        .iter()
        .map(|&v| mesh.positions[v as usize])
        .sum::<Vec3>()
        / verts.len() as f32
}

/// The way picked faces point, on average (or the vertex normal average).
pub fn selection_normal(mesh: &Mesh, sel: &MeshSelection) -> Vec3 {
    let n: Vec3 = if !sel.faces.is_empty() {
        sel.faces
            .iter()
            .map(|&f| mesh.face_normal(f) * mesh.face_area(f).max(1e-9))
            .sum()
    } else {
        let vn = mesh.vertex_normals();
        sel.verts.iter().map(|&v| vn[v as usize]).sum()
    };
    n.normalize_or(Vec3::Y)
}

// ---------------------------------------------------------------------
// Extrude
// ---------------------------------------------------------------------

/// Pull the picked part out to make new geometry. Faces are pulled out as
/// one piece along their average direction; edges become new faces; single
/// points become new edges. `distance` is in metres.
pub fn extrude(mesh: &mut Mesh, sel: &MeshSelection, distance: f32) -> EditResult {
    if !sel.faces.is_empty() {
        let dir = selection_normal(mesh, sel);
        let (map, _) = extrude_region_core(mesh, &sel.faces, true);
        for &nv in map.values() {
            mesh.positions[nv as usize] += dir * distance;
        }
        let top: Vec<u32> = sel.faces.iter().copied().collect();
        // The picked faces now use the new points and are the top.
        return Ok(MeshSelection::from_faces(mesh, top));
    }
    if !sel.edges.is_empty() {
        let dir = selection_normal(mesh, sel);
        let ef = mesh.edge_faces();
        let mut map: BTreeMap<u32, u32> = BTreeMap::new();
        let mut new_edges = Vec::new();
        for &e in &sel.edges {
            for v in [e.0, e.1] {
                map.entry(v).or_insert_with(|| {
                    let p = mesh.positions[v as usize] + dir * distance;
                    mesh.add_vertex(p)
                });
            }
        }
        for &e in &sel.edges {
            let (a, b) = (e.0, e.1);
            let (na, nb) = (map[&a], map[&b]);
            // Face the opposite way to the face already on this edge.
            let existing = ef
                .get(&e)
                .and_then(|fs| fs.first())
                .map(|&f| mesh.faces[f as usize].has_directed(a, b));
            let like = ef
                .get(&e)
                .and_then(|fs| fs.first())
                .map(|&f| mesh.faces[f as usize].clone());
            let verts = if existing == Some(true) {
                vec![b, a, na, nb]
            } else {
                vec![a, b, nb, na]
            };
            let face = match &like {
                Some(l) => Face::like(l, verts),
                None => Face::new(verts),
            };
            mesh.add_face(face);
            mesh.loose_edges.remove(&e);
            new_edges.push(Edge::new(na, nb));
        }
        return Ok(MeshSelection::from_edges(mesh, new_edges));
    }
    if !sel.verts.is_empty() {
        let mut new = Vec::new();
        let dir = selection_normal(mesh, sel);
        for &v in &sel.verts {
            let p = mesh.positions[v as usize] + dir * distance;
            let nv = mesh.add_vertex(p);
            mesh.loose_edges.insert(Edge::new(v, nv));
            new.push(nv);
        }
        return Ok(MeshSelection::from_verts(mesh, new));
    }
    err("Pick points, edges or faces to pull out first.")
}

/// Pull each picked face out on its own, along its own direction.
pub fn extrude_individual(mesh: &mut Mesh, faces: &BTreeSet<u32>, distance: f32) -> EditResult {
    if faces.is_empty() {
        return err("Pick faces to pull out first.");
    }
    for &f in faces {
        let n = mesh.face_normal(f);
        let one: BTreeSet<u32> = [f].into_iter().collect();
        let (map, _) = extrude_region_core(mesh, &one, true);
        for &nv in map.values() {
            mesh.positions[nv as usize] += n * distance;
        }
    }
    Ok(MeshSelection::from_faces(mesh, faces.iter().copied()))
}

/// Split the picked faces off their neighbours and join them back with a
/// band of new side faces. The picked faces keep their numbers but use new
/// points. Returns old point -> new point, and the band's side faces.
/// `cap_islands`: when the picked faces touch no other face (a lone plane),
/// keep a copy facing the other way so the result is a closed solid.
fn extrude_region_core(
    mesh: &mut Mesh,
    faces: &BTreeSet<u32>,
    cap_islands: bool,
) -> (BTreeMap<u32, u32>, Vec<u32>) {
    let ef = mesh.edge_faces();
    // Boundary edges of the picked region, in the winding of their face.
    let mut boundary: Vec<(u32, u32, u32)> = Vec::new(); // (a, b, face)
    let mut touches_other = false;
    for &f in faces {
        for (a, b) in mesh.faces[f as usize].directed_edges() {
            let users = &ef[&Edge::new(a, b)];
            let others: Vec<u32> = users.iter().copied().filter(|&x| x != f).collect();
            if others.iter().any(|x| !faces.contains(x)) {
                touches_other = true;
            }
            if others.iter().all(|x| !faces.contains(x)) {
                boundary.push((a, b, f));
            }
        }
    }
    let mut map: BTreeMap<u32, u32> = BTreeMap::new();
    for &f in faces {
        for &v in &mesh.faces[f as usize].verts {
            map.entry(v).or_insert_with(|| {
                let p = mesh.positions[v as usize];
                mesh.positions.push(p);
                (mesh.positions.len() - 1) as u32
            });
        }
    }
    let originals: Vec<Face> = faces
        .iter()
        .map(|&f| mesh.faces[f as usize].clone())
        .collect();
    for &f in faces {
        for v in &mut mesh.faces[f as usize].verts {
            *v = map[v];
        }
    }
    let mut sides = Vec::new();
    for (a, b, f) in boundary {
        let like = mesh.faces[f as usize].clone();
        let (ua, ub) = (
            like.uv_of(map[&a]).unwrap_or(Vec2::ZERO),
            like.uv_of(map[&b]).unwrap_or(Vec2::ZERO),
        );
        let mut side = Face::like(&like, vec![a, b, map[&b], map[&a]]);
        side.uvs = vec![ua, ub, ub + Vec2::new(0.0, 0.05), ua + Vec2::new(0.0, 0.05)];
        sides.push(mesh.add_face(side));
    }
    if cap_islands && !touches_other {
        for mut f in originals {
            f.flip();
            mesh.add_face(f);
        }
    }
    // Seams and hard edges follow the moved faces.
    let moved = |set: &BTreeSet<Edge>| -> Vec<Edge> {
        set.iter()
            .filter(|e| map.contains_key(&e.0) && map.contains_key(&e.1))
            .map(|e| Edge::new(map[&e.0], map[&e.1]))
            .collect()
    };
    let s = moved(&mesh.seams);
    mesh.seams.extend(s);
    let h = moved(&mesh.sharp);
    mesh.sharp.extend(h);
    // Points that were only used inside the region are now unused.
    // Keys stay the numbers from before the split (callers worked things
    // out with those); values are the new points' final numbers.
    let remap = mesh.cleanup();
    let map = map
        .into_iter()
        .filter_map(|(o, n)| Some((o, remap[n as usize]?)))
        .collect();
    (map, sides)
}

// ---------------------------------------------------------------------
// Inset
// ---------------------------------------------------------------------

/// Make a smaller copy of the picked faces inside them, with a band of
/// faces around it. `thickness` is the band's width in metres. With
/// `each_face`, every face gets its own inset; otherwise the picked faces
/// are inset as one region.
pub fn inset(
    mesh: &mut Mesh,
    faces: &BTreeSet<u32>,
    thickness: f32,
    each_face: bool,
) -> EditResult {
    if faces.is_empty() {
        return err("Pick faces to inset first.");
    }
    if each_face {
        for &f in faces {
            inset_region(mesh, &[f].into_iter().collect(), thickness);
        }
    } else {
        inset_region(mesh, faces, thickness);
    }
    Ok(MeshSelection::from_faces(mesh, faces.iter().copied()))
}

fn inset_region(mesh: &mut Mesh, faces: &BTreeSet<u32>, thickness: f32) {
    // Work out the inward offset of each boundary point before splitting.
    let ef = mesh.edge_faces();
    let mut offset: HashMap<u32, (Vec3, Vec<Vec3>)> = HashMap::new(); // v -> (sum of inward dirs, inward list)
    for &f in faces {
        let n = mesh.face_normal(f);
        for (a, b) in mesh.faces[f as usize].directed_edges() {
            let others = &ef[&Edge::new(a, b)];
            if others.iter().any(|&x| x != f && faces.contains(&x)) {
                continue; // inside the region
            }
            let dir = (mesh.positions[b as usize] - mesh.positions[a as usize]).normalize_or_zero();
            let inward = n.cross(dir).normalize_or_zero();
            for v in [a, b] {
                let e = offset.entry(v).or_insert((Vec3::ZERO, Vec::new()));
                e.0 += inward;
                e.1.push(inward);
            }
        }
    }
    let moves: HashMap<u32, Vec3> = offset
        .into_iter()
        .map(|(v, (sum, list))| {
            let d = sum.normalize_or_zero();
            // Keep the band the same width at corners (mitre).
            let cos = list
                .iter()
                .map(|i| i.dot(d))
                .fold(1.0f32, f32::min)
                .max(0.25);
            (v, d * thickness / cos)
        })
        .collect();
    let (map, _) = extrude_region_core(mesh, faces, false);
    for (old, new) in map {
        if let Some(m) = moves.get(&old) {
            mesh.positions[new as usize] += *m;
        }
    }
}

// ---------------------------------------------------------------------
// Bevel
// ---------------------------------------------------------------------

/// Round or cut off the picked edges. `width` is how far the cut reaches
/// from the edge, in metres; `segments` 1 gives a flat cut, more gives a
/// rounder edge.
pub fn bevel(mesh: &mut Mesh, edges: &BTreeSet<Edge>, width: f32, segments: u32) -> EditResult {
    let ef = mesh.edge_faces();
    let edges: BTreeSet<Edge> = edges
        .iter()
        .copied()
        .filter(|e| ef.get(e).is_some_and(|f| f.len() == 2))
        .collect();
    if edges.is_empty() {
        return err("Pick edges that sit between two faces to bevel.");
    }
    if width <= 0.0 {
        return err("Set the bevel width above 0.");
    }
    let segments = segments.clamp(1, 16);
    let bv: BTreeSet<u32> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
    let pos = mesh.positions.clone();
    let face_normals: Vec<Vec3> = (0..mesh.faces.len() as u32)
        .map(|f| mesh.face_normal(f))
        .collect();

    // New points, found by key so neighbours share them.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    enum Key {
        Slide(u32, u32),         // on edge (v, x) near v
        Corner(u32, u32),        // inside face f at corner v (both edges picked)
        Profile(Edge, u32, u32), // on the curve of edge e at end v, step i
    }
    let mut made: HashMap<Key, u32> = HashMap::new();
    let mut new_pos: Vec<Vec3> = Vec::new();
    let base = pos.len() as u32;
    let mut point = |key: Key, p: Vec3, made: &mut HashMap<Key, u32>| -> u32 {
        *made.entry(key).or_insert_with(|| {
            new_pos.push(p);
            base + new_pos.len() as u32 - 1
        })
    };
    let dir = |a: u32, b: u32| (pos[b as usize] - pos[a as usize]).normalize_or_zero();
    // How far to slide along an unpicked edge (v, x) so the cut is `width`
    // away from the picked edges at v.
    // The picked edges at each point, so `slide` doesn't look through all
    // of them for every corner.
    let mut picked_at: HashMap<u32, Vec<u32>> = HashMap::new();
    for e in &edges {
        picked_at.entry(e.0).or_default().push(e.1);
        picked_at.entry(e.1).or_default().push(e.0);
    }
    let slide = |v: u32, x: u32| -> Vec3 {
        let d = dir(v, x);
        let mut s = 1.0f32;
        for &o in picked_at.get(&v).map(Vec::as_slice).unwrap_or(&[]) {
            let sin = d.cross(dir(v, o)).length();
            if sin > 0.2 {
                s = s.min(sin);
            }
        }
        let len = pos[v as usize].distance(pos[x as usize]);
        let limit = if bv.contains(&x) {
            len * 0.49
        } else {
            len * 0.95
        };
        pos[v as usize] + d * (width / s).min(limit)
    };

    // Map every face corner to its new points.
    let mut mapped: Vec<Vec<Vec<u32>>> = Vec::with_capacity(mesh.faces.len());
    for (fi, f) in mesh.faces.iter().enumerate() {
        let n = f.len();
        let mut corners = Vec::with_capacity(n);
        for i in 0..n {
            let v = f.verts[i];
            let p = f.verts[(i + n - 1) % n];
            let x = f.verts[(i + 1) % n];
            if !bv.contains(&v) {
                corners.push(vec![v]);
                continue;
            }
            let s1 = edges.contains(&Edge::new(p, v));
            let s2 = edges.contains(&Edge::new(v, x));
            let list = match (s1, s2) {
                (true, true) => {
                    let nrm = face_normals[fi];
                    let in1 = nrm.cross(dir(p, v)).normalize_or_zero();
                    let in2 = nrm.cross(dir(v, x)).normalize_or_zero();
                    let denom = (1.0 + in1.dot(in2)).max(0.2);
                    let at = pos[v as usize] + (in1 + in2) * width / denom;
                    vec![point(Key::Corner(fi as u32, v), at, &mut made)]
                }
                (true, false) => vec![point(Key::Slide(v, x), slide(v, x), &mut made)],
                (false, true) => vec![point(Key::Slide(v, p), slide(v, p), &mut made)],
                (false, false) => vec![
                    point(Key::Slide(v, p), slide(v, p), &mut made),
                    point(Key::Slide(v, x), slide(v, x), &mut made),
                ],
            };
            corners.push(list);
        }
        mapped.push(corners);
    }

    // Each picked edge: the points on its curve at each end, from the
    // first face's side to the second's.
    let mut profile: HashMap<(Edge, u32), Vec<u32>> = HashMap::new();
    let mut strips: Vec<(Edge, u32)> = Vec::new(); // (edge, face it takes settings from)
    for &e in &edges {
        let fs = &ef[&e];
        let (f1, f2) = if mesh.faces[fs[0] as usize].has_directed(e.0, e.1) {
            (fs[0], fs[1])
        } else {
            (fs[1], fs[0])
        };
        // f1 walks a -> b, f2 walks b -> a.
        let (a, b) = if mesh.faces[f1 as usize].has_directed(e.0, e.1) {
            (e.0, e.1)
        } else {
            (e.1, e.0)
        };
        let c1a = mesh.faces[f1 as usize].corner_of(a).unwrap();
        let c1b = mesh.faces[f1 as usize].corner_of(b).unwrap();
        let c2a = mesh.faces[f2 as usize].corner_of(a).unwrap();
        let c2b = mesh.faces[f2 as usize].corner_of(b).unwrap();
        let a1 = *mapped[f1 as usize][c1a].last().unwrap();
        let b1 = mapped[f1 as usize][c1b][0];
        let a2 = mapped[f2 as usize][c2a][0];
        let b2 = *mapped[f2 as usize][c2b].last().unwrap();
        let curve = |from: u32,
                     to: u32,
                     mid: Vec3,
                     v: u32,
                     new_pos: &mut Vec<Vec3>,
                     made: &mut HashMap<Key, u32>| {
            let get = |id: u32| {
                if id < base {
                    pos[id as usize]
                } else {
                    new_pos[(id - base) as usize]
                }
            };
            let (p0, p2) = (get(from), get(to));
            let mut out = vec![from];
            for i in 1..segments {
                let t = i as f32 / segments as f32;
                let p = p0 * (1.0 - t) * (1.0 - t) + mid * 2.0 * t * (1.0 - t) + p2 * t * t;
                let key = Key::Profile(e, v, i);
                let id = *made.entry(key).or_insert_with(|| {
                    new_pos.push(p);
                    base + new_pos.len() as u32 - 1
                });
                out.push(id);
            }
            out.push(to);
            out
        };
        let pa = curve(a1, a2, pos[a as usize], a, &mut new_pos, &mut made);
        let pb = curve(b1, b2, pos[b as usize], b, &mut new_pos, &mut made);
        profile.insert((e, a), pa);
        profile.insert((e, b), pb);
        strips.push((e, f1));
        let _ = (a, b);
    }

    // Rebuild faces.
    let old_faces = std::mem::take(&mut mesh.faces);
    let mut out_faces = Vec::new();
    for (fi, f) in old_faces.iter().enumerate() {
        let mut nf = Face::like(f, Vec::new());
        for (ci, list) in mapped[fi].iter().enumerate() {
            let uv = f.uvs[ci];
            for &id in list {
                nf.verts.push(id);
                nf.uvs.push(uv);
            }
        }
        clean_face(&mut nf);
        out_faces.push(nf);
    }
    let mut new_faces = Vec::new();
    for (e, f1) in strips {
        let like = &old_faces[f1 as usize];
        let (a, b) = if like.has_directed(e.0, e.1) {
            (e.0, e.1)
        } else {
            (e.1, e.0)
        };
        let pa = &profile[&(e, a)];
        let pb = &profile[&(e, b)];
        for i in 0..segments as usize {
            let mut q = Face::like(like, vec![pb[i], pa[i], pa[i + 1], pb[i + 1]]);
            q.smooth = like.smooth || segments > 1;
            clean_face(&mut q);
            if q.len() >= 3 {
                new_faces.push(out_faces.len() as u32 + new_faces.len() as u32);
                out_faces.push(q);
            }
        }
    }
    // Caps where three or more cut lines meet at a point.
    // The faces at each point, so finding the faces around a point doesn't
    // look through every face.
    let mut faces_at: HashMap<u32, Vec<(u32, usize)>> = HashMap::new();
    for (fi, f) in old_faces.iter().enumerate() {
        for (c, &v) in f.verts.iter().enumerate() {
            // The first corner only, should a face pass a point twice.
            if bv.contains(&v) && f.corner_of(v) == Some(c) {
                faces_at.entry(v).or_default().push((fi as u32, c));
            }
        }
    }
    for &v in &bv {
        let around = faces_at.remove(&v).unwrap_or_default();
        let Some(cycle) = corner_cycle(&old_faces, around) else {
            continue;
        };
        let mut ring: Vec<u32> = Vec::new();
        for (k, &(f, c)) in cycle.iter().enumerate() {
            ring.extend(mapped[f as usize][c].iter().copied());
            // Across the edge to the next face.
            let face = &old_faces[f as usize];
            let next_v = face.verts[(c + 1) % face.len()];
            let e = Edge::new(v, next_v);
            if edges.contains(&e) {
                let prof = &profile[&(e, v)];
                let (nf, _) = cycle[(k + 1) % cycle.len()];
                // The profile runs from the face that walks a -> b.
                let inner: Vec<u32> = prof[1..prof.len() - 1].to_vec();
                if prof[0] == *mapped[f as usize][c].last().unwrap() {
                    ring.extend(inner);
                } else {
                    ring.extend(inner.into_iter().rev());
                }
                let _ = nf;
            }
        }
        let mut cap = Face::like(
            &old_faces[cycle[0].0 as usize],
            ring.into_iter().rev().collect(),
        );
        clean_face(&mut cap);
        let distinct: BTreeSet<u32> = cap.verts.iter().copied().collect();
        if distinct.len() < 3 || distinct.len() != cap.len() {
            continue;
        }
        let get = |id: u32| {
            if id < base {
                pos[id as usize]
            } else {
                new_pos[(id - base) as usize]
            }
        };
        let ring_pos: Vec<Vec3> = cap.verts.iter().map(|&i| get(i)).collect();
        let centre = ring_pos.iter().copied().sum::<Vec3>() / ring_pos.len() as f32;
        let n = polygon_normal(&ring_pos);
        let size = ring_pos
            .iter()
            .map(|p| p.distance(centre))
            .fold(0.0, f32::max)
            .max(1e-6);
        let bent = ring_pos
            .iter()
            .any(|p| (*p - centre).dot(n).abs() > 0.02 * size);
        if cap.len() < 4 || !bent {
            new_faces.push(out_faces.len() as u32);
            out_faces.push(cap);
            continue;
        }
        // A bent corner patch becomes a fan of triangles around a middle
        // point, pulled halfway towards the old corner like the profiles.
        let mid = centre + (pos[v as usize] - centre) * 0.5;
        new_pos.push(mid);
        let m = base + new_pos.len() as u32 - 1;
        for i in 0..cap.len() {
            let mut t = Face::like(&cap, vec![cap.verts[i], cap.verts[(i + 1) % cap.len()], m]);
            t.smooth = true;
            new_faces.push(out_faces.len() as u32);
            out_faces.push(t);
        }
    }
    mesh.positions.extend(new_pos);
    mesh.faces = out_faces;
    for e in &edges {
        mesh.sharp.remove(e);
        mesh.seams.remove(e);
    }
    let remap = mesh.cleanup();
    let _ = remap;
    // Faces were only added at the end and none removed in between
    // (cleanup drops faces with < 3 corners, which bevel never makes).
    let n = mesh.faces.len() as u32;
    Ok(MeshSelection::from_faces(
        mesh,
        new_faces.into_iter().filter(|&f| f < n),
    ))
}

/// The faces around a point in turning order, as (face, corner), from
/// `around`, every (face, corner) at that point. None if the point is on an
/// open edge (the faces do not go all the way round).
fn corner_cycle(faces: &[Face], around: Vec<(u32, usize)>) -> Option<Vec<(u32, usize)>> {
    if around.len() < 2 {
        return None;
    }
    let mut out = vec![around[0]];
    let mut seen: BTreeSet<u32> = [around[0].0].into_iter().collect();
    loop {
        let (f, c) = *out.last().unwrap();
        let face = &faces[f as usize];
        let next_v = face.verts[(c + 1) % face.len()];
        // The next face walks next_v -> v.
        let nxt = around.iter().find(|(g, gc)| {
            let gf = &faces[*g as usize];
            *g != f && gf.verts[(gc + gf.len() - 1) % gf.len()] == next_v
        })?;
        if nxt.0 == out[0].0 {
            break;
        }
        if !seen.insert(nxt.0) {
            return None;
        }
        out.push(*nxt);
    }
    (out.len() == around.len()).then_some(out)
}

// ---------------------------------------------------------------------
// Loop cut
// ---------------------------------------------------------------------

/// Cut a new loop of edges across the ring of four-sided faces that runs
/// through `edge`. `cuts` loops are spread evenly; with one cut, `slide`
/// (-1 to 1) moves it toward one side.
pub fn loop_cut(mesh: &mut Mesh, edge: Edge, cuts: u32, slide: f32) -> EditResult {
    let (ring, ring_faces, _closed) = edge_ring(mesh, edge);
    if ring_faces.is_empty() {
        return err("Loop cut needs four-sided faces next to the edge.");
    }
    let cuts = cuts.clamp(1, 32);
    let ts: Vec<f32> = if cuts == 1 {
        vec![(0.5 + slide.clamp(-0.95, 0.95) * 0.5).clamp(0.02, 0.98)]
    } else {
        (1..=cuts).map(|k| k as f32 / (cuts + 1) as f32).collect()
    };
    // New points along each ring edge, stored from e.start to e.end.
    let mut along: HashMap<Edge, (u32, Vec<u32>)> = HashMap::new(); // edge -> (start vertex, points)
    for re in &ring {
        let (p0, p1) = (
            mesh.positions[re.start as usize],
            mesh.positions[re.end as usize],
        );
        let pts: Vec<u32> = ts
            .iter()
            .map(|&t| mesh.add_vertex(p0.lerp(p1, t)))
            .collect();
        along.insert(re.edge(), (re.start, pts));
    }
    let points_from = |along: &HashMap<Edge, (u32, Vec<u32>)>, a: u32, b: u32| -> Vec<u32> {
        let (s, pts) = &along[&Edge::new(a, b)];
        if *s == a {
            pts.clone()
        } else {
            pts.iter().rev().copied().collect()
        }
    };
    let ring_face_set: BTreeSet<u32> = ring_faces.iter().copied().collect();
    let mut new_edges = Vec::new();
    let old_faces = std::mem::take(&mut mesh.faces);
    let mut out = Vec::with_capacity(old_faces.len() + ring_faces.len() * cuts as usize);
    for (fi, f) in old_faces.into_iter().enumerate() {
        if ring_face_set.contains(&(fi as u32)) {
            // Find the two ring edges in this quad: corners (i, i+1) and (i+2, i+3).
            let i = (0..4)
                .find(|&i| {
                    along.contains_key(&Edge::new(f.verts[i], f.verts[(i + 1) % 4]))
                        && along
                            .contains_key(&Edge::new(f.verts[(i + 2) % 4], f.verts[(i + 3) % 4]))
                })
                .unwrap();
            let (a, b, c, d) = (
                f.verts[i],
                f.verts[(i + 1) % 4],
                f.verts[(i + 2) % 4],
                f.verts[(i + 3) % 4],
            );
            let (ua, ub, uc, ud) = (
                f.uvs[i],
                f.uvs[(i + 1) % 4],
                f.uvs[(i + 2) % 4],
                f.uvs[(i + 3) % 4],
            );
            let mut left = vec![a];
            left.extend(points_from(&along, a, b));
            left.push(b);
            let mut right = vec![d];
            right.extend(points_from(&along, d, c));
            right.push(c);
            // How far along each side every point is, for the UVs.
            let t_along = |from: u32, to: u32| -> Vec<f32> {
                let (s, _) = &along[&Edge::new(from, to)];
                let mut v = vec![0.0];
                if *s == from {
                    v.extend(ts.iter().copied())
                } else {
                    v.extend(ts.iter().rev().map(|t| 1.0 - t))
                }
                v.push(1.0);
                v
            };
            let tl = t_along(a, b);
            let tr = t_along(d, c);
            for k in 0..left.len() - 1 {
                let mut q = Face::like(&f, vec![left[k], left[k + 1], right[k + 1], right[k]]);
                q.uvs = vec![
                    ua.lerp(ub, tl[k]),
                    ua.lerp(ub, tl[k + 1]),
                    ud.lerp(uc, tr[k + 1]),
                    ud.lerp(uc, tr[k]),
                ];
                out.push(q);
                if k > 0 {
                    new_edges.push(Edge::new(left[k], right[k]));
                }
            }
        } else {
            // Other faces that use a ring edge get the new points too.
            let mut nf = Face::like(&f, Vec::new());
            let n = f.len();
            for i in 0..n {
                let (a, b) = (f.verts[i], f.verts[(i + 1) % n]);
                nf.verts.push(a);
                nf.uvs.push(f.uvs[i]);
                if along.contains_key(&Edge::new(a, b)) {
                    let pts = points_from(&along, a, b);
                    let (s, _) = &along[&Edge::new(a, b)];
                    for (k, p) in pts.into_iter().enumerate() {
                        let t = if *s == a {
                            ts[k]
                        } else {
                            1.0 - ts[ts.len() - 1 - k]
                        };
                        nf.verts.push(p);
                        nf.uvs.push(f.uvs[i].lerp(f.uvs[(i + 1) % n], t));
                    }
                }
            }
            out.push(nf);
        }
    }
    mesh.faces = out;
    Ok(MeshSelection::from_edges(mesh, new_edges))
}

// ---------------------------------------------------------------------
// Knife and connect
// ---------------------------------------------------------------------

/// A point the knife passes through.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum KnifePoint {
    Vertex(u32),
    /// On an edge, `t` of the way from `edge.0` to `edge.1`.
    OnEdge {
        edge: Edge,
        t: f32,
    },
}

/// Cut faces along a path of points. Each two points in a row must be on
/// the same face. Returns the new edges.
pub fn knife(mesh: &mut Mesh, path: &[KnifePoint]) -> EditResult {
    if path.len() < 2 {
        return err("Click at least two points on edges or corners to cut.");
    }
    let mut verts = Vec::with_capacity(path.len());
    for p in path {
        verts.push(match *p {
            KnifePoint::Vertex(v) => v,
            KnifePoint::OnEdge { edge, t } => {
                let t = t.clamp(0.0, 1.0);
                if t < 1e-4 {
                    edge.0
                } else if t > 1.0 - 1e-4 {
                    edge.1
                } else {
                    split_edge(mesh, edge, t)
                }
            }
        });
    }
    let mut made = Vec::new();
    for w in verts.windows(2) {
        if w[0] == w[1] {
            continue;
        }
        if let Some(e) = split_face_between(mesh, w[0], w[1]) {
            made.push(e);
        } else if !mesh.all_edges().contains(&Edge::new(w[0], w[1])) {
            return err("Two knife points in a row must be on the same face.");
        }
    }
    Ok(MeshSelection::from_edges(mesh, made))
}

/// Join picked points that share a face with a new edge across the face
/// (Blender's "Connect vertex path", J).
pub fn connect(mesh: &mut Mesh, verts: &[u32]) -> EditResult {
    if verts.len() < 2 {
        return err("Pick two or more points on the same face to join.");
    }
    let path: Vec<KnifePoint> = verts.iter().map(|&v| KnifePoint::Vertex(v)).collect();
    knife(mesh, &path)
}

/// Put a new point on an edge (in every face that uses it). Returns it.
pub fn split_edge(mesh: &mut Mesh, e: Edge, t: f32) -> u32 {
    let p = mesh.positions[e.0 as usize].lerp(mesh.positions[e.1 as usize], t);
    let nv = mesh.add_vertex(p);
    for f in &mut mesh.faces {
        let n = f.len();
        for i in 0..n {
            let (a, b) = (f.verts[i], f.verts[(i + 1) % n]);
            if Edge::new(a, b) == e {
                let tt = if a == e.0 { t } else { 1.0 - t };
                let uv = f.uvs[i].lerp(f.uvs[(i + 1) % n], tt);
                f.verts.insert(i + 1, nv);
                f.uvs.insert(i + 1, uv);
                break;
            }
        }
    }
    if mesh.loose_edges.remove(&e) {
        mesh.loose_edges.insert(Edge::new(e.0, nv));
        mesh.loose_edges.insert(Edge::new(nv, e.1));
    }
    for set in [&mut mesh.seams, &mut mesh.sharp] {
        if set.remove(&e) {
            set.insert(Edge::new(e.0, nv));
            set.insert(Edge::new(nv, e.1));
        }
    }
    nv
}

/// Put a new point on edge (a, b), `t` of the way from `a`.
pub fn split_edge_from(mesh: &mut Mesh, a: u32, b: u32, t: f32) -> u32 {
    let e = Edge::new(a, b);
    split_edge(mesh, e, if e.0 == a { t } else { 1.0 - t })
}

/// Split the face that has both points into two faces. Returns the new edge.
fn split_face_between(mesh: &mut Mesh, a: u32, b: u32) -> Option<Edge> {
    let fi = mesh.faces.iter().position(|f| {
        let (Some(i), Some(j)) = (f.corner_of(a), f.corner_of(b)) else {
            return false;
        };
        let n = f.len();
        (i + 1) % n != j && (j + 1) % n != i
    })?;
    let f = mesh.faces[fi].clone();
    let n = f.len();
    let i = f.corner_of(a)?;
    let j = f.corner_of(b)?;
    let walk = |from: usize, to: usize| -> (Vec<u32>, Vec<Vec2>) {
        let mut vs = Vec::new();
        let mut us = Vec::new();
        let mut k = from;
        loop {
            vs.push(f.verts[k]);
            us.push(f.uvs[k]);
            if k == to {
                break;
            }
            k = (k + 1) % n;
        }
        (vs, us)
    };
    let (v1, u1) = walk(i, j);
    let (v2, u2) = walk(j, i);
    let mut f1 = Face::like(&f, v1);
    f1.uvs = u1;
    let mut f2 = Face::like(&f, v2);
    f2.uvs = u2;
    mesh.faces[fi] = f1;
    mesh.faces.push(f2);
    Some(Edge::new(a, b))
}

// ---------------------------------------------------------------------
// Merge
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum MergeAt {
    /// The middle of the picked points.
    Centre,
    /// One given place (for example the 3D cursor).
    Point(Vec3),
    /// Where the first picked point is.
    First,
    /// Where the last picked point is.
    Last,
}

/// Merge the picked points into one point.
pub fn merge(mesh: &mut Mesh, verts: &[u32], at: MergeAt) -> EditResult {
    if verts.len() < 2 {
        return err("Pick two or more points to merge.");
    }
    let set: BTreeSet<u32> = verts.iter().copied().collect();
    let target = match at {
        MergeAt::Centre => centre_of(mesh, &set),
        MergeAt::Point(p) => p,
        MergeAt::First => mesh.positions[verts[0] as usize],
        MergeAt::Last => mesh.positions[*verts.last().unwrap() as usize],
    };
    let keep = verts[0];
    mesh.positions[keep as usize] = target;
    let mut map: Vec<u32> = (0..mesh.positions.len() as u32).collect();
    for &v in verts {
        map[v as usize] = keep;
    }
    let kept = apply_vertex_merge(mesh, &map);
    let k = kept[keep as usize];
    Ok(MeshSelection::from_verts(
        mesh,
        k.into_iter().collect::<Vec<_>>(),
    ))
}

/// Merge points that are closer than `distance` (only among `verts` when
/// given). Returns how many points were removed.
pub fn merge_by_distance(mesh: &mut Mesh, verts: Option<&BTreeSet<u32>>, distance: f32) -> usize {
    let n = mesh.positions.len();
    let cand: Vec<u32> = match verts {
        Some(s) => s.iter().copied().collect(),
        None => (0..n as u32).collect(),
    };
    // Grid buckets so big meshes stay quick.
    let cell = distance.max(1e-6);
    let key = |p: Vec3| {
        (
            (p.x / cell).floor() as i64,
            (p.y / cell).floor() as i64,
            (p.z / cell).floor() as i64,
        )
    };
    let mut buckets: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let mut map: Vec<u32> = (0..n as u32).collect();
    let mut removed = 0;
    for &v in &cand {
        let p = mesh.positions[v as usize];
        let (kx, ky, kz) = key(p);
        let mut found = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = buckets.get(&(kx + dx, ky + dy, kz + dz)) {
                        for &w in list {
                            if mesh.positions[w as usize].distance(p) <= distance {
                                found = Some(w);
                                break 'search;
                            }
                        }
                    }
                }
            }
        }
        match found {
            Some(w) => {
                map[v as usize] = w;
                removed += 1;
            }
            None => buckets.entry((kx, ky, kz)).or_default().push(v),
        }
    }
    if removed > 0 {
        apply_vertex_merge(mesh, &map);
    }
    removed
}

/// Point every vertex `v` at `map[v]`, tidy faces, remove the leftovers.
/// Returns the final number of every old vertex.
pub(crate) fn apply_vertex_merge(mesh: &mut Mesh, map: &[u32]) -> Vec<Option<u32>> {
    for f in &mut mesh.faces {
        for v in &mut f.verts {
            *v = map[*v as usize];
        }
    }
    let m = |set: &BTreeSet<Edge>| -> BTreeSet<Edge> {
        set.iter()
            .map(|e| Edge::new(map[e.0 as usize], map[e.1 as usize]))
            .filter(|e| e.0 != e.1)
            .collect()
    };
    mesh.loose_edges = m(&mesh.loose_edges);
    mesh.seams = m(&mesh.seams);
    mesh.sharp = m(&mesh.sharp);
    remove_duplicate_faces(mesh);
    let remap = mesh.cleanup();
    (0..map.len()).map(|v| remap[map[v] as usize]).collect()
}

/// Remove faces that use exactly the same corners as an earlier face.
pub fn remove_duplicate_faces(mesh: &mut Mesh) {
    let mut seen = BTreeSet::new();
    mesh.faces.retain(|f| {
        let mut key = f.verts.clone();
        key.sort_unstable();
        key.dedup();
        key.len() < 3 || seen.insert(key)
    });
}

// ---------------------------------------------------------------------
// Bridge, fill
// ---------------------------------------------------------------------

/// Join two loops (or two rows) of picked edges with a band of faces. If
/// faces are picked, they are removed first and their outlines are joined,
/// which makes a tunnel or a handle.
pub fn bridge(mesh: &mut Mesh, sel: &MeshSelection) -> EditResult {
    let mut edges = sel.edges.clone();
    if !sel.faces.is_empty() {
        let ef = mesh.edge_faces();
        edges = BTreeSet::new();
        for &f in &sel.faces {
            for e in mesh.faces[f as usize].edges() {
                if ef[&e].iter().filter(|x| sel.faces.contains(x)).count() == 1 {
                    edges.insert(e);
                }
            }
        }
        mesh.remove_faces(&sel.faces);
    }
    let chains = edge_chains(&edges);
    if chains.len() != 2 {
        return err("Bridge needs exactly two separate loops or rows of edges.");
    }
    let (mut a, closed_a) = chains[0].clone();
    let (mut b, closed_b) = chains[1].clone();
    if a.len() != b.len() || closed_a != closed_b {
        return err("Both loops need the same number of points to bridge.");
    }
    let n = a.len();
    let p = |v: u32| mesh.positions[v as usize];
    // Line the two loops up: try both directions and every starting point.
    let score = |a: &[u32], b: &[u32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| p(*x).distance(p(*y)))
            .sum::<f32>()
    };
    let mut best = (f32::MAX, Vec::new());
    for rev in [false, true] {
        let mut bb = b.clone();
        if rev {
            bb.reverse();
        }
        let shifts = if closed_a { n } else { 1 };
        for s in 0..shifts {
            let mut cand = bb.clone();
            cand.rotate_left(s);
            let sc = score(&a, &cand);
            if sc < best.0 {
                best = (sc, cand);
            }
        }
    }
    b = best.1;
    // Face direction: opposite to faces already on loop a, else loop b.
    let ef = mesh.edge_faces();
    let walks_forward = |chain: &[u32]| -> Option<bool> {
        let (x, y) = (chain[0], chain[1]);
        let fs = ef.get(&Edge::new(x, y))?;
        let f = &mesh.faces[*fs.first()? as usize];
        Some(f.has_directed(x, y))
    };
    // New faces walk loop a backwards and loop b forwards, so the old faces
    // must walk a forwards and b backwards.
    let flip = match walks_forward(&a) {
        Some(fw) => !fw,
        None => walks_forward(&b).unwrap_or(false),
    };
    if flip {
        a.reverse();
        b.reverse();
    }
    let like = ef
        .get(&Edge::new(a[0], a[1]))
        .and_then(|f| f.first())
        .map(|&f| mesh.faces[f as usize].clone());
    let segs = if closed_a { n } else { n - 1 };
    let mut new_faces = Vec::new();
    for i in 0..segs {
        let j = (i + 1) % n;
        let verts = vec![a[j], a[i], b[i], b[j]];
        let f = match &like {
            Some(l) => Face::like(l, verts),
            None => Face::new(verts),
        };
        new_faces.push(mesh.add_face(f));
    }
    for i in 0..n {
        mesh.loose_edges.remove(&Edge::new(a[i], a[(i + 1) % n]));
        mesh.loose_edges.remove(&Edge::new(b[i], b[(i + 1) % n]));
    }
    let remap = mesh.cleanup();
    let verts: Vec<u32> = a
        .iter()
        .chain(&b)
        .filter_map(|&v| remap[v as usize])
        .collect();
    let _ = new_faces;
    Ok(MeshSelection::from_verts(mesh, verts))
}

/// Split a set of edges into connected chains. Each chain is its points in
/// order and whether it closes into a loop. Branching sets give one chain
/// per branch-free piece.
pub fn edge_chains(edges: &BTreeSet<Edge>) -> Vec<(Vec<u32>, bool)> {
    let mut adj: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for e in edges {
        adj.entry(e.0).or_default().push(e.1);
        adj.entry(e.1).or_default().push(e.0);
    }
    let mut used: BTreeSet<Edge> = BTreeSet::new();
    let mut out = Vec::new();
    // Open chains start at ends first, then loops.
    let mut starts: Vec<u32> = adj
        .iter()
        .filter(|(_, n)| n.len() != 2)
        .map(|(v, _)| *v)
        .collect();
    starts.extend(adj.keys().copied());
    for s in starts {
        for &first in &adj[&s] {
            if used.contains(&Edge::new(s, first)) {
                continue;
            }
            let mut chain = vec![s];
            let (mut prev, mut cur) = (s, first);
            used.insert(Edge::new(s, first));
            let mut closed = false;
            loop {
                if cur == s {
                    closed = true;
                    break;
                }
                chain.push(cur);
                let nexts: Vec<u32> = adj[&cur]
                    .iter()
                    .copied()
                    .filter(|&x| x != prev && !used.contains(&Edge::new(cur, x)))
                    .collect();
                if adj[&cur].len() != 2 || nexts.is_empty() {
                    break;
                }
                used.insert(Edge::new(cur, nexts[0]));
                prev = cur;
                cur = nexts[0];
            }
            out.push((chain, closed));
        }
    }
    out
}

/// Fill every closed hole in the mesh with one face each. Returns how
/// many holes were filled.
pub fn fill_holes(mesh: &mut Mesh) -> usize {
    let rims = edge_chains(&crate::check::open_edges(mesh));
    let mut filled = 0;
    for (chain, closed) in rims {
        if !closed || chain.len() < 3 {
            continue;
        }
        let edges = (0..chain.len()).map(|i| Edge::new(chain[i], chain[(i + 1) % chain.len()]));
        let sel = MeshSelection::from_edges(mesh, edges);
        if fill(mesh, &sel).is_ok() {
            filled += 1;
        }
    }
    filled
}

/// Fill a hole: make a face from a loop of picked edges, or from picked
/// points. Two points make an edge.
pub fn fill(mesh: &mut Mesh, sel: &MeshSelection) -> EditResult {
    let ef = mesh.edge_faces();
    if !sel.edges.is_empty() {
        let chains = edge_chains(&sel.edges);
        if chains.len() == 1 && chains[0].1 && chains[0].0.len() >= 3 {
            let mut verts = chains[0].0.clone();
            let (x, y) = (verts[0], verts[1]);
            if let Some(fs) = ef.get(&Edge::new(x, y))
                && let Some(&f) = fs.first()
                && mesh.faces[f as usize].has_directed(x, y)
            {
                verts.reverse();
            }
            let like = ef
                .get(&Edge::new(x, y))
                .and_then(|f| f.first())
                .map(|&f| mesh.faces[f as usize].clone());
            let face = match &like {
                Some(l) => Face::like(l, verts.clone()),
                None => Face::new(verts.clone()),
            };
            for i in 0..verts.len() {
                mesh.loose_edges
                    .remove(&Edge::new(verts[i], verts[(i + 1) % verts.len()]));
            }
            let f = mesh.add_face(face);
            return Ok(MeshSelection::from_faces(mesh, [f]));
        }
        if chains.len() == 1 && !chains[0].1 && sel.edges.len() >= 2 {
            // An open row: close it with one face.
            let verts = chains[0].0.clone();
            let f = mesh.add_face(Face::new(verts));
            return Ok(MeshSelection::from_faces(mesh, [f]));
        }
    }
    let verts: Vec<u32> = sel.verts.iter().copied().collect();
    match verts.len() {
        0 | 1 => err("Pick a loop of edges, or three or more points, to fill."),
        2 => {
            let e = Edge::new(verts[0], verts[1]);
            if !mesh.all_edges().contains(&e) {
                mesh.loose_edges.insert(e);
            }
            Ok(MeshSelection::from_edges(mesh, [e]))
        }
        _ => {
            // Order the points around their middle.
            let ps: Vec<Vec3> = verts.iter().map(|&v| mesh.positions[v as usize]).collect();
            let c = ps.iter().copied().sum::<Vec3>() / ps.len() as f32;
            let n = best_fit_normal(&ps, c);
            let (u, w) = crate::mesh::plane_basis(n);
            let mut order: Vec<(f32, u32)> = verts
                .iter()
                .zip(&ps)
                .map(|(&v, p)| ((p - c).dot(w).atan2((p - c).dot(u)), v))
                .collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            let f = mesh.add_face(Face::new(order.into_iter().map(|x| x.1).collect()));
            Ok(MeshSelection::from_faces(mesh, [f]))
        }
    }
}

fn best_fit_normal(ps: &[Vec3], c: Vec3) -> Vec3 {
    // Sum of cross products around the centre; good enough for a fill.
    let mut n = Vec3::ZERO;
    for i in 0..ps.len() {
        n += (ps[i] - c).cross(ps[(i + 1) % ps.len()] - c);
    }
    if n.length_squared() < 1e-12 {
        Vec3::Y
    } else {
        n.normalize()
    }
}

// ---------------------------------------------------------------------
// Subdivide
// ---------------------------------------------------------------------

/// Cut picked faces into smaller faces (quads into 4, triangles into 4,
/// bigger faces into one quad per side). With only edges picked, puts
/// `cuts` new points on each.
pub fn subdivide(mesh: &mut Mesh, sel: &MeshSelection, cuts: u32) -> EditResult {
    if sel.faces.is_empty() {
        if sel.edges.is_empty() {
            return err("Pick faces or edges to cut into smaller pieces.");
        }
        let cuts = cuts.clamp(1, 32);
        let mut new = Vec::new();
        for &e in &sel.edges {
            let mut from = e.0;
            for k in 0..cuts {
                let t = 1.0 / (cuts - k + 1) as f32;
                let nv = split_edge_from(mesh, from, e.1, t);
                new.push(nv);
                from = nv;
            }
        }
        let mut verts: BTreeSet<u32> = sel.verts.clone();
        verts.extend(new);
        return Ok(MeshSelection::from_verts(mesh, verts));
    }
    let mut mids: HashMap<Edge, u32> = HashMap::new();
    for &f in &sel.faces {
        for e in mesh.faces[f as usize].edges().collect::<Vec<_>>() {
            if let std::collections::hash_map::Entry::Vacant(slot) = mids.entry(e) {
                let p = mesh.edge_center(e);
                mesh.positions.push(p);
                slot.insert((mesh.positions.len() - 1) as u32);
            }
        }
    }
    let old = std::mem::take(&mut mesh.faces);
    let mut out = Vec::new();
    let mut picked = Vec::new();
    for (fi, f) in old.into_iter().enumerate() {
        let n = f.len();
        let mid_uv = |i: usize| (f.uvs[i] + f.uvs[(i + 1) % n]) * 0.5;
        if sel.faces.contains(&(fi as u32)) {
            let m = |i: usize| mids[&Edge::new(f.verts[i], f.verts[(i + 1) % n])];
            if n == 3 {
                let tris = [
                    (
                        vec![f.verts[0], m(0), m(2)],
                        vec![f.uvs[0], mid_uv(0), mid_uv(2)],
                    ),
                    (
                        vec![f.verts[1], m(1), m(0)],
                        vec![f.uvs[1], mid_uv(1), mid_uv(0)],
                    ),
                    (
                        vec![f.verts[2], m(2), m(1)],
                        vec![f.uvs[2], mid_uv(2), mid_uv(1)],
                    ),
                    (
                        vec![m(0), m(1), m(2)],
                        vec![mid_uv(0), mid_uv(1), mid_uv(2)],
                    ),
                ];
                for (vs, us) in tris {
                    let mut nf = Face::like(&f, vs);
                    nf.uvs = us;
                    picked.push(out.len() as u32);
                    out.push(nf);
                }
            } else {
                let c = f
                    .verts
                    .iter()
                    .map(|&v| mesh.positions[v as usize])
                    .sum::<Vec3>()
                    / n as f32;
                mesh.positions.push(c);
                let cv = (mesh.positions.len() - 1) as u32;
                let cuv = f.uvs.iter().copied().sum::<Vec2>() / n as f32;
                for i in 0..n {
                    let prev = (i + n - 1) % n;
                    let mut nf = Face::like(&f, vec![f.verts[i], m(i), cv, m(prev)]);
                    nf.uvs = vec![f.uvs[i], mid_uv(i), cuv, mid_uv(prev)];
                    picked.push(out.len() as u32);
                    out.push(nf);
                }
            }
        } else {
            let mut nf = Face::like(&f, Vec::new());
            for i in 0..n {
                nf.verts.push(f.verts[i]);
                nf.uvs.push(f.uvs[i]);
                if let Some(&mv) = mids.get(&Edge::new(f.verts[i], f.verts[(i + 1) % n])) {
                    nf.verts.push(mv);
                    nf.uvs.push(mid_uv(i));
                }
            }
            out.push(nf);
        }
    }
    mesh.faces = out;
    for (e, m) in &mids {
        for set in [&mut mesh.seams, &mut mesh.sharp] {
            if set.remove(e) {
                set.insert(Edge::new(e.0, *m));
                set.insert(Edge::new(*m, e.1));
            }
        }
    }
    Ok(MeshSelection::from_faces(mesh, picked))
}

// ---------------------------------------------------------------------
// Delete, dissolve, duplicate
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeleteWhat {
    /// Points and everything that uses them.
    Points,
    /// Edges and the faces that use them.
    Edges,
    /// Faces, and points left with nothing.
    Faces,
    /// Only the faces; their edges stay as loose edges.
    OnlyFaces,
}

pub fn delete(mesh: &mut Mesh, sel: &MeshSelection, what: DeleteWhat) -> EditResult {
    if sel.is_empty() {
        return err("Nothing is picked to delete.");
    }
    match what {
        DeleteWhat::Points => {
            let gone: BTreeSet<u32> = (0..mesh.faces.len() as u32)
                .filter(|&f| {
                    mesh.faces[f as usize]
                        .verts
                        .iter()
                        .any(|v| sel.verts.contains(v))
                })
                .collect();
            mesh.remove_faces(&gone);
            mesh.loose_edges
                .retain(|e| !sel.verts.contains(&e.0) && !sel.verts.contains(&e.1));
            let mut remap: Vec<Option<u32>> = Vec::new();
            let mut next = 0;
            let mut pos = Vec::new();
            for (i, p) in mesh.positions.iter().enumerate() {
                if sel.verts.contains(&(i as u32)) {
                    remap.push(None);
                } else {
                    remap.push(Some(next));
                    pos.push(*p);
                    next += 1;
                }
            }
            mesh.positions = pos;
            mesh.apply_vertex_remap(&remap);
        }
        DeleteWhat::Edges => {
            let gone: BTreeSet<u32> = (0..mesh.faces.len() as u32)
                .filter(|&f| {
                    mesh.faces[f as usize]
                        .edges()
                        .any(|e| sel.edges.contains(&e))
                })
                .collect();
            mesh.remove_faces(&gone);
            mesh.loose_edges.retain(|e| !sel.edges.contains(e));
            mesh.cleanup();
        }
        DeleteWhat::Faces => {
            mesh.remove_faces(&sel.faces);
            mesh.cleanup();
        }
        DeleteWhat::OnlyFaces => {
            let keep_edges: Vec<Edge> = sel
                .faces
                .iter()
                .flat_map(|&f| mesh.faces[f as usize].edges().collect::<Vec<_>>())
                .collect();
            mesh.remove_faces(&sel.faces);
            let used: BTreeSet<Edge> = mesh
                .faces
                .iter()
                .flat_map(|f| f.edges().collect::<Vec<_>>())
                .collect();
            mesh.loose_edges
                .extend(keep_edges.into_iter().filter(|e| !used.contains(e)));
            mesh.cleanup();
        }
    }
    Ok(MeshSelection::default())
}

/// Remove picked edges by joining the faces on each side into one face.
pub fn dissolve_edges(mesh: &mut Mesh, edges: &BTreeSet<Edge>) -> EditResult {
    let mut joined_any = false;
    for &e in edges {
        let ef = mesh.edge_faces();
        let Some(fs) = ef.get(&e) else { continue };
        if fs.len() != 2 || fs[0] == fs[1] {
            continue;
        }
        let (f1, f2) = if mesh.faces[fs[0] as usize].has_directed(e.0, e.1) {
            (fs[0], fs[1])
        } else {
            (fs[1], fs[0])
        };
        let (a, b) = if mesh.faces[f1 as usize].has_directed(e.0, e.1) {
            (e.0, e.1)
        } else {
            (e.1, e.0)
        };
        let g1 = mesh.faces[f1 as usize].clone();
        let g2 = mesh.faces[f2 as usize].clone();
        let r1 = rotate_to(&g1, b); // b ... a
        let r2 = rotate_to(&g2, a); // a ... b
        let mut merged = Face::like(&g1, r1.0.clone());
        merged.uvs = r1.1.clone();
        merged.verts.extend_from_slice(&r2.0[1..r2.0.len() - 1]);
        merged.uvs.extend_from_slice(&r2.1[1..r2.1.len() - 1]);
        clean_face(&mut merged);
        if merged.len() < 3 {
            continue;
        }
        mesh.faces[f1 as usize] = merged;
        mesh.remove_faces(&[f2].into_iter().collect());
        mesh.seams.remove(&e);
        mesh.sharp.remove(&e);
        joined_any = true;
    }
    if !joined_any {
        return err("Pick edges that have a face on each side to remove.");
    }
    let remap = mesh.cleanup();
    let _ = remap;
    Ok(MeshSelection::default())
}

fn rotate_to(f: &Face, v: u32) -> (Vec<u32>, Vec<Vec2>) {
    let i = f.corner_of(v).unwrap_or(0);
    let mut vs = f.verts.clone();
    let mut us = f.uvs.clone();
    vs.rotate_left(i);
    us.rotate_left(i);
    (vs, us)
}

/// Copy the picked faces (or edges, or points) in place. The copies are
/// returned as the new selection, ready to move.
pub fn duplicate(mesh: &mut Mesh, sel: &MeshSelection) -> EditResult {
    if sel.is_empty() {
        return err("Pick something to copy first.");
    }
    let part = crate::clipboard::extract(mesh, sel);
    let (v0, f0) = mesh.append(&part);
    let verts: Vec<u32> = (v0..mesh.positions.len() as u32).collect();
    if !part.faces.is_empty() {
        return Ok(MeshSelection::from_faces(mesh, f0..mesh.faces.len() as u32));
    }
    Ok(MeshSelection::from_verts(mesh, verts))
}

// ---------------------------------------------------------------------
// Normals and shading
// ---------------------------------------------------------------------

/// Turn the picked faces over.
pub fn flip_faces(mesh: &mut Mesh, faces: &BTreeSet<u32>) {
    for &f in faces {
        if let Some(face) = mesh.faces.get_mut(f as usize) {
            face.flip();
        }
    }
}

/// Make the picked faces (or all) agree with their neighbours and face
/// outwards. Returns how many faces were turned over.
pub fn recalculate_outside(mesh: &mut Mesh, faces: Option<&BTreeSet<u32>>) -> usize {
    let all: BTreeSet<u32> = match faces {
        Some(s) => s.clone(),
        None => (0..mesh.faces.len() as u32).collect(),
    };
    let ef = mesh.edge_faces();
    let mut flipped_total = 0;
    let mut visited: BTreeSet<u32> = BTreeSet::new();
    for &start in &all {
        if visited.contains(&start) {
            continue;
        }
        // Walk the connected piece, making each face agree with the one we
        // came from.
        let mut piece = vec![start];
        visited.insert(start);
        let mut i = 0;
        let mut flips = BTreeSet::new();
        while i < piece.len() {
            let f = piece[i];
            i += 1;
            let face = mesh.faces[f as usize].clone();
            for (a, b) in face.directed_edges() {
                for &g in &ef[&Edge::new(a, b)] {
                    if g == f
                        || visited.contains(&g)
                        || !all.contains(&g)
                        || ef[&Edge::new(a, b)].len() != 2
                    {
                        continue;
                    }
                    visited.insert(g);
                    if mesh.faces[g as usize].has_directed(a, b) {
                        mesh.faces[g as usize].flip();
                        flips.insert(g);
                    }
                    piece.push(g);
                }
            }
        }
        // Now the whole piece agrees; check it faces out.
        let vol = signed_volume_of(mesh, &piece);
        let outwards = if vol.abs() > 1e-9 {
            vol > 0.0
        } else {
            // Open piece: faces should point away from the piece's middle.
            let centre: Vec3 =
                piece.iter().map(|&f| mesh.face_center(f)).sum::<Vec3>() / piece.len() as f32;
            let score: f32 = piece
                .iter()
                .map(|&f| mesh.face_normal(f).dot(mesh.face_center(f) - centre))
                .sum();
            score >= 0.0
        };
        if !outwards {
            for &f in &piece {
                mesh.faces[f as usize].flip();
                if !flips.remove(&f) {
                    flips.insert(f);
                }
            }
        }
        flipped_total += flips.len();
    }
    flipped_total
}

fn signed_volume_of(mesh: &Mesh, faces: &[u32]) -> f32 {
    let mut v = 0.0;
    for &f in faces {
        let ps = mesh.face_positions(f);
        for i in 1..ps.len().saturating_sub(1) {
            v += ps[0].dot(ps[i].cross(ps[i + 1]));
        }
    }
    v / 6.0
}

/// Smooth or flat shading for the picked faces.
pub fn set_smooth(mesh: &mut Mesh, faces: &BTreeSet<u32>, smooth: bool) {
    for &f in faces {
        if let Some(face) = mesh.faces.get_mut(f as usize) {
            face.smooth = smooth;
        }
    }
}

/// Mark or clear hard edges.
pub fn set_sharp(mesh: &mut Mesh, edges: &BTreeSet<Edge>, sharp: bool) {
    for &e in edges {
        if sharp {
            mesh.sharp.insert(e);
        } else {
            mesh.sharp.remove(&e);
        }
    }
}

/// Mark or clear UV seams.
pub fn set_seam(mesh: &mut Mesh, edges: &BTreeSet<Edge>, seam: bool) {
    for &e in edges {
        if seam {
            mesh.seams.insert(e);
        } else {
            mesh.seams.remove(&e);
        }
    }
}

/// Put the picked faces on a material slot.
pub fn set_material(mesh: &mut Mesh, faces: &BTreeSet<u32>, slot: u16) {
    for &f in faces {
        if let Some(face) = mesh.faces.get_mut(f as usize) {
            face.material = slot;
        }
    }
}

/// Mark edges sharper than `angle` degrees as hard, and smooth the rest
/// ("Shade auto smooth").
pub fn auto_smooth(mesh: &mut Mesh, angle: f32) {
    let ef = mesh.edge_faces();
    mesh.sharp.clear();
    for e in mesh.all_edges() {
        if let Some(a) = mesh.edge_angle(e, &ef)
            && a > angle
        {
            mesh.sharp.insert(e);
        }
    }
    for f in &mut mesh.faces {
        f.smooth = true;
    }
}

/// Cut faces into triangles (all faces when `faces` is None). Returns the
/// new triangles.
pub fn triangulate(mesh: &mut Mesh, faces: Option<&BTreeSet<u32>>) -> EditResult {
    let mut out_faces = Vec::with_capacity(mesh.faces.len());
    let mut made = Vec::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        let picked = faces.is_none_or(|s| s.contains(&(fi as u32)));
        if !picked || f.len() <= 3 {
            out_faces.push(f.clone());
            continue;
        }
        for t in mesh.triangulate_face(fi as u32) {
            let mut tri = Face::like(f, t.iter().map(|&c| f.verts[c]).collect());
            tri.uvs = t.iter().map(|&c| f.uvs[c]).collect();
            made.push(out_faces.len() as u32);
            out_faces.push(tri);
        }
    }
    mesh.faces = out_faces;
    Ok(MeshSelection::from_faces(mesh, made))
}

/// Unit normal of the plane through some points (best effort).
pub fn points_normal(mesh: &Mesh, verts: &[u32]) -> Vec3 {
    let ps: Vec<Vec3> = verts.iter().map(|&v| mesh.positions[v as usize]).collect();
    polygon_normal(&ps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_holes_closes_a_cube_with_two_faces_gone() {
        let mut m = crate::primitives::cube(1.0);
        // Take away one face and the face opposite it (no shared corners).
        let first = m.faces.remove(0);
        let opposite = m
            .faces
            .iter()
            .position(|f| f.verts.iter().all(|v| !first.verts.contains(v)))
            .unwrap();
        m.faces.remove(opposite);
        assert_eq!(crate::check::open_edges(&m).len(), 8);
        assert_eq!(fill_holes(&mut m), 2);
        assert!(crate::check::open_edges(&m).is_empty());
        assert!(crate::check::check_mesh(&m).is_empty());
    }
    use crate::check::{check_mesh, signed_volume};
    use crate::primitives::{cube, grid};

    fn assert_clean(m: &Mesh, what: &str) {
        let r = check_mesh(m);
        assert!(
            r.is_empty(),
            "{what}: {:?}",
            r.iter().map(|f| &f.message).collect::<Vec<_>>()
        );
        assert!(signed_volume(m) > 0.0, "{what} is inside out");
    }

    #[test]
    fn extrude_top_of_cube_stays_closed() {
        let mut m = cube(1.0);
        let top = (0..6).find(|&f| m.face_normal(f).y > 0.9).unwrap();
        let sel = MeshSelection::from_faces(&m, [top]);
        let out = extrude(&mut m, &sel, 0.5).unwrap();
        assert_eq!(m.faces.len(), 10);
        assert_eq!(m.positions.len(), 12);
        assert_clean(&m, "extrude");
        let (lo, hi) = m.bounds().unwrap();
        assert!((hi.y - 1.0).abs() < 1e-5 && (lo.y + 0.5).abs() < 1e-5);
        assert_eq!(out.faces.len(), 1);
        assert!((signed_volume(&m) - 1.5).abs() < 1e-4);
    }

    #[test]
    fn extrude_lone_plane_makes_a_box() {
        let mut m = grid(1.0, 1, 1);
        let sel = MeshSelection::from_faces(&m, [0]);
        extrude(&mut m, &sel, 1.0).unwrap();
        assert_eq!(m.faces.len(), 6);
        assert_clean(&m, "plane extrude");
    }

    #[test]
    fn extrude_edge_and_point() {
        let mut m = grid(1.0, 1, 1);
        let sel = MeshSelection::from_edges(&m, [Edge::new(0, 1)]);
        extrude(&mut m, &sel, 1.0).unwrap();
        assert_eq!(m.faces.len(), 2);
        // The two faces agree on the shared edge.
        assert!(
            check_mesh(&m)
                .iter()
                .all(|f| f.kind != crate::check::FindingKind::FlippedNeighbours)
        );
        let mut m = Mesh::new();
        m.add_vertex(Vec3::ZERO);
        let sel = MeshSelection::from_verts(&m, [0]);
        extrude(&mut m, &sel, 1.0).unwrap();
        assert_eq!(m.loose_edges.len(), 1);
    }

    #[test]
    fn inset_keeps_area_and_closure() {
        let mut m = cube(2.0);
        let top = (0..6).find(|&f| m.face_normal(f).y > 0.9).unwrap();
        inset(&mut m, &[top].into_iter().collect(), 0.25, false).unwrap();
        assert_eq!(m.faces.len(), 10);
        assert_clean(&m, "inset");
        assert!(
            (m.face_area(top) - 1.5 * 1.5).abs() < 1e-4,
            "{}",
            m.face_area(top)
        );
        assert!((signed_volume(&m) - 8.0).abs() < 1e-4);
    }

    #[test]
    fn inset_region_of_two_faces() {
        let mut m = grid(2.0, 2, 1);
        inset(&mut m, &[0, 1].into_iter().collect(), 0.1, false).unwrap();
        // Two inner faces + 6 band faces.
        assert_eq!(m.faces.len(), 8);
        let total: f32 = (0..m.faces.len() as u32).map(|f| m.face_area(f)).sum();
        assert!((total - 4.0).abs() < 1e-4, "{total}");
    }

    #[test]
    fn triangulate_cube() {
        let mut m = cube(1.0);
        let out = triangulate(&mut m, None).unwrap();
        assert_eq!(m.faces.len(), 12);
        assert_eq!(out.faces.len(), 12);
        assert_clean(&m, "triangulated cube");
    }

    #[test]
    fn bevel_one_cube_edge() {
        let mut m = cube(1.0);
        let e = *m.all_edges().iter().next().unwrap();
        bevel(&mut m, &[e].into_iter().collect(), 0.1, 1).unwrap();
        assert_eq!(m.faces.len(), 7);
        assert_clean(&m, "bevel one edge");
        assert!(signed_volume(&m) < 1.0);
    }

    #[test]
    fn bevel_all_cube_edges_rounded() {
        for segs in [1, 3] {
            let mut m = cube(1.0);
            let all = m.all_edges();
            bevel(&mut m, &all, 0.1, segs).unwrap();
            assert_clean(&m, &format!("bevel all edges, {segs} segments"));
            // 6 sides + 12 edge strips * segs + 8 corner caps. A rounded
            // corner is a fan of one triangle per point around it.
            let caps = if segs == 1 { 8 } else { 8 * 3 * segs as usize };
            assert_eq!(m.faces.len(), 6 + 12 * segs as usize + caps);
            let v = signed_volume(&m);
            assert!(v < 1.0 && v > 0.9, "{v}");
        }
    }

    #[test]
    fn loop_cut_around_cube() {
        let mut m = cube(1.0);
        let e = *m.all_edges().iter().next().unwrap();
        let out = loop_cut(&mut m, e, 2, 0.0).unwrap();
        assert_eq!(m.faces.len(), 6 + 8);
        assert_eq!(out.edges.len(), 8);
        assert_clean(&m, "loop cut");
        assert!((signed_volume(&m) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn knife_across_a_face() {
        let mut m = cube(1.0);
        let f0 = m.faces[0].clone();
        let path = [
            KnifePoint::OnEdge {
                edge: Edge::new(f0.verts[0], f0.verts[1]),
                t: 0.5,
            },
            KnifePoint::OnEdge {
                edge: Edge::new(f0.verts[2], f0.verts[3]),
                t: 0.5,
            },
        ];
        let out = knife(&mut m, &path).unwrap();
        assert_eq!(m.faces.len(), 7);
        assert_eq!(out.edges.len(), 1);
        assert_clean(&m, "knife");
    }

    #[test]
    fn merge_and_merge_by_distance() {
        let mut m = cube(1.0);
        let f = m.faces[0].verts.clone();
        merge(&mut m, &f, MergeAt::Centre).unwrap();
        assert_eq!(m.positions.len(), 5);
        assert!(check_mesh(&m).is_empty());
        let mut a = cube(1.0);
        let b = cube(1.0);
        a.append(&b);
        let removed = merge_by_distance(&mut a, None, 1e-4);
        assert_eq!(removed, 8);
        assert_eq!(a.positions.len(), 8);
        assert_eq!(a.faces.len(), 6);
    }

    #[test]
    fn bridge_two_holes_makes_a_tube() {
        let mut m = cube(1.0);
        let mut other = cube(1.0);
        other.transform(Mat4::from_translation(Vec3::new(3.0, 0.0, 0.0)));
        m.append(&other);
        // Pick the facing sides: +X of the first, -X of the second.
        let a = (0..m.faces.len() as u32)
            .find(|&f| m.face_normal(f).x > 0.9 && m.face_center(f).x < 1.0)
            .unwrap();
        let b = (0..m.faces.len() as u32)
            .find(|&f| m.face_normal(f).x < -0.9 && m.face_center(f).x > 2.0)
            .unwrap();
        let sel = MeshSelection::from_faces(&m, [a, b]);
        bridge(&mut m, &sel).unwrap();
        assert_eq!(m.faces.len(), 14);
        assert_clean(&m, "bridge");
    }

    #[test]
    fn fill_a_hole() {
        let mut m = cube(1.0);
        let gone = MeshSelection::from_faces(&m, [0]);
        let hole: BTreeSet<Edge> = gone.edges.clone();
        delete(&mut m, &gone, DeleteWhat::Faces).unwrap();
        assert_eq!(m.faces.len(), 5);
        let sel = MeshSelection::from_edges(&m, hole);
        fill(&mut m, &sel).unwrap();
        assert_clean(&m, "fill");
    }

    #[test]
    fn subdivide_faces_and_edges() {
        let mut m = cube(1.0);
        let all = MeshSelection::all(&m);
        subdivide(&mut m, &all, 1).unwrap();
        assert_eq!(m.faces.len(), 24);
        assert_clean(&m, "subdivide");
        let mut m = cube(1.0);
        let one = MeshSelection::from_faces(&m, [0]);
        subdivide(&mut m, &one, 1).unwrap();
        assert_clean(&m, "subdivide one face");
        let mut m = cube(1.0);
        let e = *m.all_edges().iter().next().unwrap();
        let sel = MeshSelection::from_edges(&m, [e]);
        subdivide(&mut m, &sel, 3).unwrap();
        assert_eq!(m.positions.len(), 11);
        assert_clean(&m, "subdivide edge");
    }

    #[test]
    fn dissolve_joins_faces() {
        let mut m = grid(2.0, 2, 1);
        dissolve_edges(&mut m, &[Edge::new(1, 4)].into_iter().collect()).unwrap();
        assert_eq!(m.faces.len(), 1);
        assert_eq!(m.faces[0].len(), 6);
    }

    #[test]
    fn recalculate_fixes_flipped_faces() {
        let mut m = cube(1.0);
        m.faces[2].flip();
        m.faces[4].flip();
        let n = recalculate_outside(&mut m, None);
        assert_eq!(n, 2);
        assert_clean(&m, "recalculate");
        // Whole cube inside out.
        let mut m = cube(1.0);
        for f in &mut m.faces {
            f.flip();
        }
        recalculate_outside(&mut m, None);
        assert_clean(&m, "recalculate inside out");
    }

    #[test]
    fn duplicate_copies_faces() {
        let mut m = cube(1.0);
        let sel = MeshSelection::from_faces(&m, [0, 1]);
        let out = duplicate(&mut m, &sel).unwrap();
        assert_eq!(m.faces.len(), 8);
        assert_eq!(out.faces.len(), 2);
    }
}
