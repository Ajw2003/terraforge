//! Erosion: wearing the ground down the way nature does.
//!
//! Used by the Erode brush and the "Erode whole terrain" action:
//!
//! - **Slope crumbling** (often called thermal erosion): where the ground is
//!   steeper than a set angle, some soil slides down to the lower neighbour.
//!   It softens cliffs and builds up slopes at their foot.
//! - **Water erosion** (often called hydraulic erosion): imaginary rain
//!   drops run downhill, pick up soil where they speed up and drop it where
//!   they slow down. Each drop digs over a small circle ("channel width"),
//!   not a single point, so it cuts smooth channels instead of needle holes.
//! - **Clean-up**: afterwards, single points that stick up or down past
//!   all their neighbours are pulled back in line, an optional soften pass
//!   rounds off what is left, and any broken (not finite) height is
//!   repaired. That keeps normals, and so lighting, smooth.
//!
//! Everything here is plain CPU code with a seed, so the same input and
//! settings always give the same result.

use crate::Heightmap;
use tf_core::glam::Vec2;

/// Every setting the erosion tools use. Brush and whole-terrain erosion
/// share one set, so what you tune on the brush is what the big button does.
/// The defaults suit 1 m point spacing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ErosionSettings {
    /// How much rain falls. 1 = normal.
    pub rain: f32,
    /// Width of the channels the water cuts, in metres. Wider = softer.
    pub channel_width: f32,
    /// How fast a drop picks soil up (0..1).
    pub digging: f32,
    /// How fast a drop lets soil settle when it slows down (0..1).
    pub settling: f32,
    /// How much soil a drop can carry, relative to its speed and water.
    pub carry: f32,
    /// How much a drop keeps its direction (0..0.95). Higher = straighter channels.
    pub straightness: f32,
    /// Water lost per step (0..0.5). Higher = shorter channels.
    pub drying: f32,
    /// Steps each drop may take before it stops.
    pub drop_steps: usize,
    /// Slopes steeper than this many degrees crumble.
    pub crumble_angle: f32,
    /// Smoothing after erosion (0..1). 0 keeps every detail.
    pub soften: f32,
    /// Pull single raised or sunken points back in line with their neighbours.
    pub remove_spikes: bool,
    /// The same pattern number always gives the same result.
    pub seed: u32,
}

impl Default for ErosionSettings {
    fn default() -> Self {
        Self {
            rain: 1.0,
            channel_width: 3.0,
            digging: 0.3,
            settling: 0.3,
            carry: 4.0,
            straightness: 0.1,
            drying: 0.02,
            drop_steps: 40,
            crumble_angle: 40.0,
            soften: 0.2,
            remove_spikes: true,
            seed: 1,
        }
    }
}

impl ErosionSettings {
    /// Keep every value in a safe range, so a typed number can't break the ground.
    pub fn clamped(&self) -> Self {
        Self {
            rain: self.rain.clamp(0.0, 20.0),
            channel_width: self.channel_width.clamp(0.5, 20.0),
            digging: self.digging.clamp(0.0, 1.0),
            settling: self.settling.clamp(0.0, 1.0),
            carry: self.carry.clamp(0.1, 32.0),
            straightness: self.straightness.clamp(0.0, 0.95),
            drying: self.drying.clamp(0.0, 0.5),
            drop_steps: self.drop_steps.clamp(1, 500),
            crumble_angle: self.crumble_angle.clamp(5.0, 85.0),
            soften: self.soften.clamp(0.0, 1.0),
            ..*self
        }
    }

    /// Rain drops for the whole of `hm`: one per two points at rain 1.
    pub fn drops_for(&self, hm: &Heightmap) -> usize {
        ((hm.width() * hm.depth()) as f32 * 0.5 * self.rain.max(0.0)) as usize
    }
}

/// What a whole-terrain erosion did, in words people can check.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ErosionReport {
    pub drops: usize,
    /// Points pulled back in line by the clean-up.
    pub spikes_fixed: usize,
    /// Points whose height was not a number and were repaired.
    pub repaired: usize,
}

/// Erode the whole terrain: crumble steep slopes, run the rain, clean up.
pub fn erode_terrain(hm: &mut Heightmap, settings: &ErosionSettings) -> ErosionReport {
    let p = settings.clamped();
    let all = (0, 0, hm.width() - 1, hm.depth() - 1);
    let max_slope = p.crumble_angle.to_radians().tan();
    for _ in 0..3 {
        crumble_slopes(hm, all, max_slope, 0.5, |_, _| 1.0);
    }
    let size = hm.size();
    let drops = p.drops_for(hm);
    let kernel = Kernel::new(p.channel_width / hm.spacing());
    let mut rng = Rng::new(p.seed);
    let before = hm.heights().to_vec();
    for _ in 0..drops {
        let start = Vec2::new(rng.next() * size.x, rng.next() * size.y);
        run_drop(hm, start, &p, &kernel, |_| 1.0);
    }
    edges_follow_inside(hm, &before, all);
    let (spikes_fixed, repaired) = clean_up(hm, all, &p, |_, _| 1.0);
    ErosionReport {
        drops,
        spikes_fixed,
        repaired,
    }
}

/// One frame of the Erode brush. `rate` (0..1) is how hard it works this
/// frame; `weight(world_xz)` is the brush falloff. Returns true if anything moved.
pub(crate) fn erode_in_circle(
    hm: &mut Heightmap,
    center: Vec2,
    radius: f32,
    rate: f32,
    settings: &ErosionSettings,
    weight: impl Fn(Vec2) -> f32,
) -> bool {
    let p = settings.clamped();
    let s = hm.spacing();
    let Some(area) = hm.points_in_circle(center, radius) else {
        return false;
    };
    let before = hm.heights().to_vec();
    let grid_weight = |x: usize, z: usize| weight(Vec2::new(x as f32, z as f32) * s);
    crumble_slopes(
        hm,
        area,
        p.crumble_angle.to_radians().tan(),
        rate,
        grid_weight,
    );
    let area_points = std::f32::consts::PI * (radius / s).powi(2);
    let drops = (area_points * rate * p.rain * 0.5).ceil() as usize;
    // A new pattern for every frame and spot, so frames don't repeat drops.
    let seed = p.seed ^ center.x.to_bits().rotate_left(7) ^ center.y.to_bits() ^ rate.to_bits();
    let kernel = Kernel::new(p.channel_width / s);
    let mut rng = Rng::new(seed);
    for _ in 0..drops {
        // Uniform point in the circle.
        let r = radius * rng.next().sqrt();
        let a = rng.next() * std::f32::consts::TAU;
        let start = center + Vec2::new(a.cos(), a.sin()) * r;
        run_drop(hm, start, &p, &kernel, &weight);
    }
    edges_follow_inside(hm, &before, area);
    let soften = ErosionSettings {
        soften: p.soften * rate.min(1.0),
        ..p
    };
    clean_up(hm, area, &soften, grid_weight);
    hm.heights() != before.as_slice()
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

/// Rain drops leave the terrain at its edges, so the edge points get dug
/// less than the ones just inside and would end up as a raised rim. Instead,
/// each edge point in `area` keeps the height difference it had to the point
/// just inside it, so the edge follows whatever erosion did inside.
fn edges_follow_inside(
    hm: &mut Heightmap,
    before: &[f32],
    (x0, z0, x1, z1): (usize, usize, usize, usize),
) {
    let (w, d) = (hm.width(), hm.depth());
    if w < 3 || d < 3 {
        return;
    }
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (ix, iz) = (x.clamp(1, w - 2), z.clamp(1, d - 2));
            if (ix, iz) == (x, z) {
                continue; // not on the edge
            }
            let step = before[z * w + x] - before[iz * w + ix];
            hm.set(x, z, hm.get(ix, iz) + step);
        }
    }
}

/// How far a point may stick out past all four neighbours, in metres per
/// metre of spacing, before the clean-up calls it a spike.
pub const SPIKE_LIMIT: f32 = 0.5;

/// The clean-up after erosion, inside `area` (inclusive grid box):
/// repair heights that are not numbers, pull spikes back in line, soften.
/// Returns (spikes fixed, points repaired).
pub(crate) fn clean_up(
    hm: &mut Heightmap,
    area: (usize, usize, usize, usize),
    p: &ErosionSettings,
    weight: impl Fn(usize, usize) -> f32,
) -> (usize, usize) {
    let (x0, z0, x1, z1) = area;
    let mut repaired = 0;
    for z in z0..=z1 {
        for x in x0..=x1 {
            if !hm.get(x, z).is_finite() {
                let (sum, n) = neighbours(hm, x, z)
                    .filter(|h| h.is_finite())
                    .fold((0.0, 0.0), |(s, n), h| (s + h, n + 1.0));
                hm.set(x, z, if n > 0.0 { sum / n } else { 0.0 });
                repaired += 1;
            }
        }
    }
    let mut spikes = 0;
    if p.remove_spikes {
        let tol = SPIKE_LIMIT * hm.spacing();
        // Fixing one spike can reveal its neighbour, so repeat until clean.
        for _ in 0..64 {
            let found = spikes;
            for z in z0..=z1 {
                for x in x0..=x1 {
                    if weight(x, z) <= 0.0 {
                        continue;
                    }
                    // Read the live heights, so neighbours fixed a moment ago
                    // count and two halves of a ridge don't trade places.
                    if let Some(fixed) = spike_fix(hm, x, z, tol) {
                        hm.set(x, z, fixed);
                        spikes += 1;
                    }
                }
            }
            if spikes == found {
                break;
            }
        }
    }
    if p.soften > 0.0 {
        let before = hm.clone();
        for z in z0..=z1 {
            for x in x0..=x1 {
                let w = (weight(x, z) * p.soften).clamp(0.0, 1.0);
                if w > 0.0 {
                    let h = before.get(x, z);
                    let (sum, n) =
                        neighbours(&before, x, z).fold((h, 1.0), |(s, n), v| (s + v, n + 1.0));
                    hm.set(x, z, h + (sum / n - h) * w);
                }
            }
        }
    }
    (spikes, repaired)
}

/// If point (x, z) sticks up past both of its neighbours on a line (left
/// and right, or front and back) by more than `tol`, or sinks below both,
/// a height that brings it back in line. That catches lone spikes and holes,
/// and also ridges or cracks only one point wide, which the grid can't
/// shade smoothly.
pub fn spike_fix(hm: &Heightmap, x: usize, z: usize, tol: f32) -> Option<f32> {
    let h = hm.get(x, z);
    let mut fix: Option<(f32, f32)> = None; // (how far out, new height)
    for (dx, dz) in [(1i32, 0i32), (0, 1)] {
        let at = |sign: i32| {
            let (nx, nz) = (x as i32 + dx * sign, z as i32 + dz * sign);
            (nx >= 0 && nz >= 0 && (nx as usize) < hm.width() && (nz as usize) < hm.depth())
                .then(|| hm.get(nx as usize, nz as usize))
        };
        let (Some(a), Some(b)) = (at(-1), at(1)) else {
            continue;
        };
        let (lo, hi) = (a.min(b), a.max(b));
        let out = (h - hi).max(lo - h);
        if out > tol && fix.is_none_or(|(o, _)| out > o) {
            // Pull it back to half the limit past its neighbours. Going only
            // that far (not all the way to their middle) keeps the clean-up
            // from setting off new spikes next to it.
            fix = Some((out, h.clamp(lo - tol * 0.5, hi + tol * 0.5)));
        }
    }
    fix.map(|(_, new)| new)
}

/// Heights of the up to eight points around (x, z).
fn neighbours(hm: &Heightmap, x: usize, z: usize) -> impl Iterator<Item = f32> + '_ {
    (-1i32..=1)
        .flat_map(|dz| (-1i32..=1).map(move |dx| (dx, dz)))
        .filter(|&d| d != (0, 0))
        .filter_map(move |(dx, dz)| {
            let (nx, nz) = (x as i32 + dx, z as i32 + dz);
            (nx >= 0 && nz >= 0 && (nx as usize) < hm.width() && (nz as usize) < hm.depth())
                .then(|| hm.get(nx as usize, nz as usize))
        })
}

/// Where a drop digs: grid offsets around its point and their shares (sum 1).
struct Kernel(Vec<(i32, i32, f32)>);

impl Kernel {
    /// `width` is the channel width in grid cells.
    fn new(width: f32) -> Self {
        let r = (width * 0.5).max(0.5);
        let reach = r.ceil() as i32;
        let mut cells = Vec::new();
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let w = r - ((dx * dx + dz * dz) as f32).sqrt();
                if w > 0.0 {
                    cells.push((dx, dz, w));
                }
            }
        }
        let total: f32 = cells.iter().map(|c| c.2).sum();
        for c in &mut cells {
            c.2 /= total;
        }
        Self(cells)
    }
}

fn run_drop(
    hm: &mut Heightmap,
    start: Vec2,
    p: &ErosionSettings,
    kernel: &Kernel,
    weight: impl Fn(Vec2) -> f32,
) {
    let s = hm.spacing();
    let max = Vec2::new((hm.width() - 1) as f32, (hm.depth() - 1) as f32);
    // Work in grid units.
    let mut pos = start / s;
    let mut dir = Vec2::ZERO;
    let mut speed = 1.0f32;
    let mut water = 1.0f32;
    let mut sediment = 0.0f32;

    for _ in 0..p.drop_steps {
        if pos.x < 0.0 || pos.y < 0.0 || pos.x >= max.x || pos.y >= max.y {
            return;
        }
        let (h, grad) = height_and_gradient(hm, pos);
        dir = dir * p.straightness - grad * (1.0 - p.straightness);
        let len = dir.length();
        if len.is_nan() || len <= 1e-6 {
            return; // on a flat spot (or broken data): the drop stops here
        }
        dir /= len;
        let old = pos;
        pos += dir;
        if pos.x < 0.0 || pos.y < 0.0 || pos.x >= max.x || pos.y >= max.y {
            return; // ran off the terrain, taking its soil with it
        }
        let (new_h, _) = height_and_gradient(hm, pos);
        let dh = new_h - h;
        let w = weight(old * s);

        let capacity = (-dh).max(0.01) * speed * water * p.carry;
        if sediment > capacity || dh > 0.0 {
            // Going uphill: fill the dip. Otherwise let the extra settle.
            let amount = if dh > 0.0 {
                dh.min(sediment)
            } else {
                (sediment - capacity) * p.settling
            };
            sediment -= amount;
            add_bilinear(hm, old, amount * w);
        } else {
            // Pick up soil, but never dig deeper than the step down.
            let amount = ((capacity - sediment) * p.digging).min(-dh);
            sediment += amount;
            dig(hm, old, amount * w, kernel);
        }
        speed = (speed * speed + dh.abs() / s).sqrt().min(8.0);
        water *= 1.0 - p.drying;
    }
}

/// Take `amount` of height away, spread over the kernel around `pos`.
fn dig(hm: &mut Heightmap, pos: Vec2, amount: f32, kernel: &Kernel) {
    if amount == 0.0 {
        return;
    }
    let (cx, cz) = (pos.x.round() as i32, pos.y.round() as i32);
    for &(dx, dz, w) in &kernel.0 {
        let (x, z) = (cx + dx, cz + dz);
        if x >= 0 && z >= 0 && (x as usize) < hm.width() && (z as usize) < hm.depth() {
            let (x, z) = (x as usize, z as usize);
            hm.set(x, z, hm.get(x, z) - amount * w);
        }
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

    fn spikes(hm: &Heightmap) -> usize {
        let tol = SPIKE_LIMIT * hm.spacing();
        (0..hm.depth())
            .flat_map(|z| (0..hm.width()).map(move |x| (x, z)))
            .filter(|&(x, z)| spike_fix(hm, x, z, tol).is_some())
            .count()
    }

    #[test]
    fn whole_terrain_erosion_is_repeatable_and_changes_hills() {
        let mut a = hills();
        let mut b = a.clone();
        let orig = a.clone();
        let s = ErosionSettings {
            rain: 1.0,
            ..Default::default()
        };
        let report = erode_terrain(&mut a, &s);
        erode_terrain(&mut b, &s);
        assert_eq!(a, b);
        assert_ne!(a, orig);
        assert_eq!(report.drops, 65 * 65 / 2);
        assert!(a.heights().iter().all(|h| h.is_finite()));
        // Soil is moved, not created: the total should not grow.
        assert!(total(&a) <= total(&orig) + 1.0);
        // Never higher than the highest hill was.
        let top = |hm: &Heightmap| hm.heights().iter().cloned().fold(f32::MIN, f32::max);
        assert!(top(&a) <= top(&orig) + 0.01);
    }

    #[test]
    fn erosion_leaves_no_spikes_with_any_settings() {
        // Harsh settings: lots of rain, narrow channels, hard digging, no soften.
        for (width, seed) in [(0.5, 1), (1.0, 2), (1.0, 7), (3.0, 3), (3.0, 11), (8.0, 4)] {
            let mut hm = hills();
            let s = ErosionSettings {
                rain: 4.0,
                channel_width: width,
                digging: 1.0,
                settling: 1.0,
                carry: 16.0,
                soften: 0.0,
                seed,
                ..Default::default()
            };
            erode_terrain(&mut hm, &s);
            assert_eq!(spikes(&hm), 0, "channel width {width}, pattern {seed}");
        }
    }

    #[test]
    fn clean_up_repairs_broken_heights() {
        let mut hm = Heightmap::flat(9, 9, 1.0);
        hm.set(4, 4, f32::NAN);
        hm.set(2, 2, f32::INFINITY);
        hm.set(6, 6, 50.0);
        let (spikes, repaired) = clean_up(
            &mut hm,
            (0, 0, 8, 8),
            &ErosionSettings::default(),
            |_, _| 1.0,
        );
        assert_eq!(repaired, 2);
        assert!(spikes >= 1);
        assert!(hm.heights().iter().all(|h| h.is_finite()));
        assert!(hm.get(6, 6) < 1.0, "the tall spike is pulled down");
    }

    #[test]
    fn wild_settings_are_clamped() {
        let s = ErosionSettings {
            rain: -3.0,
            channel_width: 0.0,
            digging: 7.0,
            straightness: 1.0,
            drop_steps: 0,
            crumble_angle: 0.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(s.rain, 0.0);
        assert_eq!(s.channel_width, 0.5);
        assert_eq!(s.digging, 1.0);
        assert!(s.straightness < 1.0);
        assert_eq!(s.drop_steps, 1);
        assert_eq!(s.crumble_angle, 5.0);
    }

    #[test]
    fn brush_erosion_only_changes_inside_its_circle() {
        let mut hm = hills();
        let orig = hm.clone();
        let center = Vec2::new(32.0, 32.0);
        let s = ErosionSettings::default();
        assert!(erode_in_circle(&mut hm, center, 8.0, 1.0, &s, |p| {
            if p.distance(center) < 8.0 { 1.0 } else { 0.0 }
        }));
        assert_ne!(hm, orig);
        // Far corners untouched.
        assert_eq!(hm.get(2, 2), orig.get(2, 2));
        assert_eq!(hm.get(62, 62), orig.get(62, 62));
        assert_eq!(spikes(&hm), 0);
    }

    #[test]
    fn kernel_shares_add_up_to_one() {
        for w in [0.5, 1.0, 2.5, 6.0] {
            let k = Kernel::new(w);
            let sum: f32 = k.0.iter().map(|c| c.2).sum();
            assert!((sum - 1.0).abs() < 1e-5);
        }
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
