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

#[cfg(test)]
mod tests {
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
