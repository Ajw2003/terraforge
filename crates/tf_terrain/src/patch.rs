//! Undo records that hold the heights and paint of some chunks only, so a
//! brush stroke on a big terrain does not copy the whole terrain.

use crate::chunks::ChunkGrid;
use crate::{Heightmap, PaintLayers};
use std::collections::BTreeMap;

/// A grid rectangle `(x0, z0, x1, z1)`, inclusive.
type Rect = (usize, usize, usize, usize);

/// Heights and paint of some chunks as they were, for undo.
///
/// Values are stored over each chunk's owned points
/// ([`ChunkGrid::owned`]), so no point is held twice.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainPatch {
    grid: ChunkGrid,
    layer_count: usize,
    chunks: BTreeMap<usize, PatchChunk>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct PatchChunk {
    heights: Option<Vec<f32>>,
    paint: Option<Vec<Vec<u16>>>,
}

const MISFIT: &str = "terrain patch does not fit the terrain";

impl TerrainPatch {
    /// An empty patch for a terrain of this size and layer count.
    pub fn new(hm: &Heightmap, paint: &PaintLayers) -> Self {
        assert!(paint.fits(hm), "paint layers and heightmap differ in size");
        Self {
            grid: ChunkGrid::for_heightmap(hm),
            layer_count: paint.layers().len(),
            chunks: BTreeMap::new(),
        }
    }

    /// Chunks whose owned points overlap `rect` (clamped to the grid).
    fn owners(&self, (x0, z0, x1, z1): Rect) -> Vec<usize> {
        let (w, d) = (self.grid.width(), self.grid.depth());
        if x0 > x1 || z0 > z1 || x0 >= w || z0 >= d {
            return Vec::new();
        }
        let (x1, z1) = (x1.min(w - 1), z1.min(d - 1));
        let n = crate::chunks::CHUNK_CELLS;
        let (cx0, cx1) = (x0 / n, (x1 / n).min(self.grid.cols() - 1));
        let (cz0, cz1) = (z0 / n, (z1 / n).min(self.grid.rows() - 1));
        let mut out = Vec::new();
        for cz in cz0..=cz1 {
            for cx in cx0..=cx1 {
                out.push(self.grid.index(cx, cz));
            }
        }
        out
    }

    /// Store the current heights of every chunk overlapping `rect` that has
    /// none stored yet. Call it before changing heights.
    pub fn capture_heights(&mut self, hm: &Heightmap, rect: Rect) {
        assert!(ChunkGrid::for_heightmap(hm) == self.grid, "{MISFIT}");
        for i in self.owners(rect) {
            let entry = self.chunks.entry(i).or_default();
            if entry.heights.is_none() {
                entry.heights = Some(hm.copy_rect(self.grid.owned(i)));
            }
        }
    }

    /// Store the current paint of every chunk overlapping `rect` that has
    /// none stored yet. Call it before painting.
    pub fn capture_paint(&mut self, paint: &PaintLayers, rect: Rect) {
        assert!(
            paint.width() == self.grid.width()
                && paint.depth() == self.grid.depth()
                && paint.layers().len() == self.layer_count,
            "{MISFIT}"
        );
        for i in self.owners(rect) {
            let entry = self.chunks.entry(i).or_default();
            if entry.paint.is_none() {
                entry.paint = Some(paint.copy_rect(self.grid.owned(i)));
            }
        }
    }

    /// True when no chunk is held.
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// Number of chunks held.
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// Indices of the held chunks, smallest first ([`ChunkGrid::index`]).
    pub fn chunks(&self) -> impl Iterator<Item = usize> + '_ {
        self.chunks.keys().copied()
    }

    /// True when any chunk holds heights.
    pub fn holds_heights(&self) -> bool {
        self.chunks.values().any(|c| c.heights.is_some())
    }

    /// True when any chunk holds paint.
    pub fn holds_paint(&self) -> bool {
        self.chunks.values().any(|c| c.paint.is_some())
    }

    /// Memory held: 4 bytes per height and 2 per paint weight.
    pub fn bytes(&self) -> usize {
        self.chunks
            .values()
            .map(|c| {
                c.heights.as_ref().map_or(0, |h| h.len() * 4)
                    + c.paint
                        .as_ref()
                        .map_or(0, |p| p.iter().map(|l| l.len() * 2).sum())
            })
            .sum()
    }

    /// The smallest grid rectangle around the held chunks' owned points.
    pub fn area(&self) -> Option<Rect> {
        self.chunks.keys().map(|&i| self.grid.owned(i)).reduce(
            |(ax0, az0, ax1, az1), (bx0, bz0, bx1, bz1)| {
                (ax0.min(bx0), az0.min(bz0), ax1.max(bx1), az1.max(bz1))
            },
        )
    }

    /// Put the stored values back and return a patch holding the values
    /// they replaced, so calling `swap` on the result redoes the change.
    pub fn swap(self, hm: &mut Heightmap, paint: &mut PaintLayers) -> TerrainPatch {
        assert!(
            ChunkGrid::for_heightmap(hm) == self.grid && paint.fits(hm),
            "{MISFIT}"
        );
        if self.holds_paint() {
            assert!(paint.layers().len() == self.layer_count, "{MISFIT}");
        }
        let grid = self.grid;
        let chunks = self
            .chunks
            .into_iter()
            .map(|(i, c)| {
                let rect = grid.owned(i);
                let heights = c.heights.map(|stored| {
                    let now = hm.copy_rect(rect);
                    hm.paste_rect(rect, &stored);
                    now
                });
                let weights = c.paint.map(|stored| {
                    let now = paint.copy_rect(rect);
                    paint.paste_rect(rect, &stored);
                    now
                });
                (
                    i,
                    PatchChunk {
                        heights,
                        paint: weights,
                    },
                )
            })
            .collect();
        TerrainPatch {
            grid,
            layer_count: self.layer_count,
            chunks,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Brush, BrushMode, ErosionSettings, PaintBrush};
    use tf_core::glam::Vec2;

    #[test]
    fn patch_captures_only_touched_chunks() {
        let hm = Heightmap::flat(4097, 4097, 1.0);
        let paint = PaintLayers::new(4097, 4097, crate::default_layers()[..1].to_vec());
        let mut patch = TerrainPatch::new(&hm, &paint);
        patch.capture_heights(&hm, (980, 980, 1020, 1020));
        assert_eq!(patch.chunk_count(), 1);
        assert_eq!(patch.bytes(), 16_384);
        patch.capture_heights(&hm, (980, 980, 1020, 1020));
        assert_eq!(patch.bytes(), 16_384);
        assert!(patch.holds_heights() && !patch.holds_paint());
        assert_eq!(patch.area(), Some((960, 960, 1023, 1023)));
    }

    #[test]
    fn stroke_patch_undo_and_redo_restore_exactly() {
        let mut hm = Heightmap::flat(300, 200, 1.0);
        crate::add_hills(&mut hm, 7, 25.0);
        let mut paint = PaintLayers::for_heightmap(&hm);
        assert_eq!(paint.layers().len(), 4);
        let (start_h, start_p) = (hm.clone(), paint.clone());
        let mut patch = TerrainPatch::new(&hm, &paint);
        let raise = Brush {
            radius: 10.0,
            ..Default::default()
        };
        let erode = Brush {
            mode: BrushMode::Erode,
            radius: 10.0,
            strength: 20.0,
            erosion: ErosionSettings {
                channel_width: 20.0,
                ..Default::default()
            },
            ..Default::default()
        };
        for (k, brush) in [raise, erode].iter().enumerate() {
            for i in 0..30 {
                let c = Vec2::new(40.0 + i as f32 * 3.0, 50.0 + k as f32 * 20.0);
                if let Some(r) = brush.changed_area(&hm, c) {
                    patch.capture_heights(&hm, r);
                }
                brush.apply(&mut hm, c, 0.1, 0.0);
            }
        }
        let pb = PaintBrush {
            layer: 2,
            radius: 8.0,
            ..Default::default()
        };
        for i in 0..30 {
            let c = Vec2::new(30.0 + i as f32 * 4.0, 130.0);
            if let Some(r) = hm.points_in_circle(c, pb.radius) {
                patch.capture_paint(&paint, r);
            }
            paint.paint(&pb, c, 0.2, 1.0);
        }
        let (stroked_h, stroked_p) = (hm.clone(), paint.clone());
        assert_ne!(stroked_h, start_h);
        assert_ne!(stroked_p, start_p);
        let redo = patch.swap(&mut hm, &mut paint);
        assert_eq!(hm, start_h);
        assert_eq!(paint, start_p);
        let undo = redo.swap(&mut hm, &mut paint);
        assert_eq!(hm, stroked_h);
        assert_eq!(paint, stroked_p);
        undo.swap(&mut hm, &mut paint);
        assert_eq!(hm, start_h);
    }

    #[test]
    #[should_panic(expected = "terrain patch does not fit the terrain")]
    fn patch_refuses_a_different_terrain() {
        let hm = Heightmap::flat(100, 100, 1.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let mut patch = TerrainPatch::new(&hm, &paint);
        patch.capture_heights(&hm, (0, 0, 5, 5));
        let mut other = Heightmap::flat(120, 100, 1.0);
        let mut other_paint = PaintLayers::for_heightmap(&other);
        patch.swap(&mut other, &mut other_paint);
    }

    #[test]
    fn twenty_metre_stroke_on_4097_stays_small() {
        let mut hm = Heightmap::flat(4097, 4097, 1.0);
        let mut paint = PaintLayers::new(4097, 4097, crate::default_layers());
        let brush = Brush {
            radius: 20.0,
            ..Default::default()
        };
        let mut patch = TerrainPatch::new(&hm, &paint);
        for i in 0..=10 {
            let c = Vec2::new(1000.0 + i as f32 * 10.0, 1000.0);
            let r = brush.changed_area(&hm, c).unwrap();
            patch.capture_heights(&hm, r);
            brush.apply(&mut hm, c, 0.1, 0.0);
        }
        assert_eq!(patch.chunk_count(), 3);
        assert_eq!(patch.bytes(), 49_152);

        let pb = PaintBrush {
            layer: 1,
            radius: 20.0,
            ..Default::default()
        };
        let mut patch = TerrainPatch::new(&hm, &paint);
        for i in 0..=10 {
            let c = Vec2::new(1000.0 + i as f32 * 10.0, 1000.0);
            patch.capture_paint(&paint, hm.points_in_circle(c, 20.0).unwrap());
            paint.paint(&pb, c, 0.1, 1.0);
        }
        assert_eq!(patch.bytes(), 98_304);
    }
}
