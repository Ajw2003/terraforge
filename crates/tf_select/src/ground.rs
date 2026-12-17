//! Selected areas of terrain, and copying and pasting their heights.

use std::collections::VecDeque;
use tf_core::glam::Vec2;
use tf_terrain::{Heightmap, PaintLayers};

/// A line on the ground, in world x, z.
pub type Segment = [Vec2; 2];

/// Terrain points that are selected. Stored as a box of grid points
/// (`x0`, `z0`, `width`, `depth`) and a yes/no for each point in the box.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundArea {
    pub x0: usize,
    pub z0: usize,
    pub width: usize,
    pub depth: usize,
    /// Metres between grid points, as on the terrain it was picked from.
    pub spacing: f32,
    mask: Vec<bool>,
}

impl GroundArea {
    /// Every point in a box.
    pub fn rect(x0: usize, z0: usize, width: usize, depth: usize, spacing: f32) -> Self {
        Self {
            x0,
            z0,
            width,
            depth,
            spacing,
            mask: vec![true; width * depth],
        }
    }

    /// The smallest area holding these grid points. None if there are none.
    pub fn from_points(
        points: impl IntoIterator<Item = (usize, usize)>,
        spacing: f32,
    ) -> Option<Self> {
        let points: Vec<_> = points.into_iter().collect();
        let (mut lx, mut lz, mut hx, mut hz) = (usize::MAX, usize::MAX, 0, 0);
        for &(x, z) in &points {
            lx = lx.min(x);
            lz = lz.min(z);
            hx = hx.max(x);
            hz = hz.max(z);
        }
        if points.is_empty() {
            return None;
        }
        let (width, depth) = (hx - lx + 1, hz - lz + 1);
        let mut mask = vec![false; width * depth];
        for (x, z) in points {
            mask[(z - lz) * width + (x - lx)] = true;
        }
        Some(Self {
            x0: lx,
            z0: lz,
            width,
            depth,
            spacing,
            mask,
        })
    }

    /// Is the terrain grid point (x, z) selected?
    pub fn contains(&self, x: usize, z: usize) -> bool {
        x >= self.x0
            && z >= self.z0
            && x < self.x0 + self.width
            && z < self.z0 + self.depth
            && self.mask[(z - self.z0) * self.width + (x - self.x0)]
    }

    /// Selected terrain grid points.
    pub fn points(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..self.depth).flat_map(move |j| {
            (0..self.width)
                .filter(move |&i| self.mask[j * self.width + i])
                .map(move |i| (self.x0 + i, self.z0 + j))
        })
    }

    pub fn point_count(&self) -> usize {
        self.mask.iter().filter(|&&m| m).count()
    }

    /// Width and length of the box around the area, in metres.
    pub fn size_m(&self) -> Vec2 {
        Vec2::new((self.width - 1) as f32, (self.depth - 1) as f32) * self.spacing
    }

    /// Middle of the box around the area, in world x, z.
    pub fn centre(&self) -> Vec2 {
        Vec2::new(
            self.x0 as f32 + (self.width - 1) as f32 * 0.5,
            self.z0 as f32 + (self.depth - 1) as f32 * 0.5,
        ) * self.spacing
    }

    /// "a ground area of 34 x 20 m".
    pub fn describe(&self) -> String {
        let s = self.size_m();
        format!("a ground area of {:.0} x {:.0} m", s.x, s.y)
    }

    /// Both areas together.
    pub fn union(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (Some(a), Some(b)) => {
                let spacing = a.spacing;
                Self::from_points(a.points().chain(b.points()), spacing)
            }
            (a, b) => a.or(b),
        }
    }

    /// This area without the points in `other`. None if nothing is left.
    pub fn minus(&self, other: &Self) -> Option<Self> {
        Self::from_points(
            self.points().filter(|&(x, z)| !other.contains(x, z)),
            self.spacing,
        )
    }

    /// The border of the area as lines on the ground (world x, z). Each
    /// point owns the square of ground around it, half a spacing each way.
    pub fn outline(&self) -> Vec<Segment> {
        let s = self.spacing;
        let at = |i: f32, j: f32| Vec2::new((self.x0 as f32 + i) * s, (self.z0 as f32 + j) * s);
        let inside = |i: isize, j: isize| {
            i >= 0
                && j >= 0
                && (i as usize) < self.width
                && (j as usize) < self.depth
                && self.mask[j as usize * self.width + i as usize]
        };
        let mut out = Vec::new();
        for j in 0..self.depth as isize {
            for i in 0..self.width as isize {
                if !inside(i, j) {
                    continue;
                }
                let (x, z) = (i as f32, j as f32);
                let (l, r, d, u) = (x - 0.5, x + 0.5, z - 0.5, z + 0.5);
                if !inside(i - 1, j) {
                    out.push([at(l, d), at(l, u)]);
                }
                if !inside(i + 1, j) {
                    out.push([at(r, d), at(r, u)]);
                }
                if !inside(i, j - 1) {
                    out.push([at(l, d), at(r, d)]);
                }
                if !inside(i, j + 1) {
                    out.push([at(l, u), at(r, u)]);
                }
            }
        }
        out
    }

    /// Is local box point (i, j) on the border: selected, with a 4-neighbour
    /// that is not?
    fn is_edge(&self, i: usize, j: usize) -> bool {
        let w = self.width;
        self.mask[j * w + i]
            && (i == 0
                || j == 0
                || i + 1 == w
                || j + 1 == self.depth
                || !self.mask[j * w + i - 1]
                || !self.mask[j * w + i + 1]
                || !self.mask[(j - 1) * w + i]
                || !self.mask[(j + 1) * w + i])
    }

    /// For each local point: how many steps (counting diagonals) to the
    /// nearest point outside the area. Border points get 1.
    fn steps_to_outside(&self) -> Vec<u32> {
        let (w, d) = (self.width, self.depth);
        let mut dist = vec![u32::MAX; w * d];
        let mut queue = VecDeque::new();
        for j in 0..d {
            for i in 0..w {
                let k = j * w + i;
                if !self.mask[k] {
                    dist[k] = 0;
                    queue.push_back((i, j));
                } else if i == 0 || j == 0 || i + 1 == w || j + 1 == d {
                    dist[k] = 1; // next to the outside of the box
                    queue.push_back((i, j));
                }
            }
        }
        while let Some((i, j)) = queue.pop_front() {
            let next = dist[j * w + i] + 1;
            for (di, dj) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (ni, nj) = (i as isize + di, j as isize + dj);
                if ni < 0 || nj < 0 || ni as usize >= w || nj as usize >= d {
                    continue;
                }
                let k = nj as usize * w + ni as usize;
                if dist[k] > next {
                    dist[k] = next;
                    queue.push_back((ni as usize, nj as usize));
                }
            }
        }
        dist
    }
}

/// How pasted ground heights are set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PasteHeights {
    /// Keep the shape, moved up or down so its edge meets the ground there.
    #[default]
    MatchGround,
    /// Use the heights exactly as they were copied.
    KeepCopied,
}

impl PasteHeights {
    pub const ALL: [PasteHeights; 2] = [PasteHeights::MatchGround, PasteHeights::KeepCopied];

    pub fn label(self) -> &'static str {
        match self {
            PasteHeights::MatchGround => "Match the ground there",
            PasteHeights::KeepCopied => "Keep the copied heights",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            PasteHeights::MatchGround => {
                "Keeps the copied shape, raised or lowered so its edge meets the ground where you paste."
            }
            PasteHeights::KeepCopied => {
                "Puts back the exact heights that were copied, even if that makes a step."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PasteOptions {
    pub heights: PasteHeights,
    /// Metres in from the edge over which pasted ground fades into the old ground.
    pub soft_edge_m: f32,
}

impl Default for PasteOptions {
    fn default() -> Self {
        Self {
            heights: PasteHeights::MatchGround,
            soft_edge_m: 3.0,
        }
    }
}

/// Copied terrain heights.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundCopy {
    /// The copied points; `x0` and `z0` are where they came from.
    pub area: GroundArea,
    /// One height per point in the area's box (0 where not selected).
    heights: Vec<f32>,
    /// Average height along the border of the copy.
    edge_height: f32,
    /// The ground paint, when it was copied too.
    paint: Option<GroundPaint>,
}

/// Paint copied with ground: the layer names, and every layer's weight at
/// each point of the copy's box (empty where not selected).
#[derive(Clone, Debug, PartialEq)]
struct GroundPaint {
    names: Vec<String>,
    weights: Vec<Vec<u16>>,
}

/// Where a ground copy lands on a terrain: grid origin of the copy's box.
struct Placement {
    ox: i64,
    oz: i64,
    /// Terrain grid points across and along the copy.
    span_x: i64,
    span_z: i64,
    /// Terrain spacing / copy spacing.
    scale: f32,
}

impl GroundCopy {
    pub fn copy(terrain: &Heightmap, area: &GroundArea) -> Self {
        let mut heights = vec![0.0; area.width * area.depth];
        let (mut edge_sum, mut edge_n) = (0.0, 0.0);
        for j in 0..area.depth {
            for i in 0..area.width {
                let (x, z) = (area.x0 + i, area.z0 + j);
                if area.mask[j * area.width + i] && x < terrain.width() && z < terrain.depth() {
                    let h = terrain.get(x, z);
                    heights[j * area.width + i] = h;
                    if area.is_edge(i, j) {
                        edge_sum += h;
                        edge_n += 1.0;
                    }
                }
            }
        }
        Self {
            area: area.clone(),
            heights,
            edge_height: if edge_n > 0.0 { edge_sum / edge_n } else { 0.0 },
            paint: None,
        }
    }

    /// Also copy the ground paint of the copied points.
    pub fn with_paint(mut self, paint: &PaintLayers) -> Self {
        let a = &self.area;
        let mut weights = vec![Vec::new(); a.width * a.depth];
        for j in 0..a.depth {
            for i in 0..a.width {
                let (x, z) = (a.x0 + i, a.z0 + j);
                if a.mask[j * a.width + i] && x < paint.width() && z < paint.depth() {
                    weights[j * a.width + i] = paint.point_weights(x, z);
                }
            }
        }
        self.paint = Some(GroundPaint {
            names: paint.layers().iter().map(|l| l.name.clone()).collect(),
            weights,
        });
        self
    }

    /// Whether the ground paint was copied too.
    pub fn has_paint(&self) -> bool {
        self.paint.is_some()
    }

    /// How much of the copy each point of its box gets: 1 inside, fading
    /// to 0 across the soft edge.
    fn edge_weights(&self, opts: PasteOptions) -> Vec<f32> {
        let soft_steps = opts.soft_edge_m / self.area.spacing;
        self.area
            .steps_to_outside()
            .into_iter()
            .map(|s| {
                if soft_steps <= 0.0 {
                    1.0
                } else {
                    (s as f32 / soft_steps).min(1.0)
                }
            })
            .collect()
    }

    fn placement(&self, terrain_spacing: f32, centre: Vec2) -> Placement {
        let a = &self.area;
        let scale = terrain_spacing / a.spacing;
        let span_x = ((a.width - 1) as f32 / scale).round() as i64;
        let span_z = ((a.depth - 1) as f32 / scale).round() as i64;
        Placement {
            ox: (centre.x / terrain_spacing - span_x as f32 * 0.5).round() as i64,
            oz: (centre.y / terrain_spacing - span_z as f32 * 0.5).round() as i64,
            span_x,
            span_z,
            scale,
        }
    }

    /// For each terrain point the copy would cover: terrain x, z and the
    /// copy's local point.
    fn covered(
        &self,
        terrain_spacing: f32,
        centre: Vec2,
    ) -> impl Iterator<Item = (i64, i64, usize, usize)> + '_ {
        let p = self.placement(terrain_spacing, centre);
        let a = &self.area;
        (0..=p.span_z).flat_map(move |tj| {
            (0..=p.span_x).filter_map(move |ti| {
                let i = ((ti as f32 * p.scale).round() as usize).min(a.width - 1);
                let j = ((tj as f32 * p.scale).round() as usize).min(a.depth - 1);
                a.mask[j * a.width + i].then_some((p.ox + ti, p.oz + tj, i, j))
            })
        })
    }

    /// The border of the copy if it were pasted with its middle at `centre`.
    pub fn outline_at(&self, terrain_spacing: f32, centre: Vec2) -> Vec<Segment> {
        let p = self.placement(terrain_spacing, centre);
        let local = GroundArea {
            x0: 0,
            z0: 0,
            ..self.area.clone()
        };
        let shift = Vec2::new(p.ox as f32, p.oz as f32) * terrain_spacing;
        local
            .outline()
            .into_iter()
            .map(|[a, b]| [a + shift, b + shift])
            .collect()
    }

    /// World x, z of every terrain point the copy would cover with its
    /// middle at `centre`, including any past the edge of the terrain.
    pub fn points_at(&self, terrain_spacing: f32, centre: Vec2) -> Vec<Vec2> {
        self.covered(terrain_spacing, centre)
            .map(|(x, z, _, _)| Vec2::new(x as f32, z as f32) * terrain_spacing)
            .collect()
    }

    /// Paste with the copy's middle at world `centre`. Returns the terrain
    /// points it changed, and how many points fell outside the terrain.
    pub fn paste(
        &self,
        terrain: &mut Heightmap,
        centre: Vec2,
        opts: PasteOptions,
    ) -> (Option<GroundArea>, usize) {
        let (ts, tw, td) = (terrain.spacing(), terrain.width(), terrain.depth());
        let inside = |x: i64, z: i64| {
            (x >= 0 && z >= 0 && (x as usize) < tw && (z as usize) < td)
                .then_some((x as usize, z as usize))
        };
        let offset = match opts.heights {
            PasteHeights::KeepCopied => 0.0,
            PasteHeights::MatchGround => {
                let (mut sum, mut n) = (0.0, 0.0);
                for (x, z, i, j) in self.covered(ts, centre) {
                    if self.area.is_edge(i, j)
                        && let Some((x, z)) = inside(x, z)
                    {
                        sum += terrain.get(x, z);
                        n += 1.0;
                    }
                }
                if n > 0.0 {
                    sum / n - self.edge_height
                } else {
                    0.0
                }
            }
        };
        let weights = self.edge_weights(opts);
        let mut changed = Vec::new();
        let mut outside = 0;
        let covered: Vec<_> = self.covered(ts, centre).collect();
        for (x, z, i, j) in covered {
            let Some((x, z)) = inside(x, z) else {
                outside += 1;
                continue;
            };
            let k = j * self.area.width + i;
            let weight = weights[k];
            let old = terrain.get(x, z);
            terrain.set(x, z, old + (self.heights[k] + offset - old) * weight);
            changed.push((x, z));
        }
        (GroundArea::from_points(changed, ts), outside)
    }

    /// Paint the ground where [`paste`](Self::paste) puts heights, with the
    /// same middle and soft edge. A copied layer goes to the layer of the
    /// same name; one the terrain does not have goes to its first layer.
    /// Does nothing if the paint was not copied. Returns whether anything changed.
    pub fn paste_paint(
        &self,
        paint: &mut PaintLayers,
        terrain_spacing: f32,
        centre: Vec2,
        opts: PasteOptions,
    ) -> bool {
        let Some(copied) = &self.paint else {
            return false;
        };
        let to_layer: Vec<usize> = copied
            .names
            .iter()
            .map(|n| {
                paint
                    .layers()
                    .iter()
                    .position(|l| &l.name == n)
                    .unwrap_or(0)
            })
            .collect();
        let weights = self.edge_weights(opts);
        let (pw, pd) = (paint.width() as i64, paint.depth() as i64);
        let mut changed = false;
        let covered: Vec<_> = self.covered(terrain_spacing, centre).collect();
        for (x, z, i, j) in covered {
            if x < 0 || z < 0 || x >= pw || z >= pd {
                continue;
            }
            let k = j * self.area.width + i;
            let from = &copied.weights[k];
            if from.is_empty() {
                continue;
            }
            let mut target = vec![0u16; paint.layers().len()];
            for (l, &w) in from.iter().enumerate() {
                let t = &mut target[to_layer[l]];
                *t = t.saturating_add(w);
            }
            changed |= paint.blend_point_toward(x as usize, z as usize, &target, weights[k]);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slope() -> Heightmap {
        let mut hm = Heightmap::flat(20, 20, 1.0);
        for z in 0..20 {
            for x in 0..20 {
                hm.set(x, z, x as f32);
            }
        }
        hm
    }

    #[test]
    fn union_and_minus() {
        let a = GroundArea::rect(0, 0, 3, 3, 1.0);
        let b = GroundArea::rect(2, 2, 3, 3, 1.0);
        let u = GroundArea::union(Some(a.clone()), Some(b.clone())).unwrap();
        assert_eq!(u.point_count(), 9 + 9 - 1);
        assert_eq!((u.width, u.depth), (5, 5));
        let m = u.minus(&b).unwrap();
        assert_eq!(m.point_count(), 8);
        assert!(!m.contains(2, 2));
        assert!(a.minus(&a).is_none());
    }

    #[test]
    fn outline_of_a_box_is_its_rim() {
        let a = GroundArea::rect(1, 1, 3, 2, 2.0);
        let segs = a.outline();
        // 3 + 3 along x, 2 + 2 along z.
        assert_eq!(segs.len(), 10);
        let len: f32 = segs.iter().map(|[p, q]| p.distance(*q)).sum();
        assert!((len - 2.0 * (3.0 + 2.0) * 2.0).abs() < 1e-4);
    }

    #[test]
    fn keep_copied_puts_back_exact_heights() {
        let mut hm = slope();
        let area = GroundArea::rect(2, 2, 3, 3, 1.0);
        let copy = GroundCopy::copy(&hm, &area);
        let opts = PasteOptions {
            heights: PasteHeights::KeepCopied,
            soft_edge_m: 0.0,
        };
        let (pasted, outside) = copy.paste(&mut hm, Vec2::new(13.0, 13.0), opts);
        assert_eq!(outside, 0);
        let pasted = pasted.unwrap();
        assert_eq!((pasted.x0, pasted.z0, pasted.point_count()), (12, 12, 9));
        assert_eq!(hm.get(12, 12), 2.0);
        assert_eq!(hm.get(14, 14), 4.0);
        assert_eq!(hm.get(15, 14), 15.0, "points outside the paste stay");
    }

    #[test]
    fn match_ground_lifts_shape_to_meet_edge() {
        let mut hm = Heightmap::flat(30, 30, 1.0);
        hm.set(5, 5, 4.0); // a bump in the middle of a 5 x 5 copy
        let copy = GroundCopy::copy(&hm, &GroundArea::rect(3, 3, 5, 5, 1.0));
        for z in 15..30 {
            for x in 15..30 {
                hm.set(x, z, 10.0);
            }
        }
        let opts = PasteOptions {
            heights: PasteHeights::MatchGround,
            soft_edge_m: 0.0,
        };
        copy.paste(&mut hm, Vec2::new(22.0, 22.0), opts);
        assert_eq!(
            hm.get(22, 22),
            14.0,
            "bump keeps its 4 m on the 10 m ground"
        );
        assert_eq!(hm.get(20, 20), 10.0);
    }

    #[test]
    fn soft_edge_blends_border() {
        let mut hm = Heightmap::flat(30, 30, 1.0);
        let mut src = hm.clone();
        for z in 0..9 {
            for x in 0..9 {
                src.set(x, z, 8.0);
            }
        }
        let copy = GroundCopy::copy(&src, &GroundArea::rect(0, 0, 9, 9, 1.0));
        let opts = PasteOptions {
            heights: PasteHeights::KeepCopied,
            soft_edge_m: 4.0,
        };
        copy.paste(&mut hm, Vec2::new(14.0, 14.0), opts);
        assert_eq!(hm.get(10, 14), 2.0, "edge point a quarter of the way up");
        assert_eq!(hm.get(14, 14), 8.0, "middle fully pasted");
    }

    #[test]
    fn paste_past_the_edge_counts_what_was_left_out() {
        let mut hm = Heightmap::flat(10, 10, 1.0);
        let copy = GroundCopy::copy(&hm, &GroundArea::rect(0, 0, 4, 4, 1.0));
        let (pasted, outside) = copy.paste(&mut hm, Vec2::new(9.5, 1.5), PasteOptions::default());
        assert_eq!(outside, 8);
        assert_eq!(pasted.unwrap().point_count(), 8);
    }

    #[test]
    fn paint_comes_along_with_the_ground() {
        let hm = Heightmap::flat(20, 20, 1.0);
        let mut paint = PaintLayers::for_heightmap(&hm);
        let rock = paint
            .layers()
            .iter()
            .position(|l| l.name == "Rock")
            .unwrap();
        let mut rocky = paint.clone();
        rocky.fill(rock);
        let copy = GroundCopy::copy(&hm, &GroundArea::rect(0, 0, 5, 5, 1.0)).with_paint(&rocky);
        assert!(copy.has_paint());
        let opts = PasteOptions {
            soft_edge_m: 0.0,
            ..PasteOptions::default()
        };
        assert!(copy.paste_paint(&mut paint, 1.0, Vec2::new(12.0, 12.0), opts));
        assert_eq!(paint.weight(rock, 12, 12), 1.0);
        assert_eq!(paint.weight(rock, 2, 2), 0.0, "outside the paste stays");
        // Without copied paint nothing is painted.
        let bare = GroundCopy::copy(&hm, &GroundArea::rect(0, 0, 5, 5, 1.0));
        assert!(!bare.paste_paint(&mut paint, 1.0, Vec2::new(4.0, 4.0), opts));
    }

    #[test]
    fn outline_at_follows_the_mouse() {
        let hm = Heightmap::flat(10, 10, 1.0);
        let copy = GroundCopy::copy(&hm, &GroundArea::rect(0, 0, 3, 3, 1.0));
        let segs = copy.outline_at(1.0, Vec2::new(5.0, 5.0));
        let min = segs.iter().flatten().fold(Vec2::MAX, |m, p| m.min(*p));
        assert_eq!(min, Vec2::new(3.5, 3.5));
    }
}
