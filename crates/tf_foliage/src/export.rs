//! Plants for Unity (or any other engine): one JSON file with every plant
//! mesh, every plant's place, and the numbers the sway and weather shading
//! use. The format is written up in `docs/FOLIAGE.md`.

use crate::instances::{FoliageCache, SINK};
use crate::kinds::PlantKind;
use crate::map::CELL;
use crate::sway::MAX_LEAN;
use serde::Serialize;

pub const FORMAT: &str = "terraforge-plants";
pub const VERSION: u32 = 1;

/// Field order of each plant in `PlantsOfKind::data`.
pub const INSTANCE_FIELDS: [&str; 7] = ["x", "y", "z", "yaw", "scale", "phase", "shade"];

#[derive(Serialize, Debug)]
pub struct PlantsFile {
    pub format: &'static str,
    pub version: u32,
    /// Plain-words reminder of the coordinate rules; see docs/FOLIAGE.md.
    pub coordinates: &'static str,
    /// Metres per coverage cell.
    pub cell_size: f32,
    /// Metres each plant's root sits below the ground.
    pub sink: f32,
    pub sway: SwayNumbers,
    pub kinds: Vec<PlantsOfKind>,
}

/// Constants of `sway_offset` in sway.wgsl.
#[derive(Serialize, Debug)]
pub struct SwayNumbers {
    pub max_lean: f32,
}

#[derive(Serialize, Debug)]
pub struct PlantsOfKind {
    pub id: &'static str,
    pub label: &'static str,
    /// Wind speed (m/s) at which the top leans half of `max_lean`.
    pub stiffness: f32,
    /// Metres; small plants shrink to nothing toward this distance. 0 = never.
    pub fade_distance: f32,
    /// Placement from coverage (docs/FOLIAGE.md): metres per slot.
    pub slot: f32,
    /// Plants per slot at full coverage.
    pub per_slot: f32,
    /// How far from the slot centre a plant may sit, as a share of the slot.
    pub jitter: f32,
    pub min_scale: f32,
    pub max_scale: f32,
    pub mesh: MeshData,
    pub count: usize,
    pub fields: [&'static str; 7],
    /// `count` x 7 numbers, in `fields` order.
    pub data: Vec<f32>,
}

/// Flat-shaded triangle list: every 3 vertices make a triangle, no index list.
#[derive(Serialize, Debug)]
pub struct MeshData {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    /// Linear RGB.
    pub colors: Vec<f32>,
    /// 0 at the root, 1 at the top.
    pub bend: Vec<f32>,
}

/// Everything in `cache` (call `rebuild` first) as a [`PlantsFile`].
pub fn plants_file(cache: &FoliageCache) -> PlantsFile {
    let (all, ranges) = cache.gather();
    let kinds = PlantKind::ALL
        .into_iter()
        .map(|kind| {
            let mesh = kind.mesh();
            let plants =
                &all[ranges[kind.index()].start as usize..ranges[kind.index()].end as usize];
            let mut data = Vec::with_capacity(plants.len() * 7);
            for p in plants {
                data.extend_from_slice(&[
                    p.position[0],
                    p.position[1],
                    p.position[2],
                    p.yaw,
                    p.scale,
                    p.phase,
                    p.shade,
                ]);
            }
            let (min_scale, max_scale) = kind.size_range();
            PlantsOfKind {
                id: kind.id(),
                label: kind.label(),
                stiffness: kind.stiffness(),
                fade_distance: kind.fade_distance(),
                slot: kind.slot(),
                per_slot: kind.per_slot(),
                jitter: kind.jitter(),
                min_scale,
                max_scale,
                mesh: MeshData {
                    positions: mesh.iter().flat_map(|v| v.position).collect(),
                    normals: mesh.iter().flat_map(|v| v.normal).collect(),
                    colors: mesh.iter().flat_map(|v| v.color).collect(),
                    bend: mesh.iter().map(|v| v.bend).collect(),
                },
                count: plants.len(),
                fields: INSTANCE_FIELDS,
                data,
            }
        })
        .collect();
    PlantsFile {
        format: FORMAT,
        version: VERSION,
        coordinates: "TerraForge world: metres, Y up, right-handed, terrain corner at (0,0,0) growing along +X and +Z. \
                      Yaw turns mesh (x, z) into (x cos - z sin, x sin + z cos). In Unity: position (-x, y, z) and Euler(0, yaw in degrees, 0); plant yaw keeps its sign.",
        cell_size: CELL,
        sink: SINK,
        sway: SwayNumbers { max_lean: MAX_LEAN },
        kinds,
    }
}

pub fn plants_json(cache: &FoliageCache) -> String {
    serde_json::to_string(&plants_file(cache)).expect("plain numbers always serialise")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::Mix;
    use crate::map::{Dab, FoliageMap, StrokeRecord, paint};
    use tf_core::glam::Vec2;
    use tf_terrain::Heightmap;

    #[test]
    fn export_holds_every_plant_and_mesh() {
        let ground = Heightmap::flat(65, 65, 1.0);
        let mut map = FoliageMap::default();
        let dab = Dab {
            center: Vec2::splat(30.0),
            radius: 6.0,
            mix: Mix::default().with(PlantKind::Fern, 1.0),
            remove: false,
            max_slope: 45.0,
            speed: 100.0,
        };
        paint(&mut map, &ground, &dab, 1.0, &mut StrokeRecord::default());
        let mut cache = FoliageCache::default();
        cache.rebuild(&map, &ground);

        let json: serde_json::Value = serde_json::from_str(&plants_json(&cache)).unwrap();
        assert_eq!(json["format"], FORMAT);
        let kinds = json["kinds"].as_array().unwrap();
        assert_eq!(kinds.len(), PlantKind::ALL.len());
        let fern = kinds.iter().find(|k| k["id"] == "fern").unwrap();
        let count = fern["count"].as_u64().unwrap() as usize;
        assert_eq!(count, cache.total());
        assert_eq!(fern["data"].as_array().unwrap().len(), count * 7);
        let verts = fern["mesh"]["bend"].as_array().unwrap().len();
        assert_eq!(
            fern["mesh"]["positions"].as_array().unwrap().len(),
            verts * 3
        );
        assert_eq!(verts % 3, 0);
    }
}
