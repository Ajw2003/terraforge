use serde::{Deserialize, Serialize};

/// Everything the user sets in Sky and Weather. Saved with the project and
/// undoable. Other systems should read [`crate::WeatherState`] instead.
///
/// Amounts are 0 to 1 (shown as percent). Compass angles: 0 = north (+Z),
/// 90 = east (+X).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherSettings {
    /// Hours, 0 to 24.
    pub time_of_day: f32,
    pub clouds: f32,
    pub fog: f32,
    /// Metres above `fog_floor` where the fog has thinned to about a third.
    pub fog_height: f32,
    /// World height (m) where fog is thickest.
    pub fog_floor: f32,
    pub rain: f32,
    pub snow: f32,
    /// Metres per second.
    pub wind_speed: f32,
    /// Compass degrees the wind comes from.
    pub wind_from: f32,
    pub gusts: f32,
    /// When true, wetness and snow cover come from rain and snow.
    pub ground_follows_weather: bool,
    pub wetness: f32,
    pub snow_cover: f32,
    /// Hours.
    pub sunrise: f32,
    /// Hours.
    pub sunset: f32,
    /// Degrees above the horizon at midday.
    pub highest_sun: f32,
    /// Compass degrees where the sun comes up.
    pub sunrise_direction: f32,
}

impl Default for WeatherSettings {
    fn default() -> Self {
        Self {
            // Starts as the "Some clouds" preset at 10:00.
            time_of_day: 10.0,
            clouds: 0.4,
            fog: 0.05,
            fog_height: 30.0,
            fog_floor: 0.0,
            rain: 0.0,
            snow: 0.0,
            wind_speed: 4.0,
            wind_from: 225.0,
            gusts: 0.3,
            ground_follows_weather: true,
            wetness: 0.0,
            snow_cover: 0.0,
            sunrise: 6.0,
            sunset: 18.0,
            highest_sun: 60.0,
            sunrise_direction: 90.0,
        }
    }
}

/// A ready-made weather. Applying one keeps the time of day, sun path and
/// wind direction, and changes everything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherPreset {
    Clear,
    PartlyCloudy,
    Overcast,
    Foggy,
    LightRain,
    Storm,
    LightSnow,
    Blizzard,
}

impl WeatherPreset {
    pub const ALL: [Self; 8] = [
        Self::Clear,
        Self::PartlyCloudy,
        Self::Overcast,
        Self::Foggy,
        Self::LightRain,
        Self::Storm,
        Self::LightSnow,
        Self::Blizzard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::PartlyCloudy => "Some clouds",
            Self::Overcast => "Overcast",
            Self::Foggy => "Foggy",
            Self::LightRain => "Light rain",
            Self::Storm => "Storm",
            Self::LightSnow => "Light snow",
            Self::Blizzard => "Blizzard",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Clear => "Blue sky, almost no clouds, light wind.",
            Self::PartlyCloudy => "Scattered clouds and a light breeze.",
            Self::Overcast => "Grey sky fully covered by cloud, soft light.",
            Self::Foggy => "Thick fog lying low over the ground, almost no wind.",
            Self::LightRain => "Grey sky, steady light rain, wet ground.",
            Self::Storm => "Heavy rain, dark sky and strong gusting wind.",
            Self::LightSnow => "Slow falling snow that settles on the ground.",
            Self::Blizzard => "Heavy snow, thick air and strong wind.",
        }
    }

    /// (clouds, fog, fog height m, rain, snow, wind m/s, gusts)
    fn values(self) -> (f32, f32, f32, f32, f32, f32, f32) {
        match self {
            Self::Clear => (0.05, 0.0, 30.0, 0.0, 0.0, 2.0, 0.2),
            Self::PartlyCloudy => (0.4, 0.05, 30.0, 0.0, 0.0, 4.0, 0.3),
            Self::Overcast => (0.9, 0.15, 40.0, 0.0, 0.0, 5.0, 0.3),
            Self::Foggy => (0.6, 0.7, 20.0, 0.0, 0.0, 0.5, 0.1),
            Self::LightRain => (0.85, 0.2, 40.0, 0.35, 0.0, 5.0, 0.4),
            Self::Storm => (1.0, 0.3, 60.0, 1.0, 0.0, 16.0, 0.8),
            Self::LightSnow => (0.8, 0.2, 40.0, 0.0, 0.35, 3.0, 0.3),
            Self::Blizzard => (1.0, 0.5, 60.0, 0.0, 1.0, 18.0, 0.7),
        }
    }

    pub fn apply(self, s: &mut WeatherSettings) {
        let (clouds, fog, fog_height, rain, snow, wind, gusts) = self.values();
        s.clouds = clouds;
        s.fog = fog;
        s.fog_height = fog_height;
        s.rain = rain;
        s.snow = snow;
        s.wind_speed = wind;
        s.gusts = gusts;
        s.ground_follows_weather = true;
    }

    /// The preset these settings match, if any.
    pub fn matching(s: &WeatherSettings) -> Option<Self> {
        Self::ALL.into_iter().find(|p| {
            let mut t = *s;
            p.apply(&mut t);
            t == *s
        })
    }
}

/// A ready-made time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimePreset {
    Dawn,
    Morning,
    Midday,
    Afternoon,
    Sunset,
    Night,
}

impl TimePreset {
    pub const ALL: [Self; 6] = [
        Self::Dawn,
        Self::Morning,
        Self::Midday,
        Self::Afternoon,
        Self::Sunset,
        Self::Night,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dawn => "Dawn",
            Self::Morning => "Morning",
            Self::Midday => "Midday",
            Self::Afternoon => "Afternoon",
            Self::Sunset => "Sunset",
            Self::Night => "Night",
        }
    }

    /// Hours, worked out from the sunrise and sunset times.
    pub fn hour(self, s: &WeatherSettings) -> f32 {
        let day = (s.sunset - s.sunrise).max(1.0);
        let h = match self {
            Self::Dawn => s.sunrise + 0.4,
            Self::Morning => s.sunrise + day * 0.25,
            Self::Midday => s.sunrise + day * 0.5,
            Self::Afternoon => s.sunrise + day * 0.75,
            Self::Sunset => s.sunset - 0.3,
            Self::Night => s.sunset + (24.0 - day) * 0.5,
        };
        h.rem_euclid(24.0)
    }
}

impl WeatherSettings {
    /// Blend from `self` to `other`. `t` = 0 gives `self`, 1 gives `other`.
    /// Times and angles go the short way round. Used by the timeline.
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let l = |a: f32, b: f32| a + (b - a) * t;
        let wrap = |a: f32, b: f32, full: f32| {
            let d = (b - a + full * 0.5).rem_euclid(full) - full * 0.5;
            (a + d * t).rem_euclid(full)
        };
        Self {
            time_of_day: wrap(self.time_of_day, other.time_of_day, 24.0),
            clouds: l(self.clouds, other.clouds),
            fog: l(self.fog, other.fog),
            fog_height: l(self.fog_height, other.fog_height),
            fog_floor: l(self.fog_floor, other.fog_floor),
            rain: l(self.rain, other.rain),
            snow: l(self.snow, other.snow),
            wind_speed: l(self.wind_speed, other.wind_speed),
            wind_from: wrap(self.wind_from, other.wind_from, 360.0),
            gusts: l(self.gusts, other.gusts),
            ground_follows_weather: if t < 0.5 {
                self.ground_follows_weather
            } else {
                other.ground_follows_weather
            },
            wetness: l(self.wetness, other.wetness),
            snow_cover: l(self.snow_cover, other.snow_cover),
            sunrise: l(self.sunrise, other.sunrise),
            sunset: l(self.sunset, other.sunset),
            highest_sun: l(self.highest_sun, other.highest_sun),
            sunrise_direction: wrap(self.sunrise_direction, other.sunrise_direction, 360.0),
        }
    }

    /// A plain History line for a change from `before` to `self`,
    /// such as "Changed fog to 40 %". `None` when nothing changed.
    pub fn describe_change(&self, before: &Self) -> Option<String> {
        if self == before {
            return None;
        }
        if let Some(p) = WeatherPreset::matching(self)
            && WeatherPreset::matching(before) != Some(p)
            && self.time_of_day == before.time_of_day
        {
            return Some(format!("Weather preset: {}", p.label()));
        }
        let pct = |v: f32| format!("{:.0} %", v * 100.0);
        let deg = |v: f32| format!("{v:.0}°");
        let m = |v: f32| format!("{v:.0} m");
        let fields: [(&str, f32, f32, String); 16] = [
            (
                "time of day",
                before.time_of_day,
                self.time_of_day,
                clock(self.time_of_day),
            ),
            ("clouds", before.clouds, self.clouds, pct(self.clouds)),
            ("fog", before.fog, self.fog, pct(self.fog)),
            (
                "fog height",
                before.fog_height,
                self.fog_height,
                m(self.fog_height),
            ),
            (
                "fog floor",
                before.fog_floor,
                self.fog_floor,
                m(self.fog_floor),
            ),
            ("rain", before.rain, self.rain, pct(self.rain)),
            ("snowfall", before.snow, self.snow, pct(self.snow)),
            (
                "wind strength",
                before.wind_speed,
                self.wind_speed,
                format!("{:.1} m/s", self.wind_speed),
            ),
            (
                "wind direction",
                before.wind_from,
                self.wind_from,
                deg(self.wind_from),
            ),
            ("gusts", before.gusts, self.gusts, pct(self.gusts)),
            (
                "ground wetness",
                before.wetness,
                self.wetness,
                pct(self.wetness),
            ),
            (
                "snow on ground",
                before.snow_cover,
                self.snow_cover,
                pct(self.snow_cover),
            ),
            (
                "sunrise time",
                before.sunrise,
                self.sunrise,
                clock(self.sunrise),
            ),
            (
                "sunset time",
                before.sunset,
                self.sunset,
                clock(self.sunset),
            ),
            (
                "highest sun",
                before.highest_sun,
                self.highest_sun,
                deg(self.highest_sun),
            ),
            (
                "sunrise direction",
                before.sunrise_direction,
                self.sunrise_direction,
                deg(self.sunrise_direction),
            ),
        ];
        let changed: Vec<_> = fields.iter().filter(|f| f.1 != f.2).collect();
        Some(match changed.as_slice() {
            [] => {
                if self.ground_follows_weather {
                    "Ground follows the weather".into()
                } else {
                    "Ground set by hand".into()
                }
            }
            [(name, _, _, value)] => format!("Changed {name} to {value}"),
            _ => "Changed several weather settings".into(),
        })
    }
}

/// Hours as a 24-hour clock, for example 14.5 -> "14:30".
pub fn clock(hours: f32) -> String {
    let total = (hours.rem_euclid(24.0) * 60.0).round() as u32 % (24 * 60);
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// Compass word for a direction in degrees, for example 225 -> "south-west".
pub fn compass_word(deg: f32) -> &'static str {
    const WORDS: [&str; 8] = [
        "north",
        "north-east",
        "east",
        "south-east",
        "south",
        "south-west",
        "west",
        "north-west",
    ];
    WORDS[((deg.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}

/// Plain word for a wind speed in metres per second.
pub fn wind_word(speed: f32) -> &'static str {
    match speed {
        s if s < 0.5 => "calm",
        s if s < 3.4 => "light breeze",
        s if s < 8.0 => "breeze",
        s if s < 13.9 => "strong breeze",
        s if s < 20.8 => "gale",
        _ => "storm",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_formats_hours() {
        assert_eq!(clock(14.5), "14:30");
        assert_eq!(clock(0.0), "00:00");
        assert_eq!(clock(23.999), "00:00");
        assert_eq!(clock(-1.0), "23:00");
    }

    #[test]
    fn compass_words() {
        assert_eq!(compass_word(0.0), "north");
        assert_eq!(compass_word(225.0), "south-west");
        assert_eq!(compass_word(350.0), "north");
    }

    #[test]
    fn presets_keep_time_and_wind_direction() {
        let mut s = WeatherSettings {
            time_of_day: 17.0,
            wind_from: 10.0,
            ..Default::default()
        };
        WeatherPreset::Storm.apply(&mut s);
        assert_eq!(s.time_of_day, 17.0);
        assert_eq!(s.wind_from, 10.0);
        assert_eq!(WeatherPreset::matching(&s), Some(WeatherPreset::Storm));
    }

    #[test]
    fn default_is_a_named_preset() {
        assert_eq!(
            WeatherPreset::matching(&WeatherSettings::default()),
            Some(WeatherPreset::PartlyCloudy)
        );
    }

    #[test]
    fn lerp_wraps_time_the_short_way() {
        let a = WeatherSettings {
            time_of_day: 23.0,
            ..Default::default()
        };
        let b = WeatherSettings {
            time_of_day: 1.0,
            ..Default::default()
        };
        assert!((a.lerp(&b, 0.5).time_of_day - 0.0).abs() < 1e-4);
        assert_eq!(a.lerp(&b, 0.0), a);
        assert_eq!(a.lerp(&b, 1.0), b);
    }

    #[test]
    fn describes_changes_plainly() {
        let a = WeatherSettings::default();
        let mut b = a;
        assert_eq!(b.describe_change(&a), None);
        b.fog = 0.4;
        assert_eq!(b.describe_change(&a).unwrap(), "Changed fog to 40 %");
        b.rain = 0.5;
        assert_eq!(
            b.describe_change(&a).unwrap(),
            "Changed several weather settings"
        );
        let mut c = a;
        WeatherPreset::Storm.apply(&mut c);
        assert_eq!(c.describe_change(&a).unwrap(), "Weather preset: Storm");
        let mut d = a;
        d.time_of_day = 18.25;
        assert_eq!(
            d.describe_change(&a).unwrap(),
            "Changed time of day to 18:15"
        );
    }

    #[test]
    fn time_presets_are_in_order_through_the_day() {
        let s = WeatherSettings::default();
        let hours: Vec<f32> = TimePreset::ALL[..5].iter().map(|p| p.hour(&s)).collect();
        assert!(hours.windows(2).all(|w| w[0] < w[1]), "{hours:?}");
        assert_eq!(TimePreset::Night.hour(&s), 0.0);
    }
}
