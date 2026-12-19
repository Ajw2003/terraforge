use crate::kinds::{KIND_COUNT, PlantKind};
use crate::map::{CELL, Dab, FoliageMap, slope_degrees};
use bytemuck::{Pod, Zeroable};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use tf_core::glam::Vec2;
use tf_terrain::Heightmap;

/// Plants are worked out in square tiles this many metres wide, so a brush
/// stroke only rebuilds the tiles it touches.
pub const TILE: f32 = 32.0;

/// How far plants sit into the ground, so roots never float on slopes.
pub const SINK: f32 = 0.03;

/// One plant, laid out to upload straight to the GPU.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default, Pod, Zeroable)]
pub struct FoliageInstance {
    /// World position of the root, metres.
    pub position: [f32; 3],
    /// Turn around Y in radians: mesh (x, z) becomes
    /// (x cos - z sin, x sin + z cos).
    pub yaw: f32,
    /// Size as a multiple of the mesh.
    pub scale: f32,
    /// Copied from the kind: see `PlantKind::stiffness`.
    pub stiffness: f32,
    /// 0 to 2 pi, so neighbours do not sway in step.
    pub phase: f32,
    /// Brightness multiplier, about 0.85 to 1.15, so a field is not one flat colour.
    pub shade: f32,
    /// Copied from the kind: see `PlantKind::fade_distance`.
    pub fade: f32,
    /// Index into `PlantKind::ALL`.
    pub kind: u32,
    pub _pad: [f32; 2],
}

/// Range of instances for each kind, in `PlantKind::ALL` order.
pub type KindRanges = [Range<u32>; KIND_COUNT];

/// A number 0..1 that is always the same for the same inputs. Placement
/// rests on it, so a Unity port must give the same numbers: it is plain
/// 64-bit integer maths (wrapping multiply, shifts), written up with test
/// values in docs/FOLIAGE.md.
pub fn plant_hash(a: i64, b: i64, c: u32, d: u32) -> f32 {
    let mut h = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (c as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
        ^ (d as u64).wrapping_mul(0x27D4_EB2F_1656_67C5);
    h ^= h >> 31;
    h = h.wrapping_mul(0x7FB5_D329_728E_A185);
    h ^= h >> 27;
    h = h.wrapping_mul(0x81DA_DEF4_BC2B_5B45);
    h ^= h >> 33;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// The cell a slot reads its coverage from.
fn slot_cell(kind: PlantKind, sx: i64, sz: i64) -> (i64, i64) {
    let c = ((Vec2::new(sx as f32, sz as f32) + 0.5) * kind.slot() / CELL).floor();
    (c.x as i64, c.y as i64)
}

/// The plants of one kind in one slot, for a given coverage. More coverage
/// only ever adds plants: the first ones stay where they are.
fn slot_plants(
    kind: PlantKind,
    sx: i64,
    sz: i64,
    coverage: u8,
    ground: &Heightmap,
    out: &mut Vec<FoliageInstance>,
) {
    if coverage == 0 {
        return;
    }
    let k = kind as u32;
    let expected = coverage as f32 / 255.0 * kind.per_slot();
    let mut count = expected.floor() as u32;
    if plant_hash(sx, sz, k, 1000) < expected.fract() {
        count += 1;
    }
    let slot = kind.slot();
    let (lo, hi) = kind.size_range();
    for i in 0..count {
        let h = |n: u32| plant_hash(sx, sz, k, i * 8 + n);
        let offset = (Vec2::new(h(1), h(2)) - 0.5) * kind.jitter();
        let p = (Vec2::new(sx as f32, sz as f32) + 0.5 + offset) * slot;
        if !ground.contains(p.x, p.y) {
            continue;
        }
        out.push(FoliageInstance {
            position: [p.x, ground.sample(p.x, p.y) - SINK, p.y],
            yaw: h(3) * std::f32::consts::TAU,
            scale: lo + (hi - lo) * h(4),
            stiffness: kind.stiffness(),
            phase: h(5) * std::f32::consts::TAU,
            shade: 0.85 + 0.3 * h(6),
            fade: kind.fade_distance(),
            kind: k,
            _pad: [0.0; 2],
        });
    }
}

/// Slots of `kind` whose centres fall in the tile.
fn tile_slots(kind: PlantKind, tx: i64, tz: i64) -> (Range<i64>, Range<i64>) {
    let n = (TILE / kind.slot()) as i64;
    (tx * n..(tx + 1) * n, tz * n..(tz + 1) * n)
}

type TilePlants = [Vec<FoliageInstance>; KIND_COUNT];

/// Plants worked out from a [`FoliageMap`], kept per tile.
pub struct FoliageCache {
    tiles: BTreeMap<(i64, i64), TilePlants>,
    dirty: BTreeSet<(i64, i64)>,
    all_dirty: bool,
}

impl Default for FoliageCache {
    /// A new cache works everything out on its first rebuild.
    fn default() -> Self {
        Self {
            tiles: BTreeMap::new(),
            dirty: BTreeSet::new(),
            all_dirty: true,
        }
    }
}

impl FoliageCache {
    /// Everything needs working out again (undo, new terrain, loaded project).
    pub fn mark_all(&mut self) {
        self.all_dirty = true;
    }

    /// The world rectangle (min, max) changed: plants or ground.
    pub fn mark_rect(&mut self, lo: Vec2, hi: Vec2) {
        let a = (lo / TILE).floor();
        let b = ((hi - 1e-4) / TILE).floor();
        for tz in a.y as i64..=b.y as i64 {
            for tx in a.x as i64..=b.x as i64 {
                self.dirty.insert((tx, tz));
            }
        }
    }

    pub fn needs_rebuild(&self) -> bool {
        self.all_dirty || !self.dirty.is_empty()
    }

    /// Work out the plants of changed tiles. Returns true if anything was redone.
    pub fn rebuild(&mut self, map: &FoliageMap, ground: &Heightmap) -> bool {
        if !self.needs_rebuild() {
            return false;
        }
        let size = ground.size();
        let tiles_x = (size.x / TILE).ceil() as i64;
        let tiles_z = (size.y / TILE).ceil() as i64;
        let todo: Vec<(i64, i64)> = if std::mem::take(&mut self.all_dirty) {
            self.tiles.clear();
            self.dirty.clear();
            (0..tiles_z)
                .flat_map(|z| (0..tiles_x).map(move |x| (x, z)))
                .collect()
        } else {
            std::mem::take(&mut self.dirty).into_iter().collect()
        };
        for (tx, tz) in todo {
            if tx < 0 || tz < 0 || tx >= tiles_x || tz >= tiles_z {
                self.tiles.remove(&(tx, tz));
                continue;
            }
            let mut plants: TilePlants = Default::default();
            for kind in PlantKind::ALL {
                let (xs, zs) = tile_slots(kind, tx, tz);
                for sz in zs {
                    for sx in xs.clone() {
                        let (cx, cz) = slot_cell(kind, sx, sz);
                        slot_plants(
                            kind,
                            sx,
                            sz,
                            map.get(kind, cx, cz),
                            ground,
                            &mut plants[kind.index()],
                        );
                    }
                }
            }
            if plants.iter().all(Vec::is_empty) {
                self.tiles.remove(&(tx, tz));
            } else {
                self.tiles.insert((tx, tz), plants);
            }
        }
        true
    }

    /// Number of plants of each kind.
    pub fn counts(&self) -> [usize; KIND_COUNT] {
        let mut n = [0; KIND_COUNT];
        for t in self.tiles.values() {
            for (k, v) in t.iter().enumerate() {
                n[k] += v.len();
            }
        }
        n
    }

    pub fn total(&self) -> usize {
        self.counts().iter().sum()
    }

    /// Every plant, grouped by kind, ready to upload.
    pub fn gather(&self) -> (Vec<FoliageInstance>, KindRanges) {
        let mut all = Vec::with_capacity(self.total());
        let mut ranges: KindRanges = Default::default();
        for (k, range) in ranges.iter_mut().enumerate() {
            let start = all.len() as u32;
            for t in self.tiles.values() {
                all.extend_from_slice(&t[k]);
            }
            *range = start..all.len() as u32;
        }
        (all, ranges)
    }
}

/// What a brush would do if held down here: the plants it would leave
/// under the brush (or, when removing, the plants it would take away),
/// and how many plants that adds (positive) or removes (negative).
#[derive(Clone, Debug, Default)]
pub struct Preview {
    pub plants: Vec<FoliageInstance>,
    pub ranges: KindRanges,
    pub change: i64,
}

pub fn preview(map: &FoliageMap, ground: &Heightmap, dab: &Dab) -> Preview {
    let mut out = Preview::default();
    let mut old = Vec::new();
    let mut new = Vec::new();
    for kind in PlantKind::ALL {
        let start = out.plants.len() as u32;
        if dab.mix.get(kind) > 0.0 {
            let slot = kind.slot();
            let lo = ((dab.center - dab.radius) / slot).floor();
            let hi = ((dab.center + dab.radius) / slot).ceil();
            for sz in lo.y as i64..=hi.y as i64 {
                for sx in lo.x as i64..=hi.x as i64 {
                    let (cx, cz) = slot_cell(kind, sx, sz);
                    let centre = (Vec2::new(cx as f32, cz as f32) + 0.5) * CELL;
                    if dab.weight(centre) <= 0.0 || !ground.contains(centre.x, centre.y) {
                        continue;
                    }
                    let current = map.get(kind, cx, cz);
                    let target = dab
                        .target(kind, slope_degrees(ground, centre))
                        .unwrap_or(current);
                    old.clear();
                    new.clear();
                    slot_plants(kind, sx, sz, current, ground, &mut old);
                    slot_plants(kind, sx, sz, target, ground, &mut new);
                    out.change += new.len() as i64 - old.len() as i64;
                    out.plants
                        .extend_from_slice(if dab.remove { &old } else { &new });
                }
            }
        }
        out.ranges[kind.index()] = start..out.plants.len() as u32;
    }
    out
}

/// What putting the cells of `change` (new values) into `map` would do:
/// the plants of every slot that reads a changed cell, as they would be
/// after it, and how many plants that adds (positive) or removes. For
/// previews of changes made by other tools, such as biome rules.
pub fn change_preview(
    map: &FoliageMap,
    change: &crate::map::FoliageDiff,
    ground: &Heightmap,
) -> Preview {
    let mut by_kind: [Vec<(i64, i64, u8)>; KIND_COUNT] = Default::default();
    for c in &change.cells {
        if let Some(v) = by_kind.get_mut(c.kind as usize) {
            v.push((c.x as i64, c.z as i64, c.value));
        }
    }
    let mut out = Preview::default();
    let mut old = Vec::new();
    for kind in PlantKind::ALL {
        let start = out.plants.len() as u32;
        for &(cx, cz, value) in &by_kind[kind.index()] {
            // The slot that reads this cell, if any.
            let sx = ((cx as f32 + 0.5) * CELL / kind.slot()).floor() as i64;
            let sz = ((cz as f32 + 0.5) * CELL / kind.slot()).floor() as i64;
            if slot_cell(kind, sx, sz) != (cx, cz) {
                continue;
            }
            old.clear();
            slot_plants(kind, sx, sz, map.get(kind, cx, cz), ground, &mut old);
            let before = out.plants.len();
            slot_plants(kind, sx, sz, value, ground, &mut out.plants);
            out.change += (out.plants.len() - before) as i64 - old.len() as i64;
        }
        out.ranges[kind.index()] = start..out.plants.len() as u32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::Mix;

    #[test]
    fn change_preview_counts_what_a_change_adds() {
        let ground = Heightmap::flat(65, 65, 1.0);
        let mut map = FoliageMap::default();
        map.ensure_covers(ground.size());
        let cells = (0..10)
            .map(|x| crate::map::CellValue {
                kind: PlantKind::ShortGrass.index() as u8,
                x,
                z: 5,
                value: 255,
            })
            .collect();
        let change = crate::map::FoliageDiff { cells };
        let p = change_preview(&map, &change, &ground);
        // Short grass: 3 per 1 m slot at full coverage.
        assert_eq!(p.change, 30);
        assert_eq!(p.ranges[PlantKind::ShortGrass.index()].len(), 30);
        // Putting it in makes exactly those plants.
        map.swap(change.clone());
        let mut cache = FoliageCache::default();
        cache.rebuild(&map, &ground);
        assert_eq!(cache.total(), 30);
    }
    use crate::map::{StrokeRecord, paint};

    fn dab(mix: Mix, remove: bool) -> Dab {
        Dab {
            center: Vec2::new(40.0, 40.0),
            radius: 8.0,
            mix,
            remove,
            max_slope: 45.0,
            speed: 100.0,
        }
    }

    fn meadow() -> Mix {
        Mix::default()
            .with(PlantKind::ShortGrass, 1.0)
            .with(PlantKind::PineTree, 1.0)
    }

    #[test]
    fn hash_matches_the_documented_values() {
        // The same numbers are in docs/FOLIAGE.md for checking a Unity port.
        let cases = [
            ((0, 0, 0, 0), 0),
            ((3, -2, 1, 1000), 12_138_599),
            ((-17, 40, 5, 9), 1_879_089),
            ((123_456, -654_321, 6, 13), 1_269_727),
        ];
        for ((a, b, c, d), want) in cases {
            assert_eq!(plant_hash(a, b, c, d) * 16_777_216.0, want as f32);
        }
    }

    #[test]
    fn same_map_gives_same_plants() {
        let ground = Heightmap::flat(129, 129, 1.0);
        let mut map = FoliageMap::default();
        paint(
            &mut map,
            &ground,
            &dab(meadow(), false),
            1.0,
            &mut StrokeRecord::default(),
        );
        let mut a = FoliageCache::default();
        a.rebuild(&map, &ground);
        let mut b = FoliageCache::default();
        b.rebuild(&map, &ground);
        assert_eq!(a.gather().0, b.gather().0);
        assert!(a.counts()[PlantKind::ShortGrass.index()] > 400);
        assert!(a.counts()[PlantKind::PineTree.index()] > 5);
    }

    #[test]
    fn preview_matches_what_painting_makes() {
        let ground = Heightmap::flat(129, 129, 1.0);
        let mut map = FoliageMap::default();
        let d = dab(meadow(), false);
        let pre = preview(&map, &ground, &d);
        paint(&mut map, &ground, &d, 1.0, &mut StrokeRecord::default());
        let mut cache = FoliageCache::default();
        cache.rebuild(&map, &ground);
        assert_eq!(pre.change as usize, cache.total());
        assert_eq!(pre.plants.len(), cache.total());

        // Removing previews the plants that go.
        let rm = preview(&map, &ground, &dab(meadow(), true));
        assert_eq!(rm.change, -(cache.total() as i64));
        assert_eq!(rm.plants.len(), cache.total());
    }

    #[test]
    fn thicker_coverage_keeps_existing_plants_in_place() {
        let ground = Heightmap::flat(9, 9, 1.0);
        let mut thin = Vec::new();
        let mut thick = Vec::new();
        slot_plants(PlantKind::ShortGrass, 3, 3, 100, &ground, &mut thin);
        slot_plants(PlantKind::ShortGrass, 3, 3, 255, &ground, &mut thick);
        assert!(thick.len() >= thin.len());
        assert_eq!(&thick[..thin.len()], &thin[..]);
    }

    #[test]
    fn only_touched_tiles_are_rebuilt() {
        let ground = Heightmap::flat(129, 129, 1.0);
        let mut map = FoliageMap::default();
        let mut cache = FoliageCache::default();
        cache.rebuild(&map, &ground);
        let mut d = dab(meadow(), false);
        d.center = Vec2::new(32.0, 32.0);
        let changed =
            paint(&mut map, &ground, &d, 1.0, &mut StrokeRecord::default()).expect("painted");
        cache.mark_rect(changed.0, changed.1);
        assert_eq!(cache.dirty.len(), 4, "brush at the corner of four tiles");
        assert!(cache.rebuild(&map, &ground));
        assert!(!cache.needs_rebuild());
        assert!(cache.total() > 0);
    }

    #[test]
    fn plants_stand_on_the_ground() {
        let mut ground = Heightmap::flat(65, 65, 1.0);
        for z in 0..65 {
            for x in 0..65 {
                ground.set(x, z, 5.0 + x as f32 * 0.2);
            }
        }
        let mut map = FoliageMap::default();
        paint(
            &mut map,
            &ground,
            &dab(meadow(), false),
            1.0,
            &mut StrokeRecord::default(),
        );
        let mut cache = FoliageCache::default();
        cache.rebuild(&map, &ground);
        for p in cache.gather().0 {
            let h = ground.sample(p.position[0], p.position[2]);
            assert!((p.position[1] - (h - SINK)).abs() < 1e-4);
        }
    }

    #[test]
    fn instance_is_48_bytes() {
        assert_eq!(std::mem::size_of::<FoliageInstance>(), 48);
    }
}
