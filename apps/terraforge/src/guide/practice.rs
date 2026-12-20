//! Practice scenes: made by code when you ask for one, not shipped as
//! files, so they always open in the current version of TerraForge.

use super::Practice;
use crate::app::EditorApp;
use tf_terrain::PaintLayers;

/// The new scene as it is: hills, painted by slope.
pub static HILLS: Practice = Practice {
    what: "Fresh hills, painted by slope. Nothing else in it yet.",
    build: |_| {},
};

/// Hills with a dry bowl in the middle, for water.
pub static VALLEY: Practice = Practice {
    what: "Hills with a dry valley in the middle, ready to fill with water.",
    build: |a| dig_valley(a, 0.22, 14.0),
};

/// A cube in Model mode, for texture painting.
pub static CUBE: Practice = Practice {
    what: "A cube in Model mode, ready to paint.",
    build: |a| {
        a.set_mode(crate::layout::Mode::Model);
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 2.0 });
        a.history = Default::default();
    },
};

/// A heightmap picture beside TerraForge's other folders, to bring in.
pub static HEIGHTMAP: Practice = Practice {
    what: "Writes a sample heightmap, practice/sample-heightmap.png, in TerraForge's folder for you to bring in.",
    build: |a| {
        let mut hm = tf_terrain::Heightmap::flat(129, 129, 2.0);
        tf_terrain::add_hills(&mut hm, 7, 1.0);
        let dir = a.project.work_dir.join("practice");
        let written = tf_terrain::to_png16(&hm)
            .map_err(std::io::Error::other)
            .and_then(|png| {
                std::fs::create_dir_all(&dir)?;
                std::fs::write(dir.join("sample-heightmap.png"), png)
            });
        if let Err(e) = written {
            a.notices.push(format!(
                "Could not write the sample heightmap in {}: {e}",
                dir.display()
            ));
        }
    },
};

/// Lower a round valley in the middle of the terrain: `radius` is a share
/// of the terrain's width, `depth` in metres. Paint follows the new slopes.
pub fn dig_valley(a: &mut EditorApp, radius: f32, depth: f32) {
    let (w, d) = (a.terrain.width(), a.terrain.depth());
    let (cx, cz) = (w as f32 / 2.0, d as f32 / 2.0);
    let r = radius * w as f32;
    for z in 0..d {
        for x in 0..w {
            let dist = ((x as f32 - cx).powi(2) + (z as f32 - cz).powi(2)).sqrt();
            if dist < r {
                let t = dist / r;
                let h = a.terrain.get(x, z) - depth * (1.0 - t * t);
                a.terrain.set(x, z, h);
            }
        }
    }
    a.paint = PaintLayers::for_heightmap(&a.terrain);
    a.paint.auto_paint(&a.terrain);
    a.terrain_changed_shape();
    crate::app::frame_camera(&mut a.camera, &a.terrain);
}
