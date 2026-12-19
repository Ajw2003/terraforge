//! The numbers the water shader reads. The Unity port sets the same values
//! with the same names (see `docs/WATER.md`, "Shader inputs").

use crate::{MAX_RIPPLES, Ripples, WAVE_COUNT, WaterLook, WaterStyle, Wave};
use bytemuck::{Pod, Zeroable};
use std::f64::consts::TAU;

/// The clock the shader's small waves, foam and rain use goes back to 0
/// after this many seconds, so its numbers stay small enough for the GPU's
/// 32-bit maths. Rain (0.9 rings a second) and the shore foam bands (a
/// quarter turn a second) line up again exactly at the wrap.
pub const CLOCK_WRAP: f32 = 3600.0;
/// Seconds before the wrap over which the small waves after it are mixed in,
/// so they never jump.
pub const CLOCK_FADE: f32 = 8.0;

/// Per lake or river. Matches `Body` in water.wgsl (13 vec4, 208 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct BodyUniforms {
    /// rgb: shallow colour. a: clearness (m).
    pub shallow: [f32; 4],
    /// rgb: deep colour. a: foam amount.
    pub deep: [f32; 4],
    /// x: foam width (m). y: reflections. z: refraction. w: ripples.
    pub params: [f32; 4],
    /// x: style (0 realistic, 1 ink). y: ink lines. z: ink tones. w: flow speed (m/s).
    pub ink: [f32; 4],
    /// rgb: ink colour.
    pub ink_color: [f32; 4],
    /// rgb: paper colour.
    pub paper: [f32; 4],
    /// Per wave: x, z direction, amplitude (m), wavelength (m).
    pub waves: [[f32; 4]; WAVE_COUNT],
    /// Speed (m/s) of each wave.
    pub wave_speed: [f32; 4],
    /// x: steepness (same for every wave). y: mesh spacing (m), 0 = not
    /// known; the vertex shader leaves out waves too short for it. zw: unused.
    pub wave_shape: [f32; 4],
    /// How far each wave has travelled, as an angle 0..2pi
    /// ([`BodyUniforms::at`]).
    pub wave_phase: [f32; 4],
}

impl BodyUniforms {
    pub fn new(look: &WaterLook, waves: &[Wave; WAVE_COUNT]) -> Self {
        let rgb = |c: [f32; 3], a: f32| [c[0], c[1], c[2], a];
        Self {
            shallow: rgb(look.shallow_color, look.clearness.max(0.1)),
            deep: rgb(look.deep_color, look.foam),
            params: [
                look.foam_width,
                look.reflections,
                look.refraction,
                look.ripples,
            ],
            ink: [
                match look.style {
                    WaterStyle::Realistic => 0.0,
                    WaterStyle::Ink => 1.0,
                },
                look.ink_lines,
                look.ink_tones.clamp(2, 8) as f32,
                look.flow_speed,
            ],
            ink_color: rgb(look.ink_color, 1.0),
            paper: rgb(look.paper_color, 1.0),
            waves: waves.map(|w| [w.dir.x, w.dir.y, w.amplitude, w.wavelength]),
            wave_speed: [
                waves[0].speed,
                waves[1].speed,
                waves[2].speed,
                waves[3].speed,
            ],
            wave_shape: [waves[0].steepness, 0.0, 0.0, 0.0],
            wave_phase: [0.0; 4],
        }
    }

    /// The waves at clock `seconds`, on a mesh whose points are `spacing`
    /// metres apart ([`crate::WaterMesh::spacing`]). The angles are worked out
    /// here in double precision: in the shader, wave number times speed times
    /// a clock of a few hours is too big a number for 32 bits and the waves
    /// break up into blocks. River waves also travel downstream at the flow
    /// speed (the shader turns each wave into the local flow, so its speed
    /// along the flow is the flow speed times its direction's x).
    pub fn at(mut self, seconds: f32, river: bool, spacing: f32) -> Self {
        let t = f64::from(seconds);
        let flow = if river { f64::from(self.ink[3]) } else { 0.0 };
        for i in 0..WAVE_COUNT {
            let [dir_x, _, _, wavelength] = self.waves[i].map(f64::from);
            let k = TAU / wavelength.max(0.05);
            let speed = f64::from(self.wave_speed[i]) + flow * dir_x;
            self.wave_phase[i] = (k * speed * t).rem_euclid(TAU) as f32;
        }
        self.wave_shape[1] = spacing.max(0.0);
        self
    }
}

/// Impact rings and the water's clock for one frame. Wind and rain come
/// from the weather uniform the renderer already has.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Conditions {
    /// Impact rings: x, z, age (s), strength (0 = empty slot).
    pub ripples: [[f32; 4]; MAX_RIPPLES],
    /// x: the clock wrapped to [`CLOCK_WRAP`]. y: 0..1, how much of the
    /// pattern after the wrap to mix in. zw: unused.
    pub clock: [f32; 4],
}

/// The water clock as the shader takes it: wrapped, and how far into the
/// fade before the wrap.
pub fn water_clock(now: f32) -> [f32; 4] {
    let t = f64::from(now).rem_euclid(f64::from(CLOCK_WRAP)) as f32;
    let x = ((t - (CLOCK_WRAP - CLOCK_FADE)) / CLOCK_FADE).clamp(0.0, 1.0);
    [t, x * x * (3.0 - 2.0 * x), 0.0, 0.0]
}

impl Conditions {
    /// `now` is the water clock (the weather clock, frozen when motion is
    /// reduced); `still` shows every ring at one fixed age.
    pub fn new(ripples: &Ripples, now: f32, still: bool) -> Self {
        Self {
            ripples: ripples.gpu(now, still),
            clock: water_clock(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WaterWeather, preset, waves};
    use tf_core::glam::Vec2;

    #[test]
    fn sizes_match_the_shader() {
        assert_eq!(std::mem::size_of::<BodyUniforms>(), 13 * 16);
        assert_eq!(std::mem::size_of::<Conditions>(), (MAX_RIPPLES + 1) * 16);
    }

    #[test]
    fn wave_angles_stay_small_and_match_the_clock() {
        let look = preset("Stormy lake").unwrap().look();
        let ws = waves(&look, &WaterWeather::default(), Vec2::ZERO);
        // After 30 hours the shader's angles are still 0..2pi and agree with
        // the plain sum (worked out in double precision).
        let t = 30.0 * 3600.0 + 0.25;
        let u = BodyUniforms::new(&look, &ws).at(t, false, 1.0);
        for (i, w) in ws.iter().enumerate() {
            let phase = u.wave_phase[i];
            assert!((0.0..=std::f32::consts::TAU).contains(&phase));
            let k = TAU / f64::from(w.wavelength);
            let want = (k * f64::from(w.speed) * f64::from(t)).rem_euclid(TAU);
            assert!(
                (f64::from(phase) - want).abs() < 1e-3,
                "{i}: {phase} vs {want}"
            );
        }
        assert_eq!(u.wave_shape[1], 1.0);
    }

    #[test]
    fn river_waves_also_travel_with_the_flow() {
        let look = preset("River").unwrap().look();
        let ws = waves(&look, &WaterWeather::default(), Vec2::X);
        let lake = BodyUniforms::new(&look, &ws).at(10.0, false, 1.0);
        let river = BodyUniforms::new(&look, &ws).at(10.0, true, 1.0);
        let w = ws[0];
        let extra = (f64::from(w.k()) * f64::from(look.flow_speed) * f64::from(w.dir.x) * 10.0)
            .rem_euclid(TAU) as f32;
        let d = (river.wave_phase[0] - lake.wave_phase[0]).rem_euclid(std::f32::consts::TAU);
        assert!((d - extra).abs() < 1e-3, "{d} vs {extra}");
    }

    #[test]
    fn clock_wraps_with_a_fade_just_before() {
        assert_eq!(water_clock(10.0), [10.0, 0.0, 0.0, 0.0]);
        let [t, fade, ..] = water_clock(3.0 * 3600.0 + 100.0);
        assert!((t - 100.0).abs() < 1e-3 && fade == 0.0);
        let [t, fade, ..] = water_clock(CLOCK_WRAP - CLOCK_FADE * 0.5);
        assert!((t - (CLOCK_WRAP - CLOCK_FADE * 0.5)).abs() < 1e-3);
        assert!((fade - 0.5).abs() < 1e-3);
        // Rain (0.9 rings a second) and the foam bands (a quarter turn a
        // second) are where they were when the clock goes back to 0.
        assert_eq!((CLOCK_WRAP * 0.9).fract(), 0.0);
        assert_eq!((CLOCK_WRAP * 0.25).fract(), 0.0);
    }

    #[test]
    fn ink_style_and_waves_are_packed() {
        let look = preset("Stylised ink water").unwrap().look();
        let ws = waves(&look, &WaterWeather::default(), Vec2::ZERO);
        let u = BodyUniforms::new(&look, &ws);
        assert_eq!(u.ink[0], 1.0);
        assert_eq!(u.ink[2], 4.0);
        assert_eq!(u.waves[1][2], ws[1].amplitude);
        assert_eq!(u.wave_speed[3], ws[3].speed);
        assert_eq!(u.shallow[3], look.clearness);
    }
}
