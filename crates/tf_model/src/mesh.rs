//! The editable polygon mesh.
//!
//! A mesh is a list of points (vertices) and a list of faces. Each face is a
//! loop of vertex numbers, counter-clockwise when you look at its front
//! side, with one UV point per corner. Faces can have any number of sides
//! (3, 4 or more); they are cut into triangles only when the model is drawn
//! or exported.

use std::collections::{BTreeSet, HashMap};

use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// An edge between two vertices, stored with the smaller number first so
/// that (a, b) and (b, a) are the same edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Edge(pub u32, pub u32);

impl Edge {
    pub fn new(a: u32, b: u32) -> Self {
        if a <= b { Edge(a, b) } else { Edge(b, a) }
    }

    pub fn has(self, v: u32) -> bool {
        self.0 == v || self.1 == v
    }

    /// The vertex at the other end from `v`.
    pub fn other(self, v: u32) -> u32 {
        if self.0 == v { self.1 } else { self.0 }
    }
}

/// One face: a loop of vertices with a UV point for each corner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Face {
    pub verts: Vec<u32>,
    /// One UV point per corner, same order as `verts`.
    pub uvs: Vec<Vec2>,
    /// Index into `Mesh::materials`.
    pub material: u16,
    /// Smooth shading (normals blended with neighbours) or flat.
    pub smooth: bool,
}

impl Face {
    pub fn new(verts: Vec<u32>) -> Self {
        let n = verts.len();
        Self {
            verts,
            uvs: vec![Vec2::ZERO; n],
            material: 0,
            smooth: false,
        }
    }

    /// Same settings (material, shading) as `like`, new corners.
    pub fn like(like: &Face, verts: Vec<u32>) -> Self {
        let n = verts.len();
        Self {
            verts,
            uvs: vec![Vec2::ZERO; n],
            material: like.material,
            smooth: like.smooth,
        }
    }

    pub fn len(&self) -> usize {
        self.verts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.verts.is_empty()
    }

    /// Directed edges in winding order: (v0, v1), (v1, v2) ... (vn, v0).
    pub fn directed_edges(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let n = self.verts.len();
        (0..n).map(move |i| (self.verts[i], self.verts[(i + 1) % n]))
    }

    pub fn edges(&self) -> impl Iterator<Item = Edge> + '_ {
        self.directed_edges().map(|(a, b)| Edge::new(a, b))
    }

    /// Corner index of vertex `v` in this face.
    pub fn corner_of(&self, v: u32) -> Option<usize> {
        self.verts.iter().position(|&x| x == v)
    }

    /// True if the face walks from `a` straight to `b`.
    pub fn has_directed(&self, a: u32, b: u32) -> bool {
        self.directed_edges().any(|e| e == (a, b))
    }

    /// Turn the face over (its front becomes its back).
    pub fn flip(&mut self) {
        self.verts.reverse();
        self.uvs.reverse();
    }

    /// The UV at vertex `v`, if the face uses it.
    pub fn uv_of(&self, v: u32) -> Option<Vec2> {
        self.corner_of(v).map(|c| self.uvs[c])
    }
}

/// A material slot. The material node editor fills in `node_material`; until
/// then the slot is drawn and exported with `color`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialSlot {
    pub name: String,
    /// Linear RGBA.
    pub color: [f32; 4],
    /// Name or id of a node material made in the material editor, if any.
    pub node_material: Option<String>,
}

impl Default for MaterialSlot {
    fn default() -> Self {
        Self {
            name: "Material".into(),
            color: [0.8, 0.8, 0.8, 1.0],
            node_material: None,
        }
    }
}

/// A polygon mesh.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub faces: Vec<Face>,
    /// Edges that belong to no face (made by extruding a single vertex).
    pub loose_edges: BTreeSet<Edge>,
    /// Edges where the UV map may be cut open.
    pub seams: BTreeSet<Edge>,
    /// Edges that stay hard even on smooth faces.
    pub sharp: BTreeSet<Edge>,
    pub materials: Vec<MaterialSlot>,
}

impl Mesh {
    pub fn new() -> Self {
        Self {
            materials: vec![MaterialSlot::default()],
            ..Default::default()
        }
    }

    pub fn add_vertex(&mut self, p: Vec3) -> u32 {
        self.positions.push(p);
        (self.positions.len() - 1) as u32
    }

    pub fn add_face(&mut self, face: Face) -> u32 {
        self.faces.push(face);
        (self.faces.len() - 1) as u32
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Number of triangles once every face is cut into triangles.
    pub fn triangle_count(&self) -> usize {
        self.faces.iter().map(|f| f.len().saturating_sub(2)).sum()
    }

    /// Every edge (face edges and loose edges).
    pub fn all_edges(&self) -> BTreeSet<Edge> {
        let mut out: BTreeSet<Edge> = self
            .faces
            .iter()
            .flat_map(|f| f.edges().collect::<Vec<_>>())
            .collect();
        out.extend(self.loose_edges.iter().copied());
        out
    }

    /// For each edge, the faces that use it.
    pub fn edge_faces(&self) -> HashMap<Edge, Vec<u32>> {
        let mut map: HashMap<Edge, Vec<u32>> = HashMap::new();
        for (fi, f) in self.faces.iter().enumerate() {
            for e in f.edges() {
                let list = map.entry(e).or_default();
                if !list.contains(&(fi as u32)) {
                    list.push(fi as u32);
                }
            }
        }
        map
    }

    /// For each vertex, the faces that use it.
    pub fn vertex_faces(&self) -> Vec<Vec<u32>> {
        let mut out = vec![Vec::new(); self.positions.len()];
        for (fi, f) in self.faces.iter().enumerate() {
            for &v in &f.verts {
                if let Some(list) = out.get_mut(v as usize)
                    && !list.contains(&(fi as u32))
                {
                    list.push(fi as u32);
                }
            }
        }
        out
    }

    /// For each vertex, its neighbours along edges.
    pub fn vertex_neighbours(&self) -> Vec<BTreeSet<u32>> {
        let mut out = vec![BTreeSet::new(); self.positions.len()];
        for e in self.all_edges() {
            out[e.0 as usize].insert(e.1);
            out[e.1 as usize].insert(e.0);
        }
        out
    }

    pub fn face_positions(&self, f: u32) -> Vec<Vec3> {
        self.faces[f as usize]
            .verts
            .iter()
            .map(|&v| self.positions[v as usize])
            .collect()
    }

    /// Unit normal of a face (Newell's method, so it works for any polygon).
    pub fn face_normal(&self, f: u32) -> Vec3 {
        polygon_normal(&self.face_positions(f))
    }

    pub fn face_center(&self, f: u32) -> Vec3 {
        let ps = self.face_positions(f);
        ps.iter().copied().sum::<Vec3>() / ps.len().max(1) as f32
    }

    pub fn face_area(&self, f: u32) -> f32 {
        polygon_area_vector(&self.face_positions(f)).length() * 0.5
    }

    pub fn edge_length(&self, e: Edge) -> f32 {
        self.positions[e.0 as usize].distance(self.positions[e.1 as usize])
    }

    pub fn edge_center(&self, e: Edge) -> Vec3 {
        (self.positions[e.0 as usize] + self.positions[e.1 as usize]) * 0.5
    }

    /// Area-weighted vertex normals (zero for loose vertices).
    pub fn vertex_normals(&self) -> Vec<Vec3> {
        let mut out = vec![Vec3::ZERO; self.positions.len()];
        for f in &self.faces {
            let ps: Vec<Vec3> = f
                .verts
                .iter()
                .map(|&v| self.positions[v as usize])
                .collect();
            let n = polygon_area_vector(&ps);
            for &v in &f.verts {
                out[v as usize] += n;
            }
        }
        out.iter().map(|n| n.normalize_or_zero()).collect()
    }

    /// Angle in degrees between the two faces of an edge (0 = flat).
    /// None if the edge does not have exactly two faces.
    pub fn edge_angle(&self, e: Edge, edge_faces: &HashMap<Edge, Vec<u32>>) -> Option<f32> {
        let fs = edge_faces.get(&e)?;
        if fs.len() != 2 {
            return None;
        }
        let a = self.face_normal(fs[0]);
        let b = self.face_normal(fs[1]);
        Some(a.dot(b).clamp(-1.0, 1.0).acos().to_degrees())
    }

    /// Smallest box around all vertices.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut it = self.positions.iter();
        let first = *it.next()?;
        Some(it.fold((first, first), |(lo, hi), &p| (lo.min(p), hi.max(p))))
    }

    /// Move every vertex by a matrix. Mirroring matrices turn faces over so
    /// they still face outwards.
    pub fn transform(&mut self, m: Mat4) {
        for p in &mut self.positions {
            *p = m.transform_point3(*p);
        }
        if m.determinant() < 0.0 {
            for f in &mut self.faces {
                f.flip();
            }
        }
    }

    /// Add all of `other` to this mesh. Material slots are matched by name
    /// (new names are added). Returns the number the first new vertex got
    /// and the number the first new face got.
    pub fn append(&mut self, other: &Mesh) -> (u32, u32) {
        let v0 = self.positions.len() as u32;
        let f0 = self.faces.len() as u32;
        let mat_map: Vec<u16> = other
            .materials
            .iter()
            .map(
                |m| match self.materials.iter().position(|s| s.name == m.name) {
                    Some(i) => i as u16,
                    None => {
                        self.materials.push(m.clone());
                        (self.materials.len() - 1) as u16
                    }
                },
            )
            .collect();
        self.positions.extend_from_slice(&other.positions);
        for f in &other.faces {
            let mut nf = f.clone();
            for v in &mut nf.verts {
                *v += v0;
            }
            nf.material = mat_map.get(f.material as usize).copied().unwrap_or(0);
            self.faces.push(nf);
        }
        let shift = |e: &Edge| Edge(e.0 + v0, e.1 + v0);
        self.loose_edges.extend(other.loose_edges.iter().map(shift));
        self.seams.extend(other.seams.iter().map(shift));
        self.sharp.extend(other.sharp.iter().map(shift));
        if self.materials.is_empty() {
            self.materials.push(MaterialSlot::default());
        }
        (v0, f0)
    }

    /// Remove repeated corners inside faces, drop faces with fewer than three
    /// corners, drop loose edges that faces now use, and remove vertices
    /// nothing uses. Returns the new number of every old vertex (None if it
    /// was removed).
    pub fn cleanup(&mut self) -> Vec<Option<u32>> {
        for f in &mut self.faces {
            clean_face(f);
        }
        self.faces.retain(|f| f.len() >= 3);
        let face_edges: BTreeSet<Edge> = self
            .faces
            .iter()
            .flat_map(|f| f.edges().collect::<Vec<_>>())
            .collect();
        self.loose_edges
            .retain(|e| e.0 != e.1 && !face_edges.contains(e));
        self.remove_unused_vertices()
    }

    /// Remove vertices that no face or loose edge uses.
    pub fn remove_unused_vertices(&mut self) -> Vec<Option<u32>> {
        let mut used = vec![false; self.positions.len()];
        for f in &self.faces {
            for &v in &f.verts {
                used[v as usize] = true;
            }
        }
        for e in &self.loose_edges {
            used[e.0 as usize] = true;
            used[e.1 as usize] = true;
        }
        let mut remap = vec![None; self.positions.len()];
        let mut next = 0u32;
        let mut new_pos = Vec::with_capacity(self.positions.len());
        for (i, &u) in used.iter().enumerate() {
            if u {
                remap[i] = Some(next);
                new_pos.push(self.positions[i]);
                next += 1;
            }
        }
        self.positions = new_pos;
        self.apply_vertex_remap(&remap);
        remap
    }

    /// Renumber vertices in faces and edge sets. Edges with a removed end
    /// are dropped.
    pub fn apply_vertex_remap(&mut self, remap: &[Option<u32>]) {
        for f in &mut self.faces {
            for v in &mut f.verts {
                *v = remap[*v as usize].expect("face uses a removed vertex");
            }
        }
        let map_set = |set: &BTreeSet<Edge>| -> BTreeSet<Edge> {
            set.iter()
                .filter_map(|e| {
                    Some(Edge::new(
                        remap.get(e.0 as usize).copied()??,
                        remap.get(e.1 as usize).copied()??,
                    ))
                })
                .filter(|e| e.0 != e.1)
                .collect()
        };
        self.loose_edges = map_set(&self.loose_edges);
        self.seams = map_set(&self.seams);
        self.sharp = map_set(&self.sharp);
    }

    /// Remove faces by number (keeps vertices; call `cleanup` after).
    pub fn remove_faces(&mut self, faces: &BTreeSet<u32>) {
        let mut i = 0u32;
        self.faces.retain(|_| {
            let keep = !faces.contains(&i);
            i += 1;
            keep
        });
    }

    /// Cut a face into triangles. Returns corner indices (into the face's
    /// `verts`), in the face's winding. Works for concave faces too.
    pub fn triangulate_face(&self, f: u32) -> Vec<[usize; 3]> {
        triangulate_polygon(&self.face_positions(f))
    }

    /// Make sure there is at least one material slot and every face points
    /// at a slot that exists.
    pub fn fix_material_slots(&mut self) {
        if self.materials.is_empty() {
            self.materials.push(MaterialSlot::default());
        }
        let n = self.materials.len() as u16;
        for f in &mut self.faces {
            if f.material >= n {
                f.material = 0;
            }
        }
    }
}

/// Remove repeated corners next to each other (and at the wrap-around).
pub fn clean_face(f: &mut Face) {
    let mut verts = Vec::with_capacity(f.verts.len());
    let mut uvs = Vec::with_capacity(f.uvs.len());
    for i in 0..f.verts.len() {
        if verts.last() != Some(&f.verts[i]) {
            verts.push(f.verts[i]);
            uvs.push(f.uvs.get(i).copied().unwrap_or(Vec2::ZERO));
        }
    }
    while verts.len() > 1 && verts.first() == verts.last() {
        verts.pop();
        uvs.pop();
    }
    // Spikes: a, b, a -> a.
    let mut changed = true;
    while changed && verts.len() >= 3 {
        changed = false;
        let n = verts.len();
        for i in 0..n {
            if verts[i] == verts[(i + 2) % n] {
                let drop = [(i + 1) % n, (i + 2) % n];
                let mut k = 0;
                verts.retain(|_| {
                    let keep = !drop.contains(&k);
                    k += 1;
                    keep
                });
                let mut k = 0;
                uvs.retain(|_| {
                    let keep = !drop.contains(&k);
                    k += 1;
                    keep
                });
                changed = true;
                break;
            }
        }
    }
    f.verts = verts;
    f.uvs = uvs;
}

/// Twice the area, as a vector along the normal (Newell's method).
pub fn polygon_area_vector(ps: &[Vec3]) -> Vec3 {
    let n = ps.len();
    let mut out = Vec3::ZERO;
    for i in 0..n {
        out += ps[i].cross(ps[(i + 1) % n]);
    }
    out
}

pub fn polygon_normal(ps: &[Vec3]) -> Vec3 {
    polygon_area_vector(ps).normalize_or_zero()
}

/// Two directions that, with `n`, make a right-handed frame.
pub fn plane_basis(n: Vec3) -> (Vec3, Vec3) {
    let n = if n.length_squared() < 1e-12 {
        Vec3::Y
    } else {
        n.normalize()
    };
    let helper = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = helper.cross(n).normalize();
    let v = n.cross(u);
    (u, v)
}

/// Ear clipping in the polygon's own plane. Returns corner index triples in
/// the polygon's winding.
pub fn triangulate_polygon(ps: &[Vec3]) -> Vec<[usize; 3]> {
    let n = ps.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[0, 1, 2]];
    }
    let normal = polygon_normal(ps);
    let (u, v) = plane_basis(normal);
    let pts: Vec<Vec2> = ps.iter().map(|p| Vec2::new(p.dot(u), p.dot(v))).collect();
    // `plane_basis` gives u x v = n, so a counter-clockwise polygon about n
    // is counter-clockwise in (u, v) too.
    let cross = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n - 2);
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross(a, b, c) <= 1e-12 {
                continue; // reflex or flat corner
            }
            let inside = idx.iter().any(|&j| {
                if j == ia || j == ib || j == ic {
                    return false;
                }
                let p = pts[j];
                cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
            });
            if inside {
                continue;
            }
            tris.push([ia, ib, ic]);
            idx.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            // Odd shape (self-crossing or all in a line): fan the rest.
            for i in 1..idx.len() - 1 {
                tris.push([idx[0], idx[i], idx[i + 1]]);
            }
            return tris;
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concave_polygon_triangulates_inside() {
        // An L shape.
        let ps = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 1.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(1.0, 2.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
        ];
        let tris = triangulate_polygon(&ps);
        assert_eq!(tris.len(), 4);
        let area: f32 = tris
            .iter()
            .map(|t| (ps[t[1]] - ps[t[0]]).cross(ps[t[2]] - ps[t[0]]).z * 0.5)
            .sum();
        assert!((area - 3.0).abs() < 1e-5, "area {area}");
        for t in &tris {
            assert!((ps[t[1]] - ps[t[0]]).cross(ps[t[2]] - ps[t[0]]).z > 0.0);
        }
    }

    #[test]
    fn clean_face_drops_repeats_and_spikes() {
        let mut f = Face::new(vec![0, 1, 1, 2, 3, 2, 0]);
        clean_face(&mut f);
        assert_eq!(f.verts, vec![0, 1, 2]);
    }
}
