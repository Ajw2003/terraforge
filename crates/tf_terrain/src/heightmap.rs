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
        let l = self.get(x.saturating_sub(1), z);
        let r = self.get((x + 1).min(self.width - 1), z);
        let d = self.get(x, z.saturating_sub(1));
        let u = self.get(x, (z + 1).min(self.depth - 1));
        Vec3::new(l - r, 2.0 * self.spacing, d - u).normalize()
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
}
