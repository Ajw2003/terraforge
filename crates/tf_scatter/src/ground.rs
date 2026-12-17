use tf_core::glam::Vec3;
use tf_terrain::Heightmap;

/// Something objects can stand on.
pub trait Ground {
    /// Height of the surface at world (x, z), in metres.
    fn height_at(&self, x: f32, z: f32) -> f32;

    /// Whether (x, z) is on the ground at all. Nothing is placed outside.
    fn contains(&self, x: f32, z: f32) -> bool;

    /// Unit vector pointing straight out of the surface at (x, z).
    fn normal_at(&self, x: f32, z: f32) -> Vec3 {
        let e = 0.5;
        let dx = self.height_at(x - e, z) - self.height_at(x + e, z);
        let dz = self.height_at(x, z - e) - self.height_at(x, z + e);
        Vec3::new(dx, 2.0 * e, dz).normalize()
    }
}

impl Ground for Heightmap {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        self.sample(x, z)
    }

    fn contains(&self, x: f32, z: f32) -> bool {
        Heightmap::contains(self, x, z)
    }

    fn normal_at(&self, x: f32, z: f32) -> Vec3 {
        // One grid cell each way matches how the terrain mesh is lit.
        let e = self.spacing();
        let dx = self.sample(x - e, z) - self.sample(x + e, z);
        let dz = self.sample(x, z - e) - self.sample(x, z + e);
        Vec3::new(dx, 2.0 * e, dz).normalize()
    }
}

/// Level ground at a fixed height, `size` metres square from (0, 0). For
/// tests and previews.
#[derive(Clone, Copy, Debug)]
pub struct FlatGround {
    pub height: f32,
    pub size: f32,
}

impl Ground for FlatGround {
    fn height_at(&self, _x: f32, _z: f32) -> f32 {
        self.height
    }

    fn contains(&self, x: f32, z: f32) -> bool {
        (0.0..=self.size).contains(&x) && (0.0..=self.size).contains(&z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heightmap_ground_matches_sample_and_tilts_on_slopes() {
        let mut hm = Heightmap::flat(11, 11, 1.0);
        for z in 0..11 {
            for x in 0..11 {
                hm.set(x, z, x as f32);
            }
        }
        assert_eq!(hm.height_at(4.5, 2.0), 4.5);
        let n = Ground::normal_at(&hm, 5.0, 5.0);
        assert!(n.x < 0.0 && n.y > 0.0, "{n:?}");
        // 45 degree slope.
        assert!(
            (n.y - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4,
            "{n:?}"
        );
    }

    #[test]
    fn flat_ground_points_up() {
        let g = FlatGround {
            height: 2.0,
            size: 10.0,
        };
        assert_eq!(g.normal_at(5.0, 5.0), Vec3::Y);
        assert!(!g.contains(-1.0, 5.0));
    }
}
