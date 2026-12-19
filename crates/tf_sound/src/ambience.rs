//! Weather sound: rain, wind, water, day birds and night insects that follow
//! the weather.
//!
//! Each layer is a loop made by TerraForge from numbers ([`make_loop`]), so
//! nothing needs downloading and the same scene always sounds the same.
//! [`levels`] says how loud each layer is from the [`WeatherState`] and how
//! near the listener is to water. A layer can use the user's own file
//! instead of the made loop.

use serde::{Deserialize, Serialize};
use tf_weather::WeatherState;

use crate::data::{RATE, SoundData};
use crate::dsp::{BandPass, HighPass, LowPass, Noise, make_seamless};

/// One layer of weather sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Layer {
    Rain,
    Wind,
    Water,
    Birds,
    Insects,
}

impl Layer {
    pub const ALL: [Layer; 5] = [
        Self::Rain,
        Self::Wind,
        Self::Water,
        Self::Birds,
        Self::Insects,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rain => "Rain",
            Self::Wind => "Wind",
            Self::Water => "Water",
            Self::Birds => "Day birds",
            Self::Insects => "Night insects",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Rain => "Rain falling. Louder in heavier rain; snow makes it quiet.",
            Self::Wind => "Wind in the air. Follows the wind speed and its gusts.",
            Self::Water => "Running water and lapping. Loudest near a river, softer by a lake.",
            Self::Birds => "Birds in daylight. They go quiet in rain and strong wind.",
            Self::Insects => "Crickets at night. They go quiet in snow.",
        }
    }

    /// File name used when this layer's loop is written out (exports).
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Rain => "weather_rain.wav",
            Self::Wind => "weather_wind.wav",
            Self::Water => "weather_water.wav",
            Self::Birds => "weather_birds.wav",
            Self::Insects => "weather_insects.wav",
        }
    }

    /// Seconds in this layer's made loop.
    fn loop_seconds(self) -> f32 {
        match self {
            Self::Rain | Self::Water => 6.0,
            Self::Wind => 12.0,
            Self::Birds => 16.0,
            Self::Insects => 8.0,
        }
    }
}

/// The user's settings for one layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerSettings {
    /// 0 to 1, on top of what the weather says.
    pub volume: f32,
    /// The name of the user's own sound to use instead of the made one.
    pub own_sound: Option<String>,
}

impl Default for LayerSettings {
    fn default() -> Self {
        Self {
            volume: 0.8,
            own_sound: None,
        }
    }
}

/// Every weather sound setting. Saved with the scene and undoable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AmbienceSettings {
    /// Weather sound on or off.
    pub on: bool,
    pub rain: LayerSettings,
    pub wind: LayerSettings,
    pub water: LayerSettings,
    pub birds: LayerSettings,
    pub insects: LayerSettings,
}

impl Default for AmbienceSettings {
    fn default() -> Self {
        Self {
            on: true,
            rain: LayerSettings::default(),
            wind: LayerSettings::default(),
            water: LayerSettings::default(),
            birds: LayerSettings {
                volume: 0.5,
                ..Default::default()
            },
            insects: LayerSettings {
                volume: 0.5,
                ..Default::default()
            },
        }
    }
}

impl AmbienceSettings {
    pub fn layer(&self, l: Layer) -> &LayerSettings {
        match l {
            Layer::Rain => &self.rain,
            Layer::Wind => &self.wind,
            Layer::Water => &self.water,
            Layer::Birds => &self.birds,
            Layer::Insects => &self.insects,
        }
    }

    pub fn layer_mut(&mut self, l: Layer) -> &mut LayerSettings {
        match l {
            Layer::Rain => &mut self.rain,
            Layer::Wind => &mut self.wind,
            Layer::Water => &mut self.water,
            Layer::Birds => &mut self.birds,
            Layer::Insects => &mut self.insects,
        }
    }

    /// Final loudness of each layer: what the weather says times the
    /// layer's volume, or all silent when weather sound is off.
    pub fn gains(&self, levels: &Levels) -> Levels {
        let mut out = Levels::default();
        if !self.on {
            return out;
        }
        for l in Layer::ALL {
            out.0[l.index()] = levels.get(l) * self.layer(l).volume.clamp(0.0, 1.0);
        }
        out
    }

    /// A short summary for the Inspector ("Rain loud, wind soft").
    pub fn summary(&self, levels: &Levels) -> String {
        if !self.on {
            return "Off".into();
        }
        let g = self.gains(levels);
        let parts: Vec<String> = Layer::ALL
            .iter()
            .filter_map(|&l| {
                let v = g.get(l);
                let word = if v >= 0.5 {
                    "loud"
                } else if v >= 0.15 {
                    "soft"
                } else if v > 0.01 {
                    "faint"
                } else {
                    return None;
                };
                Some(format!("{} {word}", l.label().to_lowercase()))
            })
            .collect();
        if parts.is_empty() {
            "Quiet right now".into()
        } else {
            let mut s = parts.join(", ");
            if let Some(c) = s.get(0..1) {
                s.replace_range(0..1, &c.to_uppercase());
            }
            s
        }
    }
}

/// How near the listener is to water, 0 (none in reach) to 1 (right by it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaterNearness {
    pub river: f32,
    pub lake: f32,
}

/// How far, in metres, water can be heard.
pub const WATER_REACH: f32 = 60.0;

/// Nearness, 0 to 1, for water `distance` metres away.
pub fn nearness(distance: f32) -> f32 {
    let t = (1.0 - distance.max(0.0) / WATER_REACH).clamp(0.0, 1.0);
    t * t
}

/// Loudness of each layer, 0 to 1, indexed by [`Layer::index`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels(pub [f32; 5]);

impl Levels {
    pub fn get(&self, l: Layer) -> f32 {
        self.0[l.index()]
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What the weather and water say each layer's loudness should be.
pub fn levels(state: &WeatherState, water: WaterNearness) -> Levels {
    let rain = state.rain.clamp(0.0, 1.0);
    let snow = state.snow.clamp(0.0, 1.0);
    let day = state.daylight.clamp(0.0, 1.0);
    let wind =
        smoothstep(0.5, 14.0, state.wind_speed) * (0.75 + 0.25 * state.gusts.clamp(0.0, 1.0));
    let rain_level = (rain.sqrt() * (1.0 - 0.9 * snow)).clamp(0.0, 1.0);
    let water_level = water
        .river
        .clamp(0.0, 1.0)
        .max(0.6 * water.lake.clamp(0.0, 1.0));
    let birds = day * day * (1.0 - rain).powi(2) * (1.0 - 0.8 * wind) * (1.0 - 0.6 * snow);
    let night = 1.0 - day;
    let insects = night * night * (1.0 - snow) * (1.0 - 0.8 * rain) * (1.0 - 0.5 * wind);
    Levels([
        rain_level,
        wind.clamp(0.0, 1.0),
        water_level,
        birds.clamp(0.0, 1.0),
        insects.clamp(0.0, 1.0),
    ])
}

/// Makes a layer's loop. The same layer always gives the same sound, and
/// the loop's end joins its start without a click.
pub fn make_loop(layer: Layer) -> SoundData {
    let len = (layer.loop_seconds() * RATE as f32) as usize;
    let overlap = RATE as usize / 2;
    let total = len + overlap;
    let seed = 0x7F00 + layer.index() as u64;
    let frames = match layer {
        Layer::Rain => rain(total, seed),
        Layer::Wind => wind(total, seed),
        Layer::Water => water(total, seed),
        Layer::Birds => birds(total, seed),
        Layer::Insects => insects(total, seed),
    };
    SoundData::new(make_seamless(frames, overlap))
}

fn rain(n: usize, seed: u64) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0f32; 2]; n];
    for (c, ch_seed) in [seed, seed + 1].into_iter().enumerate() {
        let mut noise = Noise::new(ch_seed);
        let mut lp = LowPass::new(5500.0);
        let mut hp = HighPass::new(500.0);
        let mut drop_lp = LowPass::new(2500.0);
        let mut drop = 0.0f32;
        for f in out.iter_mut() {
            let hiss = hp.run(lp.run(noise.signed())) * 0.22;
            // Single drops: short bright ticks at random.
            if noise.unit() < 0.0009 {
                drop = noise.range(0.3, 0.8);
            }
            drop *= 0.992;
            let tick = drop_lp.run(drop * noise.signed());
            f[c] = hiss + tick * 0.5;
        }
    }
    out
}

fn wind(n: usize, seed: u64) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0f32; 2]; n];
    for (c, ch_seed) in [seed, seed + 1].into_iter().enumerate() {
        let mut noise = Noise::new(ch_seed);
        let mut lp = LowPass::new(400.0);
        let mut lp2 = LowPass::new(400.0);
        let mut hp = HighPass::new(60.0);
        let phase = c as f32 * 1.3;
        for (i, f) in out.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            let swell =
                0.55 + 0.3 * (t * 0.37 + phase).sin() + 0.15 * (t * 0.91 + phase * 2.0).sin();
            let cutoff = 250.0 + 450.0 * swell;
            lp.set(cutoff);
            lp2.set(cutoff);
            let x = hp.run(lp2.run(lp.run(noise.signed())));
            f[c] = x * swell * 2.2;
        }
    }
    out
}

fn water(n: usize, seed: u64) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0f32; 2]; n];
    for (c, ch_seed) in [seed, seed + 1].into_iter().enumerate() {
        let mut noise = Noise::new(ch_seed);
        let mut env_noise = Noise::new(ch_seed + 100);
        let mut bp = BandPass::new(900.0, 0.7);
        let mut env = LowPass::new(6.0);
        let mut lp = LowPass::new(3000.0);
        for f in out.iter_mut() {
            let wobble = 0.5 + 0.5 * env.run(env_noise.signed() * 6.0).clamp(-1.0, 1.0);
            let x = lp.run(bp.run(noise.signed()));
            f[c] = x * (0.35 + 0.45 * wobble);
        }
    }
    out
}

fn birds(n: usize, seed: u64) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0f32; 2]; n];
    let mut rng = Noise::new(seed);
    let mut t = rng.range(0.3, 1.5);
    let end = n as f32 / RATE as f32 - 0.5;
    while t < end {
        // A little phrase of 2 to 4 chirps from one bird.
        let chirps = 2 + (rng.unit() * 3.0) as usize;
        let base = rng.range(2400.0, 3800.0);
        let rise = rng.range(-0.3, 0.6);
        let pan = rng.range(0.2, 0.8);
        let loud = rng.range(0.12, 0.25);
        let mut at = t;
        for _ in 0..chirps {
            let len = rng.range(0.05, 0.12);
            let start = (at * RATE as f32) as usize;
            let count = (len * RATE as f32) as usize;
            let mut phase = 0.0f32;
            for k in 0..count {
                let i = start + k;
                if i >= n {
                    break;
                }
                let u = k as f32 / count as f32;
                let freq = base * (1.0 + rise * u);
                phase += 2.0 * std::f32::consts::PI * freq / RATE as f32;
                let env = (std::f32::consts::PI * u).sin().powi(2);
                let s = phase.sin() * env * loud;
                out[i][0] += s * (1.0 - pan) * 1.4;
                out[i][1] += s * pan * 1.4;
            }
            at += len + rng.range(0.04, 0.12);
        }
        t = at + rng.range(0.6, 2.5);
    }
    out
}

fn insects(n: usize, seed: u64) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0f32; 2]; n];
    let mut rng = Noise::new(seed);
    // Three crickets at different pitches and places.
    for _ in 0..3 {
        let freq = rng.range(4200.0, 5200.0);
        let pulse = rng.range(28.0, 40.0);
        let every = rng.range(0.6, 1.1);
        let burst = rng.range(0.18, 0.32);
        let pan = rng.range(0.15, 0.85);
        let offset = rng.range(0.0, every);
        let loud = rng.range(0.05, 0.09);
        for (i, f) in out.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            let in_burst = (t + offset) % every;
            if in_burst > burst {
                continue;
            }
            let gate = (0.5 + 0.5 * (2.0 * std::f32::consts::PI * pulse * t).sin()).powi(4);
            let fade = (std::f32::consts::PI * in_burst / burst).sin();
            let s = (2.0 * std::f32::consts::PI * freq * t).sin() * gate * fade * loud;
            f[0] += s * (1.0 - pan) * 1.4;
            f[1] += s * pan * 1.4;
        }
    }
    out
}
