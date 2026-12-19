//! Paint layers: which ground material (grass, dirt, rock...) covers each
//! point of the terrain.
//!
//! Every grid point has one weight per layer, and the weights at a point
//! always add up to 1. This is the same idea as Unity's terrain "alphamap"
//! and Unreal's landscape layer weights, so the layers export cleanly.

use crate::{Falloff, Heightmap};
use tf_core::glam::Vec2;

/// Most layers a terrain can have. Four RGBA splat images hold sixteen;
/// each layer costs 2 bytes per grid point (about 32 MiB at 4097 x 4097).
pub const MAX_LAYERS: usize = 16;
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
    /// Stays the same while the layer is moved, renamed or recoloured, and
    /// is never given to another layer of the same terrain. Tools that keep
    /// a layer in mind (biome rules, saved records) should keep this, not
    /// the layer's place in the list. 0 means "not given yet":
    /// [`PaintLayers`] gives one when the layer is added.
    pub id: u32,
}

impl PaintLayer {
    pub fn new(name: impl Into<String>, color: [u8; 3]) -> Self {
        Self {
            name: name.into(),
            color,
            id: 0,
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

/// What a paint stroke does with the chosen layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaintKind {
    /// Covers the ground with the layer.
    #[default]
    Paint,
    /// Takes the layer away; the other layers fill in.
    Remove,
    /// Mixes all layers with their neighbours, so hard edges fade.
    Blend,
    /// Paints the layer in natural-looking patches, not an even circle.
    Patches,
    /// Paints the layer in small scattered spots.
    Speckles,
}

impl PaintKind {
    pub const ALL: [PaintKind; 5] = [
        Self::Paint,
        Self::Remove,
        Self::Blend,
        Self::Patches,
        Self::Speckles,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Paint => "Paint",
            Self::Remove => "Remove",
            Self::Blend => "Blend",
            Self::Patches => "Patches",
            Self::Speckles => "Speckles",
        }
    }

    /// One sentence for the hover card.
    pub fn help(self) -> &'static str {
        match self {
            Self::Paint => "Covers the ground under the circle with the chosen layer.",
            Self::Remove => "Takes the chosen layer away; the other layers fill in.",
            Self::Blend => "Mixes every layer with its neighbours, so hard edges fade.",
            Self::Patches => "Paints the chosen layer in uneven patches, like real ground.",
            Self::Speckles => "Paints the chosen layer in small scattered spots.",
        }
    }

    /// Whether the stroke uses the chosen layer (Blend works on all of them).
    pub fn uses_layer(self) -> bool {
        self != Self::Blend
    }
}

/// Where a stroke may paint. A limit that is `None` is off. Each limit
/// fades over a small margin (2 degrees, or 2% of the range in metres), so
/// the edge of the paint is soft.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PaintLimits {
    /// Only on slopes from .. to, in degrees (0 = flat, 90 = wall).
    pub slope: Option<(f32, f32)>,
    /// Only at heights from .. to, in metres.
    pub height: Option<(f32, f32)>,
}

impl PaintLimits {
    /// 0..1: how much a stroke may paint at a grid point.
    pub fn factor(&self, hm: &Heightmap, x: usize, z: usize) -> f32 {
        let mut f = 1.0;
        if let Some((lo, hi)) = self.slope {
            let slope = hm.normal(x, z).y.clamp(-1.0, 1.0).acos().to_degrees();
            f *= band(slope, lo.min(hi), lo.max(hi), 2.0);
        }
        if let Some((lo, hi)) = self.height {
            let (a, b) = (lo.min(hi), lo.max(hi));
            let margin = ((b - a) * 0.02).max(0.05);
            f *= band(hm.get(x, z), a, b, margin);
        }
        f
    }

    pub fn is_on(&self) -> bool {
        self.slope.is_some() || self.height.is_some()
    }
}

/// 1 inside `lo..=hi`, fading to 0 over `margin` outside it.
fn band(v: f32, lo: f32, hi: f32, margin: f32) -> f32 {
    smoothstep(lo - margin, lo, v) * (1.0 - smoothstep(hi, hi + margin, v))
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
    /// Do the opposite: Paint removes, Remove paints (the Shift key).
    pub erase: bool,
    pub kind: PaintKind,
    /// Patches and Speckles: size of a patch in metres.
    pub pattern_size: f32,
    /// Speckles: share of points that get a spot, 0..1.
    pub density: f32,
    /// Only paint on some slopes or heights.
    pub limits: PaintLimits,
}

impl Default for PaintBrush {
    fn default() -> Self {
        Self {
            layer: 0,
            radius: 8.0,
            strength: 2.0,
            falloff: Falloff::Smooth,
            erase: false,
            kind: PaintKind::Paint,
            pattern_size: 6.0,
            density: 0.2,
            limits: PaintLimits::default(),
        }
    }
}

impl PaintBrush {
    /// Whether this stroke takes the layer away (Remove, or Paint with Shift).
    pub fn removes(&self) -> bool {
        self.erase != (self.kind == PaintKind::Remove)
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
    /// The id the next added layer gets. Only grows, so ids are not reused.
    next_id: u32,
}

impl PaintLayers {
    /// Layers for a `width` x `depth` grid, all covered by the first layer.
    /// The layers get ids 1, 2, 3... in order.
    pub fn new(width: usize, depth: usize, mut layers: Vec<PaintLayer>) -> Self {
        assert!(!layers.is_empty() && layers.len() <= MAX_LAYERS);
        let n = width * depth;
        let mut weights = vec![vec![0u16; n]; layers.len()];
        weights[0].fill(u16::MAX);
        for (i, l) in layers.iter_mut().enumerate() {
            l.id = i as u32 + 1;
        }
        Self {
            width,
            depth,
            next_id: layers.len() as u32 + 1,
            layers,
            weights,
        }
    }

    /// Where the layer with this id is in the list now, if it still exists.
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.layers.iter().position(|l| l.id == id)
    }

    /// Give `layer` a fresh id.
    fn take_id(&mut self, layer: &mut PaintLayer) {
        layer.id = self.next_id;
        self.next_id += 1;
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
    /// The layer gets a fresh id, whatever id it had.
    pub fn add_layer(&mut self, mut layer: PaintLayer) -> Option<usize> {
        if self.layers.len() >= MAX_LAYERS {
            return None;
        }
        self.take_id(&mut layer);
        self.layers.push(layer);
        self.weights.push(vec![0; self.width * self.depth]);
        Some(self.layers.len() - 1)
    }

    /// Add an empty layer at position `at` (0 = first). Returns its index,
    /// or `None` when there are already [`MAX_LAYERS`]. The layer gets a
    /// fresh id, whatever id it had.
    pub fn insert_layer(&mut self, at: usize, mut layer: PaintLayer) -> Option<usize> {
        if self.layers.len() >= MAX_LAYERS {
            return None;
        }
        self.take_id(&mut layer);
        let at = at.min(self.layers.len());
        self.layers.insert(at, layer);
        self.weights.insert(at, vec![0; self.width * self.depth]);
        Some(at)
    }

    /// Add a copy of layer `i` (same colour, same painted places) right after
    /// it, named `name`. The copy starts empty when `with_paint` is false.
    pub fn duplicate_layer(&mut self, i: usize, name: &str, with_paint: bool) -> Option<usize> {
        if i >= self.layers.len() || self.layers.len() >= MAX_LAYERS {
            return None;
        }
        let mut copy = self.layers[i].clone();
        copy.name = name.to_owned();
        let at = self.insert_layer(i + 1, copy)?;
        if with_paint {
            // Share each point half and half, so the ground looks the same.
            for p in 0..self.width * self.depth {
                let w = self.weights[i][p];
                self.weights[i][p] = w - w / 2;
                self.weights[at][p] = w / 2;
            }
        }
        Some(at)
    }

    /// Remove a layer. Where it was painted, the first remaining layer takes
    /// its place. The last layer cannot be removed.
    pub fn remove_layer(&mut self, i: usize) -> bool {
        let into = if i == 0 { 1 } else { 0 };
        self.remove_layer_into(i, into)
    }

    /// Remove layer `i`; layer `into` (an index before the removal) takes
    /// over where it was painted. The last layer cannot be removed.
    pub fn remove_layer_into(&mut self, i: usize, into: usize) -> bool {
        let n = self.layers.len();
        if n <= 1 || i >= n || into >= n || into == i {
            return false;
        }
        let gone = std::mem::take(&mut self.weights[i]);
        for (w, g) in self.weights[into].iter_mut().zip(gone) {
            *w = w.saturating_add(g);
        }
        self.layers.remove(i);
        self.weights.remove(i);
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
    ///
    /// The layers keep their ids. If any id is 0 or used twice (a file
    /// saved before layers had ids), every layer gets a new one, 1, 2, 3...
    pub fn from_parts(
        width: usize,
        depth: usize,
        mut layers: Vec<PaintLayer>,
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
        let mut seen = std::collections::HashSet::new();
        if !layers.iter().all(|l| l.id != 0 && seen.insert(l.id)) {
            for (i, l) in layers.iter_mut().enumerate() {
                l.id = i as u32 + 1;
            }
        }
        let next_id = layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        let mut p = Self {
            width,
            depth,
            layers,
            weights,
            next_id,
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

    /// Move layer `from` to position `to`. Painted places move with it.
    pub fn move_layer(&mut self, from: usize, to: usize) -> bool {
        let n = self.layers.len();
        if from >= n || to >= n || from == to {
            return false;
        }
        let layer = self.layers.remove(from);
        self.layers.insert(to, layer);
        let w = self.weights.remove(from);
        self.weights.insert(to, w);
        true
    }

    /// Share of the terrain a layer covers, 0..1.
    pub fn coverage(&self, layer: usize) -> f32 {
        let Some(w) = self.weights.get(layer) else {
            return 0.0;
        };
        let total: f64 = w.iter().map(|&v| v as f64).sum();
        (total / (FULL as f64 * w.len().max(1) as f64)) as f32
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

    /// Paint for one frame of a stroke, with no slope or height limits.
    /// `spacing` is the heightmap's spacing. Returns the changed grid area
    /// `(x0, z0, x1, z1)`, or `None` if nothing changed.
    pub fn paint(
        &mut self,
        brush: &PaintBrush,
        center: Vec2,
        dt: f32,
        spacing: f32,
    ) -> Option<(usize, usize, usize, usize)> {
        let mut b = *brush;
        b.limits = PaintLimits::default();
        self.paint_on(&b, None, center, dt, spacing)
    }

    /// Paint for one frame of a stroke. `hm` is needed for the brush's
    /// slope and height limits; without it the limits are ignored.
    pub fn paint_on(
        &mut self,
        brush: &PaintBrush,
        hm: Option<&Heightmap>,
        center: Vec2,
        dt: f32,
        spacing: f32,
    ) -> Option<(usize, usize, usize, usize)> {
        if brush.layer >= self.layers.len() || brush.radius <= 0.0 || dt <= 0.0 {
            return None;
        }
        let hm = hm.filter(|h| self.fits(h));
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
        // Blend reads the weights as they were before this frame.
        let before = (brush.kind == PaintKind::Blend).then(|| self.weights.clone());
        // Speckles change place as the brush moves.
        let speckle_seed = center.x.to_bits() ^ center.y.to_bits().rotate_left(16);
        let size = brush.pattern_size.max(0.5);
        let mut changed = false;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let p = Vec2::new(x as f32, z as f32) * spacing;
                let mut w = brush.falloff.weight(p.distance(center) / brush.radius);
                if w > 0.0
                    && let Some(hm) = hm
                {
                    w *= brush.limits.factor(hm, x, z);
                }
                match brush.kind {
                    PaintKind::Patches => {
                        w *= smoothstep(0.42, 0.58, value_noise(p / size, 7));
                    }
                    PaintKind::Speckles => {
                        let spot = noise_hash(x as i32, z as i32, speckle_seed);
                        if spot > brush.density.clamp(0.0, 1.0) {
                            w = 0.0;
                        }
                    }
                    _ => {}
                }
                if w <= 0.0 {
                    continue;
                }
                let amount = (brush.strength * w * dt).min(1.0);
                let i = z * self.width + x;
                changed |= match &before {
                    Some(old) => self.blend_with_neighbours(old, x, z, amount),
                    None => self.blend_point(i, brush.layer, amount, brush.removes()),
                };
            }
        }
        changed.then_some((x0, z0, x1, z1))
    }

    /// Move point (x, z) toward the average of itself and its 8 neighbours,
    /// read from `old`.
    fn blend_with_neighbours(&mut self, old: &[Vec<u16>], x: usize, z: usize, amount: f32) -> bool {
        let mut avg = vec![0.0f32; old.len()];
        let mut n = 0.0;
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.depth as i32 {
                    continue;
                }
                let j = nz as usize * self.width + nx as usize;
                for (a, w) in avg.iter_mut().zip(old) {
                    *a += w[j] as f32;
                }
                n += 1.0;
            }
        }
        let target: Vec<u16> = avg.iter().map(|a| (a / n).round() as u16).collect();
        self.blend_point_toward(x, z, &target, amount)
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

/// 0..1 hash of a grid cell.
fn noise_hash(x: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (z as u32).wrapping_mul(0x1656_67b1) ^ seed;
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h & 0x00ff_ffff) as f32 / 0x00ff_ffff as f32
}

/// Smooth 0..1 noise, two octaves, one cell per unit of `p`.
fn value_noise(p: Vec2, seed: u32) -> f32 {
    let one = |p: Vec2, seed: u32| {
        let (fx, fz) = (p.x.floor(), p.y.floor());
        let (tx, tz) = (p.x - fx, p.y - fz);
        let (ix, iz) = (fx as i32, fz as i32);
        let (sx, sz) = (tx * tx * (3.0 - 2.0 * tx), tz * tz * (3.0 - 2.0 * tz));
        let a = noise_hash(ix, iz, seed);
        let b = noise_hash(ix + 1, iz, seed);
        let c = noise_hash(ix, iz + 1, seed);
        let d = noise_hash(ix + 1, iz + 1, seed);
        let top = a + (b - a) * sx;
        let bottom = c + (d - c) * sx;
        top + (bottom - top) * sz
    };
    (one(p, seed) * 2.0 + one(p * 2.3, seed ^ 0x9e37)) / 3.0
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
            ..Default::default()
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
            ..Default::default()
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
            ..Default::default()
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
        for _ in 0..MAX_LAYERS {
            p.add_layer(PaintLayer::new("x", [0, 0, 0]));
        }
        assert_eq!(p.layers().len(), MAX_LAYERS);
        assert_eq!(p.splat_count(), 4, "sixteen layers fill four splat images");
        assert!(sums_are_full(&p));
    }

    #[test]
    fn layer_ids_stay_put_and_are_never_reused() {
        let mut p = PaintLayers::new(3, 3, default_layers());
        let ids: Vec<u32> = p.layers().iter().map(|l| l.id).collect();
        assert_eq!(ids, [1, 2, 3, 4]);
        // Moving keeps every id with its layer.
        let rock = p.layers()[2].id;
        assert!(p.move_layer(2, 0));
        assert_eq!(p.index_of(rock), Some(0));
        assert_eq!(p.layers()[0].name, "Rock");
        // New, inserted and copied layers get new ids, even after a removal.
        let sand = p.layers()[3].id;
        assert!(p.remove_layer(3));
        assert_eq!(p.index_of(sand), None);
        let snow = p.add_layer(PaintLayer::new("Snow", [9, 9, 9])).unwrap();
        let moss = p
            .insert_layer(1, PaintLayer::new("Moss", [1, 1, 1]))
            .unwrap();
        let copy = p.duplicate_layer(0, "Rock 2", false).unwrap();
        let mut all: Vec<u32> = p.layers().iter().map(|l| l.id).collect();
        assert!(
            !all.contains(&sand),
            "a removed layer's id is not given again"
        );
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), p.layers().len(), "ids are unique");
        let _ = (snow, moss, copy);
        // A layer handed in with an id of its own still gets a fresh one.
        let mut taken = PaintLayer::new("Clash", [0, 0, 0]);
        taken.id = rock;
        let at = p.add_layer(taken).unwrap();
        assert_ne!(p.layers()[at].id, rock);
        assert_eq!(p.index_of(rock), Some(0));
    }

    #[test]
    fn saved_ids_come_back_and_old_files_get_new_ones() {
        let mut p = PaintLayers::new(3, 3, default_layers());
        p.move_layer(3, 0);
        p.add_layer(PaintLayer::new("Snow", [9, 9, 9]));
        let weights: Vec<Vec<u16>> = (0..p.layers().len())
            .map(|i| p.layer_weights(i).to_vec())
            .collect();
        let back = PaintLayers::from_parts(3, 3, p.layers().to_vec(), weights.clone()).unwrap();
        assert_eq!(back, p, "ids and the next id come back");
        // Next new layer after loading does not reuse an id.
        let mut back = back;
        let i = back.add_layer(PaintLayer::new("Mud", [5, 5, 5])).unwrap();
        assert_eq!(back.layers()[i].id, 6);
        // A file from before ids: every layer has id 0.
        let old: Vec<PaintLayer> = p
            .layers()
            .iter()
            .map(|l| PaintLayer::new(l.name.clone(), l.color))
            .collect();
        let back = PaintLayers::from_parts(3, 3, old, weights).unwrap();
        let ids: Vec<u32> = back.layers().iter().map(|l| l.id).collect();
        assert_eq!(ids, [1, 2, 3, 4, 5]);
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
            ..Default::default()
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
            ..Default::default()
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
    fn every_brush_type_keeps_weights_whole() {
        let hm = Heightmap::flat(41, 41, 1.0);
        for kind in PaintKind::ALL {
            let mut p = PaintLayers::for_heightmap(&hm);
            let brush = PaintBrush {
                layer: 2,
                kind,
                radius: 10.0,
                strength: 5.0,
                ..Default::default()
            };
            // Paint rock first so Remove and Blend have something to work on.
            let rock = PaintBrush {
                kind: PaintKind::Paint,
                falloff: Falloff::Hard,
                ..brush
            };
            p.paint(&rock, Vec2::new(20.0, 20.0), 1.0, 1.0);
            for step in 0..10 {
                p.paint_on(
                    &brush,
                    Some(&hm),
                    Vec2::new(15.0 + step as f32, 20.0),
                    0.1,
                    1.0,
                );
            }
            assert!(sums_are_full(&p), "{kind:?}");
        }
    }

    #[test]
    fn remove_and_shift_are_opposites() {
        let hm = Heightmap::flat(21, 21, 1.0);
        let mut p = PaintLayers::for_heightmap(&hm);
        let paint = PaintBrush {
            layer: 1,
            falloff: Falloff::Hard,
            ..Default::default()
        };
        p.paint(&paint, Vec2::new(10.0, 10.0), 1.0, 1.0);
        let covered = p.weight(1, 10, 10);
        assert!(covered > 0.8);
        let remove = PaintBrush {
            kind: PaintKind::Remove,
            ..paint
        };
        assert!(remove.removes());
        assert!(
            !PaintBrush {
                erase: true,
                ..remove
            }
            .removes()
        );
        p.paint(&remove, Vec2::new(10.0, 10.0), 1.0, 1.0);
        assert!(p.weight(1, 10, 10) < covered * 0.5);
    }

    #[test]
    fn blend_softens_a_hard_edge() {
        let hm = Heightmap::flat(21, 21, 1.0);
        let mut p = PaintLayers::for_heightmap(&hm);
        let hard = PaintBrush {
            layer: 1,
            falloff: Falloff::Hard,
            radius: 4.0,
            strength: 50.0,
            ..Default::default()
        };
        p.paint(&hard, Vec2::new(10.0, 10.0), 1.0, 1.0);
        let edge = |p: &PaintLayers| {
            (0..20)
                .map(|x| (p.weight(1, x, 10) - p.weight(1, x + 1, 10)).abs())
                .fold(0.0f32, f32::max)
        };
        let before = edge(&p);
        let blend = PaintBrush {
            kind: PaintKind::Blend,
            radius: 8.0,
            strength: 5.0,
            ..hard
        };
        p.paint(&blend, Vec2::new(10.0, 10.0), 0.2, 1.0);
        assert!(edge(&p) < before, "edge {} -> {}", before, edge(&p));
        assert!(sums_are_full(&p));
    }

    #[test]
    fn patches_and_speckles_leave_gaps() {
        let hm = Heightmap::flat(65, 65, 1.0);
        for kind in [PaintKind::Patches, PaintKind::Speckles] {
            let mut p = PaintLayers::for_heightmap(&hm);
            let brush = PaintBrush {
                layer: 1,
                kind,
                radius: 30.0,
                strength: 50.0,
                falloff: Falloff::Hard,
                ..Default::default()
            };
            p.paint(&brush, Vec2::new(32.0, 32.0), 1.0, 1.0);
            let (mut on, mut off) = (0, 0);
            for z in 10..55 {
                for x in 10..55 {
                    if p.weight(1, x, z) > 0.5 {
                        on += 1
                    } else {
                        off += 1
                    }
                }
            }
            assert!(on > 50 && off > 50, "{kind:?}: {on} painted, {off} not");
        }
    }

    #[test]
    fn slope_and_height_limits_hold() {
        // A ramp: flat for x < 20, then 45 degrees up.
        let mut hm = Heightmap::flat(41, 11, 1.0);
        for z in 0..11 {
            for x in 20..41 {
                hm.set(x, z, (x - 20) as f32);
            }
        }
        let mut p = PaintLayers::for_heightmap(&hm);
        let brush = PaintBrush {
            layer: 2,
            radius: 40.0,
            strength: 50.0,
            falloff: Falloff::Hard,
            limits: PaintLimits {
                slope: Some((30.0, 60.0)),
                height: None,
            },
            ..Default::default()
        };
        p.paint_on(&brush, Some(&hm), Vec2::new(20.0, 5.0), 1.0, 1.0);
        assert!(p.weight(2, 30, 5) > 0.9, "steep part painted");
        assert!(p.weight(2, 5, 5) < 0.01, "flat part left alone");
        // Plain paint() ignores limits.
        let mut q = PaintLayers::for_heightmap(&hm);
        q.paint(&brush, Vec2::new(20.0, 5.0), 1.0, 1.0);
        assert!(q.weight(2, 5, 5) > 0.9);
        // Height limit: only above 10 m.
        let mut r = PaintLayers::for_heightmap(&hm);
        let high = PaintBrush {
            limits: PaintLimits {
                slope: None,
                height: Some((10.0, 100.0)),
            },
            ..brush
        };
        r.paint_on(&high, Some(&hm), Vec2::new(20.0, 5.0), 1.0, 1.0);
        assert!(r.weight(2, 35, 5) > 0.9);
        assert!(r.weight(2, 25, 5) < 0.01);
    }

    #[test]
    fn layers_can_be_inserted_moved_copied_and_removed_into_another() {
        let hm = Heightmap::flat(11, 11, 1.0);
        let mut p = PaintLayers::for_heightmap(&hm);
        p.fill(2); // all rock
        assert_eq!(
            p.insert_layer(1, PaintLayer::new("Moss", [1, 2, 3])),
            Some(1)
        );
        assert_eq!(p.layers()[1].name, "Moss");
        assert_eq!(p.layers()[3].name, "Rock");
        assert!((p.coverage(3) - 1.0).abs() < 1e-4);
        assert!(p.move_layer(3, 0));
        assert_eq!(p.layers()[0].name, "Rock");
        assert!(
            (p.coverage(0) - 1.0).abs() < 1e-4,
            "paint moves with the layer"
        );
        let copy = p.duplicate_layer(0, "Rock 2", true).unwrap();
        assert_eq!(copy, 1);
        assert!((p.coverage(0) - 0.5).abs() < 0.01 && (p.coverage(1) - 0.5).abs() < 0.01);
        assert_eq!(
            p.color(5, 5),
            PaintLayers::for_heightmap(&hm).layers()[2]
                .color
                .map(srgb_to_linear)
        );
        // Remove "Rock 2" into "Sand": Sand gets its half.
        let sand = p.layers().iter().position(|l| l.name == "Sand").unwrap();
        assert!(p.remove_layer_into(1, sand));
        let sand = p.layers().iter().position(|l| l.name == "Sand").unwrap();
        assert!((p.coverage(sand) - 0.5).abs() < 0.01);
        assert!(sums_are_full(&p));
        assert!(!p.remove_layer_into(0, 0), "cannot remove into itself");
        while p.layers().len() < MAX_LAYERS {
            p.insert_layer(0, PaintLayer::new("x", [0, 0, 0])).unwrap();
        }
        assert!(p.insert_layer(0, PaintLayer::new("y", [0, 0, 0])).is_none());
        assert!(p.duplicate_layer(0, "z", false).is_none());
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
