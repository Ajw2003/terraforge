//! Picture files used by Image nodes, decoded once and shared by the node
//! previews (on the CPU) and the material preview (on the GPU).

use crate::nodes::ImageUse;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// A decoded picture: 8-bit RGBA, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl ImageData {
    pub fn load(path: &Path) -> Result<Self, String> {
        let img =
            image::open(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        let rgba = img.to_rgba8();
        Ok(Self {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        })
    }

    /// One flat colour, for tests and stand-ins.
    pub fn solid(rgba: [u8; 4]) -> Self {
        Self {
            width: 1,
            height: 1,
            rgba: rgba.to_vec(),
        }
    }

    fn texel(&self, x: i64, y: i64) -> [u8; 4] {
        let w = self.width as i64;
        let h = self.height as i64;
        let (x, y) = (x.rem_euclid(w), y.rem_euclid(h));
        let i = ((y * w + x) * 4) as usize;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Read at texture position `uv` (0,0 = top-left), repeating, with
    /// bilinear filtering. Colour pictures are turned from sRGB into linear
    /// numbers, the same as the GPU does.
    pub fn sample(&self, uv: [f32; 2], usage: ImageUse) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [1.0; 4];
        }
        let x = uv[0] * self.width as f32 - 0.5;
        let y = uv[1] * self.height as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let decode = |t: [u8; 4]| -> [f32; 4] {
            let mut o = [0.0; 4];
            for c in 0..3 {
                o[c] = match usage {
                    ImageUse::Colour => srgb_to_linear_u8(t[c]),
                    _ => t[c] as f32 / 255.0,
                };
            }
            o[3] = t[3] as f32 / 255.0;
            o
        };
        let a = decode(self.texel(x0, y0));
        let b = decode(self.texel(x0 + 1, y0));
        let c = decode(self.texel(x0, y0 + 1));
        let d = decode(self.texel(x0 + 1, y0 + 1));
        let mut out = [0.0; 4];
        for k in 0..4 {
            let top = a[k] + (b[k] - a[k]) * fx;
            let bottom = c[k] + (d[k] - c[k]) * fx;
            out[k] = top + (bottom - top) * fy;
        }
        out
    }
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn srgb_to_linear_u8(v: u8) -> f32 {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0)))[v as usize]
}

/// Loaded pictures, by path. A file that failed to load is remembered with
/// its error so the node can say why, until [`ImageStore::reload`].
#[derive(Default)]
pub struct ImageStore {
    images: HashMap<String, Result<Arc<ImageData>, String>>,
    /// Goes up every time a picture is loaded or reloaded, so users of the
    /// store (such as the GPU preview) know to upload again.
    pub generation: u64,
}

impl ImageStore {
    /// Every picture loaded so far: (path, width, height). For the
    /// performance budgets' texture memory.
    pub fn loaded(&self) -> impl Iterator<Item = (&str, u32, u32)> {
        self.images
            .iter()
            .filter_map(|(path, r)| r.as_ref().ok().map(|i| (path.as_str(), i.width, i.height)))
    }

    /// The picture at `path`, loading it on first use. Empty path: None.
    pub fn get(&mut self, path: &str) -> Option<Arc<ImageData>> {
        self.result(path).and_then(|r| r.ok())
    }

    /// Like `get`, but keeps the reason a picture could not be read.
    pub fn result(&mut self, path: &str) -> Option<Result<Arc<ImageData>, String>> {
        if path.is_empty() {
            return None;
        }
        if !self.images.contains_key(path) {
            let loaded = ImageData::load(Path::new(path)).map(Arc::new);
            self.images.insert(path.to_string(), loaded);
            self.generation += 1;
        }
        self.images.get(path).cloned()
    }

    /// Already loaded, without touching the disk.
    pub fn peek(&self, path: &str) -> Option<Arc<ImageData>> {
        self.images.get(path).and_then(|r| r.as_ref().ok().cloned())
    }

    /// Put a picture in by hand (tests, or pictures made by other tools).
    pub fn insert(&mut self, path: &str, data: ImageData) {
        self.images.insert(path.to_string(), Ok(Arc::new(data)));
        self.generation += 1;
    }

    /// Forget everything, so changed files are read again.
    pub fn reload(&mut self) {
        self.images.clear();
        self.generation += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_round_trip() {
        for i in 0..=10 {
            let c = i as f32 / 10.0;
            assert!((linear_to_srgb(srgb_to_linear(c)) - c).abs() < 1e-5);
        }
    }

    #[test]
    fn sampling_repeats_and_decodes_colour() {
        let img = ImageData {
            width: 2,
            height: 1,
            rgba: vec![255, 255, 255, 255, 0, 0, 0, 255],
        };
        // Centre of the left texel.
        let a = img.sample([0.25, 0.5], ImageUse::Colour);
        assert!((a[0] - 1.0).abs() < 1e-6);
        // Repeats: 1.25 is the same place as 0.25.
        assert_eq!(
            img.sample([1.25, 0.5], ImageUse::Data),
            img.sample([0.25, 0.5], ImageUse::Data)
        );
        // Halfway between white and black, decoded as sRGB, is linear 0.5.
        let mid = img.sample([0.5, 0.5], ImageUse::Colour);
        assert!((mid[0] - 0.5).abs() < 1e-6);
        let grey = ImageData::solid([128, 128, 128, 255]);
        assert!((grey.sample([0.0, 0.0], ImageUse::Colour)[0] - 0.2158605).abs() < 1e-4);
        assert!((grey.sample([0.0, 0.0], ImageUse::Data)[0] - 128.0 / 255.0).abs() < 1e-6);
    }
}
