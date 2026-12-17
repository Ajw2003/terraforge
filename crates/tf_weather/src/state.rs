use crate::WeatherSettings;
use bytemuck::{Pod, Zeroable};
use tf_core::glam::{Vec2, Vec3};

/// Unit vector along the ground for a compass angle. 0 = north (+Z), 90 = east (+X).
pub fn compass_dir(deg: f32) -> Vec2 {
    let r = deg.to_radians();
    Vec2::new(r.sin(), r.cos())
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Sky colours in linear RGB.
const DAY_ZENITH: Vec3 = Vec3::new(0.26, 0.46, 0.80);
const DAY_HORIZON: Vec3 = Vec3::new(0.70, 0.78, 0.88);
const GOLD_ZENITH: Vec3 = Vec3::new(0.30, 0.36, 0.60);
const GOLD_HORIZON: Vec3 = Vec3::new(0.95, 0.62, 0.40);
const NIGHT_ZENITH: Vec3 = Vec3::new(0.008, 0.012, 0.03);
const NIGHT_HORIZON: Vec3 = Vec3::new(0.03, 0.04, 0.07);
const SUN_DAY: Vec3 = Vec3::new(1.0, 0.96, 0.90);
const SUN_LOW: Vec3 = Vec3::new(1.0, 0.60, 0.34);
const MOON: Vec3 = Vec3::new(0.30, 0.36, 0.52);

/// The weather worked out for one moment. Terrain, foliage, scatter and the
/// renderer read this; see `weather-state.md`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherState {
    /// Toward the sun. Below the horizon at night.
    pub sun_dir: Vec3,
    /// Height of the sun above the horizon, in degrees (negative at night).
    pub sun_height: f32,
    /// Toward the main light: the sun by day, the moon at night.
    pub light_dir: Vec3,
    pub light_color: Vec3,
    pub sky_zenith: Vec3,
    pub sky_horizon: Vec3,
    /// 0 at night, 1 in full day.
    pub daylight: f32,
    /// How visible stars are, 0 to 1.
    pub stars: f32,
    pub clouds: f32,
    /// How dark the cloud undersides are, 0 to 1.
    pub cloud_darkness: f32,
    /// Where the cloud pattern has drifted to, in metres.
    pub cloud_offset: Vec2,
    pub fog_color: Vec3,
    /// Fog density per metre at `fog_floor`.
    pub fog_density: f32,
    pub fog_floor: f32,
    /// How fast fog thins with height, per metre.
    pub fog_falloff: f32,
    /// Fog density per metre everywhere, so far land fades.
    pub haze: f32,
    /// Direction the wind blows toward, along the ground (x, z).
    pub wind_dir: Vec2,
    /// Metres per second.
    pub wind_speed: f32,
    pub gusts: f32,
    pub rain: f32,
    pub snow: f32,
    pub wetness: f32,
    pub snow_cover: f32,
    /// Animation clock in seconds. Frozen when motion is reduced.
    pub seconds: f32,
}

impl WeatherState {
    pub fn compute(s: &WeatherSettings, seconds: f32) -> Self {
        let (sun_dir, sun_height) = sun_position(s);
        let clouds = s.clouds.clamp(0.0, 1.0);
        let rain = s.rain.clamp(0.0, 1.0);
        let snow = s.snow.clamp(0.0, 1.0);

        let daylight = smoothstep(-8.0, 4.0, sun_height);
        let golden = 1.0 - smoothstep(2.0, 25.0, sun_height);
        let dusk = 1.0 - smoothstep(-10.0, 3.0, sun_height);
        let mut zenith = DAY_ZENITH
            .lerp(GOLD_ZENITH, golden)
            .lerp(NIGHT_ZENITH, dusk);
        let mut horizon = DAY_HORIZON
            .lerp(GOLD_HORIZON, golden)
            .lerp(NIGHT_HORIZON, dusk);

        // Thick cloud and falling rain or snow turn the sky grey and darker.
        let overcast = smoothstep(0.45, 1.0, clouds);
        let storm = rain.max(snow * 0.6) * clouds;
        let grey = |c: Vec3| {
            let lum = c.dot(Vec3::new(0.3, 0.55, 0.15));
            c.lerp(Vec3::splat(lum * 0.95), overcast * 0.85) * (1.0 - 0.5 * storm)
        };
        zenith = grey(zenith);
        horizon = grey(horizon);

        let sun_strength = daylight * (1.0 - 0.75 * overcast) * (1.0 - 0.3 * storm);
        let sun_color = SUN_DAY.lerp(SUN_LOW, golden) * 1.1 * sun_strength;
        let moon_dir = Vec3::new(-sun_dir.x, sun_dir.y.abs().max(0.25), -sun_dir.z).normalize();
        let moon_color = MOON * (1.0 - daylight) * (1.0 - 0.7 * overcast) * 0.35;
        let (light_dir, light_color) = if sun_height > -2.0 {
            (sun_dir, sun_color)
        } else {
            (moon_dir, moon_color)
        };

        let fog = s.fog.clamp(0.0, 1.0);
        let fog_color = horizon.lerp(Vec3::splat(horizon.length() * 0.55), fog * 0.3);
        let wind_dir = -crate::compass_dir(s.wind_from);
        let wind_speed = s.wind_speed.max(0.0);
        let cloud_speed = 2.0 + wind_speed * 1.5;

        let (wetness, snow_cover) = if s.ground_follows_weather {
            ((rain * 1.5 + snow * 0.15).min(1.0), (snow * 1.4).min(1.0))
        } else {
            (s.wetness.clamp(0.0, 1.0), s.snow_cover.clamp(0.0, 1.0))
        };

        Self {
            sun_dir,
            sun_height,
            light_dir,
            light_color,
            sky_zenith: zenith,
            sky_horizon: horizon,
            daylight,
            stars: (1.0 - smoothstep(-12.0, -2.0, sun_height)) * (1.0 - clouds).powi(2),
            clouds,
            cloud_darkness: (overcast * 0.5 + storm * 0.5).min(1.0),
            cloud_offset: wind_dir * cloud_speed * seconds,
            fog_color,
            fog_density: fog * fog * 0.06 + rain * 0.002 + snow * 0.006,
            fog_floor: s.fog_floor,
            fog_falloff: 1.0 / s.fog_height.max(1.0),
            haze: 0.0006 + clouds * 0.0006 + (rain + snow) * 0.001,
            wind_dir,
            wind_speed,
            gusts: s.gusts.clamp(0.0, 1.0),
            rain,
            snow,
            wetness,
            snow_cover,
            seconds,
        }
    }

    /// Wind at a point in metres per second, with gusts that roll downwind.
    /// Matches `wind_at` in weather.wgsl.
    pub fn wind_at(&self, pos: Vec3) -> Vec3 {
        let p = pos.x * self.wind_dir.x + pos.z * self.wind_dir.y;
        let q = -pos.x * self.wind_dir.y + pos.z * self.wind_dir.x;
        let w = gust_wave(p, q, self.seconds, self.wind_speed);
        let v = self.wind_dir * self.wind_speed * (1.0 + self.gusts * w);
        Vec3::new(v.x, 0.0, v.y)
    }

    /// The same numbers packed for the GPU.
    pub fn uniforms(&self) -> WeatherUniforms {
        let v4 = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        WeatherUniforms {
            sun_dir: v4(self.sun_dir, self.daylight),
            light_dir: v4(self.light_dir, 0.0),
            light_color: v4(self.light_color, 0.0),
            sky_zenith: v4(self.sky_zenith, self.stars),
            sky_horizon: v4(self.sky_horizon, 0.0),
            clouds: [
                self.clouds,
                self.cloud_darkness,
                self.cloud_offset.x,
                self.cloud_offset.y,
            ],
            fog_color: v4(self.fog_color, self.haze),
            fog: [self.fog_density, self.fog_floor, self.fog_falloff, 0.0],
            wind: [
                self.wind_dir.x,
                self.wind_dir.y,
                self.wind_speed,
                self.gusts,
            ],
            precip: [self.rain, self.snow, self.wetness, self.snow_cover],
            time: [self.seconds, 0.0, 0.0, 0.0],
        }
    }
}

/// Between about -1 and 1. Shared with weather.wgsl, keep them the same.
fn gust_wave(p: f32, q: f32, t: f32, speed: f32) -> f32 {
    let travel = p - t * (speed * 0.8 + 1.0);
    0.6 * (travel * 0.07 + q * 0.013).sin() + 0.4 * (travel * 0.19 - q * 0.05 + 1.7).sin()
}

/// Sun direction and height in degrees for the time of day.
/// Day: rises at `sunrise_direction`, crosses `highest_sun` at midday, sets
/// opposite. Night: dips below the horizon on the far side.
fn sun_position(s: &WeatherSettings) -> (Vec3, f32) {
    let rise = s.sunrise.rem_euclid(24.0);
    let day_len = (s.sunset - s.sunrise).clamp(1.0, 23.0);
    let since_rise = (s.time_of_day - rise).rem_euclid(24.0);
    let (height, turn) = if since_rise <= day_len {
        let f = since_rise / day_len;
        (s.highest_sun * (std::f32::consts::PI * f).sin(), 180.0 * f)
    } else {
        let f = (since_rise - day_len) / (24.0 - day_len);
        (-30.0 * (std::f32::consts::PI * f).sin(), 180.0 + 180.0 * f)
    };
    let ground = crate::compass_dir(s.sunrise_direction + turn);
    let r = height.to_radians();
    let dir = Vec3::new(ground.x * r.cos(), r.sin(), ground.y * r.cos());
    (dir, height)
}

/// Matches `Weather` in weather.wgsl: 11 vec4, 176 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct WeatherUniforms {
    pub sun_dir: [f32; 4],
    pub light_dir: [f32; 4],
    pub light_color: [f32; 4],
    pub sky_zenith: [f32; 4],
    pub sky_horizon: [f32; 4],
    pub clouds: [f32; 4],
    pub fog_color: [f32; 4],
    pub fog: [f32; 4],
    pub wind: [f32; 4],
    pub precip: [f32; 4],
    pub time: [f32; 4],
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: f32) -> WeatherState {
        let s = WeatherSettings {
            time_of_day: hour,
            ..Default::default()
        };
        WeatherState::compute(&s, 0.0)
    }

    #[test]
    fn sun_rises_east_peaks_at_midday_sets_west() {
        let rise = at(6.0);
        assert!(rise.sun_height.abs() < 0.01);
        assert!(rise.sun_dir.x > 0.99, "{:?}", rise.sun_dir);
        let noon = at(12.0);
        assert!((noon.sun_height - 60.0).abs() < 0.01);
        assert!(noon.sun_dir.z < -0.4, "midday sun is to the south");
        let set = at(18.0);
        assert!(set.sun_dir.x < -0.99);
    }

    #[test]
    fn night_is_dark_and_lit_by_the_moon() {
        let night = at(0.0);
        assert!(night.sun_height < -20.0);
        assert_eq!(night.daylight, 0.0);
        assert!(night.light_dir.y > 0.0);
        assert!(night.light_color.length() < 0.3);
        assert!(night.stars > 0.3);
        assert!(night.sky_zenith.length() < at(12.0).sky_zenith.length() * 0.1);
    }

    #[test]
    fn sunset_horizon_is_warmer_than_midday() {
        let warmth = |s: WeatherState| s.sky_horizon.x / s.sky_horizon.z;
        assert!(warmth(at(17.7)) > warmth(at(12.0)) * 1.2);
    }

    #[test]
    fn rain_wets_the_ground_unless_set_by_hand() {
        let mut s = WeatherSettings {
            rain: 1.0,
            ..Default::default()
        };
        assert_eq!(WeatherState::compute(&s, 0.0).wetness, 1.0);
        s.ground_follows_weather = false;
        s.wetness = 0.2;
        assert_eq!(WeatherState::compute(&s, 0.0).wetness, 0.2);
    }

    #[test]
    fn wind_blows_away_from_where_it_comes_from() {
        let s = WeatherSettings {
            wind_from: 270.0, // from the west
            wind_speed: 10.0,
            gusts: 0.0,
            ..Default::default()
        };
        let st = WeatherState::compute(&s, 3.0);
        let w = st.wind_at(Vec3::new(5.0, 0.0, -7.0));
        assert!((w.x - 10.0).abs() < 1e-3 && w.z.abs() < 1e-3, "{w:?}");
    }

    #[test]
    fn gusts_vary_but_stay_in_range() {
        let s = WeatherSettings {
            wind_speed: 10.0,
            gusts: 1.0,
            ..Default::default()
        };
        let st = WeatherState::compute(&s, 1.0);
        let speeds: Vec<f32> = (0..200)
            .map(|i| {
                st.wind_at(Vec3::new(i as f32 * 3.0, 0.0, i as f32))
                    .length()
            })
            .collect();
        let (lo, hi) = speeds
            .iter()
            .fold((f32::MAX, 0.0f32), |(a, b), &v| (a.min(v), b.max(v)));
        assert!(hi - lo > 5.0, "gusts should vary: {lo}..{hi}");
        assert!(hi <= 20.0 + 1e-3);
    }

    #[test]
    fn clouds_drift_with_the_wind_and_stop_when_time_stops() {
        let s = WeatherSettings::default();
        let a = WeatherState::compute(&s, 0.0);
        let b = WeatherState::compute(&s, 10.0);
        assert_eq!(a.cloud_offset, Vec2::ZERO);
        assert!(b.cloud_offset.dot(b.wind_dir) > 0.0);
    }

    #[test]
    fn uniforms_are_176_bytes() {
        assert_eq!(std::mem::size_of::<WeatherUniforms>(), 176);
    }
}
