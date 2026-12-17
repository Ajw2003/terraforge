use crate::kinds::{KIND_COUNT, Mix, PlantKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tf_core::glam::Vec2;
use tf_terrain::Heightmap;

/// Width of one coverage cell in metres. Cell (x, z) covers world
/// x..x+1, z..z+1, starting at the terrain corner (0, 0).
pub const CELL: f32 = 1.0;

/// How thickly each plant kind grows on each square metre of ground,
/// 0 (none) to 255 (full). Saved with the project.
///
/// The map only grows, never shrinks, so plants survive a smaller terrain
/// being undone back to a bigger one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FoliageMap {
    width: u32,
    depth: u32,
    /// One grid per kind, row by row (z), in `PlantKind::ALL` order.
    layers: Vec<Vec<u8>>,
}

impl FoliageMap {
    /// Cells along x and z.
    pub fn dims(&self) -> (u32, u32) {
        (self.width, self.depth)
    }

    /// Grow so a terrain of `size` metres is covered. Returns true if it grew.
    pub fn ensure_covers(&mut self, size: Vec2) -> bool {
        let w = (size.x / CELL).ceil().max(1.0) as u32;
        let d = (size.y / CELL).ceil().max(1.0) as u32;
        self.grow_to(w, d)
    }

    fn grow_to(&mut self, w: u32, d: u32) -> bool {
        let (nw, nd) = (w.max(self.width), d.max(self.depth));
        if (nw, nd) == (self.width, self.depth) && self.layers.len() == KIND_COUNT {
            return false;
        }
        let mut layers = vec![vec![0u8; (nw * nd) as usize]; KIND_COUNT];
        for (k, old) in self.layers.iter().enumerate() {
            for z in 0..self.depth {
                let src = (z * self.width) as usize;
                let dst = (z * nw) as usize;
                layers[k][dst..dst + self.width as usize]
                    .copy_from_slice(&old[src..src + self.width as usize]);
            }
        }
        self.width = nw;
        self.depth = nd;
        self.layers = layers;
        true
    }

    /// Coverage of a cell, 0 outside the map.
    pub fn get(&self, kind: PlantKind, x: i64, z: i64) -> u8 {
        if x < 0 || z < 0 || x >= self.width as i64 || z >= self.depth as i64 {
            return 0;
        }
        self.layers[kind.index()][(z as u32 * self.width + x as u32) as usize]
    }

    fn set(&mut self, kind: PlantKind, x: u32, z: u32, v: u8) {
        self.grow_to(x + 1, z + 1);
        let w = self.width;
        self.layers[kind.index()][(z * w + x) as usize] = v;
    }

    /// Coverage at a world position.
    pub fn at(&self, kind: PlantKind, world: Vec2) -> u8 {
        let c = (world / CELL).floor();
        self.get(kind, c.x as i64, c.y as i64)
    }

    pub fn is_empty(&self) -> bool {
        self.layers.iter().all(|l| l.iter().all(|&v| v == 0))
    }

    /// One kind's coverage grid, row by row: index = z * width + x, 0 to 255.
    /// This is the `plants/<id>.u8` file of a scene bundle (docs/FOLIAGE.md).
    pub fn layer(&self, kind: PlantKind) -> &[u8] {
        self.layers.get(kind.index()).map_or(&[], Vec::as_slice)
    }

    /// Rebuild a map from grids made by [`Self::layer`] (for example after
    /// Unity has painted on them). `layers` is in `PlantKind::ALL` order; a
    /// missing kind is bare. None when a grid has the wrong size.
    pub fn from_layers(width: u32, depth: u32, layers: Vec<Vec<u8>>) -> Option<Self> {
        let cells = (width * depth) as usize;
        if layers.len() > KIND_COUNT || layers.iter().any(|l| l.len() != cells) {
            return None;
        }
        let mut layers = layers;
        layers.resize(KIND_COUNT, vec![0; cells]);
        Some(Self {
            width,
            depth,
            layers,
        })
    }

    /// Put the values of `diff` in, and return a diff that puts back what
    /// was there. Used by undo and redo.
    pub fn swap(&mut self, diff: FoliageDiff) -> FoliageDiff {
        let mut back = Vec::with_capacity(diff.cells.len());
        for c in diff.cells {
            let kind = PlantKind::ALL[c.kind as usize];
            back.push(CellValue {
                value: self.get(kind, c.x as i64, c.z as i64),
                ..c
            });
            self.set(kind, c.x, c.z, c.value);
        }
        FoliageDiff { cells: back }
    }
}

/// One cell of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellValue {
    pub kind: u8,
    pub x: u32,
    pub z: u32,
    pub value: u8,
}

/// The cells a stroke changed, with their values before it.
/// Small even on big terrains, unlike a copy of the whole map.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoliageDiff {
    pub cells: Vec<CellValue>,
}

impl FoliageDiff {
    /// World rectangle (min, max) the diff touches, for redrawing.
    pub fn bounds(&self) -> Option<(Vec2, Vec2)> {
        let mut it = self.cells.iter();
        let first = it.next()?;
        let mut lo = Vec2::new(first.x as f32, first.z as f32);
        let mut hi = lo;
        for c in it {
            let p = Vec2::new(c.x as f32, c.z as f32);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        Some((lo * CELL, (hi + 1.0) * CELL))
    }
}

/// Remembers each cell's value before a stroke first touched it.
#[derive(Clone, Debug, Default)]
pub struct StrokeRecord {
    before: BTreeMap<(u8, u32, u32), u8>,
}

impl StrokeRecord {
    pub fn is_empty(&self) -> bool {
        self.before.is_empty()
    }

    fn note(&mut self, kind: PlantKind, x: u32, z: u32, old: u8) {
        self.before.entry((kind as u8, x, z)).or_insert(old);
    }

    /// Roughly how many plants the stroke added (positive) or removed (negative).
    pub fn plant_change(&self, map: &FoliageMap) -> i64 {
        let mut total = 0.0;
        for (&(k, x, z), &old) in &self.before {
            let kind = PlantKind::ALL[k as usize];
            let now = map.get(kind, x as i64, z as i64);
            let per_cell = kind.per_slot() / (kind.slot() * kind.slot()) * CELL * CELL;
            total += (now as f32 - old as f32) / 255.0 * per_cell;
        }
        total.round() as i64
    }

    /// The undo record, leaving out cells that ended where they started.
    pub fn into_diff(self, map: &FoliageMap) -> FoliageDiff {
        let cells = self
            .before
            .into_iter()
            .filter(|&((k, x, z), old)| {
                map.get(PlantKind::ALL[k as usize], x as i64, z as i64) != old
            })
            .map(|((kind, x, z), value)| CellValue { kind, x, z, value })
            .collect();
        FoliageDiff { cells }
    }
}

/// One frame of the plant brush.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    /// World (x, z) of the brush centre.
    pub center: Vec2,
    /// Metres.
    pub radius: f32,
    pub mix: Mix,
    /// Take away the kinds in the mix instead of adding them.
    pub remove: bool,
    /// Ground steeper than this (degrees) is left bare when adding.
    pub max_slope: f32,
    /// How fast cells reach the mix, as a share of full coverage per second.
    pub speed: f32,
}

impl Dab {
    /// Brush weight for a cell centre: full in the middle 70 %, fading to 0 at the edge.
    pub fn weight(&self, cell_centre: Vec2) -> f32 {
        let d = cell_centre.distance(self.center) / self.radius.max(1e-3);
        ((1.0 - d) / 0.3).clamp(0.0, 1.0)
    }

    /// Coverage a cell ends up with if the brush is held long enough,
    /// or None if the brush leaves it as it is.
    pub fn target(&self, kind: PlantKind, slope: f32) -> Option<u8> {
        let amount = self.mix.get(kind);
        if amount <= 0.0 {
            return None;
        }
        if self.remove {
            Some(0)
        } else if slope > self.max_slope {
            None
        } else {
            Some((amount * 255.0).round() as u8)
        }
    }

    /// Cells (x0, z0, x1, z1), inclusive, whose centres can fall in the brush.
    pub fn cell_box(&self) -> (i64, i64, i64, i64) {
        let lo = ((self.center - self.radius) / CELL).floor();
        let hi = ((self.center + self.radius) / CELL).ceil();
        (lo.x as i64, lo.y as i64, hi.x as i64, hi.y as i64)
    }
}

/// Slope of the ground in degrees: 0 flat, 90 a wall.
pub fn slope_degrees(ground: &Heightmap, world: Vec2) -> f32 {
    let h = ground.spacing();
    let dx = ground.sample(world.x + h, world.y) - ground.sample(world.x - h, world.y);
    let dz = ground.sample(world.x, world.y + h) - ground.sample(world.x, world.y - h);
    let grad = Vec2::new(dx, dz) / (2.0 * h);
    grad.length().atan().to_degrees()
}

/// Apply one frame of the brush. Returns the world rectangle that changed.
pub fn paint(
    map: &mut FoliageMap,
    ground: &Heightmap,
    dab: &Dab,
    dt: f32,
    record: &mut StrokeRecord,
) -> Option<(Vec2, Vec2)> {
    if dab.radius <= 0.0 || dt <= 0.0 || dab.mix.is_empty() {
        return None;
    }
    map.ensure_covers(ground.size());
    let (x0, z0, x1, z1) = dab.cell_box();
    let mut changed: Option<(Vec2, Vec2)> = None;
    for z in z0.max(0)..=z1 {
        for x in x0.max(0)..=x1 {
            let centre = (Vec2::new(x as f32, z as f32) + 0.5) * CELL;
            let w = dab.weight(centre);
            if w <= 0.0 || !ground.contains(centre.x, centre.y) {
                continue;
            }
            let slope = slope_degrees(ground, centre);
            for kind in PlantKind::ALL {
                let Some(target) = dab.target(kind, slope) else {
                    continue;
                };
                let cur = map.get(kind, x, z);
                if cur == target {
                    continue;
                }
                let step = (dab.speed * dt * w * 255.0).max(1.0) as i32;
                let new = if target > cur {
                    (cur as i32 + step).min(target as i32)
                } else {
                    (cur as i32 - step).max(target as i32)
                } as u8;
                record.note(kind, x as u32, z as u32, cur);
                map.set(kind, x as u32, z as u32, new);
                let cell_lo = Vec2::new(x as f32, z as f32) * CELL;
                let cell_hi = cell_lo + CELL;
                changed = Some(match changed {
                    Some((lo, hi)) => (lo.min(cell_lo), hi.max(cell_hi)),
                    None => (cell_lo, cell_hi),
                });
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meadow() -> Mix {
        Mix::default().with(PlantKind::ShortGrass, 1.0)
    }

    fn dab(center: Vec2, remove: bool) -> Dab {
        Dab {
            center,
            radius: 5.0,
            mix: meadow(),
            remove,
            max_slope: 45.0,
            speed: 100.0,
        }
    }

    #[test]
    fn painting_fills_the_middle_and_leaves_outside_alone() {
        let ground = Heightmap::flat(65, 65, 1.0);
        let mut map = FoliageMap::default();
        let mut rec = StrokeRecord::default();
        paint(
            &mut map,
            &ground,
            &dab(Vec2::splat(20.0), false),
            0.1,
            &mut rec,
        );
        assert_eq!(map.at(PlantKind::ShortGrass, Vec2::splat(20.2)), 255);
        assert_eq!(map.at(PlantKind::ShortGrass, Vec2::splat(40.0)), 0);
        assert_eq!(map.at(PlantKind::TallGrass, Vec2::splat(20.2)), 0);
        assert!(rec.plant_change(&map) > 50);
    }

    #[test]
    fn removing_takes_plants_away() {
        let ground = Heightmap::flat(65, 65, 1.0);
        let mut map = FoliageMap::default();
        let mut rec = StrokeRecord::default();
        paint(
            &mut map,
            &ground,
            &dab(Vec2::splat(20.0), false),
            0.1,
            &mut rec,
        );
        let mut rec2 = StrokeRecord::default();
        paint(
            &mut map,
            &ground,
            &dab(Vec2::splat(20.0), true),
            0.1,
            &mut rec2,
        );
        assert_eq!(map.at(PlantKind::ShortGrass, Vec2::splat(20.2)), 0);
        assert!(rec2.plant_change(&map) < -50);
    }

    #[test]
    fn steep_ground_is_left_bare() {
        let mut ground = Heightmap::flat(65, 65, 1.0);
        for z in 0..65 {
            for x in 0..65 {
                ground.set(x, z, x as f32 * 2.0); // about 63 degrees
            }
        }
        assert!((slope_degrees(&ground, Vec2::splat(20.0)) - 63.4).abs() < 0.5);
        let mut map = FoliageMap::default();
        paint(
            &mut map,
            &ground,
            &dab(Vec2::splat(20.0), false),
            0.1,
            &mut StrokeRecord::default(),
        );
        assert!(map.is_empty());
    }

    #[test]
    fn undo_and_redo_round_trip() {
        let ground = Heightmap::flat(65, 65, 1.0);
        let mut map = FoliageMap::default();
        map.ensure_covers(ground.size());
        let empty = map.clone();
        let mut rec = StrokeRecord::default();
        paint(
            &mut map,
            &ground,
            &dab(Vec2::splat(20.0), false),
            0.1,
            &mut rec,
        );
        let painted = map.clone();
        let diff = rec.into_diff(&map);
        assert!(!diff.cells.is_empty());
        let redo = map.swap(diff);
        assert_eq!(map, empty);
        map.swap(redo);
        assert_eq!(map, painted);
    }

    #[test]
    fn layers_round_trip() {
        let ground = Heightmap::flat(33, 33, 1.0);
        let mut map = FoliageMap::default();
        let mut rec = StrokeRecord::default();
        paint(
            &mut map,
            &ground,
            &dab(Vec2::splat(10.0), false),
            0.1,
            &mut rec,
        );
        let (w, d) = map.dims();
        let layers = PlantKind::ALL
            .iter()
            .map(|&k| map.layer(k).to_vec())
            .collect();
        assert_eq!(FoliageMap::from_layers(w, d, layers), Some(map));
        assert_eq!(FoliageMap::from_layers(2, 2, vec![vec![0; 3]]), None);
        assert!(FoliageMap::default().layer(PlantKind::Fern).is_empty());
    }

    #[test]
    fn growing_keeps_what_was_painted() {
        let ground = Heightmap::flat(33, 33, 1.0);
        let mut map = FoliageMap::default();
        paint(
            &mut map,
            &ground,
            &dab(Vec2::splat(10.0), false),
            0.1,
            &mut StrokeRecord::default(),
        );
        let before = map.at(PlantKind::ShortGrass, Vec2::new(10.5, 9.5));
        assert!(map.ensure_covers(Vec2::splat(128.0)));
        assert_eq!(map.dims(), (128, 128));
        assert_eq!(map.at(PlantKind::ShortGrass, Vec2::new(10.5, 9.5)), before);
        // Smaller terrains never shrink it.
        assert!(!map.ensure_covers(Vec2::splat(16.0)));
    }
}
