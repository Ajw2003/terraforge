//! Paint layers: which ground material (grass, dirt, rock...) covers each
//! point of the terrain.
//!
//! Every grid point has one weight per layer, and the weights at a point
//! always add up to 1. This is the same idea as Unity's terrain "alphamap"
//! and Unreal's landscape layer weights, so the layers export cleanly.

use crate::{Falloff, Heightmap};
use tf_core::glam::Vec2;

/// Most layers a terrain can have. Two RGBA splat images hold eight.
pub const MAX_LAYERS: usize = 8;
/// Weight that means "all of this point". Weights are stored as `u16`
/// so slow, gentle painting still adds up.
const FULL: f32 = u16::MAX as f32;

/// One ground material.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintLayer {
    /// Plain name shown in the editor and used for export file names.
    pub name: String,
    /// Preview colour in the 3D view (sRGB, 0..=255).
    pub color: [u8; 3],
}

impl PaintLayer {
    pub fn new(name: impl Into<String>, color: [u8; 3]) -> Self {
        Self {
            name: name.into(),
            color,
        }
    }
}

/// The four layers a new terrain starts with. "Auto paint" uses them in this
/// order: grass on flat ground, dirt on gentle slopes, rock on steep slopes,
/// sand in the lowest places.
pub fn default_layers() -> Vec<PaintLayer> {
    vec![
        PaintLayer::new("Grass", [96, 128, 66]),
        PaintLayer::new("Dirt", [118, 96, 70]),
        PaintLayer::new("Rock", [112, 108, 102]),
        PaintLayer::new("Sand", [190, 174, 128]),
    ]
}

/// How a paint stroke changes the layers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintBrush {
    /// Which layer to paint.
    pub layer: usize,
    /// World units, centre to edge.
    pub radius: f32,
    /// How fast the layer covers the ground: 1 = fully covered after about
    /// a second at the centre.
    pub strength: f32,
    pub falloff: Falloff,
    /// Take the layer away instead of adding it.
    pub erase: bool,
}

impl Default for PaintBrush {
    fn default() -> Self {
        Self {
            layer: 0,
            radius: 8.0,
            strength: 2.0,
            falloff: Falloff::Smooth,
            erase: false,
        }
    }
}

/// Layer weights for every point of a heightmap of the same size.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintLayers {
    width: usize,
    depth: usize,
    layers: Vec<PaintLayer>,
    /// `weights[layer][z * width + x]`. Per point they add up to `u16::MAX`.
    weights: Vec<Vec<u16>>,
}

impl PaintLayers {
    /// Layers for a `width` x `depth` grid, all covered by the first layer.
    pub fn new(width: usize, depth: usize, layers: Vec<PaintLayer>) -> Self {
        assert!(!layers.is_empty() && layers.len() <= MAX_LAYERS);
        let n = width * depth;
        let mut weights = vec![vec![0u16; n]; layers.len()];
        weights[0].fill(u16::MAX);
        Self {
            width,
            depth,
            layers,
            weights,
        }
    }

    /// Default layers sized to fit `hm`.
    pub fn for_heightmap(hm: &Heightmap) -> Self {
        Self::new(hm.width(), hm.depth(), default_layers())
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn depth(&self) -> usize {
        self.depth
    }

    pub fn layers(&self) -> &[PaintLayer] {
        &self.layers
    }

    /// Change a layer's name or colour. Weights stay as they are.
    pub fn layer_mut(&mut self, i: usize) -> &mut PaintLayer {
        &mut self.layers[i]
    }

    pub fn fits(&self, hm: &Heightmap) -> bool {
        self.width == hm.width() && self.depth == hm.depth()
    }

    /// Add an empty layer at the end. Returns its index, or `None` when
    /// there are already [`MAX_LAYERS`].
    pub fn add_layer(&mut self, layer: PaintLayer) -> Option<usize> {
        if self.layers.len() >= MAX_LAYERS {
            return None;
        }
        self.layers.push(layer);
        self.weights.push(vec![0; self.width * self.depth]);
        Some(self.layers.len() - 1)
    }

    /// Remove a layer. Where it was painted, the first remaining layer takes
    /// its place. The last layer cannot be removed.
    pub fn remove_layer(&mut self, i: usize) -> bool {
        if self.layers.len() <= 1 || i >= self.layers.len() {
            return false;
        }
        self.layers.remove(i);
        let gone = self.weights.remove(i);
        for (w, g) in self.weights[0].iter_mut().zip(gone) {
            *w = w.saturating_add(g);
        }
        true
    }

    /// Every weight of `layer`, row by row (+X first, then +Z), where
    /// `u16::MAX` is full cover. For saving projects.
    pub fn layer_weights(&self, layer: usize) -> &[u16] {
        &self.weights[layer]
    }

    /// Layers rebuilt from saved parts: one weight list per layer, each
    /// `width * depth` long. Returns `None` when the parts do not fit
    /// together. Points whose weights do not add up to full cover are
    /// topped up with the first layer, so a damaged file still paints.
    pub fn from_parts(
        width: usize,
        depth: usize,
        layers: Vec<PaintLayer>,
        weights: Vec<Vec<u16>>,
    ) -> Option<Self> {
        let n = width.checked_mul(depth)?;
        if layers.is_empty()
            || layers.len() > MAX_LAYERS
            || weights.len() != layers.len()
            || weights.iter().any(|w| w.len() != n)
        {
            return None;
        }
        let mut p = Self {
            width,
            depth,
            layers,
            weights,
        };
        for i in 0..n {
            let total: u32 = p.weights.iter().map(|w| w[i] as u32).sum();
            if total != u16::MAX as u32 {
                let rest: u32 = p.weights[1..].iter().map(|w| w[i] as u32).sum();
                if rest > u16::MAX as u32 {
                    // Too much: scale everything back to full cover.
                    let scale = u16::MAX as f32 / total as f32;
                    let mut left = u16::MAX as u32;
                    for w in p.weights[1..].iter_mut() {
                        w[i] = (w[i] as f32 * scale).floor() as u16;
                        left -= w[i] as u32;
                    }
                    p.weights[0][i] = left as u16;
                } else {
                    p.weights[0][i] = (u16::MAX as u32 - rest) as u16;
                }
            }
        }
        Some(p)
    }

    /// Weight of `layer` at a grid point, 0..=1.
    pub fn weight(&self, layer: usize, x: usize, z: usize) -> f32 {
        self.weights[layer][z * self.width + x] as f32 / FULL
    }

    /// Weight of `layer` at a world position, blended between grid points.
    /// `spacing` is the heightmap's spacing. Outside the grid uses the edge.
    pub fn sample(&self, layer: usize, world_x: f32, world_z: f32, spacing: f32) -> f32 {
        let gx = (world_x / spacing).clamp(0.0, (self.width - 1) as f32);
        let gz = (world_z / spacing).clamp(0.0, (self.depth - 1) as f32);
        let x0 = (gx.floor() as usize).min(self.width - 2);
        let z0 = (gz.floor() as usize).min(self.depth - 2);
        let (tx, tz) = (gx - x0 as f32, gz - z0 as f32);
        let w = |x, z| self.weight(layer, x, z);
        let a = w(x0, z0) + (w(x0 + 1, z0) - w(x0, z0)) * tx;
        let b = w(x0, z0 + 1) + (w(x0 + 1, z0 + 1) - w(x0, z0 + 1)) * tx;
        a + (b - a) * tz
    }

    /// The layer with the most weight at a world position.
    pub fn strongest_at(&self, world_x: f32, world_z: f32, spacing: f32) -> usize {
        let x = (world_x / spacing)
            .round()
            .clamp(0.0, (self.width - 1) as f32) as usize;
        let z = (world_z / spacing)
            .round()
            .clamp(0.0, (self.depth - 1) as f32) as usize;
        let i = z * self.width + x;
        (0..self.layers.len())
            .max_by_key(|&l| self.weights[l][i])
            .unwrap_or(0)
    }

    /// Preview colour at a grid point: the layer colours mixed by weight,
    /// in linear light (0..1).
    pub fn color(&self, x: usize, z: usize) -> [f32; 3] {
        let i = z * self.width + x;
        let mut c = [0.0f32; 3];
        for (layer, w) in self.layers.iter().zip(&self.weights) {
            let w = w[i] as f32 / FULL;
            if w > 0.0 {
                for (c, &channel) in c.iter_mut().zip(&layer.color) {
                    *c += srgb_to_linear(channel) * w;
                }
            }
        }
        c
    }

    /// Every layer's weight at a grid point, as stored: they add up to
    /// `u16::MAX`. Used to copy paint from one place to another.
    pub fn point_weights(&self, x: usize, z: usize) -> Vec<u16> {
        let i = z * self.width + x;
        self.weights.iter().map(|w| w[i]).collect()
    }

    /// Move a grid point's weights toward `target` (one weight per layer,
    /// adding up to `u16::MAX`) by `amount`, 0..=1. Returns whether anything
    /// changed.
    pub fn blend_point_toward(&mut self, x: usize, z: usize, target: &[u16], amount: f32) -> bool {
        assert_eq!(target.len(), self.layers.len(), "one weight per layer");
        let i = z * self.width + x;
        let a = amount.clamp(0.0, 1.0);
        let mut changed = false;
        for (w, &t) in self.weights.iter_mut().zip(target) {
            let old = w[i] as f32;
            let q = (old + (t as f32 - old) * a).round() as u16;
            changed |= w[i] != q;
            w[i] = q;
        }
        self.fix_sum(i);
        changed
    }

    /// Paint for one frame of a stroke. `spacing` is the heightmap's spacing.
    /// Returns the changed grid area `(x0, z0, x1, z1)`, or `None` if nothing changed.
    pub fn paint(
        &mut self,
        brush: &PaintBrush,
        center: Vec2,
        dt: f32,
        spacing: f32,
    ) -> Option<(usize, usize, usize, usize)> {
        if brush.layer >= self.layers.len() || brush.radius <= 0.0 || dt <= 0.0 {
            return None;
        }
        let x0 = ((center.x - brush.radius) / spacing).floor().max(0.0);
        let z0 = ((center.y - brush.radius) / spacing).floor().max(0.0);
        let x1 = ((center.x + brush.radius) / spacing)
            .ceil()
            .min((self.width - 1) as f32);
        let z1 = ((center.y + brush.radius) / spacing)
            .ceil()
            .min((self.depth - 1) as f32);
        if x1 < 0.0 || z1 < 0.0 || x0 > x1 || z0 > z1 {
            return None;
        }
        let (x0, z0, x1, z1) = (x0 as usize, z0 as usize, x1 as usize, z1 as usize);
        let mut changed = false;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let p = Vec2::new(x as f32, z as f32) * spacing;
                let w = brush.falloff.weight(p.distance(center) / brush.radius);
                if w <= 0.0 {
                    continue;
                }
                let amount = (brush.strength * w * dt).min(1.0);
                changed |= self.blend_point(z * self.width + x, brush.layer, amount, brush.erase);
            }
        }
        changed.then_some((x0, z0, x1, z1))
    }

    /// Cover the whole terrain with one layer.
    pub fn fill(&mut self, layer: usize) {
        for (l, w) in self.weights.iter_mut().enumerate() {
            w.fill(if l == layer { u16::MAX } else { 0 });
        }
    }

    /// Paint by the shape of the ground, using the first four layers as
    /// grass (flat), dirt (gentle slopes), rock (steep slopes) and sand
    /// (the lowest places). Layers after the fourth are cleared.
    pub fn auto_paint(&mut self, hm: &Heightmap) {
        assert!(self.fits(hm), "paint layers and heightmap differ in size");
        let n = self.layers.len().min(4);
        let (lo, hi) = hm.range();
        let span = (hi - lo).max(1e-3);
        for z in 0..self.depth {
            for x in 0..self.width {
                let slope = hm.normal(x, z).y.clamp(-1.0, 1.0).acos().to_degrees();
                let low = 1.0 - smoothstep(0.04, 0.1, (hm.get(x, z) - lo) / span);
                let rock = smoothstep(34.0, 44.0, slope);
                let dirt = smoothstep(22.0, 32.0, slope) * (1.0 - rock);
                let sand = low * (1.0 - rock) * (1.0 - dirt);
                let grass = (1.0 - rock - dirt - sand).max(0.0);
                let mut want = [grass, dirt, rock, sand];
                // Fewer than four layers: fold the missing ones into the first.
                for k in n..4 {
                    want[0] += want[k];
                    want[k] = 0.0;
                }
                let i = z * self.width + x;
                for (l, w) in self.weights.iter_mut().enumerate() {
                    w[i] = if l < 4 { (want[l] * FULL) as u16 } else { 0 };
                }
                self.fix_sum(i);
            }
        }
    }

    /// Splat image `index` (layers `4*index .. 4*index+4` in R, G, B, A),
    /// 8 bits per channel, one pixel per grid point, in the file layout of
    /// [`crate::file_to_grid`]. Missing layers are 0.
    pub fn splat_rgba(&self, index: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.width * self.depth * 4);
        for z in 0..self.depth {
            for x in (0..self.width).rev() {
                let i = z * self.width + x;
                for c in 0..4 {
                    let l = index * 4 + c;
                    out.push(self.weights.get(l).map_or(0, |w| to_u8(w[i])));
                }
            }
        }
        out
    }

    /// The layer weights resampled to a square Unity alphamap of `resolution`
    /// texels, one `Vec<u8>` per layer, in Unity's alphamap order under the
    /// Unity = (-x, y, z) rule (see [`crate::file_to_grid`]): row r runs
    /// along TerraForge z, and columns run from TerraForge's highest x down.
    ///
    /// Texel (col, row) is sampled at its centre, `(col + 0.5) / resolution`
    /// across the terrain, the way Unity samples its splat maps. At every
    /// texel the layers add up to exactly 255, so Unity shows the same mix
    /// as TerraForge.
    pub fn alphamaps(&self, resolution: usize) -> Vec<Vec<u8>> {
        let res = resolution.max(1);
        let n = self.layers.len();
        let mut out = vec![Vec::with_capacity(res * res); n];
        let mut mix = vec![0.0f32; n];
        for row in 0..res {
            let gz = (row as f32 + 0.5) / res as f32 * (self.depth - 1) as f32;
            for col in 0..res {
                let gx = (1.0 - (col as f32 + 0.5) / res as f32) * (self.width - 1) as f32;
                for (l, m) in mix.iter_mut().enumerate() {
                    *m = self.grid_sample(l, gx, gz);
                }
                for (l, v) in to_255(&mix).into_iter().enumerate() {
                    out[l].push(v);
                }
            }
        }
        out
    }

    /// Pack [`PaintLayers::alphamaps`] into RGBA splat images, four layers
    /// each (layer 1 = red of image 0, layer 5 = red of image 1, and so on).
    pub fn splat_images(&self, resolution: usize) -> Vec<Vec<u8>> {
        let maps = self.alphamaps(resolution);
        let texels = resolution * resolution;
        (0..self.splat_count())
            .map(|image| {
                let mut rgba = Vec::with_capacity(texels * 4);
                for t in 0..texels {
                    for c in 0..4 {
                        rgba.push(maps.get(image * 4 + c).map_or(0, |m| m[t]));
                    }
                }
                rgba
            })
            .collect()
    }

    fn grid_sample(&self, layer: usize, gx: f32, gz: f32) -> f32 {
        let x0 = (gx.floor() as usize).min(self.width - 2);
        let z0 = (gz.floor() as usize).min(self.depth - 2);
        let (tx, tz) = (gx - x0 as f32, gz - z0 as f32);
        let w = |x, z| self.weight(layer, x, z);
        let a = w(x0, z0) + (w(x0 + 1, z0) - w(x0, z0)) * tx;
        let b = w(x0, z0 + 1) + (w(x0 + 1, z0 + 1) - w(x0, z0 + 1)) * tx;
        a + (b - a) * tz
    }

    /// How many splat images the layers need (4 layers each).
    pub fn splat_count(&self) -> usize {
        self.layers.len().div_ceil(4)
    }

    /// One layer as a greyscale mask, 8 bits, one pixel per grid point, in
    /// the file layout of [`crate::file_to_grid`].
    pub fn mask(&self, layer: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.width * self.depth);
        for z in 0..self.depth {
            for x in (0..self.width).rev() {
                out.push(to_u8(self.weights[layer][z * self.width + x]));
            }
        }
        out
    }

    /// How much each of `layers` (drawn in this order over the ground, each
    /// see-through by its value) covers at every grid point, 0..=255, one
    /// byte per point, rows from z = 0 (grid order, not file order).
    ///
    /// Layer k's value is its paint divided by the paint of every layer not
    /// in the list plus the listed layers up to and including k. Drawn in
    /// order over the plain ground, that gives each layer exactly its share
    /// of the paint.
    pub fn material_cover(&self, layers: &[usize]) -> Vec<Vec<u8>> {
        let n = self.width * self.depth;
        let mut out = vec![vec![0u8; n]; layers.len()];
        for i in 0..n {
            let listed: f32 = layers
                .iter()
                .map(|&l| self.weights.get(l).map_or(0.0, |w| w[i] as f32))
                .sum();
            let total: f32 = self.weights.iter().map(|w| w[i] as f32).sum();
            let mut so_far = total - listed;
            for (k, &l) in layers.iter().enumerate() {
                let w = self.weights.get(l).map_or(0.0, |w| w[i] as f32);
                so_far += w;
                if so_far > 0.0 {
                    out[k][i] = (w / so_far * 255.0).round() as u8;
                }
            }
        }
        out
    }

    fn blend_point(&mut self, i: usize, layer: usize, amount: f32, erase: bool) -> bool {
        let old: Vec<f32> = self.weights.iter().map(|w| w[i] as f32 / FULL).collect();
        let cur = old[layer];
        let target = if erase {
            cur * (1.0 - amount)
        } else {
            cur + (1.0 - cur) * amount
        };
        let others: f32 = 1.0 - cur;
        let free = 1.0 - target; // what the other layers share now
        let mut new = vec![0.0f32; old.len()];
        new[layer] = target;
        if others > 1e-6 {
            for l in 0..old.len() {
                if l != layer {
                    new[l] = old[l] / others * free;
                }
            }
        } else if old.len() > 1 {
            // Only this layer was here: erasing hands the ground to another layer.
            let other = if layer == 0 { 1 } else { 0 };
            new[other] = free;
        } else {
            new[layer] = 1.0; // a single layer always covers everything
        }
        let mut changed = false;
        for (l, w) in self.weights.iter_mut().enumerate() {
            let q = (new[l] * FULL).round() as u16;
            changed |= w[i] != q;
            w[i] = q;
        }
        self.fix_sum(i);
        changed
    }

    /// Make the weights at point `i` add up to exactly `u16::MAX`, putting
    /// any rounding difference on the largest layer.
    fn fix_sum(&mut self, i: usize) {
        let sum: i64 = self.weights.iter().map(|w| w[i] as i64).sum();
        let diff = u16::MAX as i64 - sum;
        if diff == 0 {
            return;
        }
        if sum == 0 {
            self.weights[0][i] = u16::MAX;
            return;
        }
        let big = (0..self.weights.len())
            .max_by_key(|&l| self.weights[l][i])
            .unwrap();
        let v = (self.weights[big][i] as i64 + diff).clamp(0, u16::MAX as i64);
        self.weights[big][i] = v as u16;
    }

    /// Weights in the grid rectangle `(x0, z0, x1, z1)` (inclusive): one
    /// list per layer, row by row (+X first). Used by undo records that hold
    /// only part of the terrain.
    pub fn copy_rect(&self, (x0, z0, x1, z1): (usize, usize, usize, usize)) -> Vec<Vec<u16>> {
        self.weights
            .iter()
            .map(|w| {
                let mut out = Vec::with_capacity((x1 + 1 - x0) * (z1 + 1 - z0));
                for z in z0..=z1 {
                    let row = z * self.width;
                    out.extend_from_slice(&w[row + x0..=row + x1]);
                }
                out
            })
            .collect()
    }

    /// Write weights taken with [`PaintLayers::copy_rect`] back into the same
    /// rectangle, exactly as stored. Panics if the layer count or a list's
    /// length differs.
    pub fn paste_rect(
        &mut self,
        (x0, z0, x1, z1): (usize, usize, usize, usize),
        data: &[Vec<u16>],
    ) {
        assert_eq!(data.len(), self.weights.len(), "paint layer count differs");
        let w = x1 + 1 - x0;
        let n = w * (z1 + 1 - z0);
        for (weights, src) in self.weights.iter_mut().zip(data) {
            assert_eq!(src.len(), n, "paint weights do not fit the rectangle");
            for (z, row) in (z0..=z1).zip(src.chunks_exact(w)) {
                let start = z * self.width + x0;
                weights[start..start + w].copy_from_slice(row);
            }
        }
    }
}

/// Weights that add up to 1 as bytes that add up to exactly 255.
fn to_255(mix: &[f32]) -> Vec<u8> {
    let total: f32 = mix.iter().sum();
    let scale = if total > 0.0 { 255.0 / total } else { 0.0 };
    let mut bytes: Vec<u8> = mix.iter().map(|m| (m * scale).floor() as u8).collect();
    let mut left = 255 - bytes.iter().map(|&b| b as i32).sum::<i32>();
    if total <= 0.0 {
        left = 0;
    }
    // Give the rounding leftovers to the layers that lost the most.
    let mut order: Vec<usize> = (0..mix.len()).collect();
    order.sort_by(|&a, &b| {
        let fa = mix[a] * scale - bytes[a] as f32;
        let fb = mix[b] * scale - bytes[b] as f32;
        fb.total_cmp(&fa)
    });
    for &i in order.iter().cycle().take(left.max(0) as usize) {
        bytes[i] += 1;
    }
    bytes
}

fn to_u8(w: u16) -> u8 {
    ((w as u32 * 255 + 32767) / 65535) as u8
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn material_cover_gives_each_layer_its_share() {
        let mut p = PaintLayers::new(
            2,
            1,
            vec![
                PaintLayer::new("Grass", [0, 255, 0]),
                PaintLayer::new("Rock", [128, 128, 128]),
                PaintLayer::new("Sand", [255, 255, 0]),
            ],
        );
        // Point 0: grass 1/2, rock 1/4, sand 1/4. Point 1: all grass.
        p.weights[0][0] = u16::MAX / 2;
        p.weights[1][0] = u16::MAX / 4;
        p.weights[2][0] = u16::MAX - u16::MAX / 2 - u16::MAX / 4;
        let cover = p.material_cover(&[1, 2]);
        // Rock over grass: 1/4 / (1/2 + 1/4) = 1/3. Sand over both: 1/4 / 1 = 1/4.
        assert_eq!(cover[0][0], 85);
        assert_eq!(cover[1][0], 64);
        assert_eq!(cover[0][1], 0);
        assert_eq!(cover[1][1], 0);
        // Shares after drawing: sand 1/4, rock 3/4 * 1/3 = 1/4, grass 1/2.
        let all = p.material_cover(&[0]);
        assert_eq!(all[0][1], 255);
    }

    use super::*;

    #[test]
    fn copy_point_weights_to_another_point() {
        let mut p = PaintLayers::new(3, 1, default_layers());
        p.blend_point(0, 2, 0.6, false);
        let w = p.point_weights(0, 0);
        assert_eq!(w.iter().map(|&v| v as u32).sum::<u32>(), u16::MAX as u32);
        assert!(p.blend_point_toward(2, 0, &w, 1.0));
        assert_eq!(p.point_weights(2, 0), w);
        // Half way: the first layer keeps about half of what it gives up.
        p.blend_point_toward(1, 0, &w, 0.5);
        let half = p.weight(0, 1, 0);
        assert!(
            (half - (1.0 + p.weight(0, 0, 0)) / 2.0).abs() < 1e-3,
            "{half}"
        );
        assert!(!p.blend_point_toward(2, 0, &w, 1.0));
    }
    use crate::add_hills;

    fn sums_are_full(p: &PaintLayers) -> bool {
        (0..p.width * p.depth).all(|i| p.weights.iter().map(|w| w[i] as u32).sum::<u32>() == 65535)
    }

    #[test]
    fn starts_all_first_layer() {
        let p = PaintLayers::new(3, 3, default_layers());
        assert_eq!(p.weight(0, 1, 1), 1.0);
        assert_eq!(p.weight(2, 1, 1), 0.0);
        assert!(sums_are_full(&p));
    }

    #[test]
    fn painting_adds_the_layer_and_keeps_sums() {
        let mut p = PaintLayers::new(21, 21, default_layers());
        let brush = PaintBrush {
            layer: 2,
            radius: 5.0,
            strength: 1.0,
            falloff: Falloff::Hard,
            erase: false,
        };
        assert!(p.paint(&brush, Vec2::new(10.0, 10.0), 0.5, 1.0).is_some());
        assert!((p.weight(2, 10, 10) - 0.5).abs() < 1e-3);
        assert!((p.weight(0, 10, 10) - 0.5).abs() < 1e-3);
        assert_eq!(p.weight(2, 0, 0), 0.0);
        assert!(sums_are_full(&p));
        // Painting a lot covers fully.
        for _ in 0..20 {
            p.paint(&brush, Vec2::new(10.0, 10.0), 0.5, 1.0);
        }
        assert!(p.weight(2, 10, 10) > 0.999);
        assert!(sums_are_full(&p));
    }

    #[test]
    fn erasing_hands_ground_back() {
        let mut p = PaintLayers::new(5, 5, default_layers());
        let mut brush = PaintBrush {
            layer: 0,
            radius: 1.0,
            strength: 1.0,
            falloff: Falloff::Hard,
            erase: true,
        };
        p.paint(&brush, Vec2::new(2.0, 2.0), 1.0, 1.0);
        assert_eq!(p.weight(0, 2, 2), 0.0);
        assert_eq!(p.weight(1, 2, 2), 1.0, "the next layer takes over");
        brush.layer = 1;
        brush.erase = false;
        assert!(
            p.paint(&brush, Vec2::new(2.0, 2.0), 1.0, 1.0).is_none(),
            "already full"
        );
        assert!(sums_are_full(&p));
    }

    #[test]
    fn slow_painting_still_adds_up() {
        let mut p = PaintLayers::new(5, 5, default_layers());
        let brush = PaintBrush {
            layer: 1,
            radius: 2.0,
            strength: 0.05,
            falloff: Falloff::Hard,
            erase: false,
        };
        for _ in 0..100 {
            p.paint(&brush, Vec2::new(2.0, 2.0), 1.0 / 60.0, 1.0);
        }
        assert!(p.weight(1, 2, 2) > 0.05, "{}", p.weight(1, 2, 2));
    }

    #[test]
    fn auto_paint_puts_rock_on_cliffs() {
        let mut hm = Heightmap::flat(21, 21, 1.0);
        for z in 0..21 {
            for x in 10..21 {
                hm.set(x, z, (x as f32 - 10.0) * 3.0); // very steep
            }
        }
        let mut p = PaintLayers::for_heightmap(&hm);
        p.auto_paint(&hm);
        assert!(p.weight(2, 15, 10) > 0.9, "rock on the cliff");
        assert!(p.weight(3, 3, 10) > 0.9, "sand in the low flat");
        assert!(sums_are_full(&p));

        let mut hills = Heightmap::flat(33, 33, 1.0);
        add_hills(&mut hills, 2, 10.0);
        let mut q = PaintLayers::for_heightmap(&hills);
        q.auto_paint(&hills);
        assert!(sums_are_full(&q));
    }

    #[test]
    fn add_and_remove_layers() {
        let mut p = PaintLayers::new(3, 3, default_layers());
        p.fill(3);
        let i = p
            .add_layer(PaintLayer::new("Snow", [240, 240, 240]))
            .unwrap();
        assert_eq!(i, 4);
        assert_eq!(p.splat_count(), 2);
        assert!(p.remove_layer(3));
        assert_eq!(
            p.weight(0, 1, 1),
            1.0,
            "removed layer's ground goes to the first"
        );
        for _ in 0..10 {
            p.add_layer(PaintLayer::new("x", [0, 0, 0]));
        }
        assert_eq!(p.layers().len(), MAX_LAYERS);
        assert!(sums_are_full(&p));
    }

    #[test]
    fn splat_and_mask_follow_the_file_layout() {
        let mut p = PaintLayers::new(2, 2, default_layers());
        // Point (1, 1): far edge (+Z), high x. In the file that is row 1
        // (z = 1), column 0 (highest x first).
        let brush = PaintBrush {
            layer: 1,
            radius: 0.4,
            strength: 1.0,
            falloff: Falloff::Hard,
            erase: false,
        };
        p.paint(&brush, Vec2::new(1.0, 1.0), 1.0, 1.0);
        let rgba = p.splat_rgba(0);
        assert_eq!(rgba.len(), 16);
        // Second row, first pixel: all dirt (G).
        assert_eq!(&rgba[8..12], &[0, 255, 0, 0]);
        // First row: grass (R).
        assert_eq!(&rgba[0..4], &[255, 0, 0, 0]);
        assert_eq!(p.mask(1), vec![0, 0, 255, 0]);
        for (i, v) in p.mask(1).iter().enumerate() {
            let (x, z) = crate::file_to_grid(i / 2, i % 2, 2);
            assert_eq!(*v == 255, (x, z) == (1, 1));
        }
    }

    #[test]
    fn sample_blends() {
        let mut p = PaintLayers::new(2, 2, default_layers());
        p.fill(1);
        assert_eq!(p.sample(1, 0.5, 0.5, 1.0), 1.0);
        assert_eq!(p.strongest_at(0.2, 0.9, 1.0), 1);
    }

    #[test]
    fn alphamaps_add_up_to_255_at_unity_size() {
        let mut paint = PaintLayers::new(33, 33, default_layers());
        let brush = PaintBrush {
            layer: 2,
            radius: 6.0,
            strength: 1.0,
            falloff: Falloff::Hard,
            erase: false,
        };
        paint.paint(&brush, Vec2::new(16.0, 16.0), 0.5, 1.0);
        let maps = paint.alphamaps(32);
        assert_eq!(maps.len(), 4);
        for t in 0..32 * 32 {
            let sum: u32 = maps.iter().map(|m| m[t] as u32).sum();
            assert_eq!(sum, 255, "texel {t}");
        }
        // Painted rock shows near the middle and not in a corner.
        assert!(maps[2][16 * 32 + 16] > 100);
        assert_eq!(maps[2][0], 0);
        // Layout: paint near TerraForge (x high, z low) shows at row 0, column 0.
        let mut corner = PaintLayers::new(33, 33, default_layers());
        corner.paint(
            &PaintBrush {
                radius: 3.0,
                ..brush
            },
            Vec2::new(32.0, 0.0),
            1.0,
            1.0,
        );
        let corner_maps = corner.alphamaps(32);
        assert!(corner_maps[2][0] > 200, "row 0, column 0 is x high, z = 0");
        assert_eq!(corner_maps[2][31], 0, "row 0, last column is x = 0");
        assert_eq!(corner_maps[2][31 * 32], 0, "last row is z high");
        let images = paint.splat_images(32);
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].len(), 32 * 32 * 4);
        assert_eq!(images[0][(16 * 32 + 16) * 4 + 2], maps[2][16 * 32 + 16]);
    }

    #[test]
    fn layers_rebuild_from_their_parts() {
        let hm = Heightmap::flat(9, 7, 1.0);
        let mut paint = PaintLayers::for_heightmap(&hm);
        paint.paint(&PaintBrush::default(), Vec2::new(4.0, 3.0), 1.0, 1.0);
        paint.layer_mut(1).name = "Mud".into();
        let weights: Vec<Vec<u16>> = (0..paint.layers().len())
            .map(|i| paint.layer_weights(i).to_vec())
            .collect();
        let back = PaintLayers::from_parts(9, 7, paint.layers().to_vec(), weights.clone()).unwrap();
        assert_eq!(back, paint);
        // Wrong sizes are refused.
        assert!(PaintLayers::from_parts(9, 8, paint.layers().to_vec(), weights).is_none());
        assert!(PaintLayers::from_parts(2, 2, Vec::new(), Vec::new()).is_none());
        // Weights that do not add up are topped up with the first layer.
        let fixed = PaintLayers::from_parts(
            2,
            2,
            default_layers()[..2].to_vec(),
            vec![vec![0; 4], vec![100; 4]],
        )
        .unwrap();
        assert_eq!(fixed.point_weights(1, 1), vec![u16::MAX - 100, 100]);
    }

    #[test]
    fn copy_and_paste_rect_round_trip() {
        let hm = Heightmap::flat(9, 7, 1.0);
        let mut paint = PaintLayers::for_heightmap(&hm);
        paint.paint(&PaintBrush::default(), Vec2::new(4.0, 3.0), 1.0, 1.0);
        let original = paint.clone();
        let rect = (2, 1, 6, 5);
        let saved = paint.copy_rect(rect);
        assert_eq!(saved.len(), paint.layers().len());
        assert!(saved.iter().all(|l| l.len() == 25));
        paint.fill(3);
        paint.paste_rect(rect, &saved);
        for z in 1..=5 {
            for x in 2..=6 {
                assert_eq!(paint.point_weights(x, z), original.point_weights(x, z));
                let sum: u32 = paint.point_weights(x, z).iter().map(|&w| w as u32).sum();
                assert_eq!(sum, u16::MAX as u32);
            }
        }
        // Outside the rectangle the fill stays.
        assert_eq!(paint.weight(3, 0, 0), 1.0);
        let wrong = std::panic::catch_unwind(move || {
            let mut p = original;
            p.paste_rect(rect, &saved[..1]);
        });
        assert!(wrong.is_err(), "a wrong layer count must panic");
    }
}
