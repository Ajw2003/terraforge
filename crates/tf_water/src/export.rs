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

/// The sample lake, river and ground in the Unity test project
/// (unity/TestProject/Assets/TerraForgeSamples), written by a test so they
/// always come from TerraForge's own export. After changing the export, run
///   TF_UPDATE_UNITY=1 cargo test -p tf_water
/// to write them again.
#[cfg(test)]
mod unity_samples {
    use super::*;
    use crate::{Lake, River, preset};
    use tf_core::glam::Vec2;

    const DIR: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../unity/TestProject/Assets/TerraForgeSamples"
    );

    /// 64 m square: a bowl that holds a lake, and a valley a river runs down.
    fn sample_ground() -> Heightmap {
        let n = 65;
        let mut hm = Heightmap::flat(n, n, 1.0);
        for z in 0..n {
            for x in 0..n {
                let p = Vec2::new(x as f32, z as f32);
                // Gentle rise towards the far corner, so the river has somewhere to run.
                let mut h = 3.0 + (x as f32 + z as f32) * 0.02;
                // The bowl, 2.5 m deep in the middle.
                let bowl = (p.distance(Vec2::new(22.0, 42.0)) / 14.0).min(1.0);
                h -= 2.5 * (1.0 - bowl * bowl);
                // The valley along z = 14.
                let valley = ((z as f32 - 14.0).abs() / 6.0).min(1.0);
                h -= 1.2 * (1.0 - valley * valley);
                hm.set(x, z, (h * 1000.0).round() / 1000.0);
            }
        }
        hm
    }

    fn sample_water(ink: bool) -> (WaterDoc, Heightmap) {
        let mut hm = sample_ground();
        let lake_look = preset(if ink {
            "Stylised ink water"
        } else {
            "Calm lake"
        })
        .expect("preset")
        .look();
        let river_look = preset(if ink { "Stylised ink water" } else { "River" })
            .expect("preset")
            .look();
        let river = River::fit(
            &[
                Vec2::new(60.0, 14.0),
                Vec2::new(40.0, 15.0),
                Vec2::new(20.0, 13.0),
                Vec2::new(4.0, 14.0),
            ],
            4.0,
            0.8,
            &hm,
        );
        river.carve(&mut hm);
        let mut doc = WaterDoc::default();
        doc.add(
            WaterShape::Lake(Lake {
                level: 3.4,
                seed: Vec2::new(22.0, 42.0),
            }),
            lake_look,
        );
        doc.add(WaterShape::River(river), river_look);
        (doc, hm)
    }

    fn ground_json(hm: &Heightmap) -> String {
        let heights: Vec<f32> = hm
            .heights()
            .iter()
            .map(|h| (h * 1000.0).round() / 1000.0)
            .collect();
        let root = json!({
            "format": "terraforge-test-ground",
            "axes": "TerraForge space, like water.json: point (x, z) is at (x * spacing, height, z * spacing). Unity = (-x, y, z).",
            "width": hm.width(),
            "depth": hm.depth(),
            "spacing": hm.spacing(),
            "heights": heights,
        });
        serde_json::to_string(&root).expect("ground json") + "\n"
    }

    /// Numbers may differ in the last digits between machines; anything
    /// else must match exactly.
    fn same(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        use serde_json::Value::*;
        match (a, b) {
            (Number(x), Number(y)) => {
                (x.as_f64().unwrap_or(f64::NAN) - y.as_f64().unwrap_or(f64::NAN)).abs() < 1e-3
            }
            (Array(x), Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Object(x), Object(y)) => {
                x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
            }
            _ => a == b,
        }
    }

    fn check(name: &str, want: &str) {
        let path = format!("{DIR}/{name}");
        if std::env::var_os("TF_UPDATE_UNITY").is_some() {
            std::fs::create_dir_all(DIR).expect("make the samples folder");
            std::fs::write(&path, want).expect("write the sample");
        }
        let have = std::fs::read_to_string(&path).unwrap_or_default();
        let ok = match (
            serde_json::from_str::<serde_json::Value>(&have),
            serde_json::from_str::<serde_json::Value>(want),
        ) {
            (Ok(h), Ok(w)) => same(&h, &w),
            _ => false,
        };
        assert!(
            ok,
            "unity/TestProject/Assets/TerraForgeSamples/{name} is out of date: run TF_UPDATE_UNITY=1 cargo test -p tf_water"
        );
    }

    #[test]
    fn unity_test_project_samples_match() {
        let (doc, hm) = sample_water(false);
        let (water, skipped) = water_json(&doc, &hm);
        assert!(skipped.is_empty(), "left out: {skipped:?}");
        let (ink_doc, ink_hm) = sample_water(true);
        let (ink, skipped) = water_json(&ink_doc, &ink_hm);
        assert!(skipped.is_empty(), "left out: {skipped:?}");
        let v: serde_json::Value = serde_json::from_str(&water).unwrap();
        assert_eq!(v["bodies"].as_array().unwrap().len(), 2);
        assert_eq!(v["bodies"][1]["kind"], "river");
        check("water.json", &(water + "\n"));
        check("water-ink.json", &(ink + "\n"));
        check("ground.json", &ground_json(&hm));
    }
}
