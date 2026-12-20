//! Noise for the ground. Unlike the texture maker's noise it does not
//! repeat: it is laid out in metres across the world, so the same graph
//! gives the same hills at any picture or terrain size.

use serde::{Deserialize, Serialize};

/// The kinds of noise the Noise node makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NoiseKind {
    /// Rolling hills (layered gradient noise).
    SmoothHills,
    /// Sharp crests like mountain ranges.
    SharpRidges,
    /// Rounded lumps with creases between them, like dunes or foothills.
    Puffy,
    /// Bubbles around random points: craters, pits and cracked plains.
    Cells,
}

impl NoiseKind {
    pub const ALL: [NoiseKind; 4] = [
        Self::SmoothHills,
        Self::SharpRidges,
        Self::Puffy,
        Self::Cells,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SmoothHills => "Smooth hills",
            Self::SharpRidges => "Sharp ridges",
            Self::Puffy => "Puffy",
            Self::Cells => "Cells",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::SmoothHills => "Rolling hills with soft tops and valleys.",
            Self::SharpRidges => "Sharp crests like mountain ranges, with wide valleys between.",
            Self::Puffy => "Rounded lumps with creases between them, like dunes or foothills.",
            Self::Cells => "Bubbles around random points: pits, craters or cracked plains.",
        }
    }
}

/// A random 32-bit number for a lattice point and a seed.
fn hash(ix: i32, iz: i32, seed: u32) -> u32 {
    let mut h = (ix as u32).wrapping_mul(0x8da6_b343)
        ^ (iz as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    h
}

/// A random number from 0 to 1.
fn unit(ix: i32, iz: i32, seed: u32) -> f32 {
    (hash(ix, iz, seed) & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Gradient noise, roughly -1 to 1, with one wave per lattice cell.
pub fn gradient(x: f32, z: f32, seed: u32) -> f32 {
    let (x0, z0) = (x.floor(), z.floor());
    let (fx, fz) = (x - x0, z - z0);
    let (ix, iz) = (x0 as i32, z0 as i32);
    let g = |dx: i32, dz: i32| {
        // One of 8 evenly spread directions.
        let a = (hash(ix + dx, iz + dz, seed) & 7) as f32 * std::f32::consts::FRAC_PI_4;
        let (s, c) = a.sin_cos();
        c * (fx - dx as f32) + s * (fz - dz as f32)
    };
    let (u, v) = (fade(fx), fade(fz));
    // Gradient noise peaks near 0.7; scale it to about -1..1.
    lerp(lerp(g(0, 0), g(1, 0), u), lerp(g(0, 1), g(1, 1), u), v) * 1.4
}

/// Distance to the nearest random point, 0 at a point, about 1 between them.
pub fn cells(x: f32, z: f32, seed: u32) -> f32 {
    let (ix, iz) = (x.floor() as i32, z.floor() as i32);
    let mut best = f32::INFINITY;
    for dz in -1..=1 {
        for dx in -1..=1 {
            let (cx, cz) = (ix + dx, iz + dz);
            let px = cx as f32 + unit(cx, cz, seed);
            let pz = cz as f32 + unit(cx, cz, seed ^ 0x9e37_79b9);
            let d = (px - x).powi(2) + (pz - z).powi(2);
            best = best.min(d);
        }
    }
    best.sqrt().min(1.0)
}

/// Layered noise from 0 to 1 at world position `(x, z)` in metres.
/// `width` is the size of the biggest features in metres, `detail` the
/// number of layers (each half the size of the one before) and `roughness`
/// how much each smaller layer counts (0 to 1).
pub fn layered(
    kind: NoiseKind,
    x: f32,
    z: f32,
    width: f32,
    detail: u32,
    roughness: f32,
    seed: u32,
) -> f32 {
    let width = width.max(0.01);
    let layers = detail.clamp(1, 12);
    let roughness = roughness.clamp(0.0, 1.0);
    let (mut sum, mut total, mut amp, mut freq) = (0.0f32, 0.0f32, 1.0f32, 1.0 / width);
    for layer in 0..layers {
        let s = seed.wrapping_add(layer.wrapping_mul(1013));
        let (px, pz) = (x * freq, z * freq);
        let v = match kind {
            NoiseKind::SmoothHills => gradient(px, pz, s) * 0.5 + 0.5,
            NoiseKind::SharpRidges => {
                let r = 1.0 - gradient(px, pz, s).abs();
                r * r
            }
            NoiseKind::Puffy => gradient(px, pz, s).abs(),
            NoiseKind::Cells => cells(px, pz, s),
        };
        sum += v.clamp(0.0, 1.0) * amp;
        total += amp;
        amp *= roughness;
        freq *= 2.0;
    }
    if total > 0.0 { sum / total } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_in_range_and_varies() {
        for kind in NoiseKind::ALL {
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for i in 0..4000 {
                let (x, z) = ((i % 63) as f32 * 7.3, (i / 63) as f32 * 5.1);
                let v = layered(kind, x, z, 100.0, 5, 0.5, 3);
                assert!((0.0..=1.0).contains(&v), "{kind:?} {v}");
                lo = lo.min(v);
                hi = hi.max(v);
            }
            assert!(hi - lo > 0.3, "{kind:?} is too flat: {lo}..{hi}");
        }
    }

    #[test]
    fn noise_is_smooth_and_does_not_repeat() {
        let a = layered(NoiseKind::SmoothHills, 100.0, 50.0, 200.0, 3, 0.5, 1);
        let b = layered(NoiseKind::SmoothHills, 100.01, 50.0, 200.0, 3, 0.5, 1);
        assert!((a - b).abs() < 0.001);
        let far = layered(
            NoiseKind::SmoothHills,
            100.0 + 256.0 * 200.0,
            50.0,
            200.0,
            3,
            0.5,
            1,
        );
        assert_ne!(a, far);
    }
}
