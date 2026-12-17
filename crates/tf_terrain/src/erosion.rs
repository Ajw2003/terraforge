//! Erosion: wearing the ground down the way nature does.
//!
//! Two kinds, used together by the Erode brush and the "Erode whole
//! terrain" action:
//!
//! - **Slope crumbling** (often called thermal erosion): where the ground is
//!   steeper than a set angle, some soil slides down to the lower neighbour.
//!   It softens cliffs and builds up slopes at their foot.
//! - **Water erosion** (often called hydraulic erosion): imaginary rain
//!   drops run downhill, pick up soil where they speed up and drop it where
//!   they slow down. It cuts small channels and leaves fans of soil.
//!
//! Everything here is plain CPU code with a fixed seed, so the same input
//! always gives the same result.

use crate::Heightmap;
use tf_core::glam::Vec2;

/// Settings for water erosion. The defaults suit 1 m grid spacing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterErosion {
    /// How many rain drops to run.
    pub drops: usize,
    /// Steps each drop may take before it dries up.
    pub lifetime: usize,
    /// How much a drop keeps its old direction (0..1). Higher = straighter channels.
    pub inertia: f32,
    /// How much soil a drop can carry, relative to its speed and water.
    pub capacity: f32,
    /// How fast a drop picks soil up (0..1).
    pub erode_rate: f32,
    /// How fast a drop drops soil it cannot carry (0..1).
    pub deposit_rate: f32,
    /// Water lost per step (0..1).
    pub evaporation: f32,
    /// The same seed always gives the same result.
    pub seed: u32,
}

impl Default for WaterErosion {
    fn default() -> Self {
        Self {
            drops: 20_000,
            lifetime: 40,
            inertia: 0.1,
            capacity: 4.0,
            erode_rate: 0.3,
            deposit_rate: 0.3,
            evaporation: 0.02,
            seed: 1,
        }
    }
}

impl WaterErosion {
    /// A sensible number of drops for the whole of `hm`: about one drop per
    /// two grid points, scaled by `amount` (1 = normal).
    pub fn for_terrain(hm: &Heightmap, amount: f32, seed: u32) -> Self {
        let points = (hm.width() * hm.depth()) as f32;
        Self {
            drops: (points * 0.5 * amount.max(0.0)) as usize,
            seed,
            ..Default::default()
        }
    }
}

/// Run water erosion over the whole terrain.
pub fn erode_with_water(hm: &mut Heightmap, settings: &WaterErosion) {
    let size = hm.size();
    let mut rng = Rng::new(settings.seed);
    for _ in 0..settings.drops {
        let start = Vec2::new(rng.next() * size.x, rng.next() * size.y);
        run_drop(hm, start, settings, |_| 1.0);
    }
}

/// Run `drops` rain drops that start inside a circle. Their effect is
/// scaled by `weight(world_xz)`, so nothing changes where the weight is 0.
pub(crate) fn erode_with_water_in_circle(
    hm: &mut Heightmap,
    center: Vec2,
    radius: f32,
    drops: usize,
    seed: u32,
    weight: impl Fn(Vec2) -> f32,
) {
    let settings = WaterErosion {
        drops,
        seed,
        lifetime: 30,
        ..Default::default()
    };
    let mut rng = Rng::new(seed);
    for _ in 0..drops {
        // Uniform point in the circle.
        let r = radius * rng.next().sqrt();
        let a = rng.next() * std::f32::consts::TAU;
        let start = center + Vec2::new(a.cos(), a.sin()) * r;
        run_drop(hm, start, &settings, &weight);
    }
}

/// Let soil on slopes steeper than `max_slope` (rise per metre) slide to
/// lower neighbours. `rate` (0..1) is how much of the extra steepness is
/// removed in one pass, scaled per point by `weight(x, z)`.
pub(crate) fn crumble_slopes(
    hm: &mut Heightmap,
    (x0, z0, x1, z1): (usize, usize, usize, usize),
    max_slope: f32,
    rate: f32,
    weight: impl Fn(usize, usize) -> f32,
) -> bool {
    let before = hm.clone();
    let s = hm.spacing();
    let limit = max_slope * s;
    let mut changed = false;
    // Four neighbours keep it simple and symmetric.
    const NB: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    for z in z0..=z1 {
        for x in x0..=x1 {
            let w = weight(x, z) * rate;
            if w <= 0.0 {
                continue;
            }
            let h = before.get(x, z);
            for (dx, dz) in NB {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                if nx < 0 || nz < 0 || nx as usize >= hm.width() || nz as usize >= hm.depth() {
                    continue;
                }
                let (nx, nz) = (nx as usize, nz as usize);
                let drop = h - before.get(nx, nz);
                if drop > limit {
                    // Move a share of the extra height downhill. A quarter per
                    // neighbour so a point never gives away more than it has.
                    let moved = (drop - limit) * 0.5 * w.min(1.0) * 0.25;
                    hm.set(x, z, hm.get(x, z) - moved);
                    hm.set(nx, nz, hm.get(nx, nz) + moved);
                    changed = true;
                }
            }
        }
    }
    changed
}

fn run_drop(hm: &mut Heightmap, start: Vec2, p: &WaterErosion, weight: impl Fn(Vec2) -> f32) {
    let s = hm.spacing();
    let max = Vec2::new((hm.width() - 1) as f32, (hm.depth() - 1) as f32);
    // Work in grid units.
    let mut pos = start / s;
    let mut dir = Vec2::ZERO;
    let mut speed = 1.0f32;
    let mut water = 1.0f32;
    let mut sediment = 0.0f32;

    for _ in 0..p.lifetime {
        if pos.x < 0.0 || pos.y < 0.0 || pos.x >= max.x || pos.y >= max.y {
            return;
        }
        let (h, grad) = height_and_gradient(hm, pos);
        dir = dir * p.inertia - grad * (1.0 - p.inertia);
        let len = dir.length();
        if len < 1e-6 {
            return; // on a flat spot: the drop stops here
        }
        dir /= len;
        let old = pos;
        pos += dir;
        if pos.x < 0.0 || pos.y < 0.0 || pos.x >= max.x || pos.y >= max.y {
            return;
        }
        let (new_h, _) = height_and_gradient(hm, pos);
        let dh = new_h - h;
        let w = weight(old * s);

        let capacity = (-dh).max(0.01) * speed * water * p.capacity;
        if sediment > capacity || dh > 0.0 {
            // Going uphill: fill the dip. Otherwise drop the extra.
            let amount = if dh > 0.0 {
                dh.min(sediment)
            } else {
                (sediment - capacity) * p.deposit_rate
            };
            sediment -= amount;
            add_bilinear(hm, old, amount * w);
        } else {
            // Pick up soil, but never dig deeper than the step down.
            let amount = ((capacity - sediment) * p.erode_rate).min(-dh);
            sediment += amount;
            add_bilinear(hm, old, -amount * w);
        }
        speed = (speed * speed + dh.abs() / s).sqrt().min(8.0);
        water *= 1.0 - p.evaporation;
    }
}

/// Height and downhill slope (per grid cell) at a grid position.
fn height_and_gradient(hm: &Heightmap, pos: Vec2) -> (f32, Vec2) {
    let (x, z) = (pos.x as usize, pos.y as usize);
    let (tx, tz) = (pos.x - x as f32, pos.y - z as f32);
    let x1 = (x + 1).min(hm.width() - 1);
    let z1 = (z + 1).min(hm.depth() - 1);
    let (a, b, c, d) = (hm.get(x, z), hm.get(x1, z), hm.get(x, z1), hm.get(x1, z1));
    let gx = (b - a) * (1.0 - tz) + (d - c) * tz;
    let gz = (c - a) * (1.0 - tx) + (d - b) * tx;
    let h = a * (1.0 - tx) * (1.0 - tz) + b * tx * (1.0 - tz) + c * (1.0 - tx) * tz + d * tx * tz;
    (h, Vec2::new(gx, gz))
}

fn add_bilinear(hm: &mut Heightmap, pos: Vec2, amount: f32) {
    if amount == 0.0 {
        return;
    }
    let (x, z) = (pos.x as usize, pos.y as usize);
    let (tx, tz) = (pos.x - x as f32, pos.y - z as f32);
    let x1 = (x + 1).min(hm.width() - 1);
    let z1 = (z + 1).min(hm.depth() - 1);
    for (px, pz, w) in [
        (x, z, (1.0 - tx) * (1.0 - tz)),
        (x1, z, tx * (1.0 - tz)),
        (x, z1, (1.0 - tx) * tz),
        (x1, z1, tx * tz),
    ] {
        hm.set(px, pz, hm.get(px, pz) + amount * w);
    }
}

/// Small fast random numbers. Not for security, only for repeatable effects.
pub(crate) struct Rng(u32);

impl Rng {
    pub(crate) fn new(seed: u32) -> Self {
        Self(seed ^ 0x9e37_79b9 | 1)
    }

    /// A number in 0..1.
    pub(crate) fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::add_hills;

    fn hills() -> Heightmap {
        let mut hm = Heightmap::flat(65, 65, 1.0);
        add_hills(&mut hm, 3, 20.0);
        hm
    }

    fn total(hm: &Heightmap) -> f64 {
        hm.heights().iter().map(|&h| h as f64).sum()
    }

    #[test]
    fn crumbling_keeps_soil_and_softens_a_cliff() {
        let mut hm = Heightmap::flat(9, 9, 1.0);
        for z in 0..9 {
            for x in 5..9 {
                hm.set(x, z, 10.0);
            }
        }
        let before = total(&hm);
        let all = (0, 0, 8, 8);
        for _ in 0..50 {
            crumble_slopes(&mut hm, all, 1.0, 1.0, |_, _| 1.0);
        }
        assert!((total(&hm) - before).abs() < 1e-2, "soil is only moved");
        let step = hm.get(5, 4) - hm.get(4, 4);
        assert!(step < 10.0 && step > 0.0, "cliff should soften: {step}");
    }

    #[test]
    fn crumbling_leaves_gentle_slopes_alone() {
        let mut hm = Heightmap::flat(5, 5, 1.0);
        for z in 0..5 {
            for x in 0..5 {
                hm.set(x, z, x as f32 * 0.5);
            }
        }
        let before = hm.clone();
        assert!(!crumble_slopes(&mut hm, (0, 0, 4, 4), 1.0, 1.0, |_, _| 1.0));
        assert_eq!(hm, before);
    }

    #[test]
    fn water_erosion_is_repeatable_and_changes_hills() {
        let mut a = hills();
        let mut b = a.clone();
        let orig = a.clone();
        let s = WaterErosion {
            drops: 2000,
            ..Default::default()
        };
        erode_with_water(&mut a, &s);
        erode_with_water(&mut b, &s);
        assert_eq!(a, b);
        assert_ne!(a, orig);
        assert!(a.heights().iter().all(|h| h.is_finite()));
        // Soil is moved, not created: the total should not grow.
        assert!(total(&a) <= total(&orig) + 1.0);
    }

    #[test]
    fn water_in_circle_only_changes_where_weight_is_set() {
        let mut hm = hills();
        let orig = hm.clone();
        let center = Vec2::new(32.0, 32.0);
        erode_with_water_in_circle(&mut hm, center, 8.0, 500, 9, |p| {
            if p.distance(center) < 8.0 { 1.0 } else { 0.0 }
        });
        assert_ne!(hm, orig);
        // Far corner untouched.
        assert_eq!(hm.get(2, 2), orig.get(2, 2));
        assert_eq!(hm.get(62, 62), orig.get(62, 62));
    }

    #[test]
    fn rng_stays_in_range() {
        let mut r = Rng::new(0);
        for _ in 0..1000 {
            let v = r.next();
            assert!((0.0..1.0).contains(&v));
        }
    }
}
