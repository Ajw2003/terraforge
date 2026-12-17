//! Ready-made textures to start from (the UI rules say presets come first).
//! Each is an ordinary graph, so every node can be changed afterwards.

use crate::nodes::{BlendMode, ColourStop, TexNode, TexOp, output_pin as out};
use crate::noise::NoiseKind;
use crate::texture::TextureDoc;
use tf_graph::{InPin, NodeId, OutPin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Stone,
    Wood,
    Grass,
    Sand,
    PaintedPaper,
    Bricks,
    Blank,
}

impl Preset {
    pub const ALL: [Preset; 7] = [
        Self::Stone,
        Self::Wood,
        Self::Grass,
        Self::Sand,
        Self::PaintedPaper,
        Self::Bricks,
        Self::Blank,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Stone => "Stone",
            Self::Wood => "Wood",
            Self::Grass => "Grass",
            Self::Sand => "Sand",
            Self::PaintedPaper => "Painted paper",
            Self::Bricks => "Bricks",
            Self::Blank => "Blank",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Stone => "Rounded cobblestones with dirt between them.",
            Self::Wood => "Wooden floor boards with grain.",
            Self::Grass => "Short grass seen from above, with lighter and darker patches.",
            Self::Sand => "Fine sand with wind ripples.",
            Self::PaintedPaper => {
                "Warm paper with fibres and soft watercolour blotches, for an ink-on-paper look."
            }
            Self::Bricks => "Red bricks in mortar.",
            Self::Blank => "Only the Texture output, to build from nothing.",
        }
    }
}

/// Helper that lays nodes out in columns, left to right into the output.
struct Builder {
    doc: TextureDoc,
    out: NodeId,
}

const COL: f32 = 240.0;
const ROW: f32 = 230.0;

impl Builder {
    fn new(name: &str) -> Self {
        let doc = TextureDoc::new(name);
        let out = doc.output_id().expect("new textures have an output");
        Self { doc, out }
    }

    fn add(&mut self, op: TexOp, col: f32, row: f32) -> NodeId {
        self.doc.graph.add(TexNode::new(op), [col * COL, row * ROW])
    }

    fn link(&mut self, from: NodeId, from_pin: usize, to: NodeId, to_pin: usize) {
        self.doc
            .graph
            .connect(
                OutPin {
                    node: from,
                    pin: from_pin,
                },
                InPin {
                    node: to,
                    pin: to_pin,
                },
            )
            .expect("preset links are valid");
    }

    fn link_out(&mut self, from: NodeId, from_pin: usize, pin: usize) {
        let o = self.out;
        self.link(from, from_pin, o, pin);
    }

    fn finish(mut self, out_col: f32, out_row: f32) -> TextureDoc {
        if let Some(n) = self.doc.graph.node_mut(self.out) {
            n.pos = [out_col * COL, out_row * ROW];
        }
        self.doc
    }
}

fn noise(kind: NoiseKind, scale: [u32; 2], detail: u32, roughness: f32, seed: u32) -> TexOp {
    TexOp::Noise {
        kind,
        scale,
        detail,
        roughness,
        seed,
    }
}

fn stops(list: &[(f32, [f32; 3])]) -> TexOp {
    TexOp::GradientMap {
        stops: list
            .iter()
            .map(|&(at, rgb)| ColourStop { at, rgb })
            .collect(),
    }
}

fn blend(mode: BlendMode, opacity: f32) -> TexOp {
    TexOp::Blend { mode, opacity }
}

fn levels(in_low: f32, in_high: f32, out_low: f32, out_high: f32) -> TexOp {
    TexOp::Levels {
        in_low,
        in_high,
        gamma: 1.0,
        out_low,
        out_high,
    }
}

/// Make a preset texture called `name`.
pub fn build(preset: Preset, name: &str) -> TextureDoc {
    let mut b = Builder::new(name);
    match preset {
        Preset::Blank => b.finish(2.0, 0.0),
        Preset::Stone => {
            let cells = b.add(
                TexOp::Cells {
                    scale: [6, 6],
                    jitter: 0.85,
                    border: 0.4,
                    seed: 4,
                },
                0.0,
                0.0,
            );
            // Borders fade over a wide band, so inverted they make round tops.
            let dome = b.add(TexOp::Invert, 1.0, 0.0);
            b.link(cells, 1, dome, 0);
            let wobble = b.add(noise(NoiseKind::Clouds, [4, 4], 3, 0.5, 2), 0.0, 1.0);
            let warped = b.add(TexOp::Warp { amount: 0.02 }, 2.0, 0.0);
            b.link(dome, 0, warped, 0);
            b.link(wobble, 0, warped, 1);
            let grit = b.add(noise(NoiseKind::Perlin, [16, 16], 5, 0.55, 7), 1.0, 1.0);
            let height = b.add(blend(BlendMode::Overlay, 0.35), 3.0, 0.0);
            b.link(grit, 0, height, 0);
            b.link(warped, 0, height, 1);
            let tint = b.add(
                stops(&[
                    (0.0, [0.10, 0.10, 0.10]),
                    (0.5, [0.27, 0.25, 0.23]),
                    (1.0, [0.42, 0.41, 0.40]),
                ]),
                2.0,
                1.0,
            );
            // Bend each stone's tint the same way as its outline, so the
            // colour changes only along the gaps.
            let tint_warp = b.add(TexOp::Warp { amount: 0.02 }, 1.0, 2.0);
            b.link(cells, 2, tint_warp, 0);
            b.link(wobble, 0, tint_warp, 1);
            b.link(tint_warp, 0, tint, 0);
            let dirt = b.add(
                stops(&[(0.0, [0.06, 0.05, 0.04]), (1.0, [0.12, 0.10, 0.08])]),
                2.0,
                2.0,
            );
            b.link(grit, 0, dirt, 0);
            let colour = b.add(blend(BlendMode::Normal, 1.0), 4.0, 1.0);
            b.link(tint, 0, colour, 0);
            b.link(dirt, 0, colour, 1);
            // Dirt only in the gaps; the stone tops keep their own colour.
            let gaps = b.add(levels(0.08, 0.3, 0.0, 1.0), 3.0, 2.0);
            b.link(height, 0, gaps, 0);
            b.link(gaps, 0, colour, 2);
            let ao = b.add(
                TexOp::AoFromHeight {
                    radius: 0.03,
                    depth: 0.03,
                    strength: 1.0,
                },
                4.0,
                0.0,
            );
            b.link(height, 0, ao, 0);
            let rough = b.add(levels(0.0, 1.0, 0.95, 0.7), 4.0, 2.0);
            b.link(height, 0, rough, 0);
            b.link_out(colour, 0, out::BASE_COLOUR);
            b.link_out(rough, 0, out::ROUGHNESS);
            b.link_out(height, 0, out::HEIGHT);
            b.link_out(ao, 0, out::OCCLUSION);
            b.finish(5.5, 0.5)
        }
        Preset::Wood => {
            let planks = b.add(
                TexOp::Planks {
                    boards: 5,
                    pieces: 2,
                    gap: 0.004,
                    bevel: 0.006,
                    grain: 10.0,
                    seed: 3,
                },
                0.0,
                0.0,
            );
            let grain_colour = b.add(
                stops(&[
                    (0.0, [0.16, 0.07, 0.03]),
                    (0.55, [0.32, 0.16, 0.07]),
                    (1.0, [0.45, 0.25, 0.12]),
                ]),
                1.0,
                0.0,
            );
            b.link(planks, 2, grain_colour, 0);
            let per_board = b.add(
                stops(&[(0.0, [0.75, 0.75, 0.75]), (1.0, [1.0, 1.0, 1.0])]),
                1.0,
                1.0,
            );
            b.link(planks, 1, per_board, 0);
            let colour = b.add(blend(BlendMode::Multiply, 1.0), 2.0, 0.0);
            b.link(per_board, 0, colour, 0);
            b.link(grain_colour, 0, colour, 1);
            let grain_height = b.add(levels(0.0, 1.0, 0.85, 1.0), 1.0, 2.0);
            b.link(planks, 2, grain_height, 0);
            let height = b.add(blend(BlendMode::Multiply, 1.0), 2.0, 1.0);
            b.link(grain_height, 0, height, 0);
            b.link(planks, 0, height, 1);
            let gaps = b.add(blend(BlendMode::Multiply, 1.0), 3.0, 0.0);
            b.link(planks, 0, gaps, 0);
            b.link(colour, 0, gaps, 1);
            let rough = b.add(levels(0.0, 1.0, 0.75, 0.5), 3.0, 2.0);
            b.link(planks, 2, rough, 0);
            b.link_out(gaps, 0, out::BASE_COLOUR);
            b.link_out(rough, 0, out::ROUGHNESS);
            b.link_out(height, 0, out::HEIGHT);
            b.finish(4.5, 0.5)
        }
        Preset::Grass => {
            let blades = b.add(noise(NoiseKind::Ridges, [48, 6], 3, 0.5, 11), 0.0, 0.0);
            let fine = b.add(noise(NoiseKind::Speckles, [128, 128], 2, 0.5, 5), 0.0, 1.0);
            let patches = b.add(noise(NoiseKind::Clouds, [3, 3], 5, 0.55, 8), 0.0, 2.0);
            let warped = b.add(TexOp::Warp { amount: 0.015 }, 1.0, 0.0);
            b.link(blades, 0, warped, 0);
            b.link(patches, 0, warped, 1);
            let height = b.add(blend(BlendMode::Multiply, 0.5), 2.0, 0.0);
            b.link(fine, 0, height, 0);
            b.link(warped, 0, height, 1);
            let mix = b.add(blend(BlendMode::Overlay, 0.6), 2.0, 1.0);
            b.link(patches, 0, mix, 0);
            b.link(height, 0, mix, 1);
            let colour = b.add(
                stops(&[
                    (0.0, [0.02, 0.06, 0.01]),
                    (0.45, [0.07, 0.20, 0.03]),
                    (0.8, [0.20, 0.38, 0.06]),
                    (1.0, [0.45, 0.55, 0.15]),
                ]),
                3.0,
                1.0,
            );
            b.link(mix, 0, colour, 0);
            let rough = b.add(TexOp::Value { value: 0.85 }, 3.0, 2.0);
            b.link_out(colour, 0, out::BASE_COLOUR);
            b.link_out(rough, 0, out::ROUGHNESS);
            b.link_out(height, 0, out::HEIGHT);
            b.finish(4.5, 0.5)
        }
        Preset::Sand => {
            let ripples = b.add(TexOp::Waves { across: 1, down: 9 }, 0.0, 0.0);
            let drift = b.add(noise(NoiseKind::Perlin, [3, 3], 3, 0.5, 21), 0.0, 1.0);
            let wavy = b.add(TexOp::Warp { amount: 0.06 }, 1.0, 0.0);
            b.link(ripples, 0, wavy, 0);
            b.link(drift, 0, wavy, 1);
            let grains = b.add(noise(NoiseKind::Speckles, [256, 256], 2, 0.6, 9), 0.0, 2.0);
            let height = b.add(blend(BlendMode::Overlay, 0.3), 2.0, 0.0);
            b.link(grains, 0, height, 0);
            b.link(wavy, 0, height, 1);
            let colour = b.add(
                stops(&[
                    (0.0, [0.42, 0.32, 0.18]),
                    (0.6, [0.62, 0.50, 0.32]),
                    (1.0, [0.78, 0.67, 0.47]),
                ]),
                3.0,
                0.0,
            );
            b.link(height, 0, colour, 0);
            let rough = b.add(TexOp::Value { value: 0.92 }, 3.0, 1.0);
            b.link_out(colour, 0, out::BASE_COLOUR);
            b.link_out(rough, 0, out::ROUGHNESS);
            b.link_out(height, 0, out::HEIGHT);
            if let Some(n) = b.doc.graph.node_mut(b.out) {
                n.kind.op = TexOp::Output { bump_depth: 0.008 };
            }
            b.finish(4.5, 0.5)
        }
        Preset::PaintedPaper => {
            let fibres = b.add(noise(NoiseKind::Speckles, [512, 128], 2, 0.6, 31), 0.0, 0.0);
            let soft_fibres = b.add(TexOp::Blur { radius: 0.0008 }, 1.0, 0.0);
            b.link(fibres, 0, soft_fibres, 0);
            let blotches = b.add(noise(NoiseKind::Clouds, [3, 3], 6, 0.6, 12), 0.0, 1.0);
            let wash = b.add(levels(0.35, 0.75, 0.0, 1.0), 1.0, 1.0);
            b.link(blotches, 0, wash, 0);
            // Watercolour dries darker at its rim.
            let rim = b.add(
                TexOp::Edges {
                    width: 0.003,
                    strength: 6.0,
                },
                2.0,
                1.0,
            );
            b.link(wash, 0, rim, 0);
            let paper = b.add(
                TexOp::SolidColour {
                    rgb: [0.86, 0.80, 0.67],
                },
                1.0,
                2.0,
            );
            let paint = b.add(
                TexOp::SolidColour {
                    rgb: [0.55, 0.62, 0.66],
                },
                2.0,
                2.0,
            );
            let washed = b.add(blend(BlendMode::Multiply, 0.6), 3.0, 1.0);
            b.link(paint, 0, washed, 0);
            b.link(paper, 0, washed, 1);
            b.link(wash, 0, washed, 2);
            let rimmed = b.add(blend(BlendMode::Multiply, 0.45), 4.0, 1.0);
            b.link(paint, 0, rimmed, 0);
            b.link(washed, 0, rimmed, 1);
            b.link(rim, 0, rimmed, 2);
            let fibre_shade = b.add(levels(0.0, 1.0, 0.92, 1.0), 2.0, 0.0);
            b.link(soft_fibres, 0, fibre_shade, 0);
            let colour = b.add(blend(BlendMode::Multiply, 1.0), 5.0, 0.0);
            b.link(fibre_shade, 0, colour, 0);
            b.link(rimmed, 0, colour, 1);
            let rough = b.add(TexOp::Value { value: 0.95 }, 5.0, 2.0);
            b.link_out(colour, 0, out::BASE_COLOUR);
            b.link_out(rough, 0, out::ROUGHNESS);
            b.link_out(soft_fibres, 0, out::HEIGHT);
            if let Some(n) = b.doc.graph.node_mut(b.out) {
                n.kind.op = TexOp::Output { bump_depth: 0.004 };
            }
            b.finish(6.5, 0.5)
        }
        Preset::Bricks => {
            let bricks = b.add(
                TexOp::Bricks {
                    rows: 10,
                    per_row: 4,
                    gap: 0.008,
                    bevel: 0.008,
                    offset: 0.5,
                    round: 0.15,
                    seed: 2,
                },
                0.0,
                0.0,
            );
            let grit = b.add(noise(NoiseKind::Perlin, [12, 12], 5, 0.55, 3), 0.0, 1.0);
            let red = b.add(
                stops(&[
                    (0.0, [0.25, 0.06, 0.03]),
                    (0.5, [0.40, 0.11, 0.05]),
                    (1.0, [0.52, 0.22, 0.12]),
                ]),
                1.0,
                0.0,
            );
            b.link(bricks, 1, red, 0);
            let mortar = b.add(
                TexOp::SolidColour {
                    rgb: [0.45, 0.43, 0.40],
                },
                1.0,
                1.0,
            );
            let colour = b.add(blend(BlendMode::Normal, 1.0), 2.0, 0.0);
            b.link(red, 0, colour, 0);
            b.link(mortar, 0, colour, 1);
            b.link(bricks, 0, colour, 2);
            let dirty = b.add(blend(BlendMode::Overlay, 0.4), 3.0, 0.0);
            b.link(grit, 0, dirty, 0);
            b.link(colour, 0, dirty, 1);
            let height = b.add(blend(BlendMode::Multiply, 0.25), 2.0, 1.0);
            b.link(grit, 0, height, 0);
            b.link(bricks, 0, height, 1);
            let ao = b.add(
                TexOp::AoFromHeight {
                    radius: 0.02,
                    depth: 0.02,
                    strength: 1.0,
                },
                3.0,
                1.0,
            );
            b.link(height, 0, ao, 0);
            let rough = b.add(levels(0.0, 1.0, 0.95, 0.8), 3.0, 2.0);
            b.link(grit, 0, rough, 0);
            b.link_out(dirty, 0, out::BASE_COLOUR);
            b.link_out(rough, 0, out::ROUGHNESS);
            b.link_out(height, 0, out::HEIGHT);
            b.link_out(ao, 0, out::OCCLUSION);
            b.finish(4.5, 0.5)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NoSources, bake};

    #[test]
    fn every_preset_bakes_to_something_that_is_not_flat() {
        for p in Preset::ALL {
            let doc = build(p, p.label());
            assert!(doc.output_id().is_some());
            assert!(p.help().ends_with('.'));
            let maps = bake(&doc.graph, 32, &NoSources);
            if p == Preset::Blank {
                continue;
            }
            let first = maps.base_colour.colour_at(0, 0);
            let varied = (0..32).any(|x| maps.base_colour.colour_at(x, x) != first);
            assert!(varied, "{} has a flat colour", p.label());
            for c in [&maps.roughness, &maps.height] {
                for y in 0..32 {
                    for x in 0..32 {
                        let v = c.grey_at(x, y);
                        assert!(v.is_finite(), "{} has a bad value", p.label());
                    }
                }
            }
        }
    }
}
