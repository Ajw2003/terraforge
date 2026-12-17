//! Noise that repeats exactly across a texture, so every map tiles.
//!
//! Each function takes a position in lattice cells and a period in cells.
//! Positions are wrapped by the period before hashing, so the noise at
//! `x` and `x + period` is the same.

/// A random number from 0 to 1 for a lattice point and a seed.
pub fn hash(ix: i32, iy: i32, seed: u32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(0x8da6_b343)
        ^ (iy as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Two random numbers from 0 to 1.
pub fn hash2(ix: i32, iy: i32, seed: u32) -> [f32; 2] {
    [hash(ix, iy, seed), hash(ix, iy, seed ^ 0x9e37_79b9)]
}

fn wrap(i: i32, period: i32) -> i32 {
    if period > 0 { i.rem_euclid(period) } else { i }
}

fn smooth(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth value noise, 0..1.
pub fn value(p: [f32; 2], period: [i32; 2], seed: u32) -> f32 {
    let (x0, y0) = (p[0].floor(), p[1].floor());
    let (fx, fy) = (smooth(p[0] - x0), smooth(p[1] - y0));
    let (x0, y0) = (x0 as i32, y0 as i32);
    let h = |dx: i32, dy: i32| hash(wrap(x0 + dx, period[0]), wrap(y0 + dy, period[1]), seed);
    lerp(lerp(h(0, 0), h(1, 0), fx), lerp(h(0, 1), h(1, 1), fx), fy)
}

/// Blocky noise: one random value per cell, 0..1.
pub fn blocks(p: [f32; 2], period: [i32; 2], seed: u32) -> f32 {
    hash(
        wrap(p[0].floor() as i32, period[0]),
        wrap(p[1].floor() as i32, period[1]),
        seed,
    )
}

/// Gradient (Perlin) noise, about -1..1.
pub fn gradient(p: [f32; 2], period: [i32; 2], seed: u32) -> f32 {
    let (x0, y0) = (p[0].floor(), p[1].floor());
    let (fx, fy) = (p[0] - x0, p[1] - y0);
    let (x0, y0) = (x0 as i32, y0 as i32);
    let g = |dx: i32, dy: i32| {
        let a =
            hash(wrap(x0 + dx, period[0]), wrap(y0 + dy, period[1]), seed) * std::f32::consts::TAU;
        let (gx, gy) = (a.cos(), a.sin());
        gx * (fx - dx as f32) + gy * (fy - dy as f32)
    };
    let (u, v) = (smooth(fx), smooth(fy));
    lerp(lerp(g(0, 0), g(1, 0), u), lerp(g(0, 1), g(1, 1), u), v) * std::f32::consts::SQRT_2
}

/// Distances to the nearest and second-nearest random point, in cells,
/// and a random number for the nearest point's cell.
pub fn cells(p: [f32; 2], period: [i32; 2], seed: u32, jitter: f32) -> (f32, f32, f32) {
    let (cx, cy) = (p[0].floor() as i32, p[1].floor() as i32);
    let mut f1 = f32::MAX;
    let mut f2 = f32::MAX;
    let mut id = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (ix, iy) = (cx + dx, cy + dy);
            let (wx, wy) = (wrap(ix, period[0]), wrap(iy, period[1]));
            let o = hash2(wx, wy, seed);
            let px = ix as f32 + 0.5 + (o[0] - 0.5) * jitter;
            let py = iy as f32 + 0.5 + (o[1] - 0.5) * jitter;
            let d = ((px - p[0]).powi(2) + (py - p[1]).powi(2)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
                id = hash(wx, wy, seed ^ 0x5bd1_e995);
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2, id)
}

/// The kinds of noise a Noise node can make.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NoiseKind {
    /// Soft rolling blobs (value noise in layers).
    Clouds,
    /// Perlin noise in layers: smooth, even hills.
    Perlin,
    /// Sharp ridges like mountain crests or cracks.
    Ridges,
    /// One flat random grey per square: specks and grain.
    Speckles,
    /// Bubbly cells (distance to random points).
    Cells,
}

impl NoiseKind {
    pub const ALL: [NoiseKind; 5] = [
        Self::Clouds,
        Self::Perlin,
        Self::Ridges,
        Self::Speckles,
        Self::Cells,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Clouds => "Clouds",
            Self::Perlin => "Perlin",
            Self::Ridges => "Ridges",
            Self::Speckles => "Speckles",
            Self::Cells => "Cells",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Clouds => "Soft rolling blobs. Good for dirt, stains and colour changes.",
            Self::Perlin => "Smooth even hills. Good for gentle bumps.",
            Self::Ridges => "Sharp lines like cracks, veins or mountain crests.",
            Self::Speckles => {
                "One random grey per tiny square. Good for grain, sand and paper fibres."
            }
            Self::Cells => "Bubbly cells. Good for pebbles, leather and dried mud.",
        }
    }
}

/// Layered noise at `(u, v)` (0..1 across the texture), 0..1.
/// `scale` is how many cells fit across and down (whole numbers, so the
/// noise tiles). Each layer of `detail` doubles the scale; `roughness` is
/// how strong each finer layer is compared with the one before.
pub fn layered(
    kind: NoiseKind,
    u: f32,
    v: f32,
    scale: [u32; 2],
    detail: u32,
    roughness: f32,
    seed: u32,
) -> f32 {
    let mut sum = 0.0;
    let mut total = 0.0;
    let mut amp = 1.0;
    let mut s = [scale[0].max(1) as i32, scale[1].max(1) as i32];
    for layer in 0..detail.clamp(1, 10) {
        let p = [u * s[0] as f32, v * s[1] as f32];
        let layer_seed = seed.wrapping_add(layer.wrapping_mul(1013));
        let n = match kind {
            NoiseKind::Clouds => value(p, s, layer_seed),
            NoiseKind::Perlin => gradient(p, s, layer_seed) * 0.5 + 0.5,
            NoiseKind::Ridges => 1.0 - gradient(p, s, layer_seed).abs(),
            NoiseKind::Speckles => blocks(p, s, layer_seed),
            NoiseKind::Cells => cells(p, s, layer_seed, 1.0).0.min(1.0),
        };
        sum += n * amp;
        total += amp;
        amp *= roughness.clamp(0.0, 1.0);
        s = [s[0].saturating_mul(2), s[1].saturating_mul(2)];
    }
    let mut out = if total > 0.0 { sum / total } else { 0.0 };
    if kind == NoiseKind::Ridges {
        out = out * out;
    }
    out.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_tiles_and_stays_in_range() {
        for kind in NoiseKind::ALL {
            for i in 0..50 {
                let v = i as f32 / 50.0;
                let a = layered(kind, 0.0, v, [3, 5], 4, 0.5, 7);
                let b = layered(kind, 1.0, v, [3, 5], 4, 0.5, 7);
                assert!((a - b).abs() < 1e-4, "{kind:?} does not tile across");
                let c = layered(kind, v, 0.0, [3, 5], 4, 0.5, 7);
                let d = layered(kind, v, 1.0, [3, 5], 4, 0.5, 7);
                assert!((c - d).abs() < 1e-4, "{kind:?} does not tile down");
                assert!((0.0..=1.0).contains(&a));
            }
        }
    }

    #[test]
    fn seeds_change_the_noise() {
        let a = layered(NoiseKind::Clouds, 0.3, 0.4, [4, 4], 3, 0.5, 1);
        let b = layered(NoiseKind::Clouds, 0.3, 0.4, [4, 4], 3, 0.5, 2);
        assert_ne!(a, b);
    }
}
