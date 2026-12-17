use serde::{Deserialize, Serialize};

/// How the water is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaterStyle {
    /// Light, colour and reflections as in life.
    #[default]
    Realistic,
    /// Ink on paper: a few flat tones, ink lines along the shore, on wave
    /// tops and on ripples. Made for painted games such as Rock Skipping.
    Ink,
}

impl WaterStyle {
    pub const ALL: [WaterStyle; 2] = [Self::Realistic, Self::Ink];

    pub fn label(self) -> &'static str {
        match self {
            Self::Realistic => "Realistic",
            Self::Ink => "Ink on paper",
        }
    }
}

/// How one lake or river looks. Colours are linear RGB (0..1).
/// Saved with the project and exported to Unity with the same names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterLook {
    pub style: WaterStyle,
    /// Colour where the water is shallow, tinting what is seen through it.
    pub shallow_color: [f32; 3],
    /// Colour of deep water, where the bottom can no longer be seen.
    pub deep_color: [f32; 3],
    /// Metres of water you can see through before it looks deep.
    pub clearness: f32,
    /// Amount of white foam along the shore, 0..1.
    pub foam: f32,
    /// How far from the shore the foam reaches, in metres of water depth.
    pub foam_width: f32,
    /// Height of the waves when there is no wind, metres (crest to middle).
    pub wave_height: f32,
    /// Length of the longest wave when there is no wind, metres.
    pub wave_length: f32,
    /// How much the wind raises the waves, 0 (not at all) .. 1 (open water).
    pub wind_response: f32,
    /// Pointed wave tops, 0 (round) .. 1 (sharp).
    pub choppiness: f32,
    /// How strongly the sky shows in the water, 0..1.
    pub reflections: f32,
    /// How much the water bends what is seen through it, 0..1.
    pub refraction: f32,
    /// How strongly rain and things hitting the water make rings, 0..1.
    pub ripples: f32,
    /// How fast a river flows, m/s. Lakes ignore it.
    pub flow_speed: f32,
    /// Ink style: strength of the ink lines, 0..1.
    pub ink_lines: f32,
    /// Ink style: number of flat tones (2..8).
    pub ink_tones: u32,
    /// Ink style: colour of the ink lines.
    pub ink_color: [f32; 3],
    /// Ink style: paper colour the water is painted on.
    pub paper_color: [f32; 3],
}

impl Default for WaterLook {
    fn default() -> Self {
        preset("Calm lake").expect("built-in preset").look()
    }
}

impl WaterLook {
    /// Blend toward `other` by `t` (0 = self, 1 = other), for the timeline.
    pub fn lerp(&self, other: &WaterLook, t: f32) -> WaterLook {
        let t = t.clamp(0.0, 1.0);
        let f = |a: f32, b: f32| a * (1.0 - t) + b * t;
        let c = |a: [f32; 3], b: [f32; 3]| [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])];
        WaterLook {
            style: if t < 0.5 { self.style } else { other.style },
            shallow_color: c(self.shallow_color, other.shallow_color),
            deep_color: c(self.deep_color, other.deep_color),
            clearness: f(self.clearness, other.clearness),
            foam: f(self.foam, other.foam),
            foam_width: f(self.foam_width, other.foam_width),
            wave_height: f(self.wave_height, other.wave_height),
            wave_length: f(self.wave_length, other.wave_length),
            wind_response: f(self.wind_response, other.wind_response),
            choppiness: f(self.choppiness, other.choppiness),
            reflections: f(self.reflections, other.reflections),
            refraction: f(self.refraction, other.refraction),
            ripples: f(self.ripples, other.ripples),
            flow_speed: f(self.flow_speed, other.flow_speed),
            ink_lines: f(self.ink_lines, other.ink_lines),
            ink_tones: f(self.ink_tones as f32, other.ink_tones as f32).round() as u32,
            ink_color: c(self.ink_color, other.ink_color),
            paper_color: c(self.paper_color, other.paper_color),
        }
    }

    /// Keep every value in a range the shaders can use.
    pub fn clamped(mut self) -> WaterLook {
        let c01 = |v: &mut f32| *v = v.clamp(0.0, 1.0);
        for col in [
            &mut self.shallow_color,
            &mut self.deep_color,
            &mut self.ink_color,
            &mut self.paper_color,
        ] {
            for v in col.iter_mut() {
                c01(v);
            }
        }
        self.clearness = self.clearness.clamp(0.1, 100.0);
        self.foam_width = self.foam_width.clamp(0.0, 10.0);
        self.wave_height = self.wave_height.clamp(0.0, 3.0);
        self.wave_length = self.wave_length.clamp(0.5, 200.0);
        self.flow_speed = self.flow_speed.clamp(0.0, 10.0);
        self.ink_tones = self.ink_tones.clamp(2, 8);
        for v in [
            &mut self.foam,
            &mut self.wind_response,
            &mut self.choppiness,
            &mut self.reflections,
            &mut self.refraction,
            &mut self.ripples,
            &mut self.ink_lines,
        ] {
            c01(v);
        }
        self
    }

    /// The name of the preset this look matches exactly, if any.
    pub fn matching_preset(&self) -> Option<&'static str> {
        PRESETS.iter().find(|p| p.look() == *self).map(|p| p.name)
    }
}

/// A ready-made look, picked first in the Inspector.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub name: &'static str,
    /// One plain sentence for the hover card.
    pub help: &'static str,
    /// True for looks made for rivers (they flow).
    pub river: bool,
    style: WaterStyle,
    shallow: [f32; 3],
    deep: [f32; 3],
    clearness: f32,
    foam: f32,
    foam_width: f32,
    wave_height: f32,
    wave_length: f32,
    wind_response: f32,
    choppiness: f32,
    reflections: f32,
    refraction: f32,
    ripples: f32,
    flow_speed: f32,
    ink_lines: f32,
}

const INK: [f32; 3] = [0.035, 0.04, 0.05];
const PAPER: [f32; 3] = [0.86, 0.82, 0.72];

impl Preset {
    /// True for the ink-on-paper looks, which suit lakes and rivers alike.
    pub fn is_ink(&self) -> bool {
        self.style == WaterStyle::Ink
    }

    pub fn look(&self) -> WaterLook {
        WaterLook {
            style: self.style,
            shallow_color: self.shallow,
            deep_color: self.deep,
            clearness: self.clearness,
            foam: self.foam,
            foam_width: self.foam_width,
            wave_height: self.wave_height,
            wave_length: self.wave_length,
            wind_response: self.wind_response,
            choppiness: self.choppiness,
            reflections: self.reflections,
            refraction: self.refraction,
            ripples: self.ripples,
            flow_speed: self.flow_speed,
            ink_lines: self.ink_lines,
            ink_tones: 4,
            ink_color: INK,
            paper_color: PAPER,
        }
    }
}

/// The built-in looks, in the order the Inspector shows them.
pub const PRESETS: [Preset; 6] = [
    Preset {
        name: "Calm lake",
        help: "Still, clear water that mirrors the sky. Small waves when the wind blows.",
        river: false,
        style: WaterStyle::Realistic,
        shallow: [0.55, 0.78, 0.74],
        deep: [0.02, 0.09, 0.12],
        clearness: 3.0,
        foam: 0.25,
        foam_width: 0.35,
        wave_height: 0.02,
        wave_length: 6.0,
        wind_response: 0.5,
        choppiness: 0.3,
        reflections: 0.9,
        refraction: 0.4,
        ripples: 0.7,
        flow_speed: 0.0,
        ink_lines: 0.6,
    },
    Preset {
        name: "Clear pond",
        help: "Shallow, very clear water: you see the bottom almost everywhere.",
        river: false,
        style: WaterStyle::Realistic,
        shallow: [0.75, 0.88, 0.80],
        deep: [0.05, 0.16, 0.14],
        clearness: 8.0,
        foam: 0.1,
        foam_width: 0.2,
        wave_height: 0.01,
        wave_length: 3.0,
        wind_response: 0.25,
        choppiness: 0.2,
        reflections: 0.7,
        refraction: 0.6,
        ripples: 0.8,
        flow_speed: 0.0,
        ink_lines: 0.6,
    },
    Preset {
        name: "River",
        help: "Greener, cloudier water that flows downstream with foam along the banks.",
        river: true,
        style: WaterStyle::Realistic,
        shallow: [0.50, 0.66, 0.52],
        deep: [0.04, 0.10, 0.07],
        clearness: 1.5,
        foam: 0.55,
        foam_width: 0.5,
        wave_height: 0.03,
        wave_length: 2.5,
        wind_response: 0.2,
        choppiness: 0.5,
        reflections: 0.6,
        refraction: 0.5,
        ripples: 0.6,
        flow_speed: 1.2,
        ink_lines: 0.6,
    },
    Preset {
        name: "Mountain stream",
        help: "Fast, clear, white water over a shallow bed.",
        river: true,
        style: WaterStyle::Realistic,
        shallow: [0.70, 0.86, 0.88],
        deep: [0.05, 0.14, 0.18],
        clearness: 4.0,
        foam: 0.9,
        foam_width: 0.6,
        wave_height: 0.05,
        wave_length: 1.5,
        wind_response: 0.1,
        choppiness: 0.8,
        reflections: 0.5,
        refraction: 0.6,
        ripples: 0.4,
        flow_speed: 3.0,
        ink_lines: 0.6,
    },
    Preset {
        name: "Stormy lake",
        help: "Dark water that the wind whips into tall, pointed waves.",
        river: false,
        style: WaterStyle::Realistic,
        shallow: [0.40, 0.52, 0.52],
        deep: [0.015, 0.04, 0.05],
        clearness: 1.2,
        foam: 0.7,
        foam_width: 0.6,
        wave_height: 0.12,
        wave_length: 9.0,
        wind_response: 1.0,
        choppiness: 0.8,
        reflections: 0.8,
        refraction: 0.3,
        ripples: 1.0,
        flow_speed: 0.0,
        ink_lines: 0.6,
    },
    Preset {
        name: "Stylised ink water",
        help: "Ink on paper: flat washes of colour, inked shore lines and ripple rings.",
        river: false,
        style: WaterStyle::Ink,
        shallow: [0.62, 0.72, 0.70],
        deep: [0.18, 0.27, 0.32],
        clearness: 2.5,
        foam: 0.6,
        foam_width: 0.4,
        wave_height: 0.02,
        wave_length: 6.0,
        wind_response: 0.4,
        choppiness: 0.3,
        reflections: 0.35,
        refraction: 0.25,
        ripples: 1.0,
        flow_speed: 0.0,
        ink_lines: 0.8,
    },
];

/// A built-in look by name.
pub fn preset(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_unique_names_and_valid_values() {
        for (i, p) in PRESETS.iter().enumerate() {
            assert!(PRESETS[..i].iter().all(|q| q.name != p.name), "{}", p.name);
            assert_eq!(p.look(), p.look().clamped(), "{} is out of range", p.name);
            assert_eq!(p.look().matching_preset(), Some(p.name));
        }
        assert!(PRESETS.iter().any(|p| p.look().style == WaterStyle::Ink));
        assert!(PRESETS.iter().any(|p| p.river));
    }

    #[test]
    fn rivers_flow_and_lakes_do_not() {
        for p in PRESETS {
            assert_eq!(p.river, p.look().flow_speed > 0.0, "{}", p.name);
        }
    }

    #[test]
    fn lerp_ends_match() {
        let a = preset("Calm lake").unwrap().look();
        let b = preset("Stormy lake").unwrap().look();
        assert_eq!(a.lerp(&b, 0.0), a);
        assert_eq!(a.lerp(&b, 1.0), b);
        let mid = a.lerp(&b, 0.5);
        assert!(mid.wave_height > a.wave_height && mid.wave_height < b.wave_height);
    }

    #[test]
    fn saved_look_reads_back_and_fills_missing_fields() {
        let a = preset("Stylised ink water").unwrap().look();
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("\"style\":\"ink\""));
        let back: WaterLook = serde_json::from_str(&json).unwrap();
        assert_eq!(back, a);
        let partial: WaterLook = serde_json::from_str("{\"foam\":0.1}").unwrap();
        assert_eq!(partial.foam, 0.1);
        assert_eq!(partial.clearness, WaterLook::default().clearness);
    }
}
