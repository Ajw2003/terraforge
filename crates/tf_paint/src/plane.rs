//! A plane: one square picture of small numbers (0 to 255) a layer paints
//! into. Grey planes have two numbers per texel (value, coverage); colour
//! planes have four (red, green, blue, coverage). Coverage says how much of
//! the layer is there: 0 is untouched, 255 fully painted.
//!
//! Undo works on tiles of [`TILE`] x [`TILE`] texels: a stroke keeps a copy
//! of each tile before it first changes it.

use serde::{Deserialize, Serialize};

/// Width of an undo tile, in texels.
pub const TILE: usize = 64;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plane {
    pub size: usize,
    /// Numbers per texel: 2 (grey + coverage) or 4 (colour + coverage).
    pub comps: usize,
    /// Row by row from the top.
    pub data: Vec<u8>,
}

impl std::fmt::Debug for Plane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Plane({}x{}, {} numbers)",
            self.size, self.size, self.comps
        )
    }
}

impl Plane {
    /// An untouched plane (everything 0, so coverage is 0).
    pub fn new(size: usize, comps: usize) -> Self {
        Self {
            size,
            comps,
            data: vec![0; size * size * comps],
        }
    }

    /// Every texel set to `texel` (which has `comps` numbers).
    pub fn filled(size: usize, texel: &[u8]) -> Self {
        let comps = texel.len();
        let mut data = Vec::with_capacity(size * size * comps);
        for _ in 0..size * size {
            data.extend_from_slice(texel);
        }
        Self { size, comps, data }
    }

    pub fn texel(&self, i: usize) -> &[u8] {
        &self.data[i * self.comps..(i + 1) * self.comps]
    }

    pub fn texel_mut(&mut self, i: usize) -> &mut [u8] {
        &mut self.data[i * self.comps..(i + 1) * self.comps]
    }

    /// Coverage of texel `i`, 0 to 1.
    pub fn coverage(&self, i: usize) -> f32 {
        self.data[i * self.comps + self.comps - 1] as f32 / 255.0
    }

    /// True if nothing has been painted.
    pub fn is_empty(&self) -> bool {
        self.data
            .chunks_exact(self.comps)
            .all(|t| t[self.comps - 1] == 0)
    }

    pub fn tiles_across(&self) -> usize {
        self.size.div_ceil(TILE)
    }

    pub fn tile_count(&self) -> usize {
        self.tiles_across() * self.tiles_across()
    }

    /// The tile holding texel (x, y).
    pub fn tile_of(&self, x: usize, y: usize) -> usize {
        (y / TILE) * self.tiles_across() + x / TILE
    }

    /// Texel rectangle of tile `t`: (x0, y0, x1, y1), ends excluded.
    pub fn tile_rect(&self, t: usize) -> (usize, usize, usize, usize) {
        let across = self.tiles_across();
        let (tx, ty) = (t % across, t / across);
        let x0 = tx * TILE;
        let y0 = ty * TILE;
        (
            x0,
            y0,
            (x0 + TILE).min(self.size),
            (y0 + TILE).min(self.size),
        )
    }

    /// A copy of tile `t`'s numbers, row by row.
    pub fn copy_tile(&self, t: usize) -> Vec<u8> {
        let (x0, y0, x1, y1) = self.tile_rect(t);
        let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * self.comps);
        for y in y0..y1 {
            let a = (y * self.size + x0) * self.comps;
            let b = (y * self.size + x1) * self.comps;
            out.extend_from_slice(&self.data[a..b]);
        }
        out
    }

    /// Put numbers from [`Plane::copy_tile`] back into tile `t`.
    pub fn put_tile(&mut self, t: usize, numbers: &[u8]) {
        let (x0, y0, x1, y1) = self.tile_rect(t);
        let row = (x1 - x0) * self.comps;
        for (r, y) in (y0..y1).enumerate() {
            let a = (y * self.size + x0) * self.comps;
            self.data[a..a + row].copy_from_slice(&numbers[r * row..(r + 1) * row]);
        }
    }

    /// The same picture at another size (nearest texel), for changing the
    /// project's resolution.
    pub fn resized(&self, size: usize) -> Plane {
        if size == self.size {
            return self.clone();
        }
        let mut out = Plane::new(size, self.comps);
        for y in 0..size {
            let sy = (y * self.size + self.size / 2) / size.max(1);
            for x in 0..size {
                let sx = (x * self.size + self.size / 2) / size.max(1);
                let from = self.texel((sy.min(self.size - 1)) * self.size + sx.min(self.size - 1));
                let from = from.to_vec();
                out.texel_mut(y * size + x).copy_from_slice(&from);
            }
        }
        out
    }
}

/// A rectangle of texels that changed: (x0, y0, x1, y1), ends excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dirty {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl Dirty {
    pub fn all(size: usize) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: size,
            y1: size,
        }
    }

    pub fn texel(x: usize, y: usize) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x + 1,
            y1: y + 1,
        }
    }

    pub fn union(self, o: Dirty) -> Dirty {
        Dirty {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    /// Grown by `by` texels on every side, kept inside a `size` picture.
    pub fn grown(self, by: usize, size: usize) -> Dirty {
        Dirty {
            x0: self.x0.saturating_sub(by),
            y0: self.y0.saturating_sub(by),
            x1: (self.x1 + by).min(size),
            y1: (self.y1 + by).min(size),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
}

/// Grow an optional dirty rectangle.
pub fn add_dirty(d: &mut Option<Dirty>, more: Dirty) {
    *d = Some(match d {
        Some(x) => x.union(more),
        None => more,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_copy_and_put_back() {
        let mut p = Plane::new(100, 2);
        p.texel_mut(70 * 100 + 65).copy_from_slice(&[9, 255]);
        let t = p.tile_of(65, 70);
        assert_eq!(p.tile_rect(t), (64, 64, 100, 100));
        let before = p.copy_tile(t);
        p.texel_mut(70 * 100 + 65).copy_from_slice(&[1, 1]);
        p.put_tile(t, &before);
        assert_eq!(p.texel(70 * 100 + 65), &[9, 255]);
        assert_eq!(p.tile_count(), 4);
        assert!(!p.is_empty());
        assert!((p.coverage(70 * 100 + 65) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn resize_keeps_the_picture() {
        let mut p = Plane::new(4, 2);
        p.texel_mut(0).copy_from_slice(&[200, 255]);
        let big = p.resized(8);
        assert_eq!(big.texel(0), &[200, 255]);
        assert_eq!(big.texel(1), &[200, 255]);
        assert_eq!(big.texel(2), &[0, 0]);
    }
}
