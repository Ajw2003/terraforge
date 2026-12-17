//! Lakes: a flat water level that fills the low ground around a spot.

use serde::{Deserialize, Serialize};
use tf_core::glam::Vec2;
use tf_terrain::Heightmap;

/// A lake is kept as its level and one spot under water. Its outline is
/// worked out from the terrain each time ([`flood_lake`]), so sculpting
/// the shore moves the water's edge too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lake {
    /// Height of the water surface, metres.
    pub level: f32,
    /// A point (x, z) that is under water. The lake is all the ground below
    /// `level` that joins up with it.
    pub seed: Vec2,
}

/// Which grid points a lake covers.
#[derive(Clone, Debug, PartialEq)]
pub struct LakeShape {
    pub width: usize,
    pub depth: usize,
    /// One flag per heightmap point, index z * width + x.
    pub wet: Vec<bool>,
    /// How many points are under water.
    pub points: usize,
    /// Water surface area, square metres (points times one cell).
    pub area: f32,
    /// Deepest water, metres.
    pub max_depth: f32,
    /// True when the water reaches the edge of the terrain, where in a
    /// real landscape it would spill out.
    pub spills: bool,
    /// Grid bounds of the wet points, inclusive: (x0, z0, x1, z1).
    pub bounds: (usize, usize, usize, usize),
}

impl LakeShape {
    pub fn is_wet(&self, x: usize, z: usize) -> bool {
        self.wet[z * self.width + x]
    }
}

/// Why a lake could not be made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LakeError {
    /// The spot is outside the terrain.
    Outside,
    /// The ground at the spot is at or above the water level.
    SpotAboveWater { ground: f32 },
}

impl std::fmt::Display for LakeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Outside => write!(f, "That spot is outside the terrain."),
            Self::SpotAboveWater { ground } => write!(
                f,
                "The ground there is at {ground:.1} m, above the water level. Raise the water level or pick a lower spot."
            ),
        }
    }
}

/// Fill the low ground around `lake.seed` up to `lake.level`: every grid
/// point below the level that joins the seed through other such points
/// (sideways, not corner to corner).
pub fn flood_lake(hm: &Heightmap, lake: &Lake) -> Result<LakeShape, LakeError> {
    if !hm.contains(lake.seed.x, lake.seed.y) {
        return Err(LakeError::Outside);
    }
    let (w, d) = (hm.width(), hm.depth());
    // Start from the lowest of the nearest points, so a click on a slope
    // still finds the water next to it.
    let s = hm.spacing();
    let gx = (lake.seed.x / s).floor() as usize;
    let gz = (lake.seed.y / s).floor() as usize;
    let start = [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .map(|(dx, dz)| ((gx + dx).min(w - 1), (gz + dz).min(d - 1)))
        .min_by(|a, b| hm.get(a.0, a.1).total_cmp(&hm.get(b.0, b.1)))
        .expect("four candidates");
    let ground = hm.get(start.0, start.1);
    if ground >= lake.level {
        return Err(LakeError::SpotAboveWater {
            ground: hm.sample(lake.seed.x, lake.seed.y),
        });
    }

    let mut wet = vec![false; w * d];
    let mut stack = vec![start];
    wet[start.1 * w + start.0] = true;
    let (mut points, mut max_depth, mut spills) = (0usize, 0.0f32, false);
    let (mut x0, mut z0, mut x1, mut z1) = (start.0, start.1, start.0, start.1);
    while let Some((x, z)) = stack.pop() {
        points += 1;
        max_depth = max_depth.max(lake.level - hm.get(x, z));
        spills |= x == 0 || z == 0 || x == w - 1 || z == d - 1;
        (x0, z0, x1, z1) = (x0.min(x), z0.min(z), x1.max(x), z1.max(z));
        let mut visit = |nx: usize, nz: usize| {
            let i = nz * w + nx;
            if !wet[i] && hm.get(nx, nz) < lake.level {
                wet[i] = true;
                stack.push((nx, nz));
            }
        };
        if x > 0 {
            visit(x - 1, z);
        }
        if x + 1 < w {
            visit(x + 1, z);
        }
        if z > 0 {
            visit(x, z - 1);
        }
        if z + 1 < d {
            visit(x, z + 1);
        }
    }
    Ok(LakeShape {
        width: w,
        depth: d,
        wet,
        points,
        area: points as f32 * s * s,
        max_depth,
        spills,
        bounds: (x0, z0, x1, z1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two round dips side by side on flat ground at 10 m.
    fn two_dips() -> Heightmap {
        let mut hm = Heightmap::flat(41, 21, 1.0);
        for z in 0..21 {
            for x in 0..41 {
                let (p, q) = (x as f32, z as f32);
                let a = 10.0 - (6.0 - Vec2::new(p - 10.0, q - 10.0).length()).max(0.0);
                let b = 10.0 - (6.0 - Vec2::new(p - 30.0, q - 10.0).length()).max(0.0);
                hm.set(x, z, a.min(b));
            }
        }
        hm
    }

    #[test]
    fn fills_only_the_dip_it_starts_in() {
        let hm = two_dips();
        let lake = Lake {
            level: 7.0,
            seed: Vec2::new(10.0, 10.0),
        };
        let shape = flood_lake(&hm, &lake).unwrap();
        assert!(shape.is_wet(10, 10));
        assert!(!shape.is_wet(30, 10), "the other dip stays dry");
        assert!(!shape.spills);
        assert!((shape.max_depth - 3.0).abs() < 1e-4);
        // Ground below 7 m is a circle of radius 3 around the centre.
        assert!(shape.points > 20 && shape.points < 40, "{}", shape.points);
        assert_eq!(shape.area, shape.points as f32);
        let (x0, _, x1, _) = shape.bounds;
        assert!(x0 >= 7 && x1 <= 13);
    }

    #[test]
    fn a_high_level_joins_both_dips_and_spills() {
        let hm = two_dips();
        let lake = Lake {
            level: 10.5,
            seed: Vec2::new(10.0, 10.0),
        };
        let shape = flood_lake(&hm, &lake).unwrap();
        assert!(shape.is_wet(30, 10));
        assert!(shape.spills);
        assert_eq!(shape.points, 41 * 21);
    }

    #[test]
    fn says_why_when_the_spot_is_dry_or_outside() {
        let hm = two_dips();
        let dry = Lake {
            level: 9.0,
            seed: Vec2::new(20.0, 10.0),
        };
        assert!(matches!(
            flood_lake(&hm, &dry),
            Err(LakeError::SpotAboveWater { .. })
        ));
        let outside = Lake {
            level: 9.0,
            seed: Vec2::new(-5.0, 10.0),
        };
        assert_eq!(flood_lake(&hm, &outside), Err(LakeError::Outside));
        assert!(LakeError::Outside.to_string().contains("outside"));
    }

    #[test]
    fn follows_the_ground_when_it_changes() {
        let mut hm = two_dips();
        let lake = Lake {
            level: 7.0,
            seed: Vec2::new(10.0, 10.0),
        };
        let before = flood_lake(&hm, &lake).unwrap().points;
        hm.set(13, 10, 5.0); // dig next to the shore
        hm.set(14, 10, 5.0);
        let after = flood_lake(&hm, &lake).unwrap().points;
        assert!(after > before);
    }
}
