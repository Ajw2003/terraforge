//! Sky, time of day, clouds, fog, rain, snow and wind.
//!
//! Two halves:
//! - [`WeatherSettings`]: what the user sets. Saved and undoable.
//! - [`WeatherState`]: what terrain, foliage and the renderer read, worked
//!   out from the settings once per frame.
//!
//! No windows or GPU here, so it is easy to test. [`WGSL`] gives shaders the
//! same wind, fog and wet/snow maths.

/// `weather.json` for Unity and back.
pub mod export;
mod settings;
mod state;

pub use settings::{TimePreset, WeatherPreset, WeatherSettings, clock, compass_word, wind_word};
pub use state::{WeatherState, WeatherUniforms, compass_dir};

/// The `Weather` uniform struct and helper functions for WGSL shaders.
pub const WGSL: &str = include_str!("weather.wgsl");

/// How much snow shows (0..1) where `amount` of snow meets a patch of noise
/// `blotch` (0..1), with a soft edge `soft` wide. None at all when `amount`
/// is 0. Same as `snow_mask` in weather.wgsl, which the ground, object and
/// plant shaders use.
pub fn snow_mask(amount: f32, blotch: f32, soft: f32) -> f32 {
    let lo = (blotch - soft).max(0.0);
    let hi = blotch + soft;
    let t = ((amount - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::snow_mask;

    const UNITY_WEATHER: &str = include_str!(
        "../../../unity/com.terraforge.companion/Runtime/Weather/Shaders/TerraForgeWeather.hlsl"
    );
    const UNITY_PLANTS: &str = include_str!(
        "../../../unity/com.terraforge.companion/Runtime/Plants/Shaders/TerraForgePlants.shader"
    );

    /// Every noise value from 0 to 1.
    fn blotches() -> impl Iterator<Item = f32> {
        (0..=1000).map(|i| i as f32 / 1000.0)
    }

    #[test]
    fn no_snow_on_bare_ground() {
        // Ground soft edge, plant soft edge.
        for soft in [0.06, 0.08] {
            for blotch in blotches() {
                let s = snow_mask(0.0, blotch, soft);
                assert_eq!(s, 0.0, "snow {s} with no snow cover at noise {blotch}");
            }
        }
    }

    #[test]
    fn snow_still_settles_in_patches() {
        // Full cover on flat ground (amount 1.15) is white everywhere.
        assert!(blotches().all(|b| snow_mask(1.15, b, 0.06) > 0.999));
        // Half cover is white in some places and bare in others.
        let half: Vec<f32> = blotches().map(|b| snow_mask(0.5, b, 0.06)).collect();
        assert!(half.iter().any(|&s| s > 0.999));
        assert!(half.contains(&0.0));
        // More snow never shows less.
        for b in blotches() {
            assert!(snow_mask(0.3, b, 0.06) <= snow_mask(0.31, b, 0.06));
        }
    }

    #[test]
    fn shaders_use_the_snow_mask() {
        // The old edge `blotch - soft` went below 0 where the noise was low,
        // so specks of snow showed with Snowfall at 0 %.
        for (name, src, call) in [
            (
                "weather.wgsl",
                super::WGSL,
                "snow_mask(amount, blotch, 0.06)",
            ),
            (
                "TerraForgeWeather.hlsl",
                UNITY_WEATHER,
                "snow_mask(amount, blotch, 0.06)",
            ),
            (
                "TerraForgePlants.shader",
                UNITY_PLANTS,
                "snow_mask(amount, blotch, 0.08)",
            ),
        ] {
            assert!(src.contains(call), "{name} should call {call}");
            assert!(
                !src.contains("smoothstep(blotch -"),
                "{name} has a snow edge that can go below 0"
            );
        }
        for (name, src) in [
            ("weather.wgsl", super::WGSL),
            ("TerraForgeWeather.hlsl", UNITY_WEATHER),
        ] {
            assert!(
                src.contains("smoothstep(max(blotch - soft, 0.0), blotch + soft, amount)"),
                "{name}: snow_mask should match tf_weather::snow_mask"
            );
        }
    }

    #[test]
    fn wgsl_parses_and_validates() {
        let module = naga::front::wgsl::parse_str(super::WGSL).expect("WGSL parse error");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("WGSL validation error");
    }
}
