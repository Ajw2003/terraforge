//! Layers, blend modes and masks.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::channel::{Channel, ChannelSet};
use crate::fill::FillSource;
use crate::plane::Plane;

/// How a layer mixes with what is under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendMode {
    /// The layer covers what is under it.
    #[default]
    Normal,
    /// Darkens: multiplies the two.
    Multiply,
    /// Lightens: the opposite of Multiply.
    Screen,
    /// Multiply in the darks, Screen in the lights: more contrast.
    Overlay,
    /// A gentle Overlay.
    SoftLight,
    /// Adds the layer on top (good for height and glow).
    Add,
    /// Takes the layer away (good for dents in height).
    Subtract,
    /// Keeps whichever is darker.
    Darken,
    /// Keeps whichever is lighter.
    Lighten,
}

impl BlendMode {
    pub const ALL: [BlendMode; 9] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Overlay,
        BlendMode::SoftLight,
        BlendMode::Add,
        BlendMode::Subtract,
        BlendMode::Darken,
        BlendMode::Lighten,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BlendMode::Normal => "Normal (cover)",
            BlendMode::Multiply => "Multiply (darken)",
            BlendMode::Screen => "Screen (lighten)",
            BlendMode::Overlay => "Overlay (contrast)",
            BlendMode::SoftLight => "Soft light",
            BlendMode::Add => "Add",
            BlendMode::Subtract => "Subtract",
            BlendMode::Darken => "Darker of the two",
            BlendMode::Lighten => "Lighter of the two",
        }
    }

    /// The mixed value of one number, before opacity and mask.
    pub fn mix(self, under: f32, over: f32) -> f32 {
        match self {
            BlendMode::Normal => over,
            BlendMode::Multiply => under * over,
            BlendMode::Screen => 1.0 - (1.0 - under) * (1.0 - over),
            BlendMode::Overlay => {
                if under < 0.5 {
                    2.0 * under * over
                } else {
                    1.0 - 2.0 * (1.0 - under) * (1.0 - over)
                }
            }
            BlendMode::SoftLight => (1.0 - 2.0 * over) * under * under + 2.0 * over * under,
            BlendMode::Add => under + over,
            BlendMode::Subtract => under - over,
            BlendMode::Darken => under.min(over),
            BlendMode::Lighten => under.max(over),
        }
    }

    /// For height, Add and Subtract measure from the flat middle (0.5), so
    /// a flat fill changes nothing.
    pub fn mix_height(self, under: f32, over: f32) -> f32 {
        match self {
            BlendMode::Add => under + (over - 0.5),
            BlendMode::Subtract => under - (over - 0.5),
            m => m.mix(under, over),
        }
    }
}

/// Plain values for every channel: what a brush paints and what a plain
/// fill fills with. Colours are linear.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Values {
    pub base_colour: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    /// 0.5 is flat.
    pub height: f32,
    pub emissive: [f32; 3],
}

impl Default for Values {
    fn default() -> Self {
        Self {
            base_colour: [0.8, 0.2, 0.15],
            roughness: 0.5,
            metallic: 0.0,
            height: 0.5,
            emissive: [0.0; 3],
        }
    }
}

impl Values {
    pub fn get(&self, c: Channel) -> [f32; 3] {
        match c {
            Channel::BaseColour => self.base_colour,
            Channel::Roughness => [self.roughness; 3],
            Channel::Metallic => [self.metallic; 3],
            Channel::Height => [self.height; 3],
            Channel::Normal => [0.5, 0.5, 1.0],
            Channel::Emissive => self.emissive,
        }
    }
}

/// A fill layer: covers the whole model, shaped only by its mask.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fill {
    pub source: FillSource,
    /// Used when `source` is `Plain`, and for channels a texture leaves out.
    pub values: Values,
    /// How many times a texture repeats across the UV layout.
    pub repeat: f32,
    /// Colour the fill's base colour is multiplied by (white keeps it).
    pub tint: [f32; 3],
}

impl Default for Fill {
    fn default() -> Self {
        Self {
            source: FillSource::Plain,
            values: Values::default(),
            repeat: 1.0,
            tint: [1.0; 3],
        }
    }
}

/// What a layer holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LayerKind {
    /// Painted by hand. One plane per channel, made on first stroke.
    /// Planes sit behind `Arc` so undo copies of the layer list are cheap.
    Paint {
        #[serde(skip)]
        planes: BTreeMap<Channel, Arc<Plane>>,
    },
    Fill(Fill),
}

/// Smart mask kinds, worked out from the model's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmartKind {
    /// Sharp outside edges and bumps, where paint wears off first.
    WornEdges,
    /// Inside corners, gaps and creases, where dirt gathers.
    DirtInGaps,
    /// Places light hardly reaches (ambient occlusion).
    Shadowed,
    /// Surfaces facing the sky, where dust, moss or snow settles.
    FacingUp,
    /// From the bottom of the model up, like splashed mud or a water line.
    FromTheBottom,
}

impl SmartKind {
    pub const ALL: [SmartKind; 5] = [
        SmartKind::WornEdges,
        SmartKind::DirtInGaps,
        SmartKind::Shadowed,
        SmartKind::FacingUp,
        SmartKind::FromTheBottom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SmartKind::WornEdges => "Worn edges",
            SmartKind::DirtInGaps => "Dirt in gaps",
            SmartKind::Shadowed => "Shadowed places",
            SmartKind::FacingUp => "Facing up (dust, moss)",
            SmartKind::FromTheBottom => "From the bottom up",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            SmartKind::WornEdges => {
                "Shows the layer on sharp outside edges and bumps, where paint wears off first. Uses the baked edges and curvature."
            }
            SmartKind::DirtInGaps => {
                "Shows the layer in inside corners, gaps and creases. Uses the baked inside edges and ambient occlusion."
            }
            SmartKind::Shadowed => {
                "Shows the layer where little light reaches (ambient occlusion: how hidden a spot is)."
            }
            SmartKind::FacingUp => "Shows the layer on surfaces that face the sky.",
            SmartKind::FromTheBottom => {
                "Shows the layer near the bottom of the model, fading upward."
            }
        }
    }
}

/// A mask worked out from the model's shape.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmartMask {
    pub kind: SmartKind,
    /// How much of the model it covers, 0 to 1.
    pub amount: f32,
    /// 0 is a hard border, 1 a very soft one.
    pub softness: f32,
    /// How much noise breaks the border up, 0 to 1.
    pub breakup: f32,
    /// Size of the noise blotches, metres.
    pub breakup_size: f32,
    pub seed: u32,
}

impl SmartMask {
    pub fn new(kind: SmartKind) -> Self {
        Self {
            kind,
            amount: 0.5,
            softness: 0.3,
            breakup: 0.35,
            breakup_size: 0.15,
            seed: 7,
        }
    }
}

/// Where a mask starts before painting on it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum MaskBase {
    /// Shows the whole layer; paint black to hide parts.
    White,
    /// Hides the whole layer; paint white to show parts.
    Black,
    Smart(SmartMask),
}

/// Says where a layer shows. Painting on the mask overrides its base.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mask {
    pub base: MaskBase,
    /// Grey plane: value is white/black, coverage is how much the painting
    /// overrides the base.
    #[serde(skip)]
    pub painted: Option<Arc<Plane>>,
    pub invert: bool,
}

impl Mask {
    pub fn new(base: MaskBase) -> Self {
        Self {
            base,
            painted: None,
            invert: false,
        }
    }
}

/// One layer of the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    /// Stays the same while the layer exists.
    pub id: u64,
    pub name: String,
    pub visible: bool,
    /// 0 to 1.
    pub opacity: f32,
    pub blend: BlendMode,
    /// Channels this layer changes; the rest pass through.
    pub channels: ChannelSet,
    pub kind: LayerKind,
    pub mask: Option<Mask>,
}

impl Layer {
    pub fn paint(name: &str) -> Self {
        Self {
            id: 0,
            name: name.into(),
            visible: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            channels: ChannelSet::default(),
            kind: LayerKind::Paint {
                planes: BTreeMap::new(),
            },
            mask: None,
        }
    }

    pub fn fill(name: &str, fill: Fill) -> Self {
        Self {
            kind: LayerKind::Fill(fill),
            channels: ChannelSet::only(&[
                Channel::BaseColour,
                Channel::Roughness,
                Channel::Metallic,
            ]),
            ..Self::paint(name)
        }
    }

    pub fn is_paint(&self) -> bool {
        matches!(self.kind, LayerKind::Paint { .. })
    }

    /// Short words for the layer list.
    pub fn kind_words(&self) -> String {
        match &self.kind {
            LayerKind::Paint { .. } => "Paint".into(),
            LayerKind::Fill(f) => format!("Fill: {}", f.source.label()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_modes_behave() {
        assert_eq!(BlendMode::Normal.mix(0.2, 0.7), 0.7);
        assert!((BlendMode::Multiply.mix(0.5, 0.5) - 0.25).abs() < 1e-6);
        assert!((BlendMode::Screen.mix(0.5, 0.5) - 0.75).abs() < 1e-6);
        assert_eq!(BlendMode::Darken.mix(0.2, 0.7), 0.2);
        assert_eq!(BlendMode::Lighten.mix(0.2, 0.7), 0.7);
        // Overlay keeps black and white.
        assert_eq!(BlendMode::Overlay.mix(0.0, 0.8), 0.0);
        assert!((BlendMode::Overlay.mix(1.0, 0.2) - 1.0).abs() < 1e-6);
        // Flat height added changes nothing.
        assert!((BlendMode::Add.mix_height(0.3, 0.5) - 0.3).abs() < 1e-6);
        assert!((BlendMode::Subtract.mix_height(0.5, 0.7) - 0.3).abs() < 1e-6);
    }
}
