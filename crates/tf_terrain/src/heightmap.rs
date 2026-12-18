use tf_core::Ray;
use tf_core::glam::{Vec2, Vec3};

/// A square-cell grid of heights. Cell (0, 0) sits at world (0, 0) and the
/// grid grows along +X and +Z, `spacing` world units per cell.
#[derive(Clone, Debug, PartialEq)]
pub struct Heightmap {
    width: usize,
    depth: usize,
    spacing: f32,
    heights: Vec<f32>,
}

impl Heightmap {
    /// A flat grid with `width` x `depth` points (not cells).
    pub fn flat(width: usize, depth: usize, spacing: f32) -> Self {
        assert!(
            width >= 2 && depth >= 2,
            "a heightmap needs at least 2x2 points"
        );
        assert!(spacing > 0.0, "spacing must be positive");
        Self {
            width,
            depth,
            spacing,
            heights: vec![0.0; width * depth],
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn depth(&self) -> usize {
        self.depth
    }

    pub fn spacing(&self) -> f32 {
        self.spacing
    }

    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// Replace every height at once, for undo/redo. Panics on a size mismatch.
    pub fn set_heights(&mut self, heights: Vec<f32>) {
        assert_eq!(heights.len(), self.heights.len());
        self.heights = heights;
    }

    /// World size along X and Z.
    pub fn size(&self) -> Vec2 {
        Vec2::new((self.width - 1) as f32, (self.depth - 1) as f32) * self.spacing
    }

    pub fn get(&self, x: usize, z: usize) -> f32 {
        self.heights[z * self.width + x]
    }

    pub fn set(&mut self, x: usize, z: usize, h: f32) {
        self.heights[z * self.width + x] = h;
    }

    /// Lowest and highest height.
    pub fn range(&self) -> (f32, f32) {
        self.heights
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &h| (lo.min(h), hi.max(h)))
    }

    /// Height at a world position, blended between the four nearest points.
    /// Positions outside the grid use the nearest edge.
    pub fn sample(&self, world_x: f32, world_z: f32) -> f32 {
        let gx = (world_x / self.spacing).clamp(0.0, (self.width - 1) as f32);
        let gz = (world_z / self.spacing).clamp(0.0, (self.depth - 1) as f32);
        let x0 = (gx.floor() as usize).min(self.width - 2);
        let z0 = (gz.floor() as usize).min(self.depth - 2);
        let tx = gx - x0 as f32;
        let tz = gz - z0 as f32;
        let a = lerp(self.get(x0, z0), self.get(x0 + 1, z0), tx);
        let b = lerp(self.get(x0, z0 + 1), self.get(x0 + 1, z0 + 1), tx);
        lerp(a, b, tz)
    }

    /// Surface normal at a grid point, from its neighbours.
    pub fn normal(&self, x: usize, z: usize) -> Vec3 {
        // Central difference inside, one-sided at the edges, each divided by
        // the real distance so edge points light the same as inner ones.
        let (xl, xr) = (x.saturating_sub(1), (x + 1).min(self.width - 1));
        let (zd, zu) = (z.saturating_sub(1), (z + 1).min(self.depth - 1));
        let dx = (xr - xl).max(1) as f32 * self.spacing;
        let dz = (zu - zd).max(1) as f32 * self.spacing;
        let sx = (self.get(xr, z) - self.get(xl, z)) / dx;
        let sz = (self.get(x, zu) - self.get(x, zd)) / dz;
        let n = Vec3::new(-sx, 1.0, -sz).normalize();
        // Broken heights must never reach the lighting as NaN.
        if n.is_finite() { n } else { Vec3::Y }
    }

    pub fn contains(&self, world_x: f32, world_z: f32) -> bool {
        let s = self.size();
        (0.0..=s.x).contains(&world_x) && (0.0..=s.y).contains(&world_z)
    }

    /// Where a ray first hits the terrain, if it does.
    pub fn raycast(&self, ray: &Ray, max_dist: f32) -> Option<Vec3> {
        let step = self.spacing * 0.5;
        let above = |t: f32| {
            let p = ray.at(t);
            p.y - self.sample(p.x, p.z)
        };
        let mut prev_t = 0.0;
        let mut prev = above(0.0);
        let mut t = step;
        while t <= max_dist {
            let p = ray.at(t);
            let cur = above(t);
            if self.contains(p.x, p.z) && prev > 0.0 && cur <= 0.0 {
                // Narrow down the crossing between prev_t and t.
                let (mut lo, mut hi) = (prev_t, t);
                for _ in 0..20 {
                    let mid = 0.5 * (lo + hi);
                    if above(mid) > 0.0 { lo = mid } else { hi = mid }
                }
                return Some(ray.at(hi));
            }
            prev_t = t;
            prev = cur;
            t += step;
        }
        None
    }

    /// A grid built from heights listed row by row (+X first, then +Z).
    /// Returns `None` when the count does not match `width * depth`.
    pub fn from_heights(
        width: usize,
        depth: usize,
        spacing: f32,
        heights: Vec<f32>,
    ) -> Option<Self> {
        if width < 2 || depth < 2 || spacing <= 0.0 || heights.len() != width * depth {
            return None;
        }
        Some(Self {
            width,
            depth,
            spacing,
            heights,
        })
    }

    /// Surface normal at any world position, blended between grid points
    /// so it changes smoothly. Positions outside the grid use the nearest edge.
    /// Scatter and foliage tools use this to tilt objects to the ground.
    pub fn sample_normal(&self, world_x: f32, world_z: f32) -> Vec3 {
        let e = self.spacing;
        let l = self.sample(world_x - e, world_z);
        let r = self.sample(world_x + e, world_z);
        let d = self.sample(world_x, world_z - e);
        let u = self.sample(world_x, world_z + e);
        Vec3::new(l - r, 2.0 * e, d - u).normalize()
    }

    /// Steepness at a world position in degrees: 0 is flat, 90 is a wall.
    pub fn slope_degrees(&self, world_x: f32, world_z: f32) -> f32 {
        self.sample_normal(world_x, world_z)
            .y
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    }

    /// Nearest grid point to a world position, clamped to the grid.
    pub fn nearest_point(&self, world_x: f32, world_z: f32) -> (usize, usize) {
        let x = (world_x / self.spacing)
            .round()
            .clamp(0.0, (self.width - 1) as f32);
        let z = (world_z / self.spacing)
            .round()
            .clamp(0.0, (self.depth - 1) as f32);
        (x as usize, z as usize)
    }

    /// Grid points whose world position may fall inside a circle, clamped
    /// to the grid: `(x0, z0, x1, z1)`, inclusive. `None` if the circle
    /// misses the grid.
    pub fn points_in_circle(
        &self,
        center: Vec2,
        radius: f32,
    ) -> Option<(usize, usize, usize, usize)> {
        let s = self.spacing;
        let x0 = ((center.x - radius) / s).floor().max(0.0);
        let z0 = ((center.y - radius) / s).floor().max(0.0);
        let x1 = ((center.x + radius) / s)
            .ceil()
            .min((self.width - 1) as f32);
        let z1 = ((center.y + radius) / s)
            .ceil()
            .min((self.depth - 1) as f32);
        if x1 < 0.0 || z1 < 0.0 || x0 > x1 || z0 > z1 {
            return None;
        }
        Some((x0 as usize, z0 as usize, x1 as usize, z1 as usize))
    }
}

impl Heightmap {
    /// Heights in the grid rectangle `(x0, z0, x1, z1)` (inclusive), row by
    /// row (+X first). Used by undo records that hold only part of the terrain.
    pub fn copy_rect(&self, (x0, z0, x1, z1): (usize, usize, usize, usize)) -> Vec<f32> {
        let mut out = Vec::with_capacity((x1 + 1 - x0) * (z1 + 1 - z0));
        for z in z0..=z1 {
            let row = z * self.width;
            out.extend_from_slice(&self.heights[row + x0..=row + x1]);
        }
        out
    }

    /// Write heights taken with [`Heightmap::copy_rect`] back into the same
    /// rectangle. Panics if `data` does not hold the rectangle's point count.
    pub fn paste_rect(&mut self, (x0, z0, x1, z1): (usize, usize, usize, usize), data: &[f32]) {
        let w = x1 + 1 - x0;
        assert_eq!(
            data.len(),
            w * (z1 + 1 - z0),
            "heights do not fit the rectangle"
        );
        for (z, row) in (z0..=z1).zip(data.chunks_exact(w)) {
            let start = z * self.width + x0;
            self.heights[start..start + w].copy_from_slice(row);
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_counts_cells_not_points() {
        let hm = Heightmap::flat(5, 3, 2.0);
        assert_eq!(hm.size(), Vec2::new(8.0, 4.0));
    }

    #[test]
    fn sample_blends_between_points() {
        let mut hm = Heightmap::flat(2, 2, 1.0);
        hm.set(1, 0, 10.0);
        assert_eq!(hm.sample(0.5, 0.0), 5.0);
        assert_eq!(hm.sample(1.0, 0.0), 10.0);
        assert_eq!(hm.sample(0.5, 1.0), 0.0);
        // Outside the grid uses the edge.
        assert_eq!(hm.sample(50.0, -3.0), 10.0);
    }

    #[test]
    fn sampled_normal_and_slope() {
        let mut hm = Heightmap::flat(5, 5, 1.0);
        assert_eq!(hm.sample_normal(2.3, 1.7), Vec3::Y);
        assert!(hm.slope_degrees(2.0, 2.0).abs() < 1e-3);
        // A 45 degree ramp along +X.
        for z in 0..5 {
            for x in 0..5 {
                hm.set(x, z, x as f32);
            }
        }
        assert!((hm.slope_degrees(2.0, 2.0) - 45.0).abs() < 0.01);
        assert!(hm.sample_normal(2.0, 2.0).x < 0.0);
    }

    #[test]
    fn from_heights_checks_count() {
        assert!(Heightmap::from_heights(2, 2, 1.0, vec![0.0; 3]).is_none());
        let hm = Heightmap::from_heights(2, 2, 1.0, vec![1.0, 2.0, 3.0, 4.0]).unwrap();
        assert_eq!(hm.get(1, 1), 4.0);
    }

    #[test]
    fn flat_normal_points_up() {
        let hm = Heightmap::flat(4, 4, 1.0);
        assert_eq!(hm.normal(1, 1), Vec3::Y);
    }

    #[test]
    fn slope_normal_leans_downhill() {
        let mut hm = Heightmap::flat(3, 3, 1.0);
        for z in 0..3 {
            for x in 0..3 {
                hm.set(x, z, x as f32);
            }
        }
        // Height rises with +X, so the normal leans toward -X.
        assert!(hm.normal(1, 1).x < 0.0);
    }

    #[test]
    fn raycast_down_hits_ground() {
        let mut hm = Heightmap::flat(11, 11, 1.0);
        for h in 0..11 * 11 {
            hm.heights[h] = 3.0;
        }
        let ray = Ray::new(Vec3::new(5.0, 20.0, 5.0), Vec3::NEG_Y);
        let hit = hm.raycast(&ray, 100.0).expect("should hit");
        assert!((hit - Vec3::new(5.0, 3.0, 5.0)).length() < 1e-3, "{hit:?}");
    }

    #[test]
    fn raycast_misses_outside() {
        let hm = Heightmap::flat(11, 11, 1.0);
        let ray = Ray::new(Vec3::new(50.0, 20.0, 50.0), Vec3::NEG_Y);
        assert_eq!(hm.raycast(&ray, 100.0), None);
    }

    #[test]
    fn raycast_at_an_angle() {
        let hm = Heightmap::flat(101, 101, 1.0);
        let ray = Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::new(1.0, -1.0, 1.0));
        let hit = hm.raycast(&ray, 100.0).unwrap();
        assert!(
            (hit - Vec3::new(10.0, 0.0, 10.0)).length() < 1e-2,
            "{hit:?}"
        );
    }

    #[test]
    fn copy_and_paste_rect_round_trip() {
        let mut hm = Heightmap::flat(7, 5, 1.0);
        for z in 0..5 {
            for x in 0..7 {
                hm.set(x, z, (x * 10 + z) as f32);
            }
        }
        let original = hm.clone();
        let rect = (2, 1, 4, 3);
        let saved = hm.copy_rect(rect);
        assert_eq!(saved.len(), 9);
        assert_eq!(saved[0], hm.get(2, 1));
        assert_eq!(saved[8], hm.get(4, 3));
        for z in 1..=3 {
            for x in 2..=4 {
                hm.set(x, z, -1.0);
            }
        }
        hm.paste_rect(rect, &saved);
        assert_eq!(hm, original);
        let wrong = std::panic::catch_unwind(move || {
            let mut hm = original;
            hm.paste_rect(rect, &[0.0; 4]);
        });
        assert!(wrong.is_err(), "a wrong length must panic");
    }
}
