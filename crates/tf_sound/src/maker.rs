//! The sound maker: short game sounds (jumps, pickups, hits...) made from a
//! few settings, in the spirit of sfxr.
//!
//! [`MakerSettings`] is what the user sets; [`make`] turns it into a sound.
//! Each setting is a [`Slider`] with a plain name, a unit and a range, so
//! the editor draws them all the same way and [`randomise`] and [`vary`]
//! always stay inside the ranges. The same settings always make the same
//! sound.

use serde::{Deserialize, Serialize};

use crate::data::{RATE, SoundData};
use crate::dsp::{HighPass, LowPass, Noise};

/// The basic sound the maker starts from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tone {
    /// A square wave: bright and old-console-like.
    #[default]
    Beep,
    /// A saw wave: buzzy.
    Buzz,
    /// A sine wave: soft and pure.
    Smooth,
    /// Noise: hiss, crunch and bangs.
    Noise,
}

impl Tone {
    pub const ALL: [Tone; 4] = [Self::Beep, Self::Buzz, Self::Smooth, Self::Noise];

    pub fn label(self) -> &'static str {
        match self {
            Self::Beep => "Beep",
            Self::Buzz => "Buzz",
            Self::Smooth => "Smooth",
            Self::Noise => "Noise",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Beep => "A bright, hollow tone, like old game consoles.",
            Self::Buzz => "A buzzy tone with a lot of edge.",
            Self::Smooth => "A soft, pure tone.",
            Self::Noise => "Hiss and crackle, for hits, splashes and bangs.",
        }
    }
}

/// Everything the sound maker's sliders set. Saved with the scene, and
/// beside each saved sound so it can be changed again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MakerSettings {
    pub tone: Tone,
    /// Hertz.
    pub pitch: f32,
    /// Octaves per second the pitch moves (up is positive).
    pub pitch_slide: f32,
    /// How far the pitch wobbles, 0 to 1 (1 = a whole tone each way).
    pub wobble: f32,
    /// Wobbles per second.
    pub wobble_speed: f32,
    /// Seconds to rise from silence.
    pub start: f32,
    /// Seconds at full loudness.
    pub hold: f32,
    /// Seconds to fade to silence.
    pub fade: f32,
    /// Extra loudness right at the start, 0 to 1.
    pub punch: f32,
    /// How much high sound gets through, 0 (muffled) to 1 (all).
    pub brightness: f32,
    /// How much low sound is taken away, 0 (none) to 1 (thin and tinny).
    pub thinness: f32,
    /// Rough, crushed sound, 0 to 1.
    pub crunch: f32,
    /// Times per second the sound starts its pitch over. 0 is off.
    pub repeat_speed: f32,
    /// Semitones the pitch jumps by, part way through.
    pub jump: f32,
    /// Seconds into the sound when the pitch jumps. 0 is off.
    pub jump_at: f32,
    /// 0 to 1.
    pub volume: f32,
    /// Picks the noise; the same seed gives the same sound.
    pub seed: u64,
}

impl Default for MakerSettings {
    fn default() -> Self {
        Preset::Pickup.settings()
    }
}

/// One slider of the sound maker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slider {
    Pitch,
    PitchSlide,
    Wobble,
    WobbleSpeed,
    Start,
    Hold,
    Fade,
    Punch,
    Brightness,
    Thinness,
    Crunch,
    RepeatSpeed,
    Jump,
    JumpAt,
    Volume,
}

/// Groups of sliders, in the order the Inspector shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SliderGroup {
    Sound,
    Timing,
    Colour,
    Repeat,
}

impl SliderGroup {
    pub const ALL: [SliderGroup; 4] = [Self::Sound, Self::Timing, Self::Colour, Self::Repeat];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sound => "Sound",
            Self::Timing => "Timing",
            Self::Colour => "Colour",
            Self::Repeat => "Repeat and jump",
        }
    }

    pub fn sliders(self) -> &'static [Slider] {
        match self {
            Self::Sound => &[
                Slider::Pitch,
                Slider::PitchSlide,
                Slider::Wobble,
                Slider::WobbleSpeed,
                Slider::Volume,
            ],
            Self::Timing => &[Slider::Start, Slider::Hold, Slider::Fade, Slider::Punch],
            Self::Colour => &[Slider::Brightness, Slider::Thinness, Slider::Crunch],
            Self::Repeat => &[Slider::RepeatSpeed, Slider::Jump, Slider::JumpAt],
        }
    }
}

impl Slider {
    pub const ALL: [Slider; 15] = [
        Self::Pitch,
        Self::PitchSlide,
        Self::Wobble,
        Self::WobbleSpeed,
        Self::Start,
        Self::Hold,
        Self::Fade,
        Self::Punch,
        Self::Brightness,
        Self::Thinness,
        Self::Crunch,
        Self::RepeatSpeed,
        Self::Jump,
        Self::JumpAt,
        Self::Volume,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pitch => "Pitch",
            Self::PitchSlide => "Pitch slide",
            Self::Wobble => "Wobble",
            Self::WobbleSpeed => "Wobble speed",
            Self::Start => "Start",
            Self::Hold => "Hold",
            Self::Fade => "Fade out",
            Self::Punch => "Punch",
            Self::Brightness => "Brightness",
            Self::Thinness => "Thinness",
            Self::Crunch => "Crunch",
            Self::RepeatSpeed => "Repeat speed",
            Self::Jump => "Pitch jump",
            Self::JumpAt => "Jump at",
            Self::Volume => "Volume",
        }
    }

    /// The unit shown after the number.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Pitch => "Hz",
            Self::PitchSlide => "octaves/s",
            Self::WobbleSpeed => "per second",
            Self::Start | Self::Hold | Self::Fade | Self::JumpAt => "s",
            Self::RepeatSpeed => "per second",
            Self::Jump => "semitones",
            Self::Wobble
            | Self::Punch
            | Self::Brightness
            | Self::Thinness
            | Self::Crunch
            | Self::Volume => "%",
        }
    }

    /// Whether the number is shown as a percent (0 to 1 stored).
    pub fn percent(self) -> bool {
        self.unit() == "%"
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Pitch => "How high or low the sound starts.",
            Self::PitchSlide => {
                "How fast the pitch moves while it plays. Up for a jump, down for a fall."
            }
            Self::Wobble => "How much the pitch wobbles up and down, like a siren.",
            Self::WobbleSpeed => "How many wobbles each second.",
            Self::Start => "How long the sound takes to rise from silence.",
            Self::Hold => "How long the sound stays at full loudness.",
            Self::Fade => "How long the sound takes to fade to silence.",
            Self::Punch => "Extra loudness right at the start, for a sharper hit.",
            Self::Brightness => "How much high sound gets through. Lower it for a muffled sound.",
            Self::Thinness => "Takes away low sound. Raise it for a thin, tinny sound.",
            Self::Crunch => "Makes the sound rough and crushed, like an old game.",
            Self::RepeatSpeed => {
                "How many times each second the pitch starts over. 0 turns it off."
            }
            Self::Jump => {
                "How far the pitch jumps part way through, in semitones (12 is an octave)."
            }
            Self::JumpAt => "When the pitch jumps. 0 turns the jump off.",
            Self::Volume => "How loud the made sound is.",
        }
    }

    /// The smallest and largest value.
    pub fn range(self) -> (f32, f32) {
        match self {
            Self::Pitch => (40.0, 4000.0),
            Self::PitchSlide => (-8.0, 8.0),
            Self::Wobble => (0.0, 1.0),
            Self::WobbleSpeed => (0.0, 30.0),
            Self::Start => (0.0, 1.0),
            Self::Hold => (0.0, 2.0),
            Self::Fade => (0.0, 2.0),
            Self::Punch => (0.0, 1.0),
            Self::Brightness => (0.0, 1.0),
            Self::Thinness => (0.0, 1.0),
            Self::Crunch => (0.0, 1.0),
            Self::RepeatSpeed => (0.0, 20.0),
            Self::Jump => (-12.0, 12.0),
            Self::JumpAt => (0.0, 1.0),
            Self::Volume => (0.0, 1.0),
        }
    }

    /// Pitch is easier to set on a log scale.
    pub fn logarithmic(self) -> bool {
        self == Self::Pitch
    }

    pub fn get(self, s: &MakerSettings) -> f32 {
        match self {
            Self::Pitch => s.pitch,
            Self::PitchSlide => s.pitch_slide,
            Self::Wobble => s.wobble,
            Self::WobbleSpeed => s.wobble_speed,
            Self::Start => s.start,
            Self::Hold => s.hold,
            Self::Fade => s.fade,
            Self::Punch => s.punch,
            Self::Brightness => s.brightness,
            Self::Thinness => s.thinness,
            Self::Crunch => s.crunch,
            Self::RepeatSpeed => s.repeat_speed,
            Self::Jump => s.jump,
            Self::JumpAt => s.jump_at,
            Self::Volume => s.volume,
        }
    }

    /// Sets the value, kept inside the range.
    pub fn set(self, s: &mut MakerSettings, v: f32) {
        let (a, b) = self.range();
        let v = if v.is_finite() { v.clamp(a, b) } else { a };
        match self {
            Self::Pitch => s.pitch = v,
            Self::PitchSlide => s.pitch_slide = v,
            Self::Wobble => s.wobble = v,
            Self::WobbleSpeed => s.wobble_speed = v,
            Self::Start => s.start = v,
            Self::Hold => s.hold = v,
            Self::Fade => s.fade = v,
            Self::Punch => s.punch = v,
            Self::Brightness => s.brightness = v,
            Self::Thinness => s.thinness = v,
            Self::Crunch => s.crunch = v,
            Self::RepeatSpeed => s.repeat_speed = v,
            Self::Jump => s.jump = v,
            Self::JumpAt => s.jump_at = v,
            Self::Volume => s.volume = v,
        }
    }
}

/// Ready-made starting points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Preset {
    Jump,
    Pickup,
    Hit,
    Click,
    Splash,
    Explosion,
    PowerUp,
}

impl Preset {
    pub const ALL: [Preset; 7] = [
        Self::Jump,
        Self::Pickup,
        Self::Hit,
        Self::Click,
        Self::Splash,
        Self::Explosion,
        Self::PowerUp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Jump => "Jump",
            Self::Pickup => "Pickup",
            Self::Hit => "Hit",
            Self::Click => "Click",
            Self::Splash => "Splash",
            Self::Explosion => "Explosion",
            Self::PowerUp => "Power-up",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Jump => "A rising boing for jumping.",
            Self::Pickup => "A bright two-note ding for coins and pickups.",
            Self::Hit => "A short thud for being hit.",
            Self::Click => "A tiny tick for buttons and menus.",
            Self::Splash => "A wet hiss for falling into water.",
            Self::Explosion => "A long rumbling bang.",
            Self::PowerUp => "A rising, repeating sweep for getting stronger.",
        }
    }

    /// File-friendly name, used for new sounds ("jump", "power_up").
    pub fn stem(self) -> &'static str {
        match self {
            Self::Jump => "jump",
            Self::Pickup => "pickup",
            Self::Hit => "hit",
            Self::Click => "click",
            Self::Splash => "splash",
            Self::Explosion => "explosion",
            Self::PowerUp => "power_up",
        }
    }

    /// The preset's own settings.
    pub fn settings(self) -> MakerSettings {
        let base = MakerSettings {
            tone: Tone::Beep,
            pitch: 440.0,
            pitch_slide: 0.0,
            wobble: 0.0,
            wobble_speed: 0.0,
            start: 0.0,
            hold: 0.1,
            fade: 0.2,
            punch: 0.0,
            brightness: 1.0,
            thinness: 0.0,
            crunch: 0.0,
            repeat_speed: 0.0,
            jump: 0.0,
            jump_at: 0.0,
            volume: 0.7,
            seed: 1,
        };
        match self {
            Self::Jump => MakerSettings {
                tone: Tone::Beep,
                pitch: 300.0,
                pitch_slide: 3.0,
                hold: 0.08,
                fade: 0.2,
                thinness: 0.2,
                ..base
            },
            Self::Pickup => MakerSettings {
                tone: Tone::Beep,
                pitch: 1000.0,
                hold: 0.06,
                fade: 0.25,
                punch: 0.4,
                jump: 7.0,
                jump_at: 0.06,
                ..base
            },
            Self::Hit => MakerSettings {
                tone: Tone::Noise,
                pitch: 200.0,
                pitch_slide: -3.0,
                hold: 0.03,
                fade: 0.18,
                punch: 0.7,
                brightness: 0.45,
                ..base
            },
            Self::Click => MakerSettings {
                tone: Tone::Beep,
                pitch: 1800.0,
                hold: 0.0,
                fade: 0.03,
                punch: 0.5,
                thinness: 0.5,
                volume: 0.5,
                ..base
            },
            Self::Splash => MakerSettings {
                tone: Tone::Noise,
                pitch: 1200.0,
                pitch_slide: -1.0,
                start: 0.02,
                hold: 0.1,
                fade: 0.5,
                brightness: 0.7,
                thinness: 0.3,
                wobble: 0.3,
                wobble_speed: 9.0,
                ..base
            },
            Self::Explosion => MakerSettings {
                tone: Tone::Noise,
                pitch: 90.0,
                pitch_slide: -0.8,
                hold: 0.2,
                fade: 1.2,
                punch: 0.8,
                brightness: 0.3,
                crunch: 0.3,
                ..base
            },
            Self::PowerUp => MakerSettings {
                tone: Tone::Beep,
                pitch: 250.0,
                pitch_slide: 2.0,
                hold: 0.4,
                fade: 0.3,
                repeat_speed: 6.0,
                thinness: 0.1,
                ..base
            },
        }
    }
}

/// Longest sound the maker makes, in seconds.
pub const MAX_SECONDS: f32 = 5.0;

/// Makes the sound. The same settings always give the same sound.
pub fn make(s: &MakerSettings) -> SoundData {
    let total = (s.start + s.hold + s.fade).clamp(0.01, MAX_SECONDS);
    let n = (total * RATE as f32) as usize;
    let mut noise = Noise::new(s.seed);
    // Noise holds each value for a while, lower pitch = longer, like sfxr.
    let mut noise_value = noise.signed();
    let mut noise_phase = 0.0f32;
    let mut phase = 0.0f32;
    let bright_cut = 200.0 * 110.0f32.powf(s.brightness.clamp(0.0, 1.0));
    let mut lp = LowPass::new(bright_cut);
    let mut lp2 = LowPass::new(bright_cut);
    let mut hp = HighPass::new(10.0 + 1500.0 * s.thinness.clamp(0.0, 1.0).powi(2));
    let crush_levels = 2.0 + 60.0 * (1.0 - s.crunch.clamp(0.0, 1.0)).powi(2);
    let crush_hold = 1 + (s.crunch.clamp(0.0, 1.0) * 12.0) as usize;
    let mut held = 0.0f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        // Pitch over time.
        let since = if s.repeat_speed > 0.0 {
            t % (1.0 / s.repeat_speed)
        } else {
            t
        };
        let mut octaves = s.pitch_slide * since;
        if s.jump_at > 0.0 && t >= s.jump_at {
            octaves += s.jump / 12.0;
        }
        octaves += s.wobble * (1.0 / 6.0) * (2.0 * std::f32::consts::PI * s.wobble_speed * t).sin();
        let freq = (s.pitch * 2f32.powf(octaves)).clamp(20.0, 12_000.0);
        phase = (phase + freq / RATE as f32).fract();
        let raw = match s.tone {
            Tone::Beep => {
                if phase < 0.5 {
                    0.6
                } else {
                    -0.6
                }
            }
            Tone::Buzz => (phase * 2.0 - 1.0) * 0.6,
            Tone::Smooth => (phase * 2.0 * std::f32::consts::PI).sin() * 0.8,
            Tone::Noise => {
                noise_phase += freq * 8.0 / RATE as f32;
                if noise_phase >= 1.0 {
                    noise_phase = noise_phase.fract();
                    noise_value = noise.signed();
                }
                noise_value * 0.8
            }
        };
        // Loudness shape: rise, hold, fade, with an optional punch.
        let env = if t < s.start {
            t / s.start.max(1e-4)
        } else if t < s.start + s.hold {
            1.0 + s.punch * (1.0 - (t - s.start) / s.hold.max(1e-4))
        } else {
            let u = (t - s.start - s.hold) / s.fade.max(1e-4);
            (1.0 - u).max(0.0).powi(2) * if s.hold <= 0.0 { 1.0 + s.punch } else { 1.0 }
        };
        let mut x = hp.run(lp2.run(lp.run(raw)));
        if s.crunch > 0.0 {
            if i % crush_hold == 0 {
                held = (x * crush_levels).round() / crush_levels;
            }
            x = held;
        }
        out.push(x * env);
    }
    // Short fades at each end so it never clicks, then fit the volume.
    let edge = (RATE as usize / 200).min(n / 2);
    for k in 0..edge {
        let g = k as f32 / edge as f32;
        out[k] *= g;
        out[n - 1 - k] *= g;
    }
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let want = 0.9 * s.volume.clamp(0.0, 1.0);
    if peak > 1e-6 {
        let g = want / peak;
        for v in &mut out {
            *v *= g;
        }
    }
    SoundData::from_mono(&out)
}

/// A new sound of the same kind as `preset`, picked at random from `seed`.
/// Every slider stays in its range.
pub fn randomise(preset: Preset, seed: u64) -> MakerSettings {
    let mut s = preset.settings();
    let mut r = Noise::new(seed);
    for slider in Slider::ALL {
        if slider == Slider::Volume {
            continue;
        }
        let (a, b) = slider.range();
        let v = slider.get(&s);
        // Stay near the preset so a Jump still sounds like a jump.
        let spread = (b - a) * 0.25;
        let nv = if slider.logarithmic() {
            v * 2f32.powf(r.range(-1.0, 1.0))
        } else {
            v + r.range(-spread, spread)
        };
        slider.set(&mut s, nv);
    }
    s.seed = r.next_u64();
    s
}

/// Nudges every slider a little (a tenth of its range at most), from `seed`.
pub fn vary(s: &MakerSettings, seed: u64) -> MakerSettings {
    let mut out = s.clone();
    let mut r = Noise::new(seed);
    for slider in Slider::ALL {
        if slider == Slider::Volume {
            continue;
        }
        let (a, b) = slider.range();
        let v = slider.get(&out);
        let nv = if slider.logarithmic() {
            v * 2f32.powf(r.range(-0.15, 0.15))
        } else {
            v + r.range(-0.1, 0.1) * (b - a)
        };
        slider.set(&mut out, nv);
    }
    out.seed = r.next_u64();
    out
}
