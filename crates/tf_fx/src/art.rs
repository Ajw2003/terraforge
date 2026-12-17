//! The pictures and small shapes that come with TerraForge, and reading and
//! writing .png files.
//!
//! Pictures are white with the shape in the opacity, so a particle's colour
//! tints them. They are made by code, so the same picture is drawn in the
//! preview and written next to a Unity export.

use crate::effect::{ParticleMesh, Sprite};
use glam::Vec3;
use std::path::Path;

/// An RGBA picture, 8 bits per channel, rows from the top, opacity not
/// multiplied in.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Pixels on each side of one picture in a built-in sheet.
pub const FRAME: u32 = 64;

impl Sprite {
    /// The picture (a whole sheet for the sheet sprites).
    pub fn image(self) -> Image {
        let (cols, rows) = self.grid();
        let (w, h) = (FRAME * cols, FRAME * rows);
        let mut rgba = vec![255u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let frame = (y / FRAME) * cols + x / FRAME;
                // -1..1 inside the frame, y up.
                let u = ((x % FRAME) as f32 + 0.5) / FRAME as f32 * 2.0 - 1.0;
                let v = 1.0 - ((y % FRAME) as f32 + 0.5) / FRAME as f32 * 2.0;
                let a = self.alpha(u, v, frame).clamp(0.0, 1.0);
                rgba[((y * w + x) * 4 + 3) as usize] = (a * 255.0).round() as u8;
            }
        }
        Image {
            width: w,
            height: h,
            rgba,
        }
    }

    fn alpha(self, u: f32, v: f32, frame: u32) -> f32 {
        let r = (u * u + v * v).sqrt();
        match self {
            Self::SoftDot => smooth(1.0 - r).powi(2),
            Self::Spark => (smooth(1.0 - r * 1.15).powi(3) * 1.6).min(1.0),
            Self::Puff => smooth(1.0 - r) * (0.75 + 0.25 * noise(u * 3.0, v * 3.0, 1.0)),
            Self::Ring => {
                let d = (r - 0.8).abs();
                smooth(1.0 - d / 0.12)
            }
            Self::Star => {
                let ray = |a: f32, b: f32| (-(a.abs() * 14.0)).exp() * (1.0 - b.abs()).max(0.0);
                let core = smooth(1.0 - r * 3.0);
                (ray(u, v) + ray(v, u) + core).min(1.0) * smooth(1.0 - r)
            }
            Self::InkBlots => {
                let seed = frame as f32 * 1.7 + 0.3;
                let ang = v.atan2(u);
                let edge = 0.62
                    + 0.08 * (ang * 3.0 + seed).sin()
                    + 0.05 * (ang * 7.0 + seed * 2.3).sin()
                    + 0.03 * (ang * 13.0 + seed * 4.1).sin();
                let mut a = ((edge - r) * 40.0).clamp(0.0, 1.0);
                // A few small drops thrown off the blot.
                for k in 0..3 {
                    let t = seed * 3.1 + k as f32 * 2.2;
                    let (du, dv) = (u - 0.8 * t.cos(), v - 0.8 * t.sin());
                    let rr = 0.06 + 0.03 * k as f32;
                    a = a.max(((rr - (du * du + dv * dv).sqrt()) * 40.0).clamp(0.0, 1.0));
                }
                a
            }
            Self::SmokeSheet => {
                let n = noise(u * 2.5 + frame as f32 * 5.0, v * 2.5, frame as f32);
                smooth(1.0 - r) * (0.6 + 0.4 * n)
            }
        }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Smooth made-up noise, 0..1.
fn noise(x: f32, y: f32, seed: f32) -> f32 {
    let s = (x * 1.3 + seed).sin() * (y * 1.7 - seed).cos()
        + 0.5 * (x * 2.9 - y * 2.3 + seed * 2.0).sin()
        + 0.25 * (x * 5.1 + y * 4.7).cos();
    (s / 1.75 * 0.5 + 0.5).clamp(0.0, 1.0)
}

/// A small 3D shape: corner positions (about 1 m across) and triangles,
/// counter-clockwise seen from outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape3d {
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

impl ParticleMesh {
    pub fn shape(self) -> Shape3d {
        match self {
            Self::Cube => {
                let p: Vec<Vec3> = (0..8)
                    .map(|i| {
                        Vec3::new(
                            if i & 1 == 0 { -0.5 } else { 0.5 },
                            if i & 2 == 0 { -0.5 } else { 0.5 },
                            if i & 4 == 0 { -0.5 } else { 0.5 },
                        )
                    })
                    .collect();
                let quads = [
                    [0, 4, 6, 2], // -x
                    [1, 3, 7, 5], // +x
                    [0, 1, 5, 4], // -y
                    [2, 6, 7, 3], // +y
                    [0, 2, 3, 1], // -z
                    [4, 5, 7, 6], // +z
                ];
                Shape3d {
                    positions: p,
                    triangles: quads
                        .iter()
                        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
                        .collect(),
                }
            }
            Self::Pebble => {
                // An icosahedron, squashed like a flat stone.
                let t = (1.0 + 5f32.sqrt()) / 2.0;
                let raw = [
                    (-1.0, t, 0.0),
                    (1.0, t, 0.0),
                    (-1.0, -t, 0.0),
                    (1.0, -t, 0.0),
                    (0.0, -1.0, t),
                    (0.0, 1.0, t),
                    (0.0, -1.0, -t),
                    (0.0, 1.0, -t),
                    (t, 0.0, -1.0),
                    (t, 0.0, 1.0),
                    (-t, 0.0, -1.0),
                    (-t, 0.0, 1.0),
                ];
                let positions = raw
                    .iter()
                    .map(|&(x, y, z)| {
                        let v = Vec3::new(x, y, z).normalize() * 0.5;
                        Vec3::new(v.x, v.y * 0.45, v.z * 0.85)
                    })
                    .collect();
                let triangles = vec![
                    [0, 11, 5],
                    [0, 5, 1],
                    [0, 1, 7],
                    [0, 7, 10],
                    [0, 10, 11],
                    [1, 5, 9],
                    [5, 11, 4],
                    [11, 10, 2],
                    [10, 7, 6],
                    [7, 1, 8],
                    [3, 9, 4],
                    [3, 4, 2],
                    [3, 2, 6],
                    [3, 6, 8],
                    [3, 8, 9],
                    [4, 9, 5],
                    [2, 4, 11],
                    [6, 2, 10],
                    [8, 6, 7],
                    [9, 8, 1],
                ];
                Shape3d {
                    positions,
                    triangles,
                }
            }
            Self::Shard => {
                // A long, four-sided crystal.
                let mut positions = vec![Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, -0.5, 0.0)];
                for i in 0..4 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_2;
                    positions.push(Vec3::new(a.cos() * 0.18, 0.05, a.sin() * 0.18));
                }
                let mut triangles = Vec::new();
                for i in 0..4u32 {
                    let (a, b) = (2 + i, 2 + (i + 1) % 4);
                    triangles.push([0, b, a]);
                    triangles.push([1, a, b]);
                }
                Shape3d {
                    positions,
                    triangles,
                }
            }
            Self::Petal => {
                // Flat and seen from both sides.
                let positions = vec![
                    Vec3::new(0.0, 0.0, -0.5),
                    Vec3::new(0.22, 0.0, 0.0),
                    Vec3::new(0.0, 0.0, 0.5),
                    Vec3::new(-0.22, 0.0, 0.0),
                ];
                let triangles = vec![[0, 2, 1], [0, 3, 2], [0, 1, 2], [0, 2, 3]];
                Shape3d {
                    positions,
                    triangles,
                }
            }
        }
    }
}

impl Shape3d {
    /// Wavefront .obj text. Unity reads .obj files and flips X itself, the
    /// same flip the rest of the export uses (Unity = (-x, y, z)).
    pub fn to_obj(&self, name: &str) -> String {
        let mut s = format!("# TerraForge particle shape\no {name}\n");
        for p in &self.positions {
            s += &format!("v {} {} {}\n", p.x, p.y, p.z);
        }
        for t in &self.triangles {
            s += &format!("f {} {} {}\n", t[0] + 1, t[1] + 1, t[2] + 1);
        }
        s
    }
}

/// Write a picture as a .png file.
pub fn write_png(path: &Path, image: &Image) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), image.width, image.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&image.rgba).map_err(|e| e.to_string())
}

/// Read a .png file as RGBA, whatever colour layout it was saved with.
pub fn read_png(path: &Path) -> Result<Image, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or("The picture is too large.")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width, info.height);
    let px = (w * h) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..px * 4].to_vec(),
        png::ColorType::Rgb => buf[..px * 3]
            .chunks(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf[..px * 2]
            .chunks(2)
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => buf[..px].iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("The picture's colours could not be read.".into()),
    };
    Ok(Image {
        width: w,
        height: h,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_have_a_shape_and_clear_corners() {
        for s in Sprite::ALL {
            let img = s.image();
            let (c, r) = s.grid();
            assert_eq!((img.width, img.height), (FRAME * c, FRAME * r));
            let alpha: Vec<u8> = img.rgba.iter().skip(3).step_by(4).copied().collect();
            assert_eq!(alpha[0], 0, "{:?} corner", s);
            assert!(alpha.iter().any(|&a| a > 200), "{:?} has no solid part", s);
        }
    }

    #[test]
    fn ink_blot_frames_differ() {
        let img = Sprite::InkBlots.image();
        let frame = |fx: u32, fy: u32| -> Vec<u8> {
            (0..FRAME)
                .flat_map(|y| {
                    let row = (fy * FRAME + y) * img.width + fx * FRAME;
                    (0..FRAME).map(move |x| ((row + x) * 4 + 3) as usize)
                })
                .map(|i| img.rgba[i])
                .collect()
        };
        assert_ne!(frame(0, 0), frame(1, 0));
        assert_ne!(frame(0, 1), frame(1, 1));
    }

    #[test]
    fn closed_shapes_face_outward() {
        for m in [
            ParticleMesh::Cube,
            ParticleMesh::Pebble,
            ParticleMesh::Shard,
        ] {
            let s = m.shape();
            for t in &s.triangles {
                let [a, b, c] = t.map(|i| s.positions[i as usize]);
                let n = (b - a).cross(c - a);
                let centre = (a + b + c) / 3.0;
                assert!(n.dot(centre) > 0.0, "{m:?} has a triangle facing in");
            }
        }
    }

    #[test]
    fn png_round_trip_and_obj() {
        let dir = std::env::temp_dir().join(format!("tf_fx_art_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ring.png");
        let img = Sprite::Ring.image();
        write_png(&path, &img).unwrap();
        assert_eq!(read_png(&path).unwrap(), img);
        std::fs::remove_dir_all(&dir).ok();

        let obj = ParticleMesh::Cube.shape().to_obj("cube");
        assert_eq!(obj.lines().filter(|l| l.starts_with("v ")).count(), 8);
        assert_eq!(obj.lines().filter(|l| l.starts_with("f ")).count(), 12);
    }
}
