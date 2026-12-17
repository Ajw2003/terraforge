use tf_core::Rng;

/// How big each placed object is. Sizes are multiples of the object's own
/// size: 1 is as made, 2 is twice as big.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SizeMode {
    /// Every object the same size.
    #[default]
    Fixed,
    /// Any size between the smallest and largest, all equally likely.
    Random,
    /// Most objects near the usual size, a few bigger or smaller, never past
    /// the smallest or largest.
    ClampedRandom,
}

impl SizeMode {
    pub const ALL: [SizeMode; 3] = [Self::Fixed, Self::Random, Self::ClampedRandom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Fixed => "Fixed size",
            Self::Random => "Random size",
            Self::ClampedRandom => "Clamped random size",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Fixed => "Every object is the same size.",
            Self::Random => {
                "Each object gets any size between Smallest and Largest, all equally likely."
            }
            Self::ClampedRandom => {
                "Most objects are close to the Usual size and a few are bigger or smaller, but never past Smallest or Largest."
            }
        }
    }
}

/// Every size value is kept, so switching modes never loses what you set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizeSettings {
    pub mode: SizeMode,
    /// Fixed size.
    pub fixed: f32,
    /// Lower limit for Random and Clamped random.
    pub smallest: f32,
    /// Upper limit for Random and Clamped random.
    pub largest: f32,
    /// Clamped random: the size most objects are near.
    pub usual: f32,
    /// Clamped random: how far sizes usually spread from Usual, as a share of
    /// it (0.2 means most are within 20%).
    pub variation: f32,
}

impl Default for SizeSettings {
    fn default() -> Self {
        Self {
            mode: SizeMode::Fixed,
            fixed: 1.0,
            smallest: 0.7,
            largest: 1.4,
            usual: 1.0,
            variation: 0.15,
        }
    }
}

/// Nothing is made smaller than this, so no object vanishes.
pub const MIN_SIZE: f32 = 0.01;

impl SizeSettings {
    /// The lower and upper limits, in order, whatever order they were typed in.
    pub fn limits(&self) -> (f32, f32) {
        let (a, b) = (self.smallest.max(MIN_SIZE), self.largest.max(MIN_SIZE));
        (a.min(b), a.max(b))
    }

    /// Pick a size for one object.
    pub fn sample(&self, rng: &mut Rng) -> f32 {
        match self.mode {
            SizeMode::Fixed => self.fixed.max(MIN_SIZE),
            SizeMode::Random => {
                let (lo, hi) = self.limits();
                rng.range(lo, hi)
            }
            SizeMode::ClampedRandom => {
                let (lo, hi) = self.limits();
                let s = self.usual * (1.0 + self.variation * rng.normal());
                s.clamp(lo, hi)
            }
        }
    }

    /// The smallest and largest sizes this setting can give.
    pub fn span(&self) -> (f32, f32) {
        match self.mode {
            SizeMode::Fixed => {
                let f = self.fixed.max(MIN_SIZE);
                (f, f)
            }
            SizeMode::Random | SizeMode::ClampedRandom => self.limits(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(s: &SizeSettings, n: usize) -> Vec<f32> {
        let mut rng = Rng::new(9);
        (0..n).map(|_| s.sample(&mut rng)).collect()
    }

    #[test]
    fn fixed_is_always_the_same() {
        let s = SizeSettings {
            fixed: 1.7,
            ..Default::default()
        };
        assert!(samples(&s, 100).iter().all(|&v| v == 1.7));
    }

    #[test]
    fn random_spreads_evenly_between_limits() {
        let s = SizeSettings {
            mode: SizeMode::Random,
            smallest: 0.5,
            largest: 1.5,
            ..Default::default()
        };
        let v = samples(&s, 10_000);
        assert!(v.iter().all(|&x| (0.5..=1.5).contains(&x)));
        // Even spread: about a quarter in each quarter of the range.
        let low_quarter = v.iter().filter(|&&x| x < 0.75).count();
        assert!((2_200..2_800).contains(&low_quarter), "{low_quarter}");
    }

    #[test]
    fn limits_typed_backwards_still_work() {
        let s = SizeSettings {
            mode: SizeMode::Random,
            smallest: 2.0,
            largest: 1.0,
            ..Default::default()
        };
        assert!(samples(&s, 500).iter().all(|&x| (1.0..=2.0).contains(&x)));
    }

    #[test]
    fn clamped_random_stays_in_limits_and_gathers_near_usual() {
        let s = SizeSettings {
            mode: SizeMode::ClampedRandom,
            smallest: 0.5,
            largest: 1.5,
            usual: 1.0,
            variation: 0.2,
            ..Default::default()
        };
        let v = samples(&s, 10_000);
        assert!(v.iter().all(|&x| (0.5..=1.5).contains(&x)));
        let near = v.iter().filter(|&&x| (0.8..=1.2).contains(&x)).count();
        // Bell curve: about 68% within one spread of usual (even spread would give 40%).
        assert!(near > 6_000, "{near}");
        // Big variation piles up at the limits instead of going past them.
        let wide = SizeSettings {
            variation: 2.0,
            ..s
        };
        let w = samples(&wide, 2_000);
        assert!(w.iter().all(|&x| (0.5..=1.5).contains(&x)));
        assert!(w.contains(&1.5) && w.contains(&0.5));
    }
}
