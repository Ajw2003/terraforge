//! Running the rules over some chunks: work out what they want ([`plan`]),
//! then write it into the plants, paint and objects ([`Plan::apply`]).

use crate::fields::Fields;
use crate::made::{
    ChunkMade, Made, MadeObject, MadePaint, MadePlant, MadeUndo, Slot, weights_check,
};
use crate::rules::{
    Biomes, Conditions, HEIGHT_EDGE, MASK_EDGE, ObjectSource, SLOPE_EDGE, WATER_EDGE, WETNESS_EDGE,
    What,
};
use std::collections::{BTreeSet, HashMap};
use tf_core::Rng;
use tf_foliage::{CELL, CellValue, FoliageDiff, FoliageMap, KIND_COUNT, PlantKind, plant_hash};
use tf_scatter::{Instance, Placements, weighted_pick};
use tf_terrain::{ChunkGrid, Heightmap, PaintLayers};

/// Named masks made by other tools (the terrain graph). Values 0 to 100%.
pub trait MaskSource {
    fn value(&self, name: &str, x: f32, z: f32) -> Option<f32>;
}

/// No masks yet. A rule that asks for a mask places nothing.
pub struct NoMasks;

impl MaskSource for NoMasks {
    fn value(&self, _: &str, _: f32, _: f32) -> Option<f32> {
        None
    }
}

/// Turns the names rules use into the scene's own: pools and Library keys
/// into object choices `(object, chance)`, paint layers into layer indexes.
pub trait Resolve {
    fn objects(&self, from: &ObjectSource) -> Option<Vec<(u32, f32)>>;
    /// The layer with fixed id `id` when it is not 0 and still exists,
    /// otherwise the layer called `name`.
    fn layer(&self, name: &str, id: u32) -> Option<usize>;
}

/// The ground the rules read.
pub struct Ground<'a> {
    pub heights: &'a Heightmap,
    pub fields: &'a Fields,
    pub masks: &'a dyn MaskSource,
}

/// The parts of the scene the rules write into.
pub struct Scene<'a> {
    pub paint: &'a PaintLayers,
    pub plants: &'a FoliageMap,
    pub objects: &'a Placements,
    pub made: &'a Made,
}

/// What a run would change. Nothing is changed until [`Plan::apply`].
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Chunks it covers, ascending.
    pub chunks: Vec<usize>,
    /// Plant cells with their new values.
    pub plants: FoliageDiff,
    /// Paint points `(x, z)` with their new weights (they add up to full).
    pub paint: Vec<(u32, u32, Vec<u16>)>,
    /// Objects to take away, by id.
    pub remove: Vec<u64>,
    /// Objects to add (ids not given yet).
    pub add: Vec<Instance>,
    /// One `(chunk, slot)` per added object.
    add_slots: Vec<(usize, Slot)>,
    /// The new record of each chunk (added objects come at apply).
    records: Vec<(usize, ChunkMade)>,
    /// Plain-words notes about rules that could not run, one per thing.
    pub missing: Vec<String>,
}

/// What [`Plan::apply`] replaced, for undo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    /// Plant cells with their old values.
    pub plants: FoliageDiff,
    pub made: MadeUndo,
    /// Ids given to the added objects, in the order of [`Plan::add`].
    pub added_ids: Vec<u64>,
}

impl Plan {
    /// True when applying it would change nothing in the scene.
    pub fn changes_nothing(&self) -> bool {
        self.plants.cells.is_empty()
            && self.paint.is_empty()
            && self.remove.is_empty()
            && self.add.is_empty()
    }

    /// Grid rectangle `(x0, z0, x1, z1)` around the paint it writes.
    pub fn paint_area(&self) -> Option<(usize, usize, usize, usize)> {
        self.paint
            .iter()
            .map(|&(x, z, _)| (x as usize, z as usize))
            .fold(None, |acc, (x, z)| match acc {
                None => Some((x, z, x, z)),
                Some((a, b, c, d)) => Some((a.min(x), b.min(z), c.max(x), d.max(z))),
            })
    }

    /// Write it into the scene. `made` must be the record the plan was
    /// made from.
    pub fn apply(
        self,
        paint: &mut PaintLayers,
        plants: &mut FoliageMap,
        objects: &mut Placements,
        made: &mut Made,
    ) -> Applied {
        for (x, z, w) in &self.paint {
            paint.blend_point_toward(*x as usize, *z as usize, w, 1.0);
        }
        let old_plants = plants.swap(self.plants);
        if !self.remove.is_empty() {
            let gone: BTreeSet<u64> = self.remove.iter().copied().collect();
            objects.retain_mut(|i| !gone.contains(&i.id));
        }
        let ids = objects.extend(self.add.iter().copied());
        let mut records = self.records;
        let chunk_at: HashMap<usize, usize> = records
            .iter()
            .enumerate()
            .map(|(k, (i, _))| (*i, k))
            .collect();
        for ((chunk, slot), (inst, &id)) in self.add_slots.iter().zip(self.add.iter().zip(&ids)) {
            let k = chunk_at[chunk];
            records[k].1.objects.push(MadeObject {
                slot: *slot,
                object: Instance { id, ..*inst },
            });
        }
        for (_, r) in &mut records {
            r.objects.sort_by_key(|o| o.slot);
        }
        let made_undo = made.replace(records);
        Applied {
            plants: old_plants,
            made: made_undo,
            added_ids: ids,
        }
    }
}

/// Ground values at one spot, read once and used by every condition.
struct Sample {
    x: f32,
    z: f32,
    height: f32,
    slope: f32,
    wetness: f32,
    water: f32,
}

impl Ground<'_> {
    fn sample(&self, x: f32, z: f32) -> Sample {
        Sample {
            x,
            z,
            height: self.heights.sample(x, z),
            slope: self.heights.slope_degrees(x, z),
            wetness: self.fields.wetness_at(x, z),
            water: self.fields.water_at(x, z),
        }
    }

    fn fit(&self, c: &Conditions, s: &Sample) -> f32 {
        let mut f = 1.0;
        let parts = [
            (c.height, s.height, HEIGHT_EDGE),
            (c.slope, s.slope, SLOPE_EDGE),
            (c.wetness, s.wetness, WETNESS_EDGE),
            (c.water, s.water, WATER_EDGE),
        ];
        for (range, v, edge) in parts {
            if let Some(r) = range {
                f *= r.fit(v, edge);
                if f <= 0.0 {
                    return 0.0;
                }
            }
        }
        if let Some(m) = &c.mask {
            f *= self
                .masks
                .value(&m.name, s.x, s.z)
                .map_or(0.0, |v| m.range.fit(v, MASK_EDGE));
        }
        f
    }
}

/// A rule with its names turned into the scene's own.
struct Ready {
    id: u32,
    only: Conditions,
    what: ReadyWhat,
}

enum ReadyWhat {
    Plants {
        kind: usize,
        coverage: f32,
    },
    Objects {
        choices: Vec<(u32, f32)>,
        chance: f32,
        spacing: f32,
        size: (f32, f32),
        sink: f32,
        follow_slope: f32,
    },
    Paint {
        layer: usize,
        strength: f32,
    },
}

struct ReadyBiome {
    grows: Conditions,
    rules: Vec<Ready>,
}

fn prepare(biomes: &Biomes, resolve: &dyn Resolve, missing: &mut Vec<String>) -> Vec<ReadyBiome> {
    let mut note = |s: String| {
        if !missing.contains(&s) {
            missing.push(s);
        }
    };
    let mut out = Vec::new();
    for b in biomes.list.iter().filter(|b| b.on) {
        let mut rules = Vec::new();
        for r in b.rules.iter().filter(|r| r.on) {
            let what = match &r.what {
                What::Plants { plant, coverage } => {
                    match PlantKind::ALL.iter().find(|k| k.id() == plant) {
                        Some(k) => ReadyWhat::Plants {
                            kind: k.index(),
                            coverage: (coverage / 100.0).clamp(0.0, 1.0),
                        },
                        None => {
                            note(format!("{}: there is no plant called {plant}.", b.name));
                            continue;
                        }
                    }
                }
                What::Objects {
                    from,
                    density,
                    spacing,
                    size_min,
                    size_max,
                    sink,
                    follow_slope,
                } => match resolve.objects(from).filter(|c| !c.is_empty()) {
                    Some(choices) => {
                        let spacing = spacing.max(0.25);
                        ReadyWhat::Objects {
                            choices,
                            chance: (density * spacing * spacing / 100.0).clamp(0.0, 1.0),
                            spacing,
                            size: (size_min.min(*size_max), size_min.max(*size_max)),
                            sink: *sink,
                            follow_slope: follow_slope.clamp(0.0, 1.0),
                        }
                    }
                    None => {
                        let name = match from {
                            ObjectSource::Pool(n) => format!("the pool {n}"),
                            ObjectSource::Object(k) => format!("the object {k}"),
                        };
                        note(format!(
                            "{}: {name} is not in this scene, so that rule was skipped.",
                            b.name
                        ));
                        continue;
                    }
                },
                What::Paint {
                    layer,
                    layer_id,
                    strength,
                } => match resolve.layer(layer, *layer_id) {
                    Some(l) => ReadyWhat::Paint {
                        layer: l,
                        strength: (strength / 100.0).clamp(0.0, 1.0),
                    },
                    None => {
                        note(format!(
                            "{}: there is no paint layer called {layer}, so that rule was skipped.",
                            b.name
                        ));
                        continue;
                    }
                },
            };
            rules.push(Ready {
                id: r.id,
                only: r.only.clone(),
                what,
            });
        }
        out.push(ReadyBiome {
            grows: b.grows.clone(),
            rules,
        });
    }
    out
}

/// How much each biome has a spot: the top biome takes what fits, the
/// next takes what is left, and so on.
fn biome_weights(ground: &Ground, biomes: &[ReadyBiome], s: &Sample, out: &mut Vec<f32>) {
    out.clear();
    let mut left = 1.0f32;
    for b in biomes {
        let w = if left > 0.0 {
            ground.fit(&b.grows, s) * left
        } else {
            0.0
        };
        left -= w;
        out.push(w);
    }
}

/// Work out what the rules want in `chunks` (any order, duplicates fine).
pub fn plan(
    biomes: &Biomes,
    ground: &Ground,
    scene: &Scene,
    resolve: &dyn Resolve,
    chunks: &[usize],
) -> Plan {
    let hm = ground.heights;
    let grid = ChunkGrid::for_heightmap(hm);
    let mut plan = Plan::default();
    let ready = prepare(biomes, resolve, &mut plan.missing);
    let mut list: Vec<usize> = chunks
        .iter()
        .copied()
        .filter(|&i| i < grid.count())
        .collect();
    list.sort_unstable();
    list.dedup();
    let record_fits = scene.made.fits(hm.width(), hm.depth());
    let empty = ChunkMade::default();
    for &c in &list {
        let old = if record_fits {
            scene.made.chunks.get(&c).unwrap_or(&empty)
        } else {
            &empty
        };
        let mut rec = ChunkMade::default();
        plan_paint(
            ground,
            scene,
            &ready,
            grid.owned(c),
            old,
            &mut rec,
            &mut plan,
        );
        plan_plants(
            ground,
            scene,
            &ready,
            grid.owned(c),
            old,
            &mut rec,
            &mut plan,
        );
        plan_objects(
            ground,
            scene,
            &ready,
            c,
            grid.owned(c),
            old,
            &mut rec,
            &mut plan,
        );
        plan.records.push((c, rec));
    }
    plan.chunks = list;
    plan
}

type Rect = (usize, usize, usize, usize);

/// World span `[lo, hi)` of the points `a..=b`: each point owns the metre
/// band from itself to the next point.
fn span(a: usize, b: usize, s: f32) -> (f32, f32) {
    (a as f32 * s, (b + 1) as f32 * s)
}

fn plan_paint(
    ground: &Ground,
    scene: &Scene,
    ready: &[ReadyBiome],
    (x0, z0, x1, z1): Rect,
    old: &ChunkMade,
    rec: &mut ChunkMade,
    plan: &mut Plan,
) {
    let paint = scene.paint;
    let layers = paint.layers().len();
    let ids: Vec<u32> = paint.layers().iter().map(|l| l.id).collect();
    // Where each recorded layer is now, by its fixed id. A layer that is
    // gone means the paint was merged by hand, so the record no longer holds.
    let moved: Option<Vec<usize>> = old
        .paint_ids
        .iter()
        .map(|n| ids.iter().position(|m| m == n))
        .collect();
    let old_paint: HashMap<(u32, u32), &MadePaint> = match &moved {
        Some(_) => old.paint.iter().map(|p| ((p.x, p.z), p)).collect(),
        None => HashMap::new(),
    };
    let moved = moved.unwrap_or_default();
    // Recorded order to today's order, and back.
    let to_now = |w: &[u16]| {
        let mut out = vec![0u16; layers];
        for (i, &v) in w.iter().enumerate() {
            out[moved[i]] = v;
        }
        out
    };
    let to_old = |w: &[u16]| moved.iter().map(|&j| w[j]).collect::<Vec<u16>>();
    rec.paint_ids = ids;
    let any_paint = ready.iter().any(|b| {
        b.rules
            .iter()
            .any(|r| matches!(r.what, ReadyWhat::Paint { .. }))
    });
    if !any_paint && old_paint.is_empty() {
        return;
    }
    let s = ground.heights.spacing();
    let mut weights = Vec::new();
    let mut acc = vec![0f32; layers];
    for z in z0..=z1 {
        for x in x0..=x1 {
            let cur = paint.point_weights(x, z);
            let before = match old_paint.get(&(x as u32, z as u32)) {
                Some(p) if weights_check(&to_old(&cur)) == p.made => to_now(&p.before),
                // Painted by hand since: it is yours now.
                Some(_) => continue,
                None => cur.clone(),
            };
            let recorded = old_paint.contains_key(&(x as u32, z as u32));
            acc.iter_mut().for_each(|a| *a = 0.0);
            let mut total = 0.0;
            if any_paint {
                let smp = ground.sample(x as f32 * s, z as f32 * s);
                biome_weights(ground, ready, &smp, &mut weights);
                for (b, &bw) in ready.iter().zip(&weights) {
                    if bw <= 0.0 {
                        continue;
                    }
                    for r in &b.rules {
                        if let ReadyWhat::Paint { layer, strength } = r.what {
                            let w = bw * strength * ground.fit(&r.only, &smp);
                            acc[layer] += w;
                            total += w;
                        }
                    }
                }
            }
            if total <= 1e-4 {
                if recorded && cur != before {
                    plan.paint.push((x as u32, z as u32, before));
                }
                continue;
            }
            let new = blend(&before, &acc, total);
            if new != cur {
                plan.paint.push((x as u32, z as u32, new.clone()));
            }
            rec.paint.push(MadePaint {
                x: x as u32,
                z: z as u32,
                made: weights_check(&new),
                before,
            });
        }
    }
}

/// `before` moved toward the rules' mix (`acc`, adding up to `total`) by
/// `total` (at most all the way), as weights that add up to full.
fn blend(before: &[u16], acc: &[f32], total: f32) -> Vec<u16> {
    let full = u16::MAX as f32;
    let amount = total.min(1.0);
    let mut out: Vec<u16> = before
        .iter()
        .zip(acc)
        .map(|(&b, &a)| {
            let v = b as f32 / full * (1.0 - amount) + a / total * amount;
            (v * full).round().clamp(0.0, full) as u16
        })
        .collect();
    let sum: i64 = out.iter().map(|&v| v as i64).sum();
    let diff = u16::MAX as i64 - sum;
    if diff != 0 {
        let big = (0..out.len())
            .max_by_key(|&i| (out[i], usize::MAX - i))
            .unwrap_or(0);
        out[big] = (out[big] as i64 + diff).clamp(0, u16::MAX as i64) as u16;
    }
    out
}

fn plan_plants(
    ground: &Ground,
    scene: &Scene,
    ready: &[ReadyBiome],
    (x0, z0, x1, z1): Rect,
    old: &ChunkMade,
    rec: &mut ChunkMade,
    plan: &mut Plan,
) {
    let any_plants = ready.iter().any(|b| {
        b.rules
            .iter()
            .any(|r| matches!(r.what, ReadyWhat::Plants { .. }))
    });
    if !any_plants && old.plants.is_empty() {
        return;
    }
    let old_plants: HashMap<(u8, u32, u32), &MadePlant> =
        old.plants.iter().map(|p| ((p.kind, p.x, p.z), p)).collect();
    let hm = ground.heights;
    let s = hm.spacing();
    let (map_w, map_d) = scene.plants.dims();
    let (wx0, wx1) = span(x0, x1, s);
    let (wz0, wz1) = span(z0, z1, s);
    // Cells whose centre is inside the chunk's band.
    let first = |lo: f32| ((lo / CELL) - 0.5).ceil().max(0.0) as i64;
    let (cx0, cx1) = (first(wx0), first(wx1).min(map_w as i64));
    let (cz0, cz1) = (first(wz0), first(wz1).min(map_d as i64));
    let mut weights = Vec::new();
    let mut made_cells = Vec::new();
    for cz in cz0..cz1 {
        for cx in cx0..cx1 {
            let (wx, wz) = ((cx as f32 + 0.5) * CELL, (cz as f32 + 0.5) * CELL);
            let mut want = [0u8; KIND_COUNT];
            if any_plants && hm.contains(wx, wz) {
                let smp = ground.sample(wx, wz);
                biome_weights(ground, ready, &smp, &mut weights);
                for (b, &bw) in ready.iter().zip(&weights) {
                    if bw <= 0.0 {
                        continue;
                    }
                    for r in &b.rules {
                        if let ReadyWhat::Plants { kind, coverage } = r.what {
                            let v = (bw * coverage * ground.fit(&r.only, &smp) * 255.0).round();
                            want[kind] = want[kind].max(v.clamp(0.0, 255.0) as u8);
                        }
                    }
                }
            }
            for (k, kind) in PlantKind::ALL.iter().enumerate() {
                let cur = scene.plants.get(*kind, cx, cz);
                let key = (k as u8, cx as u32, cz as u32);
                let recorded = old_plants.get(&key);
                let before = match recorded {
                    Some(p) if p.made == cur => p.before,
                    Some(_) => continue,
                    None => cur,
                };
                let cell = |value| CellValue {
                    kind: k as u8,
                    x: cx as u32,
                    z: cz as u32,
                    value,
                };
                if want[k] == 0 {
                    if recorded.is_some() && cur != before {
                        plan.plants.cells.push(cell(before));
                    }
                    continue;
                }
                let new = before.max(want[k]);
                if new != cur {
                    plan.plants.cells.push(cell(new));
                }
                made_cells.push(MadePlant {
                    kind: k as u8,
                    x: cx as u32,
                    z: cz as u32,
                    before,
                    made: new,
                });
            }
        }
    }
    made_cells.sort_by_key(|p| (p.kind, p.z, p.x));
    rec.plants = made_cells;
}

#[allow(clippy::too_many_arguments)]
fn plan_objects(
    ground: &Ground,
    scene: &Scene,
    ready: &[ReadyBiome],
    chunk: usize,
    (x0, z0, x1, z1): Rect,
    old: &ChunkMade,
    rec: &mut ChunkMade,
    plan: &mut Plan,
) {
    let hm = ground.heights;
    let s = hm.spacing();
    // Objects placed last time and still as placed. One moved, resized or
    // deleted by hand is yours now, and the rules leave its slot alone.
    let mut removed: BTreeSet<Slot> = old.removed.iter().copied().collect();
    let mut kept: HashMap<Slot, Instance> = HashMap::new();
    for m in &old.objects {
        match scene.objects.get(m.object.id) {
            Some(now) if *now == m.object => {
                kept.insert(m.slot, m.object);
            }
            _ => {
                removed.insert(m.slot);
            }
        }
    }
    let (wx0, wx1) = span(x0, x1, s);
    let (wz0, wz1) = span(z0, z1, s);
    let mut weights = Vec::new();
    let mut wanted: Vec<(Slot, Instance)> = Vec::new();
    for (bi, b) in ready.iter().enumerate() {
        for r in &b.rules {
            let ReadyWhat::Objects {
                choices,
                chance,
                spacing,
                size,
                sink,
                follow_slope,
            } = &r.what
            else {
                continue;
            };
            let first = |lo: f32| (lo / spacing - 0.5).ceil() as i64;
            for sz in first(wz0)..first(wz1) {
                for sx in first(wx0)..first(wx1) {
                    let slot = Slot {
                        rule: r.id,
                        sx: sx as i32,
                        sz: sz as i32,
                    };
                    if removed.contains(&slot) {
                        continue;
                    }
                    let h = |n: u32| plant_hash(sx, sz, r.id, n);
                    if h(1000) >= *chance {
                        continue;
                    }
                    let px = (sx as f32 + 0.5 + (h(1) - 0.5) * 0.8) * spacing;
                    let pz = (sz as f32 + 0.5 + (h(2) - 0.5) * 0.8) * spacing;
                    if !hm.contains(px, pz) {
                        continue;
                    }
                    let smp = ground.sample(px, pz);
                    biome_weights(ground, ready, &smp, &mut weights);
                    let strength = weights[bi] * ground.fit(&r.only, &smp);
                    // The same roll as above, scaled by how well the spot fits.
                    if h(1000) >= *chance * strength {
                        continue;
                    }
                    let seed = (h(5).to_bits() as u64) << 32 | h(6).to_bits() as u64;
                    let Some(object) = weighted_pick(choices, &mut Rng::new(seed)) else {
                        continue;
                    };
                    wanted.push((
                        slot,
                        Instance {
                            id: 0,
                            object,
                            x: px,
                            z: pz,
                            sink: *sink,
                            yaw: h(3) * std::f32::consts::TAU,
                            follow_slope: *follow_slope,
                            scale: size.0 + (size.1 - size.0) * h(4),
                        },
                    ));
                }
            }
        }
    }
    for (slot, inst) in wanted {
        match kept.remove(&slot) {
            Some(old) if Instance { id: 0, ..old } == inst => {
                rec.objects.push(MadeObject { slot, object: old });
            }
            Some(old) => {
                plan.remove.push(old.id);
                plan.add.push(inst);
                plan.add_slots.push((chunk, slot));
            }
            None => {
                plan.add.push(inst);
                plan.add_slots.push((chunk, slot));
            }
        }
    }
    // Slots that no longer want an object.
    let mut gone: Vec<u64> = kept.values().map(|i| i.id).collect();
    gone.sort_unstable();
    plan.remove.extend(gone);
    rec.removed = removed.into_iter().collect();
}
