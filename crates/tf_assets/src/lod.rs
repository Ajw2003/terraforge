//! Lower-detail versions of a model (LODs, "levels of detail").
//!
//! Far away, a model fills only a few pixels, so a version with fewer
//! triangles looks the same and draws faster. [`simplify`] makes such a
//! version by joining the corners whose loss changes the shape least
//! (quadric error, Garland and Heckbert 1997). The outline of open edges and
//! the borders between colours are kept in place, so a tree keeps its brown
//! trunk and green leaves.
//!
//! [`LodSettings`] says how many levels a model gets, how much of the
//! triangles each keeps, and when Unity switches to it.

use crate::MeshData;
use crate::topology::{Welded, build_mesh, shading_of};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use tf_core::glam::{DMat3, DVec3};

/// Ready-made LOD set-ups. Most models need nothing else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LodPreset {
    /// Only the model as it is.
    OneLevel,
    /// Three levels that change little: for models seen up close.
    Gentle,
    /// Three levels: the usual choice.
    #[default]
    Balanced,
    /// Four levels that drop detail fast: for scenery seen from far away.
    FarScenery,
    /// Levels set by hand.
    Custom,
}

impl LodPreset {
    pub const READY_MADE: [LodPreset; 4] = [
        Self::OneLevel,
        Self::Gentle,
        Self::Balanced,
        Self::FarScenery,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::OneLevel => "One level",
            Self::Gentle => "Gentle",
            Self::Balanced => "Balanced",
            Self::FarScenery => "Far scenery",
            Self::Custom => "Custom",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::OneLevel => "No lower-detail versions. Unity always draws the full model.",
            Self::Gentle => {
                "Three levels that drop detail slowly. For things the camera passes close to."
            }
            Self::Balanced => {
                "Three levels: full, about half, then a fifth of the triangles. Fits most models."
            }
            Self::FarScenery => {
                "Four levels that drop detail fast. For trees and rocks seen from far away."
            }
            Self::Custom => "Levels you set yourself under Advanced.",
        }
    }

    /// (share of triangles kept in percent, used until the model is smaller
    /// than this percent of the screen height) for each level.
    fn levels(self) -> &'static [(f32, f32)] {
        match self {
            Self::OneLevel => &[(100.0, 1.0)],
            Self::Gentle => &[(100.0, 40.0), (60.0, 15.0), (30.0, 2.0)],
            Self::Balanced | Self::Custom => &[(100.0, 50.0), (45.0, 20.0), (20.0, 3.0)],
            Self::FarScenery => &[(100.0, 60.0), (30.0, 25.0), (10.0, 8.0), (4.0, 1.0)],
        }
    }
}

/// One level of detail.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LodLevel {
    /// Share of the model's triangles this level keeps, in percent.
    pub keep_percent: f32,
    /// Unity draws this level while the model is taller than this share of
    /// the screen height, in percent. Below the last level's value, Unity
    /// stops drawing the model.
    pub until_screen_percent: f32,
}

/// How a model's lower-detail versions are made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LodSettings {
    pub preset: LodPreset,
    pub levels: Vec<LodLevel>,
}

impl Default for LodSettings {
    fn default() -> Self {
        Self::preset(LodPreset::Balanced)
    }
}

/// Never go below this many triangles: a model needs some shape left.
pub const MIN_TRIANGLES: usize = 4;
pub const MAX_LEVELS: usize = 6;

impl LodSettings {
    pub fn preset(preset: LodPreset) -> Self {
        Self {
            preset,
            levels: preset
                .levels()
                .iter()
                .map(|&(keep_percent, until_screen_percent)| LodLevel {
                    keep_percent,
                    until_screen_percent,
                })
                .collect(),
        }
    }

    /// Put levels in a usable order: each keeps less than the one before and
    /// switches at a smaller size, all within sensible limits.
    pub fn tidy(&mut self) {
        if self.levels.is_empty() {
            *self = Self::preset(LodPreset::OneLevel);
        }
        self.levels.truncate(MAX_LEVELS);
        let mut keep = 100.0f32;
        let mut until = 100.0f32;
        for (i, l) in self.levels.iter_mut().enumerate() {
            let most_keep = if i == 0 { 100.0 } else { keep - 1.0 };
            l.keep_percent = l.keep_percent.clamp(1.0, most_keep.max(1.0));
            l.until_screen_percent = l.until_screen_percent.clamp(0.1, (until - 0.1).max(0.1));
            keep = l.keep_percent;
            until = l.until_screen_percent;
        }
    }

    /// "3 levels: 100%, 45%, 20%"
    pub fn describe(&self) -> String {
        let shares: Vec<String> = self
            .levels
            .iter()
            .map(|l| format!("{:.0}%", l.keep_percent))
            .collect();
        match self.levels.len() {
            1 => "1 level".into(),
            n => format!("{n} levels: {}", shares.join(", ")),
        }
    }
}

/// Every level for a mesh. Level 0 at 100% is the mesh itself. Each lower
/// level starts from the one before, which is quicker and keeps them alike.
pub fn build_lods(mesh: &MeshData, settings: &LodSettings) -> Vec<MeshData> {
    let full = mesh.triangle_count();
    let mut out: Vec<MeshData> = Vec::new();
    for level in &settings.levels {
        let target =
            ((full as f32 * level.keep_percent / 100.0).round() as usize).max(MIN_TRIANGLES);
        let from = out.last().unwrap_or(mesh);
        let next = if target >= from.triangle_count() {
            from.clone()
        } else {
            simplify(from, target)
        };
        out.push(next);
    }
    out
}

/// A version of `mesh` with about `target` triangles (never fewer). The
/// shading look (flat or smooth) and the corner colours are kept.
pub fn simplify(mesh: &MeshData, target: usize) -> MeshData {
    let shading = shading_of(mesh);
    let mut w = Welded::from_mesh(mesh);
    // How far the surface may move, as a share of the model's size: more
    // for the lower levels. A box or a few-sided rock stops early rather
    // than caving in, so its level keeps more triangles than asked.
    let keep = target as f64 / mesh.triangle_count().max(1) as f64;
    let allowed = 0.02 + 0.08 * (1.0 - keep.clamp(0.0, 1.0));
    let mut c = Collapser::new(&w);
    c.max_shift = allowed * size_of(&w);
    c.run(&mut w, target.max(1));
    build_mesh(&w, shading)
}

// ---- Quadric edge collapse ----------------------------------------------------

/// Symmetric 4x4 error matrix, stored as its 10 distinct numbers.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    /// Squared distance to the plane n . p + d = 0, times `weight`.
    fn plane(n: DVec3, d: f64, weight: f64) -> Self {
        let (a, b, c) = (n.x, n.y, n.z);
        Self(
            [
                a * a,
                a * b,
                a * c,
                a * d,
                b * b,
                b * c,
                b * d,
                c * c,
                c * d,
                d * d,
            ]
            .map(|x| x * weight),
        )
    }

    fn add(&mut self, o: &Quadric) {
        for i in 0..10 {
            self.0[i] += o.0[i];
        }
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

    /// The point with the least error, when there is a single one.
    fn best(&self) -> Option<DVec3> {
        let q = &self.0;
        let m = DMat3::from_cols(
            DVec3::new(q[0], q[1], q[2]),
            DVec3::new(q[1], q[4], q[5]),
            DVec3::new(q[2], q[5], q[7]),
        );
        let det = m.determinant();
        if det.abs() < 1e-12 * (q[0] + q[4] + q[7]).powi(3).max(1e-30) {
            return None;
        }
        Some(m.inverse() * -DVec3::new(q[3], q[6], q[8]))
    }
}

/// Weight of the planes that hold open edges and colour borders in place,
/// relative to the faces' own planes.
const BORDER_WEIGHT: f64 = 1000.0;
const COLOUR_WEIGHT: f64 = 100.0;

struct Candidate {
    cost: f64,
    a: u32,
    b: u32,
    stamps: (u32, u32),
    to: DVec3,
}

impl PartialEq for Candidate {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Candidate {}
impl PartialOrd for Candidate {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Candidate {
    /// Lowest cost first out of the (max-)heap.
    fn cmp(&self, o: &Self) -> Ordering {
        // Ties go by point number, so the same model always gives the same result.
        o.cost
            .total_cmp(&self.cost)
            .then_with(|| (o.a, o.b).cmp(&(self.a, self.b)))
    }
}

struct Collapser {
    points: Vec<DVec3>,
    quadrics: Vec<Quadric>,
    /// Triangles using each point (may hold dead ones; skipped when read).
    around: Vec<Vec<u32>>,
    alive: Vec<bool>,
    stamp: Vec<u32>,
    /// Points on an open edge (or where three or more faces meet).
    border: Vec<bool>,
    heap: BinaryHeap<Candidate>,
    /// The planes of the original faces around each point, each counted
    /// once, with how many there are: the mean distance from them says how
    /// far a collapse moves the surface.
    shape: Vec<(Quadric, f64)>,
    /// The largest mean distance a collapse may move the surface (metres).
    max_shift: f64,
}

/// The length of the box around a mesh, corner to corner.
fn size_of(w: &Welded) -> f64 {
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for p in &w.points {
        lo = lo.min(p.as_dvec3());
        hi = hi.max(p.as_dvec3());
    }
    if w.points.is_empty() {
        0.0
    } else {
        lo.distance(hi)
    }
}

impl Collapser {
    fn new(w: &Welded) -> Self {
        let points: Vec<DVec3> = w.points.iter().map(|p| p.as_dvec3()).collect();
        let mut quadrics = vec![Quadric::default(); points.len()];
        let mut shape = vec![(Quadric::default(), 0.0); points.len()];
        let mut edge_tris: std::collections::BTreeMap<(u32, u32), Vec<usize>> =
            std::collections::BTreeMap::new();
        let mut normals = Vec::with_capacity(w.tris.len());
        for (t, tri) in w.tris.iter().enumerate() {
            let [a, b, c] = tri.map(|i| points[i as usize]);
            let cross = (b - a).cross(c - a);
            let area = cross.length() * 0.5;
            let n = cross.normalize_or_zero();
            normals.push(n);
            let q = Quadric::plane(n, -n.dot(a), area);
            let unit = Quadric::plane(n, -n.dot(a), 1.0);
            for &p in tri {
                quadrics[p as usize].add(&q);
                let s = &mut shape[p as usize];
                s.0.add(&unit);
                s.1 += 1.0;
            }
            for k in 0..3 {
                let (u, v) = (tri[k], tri[(k + 1) % 3]);
                edge_tris.entry((u.min(v), u.max(v))).or_default().push(t);
            }
        }
        // Planes standing on open edges and colour borders keep them in place.
        let colour = |t: usize| (w.colors[t][0] + w.colors[t][1] + w.colors[t][2]) / 3.0;
        // Two faces back to back on the same corners (a two-sided leaf or
        // stem) count as an open edge too, so thin parts are kept.
        let twins = |s: usize, t: usize| {
            let (mut x, mut y) = (w.tris[s], w.tris[t]);
            x.sort_unstable();
            y.sort_unstable();
            x == y
        };
        let mut border = vec![false; points.len()];
        for (&(u, v), tris) in &edge_tris {
            if tris.len() != 2 || twins(tris[0], tris[1]) {
                border[u as usize] = true;
                border[v as usize] = true;
            }
        }
        for (&(u, v), tris) in &edge_tris {
            let weight = match tris.as_slice() {
                [_] => BORDER_WEIGHT,
                [s, t] if twins(*s, *t) => BORDER_WEIGHT,
                [s, t] if colour(*s).distance(colour(*t)) > 0.02 => COLOUR_WEIGHT,
                [_, _] => continue,
                _ => BORDER_WEIGHT, // three or more faces meet: keep it
            };
            let (pu, pv) = (points[u as usize], points[v as usize]);
            let along = pv - pu;
            for &t in tris {
                let side = along.cross(normals[t]).normalize_or_zero();
                if side == DVec3::ZERO {
                    continue;
                }
                let q = Quadric::plane(side, -side.dot(pu), weight * along.length_squared());
                quadrics[u as usize].add(&q);
                quadrics[v as usize].add(&q);
            }
        }
        // Points on or under the ground keep their height, so a model never
        // floats: a sunk rock still meets the ground at every level.
        let total_area: f64 = w
            .tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| points[i as usize]);
                (b - a).cross(c - a).length() * 0.5
            })
            .sum();
        let ground_weight = BORDER_WEIGHT * total_area / w.tris.len().max(1) as f64;
        for (i, p) in points.iter().enumerate() {
            if p.y <= 1e-4 {
                quadrics[i].add(&Quadric::plane(DVec3::Y, -p.y, ground_weight));
            }
        }
        let mut c = Self {
            around: w.point_tris().into_iter().collect(),
            alive: vec![true; w.tris.len()],
            stamp: vec![0; points.len()],
            border,
            points,
            quadrics,
            shape,
            max_shift: f64::INFINITY,
            heap: BinaryHeap::new(),
        };
        for &(u, v) in edge_tris.keys() {
            c.push(u, v);
        }
        c
    }

    fn push(&mut self, a: u32, b: u32) {
        let mut q = self.quadrics[a as usize];
        q.add(&self.quadrics[b as usize]);
        let (pa, pb) = (self.points[a as usize], self.points[b as usize]);
        let mid = (pa + pb) * 0.5;
        let (ba, bb) = (self.border[a as usize], self.border[b as usize]);
        // Where the merged point may go: see the open-edge rule in can_collapse.
        let choices: &[DVec3] = match (ba, bb) {
            (true, false) => &[pa],
            (false, true) => &[pb],
            _ => &[pa, pb, mid],
        };
        let mut best = (f64::INFINITY, pa);
        for &p in choices {
            let e = q.error(p);
            if e < best.0 {
                best = (e, p);
            }
        }
        // The best point, unless it lies far from the edge (a nearly flat
        // area has no single best point and it can wander off).
        if !ba
            && !bb
            && let Some(p) = q.best()
            && p.distance(mid) <= pa.distance(pb) * 2.0
        {
            let e = q.error(p);
            if e < best.0 {
                best = (e, p);
            }
        }
        self.heap.push(Candidate {
            cost: best.0.max(0.0),
            a,
            b,
            stamps: (self.stamp[a as usize], self.stamp[b as usize]),
            to: best.1,
        });
    }

    fn run(&mut self, w: &mut Welded, target: usize) {
        let mut count = self.alive.iter().filter(|a| **a).count();
        while count > target {
            let Some(c) = self.heap.pop() else { break };
            if (self.stamp[c.a as usize], self.stamp[c.b as usize]) != c.stamps {
                continue; // an older entry for an edge that changed
            }
            if !self.can_collapse(w, c.a, c.b, c.to) || self.shift(c.a, c.b, c.to) > self.max_shift
            {
                continue;
            }
            count -= self.collapse(w, c.a, c.b, c.to);
        }
        // Drop the dead triangles.
        let mut keep = 0;
        for t in 0..w.tris.len() {
            if self.alive[t] {
                w.tris[keep] = w.tris[t];
                w.colors[keep] = w.colors[t];
                keep += 1;
            }
        }
        w.tris.truncate(keep);
        w.colors.truncate(keep);
        for (i, p) in self.points.iter().enumerate() {
            w.points[i] = p.as_vec3();
        }
    }

    fn live_around(&self, p: u32) -> impl Iterator<Item = u32> + '_ {
        self.around[p as usize]
            .iter()
            .copied()
            .filter(|&t| self.alive[t as usize])
    }

    fn neighbours(&self, w: &Welded, p: u32) -> Vec<u32> {
        let mut n: Vec<u32> = self
            .live_around(p)
            .flat_map(|t| w.tris[t as usize])
            .filter(|&q| q != p)
            .collect();
        n.sort_unstable();
        n.dedup();
        n
    }

    /// The collapse must keep the surface in one sheet and not fold any
    /// triangle over.
    fn can_collapse(&self, w: &Welded, a: u32, b: u32, to: DVec3) -> bool {
        let shared_tris = self
            .live_around(a)
            .filter(|&t| w.tris[t as usize].contains(&b))
            .count();
        if shared_tris == 0 {
            return false;
        }
        // Never let a whole piece vanish (a lone leaf card or a loose panel):
        // that is what "Remove loose parts" is for, with a preview.
        let only_shared = self
            .live_around(a)
            .chain(self.live_around(b))
            .all(|t| w.tris[t as usize].contains(&a) && w.tris[t as usize].contains(&b));
        if only_shared {
            return false;
        }
        // Open edges stay where they are: a point on one only slides along it,
        // and an inner point may only join it where it stands.
        match (self.border[a as usize], self.border[b as usize]) {
            (true, true) if shared_tris != 1 => return false,
            (true, false) if to != self.points[a as usize] => return false,
            (false, true) if to != self.points[b as usize] => return false,
            _ => {}
        }
        let na = self.neighbours(w, a);
        let nb = self.neighbours(w, b);
        let common = na.iter().filter(|p| nb.binary_search(p).is_ok()).count();
        if common > shared_tris {
            return false;
        }
        for (moving, other) in [(a, b), (b, a)] {
            for t in self.live_around(moving) {
                let tri = w.tris[t as usize];
                if tri.contains(&other) {
                    continue;
                }
                let p = tri.map(|i| self.points[i as usize]);
                let before = (p[1] - p[0]).cross(p[2] - p[0]);
                let q = tri.map(|i| {
                    if i == moving {
                        to
                    } else {
                        self.points[i as usize]
                    }
                });
                let after = (q[1] - q[0]).cross(q[2] - q[0]);
                if after.dot(before) <= 0.2 * after.length() * before.length() {
                    return false;
                }
            }
        }
        true
    }

    /// How far, on average, moving `a` and `b` to `to` moves the surface.
    fn shift(&self, a: u32, b: u32, to: DVec3) -> f64 {
        let (mut q, n) = self.shape[a as usize];
        let (qb, nb) = self.shape[b as usize];
        q.add(&qb);
        (q.error(to).max(0.0) / (n + nb).max(1.0)).sqrt()
    }

    /// Join b into a at `to`. Returns how many triangles went.
    fn collapse(&mut self, w: &mut Welded, a: u32, b: u32, to: DVec3) -> usize {
        let mut removed = 0;
        let b_tris: Vec<u32> = self.live_around(b).collect();
        for t in b_tris {
            let tri = &mut w.tris[t as usize];
            if tri.contains(&a) {
                self.alive[t as usize] = false;
                removed += 1;
            } else {
                for i in tri.iter_mut() {
                    if *i == b {
                        *i = a;
                    }
                }
                self.around[a as usize].push(t);
            }
        }
        self.around[b as usize].clear();
        self.around[a as usize].retain(|&t| self.alive[t as usize]);
        self.points[a as usize] = to;
        let qb = self.quadrics[b as usize];
        self.quadrics[a as usize].add(&qb);
        let sb = self.shape[b as usize];
        let sa = &mut self.shape[a as usize];
        sa.0.add(&sb.0);
        sa.1 += sb.1;
        self.stamp[a as usize] += 1;
        self.stamp[b as usize] += 1;
        for n in self.neighbours(w, a) {
            self.push(a, n);
        }
        removed
    }
}

/// Smallest size of a mesh's box side, used to scale tolerances in tests.
#[cfg(test)]
fn extent(mesh: &MeshData) -> tf_core::glam::Vec3 {
    let (lo, hi) = mesh.bounds();
    hi - lo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MeshBuilder, builtin};
    use tf_core::glam::Vec3;

    fn sphere(detail: u32) -> MeshData {
        // A smooth ball made of many triangles.
        let mut b = MeshBuilder::new();
        let rings = detail;
        let sides = detail * 2;
        let at = |r: u32, s: u32| {
            let v = std::f32::consts::PI * r as f32 / rings as f32;
            let u = std::f32::consts::TAU * s as f32 / sides as f32;
            // Held up off the ground, like a model's crown.
            Vec3::new(v.sin() * u.cos(), v.cos() + 2.0, -v.sin() * u.sin())
        };
        for r in 0..rings {
            for s in 0..sides {
                let (p00, p01, p10, p11) = (at(r, s), at(r, s + 1), at(r + 1, s), at(r + 1, s + 1));
                if r > 0 {
                    b.triangle(p00, p10, p01, Vec3::ONE);
                }
                if r + 1 < rings {
                    b.triangle(p01, p10, p11, Vec3::ONE);
                }
            }
        }
        b.finish()
    }

    #[test]
    fn simplify_hits_the_target_and_keeps_the_shape() {
        let ball = sphere(24);
        let full = ball.triangle_count();
        let half = simplify(&ball, full / 2);
        assert!(
            half.triangle_count() <= full / 2 + 2,
            "{}",
            half.triangle_count()
        );
        assert!(half.triangle_count() >= full / 2 - 4);
        let tenth = simplify(&ball, full / 10);
        assert!(tenth.triangle_count() <= full / 10 + 2);
        // Still a ball: every point near radius 1, faces pointing out.
        let centre = Vec3::new(0.0, 2.0, 0.0);
        for v in &tenth.vertices {
            let p = Vec3::from(v.position) - centre;
            assert!((p.length() - 1.0).abs() < 0.15, "point at {}", p.length());
        }
        for tri in tenth.indices.chunks(3) {
            let p = [tri[0], tri[1], tri[2]]
                .map(|i| Vec3::from(tenth.vertices[i as usize].position) - centre);
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            assert!(n.dot(p[0] + p[1] + p[2]) > 0.0, "a face folded over");
        }
        let (a, b) = (extent(&ball), extent(&tenth));
        assert!((a - b).abs().max_element() < 0.15);
    }

    #[test]
    fn colours_and_base_survive() {
        for b in builtin::all() {
            let full = b.mesh.triangle_count();
            let low = simplify(&b.mesh, (full / 3).max(MIN_TRIANGLES));
            // Grass is single two-sided blades: nothing to take away, and
            // that is right (a lower level can't do better than one blade).
            if b.key != "grass_tuft" {
                assert!(
                    low.triangle_count() < full,
                    "{} did not get simpler",
                    b.name
                );
            }
            // Same colours as before (no new blends), and still standing on y = 0.
            let colours = |m: &MeshData| {
                let mut c: Vec<[u32; 3]> = m
                    .vertices
                    .iter()
                    .map(|v| v.color.map(f32::to_bits))
                    .collect();
                c.sort();
                c.dedup();
                c
            };
            let before = colours(&b.mesh);
            for c in colours(&low) {
                assert!(before.contains(&c), "{} got a new colour", b.name);
            }
            // Standing models keep their base on y = 0; sunk rocks still reach it.
            let (lo, hi) = low.bounds();
            if b.mesh.bounds().0.y.abs() < 1e-3 {
                assert!(
                    lo.y.abs() < 0.05 * (hi.y - lo.y) + 0.01,
                    "{} lifted off the ground",
                    b.name
                );
            } else {
                assert!(lo.y < 0.0, "{} lifted off the ground", b.name);
            }
            assert!(
                crate::topology::looks_flat(&low),
                "{} lost its flat look",
                b.name
            );
        }
    }

    #[test]
    fn open_edges_stay_in_place() {
        // A flat 10 x 10 grid: its square outline must not shrink.
        let mut b = MeshBuilder::new();
        for x in 0..10 {
            for z in 0..10 {
                let p = |dx: u32, dz: u32| Vec3::new((x + dx) as f32, 0.0, (z + dz) as f32);
                b.triangle(p(0, 0), p(0, 1), p(1, 0), Vec3::ONE);
                b.triangle(p(1, 0), p(0, 1), p(1, 1), Vec3::ONE);
            }
        }
        let low = simplify(&b.finish(), 20);
        let (lo, hi) = low.bounds();
        assert!(lo.distance(Vec3::ZERO) < 1e-3 && hi.distance(Vec3::new(10.0, 0.0, 10.0)) < 1e-3);
        let area: f32 = low
            .indices
            .chunks(3)
            .map(|t| {
                let p = [t[0], t[1], t[2]].map(|i| Vec3::from(low.vertices[i as usize].position));
                (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5
            })
            .sum();
        assert!((area - 100.0).abs() < 0.5, "area {area}");
    }

    #[test]
    fn levels_follow_the_settings() {
        let ball = sphere(20);
        let full = ball.triangle_count();
        let lods = build_lods(&ball, &LodSettings::default());
        assert_eq!(lods.len(), 3);
        assert_eq!(lods[0], ball);
        let counts: Vec<usize> = lods.iter().map(|m| m.triangle_count()).collect();
        assert!(
            counts[1] <= full * 45 / 100 + 2 && counts[1] > full / 3,
            "{counts:?}"
        );
        assert!(counts[2] <= full * 20 / 100 + 2, "{counts:?}");
        // A tiny model cannot go below the floor.
        let mut b = MeshBuilder::new();
        b.cone(Vec3::ZERO, 1.0, 1.0, 3, Vec3::ONE);
        let tiny = build_lods(&b.finish(), &LodSettings::preset(LodPreset::FarScenery));
        assert!(tiny.iter().all(|m| m.triangle_count() >= MIN_TRIANGLES));
    }

    #[test]
    fn tidy_puts_levels_in_order() {
        let mut s = LodSettings {
            preset: LodPreset::Custom,
            levels: vec![
                LodLevel {
                    keep_percent: 100.0,
                    until_screen_percent: 30.0,
                },
                LodLevel {
                    keep_percent: 120.0,
                    until_screen_percent: 50.0,
                },
            ],
        };
        s.tidy();
        assert!(s.levels[1].keep_percent < s.levels[0].keep_percent);
        assert!(s.levels[1].until_screen_percent < s.levels[0].until_screen_percent);
        assert_eq!(
            LodSettings::default().describe(),
            "3 levels: 100%, 45%, 20%"
        );
        let json = serde_json::to_string(&LodSettings::default()).unwrap();
        assert_eq!(
            serde_json::from_str::<LodSettings>(&json).unwrap(),
            LodSettings::default()
        );
    }
    #[test]
    fn a_box_keeps_its_corners() {
        // Six sides of two triangles each: no edge can go without caving the
        // box in, so every level keeps all twelve triangles.
        let mut b = MeshBuilder::new();
        let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let grey = Vec3::splat(0.5);
        let quads = [
            [c(0., 0., 0.), c(0., 0., 1.), c(0., 1., 1.), c(0., 1., 0.)],
            [c(1., 0., 0.), c(1., 1., 0.), c(1., 1., 1.), c(1., 0., 1.)],
            [c(0., 0., 0.), c(1., 0., 0.), c(1., 0., 1.), c(0., 0., 1.)],
            [c(0., 1., 0.), c(0., 1., 1.), c(1., 1., 1.), c(1., 1., 0.)],
            [c(0., 0., 0.), c(0., 1., 0.), c(1., 1., 0.), c(1., 0., 0.)],
            [c(0., 0., 1.), c(1., 0., 1.), c(1., 1., 1.), c(0., 1., 1.)],
        ];
        for [p, q, r, s] in quads {
            b.triangle(p, q, r, grey);
            b.triangle(p, r, s, grey);
        }
        let cube = b.finish();
        for level in build_lods(&cube, &LodSettings::preset(LodPreset::FarScenery)) {
            assert_eq!(level.triangle_count(), 12);
            let (lo, hi) = level.bounds();
            assert!(lo.abs_diff_eq(Vec3::ZERO, 1e-5) && hi.abs_diff_eq(Vec3::ONE, 1e-5));
        }
    }
}
