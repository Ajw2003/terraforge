//! Ramp: a straight, even slope between two points, like a road or path.

use crate::{Falloff, Heightmap};
use tf_core::glam::{Vec2, Vec3};

/// Share of the ramp's half-width that is fully flat across. The rest blends
/// into the ground beside it using the brush edge.
const FLAT_SHARE: f32 = 0.6;

/// A ramp between two points on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    /// Where it starts (world x, height, z).
    pub start: Vec3,
    /// Where it ends (world x, height, z).
    pub end: Vec3,
    /// From the middle of the ramp to its side, in world units.
    pub half_width: f32,
    /// How the sides blend into the ground.
    pub falloff: Falloff,
}

impl Ramp {
    /// Length along the ground, in world units.
    pub fn length(&self) -> f32 {
        Vec2::new(self.end.x - self.start.x, self.end.z - self.start.z).length()
    }

    /// How much higher the end is than the start (negative if lower).
    pub fn rise(&self) -> f32 {
        self.end.y - self.start.y
    }

    /// Slope in degrees.
    pub fn slope_degrees(&self) -> f32 {
        self.rise()
            .abs()
            .atan2(self.length().max(1e-6))
            .to_degrees()
    }

    /// Shape the ground into the ramp. Returns how many grid points changed.
    pub fn apply(&self, hm: &mut Heightmap) -> usize {
        let a = Vec2::new(self.start.x, self.start.z);
        let b = Vec2::new(self.end.x, self.end.z);
        let ab = b - a;
        let len2 = ab.length_squared();
        if len2 < 1e-6 || self.half_width <= 0.0 {
            return 0;
        }
        let w = self.half_width;
        let lo = a.min(b) - Vec2::splat(w);
        let hi = a.max(b) + Vec2::splat(w);
        let Some((x0, z0, x1, z1)) =
            hm.points_in_circle((lo + hi) * 0.5, (hi - lo).max_element() * 0.5)
        else {
            return 0;
        };
        let s = hm.spacing();
        let mut changed = 0;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let p = Vec2::new(x as f32, z as f32) * s;
                let t = (p - a).dot(ab) / len2;
                if !(0.0..=1.0).contains(&t) {
                    continue; // flat ends: nothing past the two points
                }
                let side = (p - (a + ab * t)).length() / w;
                let edge = ((side - FLAT_SHARE) / (1.0 - FLAT_SHARE)).max(0.0);
                let weight = self.falloff.weight(edge);
                if weight <= 0.0 {
                    continue;
                }
                let target = self.start.y + (self.end.y - self.start.y) * t;
                let h = hm.get(x, z);
                let new_h = h + (target - h) * weight;
                if new_h != h {
                    hm.set(x, z, new_h);
                    changed += 1;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_makes_an_even_slope() {
        let mut hm = Heightmap::flat(41, 21, 1.0);
        let ramp = Ramp {
            start: Vec3::new(5.0, 0.0, 10.0),
            end: Vec3::new(35.0, 6.0, 10.0),
            half_width: 4.0,
            falloff: Falloff::Smooth,
        };
        assert!(ramp.apply(&mut hm) > 0);
        assert!((hm.get(5, 10) - 0.0).abs() < 1e-4);
        assert!((hm.get(20, 10) - 3.0).abs() < 1e-4);
        assert!((hm.get(35, 10) - 6.0).abs() < 1e-4);
        // Beyond the end and far to the side stay as they were.
        assert_eq!(hm.get(38, 10), 0.0);
        assert_eq!(hm.get(20, 18), 0.0);
        // The sides blend: between the flat middle and untouched ground.
        let side = hm.get(20, 13);
        assert!(side > 0.0 && side < 3.0, "{side}");
        assert!((ramp.slope_degrees() - 11.31).abs() < 0.01);
    }

    #[test]
    fn zero_length_ramp_does_nothing() {
        let mut hm = Heightmap::flat(5, 5, 1.0);
        let ramp = Ramp {
            start: Vec3::new(2.0, 1.0, 2.0),
            end: Vec3::new(2.0, 5.0, 2.0),
            half_width: 2.0,
            falloff: Falloff::Hard,
        };
        assert_eq!(ramp.apply(&mut hm), 0);
    }

    #[test]
    fn ramp_off_the_grid_is_safe() {
        let mut hm = Heightmap::flat(5, 5, 1.0);
        let ramp = Ramp {
            start: Vec3::new(-100.0, 0.0, -100.0),
            end: Vec3::new(-80.0, 5.0, -100.0),
            half_width: 2.0,
            falloff: Falloff::Hard,
        };
        assert_eq!(ramp.apply(&mut hm), 0);
    }
}
