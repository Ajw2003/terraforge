//! What each node does to the numbers. Shared by the pictures and the
//! full-size build, so both always agree.

use crate::field::{Field, Frame, fill};
use crate::nodes::{ShapeKind, TerrainOp};
use crate::noise;
use std::sync::atomic::AtomicBool;
use tf_terrain::{ErosionSettings, Heightmap};

/// One input as a node sees it: a linked field, or a fixed value.
#[derive(Clone, Copy)]
pub enum Input<'a> {
    Field(&'a Field),
    Value(f32),
}

impl Input<'_> {
    fn at(&self, x: isize, z: isize) -> f32 {
        match self {
            Self::Field(f) => f.at(x, z),
            Self::Value(v) => *v,
        }
    }

    fn get(&self, x: usize, z: usize) -> f32 {
        self.at(x as isize, z as isize)
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 to 1 along a straight line, bent towards a smooth S by `softness`.
fn profile(t: f32, softness: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t + (smoothstep(t) - t) * softness.clamp(0.0, 1.0)
}

/// 1 inside `from..to`, fading to 0 over `soft` outside it.
fn band(v: f32, from: f32, to: f32, soft: f32) -> f32 {
    let (lo, hi) = if from <= to { (from, to) } else { (to, from) };
    if (lo..=hi).contains(&v) {
        return 1.0;
    }
    if soft <= 0.0 {
        return 0.0;
    }
    let d = if v < lo { lo - v } else { v - hi };
    1.0 - smoothstep(d / soft)
}

/// Work out one node on `frame`. `inputs` follow the node's input pins.
/// `terrain` is the ground as it is now (for Current terrain).
pub fn compute(
    op: &TerrainOp,
    inputs: &[Input<'_>],
    frame: Frame,
    terrain: &Heightmap,
    stop: &AtomicBool,
) -> Field {
    let values = match op {
        TerrainOp::Ground => {
            let a = inputs[0];
            fill(frame, stop, |x, z| a.get(x, z))
        }
        &TerrainOp::Noise {
            kind,
            width,
            height,
            detail,
            roughness,
            seed,
        } => fill(frame, stop, |x, z| {
            let [wx, wz] = frame.world(x, z);
            noise::layered(kind, wx, wz, width, detail, roughness, seed) * height
        }),
        &TerrainOp::Shape {
            kind,
            centre,
            radius,
            height,
            softness,
            angle,
        } => {
            let [ex, ez] = frame.extent();
            let (cx, cz) = (ex * 0.5 + centre[0], ez * 0.5 + centre[1]);
            let radius = radius.max(0.01);
            let (sin, cos) = angle.to_radians().sin_cos();
            fill(frame, stop, |x, z| {
                let [wx, wz] = frame.world(x, z);
                let (dx, dz) = (wx - cx, wz - cz);
                let t = match kind {
                    ShapeKind::Mountain => 1.0 - (dx * dx + dz * dz).sqrt() / radius,
                    ShapeKind::Bowl => (dx * dx + dz * dz).sqrt() / radius,
                    ShapeKind::Slope => (dx * cos + dz * sin) / radius * 0.5 + 0.5,
                    ShapeKind::Island => {
                        let edge = wx.min(ex - wx).min(wz).min(ez - wz);
                        edge / radius
                    }
                };
                profile(t, softness) * height
            })
        }
        TerrainOp::CurrentTerrain => {
            if Frame::of_terrain(terrain) == frame {
                terrain.heights().to_vec()
            } else {
                fill(frame, stop, |x, z| {
                    let [wx, wz] = frame.world(x, z);
                    terrain.sample(wx, wz)
                })
            }
        }
        &TerrainOp::HeightRange { from, to, curve } => {
            let a = inputs[0];
            let span = from[1] - from[0];
            let curve = curve.clamp(0.1, 10.0);
            fill(frame, stop, |x, z| {
                let v = a.get(x, z);
                let t = if span.abs() < 1e-6 {
                    0.0
                } else {
                    ((v - from[0]) / span).clamp(0.0, 1.0)
                };
                to[0] + (to[1] - to[0]) * t.powf(curve)
            })
        }
        &TerrainOp::Terrace { step, sharpness } => {
            let a = inputs[0];
            let step = step.max(0.01);
            let sharp = sharpness.clamp(0.0, 1.0);
            fill(frame, stop, |x, z| {
                let v = a.get(x, z);
                let s = v / step;
                let base = s.floor();
                // The rise between two flat steps gets steeper with sharpness.
                let t = s - base;
                let edge = 1.0 - sharp * 0.98;
                let rise = smoothstep((t - (1.0 - edge)) / edge);
                let stepped = (base + rise) * step;
                v + (stepped - v) * sharp.max(0.0001).sqrt()
            })
        }
        &TerrainOp::Blur { radius } => blur(inputs[0], frame, radius, stop),
        TerrainOp::Erosion(e) => {
            let base = fill(frame, stop, |x, z| inputs[0].get(x, z));
            let Some(mut hm) =
                Heightmap::from_heights(frame.width, frame.depth, frame.spacing, base.clone())
            else {
                return Field {
                    frame,
                    values: base,
                };
            };
            tf_terrain::erode_terrain(&mut hm, &ErosionSettings::from(*e));
            hm.heights().to_vec()
        }
        &TerrainOp::Blend { mode, strength } => {
            let (bottom, top, mask) = (inputs[0], inputs[1], inputs[2]);
            let strength = strength.clamp(0.0, 1.0);
            fill(frame, stop, |x, z| {
                let k = strength * mask.get(x, z).clamp(0.0, 1.0);
                mode.apply(bottom.get(x, z), top.get(x, z), k)
            })
        }
        &TerrainOp::HeightMask { from, to, soft } => {
            let a = inputs[0];
            fill(frame, stop, |x, z| band(a.get(x, z), from, to, soft))
        }
        &TerrainOp::SlopeMask { from, to, soft } => {
            let a = inputs[0];
            let s = frame.spacing;
            fill(frame, stop, |x, z| {
                let (xi, zi) = (x as isize, z as isize);
                let dx = (a.at(xi + 1, zi) - a.at(xi - 1, zi)) / (2.0 * s);
                let dz = (a.at(xi, zi + 1) - a.at(xi, zi - 1)) / (2.0 * s);
                let degrees = (dx * dx + dz * dz).sqrt().atan().to_degrees();
                band(degrees, from, to, soft)
            })
        }
    };
    Field { frame, values }
}

/// Three box blurs in a row, which look like one soft (Gaussian) blur.
fn blur(input: Input<'_>, frame: Frame, radius: f32, stop: &AtomicBool) -> Vec<f32> {
    let mut v = fill(frame, stop, |x, z| input.get(x, z));
    // Three passes of radius r spread about as far as one of radius r * 1.7.
    let r = (radius / frame.spacing / 1.7).round() as isize;
    if r < 1 {
        return v;
    }
    for _ in 0..3 {
        let f = Field { frame, values: v };
        let across = fill(frame, stop, |x, z| {
            box_line(&f, x as isize, z as isize, r, true)
        });
        let f = Field {
            frame,
            values: across,
        };
        v = fill(frame, stop, |x, z| {
            box_line(&f, x as isize, z as isize, r, false)
        });
    }
    v
}

/// Average of the `2r + 1` points around `(x, z)` along one direction,
/// reading the edge past the edge.
fn box_line(f: &Field, x: isize, z: isize, r: isize, across: bool) -> f32 {
    let mut sum = 0.0;
    for d in -r..=r {
        sum += if across {
            f.at(x + d, z)
        } else {
            f.at(x, z + d)
        };
    }
    sum / (2 * r + 1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        Frame {
            width: 65,
            depth: 65,
            spacing: 2.0,
        }
    }

    #[test]
    fn mountain_peaks_in_the_middle() {
        let hm = Heightmap::flat(65, 65, 2.0);
        let stop = AtomicBool::new(false);
        let mountain = TerrainOp::Shape {
            kind: ShapeKind::Mountain,
            centre: [0.0, 0.0],
            radius: 40.0,
            height: 50.0,
            softness: 0.7,
            angle: 0.0,
        };
        let f = compute(&mountain, &[], frame(), &hm, &stop);
        let (lo, hi) = f.range();
        assert_eq!(lo, 0.0);
        assert!((f.at(32, 32) - hi).abs() < 1e-3);
        assert!(f.at(0, 0) < 1e-3);
    }

    #[test]
    fn terraces_make_flat_steps() {
        let hm = Heightmap::flat(65, 65, 2.0);
        let stop = AtomicBool::new(false);
        let ramp = Field {
            frame: frame(),
            values: (0..65 * 65).map(|i| (i % 65) as f32).collect(),
        };
        let f = compute(
            &TerrainOp::Terrace {
                step: 16.0,
                sharpness: 1.0,
            },
            &[Input::Field(&ramp)],
            frame(),
            &hm,
            &stop,
        );
        // Most points sit on a step: a multiple of 16 m.
        let on_step = f
            .values
            .iter()
            .filter(|v| (*v / 16.0 - (*v / 16.0).round()).abs() < 0.05)
            .count();
        assert!(on_step > f.values.len() * 3 / 4, "{on_step}");
    }

    #[test]
    fn slope_mask_finds_steep_ground() {
        let hm = Heightmap::flat(65, 65, 2.0);
        let stop = AtomicBool::new(false);
        // Flat on the left half, 45 degrees on the right half.
        let ground = Field {
            frame: frame(),
            values: (0..65 * 65)
                .map(|i| {
                    let x = (i % 65) as f32;
                    if x < 32.0 { 0.0 } else { (x - 32.0) * 2.0 }
                })
                .collect(),
        };
        let f = compute(
            &TerrainOp::SlopeMask {
                from: 40.0,
                to: 90.0,
                soft: 0.0,
            },
            &[Input::Field(&ground)],
            frame(),
            &hm,
            &stop,
        );
        assert_eq!(f.at(10, 10), 0.0);
        assert_eq!(f.at(50, 10), 1.0);
    }

    #[test]
    fn blur_keeps_the_average_and_smooths() {
        let hm = Heightmap::flat(65, 65, 2.0);
        let stop = AtomicBool::new(false);
        let mut values = vec![0.0; 65 * 65];
        values[32 * 65 + 32] = 100.0;
        let spike = Field {
            frame: frame(),
            values,
        };
        let f = compute(
            &TerrainOp::Blur { radius: 8.0 },
            &[Input::Field(&spike)],
            frame(),
            &hm,
            &stop,
        );
        let total: f32 = f.values.iter().sum();
        assert!((total - 100.0).abs() < 0.5, "{total}");
        assert!(f.at(32, 32) < 20.0);
    }
}
