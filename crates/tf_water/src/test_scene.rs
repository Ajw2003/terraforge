//! The small scene the Unity test project (`unity/TestProject`) is built from: a 64 m square of
//! ground with a lake in a bowl and a river down a valley. The exporter tests write it to the
//! test project's samples, and `tf_render`'s `unity_reference` example renders it in every look,
//! so the Unity check has TerraForge's own pictures to compare with.

use crate::{Lake, River, WaterDoc, WaterShape, preset};
use tf_core::glam::Vec2;
use tf_terrain::Heightmap;

/// Colour of the test project's ground material (linear RGB), plain so the water and the look
/// are easy to see against it.
pub const GROUND_COLOR: [f32; 3] = [0.42, 0.38, 0.26];

/// 64 m square: a bowl that holds a lake, and a valley a river runs down.
pub fn ground() -> Heightmap {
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

pub fn scene(ink: bool) -> (WaterDoc, Heightmap) {
    let mut hm = ground();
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
