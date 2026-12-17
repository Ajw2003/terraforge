//! Waves: a sum of four Gerstner waves whose size, length and direction
//! come from the look and the wind. The same numbers go to the GPU and to
//! Unity, so the surface moves the same everywhere.

use crate::{GRAVITY, WaterLook};
use std::f32::consts::TAU;
use tf_core::glam::{Vec2, Vec3};

/// How many waves are added together.
pub const WAVE_COUNT: usize = 4;

/// The weather the water reacts to. Field names and meanings follow
/// `WeatherState` in tf_weather (see weather-state notes): fill it with
/// `wind_dir`, `wind_speed`, `gusts`, `rain` and `seconds` from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterWeather {
    /// Unit (x, z) direction the wind blows toward.
    pub wind_dir: Vec2,
    /// Steady wind, m/s.
    pub wind_speed: f32,
    /// 0..1, how much the wind rises and falls.
    pub gusts: f32,
    /// 0..1, rain falling now.
    pub rain: f32,
    /// Animation clock in seconds. Frozen while Reduce motion is on.
    pub seconds: f32,
}

impl Default for WaterWeather {
    fn default() -> Self {
        Self {
            wind_dir: Vec2::new(0.0, 1.0),
            wind_speed: 0.0,
            gusts: 0.0,
            rain: 0.0,
            seconds: 0.0,
        }
    }
}

/// One Gerstner wave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    /// Unit (x, z) direction the wave travels.
    pub dir: Vec2,
    /// Height from the middle to the crest, metres.
    pub amplitude: f32,
    /// Crest to crest, metres.
    pub wavelength: f32,
    /// Sideways pull toward the crest, 0 (round) .. 1 (sharp, the most
    /// that never folds over).
    pub steepness: f32,
    /// Travel speed, m/s (deep-water speed for its length).
    pub speed: f32,
}

impl Wave {
    pub fn k(&self) -> f32 {
        TAU / self.wavelength
    }
}

/// Share of the total height, length, and turn from the main direction
/// (degrees) of each wave. Shorter waves are smaller and spread out more.
const SHARE: [(f32, f32, f32); WAVE_COUNT] = [
    (0.45, 1.00, 0.0),
    (0.27, 0.61, 27.0),
    (0.17, 0.39, -38.0),
    (0.11, 0.24, 61.0),
];

/// Extra wave height the wind adds over open water, per (m/s)², metres.
pub const WIND_HEIGHT_PER_SPEED2: f32 = 0.004;
/// The most height the wind can add, metres.
pub const WIND_HEIGHT_MAX: f32 = 1.0;

/// The four waves for a look in this weather. `flow` is the river's flow
/// direction, or zero for a lake; river waves follow the flow.
pub fn waves(look: &WaterLook, weather: &WaterWeather, flow: Vec2) -> [Wave; WAVE_COUNT] {
    let wind = weather.wind_speed.max(0.0);
    let height = look.wave_height
        + look.wind_response * (WIND_HEIGHT_PER_SPEED2 * wind * wind).min(WIND_HEIGHT_MAX);
    // Wind makes longer waves as well as taller ones.
    let length = look.wave_length * (1.0 + look.wind_response * wind / 8.0);
    let main = if flow.length_squared() > 1e-6 {
        flow.normalize()
    } else if wind > 0.1 && weather.wind_dir.length_squared() > 1e-6 {
        weather.wind_dir.normalize()
    } else {
        // No wind: a gentle swell from a fixed direction.
        Vec2::new(0.6, 0.8)
    };

    let mut out = SHARE.map(|(h, l, turn)| {
        let wavelength = (length * l).max(0.05);
        Wave {
            dir: Vec2::from_angle(turn.to_radians()).rotate(main),
            amplitude: height * h,
            wavelength,
            steepness: 0.0,
            speed: (GRAVITY * wavelength / TAU).sqrt(),
        }
    });
    // Steepness: as asked, but never so much that crests fold over
    // (the sum of k * A * Q must stay below 1).
    let sum_ka: f32 = out.iter().map(|w| w.k() * w.amplitude).sum();
    let q = if sum_ka > 1e-6 {
        look.choppiness.min(0.9 / sum_ka)
    } else {
        look.choppiness
    };
    for w in &mut out {
        w.steepness = q;
    }
    out
}

/// How far the surface point that started at rest at (x, z) has moved at
/// time `t`: sideways (x, z) and up (y), metres. Also returns the normal.
/// This is the vertex shader's maths; `docs/WATER.md` has it in HLSL.
pub fn surface_offset(waves: &[Wave; WAVE_COUNT], x: f32, z: f32, t: f32) -> (Vec3, Vec3) {
    let mut offset = Vec3::ZERO;
    let mut n = Vec3::new(0.0, 1.0, 0.0);
    for w in waves {
        let k = w.k();
        let theta = k * (w.dir.x * x + w.dir.y * z) - k * w.speed * t;
        let (s, c) = theta.sin_cos();
        let qa = w.steepness * w.amplitude;
        offset.x += w.dir.x * qa * c;
        offset.z += w.dir.y * qa * c;
        offset.y += w.amplitude * s;
        let ka = k * w.amplitude;
        n.x -= w.dir.x * ka * c;
        n.z -= w.dir.y * ka * c;
        n.y -= w.steepness * ka * s;
    }
    (offset, n.normalize_or(Vec3::Y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preset;

    fn calm() -> WaterLook {
        preset("Calm lake").unwrap().look()
    }

    fn height(ws: &[Wave; WAVE_COUNT]) -> f32 {
        ws.iter().map(|w| w.amplitude).sum()
    }

    #[test]
    fn wind_makes_taller_longer_waves_that_follow_it() {
        let look = calm();
        let still = waves(&look, &WaterWeather::default(), Vec2::ZERO);
        let windy = WaterWeather {
            wind_dir: Vec2::new(1.0, 0.0),
            wind_speed: 10.0,
            ..Default::default()
        };
        let blown = waves(&look, &windy, Vec2::ZERO);
        assert!((height(&still) - look.wave_height).abs() < 1e-5);
        assert!(height(&blown) > height(&still) * 5.0);
        assert!(blown[0].wavelength > still[0].wavelength);
        assert!(blown[0].dir.abs_diff_eq(Vec2::X, 1e-5));
    }

    #[test]
    fn rivers_follow_the_flow_not_the_wind() {
        let windy = WaterWeather {
            wind_dir: Vec2::new(1.0, 0.0),
            wind_speed: 10.0,
            ..Default::default()
        };
        let ws = waves(&calm(), &windy, Vec2::new(0.0, -2.0));
        assert!(ws[0].dir.abs_diff_eq(Vec2::new(0.0, -1.0), 1e-5));
    }

    #[test]
    fn crests_never_fold_over() {
        let mut look = preset("Stormy lake").unwrap().look();
        look.choppiness = 1.0;
        let gale = WaterWeather {
            wind_speed: 30.0,
            ..Default::default()
        };
        let ws = waves(&look, &gale, Vec2::ZERO);
        let sum: f32 = ws.iter().map(|w| w.k() * w.amplitude * w.steepness).sum();
        assert!(sum < 1.0, "{sum}");
    }

    #[test]
    fn longer_waves_travel_faster() {
        let ws = waves(&calm(), &WaterWeather::default(), Vec2::ZERO);
        assert!(ws[0].speed > ws[3].speed);
        // Deep water: a 6 m wave moves at about 3 m/s.
        assert!((ws[0].speed - 3.06).abs() < 0.05, "{}", ws[0].speed);
    }

    #[test]
    fn no_waves_means_a_flat_surface() {
        let mut look = calm();
        look.wave_height = 0.0;
        let ws = waves(&look, &WaterWeather::default(), Vec2::ZERO);
        let (off, n) = surface_offset(&ws, 3.0, 4.0, 2.0);
        assert_eq!(off, Vec3::ZERO);
        assert!(n.abs_diff_eq(Vec3::Y, 1e-6));
    }

    #[test]
    fn surface_rises_and_falls_within_the_wave_height() {
        let ws = waves(
            &calm(),
            &WaterWeather {
                wind_speed: 8.0,
                ..Default::default()
            },
            Vec2::ZERO,
        );
        let total = height(&ws);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..200 {
            let (off, n) = surface_offset(&ws, i as f32 * 0.37, 1.0, i as f32 * 0.05);
            lo = lo.min(off.y);
            hi = hi.max(off.y);
            assert!(n.y > 0.0);
        }
        assert!(hi <= total + 1e-5 && lo >= -total - 1e-5);
        assert!(hi - lo > total * 0.5);
    }
}
