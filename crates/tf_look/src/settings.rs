//! What the user sets for the scene look, and the ready-made looks.

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

/// The whole-scene look. Undoable, and written to
/// `look.json` for Unity. Colours are linear RGB. "Reference pixels" are
/// pixels of a picture 1080 pixels high, so lines are the same thickness
/// on any screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookSettings {
    /// False draws the scene as it is (Natural).
    pub enabled: bool,
    /// (Light bands) 0 = smooth light, 2 to 6 = flat bands like a cartoon.
    pub light_steps: u32,
    /// (Band edges) 0 = hard edge, 1 = very soft.
    pub step_softness: f32,
    /// (Shadow colour) colour painted into the shaded side.
    pub shadow_tint: [f32; 3],
    /// (Light colour) colour painted into the lit side.
    pub light_tint: [f32; 3],
    /// (Painted colour) 0..1, how strongly the two colours above paint the scene.
    pub tint_amount: f32,
    /// (Colour strength) 0 = grey, 1 = as is, up to 1.5 = stronger.
    pub saturation: f32,
    /// (Ink colour) for outlines and hatching.
    pub ink: [f32; 3],
    /// (Outline width) in reference pixels; 0 = no outlines.
    pub outline_width: f32,
    /// (Outline strength) 0..1.
    pub outline_amount: f32,
    /// (Lines on folds) 0..1: also draw lines where a surface folds or creases.
    pub crease_lines: f32,
    /// (Hatching) 0..1: pen lines in the darker parts.
    pub hatching: f32,
    /// (Hatch gap) reference pixels between hatch lines.
    pub hatch_spacing: f32,
    /// (Hatch line width) share of the gap, 0..1.
    pub hatch_width: f32,
    /// (Hatch angle) degrees.
    pub hatch_angle: f32,
    /// (Hatch starts below) brightness (0..1) under which lines start.
    pub hatch_light: f32,
    /// (Paper colour)
    pub paper: [f32; 3],
    /// (Paper wash) 0..1: colour gives way to the paper, keeping light and dark.
    pub paper_tint: f32,
    /// (Paper grain) 0..1.
    pub grain: f32,
    /// (Grain size) reference pixels.
    pub grain_size: f32,
    /// (Sky as paper) 0..1: the sky fades to plain paper.
    pub sky_wash: f32,
}

impl Default for LookSettings {
    fn default() -> Self {
        LookPreset::Natural.settings()
    }
}

/// sRGB (as colour pickers and Unity's colour fields show it) to linear.
pub fn srgb(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// Rock Skipping's party UI ink (PartyUiTuning.Ink), as sRGB.
pub const ROCK_SKIPPING_INK: [f32; 3] = [0.106, 0.122, 0.231];
/// Rock Skipping's party UI card cream (PartyUiTuning.Card), as sRGB.
pub const ROCK_SKIPPING_CARD: [f32; 3] = [1.0, 0.965, 0.898];

/// The ready-made looks, shown first in the Look panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LookPreset {
    Natural,
    InkOnPaper,
    SoftToon,
    Watercolour,
    FlatAndGolden,
    BoldCartoon,
}

impl LookPreset {
    pub const ALL: [Self; 6] = [
        Self::Natural,
        Self::InkOnPaper,
        Self::SoftToon,
        Self::Watercolour,
        Self::FlatAndGolden,
        Self::BoldCartoon,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Natural => "Natural",
            Self::InkOnPaper => "Ink on paper",
            Self::SoftToon => "Soft toon",
            Self::Watercolour => "Watercolour",
            Self::FlatAndGolden => "Flat and golden",
            Self::BoldCartoon => "Bold cartoon",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Natural => "No style: the scene as it is lit.",
            Self::InkOnPaper => {
                "Navy ink outlines and pen hatching on cream paper, with light in three flat bands. Uses Rock Skipping's ink and card colours."
            }
            Self::SoftToon => "Light in soft bands, gentle outlines, warm light and cool shadows.",
            Self::Watercolour => {
                "Soft paint on rough paper: pale colours, faint brown edges and a paper sky."
            }
            Self::FlatAndGolden => {
                "Rock Skipping's 3D look: smooth light, golden sun, cool blue shadows and rich colour, no lines."
            }
            Self::BoldCartoon => "Thick black outlines, two hard light bands and strong colour.",
        }
    }

    pub fn settings(self) -> LookSettings {
        let ink = srgb(ROCK_SKIPPING_INK);
        let card = srgb(ROCK_SKIPPING_CARD);
        let off = LookSettings {
            enabled: false,
            light_steps: 0,
            step_softness: 0.1,
            shadow_tint: [1.0; 3],
            light_tint: [1.0; 3],
            tint_amount: 0.0,
            saturation: 1.0,
            ink,
            outline_width: 0.0,
            outline_amount: 0.0,
            crease_lines: 0.0,
            hatching: 0.0,
            hatch_spacing: 7.0,
            hatch_width: 0.35,
            hatch_angle: 45.0,
            hatch_light: 0.45,
            paper: card,
            paper_tint: 0.0,
            grain: 0.0,
            grain_size: 3.0,
            sky_wash: 0.0,
        };
        match self {
            Self::Natural => off,
            Self::InkOnPaper => LookSettings {
                enabled: true,
                light_steps: 3,
                step_softness: 0.08,
                shadow_tint: [0.62, 0.66, 0.9],
                light_tint: [1.05, 1.0, 0.9],
                tint_amount: 0.5,
                saturation: 0.55,
                outline_width: 2.0,
                outline_amount: 1.0,
                crease_lines: 0.5,
                hatching: 0.85,
                hatch_spacing: 9.0,
                hatch_light: 0.6,
                paper_tint: 0.65,
                grain: 0.25,
                sky_wash: 0.8,
                ..off
            },
            Self::SoftToon => LookSettings {
                enabled: true,
                light_steps: 3,
                step_softness: 0.35,
                shadow_tint: [0.7, 0.72, 0.95],
                light_tint: [1.08, 1.0, 0.88],
                tint_amount: 0.45,
                saturation: 1.1,
                outline_width: 1.5,
                outline_amount: 0.55,
                crease_lines: 0.2,
                grain: 0.05,
                ..off
            },
            Self::Watercolour => LookSettings {
                enabled: true,
                light_steps: 4,
                step_softness: 0.6,
                shadow_tint: [0.75, 0.72, 0.9],
                light_tint: [1.05, 1.0, 0.92],
                tint_amount: 0.4,
                saturation: 0.8,
                ink: srgb([0.42, 0.3, 0.22]),
                outline_width: 1.0,
                outline_amount: 0.35,
                crease_lines: 0.3,
                paper: srgb([0.98, 0.96, 0.92]),
                paper_tint: 0.35,
                grain: 0.18,
                grain_size: 4.0,
                sky_wash: 0.45,
                ..off
            },
            Self::FlatAndGolden => LookSettings {
                enabled: true,
                shadow_tint: [0.7, 0.78, 1.0],
                light_tint: [1.12, 1.0, 0.8],
                tint_amount: 0.55,
                saturation: 1.15,
                ..off
            },
            Self::BoldCartoon => LookSettings {
                enabled: true,
                light_steps: 2,
                step_softness: 0.04,
                shadow_tint: [0.75, 0.75, 0.95],
                tint_amount: 0.3,
                saturation: 1.25,
                ink: [0.01, 0.01, 0.012],
                outline_width: 3.0,
                outline_amount: 1.0,
                crease_lines: 0.6,
                ..off
            },
        }
    }

    /// The preset these settings are, if any.
    pub fn matching(s: &LookSettings) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.settings().same_as(s))
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn close3(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|k| close(a[k], b[k]))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| lerp(a[k], b[k], t))
}

impl LookSettings {
    /// Equal to within rounding.
    pub fn same_as(&self, o: &Self) -> bool {
        self.enabled == o.enabled
            && self.light_steps == o.light_steps
            && close(self.step_softness, o.step_softness)
            && close3(self.shadow_tint, o.shadow_tint)
            && close3(self.light_tint, o.light_tint)
            && close(self.tint_amount, o.tint_amount)
            && close(self.saturation, o.saturation)
            && close3(self.ink, o.ink)
            && close(self.outline_width, o.outline_width)
            && close(self.outline_amount, o.outline_amount)
            && close(self.crease_lines, o.crease_lines)
            && close(self.hatching, o.hatching)
            && close(self.hatch_spacing, o.hatch_spacing)
            && close(self.hatch_width, o.hatch_width)
            && close(self.hatch_angle, o.hatch_angle)
            && close(self.hatch_light, o.hatch_light)
            && close3(self.paper, o.paper)
            && close(self.paper_tint, o.paper_tint)
            && close(self.grain, o.grain)
            && close(self.grain_size, o.grain_size)
            && close(self.sky_wash, o.sky_wash)
    }

    /// Name for the History list and the status bar.
    pub fn name(&self) -> String {
        match LookPreset::matching(self) {
            Some(p) => p.label().to_string(),
            None if self.enabled => "Custom look".to_string(),
            None => "Natural".to_string(),
        }
    }

    /// Blend two looks for timeline keys. Light bands and on/off switch
    /// half way.
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let pick = |a, b| if t < 0.5 { a } else { b };
        // A look blending in from Natural starts from no effect, not a jump.
        let (a, b) = (self.effective(), other.effective());
        Self {
            enabled: self.enabled || other.enabled,
            light_steps: pick(a.light_steps, b.light_steps),
            step_softness: lerp(a.step_softness, b.step_softness, t),
            shadow_tint: lerp3(a.shadow_tint, b.shadow_tint, t),
            light_tint: lerp3(a.light_tint, b.light_tint, t),
            tint_amount: lerp(a.tint_amount, b.tint_amount, t),
            saturation: lerp(a.saturation, b.saturation, t),
            ink: lerp3(a.ink, b.ink, t),
            outline_width: lerp(a.outline_width, b.outline_width, t),
            outline_amount: lerp(a.outline_amount, b.outline_amount, t),
            crease_lines: lerp(a.crease_lines, b.crease_lines, t),
            hatching: lerp(a.hatching, b.hatching, t),
            hatch_spacing: lerp(a.hatch_spacing, b.hatch_spacing, t),
            hatch_width: lerp(a.hatch_width, b.hatch_width, t),
            hatch_angle: lerp(a.hatch_angle, b.hatch_angle, t),
            hatch_light: lerp(a.hatch_light, b.hatch_light, t),
            paper: lerp3(a.paper, b.paper, t),
            paper_tint: lerp(a.paper_tint, b.paper_tint, t),
            grain: lerp(a.grain, b.grain, t),
            grain_size: lerp(a.grain_size, b.grain_size, t),
            sky_wash: lerp(a.sky_wash, b.sky_wash, t),
        }
    }

    /// These settings with every effect at zero when the look is off.
    fn effective(&self) -> Self {
        if self.enabled {
            return self.clone();
        }
        Self {
            light_steps: 0,
            tint_amount: 0.0,
            saturation: 1.0,
            outline_amount: 0.0,
            crease_lines: 0.0,
            hatching: 0.0,
            paper_tint: 0.0,
            grain: 0.0,
            sky_wash: 0.0,
            ..self.clone()
        }
    }

    /// True when the picture needs the pass drawn over it (lines, paper).
    pub fn needs_overlay(&self) -> bool {
        self.enabled
            && ((self.outline_width > 0.0 && self.outline_amount > 0.0)
                || self.hatching > 0.0
                || self.paper_tint > 0.0
                || self.grain > 0.0
                || self.sky_wash > 0.0)
    }

    /// Values for the GPU. `view_height` is the picture's height in pixels.
    pub fn uniforms(&self, view_height: u32) -> LookUniforms {
        let s = self.effective();
        let on = if self.enabled { 1.0 } else { 0.0 };
        let v3 = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        LookUniforms {
            a: [
                on,
                s.light_steps as f32,
                s.step_softness.clamp(0.0, 1.0),
                s.saturation.clamp(0.0, 2.0),
            ],
            shadow: v3(s.shadow_tint, s.tint_amount.clamp(0.0, 1.0)),
            light: v3(s.light_tint, s.sky_wash.clamp(0.0, 1.0)),
            ink: v3(s.ink, s.hatching.clamp(0.0, 1.0)),
            hatch: [
                s.hatch_spacing.max(1.0),
                s.hatch_width.clamp(0.0, 1.0),
                s.hatch_angle,
                s.hatch_light.clamp(0.01, 1.0),
            ],
            paper: v3(s.paper, s.paper_tint.clamp(0.0, 1.0)),
            grain: [
                s.grain.clamp(0.0, 1.0),
                s.grain_size.max(0.5),
                s.outline_width.max(0.0),
                s.outline_amount.clamp(0.0, 1.0),
            ],
            frame: [
                1080.0 / view_height.max(1) as f32,
                s.crease_lines.clamp(0.0, 1.0),
                0.0,
                0.0,
            ],
        }
    }

    /// A History line for a change from `before`, or None if nothing changed.
    pub fn describe_change(&self, before: &Self) -> Option<String> {
        if self.same_as(before) {
            return None;
        }
        if let Some(p) = LookPreset::matching(self) {
            return Some(format!("Look: {}", p.label()));
        }
        let what = if self.outline_width != before.outline_width
            || self.outline_amount != before.outline_amount
        {
            "outlines"
        } else if self.hatching != before.hatching
            || self.hatch_spacing != before.hatch_spacing
            || self.hatch_width != before.hatch_width
            || self.hatch_angle != before.hatch_angle
            || self.hatch_light != before.hatch_light
        {
            "hatching"
        } else if self.grain != before.grain
            || self.grain_size != before.grain_size
            || self.paper != before.paper
            || self.paper_tint != before.paper_tint
            || self.sky_wash != before.sky_wash
        {
            "paper"
        } else if self.light_steps != before.light_steps
            || self.step_softness != before.step_softness
        {
            "light bands"
        } else if self.ink != before.ink {
            "ink colour"
        } else {
            "colours"
        };
        Some(format!("Look: changed {what}"))
    }
}

/// The look as the GPU reads it. Matches `Look` in look.wgsl and the Unity
/// globals (export-notes.md, "Painted and stylised looks").
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default, Pod, Zeroable)]
pub struct LookUniforms {
    pub a: [f32; 4],
    pub shadow: [f32; 4],
    pub light: [f32; 4],
    pub ink: [f32; 4],
    pub hatch: [f32; 4],
    pub paper: [f32; 4],
    pub grain: [f32; 4],
    pub frame: [f32; 4],
}

impl LookUniforms {
    /// Names of the 8 values in order, as Unity global shader values.
    pub const NAMES: [&'static str; 8] = [
        "tfl_a",
        "tfl_shadow",
        "tfl_light",
        "tfl_ink",
        "tfl_hatch",
        "tfl_paper",
        "tfl_grain",
        "tfl_frame",
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_found_again() {
        for p in LookPreset::ALL {
            assert_eq!(LookPreset::matching(&p.settings()), Some(p), "{p:?}");
            assert!(p.help().ends_with('.'));
        }
        assert!(!LookSettings::default().enabled);
    }

    #[test]
    fn ink_on_paper_uses_rock_skipping_colours() {
        let s = LookPreset::InkOnPaper.settings();
        assert_eq!(s.ink, srgb(ROCK_SKIPPING_INK));
        assert_eq!(s.paper, srgb(ROCK_SKIPPING_CARD));
        // sRGB 0.231 is about 0.0437 linear.
        assert!((s.ink[2] - 0.0437).abs() < 0.001);
    }

    #[test]
    fn natural_uploads_as_off() {
        let u = LookPreset::Natural.settings().uniforms(1080);
        assert_eq!(u.a[0], 0.0);
        assert_eq!(u.ink[3], 0.0);
        assert_eq!(u.frame[0], 1.0);
        assert!(!LookPreset::Natural.settings().needs_overlay());
        assert!(LookPreset::InkOnPaper.settings().needs_overlay());
        assert!(!LookPreset::FlatAndGolden.settings().needs_overlay());
    }

    #[test]
    fn reference_pixels_follow_the_view_height() {
        let u = LookPreset::InkOnPaper.settings().uniforms(540);
        assert_eq!(u.frame[0], 2.0);
    }

    #[test]
    fn uniform_size_is_eight_vec4() {
        assert_eq!(std::mem::size_of::<LookUniforms>(), 128);
    }

    #[test]
    fn blending_from_natural_starts_with_no_effect() {
        let a = LookPreset::Natural.settings();
        let b = LookPreset::InkOnPaper.settings();
        let start = a.lerp(&b, 0.0);
        assert!(start.enabled);
        assert_eq!(start.hatching, 0.0);
        assert_eq!(start.uniforms(1080).a[1], 0.0);
        assert!(a.lerp(&b, 1.0).same_as(&b));
        assert!((a.lerp(&b, 0.5).hatching - 0.425).abs() < 1e-5);
    }

    #[test]
    fn history_lines_are_plain() {
        let a = LookPreset::Natural.settings();
        let b = LookPreset::Watercolour.settings();
        assert_eq!(b.describe_change(&a).as_deref(), Some("Look: Watercolour"));
        assert_eq!(a.describe_change(&a), None);
        let mut c = b.clone();
        c.outline_width = 4.0;
        assert_eq!(
            c.describe_change(&b).as_deref(),
            Some("Look: changed outlines")
        );
        assert_eq!(c.name(), "Custom look");
    }

    #[test]
    fn json_keeps_every_field() {
        let s = LookPreset::InkOnPaper.settings();
        let text = serde_json::to_string(&s).unwrap();
        let back: LookSettings = serde_json::from_str(&text).unwrap();
        assert!(back.same_as(&s));
        // Missing fields take the Natural values.
        let partial: LookSettings = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(partial.enabled);
        assert_eq!(partial.saturation, 1.0);
    }
}
