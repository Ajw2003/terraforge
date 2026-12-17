//! Mesh clean-up: merge points that are close together, remove small loose
//! pieces, and work out the normals again.
//!
//! Each step is a [`CleanupStep`] that is saved with the Library, so the
//! original model file is never changed: the editor keeps the file's mesh and
//! runs the saved steps on it when it loads.

use crate::topology::{Shading, Welded, build_mesh};
use crate::{MeshData, ObjectVertex};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use tf_core::glam::Vec3;

/// One clean-up step and its settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum CleanupStep {
    /// Move points that are closer than `distance` (metres) onto one another,
    /// join the copies, and drop triangles that become flat.
    MergeByDistance { distance: f32 },
    /// Remove separate pieces that are tiny next to the whole model.
    RemoveLooseParts {
        /// A piece goes when its size is at most this share of the model's
        /// size (percent of the corner-to-corner length of its box).
        max_size_percent: f32,
        /// A piece also goes when it has this many triangles or fewer. 0 = off.
        max_triangles: u32,
    },
    /// Make the faces of each piece point the same way (outward), then work
    /// out normals: smooth where faces meet at less than `smooth_angle`
    /// degrees, sharp elsewhere. 0 gives the flat low-poly look.
    RecalculateNormals {
        smooth_angle: f32,
        face_outward: bool,
    },
}

impl CleanupStep {
    pub const MERGE_DEFAULT: Self = Self::MergeByDistance { distance: 0.001 };
    pub const LOOSE_DEFAULT: Self = Self::RemoveLooseParts {
        max_size_percent: 2.0,
        max_triangles: 0,
    };
    pub const NORMALS_DEFAULT: Self = Self::RecalculateNormals {
        smooth_angle: 0.0,
        face_outward: true,
    };

    /// Plain name with its settings, for the History list and the Inspector.
    pub fn describe(&self) -> String {
        match *self {
            Self::MergeByDistance { distance } => {
                format!("Merge points closer than {}", length(distance))
            }
            Self::RemoveLooseParts {
                max_size_percent,
                max_triangles,
            } => {
                let mut s =
                    format!("Remove pieces smaller than {max_size_percent:.1}% of the model");
                if max_triangles > 0 {
                    s.push_str(&format!(" or with {max_triangles} triangles or fewer"));
                }
                s
            }
            Self::RecalculateNormals {
                smooth_angle,
                face_outward,
            } => {
                let look = if smooth_angle < 0.5 {
                    "flat faces".to_string()
                } else if smooth_angle >= 179.5 {
                    "fully smooth".to_string()
                } else {
                    format!("smooth up to {smooth_angle:.0}°")
                };
                if face_outward {
                    format!("Recalculate normals ({look}, faces turned outward)")
                } else {
                    format!("Recalculate normals ({look})")
                }
            }
        }
    }

    /// Run this step on a mesh.
    pub fn apply(&self, mesh: &MeshData) -> (MeshData, CleanupReport) {
        match *self {
            Self::MergeByDistance { distance } => merge_by_distance(mesh, distance),
            Self::RemoveLooseParts {
                max_size_percent,
                max_triangles,
            } => {
                let (m, r, _) = remove_loose_parts(mesh, max_size_percent, max_triangles);
                (m, r)
            }
            Self::RecalculateNormals {
                smooth_angle,
                face_outward,
            } => recalculate_normals(mesh, smooth_angle, face_outward),
        }
    }
}

/// Run every step in order.
pub fn apply_all(mesh: &MeshData, steps: &[CleanupStep]) -> MeshData {
    let mut out = mesh.clone();
    for s in steps {
        out = s.apply(&out).0;
    }
    out
}

/// What a clean-up step did (or would do), in numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CleanupReport {
    pub vertices_before: usize,
    pub vertices_after: usize,
    pub triangles_before: usize,
    pub triangles_after: usize,
    /// Merge: points moved onto a neighbour.
    pub points_moved: usize,
    /// Loose parts: pieces removed.
    pub pieces_removed: usize,
    /// Normals: faces turned to point the other way.
    pub faces_turned: usize,
}

impl CleanupReport {
    fn new(before: &MeshData, after: &MeshData) -> Self {
        Self {
            vertices_before: before.vertices.len(),
            vertices_after: after.vertices.len(),
            triangles_before: before.triangle_count(),
            triangles_after: after.triangle_count(),
            ..Default::default()
        }
    }

    /// True when the step would leave the mesh as it is.
    pub fn changes_nothing(&self) -> bool {
        self.vertices_before == self.vertices_after
            && self.triangles_before == self.triangles_after
            && self.points_moved == 0
            && self.pieces_removed == 0
            && self.faces_turned == 0
    }

    /// One plain sentence: what changes.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.points_moved > 0 {
            parts.push(format!(
                "moves {} point{} onto a neighbour",
                count(self.points_moved),
                plural(self.points_moved)
            ));
        }
        if self.pieces_removed > 0 {
            parts.push(format!(
                "removes {} small piece{}",
                count(self.pieces_removed),
                plural(self.pieces_removed)
            ));
        }
        if self.faces_turned > 0 {
            parts.push(format!(
                "turns {} face{} to point outward",
                count(self.faces_turned),
                plural(self.faces_turned)
            ));
        }
        let mut sizes = Vec::new();
        if self.vertices_after != self.vertices_before {
            sizes.push(format!(
                "{} to {} points",
                count(self.vertices_before),
                count(self.vertices_after)
            ));
        }
        if self.triangles_after != self.triangles_before {
            sizes.push(format!(
                "{} to {} triangles",
                count(self.triangles_before),
                count(self.triangles_after)
            ));
        }
        if parts.is_empty() && sizes.is_empty() {
            return "Changes nothing on this model.".into();
        }
        let mut s = parts.join(", ");
        if !s.is_empty() {
            s[..1].make_ascii_uppercase();
            s.push('.');
        }
        if !sizes.is_empty() {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(&format!("The model goes from {}.", sizes.join(" and ")));
        }
        s
    }
}

/// "1,204"
pub fn count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// "1 mm", "2.5 cm", "0.1 m"
fn length(m: f32) -> String {
    if m < 0.01 {
        format!("{:.0} mm", m * 1000.0)
    } else if m < 1.0 {
        format!("{:.1} cm", m * 100.0)
    } else {
        format!("{m:.2} m")
    }
}

// ---- Merge by distance ------------------------------------------------------

/// Move each point onto the first earlier point within `distance`, join
/// vertices that then match in position, normal and colour, and drop the
/// triangles that became flat.
pub fn merge_by_distance(mesh: &MeshData, distance: f32) -> (MeshData, CleanupReport) {
    let d = distance.max(1e-6);
    let mut centres: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let cell = |p: Vec3| {
        (
            (p.x / d).floor() as i64,
            (p.y / d).floor() as i64,
            (p.z / d).floor() as i64,
        )
    };
    let positions: Vec<Vec3> = mesh
        .vertices
        .iter()
        .map(|v| Vec3::from(v.position))
        .collect();
    // For each vertex: the vertex whose place it takes.
    let mut leader = vec![0u32; positions.len()];
    // Each place counts once, however many corners sit on it.
    let mut moved_points = std::collections::HashSet::new();
    for (i, &p) in positions.iter().enumerate() {
        let (cx, cy, cz) = cell(p);
        let mut found = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = centres.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &c in list {
                            if positions[c as usize].distance(p) <= d {
                                found = Some(c);
                                break 'search;
                            }
                        }
                    }
                }
            }
        }
        leader[i] = match found {
            Some(c) => {
                if positions[c as usize] != p {
                    moved_points.insert(p.to_array().map(f32::to_bits));
                }
                c
            }
            None => {
                centres.entry((cx, cy, cz)).or_default().push(i as u32);
                i as u32
            }
        };
    }

    let mut out = MeshData::default();
    let mut seen: HashMap<(u32, [i32; 3], [i32; 3]), u32> = HashMap::new();
    let mut new_index = |i: u32, out: &mut MeshData| {
        let v = &mesh.vertices[i as usize];
        let l = leader[i as usize];
        let key = (
            l,
            (Vec3::from(v.normal) * 1000.0)
                .round()
                .as_ivec3()
                .to_array(),
            (Vec3::from(v.color) * 10000.0)
                .round()
                .as_ivec3()
                .to_array(),
        );
        *seen.entry(key).or_insert_with(|| {
            out.vertices.push(ObjectVertex {
                position: positions[l as usize].to_array(),
                ..*v
            });
            out.vertices.len() as u32 - 1
        })
    };
    for tri in mesh.indices.chunks_exact(3) {
        let l = [tri[0], tri[1], tri[2]].map(|i| leader[i as usize]);
        if l[0] == l[1] || l[1] == l[2] || l[0] == l[2] {
            continue;
        }
        for &i in tri {
            let n = new_index(i, &mut out);
            out.indices.push(n);
        }
    }
    let mut report = CleanupReport::new(mesh, &out);
    report.points_moved = moved_points.len();
    (out, report)
}

// ---- Loose parts ------------------------------------------------------------

/// Remove separate pieces that are small next to the whole model. The
/// biggest piece always stays. Also returns, for each triangle of the input,
/// whether it is removed (for a preview).
pub fn remove_loose_parts(
    mesh: &MeshData,
    max_size_percent: f32,
    max_triangles: u32,
) -> (MeshData, CleanupReport, Vec<bool>) {
    let tri_count = mesh.triangle_count();
    let pieces = pieces(mesh);
    let (lo, hi) = mesh.bounds();
    let whole = (hi - lo).length();
    let biggest = (0..pieces.count)
        .max_by_key(|&p| pieces.triangles[p])
        .unwrap_or(0);
    let gone: Vec<bool> = (0..pieces.count)
        .map(|p| {
            if p == biggest {
                return false;
            }
            let (a, b) = pieces.bounds[p];
            let small = (b - a).length() <= whole * max_size_percent / 100.0;
            let few = max_triangles > 0 && pieces.triangles[p] <= max_triangles as usize;
            small || few
        })
        .collect();
    let removed: Vec<bool> = (0..tri_count)
        .map(|t| pieces.of_triangle[t].is_none_or(|p| gone[p]))
        .collect();
    let mut keep = MeshData::default();
    let mut remap = vec![u32::MAX; mesh.vertices.len()];
    for (t, tri) in mesh.indices.chunks_exact(3).enumerate() {
        if removed[t] {
            continue;
        }
        for &i in tri {
            if remap[i as usize] == u32::MAX {
                remap[i as usize] = keep.vertices.len() as u32;
                keep.vertices.push(mesh.vertices[i as usize]);
            }
            keep.indices.push(remap[i as usize]);
        }
    }
    let mut report = CleanupReport::new(mesh, &keep);
    report.pieces_removed = gone.iter().filter(|g| **g).count();
    (keep, report, removed)
}

/// The mesh split into pieces that touch.
struct Pieces {
    count: usize,
    /// Piece of each input triangle; None for a triangle with no area.
    of_triangle: Vec<Option<usize>>,
    triangles: Vec<usize>,
    bounds: Vec<(Vec3, Vec3)>,
}

fn pieces(mesh: &MeshData) -> Pieces {
    // Join corners at the same place, then link the corners of each triangle.
    let mut index: HashMap<[i64; 3], usize> = HashMap::new();
    let point: Vec<usize> = mesh
        .vertices
        .iter()
        .map(|v| {
            let p = Vec3::from(v.position) / crate::topology::SAME_POINT;
            let key = [p.x.round() as i64, p.y.round() as i64, p.z.round() as i64];
            let n = index.len();
            *index.entry(key).or_insert(n)
        })
        .collect();
    let mut parent: Vec<usize> = (0..index.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for tri in mesh.indices.chunks_exact(3) {
        let a = find(&mut parent, point[tri[0] as usize]);
        for &k in &tri[1..] {
            let b = find(&mut parent, point[k as usize]);
            parent[b] = a;
        }
    }
    let mut piece_of_root: HashMap<usize, usize> = HashMap::new();
    let mut out = Pieces {
        count: 0,
        of_triangle: Vec::new(),
        triangles: Vec::new(),
        bounds: Vec::new(),
    };
    for tri in mesh.indices.chunks_exact(3) {
        let root = find(&mut parent, point[tri[0] as usize]);
        let p = *piece_of_root.entry(root).or_insert_with(|| {
            out.triangles.push(0);
            out.bounds
                .push((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)));
            out.count += 1;
            out.count - 1
        });
        out.triangles[p] += 1;
        for &i in tri {
            let v = Vec3::from(mesh.vertices[i as usize].position);
            out.bounds[p].0 = out.bounds[p].0.min(v);
            out.bounds[p].1 = out.bounds[p].1.max(v);
        }
        out.of_triangle.push(Some(p));
    }
    out
}

/// A copy of the mesh with the marked triangles in `color`, for previews.
pub fn highlight(mesh: &MeshData, marked: &[bool], color: [f32; 3]) -> MeshData {
    let mut out = MeshData::default();
    for (t, tri) in mesh.indices.chunks_exact(3).enumerate() {
        for &i in tri {
            let mut v = mesh.vertices[i as usize];
            if marked.get(t).copied().unwrap_or(false) {
                v.color = color;
            }
            out.vertices.push(v);
            out.indices.push(out.vertices.len() as u32 - 1);
        }
    }
    out
}

// ---- Normals ------------------------------------------------------------------

/// Point faces outward and work the normals out again.
pub fn recalculate_normals(
    mesh: &MeshData,
    smooth_angle: f32,
    face_outward: bool,
) -> (MeshData, CleanupReport) {
    let mut w = Welded::from_mesh(mesh);
    let turned = if face_outward {
        face_outward_in_place(&mut w)
    } else {
        0
    };
    let shading = if smooth_angle < 0.5 {
        Shading::Flat
    } else {
        Shading::Smooth(smooth_angle.min(180.0))
    };
    let out = build_mesh(&w, shading);
    let mut report = CleanupReport::new(mesh, &out);
    report.faces_turned = turned;
    (out, report)
}

/// Turn triangles so that neighbours agree, and each piece faces outward.
/// Triangles with a back-to-back twin (two-sided leaves and grass) stay as
/// they are. Returns how many triangles were turned.
fn face_outward_in_place(w: &mut Welded) -> usize {
    let n = w.tris.len();
    // Two-sided pairs: same three points, opposite order.
    let mut by_points: HashMap<[u32; 3], Vec<usize>> = HashMap::new();
    for (t, tri) in w.tris.iter().enumerate() {
        let mut k = *tri;
        k.sort_unstable();
        by_points.entry(k).or_default().push(t);
    }
    let mut two_sided = vec![false; n];
    for list in by_points.values() {
        if list.len() >= 2 {
            for &t in list {
                two_sided[t] = true;
            }
        }
    }
    // Edge -> triangles using it, with the direction they walk it.
    let mut edges: HashMap<(u32, u32), Vec<(usize, bool)>> = HashMap::new();
    for (t, tri) in w.tris.iter().enumerate() {
        if two_sided[t] {
            continue;
        }
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            edges
                .entry((a.min(b), a.max(b)))
                .or_default()
                .push((t, a < b));
        }
    }
    let mut flip = vec![false; n];
    let mut seen = vec![false; n];
    let mut turned = 0;
    for start in 0..n {
        if seen[start] || two_sided[start] {
            continue;
        }
        let mut piece = vec![start];
        let mut closed = true;
        let mut queue = VecDeque::from([start]);
        seen[start] = true;
        while let Some(t) = queue.pop_front() {
            let tri = w.tris[t];
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                let users = &edges[&(a.min(b), a.max(b))];
                if users.len() != 2 {
                    closed = false;
                    continue;
                }
                let mine = users
                    .iter()
                    .find(|u| u.0 == t)
                    .expect("edge lists its users");
                let (other, dir) = *users.iter().find(|u| u.0 != t).unwrap_or(mine);
                if other == t || seen[other] {
                    continue;
                }
                // Neighbours agree when they walk the shared edge in opposite directions.
                let my_dir = mine.1 != flip[t];
                flip[other] = dir == my_dir;
                seen[other] = true;
                piece.push(other);
                queue.push_back(other);
            }
        }
        // Which way is out: for a closed piece the enclosed volume must be
        // positive; for an open one, most faces should point away from its middle.
        let oriented = |t: usize| {
            let [a, b, c] = w.tris[t].map(|i| w.points[i as usize]);
            if flip[t] { (a, c, b) } else { (a, b, c) }
        };
        let inside_out = if closed {
            piece
                .iter()
                .map(|&t| {
                    let (a, b, c) = oriented(t);
                    a.dot(b.cross(c))
                })
                .sum::<f32>()
                < 0.0
        } else {
            let middle = piece
                .iter()
                .map(|&t| {
                    let (a, b, c) = oriented(t);
                    (a + b + c) / 3.0
                })
                .sum::<Vec3>()
                / piece.len() as f32;
            let (mut toward, mut total) = (0.0, 0.0);
            for &t in &piece {
                let (a, b, c) = oriented(t);
                let n = (b - a).cross(c - a);
                let out = ((a + b + c) / 3.0 - middle).normalize_or_zero();
                toward += n.dot(out);
                total += n.length();
            }
            toward < -0.1 * total
        };
        for &t in &piece {
            if flip[t] != inside_out {
                let tri = &mut w.tris[t];
                tri.swap(1, 2);
                w.colors[t].swap(1, 2);
                turned += 1;
            }
        }
    }
    turned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MeshBuilder;

    fn rock() -> MeshData {
        let mut b = MeshBuilder::new();
        b.blob(Vec3::ZERO, Vec3::ONE, 0.2, 7, Vec3::new(0.4, 0.4, 0.4));
        b.finish()
    }

    #[test]
    fn merge_closes_small_gaps_and_drops_flat_triangles() {
        let mut mesh = rock();
        // Nudge one corner by half a millimetre: a gap a file could have.
        mesh.vertices[0].position[0] += 0.0005;
        let before = Welded::from_mesh(&mesh).points.len();
        let (merged, report) = merge_by_distance(&mesh, 0.001);
        assert_eq!(report.points_moved, 1);
        assert_eq!(Welded::from_mesh(&merged).points.len(), before - 1);
        assert_eq!(merged.triangle_count(), mesh.triangle_count());

        // A sliver: two corners 0.1 mm apart becomes flat and goes.
        let mut sliver = MeshBuilder::new();
        sliver.triangle(Vec3::ZERO, Vec3::X, Vec3::new(0.0, 0.0001, 0.0), Vec3::ONE);
        let (gone, r) = merge_by_distance(&sliver.finish(), 0.001);
        assert_eq!(gone.triangle_count(), 0);
        assert_eq!(r.triangles_after, 0);
    }

    #[test]
    fn merge_joins_matching_copies_only() {
        // Two triangles of one flat square share an edge but not vertices.
        let mut b = MeshBuilder::new();
        b.triangle(Vec3::ZERO, Vec3::Z, Vec3::X, Vec3::ONE);
        b.triangle(Vec3::X, Vec3::Z, Vec3::new(1.0, 0.0, 1.0), Vec3::ONE);
        let (m, r) = merge_by_distance(&b.finish(), 0.001);
        assert_eq!(r.vertices_before, 6);
        assert_eq!(m.vertices.len(), 4);
        assert_eq!(r.points_moved, 0);
        // The two triangles of a cone's tip have different normals: kept apart.
        let mut c = MeshBuilder::new();
        c.cone(Vec3::ZERO, 1.0, 1.0, 4, Vec3::ONE);
        let cone = c.finish();
        let (m, _) = merge_by_distance(&cone, 0.001);
        assert!(crate::topology::looks_flat(&m));
    }

    #[test]
    fn loose_parts_removes_crumbs_but_keeps_the_model() {
        let mut b = MeshBuilder::new();
        b.blob(Vec3::ZERO, Vec3::ONE, 0.1, 2, Vec3::ONE);
        let main = b.clone().finish().triangle_count();
        // A crumb far away, and a second real piece.
        b.triangle(
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.01),
            Vec3::new(3.01, 0.0, 0.0),
            Vec3::ONE,
        );
        b.blob(
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::splat(0.6),
            0.1,
            4,
            Vec3::ONE,
        );
        let mesh = b.finish();
        let (kept, report, marked) = remove_loose_parts(&mesh, 1.0, 0);
        assert_eq!(report.pieces_removed, 1);
        assert_eq!(kept.triangle_count(), main + 80);
        assert_eq!(marked.iter().filter(|m| **m).count(), 1);
        // By triangle count instead.
        let (kept, report, _) = remove_loose_parts(&mesh, 0.0, 5);
        assert_eq!(report.pieces_removed, 1);
        assert_eq!(kept.triangle_count(), main + 80);
    }

    #[test]
    fn loose_parts_keeps_grass_blades() {
        let grass = crate::builtin::all()
            .into_iter()
            .find(|b| b.key == "grass_tuft")
            .expect("built-in grass")
            .mesh;
        let (kept, report, _) = remove_loose_parts(&grass, 1.0, 0);
        assert_eq!(report.pieces_removed, 0);
        assert_eq!(kept.triangle_count(), grass.triangle_count());
    }

    #[test]
    fn normals_turn_inside_out_faces_back() {
        let mut mesh = rock();
        // Turn a few faces inside out, as a broken export might.
        for t in [3usize, 10, 40] {
            mesh.indices.swap(t * 3 + 1, t * 3 + 2);
        }
        let (fixed, report) = recalculate_normals(&mesh, 0.0, true);
        assert_eq!(report.faces_turned, 3);
        for tri in fixed.indices.chunks(3) {
            let v = &fixed.vertices[tri[0] as usize];
            assert!(Vec3::from(v.normal).dot(Vec3::from(v.position)) > 0.0);
        }
        // A whole closed shape inside out turns around too.
        let mut inside_out = rock();
        for tri in inside_out.indices.chunks_mut(3) {
            tri.swap(1, 2);
        }
        let (_, report) = recalculate_normals(&inside_out, 0.0, true);
        assert_eq!(report.faces_turned, 80);
    }

    #[test]
    fn normals_leave_two_sided_leaves_alone() {
        let mut b = MeshBuilder::new();
        b.two_sided(Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ONE);
        let (m, report) = recalculate_normals(&b.finish(), 60.0, true);
        assert_eq!(report.faces_turned, 0);
        assert_eq!(m.triangle_count(), 2);
    }

    #[test]
    fn steps_describe_themselves_and_round_trip() {
        for s in [
            CleanupStep::MERGE_DEFAULT,
            CleanupStep::LOOSE_DEFAULT,
            CleanupStep::NORMALS_DEFAULT,
        ] {
            assert!(!s.describe().is_empty());
            let json = serde_json::to_string(&s).unwrap();
            assert_eq!(serde_json::from_str::<CleanupStep>(&json).unwrap(), s);
        }
        assert_eq!(
            CleanupStep::MERGE_DEFAULT.describe(),
            "Merge points closer than 1 mm"
        );
        assert_eq!(count(1234567), "1,234,567");
    }
    #[test]
    fn default_steps_keep_the_built_in_models_whole() {
        // Clean models (like the ones that come with the editor) keep every
        // piece and every triangle. Merging may still join points that sit
        // on top of each other.
        for b in crate::builtin::all() {
            let (_, loose) = CleanupStep::LOOSE_DEFAULT.apply(&b.mesh);
            assert!(loose.changes_nothing(), "{}: {}", b.name, loose.summary());
            let (_, merge) = CleanupStep::MERGE_DEFAULT.apply(&b.mesh);
            assert_eq!(merge.triangles_after, merge.triangles_before, "{}", b.name);
        }
    }
}
