//! Values that change over a particle's life, and values picked at random.
//!
//! Everything here is plain data: a list of keys, read with straight lines
//! between them. Unity's curves and gradients can hold exactly the same
//! shapes, so an effect looks the same once exported.

use serde::{Deserialize, Serialize};
use tf_core::Rng;

/// A number picked at random between `min` and `max` for each particle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Range {
    pub min: f32,
    pub max: f32,
}

impl Range {
    pub const fn new(min: f32, max: f32) -> Self {
        Self { min, max }
    }

    /// The same number for every particle.
    pub const fn fixed(v: f32) -> Self {
        Self { min: v, max: v }
    }

    pub fn sample(&self, rng: &mut Rng) -> f32 {
        if self.min == self.max {
            self.min
        } else {
            rng.range(self.min, self.max)
        }
    }

    pub fn mean(&self) -> f32 {
        (self.min + self.max) * 0.5
    }

    /// Keep `min` at or below `max`.
    pub fn sorted(self) -> Self {
        Self {
            min: self.min.min(self.max),
            max: self.min.max(self.max),
        }
    }
}

/// A whole number picked at random between `min` and `max` (both included).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountRange {
    pub min: u32,
    pub max: u32,
}

impl CountRange {
    pub const fn fixed(n: u32) -> Self {
        Self { min: n, max: n }
    }

    pub const fn new(min: u32, max: u32) -> Self {
        Self { min, max }
    }

    pub fn sample(&self, rng: &mut Rng) -> u32 {
        let (lo, hi) = (self.min.min(self.max), self.min.max(self.max));
        if lo == hi {
            lo
        } else {
            lo + (rng.next_u64() % u64::from(hi - lo + 1)) as u32
        }
    }
}

/// A line through keys. `t` runs from 0 (birth) to 1 (death).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    /// (time 0..1, value), sorted by time. Never empty.
    pub keys: Vec<(f32, f32)>,
}

impl Curve {
    /// Unity curves hold more, but past this a curve is hard to edit by hand.
    pub const MAX_KEYS: usize = 8;

    pub fn constant(v: f32) -> Self {
        Self {
            keys: vec![(0.0, v), (1.0, v)],
        }
    }

    pub fn linear(from: f32, to: f32) -> Self {
        Self {
            keys: vec![(0.0, from), (1.0, to)],
        }
    }

    pub fn from_keys(keys: &[(f32, f32)]) -> Self {
        let mut c = Self {
            keys: keys.to_vec(),
        };
        c.tidy();
        c
    }

    /// Sort keys, keep times inside 0..1 and never leave the curve empty.
    pub fn tidy(&mut self) {
        for k in &mut self.keys {
            k.0 = k.0.clamp(0.0, 1.0);
        }
        self.keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        if self.keys.is_empty() {
            self.keys.push((0.0, 1.0));
        }
        self.keys.truncate(Self::MAX_KEYS);
    }

    pub fn eval(&self, t: f32) -> f32 {
        let keys = &self.keys;
        let Some(first) = keys.first() else {
            return 1.0;
        };
        if t <= first.0 {
            return first.1;
        }
        for w in keys.windows(2) {
            let (a, b) = (w[0], w[1]);
            if t <= b.0 {
                let span = b.0 - a.0;
                if span <= f32::EPSILON {
                    return b.1;
                }
                return a.1 + (b.1 - a.1) * (t - a.0) / span;
            }
        }
        keys[keys.len() - 1].1
    }

    /// Largest value anywhere on the curve.
    pub fn max_value(&self) -> f32 {
        self.keys.iter().map(|k| k.1).fold(f32::MIN, f32::max)
    }

    /// Slope going into and out of each key, for Unity's tangents.
    pub fn tangents(&self) -> Vec<(f32, f32)> {
        let k = &self.keys;
        let slope = |i: usize, j: usize| {
            let dt = k[j].0 - k[i].0;
            if dt.abs() <= f32::EPSILON {
                0.0
            } else {
                (k[j].1 - k[i].1) / dt
            }
        };
        (0..k.len())
            .map(|i| {
                let into = if i > 0 { slope(i - 1, i) } else { 0.0 };
                let out = if i + 1 < k.len() {
                    slope(i, i + 1)
                } else {
                    0.0
                };
                (into, out)
            })
            .collect()
    }
}

/// Simple shapes offered by name in Simple view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveShape {
    Steady,
    Grow,
    Shrink,
    GrowThenShrink,
    PopThenFade,
}

impl CurveShape {
    pub const ALL: [CurveShape; 5] = [
        Self::Steady,
        Self::Grow,
        Self::Shrink,
        Self::GrowThenShrink,
        Self::PopThenFade,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Steady => "Steady",
            Self::Grow => "Grow",
            Self::Shrink => "Shrink",
            Self::GrowThenShrink => "Grow then shrink",
            Self::PopThenFade => "Pop then shrink slowly",
        }
    }

    pub fn curve(self) -> Curve {
        match self {
            Self::Steady => Curve::constant(1.0),
            Self::Grow => Curve::linear(0.2, 1.0),
            Self::Shrink => Curve::linear(1.0, 0.0),
            Self::GrowThenShrink => Curve::from_keys(&[(0.0, 0.0), (0.3, 1.0), (1.0, 0.0)]),
            Self::PopThenFade => Curve::from_keys(&[(0.0, 0.3), (0.1, 1.0), (1.0, 0.4)]),
        }
    }

    /// The shape this curve is, if it is one of the named ones.
    pub fn matching(curve: &Curve) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.curve() == *curve)
    }
}

/// A colour as red, green, blue and opacity, each 0..1, in sRGB like the
/// colour pickers in TerraForge and Unity.
pub type Colour = [f32; 4];

/// Colours along a line. `t` runs from 0 (birth) to 1 (death).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    /// (time 0..1, colour), sorted by time. Never empty.
    pub keys: Vec<(f32, Colour)>,
}

impl Gradient {
    /// Unity gradients hold at most 8 colour keys and 8 opacity keys.
    pub const MAX_KEYS: usize = 8;

    pub fn solid(c: Colour) -> Self {
        Self {
            keys: vec![(0.0, c), (1.0, c)],
        }
    }

    /// White that fades from fully seen to gone.
    pub fn fade_out() -> Self {
        Self::from_keys(&[(0.0, [1.0; 4]), (1.0, [1.0, 1.0, 1.0, 0.0])])
    }

    /// White that fades in quickly and out slowly.
    pub fn fade_in_out() -> Self {
        Self::from_keys(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.15, [1.0; 4]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ])
    }

    pub fn from_keys(keys: &[(f32, Colour)]) -> Self {
        let mut g = Self {
            keys: keys.to_vec(),
        };
        g.tidy();
        g
    }

    pub fn tidy(&mut self) {
        for k in &mut self.keys {
            k.0 = k.0.clamp(0.0, 1.0);
            for c in &mut k.1 {
                *c = c.clamp(0.0, 1.0);
            }
        }
        self.keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        if self.keys.is_empty() {
            self.keys.push((0.0, [1.0; 4]));
        }
        self.keys.truncate(Self::MAX_KEYS);
    }

    pub fn eval(&self, t: f32) -> Colour {
        let keys = &self.keys;
        let Some(first) = keys.first() else {
            return [1.0; 4];
        };
        if t <= first.0 {
            return first.1;
        }
        for w in keys.windows(2) {
            let (a, b) = (w[0], w[1]);
            if t <= b.0 {
                let span = b.0 - a.0;
                let f = if span <= f32::EPSILON {
                    1.0
                } else {
                    (t - a.0) / span
                };
                return std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * f);
            }
        }
        keys[keys.len() - 1].1
    }
}

/// Multiply two colours, part by part.
pub fn tint(a: Colour, b: Colour) -> Colour {
    std::array::from_fn(|i| a[i] * b[i])
}

/// Mix two colours. `f` = 0 gives `a`, 1 gives `b`.
pub fn mix(a: Colour, b: Colour, f: f32) -> Colour {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f)
}

/// A colour from a hex code such as 0x6FA8DC, fully seen.
pub const fn hex(rgb: u32) -> Colour {
    [
        ((rgb >> 16) & 0xFF) as f32 / 255.0,
        ((rgb >> 8) & 0xFF) as f32 / 255.0,
        (rgb & 0xFF) as f32 / 255.0,
        1.0,
    ]
}

/// The same colour with another opacity.
pub const fn with_alpha(c: Colour, a: f32) -> Colour {
    [c[0], c[1], c[2], a]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_reads_between_keys() {
        let c = Curve::from_keys(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)]);
        assert_eq!(c.eval(0.25), 0.5);
        assert_eq!(c.eval(0.5), 1.0);
        assert_eq!(c.eval(0.75), 0.5);
        assert_eq!(c.eval(-1.0), 0.0);
        assert_eq!(c.eval(2.0), 0.0);
    }

    #[test]
    fn curve_tidy_sorts_and_clamps() {
        let c = Curve::from_keys(&[(1.5, 2.0), (-0.5, 1.0)]);
        assert_eq!(c.keys, vec![(0.0, 1.0), (1.0, 2.0)]);
        let empty = Curve::from_keys(&[]);
        assert_eq!(empty.eval(0.3), 1.0);
    }

    #[test]
    fn tangents_are_slopes() {
        let c = Curve::from_keys(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)]);
        let t = c.tangents();
        assert_eq!(t[0], (0.0, 2.0));
        assert_eq!(t[1], (2.0, -2.0));
        assert_eq!(t[2], (-2.0, 0.0));
    }

    #[test]
    fn gradient_mixes_colours() {
        let g = Gradient::from_keys(&[(0.0, [0.0, 0.0, 0.0, 1.0]), (1.0, [1.0, 0.5, 0.0, 0.0])]);
        let mid = g.eval(0.5);
        assert_eq!(mid, [0.5, 0.25, 0.0, 0.5]);
    }

    #[test]
    fn gradient_keeps_at_most_eight_keys() {
        let keys: Vec<_> = (0..12).map(|i| (i as f32 / 11.0, [1.0; 4])).collect();
        assert_eq!(Gradient::from_keys(&keys).keys.len(), 8);
    }

    #[test]
    fn ranges_stay_inside() {
        let mut rng = Rng::new(4);
        let r = Range::new(2.0, 3.0);
        let c = CountRange::new(3, 5);
        for _ in 0..1000 {
            let v = r.sample(&mut rng);
            assert!((2.0..=3.0).contains(&v));
            let n = c.sample(&mut rng);
            assert!((3..=5).contains(&n));
        }
        assert_eq!(Range::fixed(4.0).sample(&mut rng), 4.0);
    }

    #[test]
    fn named_shapes_are_found_again() {
        for s in CurveShape::ALL {
            assert_eq!(CurveShape::matching(&s.curve()), Some(s));
        }
    }

    #[test]
    fn hex_reads_colours() {
        assert_eq!(hex(0xFF0000), [1.0, 0.0, 0.0, 1.0]);
    }
}
