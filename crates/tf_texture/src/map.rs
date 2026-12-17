//! Square pictures that a texture graph passes between its nodes.
//!
//! A map is either grey (one number per pixel: heights, masks, roughness)
//! or colour (three numbers per pixel, linear RGB). Rows run from the top,
//! like a PNG, and every map repeats: reading past the right edge reads the
//! left edge, so filters never make a seam.

/// The numbers in a map.
#[derive(Clone, Debug, PartialEq)]
pub enum MapData {
    Grey(Vec<f32>),
    Colour(Vec<[f32; 3]>),
}

/// A square picture `size` pixels across.
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub size: usize,
    pub data: MapData,
}

/// Luminance weights for linear sRGB (Rec. 709).
pub fn luminance(c: [f32; 3]) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}

/// Fill `size * size` values, row by row, on every CPU core. `f(x, y)`
/// gets the pixel's column and row.
pub fn fill<T: Send + Copy + Default>(size: usize, f: impl Fn(usize, usize) -> T + Sync) -> Vec<T> {
    let mut out = vec![T::default(); size * size];
    if size == 0 {
        return out;
    }
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(size);
    let rows_per = size.div_ceil(threads.max(1));
    std::thread::scope(|scope| {
        for (chunk_index, chunk) in out.chunks_mut(rows_per * size).enumerate() {
            let f = &f;
            scope.spawn(move || {
                for (i, v) in chunk.iter_mut().enumerate() {
                    let index = chunk_index * rows_per * size + i;
                    *v = f(index % size, index / size);
                }
            });
        }
    });
    out
}

impl Map {
    pub fn grey(size: usize, value: f32) -> Self {
        Self {
            size,
            data: MapData::Grey(vec![value; size * size]),
        }
    }

    pub fn colour(size: usize, rgb: [f32; 3]) -> Self {
        Self {
            size,
            data: MapData::Colour(vec![rgb; size * size]),
        }
    }

    /// A grey map from `f(u, v)`, with u and v from 0 to 1 at pixel centres.
    pub fn grey_fn(size: usize, f: impl Fn(f32, f32) -> f32 + Sync) -> Self {
        let s = size as f32;
        Self {
            size,
            data: MapData::Grey(fill(size, |x, y| {
                f((x as f32 + 0.5) / s, (y as f32 + 0.5) / s)
            })),
        }
    }

    /// A colour map from `f(u, v)`.
    pub fn colour_fn(size: usize, f: impl Fn(f32, f32) -> [f32; 3] + Sync) -> Self {
        let s = size as f32;
        Self {
            size,
            data: MapData::Colour(fill(size, |x, y| {
                f((x as f32 + 0.5) / s, (y as f32 + 0.5) / s)
            })),
        }
    }

    pub fn is_colour(&self) -> bool {
        matches!(self.data, MapData::Colour(_))
    }

    /// Pixel `(x, y)`, repeating past the edges, as a grey value.
    pub fn grey_at(&self, x: i64, y: i64) -> f32 {
        let i = self.index(x, y);
        match &self.data {
            MapData::Grey(v) => v[i],
            MapData::Colour(v) => luminance(v[i]),
        }
    }

    /// Pixel `(x, y)`, repeating past the edges, as a colour.
    pub fn colour_at(&self, x: i64, y: i64) -> [f32; 3] {
        let i = self.index(x, y);
        match &self.data {
            MapData::Grey(v) => [v[i]; 3],
            MapData::Colour(v) => v[i],
        }
    }

    fn index(&self, x: i64, y: i64) -> usize {
        let s = self.size as i64;
        (y.rem_euclid(s) * s + x.rem_euclid(s)) as usize
    }

    /// Read at `(u, v)` (0..1 across the map, repeating) with smooth
    /// (bilinear) filtering, as a colour.
    pub fn sample(&self, u: f32, v: f32) -> [f32; 3] {
        if self.size == 0 {
            return [0.0; 3];
        }
        let s = self.size as f32;
        let x = u * s - 0.5;
        let y = v * s - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let a = self.colour_at(x0, y0);
        let b = self.colour_at(x0 + 1, y0);
        let c = self.colour_at(x0, y0 + 1);
        let d = self.colour_at(x0 + 1, y0 + 1);
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            let bottom = c[k] + (d[k] - c[k]) * fx;
            top + (bottom - top) * fy
        })
    }

    /// Like [`Map::sample`], as a grey value.
    pub fn sample_grey(&self, u: f32, v: f32) -> f32 {
        if !self.is_colour() {
            if self.size == 0 {
                return 0.0;
            }
            let s = self.size as f32;
            let x = u * s - 0.5;
            let y = v * s - 0.5;
            let (x0, y0) = (x.floor(), y.floor());
            let (fx, fy) = (x - x0, y - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let a = self.grey_at(x0, y0);
            let b = self.grey_at(x0 + 1, y0);
            let c = self.grey_at(x0, y0 + 1);
            let d = self.grey_at(x0 + 1, y0 + 1);
            let top = a + (b - a) * fx;
            let bottom = c + (d - c) * fx;
            return top + (bottom - top) * fy;
        }
        luminance(self.sample(u, v))
    }

    /// The same picture as grey values (colour maps use their brightness).
    pub fn to_grey(&self) -> Map {
        match &self.data {
            MapData::Grey(_) => self.clone(),
            MapData::Colour(v) => Map {
                size: self.size,
                data: MapData::Grey(v.iter().map(|&c| luminance(c)).collect()),
            },
        }
    }

    /// The same picture as colours (grey maps become three equal numbers).
    pub fn to_colour(&self) -> Map {
        match &self.data {
            MapData::Colour(_) => self.clone(),
            MapData::Grey(v) => Map {
                size: self.size,
                data: MapData::Colour(v.iter().map(|&g| [g; 3]).collect()),
            },
        }
    }

    /// This map at another size, smoothly scaled.
    pub fn resized(&self, size: usize) -> Map {
        if size == self.size {
            return self.clone();
        }
        if self.is_colour() {
            Map::colour_fn(size, |u, v| self.sample(u, v))
        } else {
            Map::grey_fn(size, |u, v| self.sample_grey(u, v))
        }
    }

    /// Change every pixel the same way, keeping grey maps grey.
    pub fn map_values(&self, f: impl Fn(f32) -> f32 + Sync) -> Map {
        match &self.data {
            MapData::Grey(v) => Map {
                size: self.size,
                data: MapData::Grey(v.iter().map(|&g| f(g)).collect()),
            },
            MapData::Colour(v) => Map {
                size: self.size,
                data: MapData::Colour(v.iter().map(|c| c.map(&f)).collect()),
            },
        }
    }

    /// 8-bit RGBA for showing on screen. Colour maps hold linear values and
    /// are turned to sRGB when `srgb` is true; grey maps are shown as stored.
    pub fn to_rgba8(&self, srgb: bool) -> Vec<u8> {
        let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let mut out = Vec::with_capacity(self.size * self.size * 4);
        match &self.data {
            MapData::Grey(v) => {
                for &g in v {
                    let b = to8(g);
                    out.extend_from_slice(&[b, b, b, 255]);
                }
            }
            MapData::Colour(v) => {
                for c in v {
                    let c = if srgb { c.map(linear_to_srgb) } else { *c };
                    out.extend_from_slice(&[to8(c[0]), to8(c[1]), to8(c[2]), 255]);
                }
            }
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

/// A picture from a file or a painted layer: 8-bit RGBA, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let img =
            image::open(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        let rgba = img.to_rgba8();
        Ok(Self {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        })
    }

    /// The picture stretched onto a square map, colours made linear.
    /// Also returns its see-through channel as a grey map.
    pub fn to_maps(&self, size: usize) -> (Map, Map) {
        if self.width == 0 || self.height == 0 {
            return (Map::colour(size, [0.0; 3]), Map::grey(size, 0.0));
        }
        let (w, h) = (self.width as f32, self.height as f32);
        let texel = |x: i64, y: i64| -> [f32; 4] {
            let x = x.rem_euclid(self.width as i64) as usize;
            let y = y.rem_euclid(self.height as i64) as usize;
            let i = (y * self.width as usize + x) * 4;
            [
                srgb_to_linear(self.rgba[i] as f32 / 255.0),
                srgb_to_linear(self.rgba[i + 1] as f32 / 255.0),
                srgb_to_linear(self.rgba[i + 2] as f32 / 255.0),
                self.rgba[i + 3] as f32 / 255.0,
            ]
        };
        let read = |u: f32, v: f32| -> [f32; 4] {
            let x = u * w - 0.5;
            let y = v * h - 0.5;
            let (x0, y0) = (x.floor(), y.floor());
            let (fx, fy) = (x - x0, y - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let (a, b, c, d) = (
                texel(x0, y0),
                texel(x0 + 1, y0),
                texel(x0, y0 + 1),
                texel(x0 + 1, y0 + 1),
            );
            std::array::from_fn(|k| {
                let top = a[k] + (b[k] - a[k]) * fx;
                let bottom = c[k] + (d[k] - c[k]) * fx;
                top + (bottom - top) * fy
            })
        };
        let colour = Map::colour_fn(size, |u, v| {
            let t = read(u, v);
            [t[0], t[1], t[2]]
        });
        let alpha = Map::grey_fn(size, |u, v| read(u, v)[3]);
        (colour, alpha)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_visits_every_pixel_once_in_order() {
        let v = fill(7, |x, y| (y * 7 + x) as u32);
        assert_eq!(v, (0..49).collect::<Vec<u32>>());
    }

    #[test]
    fn maps_repeat_past_their_edges() {
        let m = Map::grey_fn(4, |u, _| u);
        assert_eq!(m.grey_at(-1, 0), m.grey_at(3, 0));
        assert_eq!(m.grey_at(4, 9), m.grey_at(0, 1));
        // Halfway between the last and first pixel.
        let edge = m.sample_grey(0.0, 0.5);
        let expect = (m.grey_at(3, 0) + m.grey_at(0, 0)) * 0.5;
        assert!((edge - expect).abs() < 1e-6);
    }

    #[test]
    fn grey_and_colour_convert() {
        let c = Map::colour(2, [1.0, 1.0, 1.0]);
        assert!((c.to_grey().grey_at(0, 0) - 1.0).abs() < 1e-6);
        let g = Map::grey(2, 0.25);
        assert_eq!(g.to_colour().colour_at(1, 1), [0.25; 3]);
        assert_eq!(g.resized(8).size, 8);
    }
}
