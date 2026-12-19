//! Small building blocks for making sounds: a repeatable random number
//! source and simple filters. Used by weather sound and the sound maker.

use crate::data::RATE;

/// Repeatable noise: the same seed always gives the same numbers.
#[derive(Clone, Debug)]
pub struct Noise(u64);

impl Noise {
    pub fn new(seed: u64) -> Self {
        // Never zero, or the generator sticks.
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// 0 to 1.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// -1 to 1.
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// Between `a` and `b`.
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

/// A one-pole low-pass filter: lets through sound below `cutoff` hertz.
#[derive(Clone, Debug)]
pub struct LowPass {
    a: f32,
    y: f32,
}

impl LowPass {
    pub fn new(cutoff: f32) -> Self {
        let mut f = Self { a: 0.0, y: 0.0 };
        f.set(cutoff);
        f
    }

    pub fn set(&mut self, cutoff: f32) {
        let c = cutoff.clamp(1.0, RATE as f32 * 0.45);
        self.a = 1.0 - (-2.0 * std::f32::consts::PI * c / RATE as f32).exp();
    }

    pub fn run(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
}

/// A one-pole high-pass filter: lets through sound above `cutoff` hertz.
#[derive(Clone, Debug)]
pub struct HighPass {
    low: LowPass,
}

impl HighPass {
    pub fn new(cutoff: f32) -> Self {
        Self {
            low: LowPass::new(cutoff),
        }
    }

    pub fn set(&mut self, cutoff: f32) {
        self.low.set(cutoff);
    }

    pub fn run(&mut self, x: f32) -> f32 {
        x - self.low.run(x)
    }
}

/// A band-pass filter (two-pole, constant peak) around `centre` hertz.
#[derive(Clone, Debug)]
pub struct BandPass {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BandPass {
    /// `q`: higher is narrower (0.5 wide, 5 narrow).
    pub fn new(centre: f32, q: f32) -> Self {
        let w = 2.0 * std::f32::consts::PI * centre.clamp(10.0, RATE as f32 * 0.45) / RATE as f32;
        let alpha = w.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b2: -alpha / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Turns `frames` into a loop that joins without a click: the extra
/// `overlap` frames at the end are faded into the start. `frames` must be
/// at least `overlap` longer than the loop wanted.
pub fn make_seamless(mut frames: Vec<[f32; 2]>, overlap: usize) -> Vec<[f32; 2]> {
    if frames.len() <= overlap * 2 || overlap == 0 {
        return frames;
    }
    let len = frames.len() - overlap;
    for i in 0..overlap {
        let t = i as f32 / overlap as f32;
        // Equal-power fade, so noise keeps its loudness through the join.
        let (a, b) = (
            (t * std::f32::consts::FRAC_PI_2).sin(),
            (t * std::f32::consts::FRAC_PI_2).cos(),
        );
        let tail = frames[len + i];
        for (c, v) in frames[i].iter_mut().enumerate() {
            *v = *v * a + tail[c] * b;
        }
    }
    frames.truncate(len);
    frames
}

/// Soft limit: leaves sound under 0.8 alone and bends anything louder
/// smoothly so it never reaches 1.
pub fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 {
        x
    } else {
        x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh() * 0.999)
    }
}
