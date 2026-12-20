//! Grids of numbers that the graph passes between its nodes: heights in
//! metres, or masks from 0 to 1.
//!
//! A field covers the whole terrain. Point `(x, z)` sits at world position
//! `(x * spacing, z * spacing)`, the same place as the heightmap point it
//! stands for. Reading past an edge reads the edge: fields never wrap.

use std::sync::atomic::{AtomicBool, Ordering};
use tf_terrain::Heightmap;

/// The grid a graph is worked out on: how many points, and how far apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub width: usize,
    pub depth: usize,
    /// Metres between neighbouring points.
    pub spacing: f32,
}

impl Frame {
    /// The terrain's own grid.
    pub fn of_terrain(hm: &Heightmap) -> Self {
        Self {
            width: hm.width(),
            depth: hm.depth(),
            spacing: hm.spacing(),
        }
    }

    /// Size of the area in metres, `[x, z]`.
    pub fn extent(&self) -> [f32; 2] {
        [
            (self.width - 1) as f32 * self.spacing,
            (self.depth - 1) as f32 * self.spacing,
        ]
    }

    /// The same area with at most `longest` points along its longer side,
    /// for pictures. A grid that is already small enough is kept.
    pub fn shrunk_to(&self, longest: usize) -> Self {
        let longest = longest.max(2);
        if self.width.max(self.depth) <= longest {
            return *self;
        }
        let [ex, ez] = self.extent();
        let spacing = ex.max(ez) / (longest - 1) as f32;
        let points = |e: f32| ((e / spacing).round() as usize + 1).max(2);
        Self {
            width: points(ex),
            depth: points(ez),
            spacing,
        }
    }

    pub fn points(&self) -> usize {
        self.width * self.depth
    }

    /// World position of point `(x, z)`.
    pub fn world(&self, x: usize, z: usize) -> [f32; 2] {
        [x as f32 * self.spacing, z as f32 * self.spacing]
    }
}

/// One number per point of a [`Frame`], listed row by row (+X first, then +Z),
/// the same order as `Heightmap::heights`.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub frame: Frame,
    pub values: Vec<f32>,
}

impl Field {
    /// Every point set to `value`.
    pub fn filled(frame: Frame, value: f32) -> Self {
        Self {
            frame,
            values: vec![value; frame.points()],
        }
    }

    pub fn from_heightmap(hm: &Heightmap) -> Self {
        Self {
            frame: Frame::of_terrain(hm),
            values: hm.heights().to_vec(),
        }
    }

    /// These numbers as terrain heights. `None` when the grid is too small.
    pub fn into_heightmap(self) -> Option<Heightmap> {
        let f = self.frame;
        Heightmap::from_heights(f.width, f.depth, f.spacing, self.values)
    }

    pub fn width(&self) -> usize {
        self.frame.width
    }

    pub fn depth(&self) -> usize {
        self.frame.depth
    }

    /// The value at a point. Points past an edge read the nearest edge.
    pub fn at(&self, x: isize, z: isize) -> f32 {
        let x = x.clamp(0, self.frame.width as isize - 1) as usize;
        let z = z.clamp(0, self.frame.depth as isize - 1) as usize;
        self.values[z * self.frame.width + x]
    }

    /// Lowest and highest value. `(0, 0)` for an empty field.
    pub fn range(&self) -> (f32, f32) {
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for &v in &self.values {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        if lo.is_finite() { (lo, hi) } else { (0.0, 0.0) }
    }

    /// Memory the numbers take, in bytes.
    pub fn bytes(&self) -> usize {
        self.values.len() * 4
    }
}

/// Rows handed to one core at a time: the height of a terrain chunk, so a
/// full-size build works through the terrain one row of chunks at a time.
pub const BAND_ROWS: usize = tf_terrain::CHUNK_CELLS;

/// Work out every point of `frame` with `f(x, z)`, on every core, one band
/// of [`BAND_ROWS`] rows at a time. Each point is worked out on its own, so
/// the result is the same however many cores there are. Bands not started
/// when `stop` is set are left at 0.
pub fn fill(frame: Frame, stop: &AtomicBool, f: impl Fn(usize, usize) -> f32 + Sync) -> Vec<f32> {
    let width = frame.width;
    let mut out = vec![0.0f32; frame.points()];
    if out.is_empty() {
        return out;
    }
    let band = BAND_ROWS * width;
    let bands: Vec<(usize, &mut [f32])> = out.chunks_mut(band).enumerate().collect();
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, bands.len());
    let next = std::sync::Mutex::new(bands.into_iter());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let item = next.lock().expect("band list").next();
                    let Some((b, rows)) = item else { break };
                    if stop.load(Ordering::Relaxed) {
                        continue;
                    }
                    let z0 = b * BAND_ROWS;
                    for (i, v) in rows.iter_mut().enumerate() {
                        *v = f(i % width, z0 + i / width);
                    }
                }
            });
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_keeps_the_area() {
        let f = Frame {
            width: 4097,
            depth: 4097,
            spacing: 1.0,
        };
        let s = f.shrunk_to(257);
        assert_eq!((s.width, s.depth), (257, 257));
        assert_eq!(s.extent(), f.extent());
        let wide = Frame {
            width: 2049,
            depth: 1025,
            spacing: 0.5,
        };
        let s = wide.shrunk_to(257);
        assert_eq!((s.width, s.depth), (257, 129));
        assert!((s.extent()[1] - wide.extent()[1]).abs() < 1e-3);
        let small = Frame {
            width: 129,
            depth: 129,
            spacing: 2.0,
        };
        assert_eq!(small.shrunk_to(257), small);
    }

    #[test]
    fn fill_matches_a_plain_loop() {
        let frame = Frame {
            width: 200,
            depth: 150,
            spacing: 1.0,
        };
        let stop = AtomicBool::new(false);
        let v = fill(frame, &stop, |x, z| (x * 3 + z * 7) as f32);
        for z in 0..150 {
            for x in 0..200 {
                assert_eq!(v[z * 200 + x], (x * 3 + z * 7) as f32);
            }
        }
    }
}
