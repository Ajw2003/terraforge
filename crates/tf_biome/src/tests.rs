//! Done tests for the biome rules (docs/design/2026-12-19-biome-rules-design.md).

use crate::*;
use tf_foliage::{CellValue, FoliageDiff, FoliageMap, PlantKind};
use tf_scatter::Placements;
use tf_terrain::{ChunkGrid, Heightmap, PaintLayers};
use tf_water::WaterDoc;

const GRASS: usize = 0;
const DIRT: usize = 1;
const ROCK: usize = 2;

/// Flat ground for x < 64, a 45 degree ramp beyond it.
fn ground() -> Heightmap {
    let mut hm = Heightmap::flat(129, 129, 1.0);
    for z in 0..129 {
        for x in 64..129 {
            hm.set(x, z, (x - 64) as f32);
        }
    }
    hm
}

struct World {
    hm: Heightmap,
    fields: Fields,
    paint: PaintLayers,
    plants: FoliageMap,
    objects: Placements,
    made: Made,
    biomes: Biomes,
}

struct Names<'a>(&'a PaintLayers);

impl Resolve for Names<'_> {
    fn objects(&self, from: &ObjectSource) -> Option<Vec<(u32, f32)>> {
        match from {
            ObjectSource::Object(k) if k == "rock" => Some(vec![(1, 1.0)]),
            ObjectSource::Pool(p) if p == "trees" => Some(vec![(2, 50.0), (3, 50.0)]),
            _ => None,
        }
    }
    fn layer(&self, name: &str, id: u32) -> Option<usize> {
        (id != 0)
            .then(|| self.0.index_of(id))
            .flatten()
            .or_else(|| self.0.layers().iter().position(|l| l.name == name))
    }
}

fn biome(name: &str, grows: Conditions, rules: Vec<What>) -> Biome {
    Biome {
        id: 0,
        name: name.into(),
        color: [0; 3],
        on: true,
        grows,
        rules: rules
            .into_iter()
            .map(|what| Rule {
                id: 0,
                on: true,
                what,
                only: Conditions::default(),
            })
            .collect(),
    }
}

fn slope(from: f32, to: f32) -> Conditions {
    Conditions {
        slope: Some(Range::new(from, to)),
        ..Default::default()
    }
}

fn world() -> World {
    let hm = ground();
    let mut plants = FoliageMap::default();
    plants.ensure_covers(hm.size());
    let mut biomes = Biomes::default();
    biomes.add(biome(
        "Steep",
        slope(30.0, 90.0),
        vec![
            What::paint("Rock", 100.0),
            What::objects(ObjectSource::Object("rock".into()), 5.0, 4.0),
        ],
    ));
    biomes.add(biome(
        "Flat",
        slope(0.0, 10.0),
        vec![
            What::paint("Dirt", 100.0),
            What::plants("short_grass", 80.0),
            What::objects(ObjectSource::Pool("trees".into()), 2.0, 6.0),
        ],
    ));
    World {
        fields: Fields::build(&hm, &WaterDoc::default()),
        paint: PaintLayers::for_heightmap(&hm),
        plants,
        objects: Placements::default(),
        made: Made::default(),
        hm,
        biomes,
    }
}

impl World {
    fn all(&self) -> Vec<usize> {
        (0..ChunkGrid::for_heightmap(&self.hm).count()).collect()
    }

    fn plan(&self, chunks: &[usize]) -> Plan {
        plan(
            &self.biomes,
            &Ground {
                heights: &self.hm,
                fields: &self.fields,
                masks: &NoMasks,
            },
            &Scene {
                paint: &self.paint,
                plants: &self.plants,
                objects: &self.objects,
                made: &self.made,
            },
            &Names(&self.paint),
            chunks,
        )
    }

    fn run(&mut self, chunks: &[usize]) -> Applied {
        self.made.fit_to(self.hm.width(), self.hm.depth());
        let p = self.plan(chunks);
        p.apply(
            &mut self.paint,
            &mut self.plants,
            &mut self.objects,
            &mut self.made,
        )
    }

    fn run_all(&mut self) -> Applied {
        let all = self.all();
        self.run(&all)
    }
}

#[test]
fn flat_ground_gets_the_flat_biome_and_steep_ground_the_steep_one() {
    let mut w = world();
    w.run_all();
    assert!(w.paint.weight(DIRT, 20, 20) > 0.99);
    assert!(w.paint.weight(ROCK, 100, 20) > 0.99);
    assert!(w.plants.get(PlantKind::ShortGrass, 20, 20) >= 200);
    assert_eq!(w.plants.get(PlantKind::ShortGrass, 100, 20), 0);
    let rocks = w.objects.iter().filter(|i| i.object == 1).count();
    let trees = w.objects.iter().filter(|i| i.object >= 2).count();
    assert!(rocks > 50, "{rocks} rocks");
    assert!(trees > 10, "{trees} trees");
    assert!(
        w.objects
            .iter()
            .filter(|i| i.object == 1)
            .all(|i| i.x > 60.0)
    );
    assert!(
        w.objects
            .iter()
            .filter(|i| i.object >= 2)
            .all(|i| i.x < 68.0)
    );
}

#[test]
fn the_biome_higher_in_the_list_wins_where_both_fit() {
    let mut w = world();
    w.biomes = Biomes::default();
    w.biomes.add(biome(
        "First",
        Conditions::default(),
        vec![What::paint("Rock", 100.0)],
    ));
    w.biomes.add(biome(
        "Second",
        Conditions::default(),
        vec![What::paint("Dirt", 100.0)],
    ));
    w.run_all();
    assert!(w.paint.weight(ROCK, 20, 20) > 0.99);
    assert_eq!(w.paint.weight(DIRT, 20, 20), 0.0);
}

#[test]
fn borders_between_biomes_fade() {
    let mut w = world();
    w.biomes = Biomes::default();
    let height = |from, to| Conditions {
        height: Some(Range::new(from, to)),
        ..Default::default()
    };
    w.biomes.add(biome(
        "Low",
        height(-100.0, 20.0),
        vec![What::paint("Dirt", 100.0)],
    ));
    w.biomes.add(biome(
        "High",
        Conditions::default(),
        vec![What::paint("Rock", 100.0)],
    ));
    w.run_all();
    // Height 21 m (x = 85) is half way across the 2 m edge.
    let (dirt, rock) = (w.paint.weight(DIRT, 85, 5), w.paint.weight(ROCK, 85, 5));
    assert!(dirt > 0.2 && rock > 0.2, "dirt {dirt}, rock {rock}");
    assert!(w.paint.weight(DIRT, 70, 5) > 0.99);
    assert!(w.paint.weight(ROCK, 100, 5) > 0.99);
}

#[test]
fn the_same_ground_always_gives_the_same_result() {
    let mut a = world();
    let mut b = world();
    a.run_all();
    // Chunks in another order and one at a time.
    for c in b.all().into_iter().rev() {
        b.run(&[c]);
    }
    assert_eq!(a.paint, b.paint);
    assert_eq!(a.plants, b.plants);
    let key = |p: &Placements| {
        let mut v: Vec<_> = p
            .iter()
            .map(|i| (i.object, i.x.to_bits(), i.z.to_bits(), i.scale.to_bits()))
            .collect();
        v.sort_unstable();
        v
    };
    assert_eq!(key(&a.objects), key(&b.objects));
}

#[test]
fn running_again_on_unchanged_ground_changes_nothing() {
    let mut w = world();
    w.run_all();
    let made = w.made.clone();
    let again = w.plan(&w.all());
    assert!(again.changes_nothing());
    let objects = w.objects.clone();
    w.run_all();
    assert_eq!(w.objects, objects);
    assert_eq!(w.made, made);
}

#[test]
fn moving_paint_layers_keeps_the_rules_paint_theirs() {
    let mut w = world();
    w.run_all();
    assert!(w.paint.move_layer(0, 3));
    assert!(w.plan(&w.all()).changes_nothing());
    // Turning the biomes off still gives back the paint from before.
    w.biomes.list.iter_mut().for_each(|b| b.on = false);
    w.run_all();
    let grass = w
        .paint
        .layers()
        .iter()
        .position(|l| l.name == "Grass")
        .unwrap();
    assert!(w.paint.weight(grass, 20, 20) > 0.99);
    assert!(w.paint.weight(grass, 100, 20) > 0.99);
}

#[test]
fn a_rule_follows_its_layer_by_id_when_the_layer_is_renamed() {
    let mut w = world();
    let dirt_id = w.paint.layers()[DIRT].id;
    for r in &mut w.biomes.list[1].rules {
        if let What::Paint { layer_id, .. } = &mut r.what {
            *layer_id = dirt_id;
        }
    }
    w.run_all();
    w.paint.layer_mut(DIRT).name = "Mud".into();
    let p = w.plan(&w.all());
    assert!(p.missing.is_empty(), "{:?}", p.missing);
    assert!(p.changes_nothing());
}

#[test]
fn hand_edits_survive_a_rerun() {
    let mut w = world();
    w.run_all();
    // Paint a flat point back to grass by hand.
    let grass = {
        let mut v = vec![0u16; w.paint.layers().len()];
        v[GRASS] = u16::MAX;
        v
    };
    w.paint.blend_point_toward(20, 20, &grass, 1.0);
    // Paint flowers and remove grass in one cell by hand.
    w.plants.swap(FoliageDiff {
        cells: vec![
            CellValue {
                kind: PlantKind::Wildflowers.index() as u8,
                x: 30,
                z: 30,
                value: 255,
            },
            CellValue {
                kind: PlantKind::ShortGrass.index() as u8,
                x: 31,
                z: 30,
                value: 10,
            },
        ],
    });
    // Move one object and delete another.
    let ids: Vec<u64> = w.objects.iter().map(|i| i.id).collect();
    let (moved, deleted) = (ids[0], ids[1]);
    w.objects.get_mut(moved).unwrap().x += 0.5;
    let moved_to = *w.objects.get(moved).unwrap();
    w.objects.retain_mut(|i| i.id != deleted);
    let count = w.objects.len();

    w.run_all();

    assert!(w.paint.weight(GRASS, 20, 20) > 0.99, "hand paint kept");
    assert_eq!(w.plants.get(PlantKind::Wildflowers, 30, 30), 255);
    assert_eq!(w.plants.get(PlantKind::ShortGrass, 31, 30), 10);
    assert_eq!(w.objects.get(moved), Some(&moved_to));
    assert!(w.objects.get(deleted).is_none());
    assert_eq!(w.objects.len(), count, "the deleted slot stays empty");
    // The record no longer claims the moved object.
    assert!(w.made.object_ids().all(|id| id != moved));
}

#[test]
fn a_run_touches_only_the_chunks_it_is_given() {
    let mut w = world();
    let before = w.paint.clone();
    let grid = ChunkGrid::for_heightmap(&w.hm);
    w.run(&[0]);
    let (_, _, x1, z1) = grid.owned(0);
    assert!(w.paint.weight(DIRT, 5, 5) > 0.99);
    assert_eq!(
        w.paint.point_weights(x1 + 5, z1 + 5),
        before.point_weights(x1 + 5, z1 + 5)
    );
    // Slots belong to the chunk their centre is in; an object may be
    // nudged up to 0.4 of its spacing (6 m here) past the edge.
    let edge = |v: usize| (v + 1) as f32 + 2.5;
    assert!(w.objects.iter().all(|i| i.x < edge(x1) && i.z < edge(z1)));
}

#[test]
fn reshaped_ground_gets_the_rules_that_now_fit() {
    let mut w = world();
    w.run_all();
    // Flatten the ramp: it is flat ground now.
    for z in 0..129 {
        for x in 64..129 {
            w.hm.set(x, z, 0.0);
        }
    }
    w.fields = Fields::build(&w.hm, &WaterDoc::default());
    w.run_all();
    assert!(w.paint.weight(DIRT, 100, 20) > 0.99);
    assert_eq!(w.objects.iter().filter(|i| i.object == 1).count(), 0);
    assert!(w.plants.get(PlantKind::ShortGrass, 100, 20) >= 200);
}

#[test]
fn ground_no_biome_fits_goes_back_to_how_it_was() {
    let mut w = world();
    w.run_all();
    w.biomes.list.iter_mut().for_each(|b| b.on = false);
    w.run_all();
    assert_eq!(w.paint, PaintLayers::for_heightmap(&w.hm));
    assert!(
        w.plants
            .layer(PlantKind::ShortGrass)
            .iter()
            .all(|&v| v == 0)
    );
    assert!(w.objects.is_empty());
}

#[test]
fn apply_then_undo_restores_everything() {
    let mut w = world();
    let (plants, objects) = (w.plants.clone(), w.objects.clone());
    w.made.fit_to(w.hm.width(), w.hm.depth());
    let made = w.made.clone();
    let applied = w.run_all();
    let redo_plants = w.plants.swap(applied.plants);
    let redo_made = applied.made.swap(&mut w.made);
    assert_eq!(w.plants, plants);
    assert_eq!(w.made, made);
    // Objects are undone by the app from a whole copy.
    assert!(objects.is_empty());
    // And redo brings the rules' output back.
    w.plants.swap(redo_plants);
    redo_made.swap(&mut w.made);
    assert!(w.plants.get(PlantKind::ShortGrass, 20, 20) >= 200);
    assert!(!w.made.is_empty());
}

#[test]
fn a_rule_whose_object_is_missing_is_skipped_and_reported() {
    let mut w = world();
    w.biomes.add_rule(
        1,
        What::objects(ObjectSource::Object("builtin:missing".into()), 1.0, 4.0),
    );
    w.biomes.add_rule(1, What::paint("Lava", 100.0));
    let p = w.plan(&w.all());
    assert_eq!(p.missing.len(), 2, "{:?}", p.missing);
    assert!(p.missing[0].contains("builtin:missing"));
    assert!(!p.paint.is_empty(), "the other rules still run");
}

#[test]
fn a_mask_rule_waits_for_a_mask_source() {
    struct All;
    impl MaskSource for All {
        fn value(&self, _: &str, _: f32, _: f32) -> Option<f32> {
            Some(100.0)
        }
    }
    let mut w = world();
    w.biomes = Biomes::default();
    w.biomes.add(biome(
        "Masked",
        Conditions {
            mask: Some(MaskRange {
                name: "rivers".into(),
                range: Range::new(50.0, 100.0),
            }),
            ..Default::default()
        },
        vec![What::paint("Rock", 100.0)],
    ));
    assert!(w.plan(&w.all()).paint.is_empty());
    let p = plan(
        &w.biomes,
        &Ground {
            heights: &w.hm,
            fields: &w.fields,
            masks: &All,
        },
        &Scene {
            paint: &w.paint,
            plants: &w.plants,
            objects: &w.objects,
            made: &w.made,
        },
        &Names(&w.paint),
        &[0],
    );
    assert!(!p.paint.is_empty());
}

#[test]
fn the_built_in_presets_run() {
    let mut w = world();
    w.biomes = Biomes::default();
    for p in &PRESETS {
        w.biomes.add((p.make)());
    }
    let p = w.plan(&w.all());
    // The test scene has no "builtin:" objects, so those rules are reported.
    assert!(p.missing.iter().any(|m| m.contains("builtin:")));
    assert!(!p.paint.is_empty());
    assert!(!p.plants.cells.is_empty());
}

#[test]
fn the_record_saves_and_opens() {
    let mut w = world();
    w.run_all();
    let back = Made::from_bytes(&w.made.to_bytes()).unwrap();
    assert_eq!(back, w.made);
}
