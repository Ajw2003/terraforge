//! Starting points: brushes and smart materials (ready-made layer stacks).

use crate::brush::Brush;
use crate::channel::{Channel, ChannelSet};
use crate::fill::FillSource;
use crate::layer::{BlendMode, Fill, Layer, Mask, MaskBase, SmartKind, SmartMask, Values};

/// Ink, paper and card colours of the painted ink-on-paper look (linear).
pub const INK: [f32; 3] = [0.012, 0.014, 0.043];
pub const PAPER: [f32; 3] = [1.0, 0.922, 0.776];
pub const CARD: [f32; 3] = [0.947, 0.776, 0.545];

pub struct BrushPreset {
    pub name: &'static str,
    pub help: &'static str,
    pub brush: Brush,
}

pub fn brushes() -> Vec<BrushPreset> {
    let colour = ChannelSet::only(&[Channel::BaseColour, Channel::Roughness, Channel::Metallic]);
    vec![
        BrushPreset {
            name: "Soft round",
            help: "A soft-edged brush for colour and shading.",
            brush: Brush {
                radius: 0.05,
                hardness: 0.2,
                flow: 0.5,
                spacing: 0.2,
                channels: colour,
                ..Brush::default()
            },
        },
        BrushPreset {
            name: "Hard round",
            help: "A crisp brush for clean shapes and decals.",
            brush: Brush {
                radius: 0.04,
                hardness: 0.9,
                flow: 1.0,
                spacing: 0.15,
                channels: colour,
                ..Brush::default()
            },
        },
        BrushPreset {
            name: "Ink pen",
            help: "Thin dark lines for the ink-on-paper look.",
            brush: Brush {
                radius: 0.008,
                hardness: 0.85,
                flow: 1.0,
                spacing: 0.1,
                values: Values {
                    base_colour: INK,
                    roughness: 0.9,
                    ..Values::default()
                },
                channels: ChannelSet::only(&[Channel::BaseColour, Channel::Roughness]),
                ..Brush::default()
            },
        },
        BrushPreset {
            name: "Dry brush",
            help: "Light, patchy colour for wear and highlights.",
            brush: Brush {
                radius: 0.06,
                hardness: 0.4,
                flow: 0.15,
                spacing: 0.35,
                channels: ChannelSet::only(&[Channel::BaseColour]),
                ..Brush::default()
            },
        },
        BrushPreset {
            name: "Raise",
            help: "Paints bumps that catch the light (height only).",
            brush: Brush {
                radius: 0.03,
                hardness: 0.3,
                flow: 0.4,
                spacing: 0.2,
                values: Values {
                    height: 1.0,
                    ..Values::default()
                },
                channels: ChannelSet::only(&[Channel::Height]),
                ..Brush::default()
            },
        },
        BrushPreset {
            name: "Carve",
            help: "Paints dents and scratches (height only).",
            brush: Brush {
                radius: 0.015,
                hardness: 0.6,
                flow: 0.6,
                spacing: 0.15,
                values: Values {
                    height: 0.0,
                    ..Values::default()
                },
                channels: ChannelSet::only(&[Channel::Height]),
                ..Brush::default()
            },
        },
        BrushPreset {
            name: "Glow",
            help: "Paints light that shines by itself (emission).",
            brush: Brush {
                radius: 0.03,
                hardness: 0.5,
                flow: 0.8,
                spacing: 0.2,
                values: Values {
                    emissive: [1.0, 0.6, 0.2],
                    ..Values::default()
                },
                channels: ChannelSet::only(&[Channel::Emissive]),
                ..Brush::default()
            },
        },
    ]
}

/// A ready-made stack of layers that reacts to the model's shape.
pub struct SmartMaterial {
    pub name: &'static str,
    pub help: &'static str,
    /// Bottom first.
    pub layers: Vec<Layer>,
}

fn fill(name: &str, base: [f32; 3], roughness: f32, metallic: f32) -> Layer {
    Layer::fill(
        name,
        Fill {
            values: Values {
                base_colour: base,
                roughness,
                metallic,
                ..Values::default()
            },
            ..Fill::default()
        },
    )
}

fn smart(kind: SmartKind, amount: f32, softness: f32, breakup: f32) -> Option<Mask> {
    Some(Mask::new(MaskBase::Smart(SmartMask {
        amount,
        softness,
        breakup,
        ..SmartMask::new(kind)
    })))
}

pub fn smart_materials() -> Vec<SmartMaterial> {
    vec![
        SmartMaterial {
            name: "Ink on paper",
            help: "Cream paper with card-coloured shading in the hollows and dark ink on the edges.",
            layers: vec![
                fill("Paper", PAPER, 0.92, 0.0),
                Layer {
                    mask: smart(SmartKind::Shadowed, 0.45, 0.5, 0.2),
                    ..fill("Card shading", CARD, 0.9, 0.0)
                },
                Layer {
                    mask: smart(SmartKind::WornEdges, 0.35, 0.15, 0.25),
                    ..fill("Ink edges", INK, 0.85, 0.0)
                },
                Layer::paint("Ink lines"),
            ],
        },
        SmartMaterial {
            name: "Worn paint on metal",
            help: "Painted metal with bare steel showing on the edges.",
            layers: vec![
                fill("Steel", [0.56, 0.57, 0.58], 0.35, 1.0),
                Layer {
                    mask: Some(Mask {
                        invert: true,
                        ..smart(SmartKind::WornEdges, 0.4, 0.2, 0.5).unwrap()
                    }),
                    ..fill("Paint", [0.35, 0.05, 0.04], 0.55, 0.0)
                },
                Layer::paint("Paint touch-ups"),
            ],
        },
        SmartMaterial {
            name: "Rusty iron",
            help: "Dark iron with rust gathering in gaps and underneath.",
            layers: vec![
                fill("Iron", [0.22, 0.21, 0.2], 0.5, 1.0),
                Layer {
                    mask: smart(SmartKind::DirtInGaps, 0.55, 0.4, 0.6),
                    ..fill("Rust", [0.3, 0.09, 0.03], 0.9, 0.0)
                },
                Layer {
                    mask: smart(SmartKind::FromTheBottom, 0.35, 0.5, 0.5),
                    ..fill("Rust from below", [0.25, 0.07, 0.02], 0.95, 0.0)
                },
            ],
        },
        SmartMaterial {
            name: "Dusty stone",
            help: "Stone from the texture maker with dust on top and dirt in the cracks.",
            layers: vec![
                Layer::fill(
                    "Stone",
                    Fill {
                        source: FillSource::Texture("Stone".into()),
                        values: Values {
                            base_colour: [0.4, 0.38, 0.35],
                            roughness: 0.85,
                            metallic: 0.0,
                            ..Values::default()
                        },
                        repeat: 2.0,
                        ..Fill::default()
                    },
                ),
                Layer {
                    mask: smart(SmartKind::DirtInGaps, 0.5, 0.4, 0.4),
                    blend: BlendMode::Multiply,
                    ..fill("Dirt", [0.35, 0.3, 0.25], 0.95, 0.0)
                },
                Layer {
                    mask: smart(SmartKind::FacingUp, 0.3, 0.5, 0.5),
                    ..fill("Dust", [0.62, 0.58, 0.5], 1.0, 0.0)
                },
            ],
        },
        SmartMaterial {
            name: "Mossy rock",
            help: "Grey rock with moss growing on the tops.",
            layers: vec![
                fill("Rock", [0.3, 0.3, 0.29], 0.85, 0.0),
                Layer {
                    mask: smart(SmartKind::FacingUp, 0.45, 0.4, 0.7),
                    ..fill("Moss", [0.11, 0.2, 0.04], 0.95, 0.0)
                },
            ],
        },
        SmartMaterial {
            name: "Old wood",
            help: "Brown wood, darker in the gaps and paler on worn edges.",
            layers: vec![
                fill("Wood", [0.25, 0.13, 0.06], 0.75, 0.0),
                Layer {
                    mask: smart(SmartKind::DirtInGaps, 0.5, 0.4, 0.3),
                    blend: BlendMode::Multiply,
                    ..fill("Grime", [0.5, 0.42, 0.35], 0.9, 0.0)
                },
                Layer {
                    mask: smart(SmartKind::WornEdges, 0.35, 0.2, 0.4),
                    ..fill("Worn edges", [0.45, 0.3, 0.18], 0.7, 0.0)
                },
            ],
        },
    ]
}

/// Ready-made masks, by name.
pub fn masks() -> Vec<(&'static str, &'static str, MaskBase)> {
    let s = |kind, amount| {
        MaskBase::Smart(SmartMask {
            amount,
            ..SmartMask::new(kind)
        })
    };
    vec![
        (
            "Show all",
            "The layer shows everywhere; paint black to hide parts.",
            MaskBase::White,
        ),
        (
            "Hide all",
            "The layer is hidden; paint white where it should show.",
            MaskBase::Black,
        ),
        (
            "Worn edges",
            SmartKind::WornEdges.help(),
            s(SmartKind::WornEdges, 0.4),
        ),
        (
            "Dirt in gaps",
            SmartKind::DirtInGaps.help(),
            s(SmartKind::DirtInGaps, 0.5),
        ),
        (
            "Shadowed",
            SmartKind::Shadowed.help(),
            s(SmartKind::Shadowed, 0.5),
        ),
        (
            "Dust on top",
            SmartKind::FacingUp.help(),
            s(SmartKind::FacingUp, 0.4),
        ),
        (
            "From the bottom",
            SmartKind::FromTheBottom.help(),
            s(SmartKind::FromTheBottom, 0.35),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_unique_names_and_sane_values() {
        let names: std::collections::BTreeSet<_> = brushes().iter().map(|b| b.name).collect();
        assert_eq!(names.len(), brushes().len());
        for b in brushes() {
            assert!(b.brush.radius > 0.0 && b.brush.flow > 0.0, "{}", b.name);
        }
        for m in smart_materials() {
            assert!(!m.layers.is_empty(), "{}", m.name);
        }
        assert_eq!(masks().len(), 7);
    }
}
