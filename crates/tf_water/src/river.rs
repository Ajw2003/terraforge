//! Rivers: a smooth line through clicked points, with a width, whose
//! surface only ever goes downhill from the first point to the last.

use serde::{Deserialize, Serialize};
use tf_core::glam::Vec2;
use tf_terrain::Heightmap;

/// How far the water sits below the lowest ground along the river, metres.
const BANK: f32 = 0.15;
/// Height of the little bank raised beside the water where the ground is
/// lower than the river, metres.
const LEVEE: f32 = 0.12;
/// How far that raised bank reaches past the water's edge, metres.
const LEVEE_REACH: f32 = 1.5;
/// Steepness of dug banks: metres up per metre out.
const BANK_SLOPE: f32 = 1.0;

/// One clicked point on a river.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RiverPoint {
    /// World (x, z).
    pub position: Vec2,
    /// Width of the water here, metres.
    pub width: f32,
    /// Height of the water surface here, metres. Set by [`River::fit`].
    pub surface: f32,
}

/// A river flows from its first point to its last.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct River {
    pub points: Vec<RiverPoint>,
    /// Depth of the bed below the surface in the middle, metres.
    pub depth: f32,
}

/// A point along the smooth river line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathSample {
    pub position: Vec2,
    /// Unit direction of flow.
    pub dir: Vec2,
    pub width: f32,
    pub surface: f32,
    /// Distance from the start along the river, metres.
    pub distance: f32,
}

impl River {
    /// A river through `points` (x, z), all `width` wide, with surface
    /// heights that fit the terrain: below the ground all along, and never
    /// rising downstream.
    pub fn fit(points: &[Vec2], width: f32, depth: f32, hm: &Heightmap) -> River {
        let mut river = River {
            points: points
                .iter()
                .map(|&position| RiverPoint {
                    position,
                    width,
                    surface: 0.0,
                })
                .collect(),
            depth,
        };
        river.refit(hm);
        river
    }

    /// Work out the surface heights again from the terrain.
    pub fn refit(&mut self, hm: &Heightmap) {
        let n = self.points.len();
        if n == 0 {
            return;
        }
        // Lowest ground on each stretch between two points.
        let step = hm.spacing().min(1.0) * 0.5;
        let stretch_low: Vec<f32> = (0..n.saturating_sub(1))
            .map(|i| {
                let samples = self.stretch(i, step);
                samples
                    .iter()
                    .map(|p| hm.sample(p.x, p.y))
                    .fold(f32::MAX, f32::min)
            })
            .collect();
        let mut prev = f32::MAX;
        for i in 0..n {
            let here = hm.sample(self.points[i].position.x, self.points[i].position.y);
            let before = if i > 0 { stretch_low[i - 1] } else { here };
            let after = stretch_low.get(i).copied().unwrap_or(here);
            let s = (here.min(before).min(after) - BANK).min(prev);
            self.points[i].surface = s;
            prev = s;
        }
    }

    /// Total length along the smooth line, metres.
    pub fn length(&self) -> f32 {
        self.path(1.0).last().map_or(0.0, |s| s.distance)
    }

    /// Points along the stretch from point `i` to point `i + 1`, about
    /// `step` metres apart, including both ends.
    fn stretch(&self, i: usize, step: f32) -> Vec<Vec2> {
        let p = |j: isize| {
            let j = j.clamp(0, self.points.len() as isize - 1) as usize;
            self.points[j].position
        };
        let i = i as isize;
        let (p0, p1, p2, p3) = (p(i - 1), p(i), p(i + 1), p(i + 2));
        let n = ((p2 - p1).length() / step).ceil().max(1.0) as usize;
        (0..=n)
            .map(|k| catmull_rom(p0, p1, p2, p3, k as f32 / n as f32))
            .collect()
    }

    /// The smooth river line, sampled about `step` metres apart.
    /// Empty for fewer than two points.
    pub fn path(&self, step: f32) -> Vec<PathSample> {
        let mut out: Vec<PathSample> = Vec::new();
        for i in 0..self.points.len().saturating_sub(1) {
            let (a, b) = (self.points[i], self.points[i + 1]);
            let pts = self.stretch(i, step.max(0.05));
            let n = pts.len() - 1;
            for (k, &pos) in pts.iter().enumerate() {
                if k == 0 && i > 0 {
                    continue; // same as the last point of the stretch before
                }
                let t = k as f32 / n as f32;
                let distance = out
                    .last()
                    .map_or(0.0, |s| s.distance + s.position.distance(pos));
                out.push(PathSample {
                    position: pos,
                    dir: Vec2::ZERO,
                    width: a.width + (b.width - a.width) * t,
                    surface: a.surface + (b.surface - a.surface) * t,
                    distance,
                });
            }
        }
        // Direction from the neighbours on each side.
        let n = out.len();
        for i in 0..n {
            let a = out[i.saturating_sub(1)].position;
            let b = out[(i + 1).min(n - 1)].position;
            out[i].dir = (b - a).normalize_or(Vec2::X);
        }
        out
    }

    /// Dig the river's bed into the terrain and raise a low bank where the
    /// ground beside the water is lower than the river. Only touches points
    /// near the river. Returns the grid points it may have changed,
    /// (x0, z0, x1, z1) inclusive, or `None` when nothing changed.
    pub fn carve(&self, hm: &mut Heightmap) -> Option<(usize, usize, usize, usize)> {
        let path = self.path(hm.spacing().min(1.0) * 0.5);
        if path.len() < 2 {
            return None;
        }
        let (w, d, s) = (hm.width(), hm.depth(), hm.spacing());
        // Lowest allowed height per point (None = untouched), and raised
        // bank height per point.
        let mut cut: Vec<Option<f32>> = vec![None; w * d];
        let mut bank: Vec<f32> = vec![f32::MIN; w * d];
        let mut wet = vec![false; w * d];
        let mut touched = (usize::MAX, usize::MAX, 0usize, 0usize);
        for seg in path.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let half = a.width.max(b.width) * 0.5;
            let reach = half + (2.0 * half).max(8.0);
            let lo = a.position.min(b.position) - Vec2::splat(reach);
            let hi = a.position.max(b.position) + Vec2::splat(reach);
            let x0 = (lo.x / s).floor().max(0.0) as usize;
            let z0 = (lo.y / s).floor().max(0.0) as usize;
            let x1 = ((hi.x / s).ceil().max(0.0) as usize).min(w - 1);
            let z1 = ((hi.y / s).ceil().max(0.0) as usize).min(d - 1);
            if x0 > x1 || z0 > z1 {
                continue;
            }
            let ab = b.position - a.position;
            let len2 = ab.length_squared().max(1e-9);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let p = Vec2::new(x as f32 * s, z as f32 * s);
                    let t = ((p - a.position).dot(ab) / len2).clamp(0.0, 1.0);
                    let dist = p.distance(a.position + ab * t);
                    if dist > reach {
                        continue;
                    }
                    let half = (a.width + (b.width - a.width) * t) * 0.5;
                    let surface = a.surface + (b.surface - a.surface) * t;
                    let target = if dist < half {
                        let u = dist / half.max(1e-3);
                        surface - self.depth * (1.0 - u * u)
                    } else {
                        surface + (dist - half) * BANK_SLOPE
                    };
                    let i = z * w + x;
                    cut[i] = Some(cut[i].map_or(target, |c| c.min(target)));
                    wet[i] |= dist < half;
                    if dist >= half && dist < half + LEVEE_REACH {
                        let raise = surface + LEVEE * (1.0 - (dist - half) / LEVEE_REACH);
                        bank[i] = bank[i].max(raise);
                    }
                    touched = (
                        touched.0.min(x),
                        touched.1.min(z),
                        touched.2.max(x),
                        touched.3.max(z),
                    );
                }
            }
        }
        if touched.0 == usize::MAX {
            return None;
        }
        for z in touched.1..=touched.3 {
            for x in touched.0..=touched.2 {
                let i = z * w + x;
                let Some(c) = cut[i] else { continue };
                let mut h = hm.get(x, z).min(c);
                // Raise a bank only outside every part of the water.
                if !wet[i] && bank[i] > h {
                    h = bank[i];
                }
                hm.set(x, z, h);
            }
        }
        Some(touched)
    }
}

fn catmull_rom(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slope falling 0.1 m per metre toward +X, with a 2 m bump at x = 30.
    fn slope() -> Heightmap {
        let mut hm = Heightmap::flat(61, 21, 1.0);
        for z in 0..21 {
            for x in 0..61 {
                let bump = (2.0 - (x as f32 - 30.0).abs()).max(0.0);
                hm.set(x, z, 10.0 - x as f32 * 0.1 + bump);
            }
        }
        hm
    }

    fn line() -> Vec<Vec2> {
        vec![
            Vec2::new(5.0, 10.0),
            Vec2::new(20.0, 11.0),
            Vec2::new(40.0, 9.0),
            Vec2::new(55.0, 10.0),
        ]
    }

    #[test]
    fn surface_never_rises_downstream_and_stays_under_ground() {
        let hm = slope();
        let river = River::fit(&line(), 4.0, 1.0, &hm);
        let path = river.path(0.5);
        assert!(path.len() > 50);
        for w in path.windows(2) {
            assert!(w[1].surface <= w[0].surface + 1e-5);
            assert!(w[1].distance > w[0].distance);
        }
        for p in &path {
            let ground = hm.sample(p.position.x, p.position.y);
            assert!(p.surface <= ground + 1e-4, "water above ground at {p:?}");
        }
        assert!((river.length() - 50.0).abs() < 2.0, "{}", river.length());
    }

    #[test]
    fn path_passes_through_every_point() {
        let hm = slope();
        let river = River::fit(&line(), 4.0, 1.0, &hm);
        let path = river.path(0.5);
        for p in &river.points {
            assert!(
                path.iter().any(|s| s.position.distance(p.position) < 1e-4),
                "{p:?}"
            );
        }
        assert!(path[0].dir.x > 0.9);
    }

    #[test]
    fn carving_digs_a_bed_and_leaves_far_ground_alone() {
        let mut hm = slope();
        let before = hm.clone();
        let river = River::fit(&line(), 4.0, 1.0, &hm);
        let area = river.carve(&mut hm).expect("something changed");
        let mid = river.path(0.5)[40];
        let (x, z) = hm.nearest_point(mid.position.x, mid.position.y);
        let bed = hm.get(x, z);
        assert!(bed < mid.surface - 0.5, "bed {bed} surface {}", mid.surface);
        assert!(bed < before.get(x, z));
        // Corners far from the river are untouched.
        assert_eq!(hm.get(0, 0), before.get(0, 0));
        assert_eq!(hm.get(60, 20), before.get(60, 20));
        assert!(area.0 <= x && area.2 >= x);
        // The bump the river crosses is cut through.
        let (bx, bz) = hm.nearest_point(30.0, 10.0);
        assert!(hm.get(bx, bz) < before.get(bx, bz) - 1.0);
    }

    #[test]
    fn a_single_point_is_not_a_river() {
        let mut hm = slope();
        let river = River::fit(&[Vec2::new(5.0, 5.0)], 4.0, 1.0, &hm);
        assert!(river.path(1.0).is_empty());
        assert_eq!(river.carve(&mut hm), None);
        assert_eq!(river.length(), 0.0);
    }
}
