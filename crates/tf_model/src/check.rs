//! Checks for problems that show up later in a game engine: holes, faces
//! pointing the wrong way, faces with no area, stray points.
//!
//! Each finding says in plain words what is wrong and lists the parts, so
//! the editor can pick them for the user to look at or fix.

use std::collections::{BTreeSet, HashMap};

use glam::Vec3;

use crate::mesh::{Edge, Mesh};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FindingKind {
    /// Edges used by three or more faces.
    TooManyFacesOnEdge,
    /// Two neighbouring faces wind opposite ways (one of them is turned over).
    FlippedNeighbours,
    /// A closed piece whose faces all point inwards.
    InsideOut,
    /// Faces with (almost) no area.
    ZeroArea,
    /// Points that no face or edge uses.
    LoosePoints,
    /// Points sitting on top of each other.
    DoublePoints,
    /// Faces with four or more corners that are not flat.
    NotFlat,
}

impl FindingKind {
    /// What the editor's "Fix" button would do, if there is one.
    pub fn fix_label(self) -> Option<&'static str> {
        match self {
            FindingKind::FlippedNeighbours | FindingKind::InsideOut => {
                Some("Turn faces to point outside")
            }
            FindingKind::DoublePoints => Some("Merge points that touch"),
            FindingKind::LoosePoints => Some("Delete loose points"),
            FindingKind::ZeroArea => Some("Merge points that touch"),
            FindingKind::NotFlat => Some("Cut into triangles"),
            FindingKind::TooManyFacesOnEdge => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub kind: FindingKind,
    /// One plain sentence.
    pub message: String,
    pub verts: BTreeSet<u32>,
    pub edges: BTreeSet<Edge>,
    pub faces: BTreeSet<u32>,
}

/// Facts about the mesh that are not problems (shown under the findings).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshStats {
    pub points: usize,
    pub faces: usize,
    pub triangles: usize,
    /// Edges with only one face: the mesh has an opening there. Fine for
    /// flat things like leaves, a problem for things meant to be solid.
    pub open_edges: usize,
    pub materials: usize,
}

pub fn stats(mesh: &Mesh) -> MeshStats {
    let ef = mesh.edge_faces();
    MeshStats {
        points: mesh.positions.len(),
        faces: mesh.faces.len(),
        triangles: mesh.triangle_count(),
        open_edges: ef.values().filter(|f| f.len() == 1).count(),
        materials: mesh.materials.len(),
    }
}

/// Edges with only one face (the outline of any openings).
pub fn open_edges(mesh: &Mesh) -> BTreeSet<Edge> {
    mesh.edge_faces()
        .into_iter()
        .filter(|(_, f)| f.len() == 1)
        .map(|(e, _)| e)
        .collect()
}

/// Faces turned the other way round to most of their piece. Neighbours
/// across a shared edge agree when they run along it in opposite
/// directions; each piece is split into two groups by that rule and the
/// smaller group is returned.
fn minority_faces(mesh: &Mesh, ef: &HashMap<Edge, Vec<u32>>) -> BTreeSet<u32> {
    let n = mesh.faces.len();
    let mut side: Vec<Option<bool>> = vec![None; n];
    let mut out = BTreeSet::new();
    for seed in 0..n {
        if side[seed].is_some() {
            continue;
        }
        side[seed] = Some(false);
        let mut piece = vec![seed];
        let mut stack = vec![seed];
        while let Some(f) = stack.pop() {
            let flipped = side[f].unwrap_or(false);
            for (a, b) in mesh.faces[f].directed_edges() {
                let Some(fs) = ef.get(&Edge::new(a, b)) else {
                    continue;
                };
                if fs.len() != 2 {
                    continue;
                }
                for &g in fs {
                    let g = g as usize;
                    if g == f || side[g].is_some() {
                        continue;
                    }
                    let same_way = mesh.faces[g].has_directed(a, b);
                    side[g] = Some(flipped ^ same_way);
                    piece.push(g);
                    stack.push(g);
                }
            }
        }
        let odd: Vec<usize> = piece
            .iter()
            .copied()
            .filter(|&f| side[f] == Some(true))
            .collect();
        let pick_odd = odd.len() * 2 <= piece.len();
        out.extend(
            piece
                .into_iter()
                .filter(|&f| (side[f] == Some(true)) == pick_odd)
                .map(|f| f as u32),
        );
    }
    out
}

/// Every problem found. Empty means the mesh is clean.
pub fn check_mesh(mesh: &Mesh) -> Vec<Finding> {
    let mut out = Vec::new();
    let ef = mesh.edge_faces();

    let crowded: BTreeSet<Edge> = ef
        .iter()
        .filter(|(_, f)| f.len() > 2)
        .map(|(e, _)| *e)
        .collect();
    if !crowded.is_empty() {
        out.push(Finding {
            kind: FindingKind::TooManyFacesOnEdge,
            message: format!(
                "{} edges are shared by three or more faces. Game engines may shade these badly; usually a face is doubled up or two parts were joined wrong.",
                crowded.len()
            ),
            verts: BTreeSet::new(),
            faces: crowded.iter().flat_map(|e| ef[e].clone()).collect(),
            edges: crowded,
        });
    }

    // Directed edge used twice the same way = neighbours disagree.
    let mut directed: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for (fi, f) in mesh.faces.iter().enumerate() {
        for d in f.directed_edges() {
            directed.entry(d).or_default().push(fi as u32);
        }
    }
    let mut bad_edges = BTreeSet::new();
    for ((a, b), fs) in &directed {
        if fs.len() >= 2 && ef[&Edge::new(*a, *b)].len() == 2 {
            bad_edges.insert(Edge::new(*a, *b));
        }
    }
    // Name only the faces that are turned the odd way round: in each
    // joined piece, the smaller group of faces that agree with each other.
    let bad_faces = if bad_edges.is_empty() {
        BTreeSet::new()
    } else {
        minority_faces(mesh, &ef)
    };
    if !bad_faces.is_empty() {
        out.push(Finding {
            kind: FindingKind::FlippedNeighbours,
            message: format!(
                "{} the other way to {} neighbours. In Unity one side will look missing.",
                if bad_faces.len() == 1 {
                    "1 face points".to_string()
                } else {
                    format!("{} faces point", bad_faces.len())
                },
                if bad_faces.len() == 1 { "its" } else { "their" }
            ),
            verts: BTreeSet::new(),
            edges: bad_edges,
            faces: bad_faces,
        });
    } else {
        // Closed pieces that are inside out (only meaningful once
        // neighbours agree).
        let inside_out: BTreeSet<u32> = pieces(mesh)
            .into_iter()
            .filter(|p| is_closed(p, mesh, &ef) && signed_volume_of(mesh, p) < -1e-9)
            .flatten()
            .collect();
        if !inside_out.is_empty() {
            out.push(Finding {
                kind: FindingKind::InsideOut,
                message: "A closed part is inside out: all its faces point inwards. In Unity it will look see-through from outside.".into(),
                verts: BTreeSet::new(),
                edges: BTreeSet::new(),
                faces: inside_out,
            });
        }
    }

    let scale = mesh
        .bounds()
        .map(|(lo, hi)| (hi - lo).length())
        .unwrap_or(1.0)
        .max(1e-3);
    let tiny: BTreeSet<u32> = (0..mesh.faces.len() as u32)
        .filter(|&f| mesh.face_area(f) < 1e-8 * scale * scale)
        .collect();
    if !tiny.is_empty() {
        out.push(Finding {
            kind: FindingKind::ZeroArea,
            message: format!(
                "{} faces have no area. They can cause dark spots and odd shading.",
                tiny.len()
            ),
            verts: BTreeSet::new(),
            edges: BTreeSet::new(),
            faces: tiny,
        });
    }

    let mut used = vec![false; mesh.positions.len()];
    for f in &mesh.faces {
        for &v in &f.verts {
            used[v as usize] = true;
        }
    }
    for e in &mesh.loose_edges {
        used[e.0 as usize] = true;
        used[e.1 as usize] = true;
    }
    let loose: BTreeSet<u32> = used
        .iter()
        .enumerate()
        .filter(|(_, u)| !**u)
        .map(|(i, _)| i as u32)
        .collect();
    if !loose.is_empty() {
        out.push(Finding {
            kind: FindingKind::LoosePoints,
            message: format!("{} points are not part of any face or edge.", loose.len()),
            verts: loose,
            edges: BTreeSet::new(),
            faces: BTreeSet::new(),
        });
    }

    let doubles = double_points(mesh, 1e-5 * scale);
    if !doubles.is_empty() {
        out.push(Finding {
            kind: FindingKind::DoublePoints,
            message: format!(
                "{} points sit on top of another point. They leave hidden cracks; merging them joins the parts.",
                doubles.len()
            ),
            verts: doubles,
            edges: BTreeSet::new(),
            faces: BTreeSet::new(),
        });
    }

    let bent: BTreeSet<u32> = (0..mesh.faces.len() as u32)
        .filter(|&f| {
            let face = &mesh.faces[f as usize];
            if face.len() < 4 {
                return false;
            }
            let n = mesh.face_normal(f);
            let c = mesh.face_center(f);
            let size = face
                .verts
                .iter()
                .map(|&v| mesh.positions[v as usize].distance(c))
                .fold(0.0, f32::max);
            face.verts
                .iter()
                .any(|&v| (mesh.positions[v as usize] - c).dot(n).abs() > 0.05 * size.max(1e-6))
        })
        .collect();
    if !bent.is_empty() {
        out.push(Finding {
            kind: FindingKind::NotFlat,
            message: format!(
                "{} faces with four or more corners are bent. Engines cut them into triangles their own way, so they may look different.",
                bent.len()
            ),
            verts: BTreeSet::new(),
            edges: BTreeSet::new(),
            faces: bent,
        });
    }
    out
}

/// Points closer than `distance` to an earlier point.
fn double_points(mesh: &Mesh, distance: f32) -> BTreeSet<u32> {
    let cell = distance.max(1e-9);
    let key = |p: Vec3| {
        (
            (p.x / cell).floor() as i64,
            (p.y / cell).floor() as i64,
            (p.z / cell).floor() as i64,
        )
    };
    let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let mut out = BTreeSet::new();
    for (i, &p) in mesh.positions.iter().enumerate() {
        let (x, y, z) = key(p);
        let mut hit = false;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(l) = grid.get(&(x + dx, y + dy, z + dz)) {
                        hit |= l
                            .iter()
                            .any(|&j| mesh.positions[j as usize].distance(p) <= distance);
                    }
                }
            }
        }
        if hit {
            out.insert(i as u32);
        }
        grid.entry((x, y, z)).or_default().push(i as u32);
    }
    out
}

/// Faces grouped into connected pieces.
pub fn pieces(mesh: &Mesh) -> Vec<Vec<u32>> {
    let ef = mesh.edge_faces();
    let mut seen = vec![false; mesh.faces.len()];
    let mut out = Vec::new();
    for start in 0..mesh.faces.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut piece = vec![start as u32];
        let mut i = 0;
        while i < piece.len() {
            let f = piece[i];
            i += 1;
            for e in mesh.faces[f as usize].edges() {
                for &g in &ef[&e] {
                    if !seen[g as usize] {
                        seen[g as usize] = true;
                        piece.push(g);
                    }
                }
            }
        }
        out.push(piece);
    }
    out
}

fn is_closed(piece: &[u32], mesh: &Mesh, ef: &HashMap<Edge, Vec<u32>>) -> bool {
    piece
        .iter()
        .all(|&f| mesh.faces[f as usize].edges().all(|e| ef[&e].len() == 2))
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

/// Volume inside the mesh (negative if it is inside out). Only meaningful
/// for closed meshes.
pub fn signed_volume(mesh: &Mesh) -> f32 {
    signed_volume_of(mesh, &(0..mesh.faces.len() as u32).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_flipped_face_is_named_alone() {
        let mut m = crate::primitives::cube(1.0);
        m.faces[2].flip();
        let found = check_mesh(&m);
        let flipped = found
            .iter()
            .find(|f| f.kind == FindingKind::FlippedNeighbours)
            .expect("the flipped face is found");
        assert_eq!(flipped.faces, [2].into_iter().collect());
        assert!(flipped.message.starts_with("1 face points"));
        assert_eq!(flipped.edges.len(), 4);
    }
}
