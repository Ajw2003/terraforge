//! `water.json` for the Unity companion package.

use crate::{WaterDoc, WaterShape, build_mesh};
use serde_json::json;
use tf_terrain::Heightmap;

pub const WATER_FORMAT: &str = "terraforge-water";
pub const WATER_VERSION: u32 = 1;

/// Every lake and river as `water.json` text (format in docs/WATER.md),
/// plus the names of bodies left out because they no longer fit the
/// terrain (for example a lake whose spot is now dry ground).
///
/// Positions are TerraForge space, like every TerraForge file: the Unity
/// side converts with Unity = (-x, y, z).
pub fn water_json(doc: &WaterDoc, hm: &Heightmap) -> (String, Vec<String>) {
    let mut bodies = Vec::new();
    let mut skipped = Vec::new();
    for body in &doc.bodies {
        let Ok(mesh) = build_mesh(body, hm) else {
            skipped.push(body.name.clone());
            continue;
        };
        if mesh.is_empty() {
            skipped.push(body.name.clone());
            continue;
        }
        let (kind, level) = match &body.shape {
            WaterShape::Lake(l) => ("lake", l.level),
            WaterShape::River(r) => ("river", r.points.first().map_or(0.0, |p| p.surface)),
        };
        let flat = |f: &dyn Fn(&crate::WaterVertex) -> Vec<f32>| -> Vec<f32> {
            mesh.vertices.iter().flat_map(f).collect()
        };
        bodies.push(json!({
            "id": body.id,
            "name": body.name,
            "kind": kind,
            "level": level,
            "look": body.look,
            "mesh": {
                "positions": flat(&|v| v.position.to_vec()),
                "flow": flat(&|v| v.flow.to_vec()),
                "depth": flat(&|v| vec![v.depth]),
                "indices": mesh.indices,
            },
        }));
    }
    let root = json!({
        "format": WATER_FORMAT,
        "version": WATER_VERSION,
        "axes": "TerraForge space (right-handed, Y up). Unity = (-x, y, z); flip the triangle winding too.",
        "bodies": bodies,
    });
    (
        serde_json::to_string_pretty(&root).expect("water json"),
        skipped,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lake, WaterLook};
    use tf_core::glam::Vec2;

    #[test]
    fn writes_bodies_in_terraforge_space_and_skips_dry_lakes() {
        let mut hm = Heightmap::flat(17, 17, 1.0);
        for z in 0..17 {
            for x in 0..17 {
                hm.set(
                    x,
                    z,
                    Vec2::new(x as f32 - 8.0, z as f32 - 8.0).length() * 0.5,
                );
            }
        }
        let mut doc = WaterDoc::default();
        doc.add(
            WaterShape::Lake(Lake {
                level: 2.0,
                seed: Vec2::new(8.0, 8.0),
            }),
            WaterLook::default(),
        );
        doc.add(
            WaterShape::Lake(Lake {
                level: 0.5,
                seed: Vec2::new(1.0, 1.0),
            }),
            WaterLook::default(),
        );
        let (text, skipped) = water_json(&doc, &hm);
        assert_eq!(skipped, vec!["Lake 2".to_string()]);
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["format"], WATER_FORMAT);
        assert_eq!(v["version"], 1);
        let b = &v["bodies"][0];
        assert_eq!(b["kind"], "lake");
        assert_eq!(b["look"]["style"], "realistic");
        let pos = b["mesh"]["positions"].as_array().unwrap();
        let n = pos.len() / 3;
        assert_eq!(b["mesh"]["flow"].as_array().unwrap().len(), n * 2);
        assert_eq!(b["mesh"]["depth"].as_array().unwrap().len(), n);
        // Not flipped: every x is inside the terrain (0..16), not negative.
        assert!(
            pos.chunks(3)
                .all(|p| (0.0..=16.0).contains(&p[0].as_f64().unwrap()))
        );
    }
}
