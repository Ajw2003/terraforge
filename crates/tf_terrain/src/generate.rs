use crate::Heightmap;

/// Add rolling hills on top of the current heights. The same `seed` always
/// gives the same hills. `height` is roughly the tallest hill in world units.
pub fn add_hills(hm: &mut Heightmap, seed: u32, height: f32) {
    let base_cell = 48.0 / hm.spacing(); // biggest hills ~48 world units across
    for z in 0..hm.depth() {
        for x in 0..hm.width() {
            let (fx, fz) = (x as f32 / base_cell, z as f32 / base_cell);
            let mut sum = 0.0;
            let mut amp = 1.0;
            let mut freq = 1.0;
            let mut total = 0.0;
            for octave in 0..4 {
                sum += amp * value_noise(fx * freq, fz * freq, seed.wrapping_add(octave * 101));
                total += amp;
                amp *= 0.5;
                freq *= 2.0;
            }
            let h = hm.get(x, z) + (sum / total) * height;
            hm.set(x, z, h);
        }
    }
}

/// Smooth noise in 0..1.
fn value_noise(x: f32, z: f32, seed: u32) -> f32 {
    let (x0, z0) = (x.floor(), z.floor());
    let (tx, tz) = (smooth(x - x0), smooth(z - z0));
    let (ix, iz) = (x0 as i32, z0 as i32);
    let c = |dx: i32, dz: i32| hash(ix + dx, iz + dz, seed);
    let a = c(0, 0) + (c(1, 0) - c(0, 0)) * tx;
    let b = c(0, 1) + (c(1, 1) - c(0, 1)) * tx;
    a + (b - a) * tz
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn hash(x: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (z as u32).wrapping_mul(0x1656_67b1) ^ seed;
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h & 0x00ff_ffff) as f32 / 0x00ff_ffff as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_hills() {
        let mut a = Heightmap::flat(33, 33, 2.0);
        let mut b = a.clone();
        add_hills(&mut a, 7, 20.0);
        add_hills(&mut b, 7, 20.0);
        assert_eq!(a, b);
    }

    #[test]
    fn hills_stay_in_range_and_vary() {
        let mut hm = Heightmap::flat(65, 65, 2.0);
        add_hills(&mut hm, 1, 20.0);
        let (lo, hi) = hm.range();
        assert!(lo >= 0.0 && hi <= 20.0, "{lo} {hi}");
        assert!(hi - lo > 2.0, "should not be flat: {lo} {hi}");
    }

    #[test]
    fn noise_is_continuous() {
        let a = value_noise(3.999, 1.5, 0);
        let b = value_noise(4.001, 1.5, 0);
        assert!((a - b).abs() < 0.01);
    }
}
