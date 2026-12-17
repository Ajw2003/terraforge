//! Picking parts of a mesh: points (vertices), edges and faces.
//!
//! Like Blender, the three lists are kept in step: selecting a face also
//! selects its edges and corners, and selecting all corners of a face
//! selects the face.

use std::collections::{BTreeSet, HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::mesh::{Edge, Mesh};

/// What clicks pick in Edit mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ElementMode {
    #[default]
    Vertex,
    Edge,
    Face,
}

impl ElementMode {
    pub fn label(self) -> &'static str {
        match self {
            ElementMode::Vertex => "Points",
            ElementMode::Edge => "Edges",
            ElementMode::Face => "Faces",
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            ElementMode::Vertex => "1",
            ElementMode::Edge => "2",
            ElementMode::Face => "3",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeshSelection {
    pub verts: BTreeSet<u32>,
    pub edges: BTreeSet<Edge>,
    pub faces: BTreeSet<u32>,
}

impl MeshSelection {
    pub fn is_empty(&self) -> bool {
        self.verts.is_empty() && self.edges.is_empty() && self.faces.is_empty()
    }

    /// Faces, plus their edges and corners.
    pub fn from_faces(mesh: &Mesh, faces: impl IntoIterator<Item = u32>) -> Self {
        let mut s = Self::default();
        for f in faces {
            let Some(face) = mesh.faces.get(f as usize) else {
                continue;
            };
            s.faces.insert(f);
            s.edges.extend(face.edges());
            s.verts.extend(face.verts.iter().copied());
        }
        s
    }

    /// Edges, plus their ends and every face whose edges are all picked.
    pub fn from_edges(mesh: &Mesh, edges: impl IntoIterator<Item = Edge>) -> Self {
        let mut s = Self::default();
        for e in edges {
            s.edges.insert(e);
            s.verts.insert(e.0);
            s.verts.insert(e.1);
        }
        for (fi, f) in mesh.faces.iter().enumerate() {
            if f.edges().all(|e| s.edges.contains(&e)) {
                s.faces.insert(fi as u32);
            }
        }
        s
    }

    /// Points, plus every edge and face whose corners are all picked.
    pub fn from_verts(mesh: &Mesh, verts: impl IntoIterator<Item = u32>) -> Self {
        let mut s = Self {
            verts: verts.into_iter().collect(),
            ..Default::default()
        };
        for e in mesh.all_edges() {
            if s.verts.contains(&e.0) && s.verts.contains(&e.1) {
                s.edges.insert(e);
            }
        }
        for (fi, f) in mesh.faces.iter().enumerate() {
            if f.verts.iter().all(|v| s.verts.contains(v)) {
                s.faces.insert(fi as u32);
            }
        }
        s
    }

    pub fn all(mesh: &Mesh) -> Self {
        Self::from_verts(mesh, 0..mesh.positions.len() as u32)
    }

    /// Rebuild from the list that matters in `mode` (used after switching
    /// mode, like Blender).
    pub fn flushed(&self, mesh: &Mesh, mode: ElementMode) -> Self {
        match mode {
            ElementMode::Vertex => Self::from_verts(mesh, self.verts.iter().copied()),
            ElementMode::Edge => Self::from_edges(mesh, self.edges.iter().copied()),
            ElementMode::Face => Self::from_faces(mesh, self.faces.iter().copied()),
        }
    }

    /// Everything that is not picked now (in the given mode).
    pub fn inverted(&self, mesh: &Mesh, mode: ElementMode) -> Self {
        match mode {
            ElementMode::Vertex => Self::from_verts(
                mesh,
                (0..mesh.positions.len() as u32).filter(|v| !self.verts.contains(v)),
            ),
            ElementMode::Edge => Self::from_edges(
                mesh,
                mesh.all_edges()
                    .into_iter()
                    .filter(|e| !self.edges.contains(e)),
            ),
            ElementMode::Face => Self::from_faces(
                mesh,
                (0..mesh.faces.len() as u32).filter(|f| !self.faces.contains(f)),
            ),
        }
    }

    /// Add or take away one element (shift-click).
    pub fn toggle(&mut self, mesh: &Mesh, mode: ElementMode, element: Element) {
        let mut next = self.clone();
        match element {
            Element::Vertex(v) => {
                if !next.verts.remove(&v) {
                    next.verts.insert(v);
                }
            }
            Element::Edge(e) => {
                if !next.edges.remove(&e) {
                    next.edges.insert(e);
                }
            }
            Element::Face(f) => {
                if !next.faces.remove(&f) {
                    next.faces.insert(f);
                }
            }
        }
        *self = next.flushed(mesh, mode);
    }

    /// Everything connected to what is picked.
    pub fn linked(&self, mesh: &Mesh, mode: ElementMode) -> Self {
        let nb = mesh.vertex_neighbours();
        let mut seen: BTreeSet<u32> = self.verts.clone();
        let mut queue: VecDeque<u32> = self.verts.iter().copied().collect();
        while let Some(v) = queue.pop_front() {
            for &n in &nb[v as usize] {
                if seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        Self::from_verts(mesh, seen).flushed(mesh, mode)
    }

    /// One ring of neighbours more.
    pub fn grown(&self, mesh: &Mesh, mode: ElementMode) -> Self {
        let vf = mesh.vertex_faces();
        let mut verts = self.verts.clone();
        for &v in &self.verts {
            for &f in &vf[v as usize] {
                verts.extend(mesh.faces[f as usize].verts.iter().copied());
            }
        }
        for e in &mesh.loose_edges {
            if self.verts.contains(&e.0) || self.verts.contains(&e.1) {
                verts.insert(e.0);
                verts.insert(e.1);
            }
        }
        let s = Self::from_verts(mesh, verts);
        if mode == ElementMode::Face {
            Self::from_faces(mesh, s.faces.iter().copied())
        } else {
            s
        }
    }

    /// One ring of the outside taken away.
    pub fn shrunk(&self, mesh: &Mesh, mode: ElementMode) -> Self {
        let vf = mesh.vertex_faces();
        let nb = mesh.vertex_neighbours();
        let keep = self.verts.iter().copied().filter(|&v| {
            nb[v as usize].iter().all(|n| self.verts.contains(n))
                && vf[v as usize].iter().all(|&f| {
                    mesh.faces[f as usize]
                        .verts
                        .iter()
                        .all(|x| self.verts.contains(x))
                })
        });
        Self::from_verts(mesh, keep.collect::<Vec<_>>()).flushed(mesh, mode)
    }

    /// Fix the numbers after an operation renumbered vertices.
    pub fn remap_vertices(&self, mesh: &Mesh, remap: &[Option<u32>]) -> Self {
        let verts = self
            .verts
            .iter()
            .filter_map(|&v| remap.get(v as usize).copied().flatten());
        Self::from_verts(mesh, verts.collect::<Vec<_>>())
    }

    /// Selected vertex numbers (including corners of selected edges/faces).
    pub fn vert_list(&self) -> Vec<u32> {
        self.verts.iter().copied().collect()
    }
}

/// One thing under the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Vertex(u32),
    Edge(Edge),
    Face(u32),
}

/// The loop of edges that runs through `start` (Alt+click in Blender).
/// It goes straight on through points that have four edges and stops at
/// other points or at an open edge.
pub fn edge_loop(mesh: &Mesh, start: Edge) -> Vec<Edge> {
    let ef = mesh.edge_faces();
    let nb = mesh.vertex_neighbours();
    let mut out = vec![start];
    let mut seen: BTreeSet<Edge> = [start].into_iter().collect();
    // An edge on the rim of a hole picks the whole rim, as in Blender.
    let on_rim = |e: Edge| ef.get(&e).is_some_and(|f| f.len() == 1);
    let rim = on_rim(start);
    let rim_next = |prev: u32, cur: u32| {
        let next: Vec<u32> = nb[cur as usize]
            .iter()
            .copied()
            .filter(|&n| n != prev && on_rim(Edge::new(cur, n)))
            .collect();
        (next.len() == 1).then(|| next[0])
    };
    // Walk from each end.
    for (from, at) in [(start.0, start.1), (start.1, start.0)] {
        let (mut prev, mut cur) = (from, at);
        while let Some(next) = if rim {
            rim_next(prev, cur)
        } else {
            loop_next(mesh, &ef, &nb, prev, cur)
        } {
            let e = Edge::new(cur, next);
            if !seen.insert(e) {
                break;
            }
            out.push(e);
            prev = cur;
            cur = next;
        }
    }
    out
}

fn loop_next(
    mesh: &Mesh,
    ef: &HashMap<Edge, Vec<u32>>,
    nb: &[BTreeSet<u32>],
    prev: u32,
    cur: u32,
) -> Option<u32> {
    let around = &nb[cur as usize];
    if around.len() != 4 {
        return None;
    }
    let faces = ef.get(&Edge::new(prev, cur))?;
    if faces.len() != 2 {
        return None;
    }
    // Edges at `cur` that share a face with the incoming edge are the side
    // edges; the one left over goes straight on.
    let mut side = BTreeSet::new();
    for &f in faces {
        for e in mesh.faces[f as usize].edges() {
            if e.has(cur) && e != Edge::new(prev, cur) {
                side.insert(e.other(cur));
            }
        }
    }
    let rest: Vec<u32> = around
        .iter()
        .copied()
        .filter(|&n| n != prev && !side.contains(&n))
        .collect();
    (rest.len() == 1).then(|| rest[0])
}

/// One step of an edge ring: an edge plus the direction (start, end) that
/// lines up with the edges before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingEdge {
    pub start: u32,
    pub end: u32,
}

impl RingEdge {
    pub fn edge(self) -> Edge {
        Edge::new(self.start, self.end)
    }
}

/// The ring of edges across four-sided faces that starts at `start`
/// (Ctrl+Alt+click in Blender; the edges a loop cut splits). Returns the
/// edges in order, each pointing the same way, the four-sided faces between
/// them, and whether the ring closes on itself.
pub fn edge_ring(mesh: &Mesh, start: Edge) -> (Vec<RingEdge>, Vec<u32>, bool) {
    let ef = mesh.edge_faces();
    let first = RingEdge {
        start: start.0,
        end: start.1,
    };
    // Walk forward through one face, then backward through the other.
    let fs = ef.get(&start).cloned().unwrap_or_default();
    let mut forward: Vec<(RingEdge, u32)> = Vec::new();
    let mut closed = false;
    if let Some(&f0) = fs.first() {
        let mut cur = first;
        let mut face = f0;
        let mut seen_faces = BTreeSet::new();
        loop {
            if !seen_faces.insert(face) {
                break;
            }
            let Some(next) = across_quad(mesh, face, cur) else {
                break;
            };
            forward.push((next, face));
            if next.edge() == start {
                closed = true;
                break;
            }
            let nf: Vec<u32> = ef
                .get(&next.edge())
                .map(|v| v.iter().copied().filter(|&x| x != face).collect())
                .unwrap_or_default();
            if nf.len() != 1 {
                break;
            }
            cur = next;
            face = nf[0];
        }
    }
    let mut backward: Vec<(RingEdge, u32)> = Vec::new();
    if !closed && let Some(&f1) = fs.get(1) {
        let mut cur = first;
        let mut face = f1;
        let used: BTreeSet<u32> = forward.iter().map(|x| x.1).collect();
        let mut seen_faces = BTreeSet::new();
        loop {
            if used.contains(&face) || !seen_faces.insert(face) {
                break;
            }
            let Some(next) = across_quad(mesh, face, cur) else {
                break;
            };
            backward.push((next, face));
            let nf: Vec<u32> = ef
                .get(&next.edge())
                .map(|v| v.iter().copied().filter(|&x| x != face).collect())
                .unwrap_or_default();
            if nf.len() != 1 {
                break;
            }
            cur = next;
            face = nf[0];
        }
    }
    let mut edges = Vec::new();
    let mut faces = Vec::new();
    for (e, f) in backward.iter().rev() {
        edges.push(*e);
        faces.push(*f);
    }
    edges.push(first);
    for (e, f) in &forward {
        faces.push(*f);
        if !(closed && e.edge() == start) {
            edges.push(*e);
        }
    }
    (edges, faces, closed)
}

/// In a four-sided face that has edge `e`, the opposite edge, pointing the
/// same way as `e`.
fn across_quad(mesh: &Mesh, face: u32, e: RingEdge) -> Option<RingEdge> {
    let f = &mesh.faces[face as usize];
    if f.len() != 4 {
        return None;
    }
    let i = f.corner_of(e.start)?;
    let j = f.corner_of(e.end)?;
    // Corners: s at i, e at j, adjacent. The opposite corners: the one next
    // to s (not e) lines up with s.
    let s_side = if (i + 1) % 4 == j {
        (i + 3) % 4
    } else {
        (i + 1) % 4
    };
    let e_side = if (j + 1) % 4 == i {
        (j + 3) % 4
    } else {
        (j + 1) % 4
    };
    Some(RingEdge {
        start: f.verts[s_side],
        end: f.verts[e_side],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives;

    #[test]
    fn face_selection_flushes_to_edges_and_points() {
        let m = primitives::cube(1.0);
        let s = MeshSelection::from_faces(&m, [0]);
        assert_eq!(s.verts.len(), 4);
        assert_eq!(s.edges.len(), 4);
        let v = MeshSelection::from_verts(&m, s.verts.clone());
        assert_eq!(v.faces.len(), 1);
    }

    #[test]
    fn ring_around_a_cylinder_closes() {
        let m = primitives::cone(1.0, 1.0, 1.0, 8);
        // A vertical side edge: bottom[0] is vertex 0, top[0] is vertex 8.
        let (edges, faces, closed) = edge_ring(&m, Edge::new(0, 8));
        assert!(closed);
        assert_eq!(edges.len(), 8);
        assert_eq!(faces.len(), 8);
        // All point from bottom to top.
        for e in edges {
            assert!(m.positions[e.start as usize].y < m.positions[e.end as usize].y);
        }
    }

    #[test]
    fn loop_on_a_grid_runs_edge_to_edge() {
        let m = primitives::grid(4.0, 4, 4);
        // Edge between vertex 6 and 7 is in row 1, inside the grid.
        let l = edge_loop(&m, Edge::new(6, 7));
        assert_eq!(l.len(), 4);
    }

    #[test]
    fn loop_on_a_rim_edge_picks_the_whole_rim() {
        let m = primitives::grid(4.0, 4, 4);
        // Vertices 0 and 1 sit on the outer edge of the 5 by 5 grid.
        let l = edge_loop(&m, Edge::new(0, 1));
        assert_eq!(l.len(), 16);
    }
}
