//! The numbers the water shader reads. The Unity port sets the same values
//! with the same names (see `docs/WATER.md`, "Shader inputs").

use crate::{MAX_RIPPLES, Ripples, WAVE_COUNT, WaterLook, WaterStyle, Wave};
use bytemuck::{Pod, Zeroable};

/// Per lake or river. Matches `Body` in water.wgsl (12 vec4, 192 bytes).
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
    /// x: steepness (same for every wave). yzw: unused.
    pub wave_shape: [f32; 4],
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
        }
    }
}

/// Impact rings for one frame. Wind, rain and the clock come from the
/// weather uniform the renderer already has.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Conditions {
    /// Impact rings: x, z, age (s), strength (0 = empty slot).
    pub ripples: [[f32; 4]; MAX_RIPPLES],
}

impl Conditions {
    /// `now` is the water clock (the weather clock, frozen when motion is
    /// reduced); `still` shows every ring at one fixed age.
    pub fn new(ripples: &Ripples, now: f32, still: bool) -> Self {
        Self {
            ripples: ripples.gpu(now, still),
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
        assert_eq!(std::mem::size_of::<BodyUniforms>(), 12 * 16);
        assert_eq!(std::mem::size_of::<Conditions>(), MAX_RIPPLES * 16);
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
