//! Values worked out for the whole terrain that rules read: wetness (where
//! rain water gathers) and distance from water. One value per heightmap
//! point.

use tf_terrain::{ChunkGrid, Heightmap};
use tf_water::{WaterDoc, WaterShape, flood_lake};

/// Upstream area, in square metres, that counts as fully wet (100%).
pub const FULL_WET_AREA: f32 = 20_000.0;
/// Distances from water are worked out up to this far, metres.
pub const MAX_WATER_DISTANCE: f32 = 1000.0;
/// A chunk is re-run when its wetness moved more than this (percent) ...
pub const WETNESS_CHANGE: f32 = 2.0;
/// ... or its distance from water more than this (metres).
pub const WATER_CHANGE: f32 = 0.25;

/// Wetness and distance from water at every heightmap point.
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    width: usize,
    depth: usize,
    spacing: f32,
    /// 0 to 100%.
    wetness: Vec<f32>,
    /// Metres to the nearest lake or river, capped at
    /// [`MAX_WATER_DISTANCE`].
    water: Vec<f32>,
}

impl Fields {
    /// Work both out for this ground and water.
    pub fn build(hm: &Heightmap, water: &WaterDoc) -> Self {
        Self {
            width: hm.width(),
            depth: hm.depth(),
            spacing: hm.spacing(),
            wetness: wetness(hm),
            water: water_distance(hm, water),
        }
    }

    /// True when these fields were worked out for a terrain of this size.
    pub fn fits(&self, hm: &Heightmap) -> bool {
        self.width == hm.width() && self.depth == hm.depth() && self.spacing == hm.spacing()
    }

    /// Wetness at a grid point, 0 to 100%.
    pub fn wetness_point(&self, x: usize, z: usize) -> f32 {
        self.wetness[z * self.width + x]
    }

    /// Distance from water at a grid point, metres.
    pub fn water_point(&self, x: usize, z: usize) -> f32 {
        self.water[z * self.width + x]
    }

    /// Wetness at a world position, blended between points.
    pub fn wetness_at(&self, x: f32, z: f32) -> f32 {
        self.blend(&self.wetness, x, z)
    }

    /// Distance from water at a world position, blended between points.
    pub fn water_at(&self, x: f32, z: f32) -> f32 {
        self.blend(&self.water, x, z)
    }

    fn blend(&self, v: &[f32], x: f32, z: f32) -> f32 {
        let gx = (x / self.spacing).clamp(0.0, (self.width - 1) as f32);
        let gz = (z / self.spacing).clamp(0.0, (self.depth - 1) as f32);
        let (x0, z0) = (gx.floor() as usize, gz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(self.width - 1), (z0 + 1).min(self.depth - 1));
        let (tx, tz) = (gx - x0 as f32, gz - z0 as f32);
        let at = |x: usize, z: usize| v[z * self.width + x];
        let a = at(x0, z0) + (at(x1, z0) - at(x0, z0)) * tx;
        let b = at(x0, z1) + (at(x1, z1) - at(x0, z1)) * tx;
        a + (b - a) * tz
    }

    /// Chunks where wetness or distance from water moved enough that the
    /// rules there should run again. Ascending. Every chunk when the sizes
    /// differ.
    pub fn changed_chunks(&self, newer: &Fields) -> Vec<usize> {
        let grid = ChunkGrid::new(newer.width, newer.depth);
        if self.width != newer.width || self.depth != newer.depth {
            return (0..grid.count()).collect();
        }
        (0..grid.count())
            .filter(|&i| {
                let (x0, z0, x1, z1) = grid.owned(i);
                (z0..=z1).any(|z| {
                    (x0..=x1).any(|x| {
                        let k = z * self.width + x;
                        (self.wetness[k] - newer.wetness[k]).abs() > WETNESS_CHANGE
                            || (self.water[k] - newer.water[k]).abs() > WATER_CHANGE
                    })
                })
            })
            .collect()
    }
}

/// How much rain runs to each point: every point sends its own area plus
/// what it received to its lowest neighbour (steepest way down), highest
/// points first. Scaled with a logarithm so stream lines and valley floors
/// read 100% and ridges 0%, then softened over the 8 neighbours.
fn wetness(hm: &Heightmap) -> Vec<f32> {
    let (w, d) = (hm.width(), hm.depth());
    let n = w * d;
    let h = hm.heights();
    let cell = hm.spacing() * hm.spacing();
    let mut order: Vec<u32> = (0..n as u32).collect();
    // Highest first; ties by index so the result never changes.
    order.sort_unstable_by(|&a, &b| {
        h[b as usize]
            .total_cmp(&h[a as usize])
            .then_with(|| a.cmp(&b))
    });
    let mut area = vec![cell; n];
    for &i in &order {
        let i = i as usize;
        let (x, z) = (i % w, i / w);
        let mut best = None;
        let mut best_drop = 0.0;
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                if nx < 0 || nz < 0 || nx >= w as i32 || nz >= d as i32 {
                    continue;
                }
                let j = nz as usize * w + nx as usize;
                let dist = if dx != 0 && dz != 0 {
                    std::f32::consts::SQRT_2
                } else {
                    1.0
                };
                let drop = (h[i] - h[j]) / dist;
                if drop > best_drop {
                    best_drop = drop;
                    best = Some(j);
                }
            }
        }
        if let Some(j) = best {
            area[j] += area[i];
        }
    }
    let full = (1.0 + FULL_WET_AREA).ln();
    let scaled: Vec<f32> = area
        .iter()
        .map(|&a| ((1.0 + a - cell).max(1.0).ln() / full * 100.0).min(100.0))
        .collect();
    // Soften: each point takes the most of itself and the 3x3 average, so
    // a one-point stream line still shows but fades out to the sides.
    let mut out = scaled.clone();
    for z in 0..d {
        for x in 0..w {
            let (mut sum, mut count) = (0.0, 0.0);
            for nz in z.saturating_sub(1)..=(z + 1).min(d - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    sum += scaled[nz * w + nx];
                    count += 1.0;
                }
            }
            let avg = sum / count;
            out[z * w + x] = scaled[z * w + x].max(avg);
        }
    }
    out
}

/// Metres from each point to the nearest point under a lake or a river.
fn water_distance(hm: &Heightmap, water: &WaterDoc) -> Vec<f32> {
    let (w, d) = (hm.width(), hm.depth());
    let s = hm.spacing();
    let mut wet = vec![false; w * d];
    for body in &water.bodies {
        match &body.shape {
            WaterShape::Lake(lake) => {
                if let Ok(shape) = flood_lake(hm, lake) {
                    for (k, &is) in shape.wet.iter().enumerate() {
                        wet[k] |= is;
                    }
                }
            }
            WaterShape::River(river) => {
                for p in river.path(s * 0.5) {
                    let r = (p.width * 0.5).max(s * 0.5);
                    let lo = ((p.position - r) / s).floor();
                    let hi = ((p.position + r) / s).ceil();
                    for z in lo.y.max(0.0) as usize..=(hi.y.max(0.0) as usize).min(d - 1) {
                        for x in lo.x.max(0.0) as usize..=(hi.x.max(0.0) as usize).min(w - 1) {
                            let q = tf_core::glam::Vec2::new(x as f32 * s, z as f32 * s);
                            if q.distance(p.position) <= r {
                                wet[z * w + x] = true;
                            }
                        }
                    }
                }
            }
        }
    }
    if !wet.iter().any(|&b| b) {
        return vec![MAX_WATER_DISTANCE; w * d];
    }
    // Exact distance in grid points, squared (Felzenszwalb and Huttenlocher):
    // first along each row, then along each column.
    let far = 1e20f64;
    let mut f: Vec<f64> = wet.iter().map(|&b| if b { 0.0 } else { far }).collect();
    let mut line = Vec::new();
    let mut out = Vec::new();
    for z in 0..d {
        line.clear();
        line.extend_from_slice(&f[z * w..(z + 1) * w]);
        edt_1d(&line, &mut out);
        f[z * w..(z + 1) * w].copy_from_slice(&out);
    }
    for x in 0..w {
        line.clear();
        line.extend((0..d).map(|z| f[z * w + x]));
        edt_1d(&line, &mut out);
        for z in 0..d {
            f[z * w + x] = out[z];
        }
    }
    f.iter()
        .map(|&v| ((v.sqrt() as f32) * s).min(MAX_WATER_DISTANCE))
        .collect()
}

/// Squared distance transform of one line (lower envelope of parabolas).
fn edt_1d(f: &[f64], out: &mut Vec<f64>) {
    let n = f.len();
    out.clear();
    out.resize(n, 0.0);
    let mut v = vec![0usize; n];
    let mut z = vec![0f64; n + 1];
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let meet = |p: usize, q: usize| {
        ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * (q - p) as f64)
    };
    for q in 1..n {
        // z[0] is minus infinity, so this stops at k = 0 at the latest.
        let mut s = meet(v[k], q);
        while s <= z[k] {
            k -= 1;
            s = meet(v[k], q);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, o) in out.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        let dq = q as f64 - p as f64;
        *o = dq * dq + f[p];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::glam::Vec2;
    use tf_water::{Lake, WaterLook};

    /// A V-shaped valley along z, lowest at x = 32.
    fn valley() -> Heightmap {
        let mut hm = Heightmap::flat(65, 65, 1.0);
        for z in 0..65 {
            for x in 0..65 {
                let across = (x as f32 - 32.0).abs();
                hm.set(x, z, across * 0.5 + (64 - z) as f32 * 0.1);
            }
        }
        hm
    }

    #[test]
    fn a_valley_floor_is_wetter_than_a_ridge() {
        let f = Fields::build(&valley(), &WaterDoc::default());
        let floor = f.wetness_point(32, 60);
        let ridge = f.wetness_point(0, 30);
        assert!(floor > 60.0, "floor {floor}");
        assert!(ridge < 20.0, "ridge {ridge}");
        assert!(floor > ridge);
    }

    #[test]
    fn wetness_is_the_same_every_time() {
        let hm = valley();
        assert_eq!(wetness(&hm), wetness(&hm));
    }

    #[test]
    fn distance_from_water_is_zero_in_a_lake_and_grows_away_from_it() {
        let mut hm = Heightmap::flat(65, 65, 1.0);
        for z in 0..65 {
            for x in 0..65 {
                let r = Vec2::new(x as f32 - 32.0, z as f32 - 32.0).length();
                hm.set(x, z, r * 0.2);
            }
        }
        let mut water = WaterDoc::default();
        water.add(
            WaterShape::Lake(Lake {
                level: 1.0,
                seed: Vec2::new(32.0, 32.0),
            }),
            WaterLook::default(),
        );
        let f = Fields::build(&hm, &water);
        assert_eq!(f.water_point(32, 32), 0.0);
        // Ground is below the 1 m level out to radius 5, so the last wet
        // points on the z axis are 4 m out.
        let near = f.water_point(32, 40);
        let far = f.water_point(32, 60);
        assert!((near - 4.0).abs() < 0.01, "near {near}");
        // Exact, not an estimate.
        assert!((far - 24.0).abs() < 0.01, "far {far}");
    }

    #[test]
    fn no_water_means_far_from_water_everywhere() {
        let f = Fields::build(&valley(), &WaterDoc::default());
        assert_eq!(f.water_point(10, 10), MAX_WATER_DISTANCE);
    }

    #[test]
    fn edt_matches_brute_force() {
        let f = [1e20, 0.0, 1e20, 1e20, 1e20, 0.0, 1e20, 1e20];
        let mut out = Vec::new();
        edt_1d(&f, &mut out);
        assert_eq!(out, vec![1.0, 0.0, 1.0, 4.0, 1.0, 0.0, 1.0, 4.0]);
    }

    #[test]
    fn only_chunks_whose_fields_moved_are_listed() {
        let mut hm = Heightmap::flat(129, 129, 1.0);
        let a = Fields::build(&hm, &WaterDoc::default());
        // A deep pit in one corner moves wetness only around it.
        for z in 0..8 {
            for x in 0..8 {
                hm.set(x, z, -5.0);
            }
        }
        let b = Fields::build(&hm, &WaterDoc::default());
        let changed = a.changed_chunks(&b);
        assert!(changed.contains(&0), "{changed:?}");
        assert!(!changed.contains(&3), "{changed:?}");
    }
}
