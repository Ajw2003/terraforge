//! Small preview pictures for every node, worked out on the CPU.
//!
//! Each node is evaluated over a square grid of points. The square stands for
//! a ball seen from the front: inside the circle the surface direction
//! (normal) curves like a sphere, so Edge glow and Surface direction show
//! something useful. Texture position runs from (0, 0) at the top-left to
//! (1, 1) at the bottom-right, the same as pictures are stored.

use crate::image::{ImageStore, linear_to_srgb};
use crate::material::Material;
use crate::nodes::{ImageUse, MathOp, Op, PinDefault, UnaryOp, ValueType};
use crate::noise;
use crate::types::Types;
use std::collections::BTreeMap;
use tf_graph::{InPin, NodeId};
use tf_look::stylise;

/// Values of one output over the preview grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    pub ty: ValueType,
    pub size: usize,
    /// Row by row from the top. Unused parts (for one or two numbers) are 0.
    pub pixels: Vec<[f32; 3]>,
}

impl Swatch {
    /// sRGB pixels for showing. One number shows as grey, two as red and
    /// green. With `signed`, -1..1 is shown as 0..1 (for normal maps).
    pub fn to_rgba8(&self, signed: bool) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        for p in &self.pixels {
            let mut c = match self.ty {
                ValueType::Float => [p[0]; 3],
                _ => *p,
            };
            if signed {
                c = c.map(|v| v * 0.5 + 0.5);
            }
            for v in c {
                let v = if v.is_finite() { v } else { 0.0 };
                // Signed values are already display values, not light.
                let s = if signed {
                    v.clamp(0.0, 1.0)
                } else {
                    linear_to_srgb(v)
                };
                out.push((s * 255.0 + 0.5) as u8);
            }
            out.push(255);
        }
        out
    }
}

/// The surface at one preview point.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub uv: [f32; 2],
    pub world_pos: [f32; 3],
    pub world_normal: [f32; 3],
    pub view_dir: [f32; 3],
    pub vertex_colour: [f32; 3],
    pub time: f32,
    /// Toward the sun, and its colour (the preview's sun: upper left, in front).
    pub light_dir: [f32; 3],
    pub light_colour: [f32; 3],
}

/// The swatches' sun: from the upper left, a little in front.
const SWATCH_LIGHT: [f32; 3] = [-0.48, 0.64, 0.6];

impl Geometry {
    /// Point (x, y) of a `size` x `size` preview square.
    pub fn swatch(x: usize, y: usize, size: usize, time: f32) -> Self {
        let u = (x as f32 + 0.5) / size as f32;
        let v = (y as f32 + 0.5) / size as f32;
        let px = u * 2.0 - 1.0;
        let py = 1.0 - v * 2.0;
        let r2 = px * px + py * py;
        let normal = if r2 < 1.0 {
            [px, py, (1.0 - r2).sqrt()]
        } else {
            let r = r2.sqrt();
            [px / r, py / r, 0.0]
        };
        Self {
            uv: [u, v],
            world_pos: normal,
            world_normal: normal,
            view_dir: [0.0, 0.0, 1.0],
            vertex_colour: [1.0; 3],
            time,
            light_dir: SWATCH_LIGHT,
            light_colour: [1.0; 3],
        }
    }
}

/// Every node's preview, by node and output.
pub type Previews = BTreeMap<NodeId, Vec<Swatch>>;

/// Work out every node's outputs over a `size` x `size` grid at `time`
/// seconds. Pictures are read through `images`.
pub fn evaluate(material: &Material, size: usize, time: f32, images: &mut ImageStore) -> Previews {
    let geo: Vec<Geometry> = (0..size * size)
        .map(|i| Geometry::swatch(i % size, i / size, size, time))
        .collect();
    evaluate_at(material, &geo, size, images).0
}

/// Work out every node's outputs at the points `geo`, which are a `size` x
/// `size` grid row by row from the top. Also returns what reaches each input
/// of the Output node, one list per input in the order of
/// [`Op::Output`]'s inputs (empty when there is no Output node).
pub fn evaluate_at(
    material: &Material,
    geo: &[Geometry],
    size: usize,
    images: &mut ImageStore,
) -> (Previews, Vec<Vec<[f32; 3]>>) {
    let graph = &material.graph;
    let types = Types::resolve(graph);
    let n = geo.len();
    let mut out: Previews = BTreeMap::new();
    let mut surface = Vec::new();

    for id in graph.order() {
        let node = graph.node(id).expect("ordered node exists");
        let op = &node.kind.op;
        // Every input as a full grid, already turned into the type the node reads.
        let ins: Vec<Vec<[f32; 3]>> = op
            .inputs()
            .iter()
            .enumerate()
            .map(|(i, info)| {
                let pin = InPin { node: id, pin: i };
                let want = types.input(graph, pin);
                match graph.source(pin) {
                    Some(src) => {
                        let from = types.output(src);
                        out[&src.node][src.pin]
                            .pixels
                            .iter()
                            .map(|&v| convert(v, from, want))
                            .collect()
                    }
                    None => match info.default {
                        PinDefault::Value(_) => {
                            let v = mask(node.kind.input_value(i), want);
                            vec![v; n]
                        }
                        PinDefault::MeshUv => geo
                            .iter()
                            .map(|g| convert([g.uv[0], g.uv[1], 0.0], ValueType::Vec2, want))
                            .collect(),
                        PinDefault::FlatNormal => vec![[0.0, 0.0, 1.0]; n],
                        PinDefault::SurfaceLight => geo
                            .iter()
                            .map(|g| {
                                let l = stylise::light_amount(g.world_normal, g.light_dir, 0.0);
                                convert([l, 0.0, 0.0], ValueType::Float, want)
                            })
                            .collect(),
                    },
                }
            })
            .collect();
        if matches!(op, Op::Output) {
            surface = ins.clone();
        }
        let any = types.any(id);
        let outs = op.outputs();
        let mut results: Vec<Vec<[f32; 3]>> = vec![Vec::with_capacity(n); outs.len()];
        let image = match op {
            Op::Image { path, .. } => images.get(path),
            _ => None,
        };
        for p in 0..n {
            let g = &geo[p];
            let a = |k: usize| ins[k][p];
            let vals: Vec<[f32; 3]> = match op {
                Op::Output => vec![],
                Op::Number { value, .. } => vec![[*value, 0.0, 0.0]],
                Op::Colour { rgb, .. } => vec![*rgb],
                Op::Image {
                    usage, strength, ..
                } => {
                    let uv = a(0);
                    let s = match &image {
                        Some(img) => img.sample([uv[0], uv[1]], *usage),
                        None => match usage {
                            ImageUse::NormalMap => [0.5, 0.5, 1.0, 1.0],
                            _ => [1.0; 4],
                        },
                    };
                    match usage {
                        ImageUse::NormalMap => vec![unpack_normal(s, *strength), [1.0, 0.0, 0.0]],
                        _ => vec![[s[0], s[1], s[2]], [s[3], 0.0, 0.0]],
                    }
                }
                Op::TexturePosition { tiling, offset } => vec![[
                    g.uv[0] * tiling[0] + offset[0],
                    g.uv[1] * tiling[1] + offset[1],
                    0.0,
                ]],
                Op::Time { speed } => vec![[g.time * speed, 0.0, 0.0]],
                Op::Maths(m) => {
                    let (x, y) = (a(0), a(1));
                    vec![zip(x, y, |x, y| match m {
                        MathOp::Add => x + y,
                        MathOp::Subtract => x - y,
                        MathOp::Multiply => x * y,
                        MathOp::Divide => x / y,
                        MathOp::Power => x.powf(y),
                        MathOp::Min => x.min(y),
                        MathOp::Max => x.max(y),
                    })]
                }
                Op::Single(u) => {
                    let x = a(0);
                    vec![match u {
                        UnaryOp::Normalize => normalize(x, any),
                        _ => x.map(|v| match u {
                            UnaryOp::OneMinus => 1.0 - v,
                            UnaryOp::Absolute => v.abs(),
                            UnaryOp::Sine => v.sin(),
                            UnaryOp::Fraction => v - v.floor(),
                            UnaryOp::Floor => v.floor(),
                            UnaryOp::Negate => -v,
                            UnaryOp::Saturate => v.clamp(0.0, 1.0),
                            UnaryOp::Normalize => unreachable!(),
                        }),
                    }]
                }
                Op::Blend => {
                    let t = a(2)[0];
                    vec![zip(a(0), a(1), |x, y| x + (y - x) * t)]
                }
                Op::Fresnel => {
                    let d = dot(g.world_normal, g.view_dir).clamp(0.0, 1.0);
                    vec![[(1.0 - d).powf(a(0)[0]), 0.0, 0.0]]
                }
                Op::Split => {
                    let c = a(0);
                    vec![[c[0], 0.0, 0.0], [c[1], 0.0, 0.0], [c[2], 0.0, 0.0]]
                }
                Op::Combine => vec![[a(0)[0], a(1)[0], a(2)[0]]],
                Op::Slide => {
                    let (uv, sp) = (a(0), a(1));
                    vec![[uv[0] + sp[0] * g.time, uv[1] + sp[1] * g.time, 0.0]]
                }
                Op::Noise => {
                    let (uv, s) = (a(0), a(1)[0]);
                    vec![[noise::fbm([uv[0] * s, uv[1] * s]), 0.0, 0.0]]
                }
                Op::WorldPosition => vec![g.world_pos],
                Op::WorldNormal => vec![g.world_normal],
                Op::ViewDirection => vec![g.view_dir],
                Op::VertexColour => vec![g.vertex_colour],
                Op::Clamp => {
                    let (v, lo, hi) = (a(0), a(1), a(2));
                    vec![std::array::from_fn(|k| v[k].max(lo[k]).min(hi[k]))]
                }
                Op::Step => vec![zip(a(0), a(1), |e, x| if x < e { 0.0 } else { 1.0 })],
                Op::SoftStep => {
                    let (lo, hi, x) = (a(0), a(1), a(2));
                    vec![std::array::from_fn(|k| smoothstep(lo[k], hi[k], x[k]))]
                }
                Op::Dot => vec![[dot(a(0), a(1)), 0.0, 0.0]],
                Op::Desaturate => {
                    let (c, t) = (a(0), a(1)[0]);
                    let grey = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
                    vec![c.map(|v| v + (grey - v) * t)]
                }
                Op::LightOnSurface => vec![
                    [
                        stylise::light_amount(g.world_normal, g.light_dir, a(0)[0]),
                        0.0,
                        0.0,
                    ],
                    g.light_colour,
                ],
                Op::ToonSteps => vec![[stylise::toon(a(0)[0], a(1)[0], a(2)[0]), 0.0, 0.0]],
                Op::Hatching => {
                    let (uv, k) = (a(1), a(2)[0]);
                    let ink = stylise::hatch(a(0)[0], [uv[0] * k, uv[1] * k], a(3)[0], a(4)[0]);
                    vec![[ink, 0.0, 0.0]]
                }
                Op::PaperGrain => {
                    let (uv, k) = (a(0), a(1)[0]);
                    vec![[stylise::paper([uv[0] * k, uv[1] * k], a(2)[0]), 0.0, 0.0]]
                }
                Op::InkEdge => vec![[
                    stylise::ink_edge(g.world_normal, g.view_dir, a(0)[0], a(1)[0]),
                    0.0,
                    0.0,
                ]],
                Op::PaintedRamp => vec![stylise::ramp3(a(0)[0], a(1), a(2), a(3), a(4)[0])],
            };
            for (k, v) in vals.into_iter().enumerate() {
                let ty = types.output(tf_graph::OutPin { node: id, pin: k });
                results[k].push(mask(v, ty));
            }
        }
        let swatches = results
            .into_iter()
            .enumerate()
            .map(|(k, pixels)| Swatch {
                ty: types.output(tf_graph::OutPin { node: id, pin: k }),
                size,
                pixels,
            })
            .collect();
        out.insert(id, swatches);
    }
    (out, surface)
}

/// Turn a value of one type into another. One number fills every part; a
/// shorter value gets 0 added; a longer one drops its last parts.
pub fn convert(v: [f32; 3], from: ValueType, to: ValueType) -> [f32; 3] {
    use ValueType::*;
    match (from, to) {
        (Float, Vec2) => [v[0], v[0], 0.0],
        (Float, Vec3) => [v[0]; 3],
        (_, Float) => [v[0], 0.0, 0.0],
        (Vec3, Vec2) => [v[0], v[1], 0.0],
        _ => v,
    }
}

fn mask(mut v: [f32; 3], ty: ValueType) -> [f32; 3] {
    for c in v.iter_mut().skip(ty.width()) {
        *c = 0.0;
    }
    v
}

fn zip(a: [f32; 3], b: [f32; 3], f: impl Fn(f32, f32) -> f32) -> [f32; 3] {
    std::array::from_fn(|k| f(a[k], b[k]))
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(v: [f32; 3], ty: ValueType) -> [f32; 3] {
    if ty == ValueType::Float {
        return [v[0].signum() * (v[0] != 0.0) as u8 as f32, 0.0, 0.0];
    }
    let len = dot(v, v).sqrt();
    if len > 0.0 { v.map(|c| c / len) } else { v }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unpack_normal(s: [f32; 4], strength: f32) -> [f32; 3] {
    let n = [
        (s[0] * 2.0 - 1.0) * strength,
        (s[1] * 2.0 - 1.0) * strength,
        s[2] * 2.0 - 1.0,
    ];
    normalize(n, ValueType::Vec3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::MatNode;
    use tf_graph::OutPin;

    fn at(s: &Swatch, x: usize, y: usize) -> [f32; 3] {
        s.pixels[y * s.size + x]
    }

    #[test]
    fn multiply_colour_by_number() {
        let mut m = Material::new("t");
        let colour = m.graph.nodes()[1].id;
        let number = m.graph.add(
            MatNode::new(Op::Number {
                value: 0.5,
                unity_setting: None,
            }),
            [0.0; 2],
        );
        let mul = m
            .graph
            .add(MatNode::new(Op::Maths(MathOp::Multiply)), [0.0; 2]);
        m.graph
            .connect(
                OutPin {
                    node: colour,
                    pin: 0,
                },
                InPin { node: mul, pin: 0 },
            )
            .unwrap();
        m.graph
            .connect(
                OutPin {
                    node: number,
                    pin: 0,
                },
                InPin { node: mul, pin: 1 },
            )
            .unwrap();
        let p = evaluate(&m, 4, 0.0, &mut ImageStore::default());
        let s = &p[&mul][0];
        assert_eq!(s.ty, ValueType::Vec3, "a colour times a number is a colour");
        assert_eq!(at(s, 0, 0), [0.3, 0.225, 0.15]);
    }

    #[test]
    fn uv_runs_from_top_left() {
        let mut m = Material::new("t");
        let uv = m.graph.add(
            MatNode::new(Op::TexturePosition {
                tiling: [1.0, 1.0],
                offset: [0.0, 0.0],
            }),
            [0.0; 2],
        );
        let p = evaluate(&m, 4, 0.0, &mut ImageStore::default());
        let s = &p[&uv][0];
        assert_eq!(at(s, 0, 0), [0.125, 0.125, 0.0]);
        assert_eq!(at(s, 3, 0), [0.875, 0.125, 0.0]);
    }

    #[test]
    fn fresnel_is_bright_at_the_edge() {
        let mut m = Material::new("t");
        let f = m.graph.add(MatNode::new(Op::Fresnel), [0.0; 2]);
        let p = evaluate(&m, 32, 0.0, &mut ImageStore::default());
        let s = &p[&f][0];
        assert!(at(s, 16, 16)[0] < 0.01);
        assert!(at(s, 0, 16)[0] > 0.2);
    }

    #[test]
    fn image_node_reads_the_picture() {
        let mut images = ImageStore::default();
        images.insert("red.png", crate::image::ImageData::solid([255, 0, 0, 128]));
        let mut m = Material::new("t");
        let img = m.graph.add(
            MatNode::new(Op::Image {
                path: "red.png".into(),
                usage: ImageUse::Colour,
                strength: 1.0,
                unity_name: "Red".into(),
            }),
            [0.0; 2],
        );
        let p = evaluate(&m, 2, 0.0, &mut images);
        assert_eq!(at(&p[&img][0], 0, 0), [1.0, 0.0, 0.0]);
        assert!((at(&p[&img][1], 0, 0)[0] - 128.0 / 255.0).abs() < 1e-6);
    }

    #[test]
    fn display_pixels() {
        let s = Swatch {
            ty: ValueType::Float,
            size: 1,
            pixels: vec![[1.0, 0.0, 0.0]],
        };
        assert_eq!(s.to_rgba8(false), vec![255, 255, 255, 255]);
        let n = Swatch {
            ty: ValueType::Vec3,
            size: 1,
            pixels: vec![[0.0, 0.0, 1.0]],
        };
        assert_eq!(n.to_rgba8(true), vec![128, 128, 255, 255]);
    }
}
