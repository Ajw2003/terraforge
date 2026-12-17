//! What each node does to its maps. Every size is a part of the texture's
//! width (not pixels), so a 256 pixel preview and a 2048 pixel bake look
//! the same, only sharper.

use crate::map::{Map, MapData, fill, linear_to_srgb, srgb_to_linear};
use crate::nodes::{BlendMode, ColourStop, GradientKind, TexOp};
use crate::noise::{self, NoiseKind};
use std::f32::consts::TAU;

/// Where Picture and Painted layer nodes get their pixels.
pub trait Sources {
    /// A picture file, or why it could not be read.
    fn picture(&self, path: &str) -> Option<Result<std::sync::Arc<crate::Picture>, String>>;
    /// A painted layer of this texture, if anything has been painted on it.
    fn painted(&self, name: &str) -> Option<std::sync::Arc<crate::Picture>>;
    /// Goes up whenever a picture or painted layer changes.
    fn version(&self) -> u64;
}

/// No pictures and nothing painted (tests, and textures that use neither).
pub struct NoSources;

impl Sources for NoSources {
    fn picture(&self, _path: &str) -> Option<Result<std::sync::Arc<crate::Picture>, String>> {
        None
    }
    fn painted(&self, _name: &str) -> Option<std::sync::Arc<crate::Picture>> {
        None
    }
    fn version(&self) -> u64 {
        0
    }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    if e1 <= e0 {
        return if x >= e0 { 1.0 } else { 0.0 };
    }
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// Work out a node's output maps from its input maps (one per input pin,
/// already the right size; defaults filled in for unlinked pins).
pub fn compute(op: &TexOp, inputs: &[Map], size: usize, sources: &dyn Sources) -> Vec<Map> {
    let input = |i: usize| &inputs[i];
    match op {
        TexOp::Output { .. } => Vec::new(),
        TexOp::Noise {
            kind,
            scale,
            detail,
            roughness,
            seed,
        } => vec![Map::grey_fn(size, |u, v| {
            noise::layered(*kind, u, v, *scale, *detail, *roughness, *seed)
        })],
        TexOp::Bricks {
            rows,
            per_row,
            gap,
            bevel,
            offset,
            round,
            seed,
        } => {
            let rows = (*rows).max(1);
            let cols = (*per_row).max(1);
            pieces(size, |u, v| {
                let row = (v * rows as f32).floor() as i64;
                let shift = *offset * row.rem_euclid(rows as i64) as f32;
                grid_piece(u, v, cols, rows, shift, *gap, *bevel, *round, *seed)
            })
        }
        TexOp::Tiles {
            across,
            down,
            gap,
            bevel,
            round,
            seed,
        } => {
            let (cols, rows) = ((*across).max(1), (*down).max(1));
            pieces(size, |u, v| {
                grid_piece(u, v, cols, rows, 0.0, *gap, *bevel, *round, *seed)
            })
        }
        TexOp::Planks {
            boards,
            pieces: per_board,
            gap,
            bevel,
            grain,
            seed,
        } => planks(size, *boards, *per_board, *gap, *bevel, *grain, *seed),
        TexOp::Scales {
            across,
            down,
            size: scale_size,
            seed,
        } => scales(size, *across, *down, *scale_size, *seed),
        TexOp::Cells {
            scale,
            jitter,
            border,
            seed,
        } => {
            let period = [scale[0].max(1) as i32, scale[1].max(1) as i32];
            let data = fill(size, |x, y| {
                let s = size as f32;
                let (u, v) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
                noise::cells(
                    [u * period[0] as f32, v * period[1] as f32],
                    period,
                    *seed,
                    jitter.clamp(0.0, 1.0),
                )
            });
            let grey = |f: &dyn Fn(&(f32, f32, f32)) -> f32| Map {
                size,
                data: MapData::Grey(data.iter().map(f).collect()),
            };
            vec![
                grey(&|c| (c.0 / 0.75).clamp(0.0, 1.0)),
                grey(&|c| 1.0 - smoothstep(0.0, border.max(0.001), c.1 - c.0)),
                grey(&|c| c.2),
            ]
        }
        TexOp::Waves { across, down } => vec![Map::grey_fn(size, |u, v| {
            0.5 + 0.5 * (TAU * (u * *across as f32 + v * *down as f32)).sin()
        })],
        TexOp::Gradient { kind, repeats } => {
            let r = (*repeats).max(1) as f32;
            let tri = |t: f32| 1.0 - (2.0 * fract(t * r) - 1.0).abs();
            vec![Map::grey_fn(size, |u, v| match kind {
                GradientKind::Across => tri(u - 0.5 / r),
                GradientKind::Down => tri(v - 0.5 / r),
                GradientKind::Round => {
                    let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
                    (1.0 - d).clamp(0.0, 1.0)
                }
            })]
        }
        TexOp::Value { value } => vec![Map::grey(size, *value)],
        TexOp::SolidColour { rgb } => vec![Map::colour(size, *rgb)],
        TexOp::Picture { path } => match sources.picture(path) {
            Some(Ok(p)) => {
                let (c, a) = p.to_maps(size);
                vec![c, a]
            }
            _ => vec![Map::colour(size, [0.5; 3]), Map::grey(size, 1.0)],
        },
        TexOp::PaintedLayer { name } => match sources.painted(name) {
            Some(p) => {
                let (c, a) = p.to_maps(size);
                vec![c, a]
            }
            None => vec![Map::colour(size, [0.0; 3]), Map::grey(size, 0.0)],
        },
        TexOp::Blur { radius } => vec![blur(input(0), radius * size as f32)],
        TexOp::Warp { amount } => vec![warp(input(0), input(1), *amount)],
        TexOp::Levels {
            in_low,
            in_high,
            gamma,
            out_low,
            out_high,
        } => {
            let mut span = in_high - in_low;
            if span.abs() < 1e-4 {
                span = 1e-4_f32.copysign(span);
            }
            let g = gamma.max(0.01);
            vec![input(0).map_values(|x| {
                let t = ((x - in_low) / span).clamp(0.0, 1.0).powf(1.0 / g);
                out_low + t * (out_high - out_low)
            })]
        }
        TexOp::Curves { points } => {
            let curve = Curve::new(points);
            vec![input(0).map_values(|x| curve.eval(x))]
        }
        TexOp::Invert => vec![input(0).map_values(|x| 1.0 - x)],
        TexOp::Edges { width, strength } => vec![edges(input(0), *width, *strength)],
        TexOp::NormalFromHeight { depth } => vec![normal_from_height(input(0), *depth)],
        TexOp::AoFromHeight {
            radius,
            depth,
            strength,
        } => vec![ao_from_height(input(0), *radius, *depth, *strength)],
        TexOp::MakeSeamless { width } => vec![make_seamless(input(0), *width)],
        TexOp::RepeatShift { repeats, offset } => {
            let m = input(0);
            let (rx, ry) = (repeats[0].max(1) as f32, repeats[1].max(1) as f32);
            vec![resample(m, |u, v| {
                (fract(u * rx + offset[0]), fract(v * ry + offset[1]))
            })]
        }
        TexOp::Blend { mode, opacity } => {
            vec![blend(input(0), input(1), input(2), *mode, *opacity)]
        }
        TexOp::GradientMap { stops } => {
            let g = input(0).to_grey();
            let MapData::Grey(v) = &g.data else {
                unreachable!("to_grey makes grey")
            };
            vec![Map {
                size,
                data: MapData::Colour(v.iter().map(|&x| gradient_colour(stops, x)).collect()),
            }]
        }
        TexOp::AdjustColour {
            hue,
            saturation,
            lightness,
        } => {
            let c = input(0).to_colour();
            let MapData::Colour(v) = &c.data else {
                unreachable!("to_colour makes colour")
            };
            vec![Map {
                size,
                data: MapData::Colour(
                    v.iter()
                        .map(|&rgb| adjust_colour(rgb, *hue, *saturation, *lightness))
                        .collect(),
                ),
            }]
        }
        TexOp::ToGrey => vec![input(0).to_grey()],
    }
}

/// A map read from another place for each pixel: `f(u, v)` says where.
fn resample(m: &Map, f: impl Fn(f32, f32) -> (f32, f32) + Sync) -> Map {
    if m.is_colour() {
        Map::colour_fn(m.size, |u, v| {
            let (a, b) = f(u, v);
            m.sample(a, b)
        })
    } else {
        Map::grey_fn(m.size, |u, v| {
            let (a, b) = f(u, v);
            m.sample_grey(a, b)
        })
    }
}

/// Two grey maps (shape and random) from a function giving both per point.
fn pieces(size: usize, f: impl Fn(f32, f32) -> (f32, f32) + Sync) -> Vec<Map> {
    let s = size as f32;
    let data = fill(size, |x, y| f((x as f32 + 0.5) / s, (y as f32 + 0.5) / s));
    vec![
        Map {
            size,
            data: MapData::Grey(data.iter().map(|p| p.0).collect()),
        },
        Map {
            size,
            data: MapData::Grey(data.iter().map(|p| p.1).collect()),
        },
    ]
}

/// Shape and random grey of the grid piece at `(u, v)`. The grid has
/// `cols` by `rows` pieces; this row is slid by `shift` pieces. Sizes are
/// parts of the texture's width.
#[allow(clippy::too_many_arguments)]
fn grid_piece(
    u: f32,
    v: f32,
    cols: u32,
    rows: u32,
    shift: f32,
    gap: f32,
    bevel: f32,
    round: f32,
    seed: u32,
) -> (f32, f32) {
    let y = v * rows as f32;
    let x = u * cols as f32 + shift;
    let (row, col) = (y.floor() as i64, x.floor() as i64);
    let (fx, fy) = (fract(x), fract(y));
    let (cw, ch) = (1.0 / cols as f32, 1.0 / rows as f32);
    let d = rounded_box(
        [(fx - 0.5) * cw, (fy - 0.5) * ch],
        [cw * 0.5 - gap * 0.5, ch * 0.5 - gap * 0.5],
        round,
    );
    let shape = if bevel <= 0.0 {
        if d < 0.0 { 1.0 } else { 0.0 }
    } else {
        smoothstep(0.0, bevel, -d)
    };
    let random = noise::hash(
        col.rem_euclid(cols as i64) as i32,
        row.rem_euclid(rows as i64) as i32,
        seed,
    );
    (shape, random)
}

/// Signed distance from point `p` to a box of half size `half` with corners
/// rounded by `round` (0..1 of the shorter half side). Negative inside.
fn rounded_box(p: [f32; 2], half: [f32; 2], round: f32) -> f32 {
    let half = [half[0].max(0.0), half[1].max(0.0)];
    let r = round.clamp(0.0, 1.0) * half[0].min(half[1]);
    let q = [p[0].abs() - (half[0] - r), p[1].abs() - (half[1] - r)];
    let outside = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2)).sqrt();
    outside + q[0].max(q[1]).min(0.0) - r
}

fn planks(
    size: usize,
    boards: u32,
    per_board: u32,
    gap: f32,
    bevel: f32,
    grain: f32,
    seed: u32,
) -> Vec<Map> {
    let rows = boards.max(1);
    let cols = per_board.max(1);
    let s = size as f32;
    let data = fill(size, |x, y| {
        let (u, v) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
        let row = (v * rows as f32).floor() as i64;
        let wrapped_row = row.rem_euclid(rows as i64) as i32;
        // Each board's cuts sit somewhere random along it.
        let shift = noise::hash(wrapped_row, 7, seed);
        let (shape, random) = grid_piece(u, v, cols, rows, shift, gap, bevel, 0.05, seed);
        // Grain: noise stretched along the board, moved by the piece's random
        // number so neighbouring pieces do not line up.
        let along = [cols.max(1) * 2, rows * grain.max(1.0).round() as u32];
        let g = noise::layered(
            NoiseKind::Perlin,
            u + random * 7.31,
            v + random * 0.37 / rows as f32,
            along,
            4,
            0.5,
            seed ^ 0x51,
        );
        // Sharpen into streaks.
        let streak = 0.5 + 0.5 * (g * 18.0).sin();
        (shape, random, streak * 0.6 + g * 0.4)
    });
    let grey = |f: &dyn Fn(&(f32, f32, f32)) -> f32| Map {
        size,
        data: MapData::Grey(data.iter().map(f).collect()),
    };
    vec![grey(&|p| p.0), grey(&|p| p.1), grey(&|p| p.2)]
}

fn scales(size: usize, across: u32, down: u32, scale_size: f32, seed: u32) -> Vec<Map> {
    let cols = across.max(1) as i64;
    // Every other row is slid by half a scale, so the rows must come in
    // pairs for the pattern to repeat.
    let rows = (down.max(2) + down % 2) as i64;
    let r = scale_size.clamp(0.5, 1.2);
    pieces(size, |u, v| {
        let (x, y) = (u * cols as f32, v * rows as f32);
        let cy = y.floor() as i64;
        // Rows nearer the top are drawn last, so each scale's lower rim shows.
        for j in [cy, cy + 1, cy + 2] {
            let jw = j.rem_euclid(rows);
            let off = if jw % 2 == 1 { 0.5 } else { 0.0 };
            let cx = (x - off).floor() as i64;
            let mut best: Option<(f32, i64)> = None;
            for i in [cx - 1, cx, cx + 1] {
                let px = i as f32 + off + 0.5;
                let py = j as f32 - 0.25;
                let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
                if d < r && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, i));
                }
            }
            if let Some((d, i)) = best {
                let height = (1.0 - (d / r).powi(2)).max(0.0).sqrt();
                let random = noise::hash(i.rem_euclid(cols) as i32, jw as i32, seed);
                return (height, random);
            }
        }
        (0.0, 0.0)
    })
}

/// Separable box blur, three passes (close to a Gaussian), repeating at the
/// edges. `radius` is in pixels.
fn blur(m: &Map, radius: f32) -> Map {
    let r = (radius / 1.7).round() as usize;
    if r == 0 || m.size == 0 {
        return m.clone();
    }
    let size = m.size;
    let pass = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0; size * size];
        let window = (2 * r + 1) as f32;
        for line in 0..size {
            let at = |i: i64| -> f32 {
                let i = i.rem_euclid(size as i64) as usize;
                if horizontal {
                    src[line * size + i]
                } else {
                    src[i * size + line]
                }
            };
            let mut sum: f32 = (-(r as i64)..=r as i64).map(at).sum();
            for i in 0..size {
                let o = if horizontal {
                    line * size + i
                } else {
                    i * size + line
                };
                out[o] = sum / window;
                sum += at(i as i64 + r as i64 + 1) - at(i as i64 - r as i64);
            }
        }
        out
    };
    let channel = |c: Vec<f32>| {
        let mut c = c;
        for _ in 0..3 {
            c = pass(&c, true);
            c = pass(&c, false);
        }
        c
    };
    match &m.data {
        MapData::Grey(v) => Map {
            size,
            data: MapData::Grey(channel(v.clone())),
        },
        MapData::Colour(v) => {
            let chans: Vec<Vec<f32>> = (0..3)
                .map(|k| channel(v.iter().map(|c| c[k]).collect()))
                .collect();
            Map {
                size,
                data: MapData::Colour(
                    (0..size * size)
                        .map(|i| [chans[0][i], chans[1][i], chans[2][i]])
                        .collect(),
                ),
            }
        }
    }
}

fn warp(m: &Map, by: &Map, amount: f32) -> Map {
    let by = by.to_grey();
    resample(m, |u, v| {
        let dx = (by.sample_grey(u, v) - 0.5) * 2.0 * amount;
        let dy = (by.sample_grey(u + 0.37, v + 0.61) - 0.5) * 2.0 * amount;
        (u + dx, v + dy)
    })
}

fn edges(m: &Map, width: f32, strength: f32) -> Map {
    let g = m.to_grey();
    let step = ((width * g.size as f32).round() as i64).max(1);
    let size = g.size;
    Map {
        size,
        data: MapData::Grey(fill(size, |x, y| {
            let (x, y) = (x as i64, y as i64);
            let h = |dx: i64, dy: i64| g.grey_at(x + dx * step, y + dy * step);
            let gx = (h(1, -1) + 2.0 * h(1, 0) + h(1, 1)) - (h(-1, -1) + 2.0 * h(-1, 0) + h(-1, 1));
            let gy = (h(-1, 1) + 2.0 * h(0, 1) + h(1, 1)) - (h(-1, -1) + 2.0 * h(0, -1) + h(1, -1));
            ((gx * gx + gy * gy).sqrt() * strength * 0.25).clamp(0.0, 1.0)
        })),
    }
}

/// A normal map (stored as colour, 0.5 is flat) from a height map. Green
/// points up the picture (towards its top row), the same as Unity and
/// TerraForge's material preview. Height 1 is `depth` of the texture's width.
pub fn normal_from_height(height: &Map, depth: f32) -> Map {
    let h = height.to_grey();
    let size = h.size;
    let s = size as f32;
    Map {
        size,
        data: MapData::Colour(fill(size, |x, y| {
            let (x, y) = (x as i64, y as i64);
            // Change in height per texture width.
            let du = (h.grey_at(x + 1, y) - h.grey_at(x - 1, y)) * s * 0.5 * depth;
            let dv = (h.grey_at(x, y + 1) - h.grey_at(x, y - 1)) * s * 0.5 * depth;
            let n = [-du, dv, 1.0];
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            n.map(|c| c / l * 0.5 + 0.5)
        })),
    }
}

fn ao_from_height(height: &Map, radius: f32, depth: f32, strength: f32) -> Map {
    let h = height.to_grey();
    let size = h.size;
    const DIRS: usize = 8;
    const STEPS: usize = 6;
    let dirs: [[f32; 2]; DIRS] = std::array::from_fn(|i| {
        let a = i as f32 / DIRS as f32 * TAU;
        [a.cos(), a.sin()]
    });
    let s = size as f32;
    Map {
        size,
        data: MapData::Grey(fill(size, |x, y| {
            let (u, v) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let here = h.grey_at(x as i64, y as i64);
            let mut occlusion = 0.0;
            for d in dirs {
                let mut best: f32 = 0.0;
                for k in 1..=STEPS {
                    let dist = radius * k as f32 / STEPS as f32;
                    let other = h.sample_grey(u + d[0] * dist, v + d[1] * dist);
                    let slope = (other - here) * depth / dist.max(1e-6);
                    best = best.max(slope);
                }
                // sin of the angle up to the highest point seen.
                occlusion += best / (1.0 + best * best).sqrt();
            }
            (1.0 - strength * occlusion / DIRS as f32).clamp(0.0, 1.0)
        })),
    }
}

fn make_seamless(m: &Map, width: f32) -> Map {
    let w = width.clamp(0.001, 0.5);
    let blend_at = |u: f32, v: f32| {
        let e = u.min(1.0 - u).min(v).min(1.0 - v);
        smoothstep(0.0, w, e)
    };
    if m.is_colour() {
        Map::colour_fn(m.size, |u, v| {
            let a = m.sample(u, v);
            let b = m.sample(u + 0.5, v + 0.5);
            let t = blend_at(u, v);
            std::array::from_fn(|k| b[k] + (a[k] - b[k]) * t)
        })
    } else {
        Map::grey_fn(m.size, |u, v| {
            let a = m.sample_grey(u, v);
            let b = m.sample_grey(u + 0.5, v + 0.5);
            b + (a - b) * blend_at(u, v)
        })
    }
}

fn blend(top: &Map, bottom: &Map, mask: &Map, mode: BlendMode, opacity: f32) -> Map {
    let size = bottom.size;
    let mask = mask.to_grey();
    let MapData::Grey(mask) = &mask.data else {
        unreachable!("to_grey makes grey")
    };
    let mix = |a: f32, b: f32, t: f32| b + (mode.apply(a, b) - b) * t;
    if top.is_colour() || bottom.is_colour() {
        let (t, b) = (top.to_colour(), bottom.to_colour());
        let (MapData::Colour(t), MapData::Colour(b)) = (&t.data, &b.data) else {
            unreachable!("to_colour makes colour")
        };
        Map {
            size,
            data: MapData::Colour(
                (0..size * size)
                    .map(|i| {
                        let k = mask[i] * opacity;
                        std::array::from_fn(|c| mix(t[i][c], b[i][c], k))
                    })
                    .collect(),
            ),
        }
    } else {
        let (MapData::Grey(t), MapData::Grey(b)) = (&top.data, &bottom.data) else {
            unreachable!("checked above")
        };
        Map {
            size,
            data: MapData::Grey(
                (0..size * size)
                    .map(|i| mix(t[i], b[i], mask[i] * opacity))
                    .collect(),
            ),
        }
    }
}

/// The colour at grey `x` along a row of colour stops (linear blend).
pub fn gradient_colour(stops: &[ColourStop], x: f32) -> [f32; 3] {
    let mut sorted: Vec<&ColourStop> = stops.iter().collect();
    sorted.sort_by(|a, b| a.at.total_cmp(&b.at));
    match sorted.as_slice() {
        [] => [x; 3],
        [only] => only.rgb,
        all => {
            let first = all[0];
            let last = all[all.len() - 1];
            if x <= first.at {
                return first.rgb;
            }
            if x >= last.at {
                return last.rgb;
            }
            for pair in all.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if x <= b.at {
                    let t = if b.at > a.at {
                        (x - a.at) / (b.at - a.at)
                    } else {
                        1.0
                    };
                    return std::array::from_fn(|k| a.rgb[k] + (b.rgb[k] - a.rgb[k]) * t);
                }
            }
            last.rgb
        }
    }
}

fn adjust_colour(rgb: [f32; 3], hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    // Work on sRGB numbers so equal steps look equal.
    let c = rgb.map(linear_to_srgb);
    let (mut h, mut s, mut l) = rgb_to_hsl(c);
    h = fract(h + hue / 360.0);
    s = (s * saturation.max(0.0)).clamp(0.0, 1.0);
    l = (l + lightness).clamp(0.0, 1.0);
    hsl_to_rgb(h, s, l).map(srgb_to_linear)
}

fn rgb_to_hsl(c: [f32; 3]) -> (f32, f32, f32) {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    let l = (max + min) * 0.5;
    if max - min < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == c[0] {
        (c[1] - c[2]) / d + if c[1] < c[2] { 6.0 } else { 0.0 }
    } else if max == c[1] {
        (c[2] - c[0]) / d + 2.0
    } else {
        (c[0] - c[1]) / d + 4.0
    };
    (h / 6.0, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    if s <= 0.0 {
        return [l; 3];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = fract(t);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}

/// A smooth curve through points that never overshoots between them
/// (monotone cubic, Fritsch and Carlson).
pub struct Curve {
    xs: Vec<f32>,
    ys: Vec<f32>,
    slopes: Vec<f32>,
}

impl Curve {
    pub fn new(points: &[[f32; 2]]) -> Self {
        let mut p: Vec<[f32; 2]> = points
            .iter()
            .map(|q| [q[0].clamp(0.0, 1.0), q[1]])
            .collect();
        p.sort_by(|a, b| a[0].total_cmp(&b[0]));
        p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-5);
        if p.is_empty() {
            p = vec![[0.0, 0.0], [1.0, 1.0]];
        }
        let xs: Vec<f32> = p.iter().map(|q| q[0]).collect();
        let ys: Vec<f32> = p.iter().map(|q| q[1]).collect();
        let n = xs.len();
        let mut slopes = vec![0.0; n];
        if n > 1 {
            let d: Vec<f32> = (0..n - 1)
                .map(|i| (ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]))
                .collect();
            slopes[0] = d[0];
            slopes[n - 1] = d[n - 2];
            for i in 1..n - 1 {
                slopes[i] = if d[i - 1] * d[i] <= 0.0 {
                    0.0
                } else {
                    (d[i - 1] + d[i]) * 0.5
                };
            }
            for i in 0..n - 1 {
                if d[i] == 0.0 {
                    slopes[i] = 0.0;
                    slopes[i + 1] = 0.0;
                    continue;
                }
                let a = slopes[i] / d[i];
                let b = slopes[i + 1] / d[i];
                let h = a * a + b * b;
                if h > 9.0 {
                    let t = 3.0 / h.sqrt();
                    slopes[i] = t * a * d[i];
                    slopes[i + 1] = t * b * d[i];
                }
            }
        }
        Self { xs, ys, slopes }
    }

    pub fn eval(&self, x: f32) -> f32 {
        let n = self.xs.len();
        if n == 1 || x <= self.xs[0] {
            return self.ys[0];
        }
        if x >= self.xs[n - 1] {
            return self.ys[n - 1];
        }
        let i = self
            .xs
            .partition_point(|&p| p <= x)
            .saturating_sub(1)
            .min(n - 2);
        let h = self.xs[i + 1] - self.xs[i];
        let t = (x - self.xs[i]) / h;
        let (t2, t3) = (t * t, t * t * t);
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        h00 * self.ys[i]
            + h10 * h * self.slopes[i]
            + h01 * self.ys[i + 1]
            + h11 * h * self.slopes[i + 1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiles_across(m: &Map) -> bool {
        // The step across the wrap should look like any other step.
        let s = m.size as i64;
        let mut wrap_step = 0.0f32;
        let mut inner_step = 0.0f32;
        for y in 0..s {
            wrap_step = wrap_step.max((m.grey_at(s - 1, y) - m.grey_at(0, y)).abs());
            inner_step = inner_step.max((m.grey_at(s / 2, y) - m.grey_at(s / 2 + 1, y)).abs());
        }
        wrap_step <= inner_step.max(0.05) * 1.5
    }

    #[test]
    fn patterns_tile() {
        let ops = [
            TexOp::Noise {
                kind: NoiseKind::Perlin,
                scale: [3, 3],
                detail: 4,
                roughness: 0.5,
                seed: 3,
            },
            TexOp::Waves { across: 3, down: 2 },
            TexOp::Gradient {
                kind: GradientKind::Across,
                repeats: 2,
            },
        ];
        for op in ops {
            let m = &compute(&op, &[], 64, &NoSources)[0];
            assert!(tiles_across(m), "{} does not tile", op.title());
        }
    }

    #[test]
    fn bricks_have_gaps_and_random_per_brick() {
        let op = TexOp::Bricks {
            rows: 4,
            per_row: 2,
            gap: 0.05,
            bevel: 0.0,
            offset: 0.5,
            round: 0.0,
            seed: 1,
        };
        let out = compute(&op, &[], 64, &NoSources);
        let shape = &out[0];
        // Middle of the first brick is solid, the row edge is a gap.
        assert_eq!(shape.grey_at(16, 8), 1.0);
        assert_eq!(shape.grey_at(16, 0), 0.0);
        // Random is the same across one brick.
        assert_eq!(out[1].grey_at(10, 8), out[1].grey_at(20, 8));
    }

    #[test]
    fn normal_points_away_from_a_bump() {
        // A hill in the middle.
        let h = Map::grey_fn(32, |u, v| {
            (1.0 - ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 3.0).max(0.0)
        });
        let n = normal_from_height(&h, 0.05);
        let left = n.colour_at(10, 16);
        let right = n.colour_at(22, 16);
        let above = n.colour_at(16, 10);
        let below = n.colour_at(16, 22);
        assert!(left[0] < 0.5 && right[0] > 0.5, "red faces away sideways");
        // Green is up the picture: the side nearer the top row faces up.
        assert!(
            above[1] > 0.5 && below[1] < 0.5,
            "green faces up the picture"
        );
        let flat = n.colour_at(0, 0);
        assert!((flat[2] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn ao_darkens_a_pit_not_a_plain() {
        let h = Map::grey_fn(64, |u, v| {
            if (u - 0.5).abs() < 0.05 && (v - 0.5).abs() < 0.05 {
                0.0
            } else {
                1.0
            }
        });
        let ao = ao_from_height(&h, 0.1, 0.5, 1.0);
        assert!(ao.grey_at(32, 32) < 0.7);
        assert!(ao.grey_at(5, 5) > 0.99);
    }

    #[test]
    fn levels_and_curves() {
        let m = Map::grey_fn(8, |u, _| u);
        let op = TexOp::Levels {
            in_low: 0.25,
            in_high: 0.75,
            gamma: 1.0,
            out_low: 0.0,
            out_high: 1.0,
        };
        let out = &compute(&op, std::slice::from_ref(&m), 8, &NoSources)[0];
        assert_eq!(out.grey_at(0, 0), 0.0);
        assert_eq!(out.grey_at(7, 0), 1.0);
        let c = Curve::new(&[[0.0, 0.0], [0.5, 0.8], [1.0, 1.0]]);
        assert!((c.eval(0.5) - 0.8).abs() < 1e-6);
        // Monotone: never goes above the next point.
        for i in 0..100 {
            let x = i as f32 / 100.0;
            assert!(c.eval(x) <= 1.0 + 1e-6 && c.eval(x) >= -1e-6);
        }
    }

    #[test]
    fn blur_keeps_the_average_and_blend_mixes_by_mask() {
        let m = Map::grey_fn(32, |u, _| if u < 0.5 { 0.0 } else { 1.0 });
        let b = blur(&m, 3.0);
        let avg = |m: &Map| {
            let MapData::Grey(v) = &m.data else { panic!() };
            v.iter().sum::<f32>() / v.len() as f32
        };
        assert!((avg(&b) - avg(&m)).abs() < 1e-3);
        let top = Map::grey(4, 1.0);
        let bottom = Map::grey(4, 0.0);
        let mask = Map::grey(4, 0.25);
        let out = blend(&top, &bottom, &mask, BlendMode::Normal, 1.0);
        assert!((out.grey_at(0, 0) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn make_seamless_hides_a_seam() {
        let m = Map::grey_fn(64, |u, _| u);
        assert!(!tiles_across(&m));
        assert!(tiles_across(&make_seamless(&m, 0.25)));
    }

    #[test]
    fn colour_tools() {
        let stops = [
            ColourStop {
                at: 0.0,
                rgb: [0.0, 0.0, 1.0],
            },
            ColourStop {
                at: 1.0,
                rgb: [1.0, 0.0, 0.0],
            },
        ];
        assert_eq!(gradient_colour(&stops, 0.5), [0.5, 0.0, 0.5]);
        let red = [1.0, 0.0, 0.0];
        let grey = adjust_colour(red, 0.0, 0.0, 0.0);
        assert!((grey[0] - grey[1]).abs() < 1e-4);
        let green = adjust_colour(red, 120.0, 1.0, 0.0);
        assert!(green[1] > 0.9 && green[0] < 0.01);
    }
}
