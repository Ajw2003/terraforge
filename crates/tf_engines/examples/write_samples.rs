//! Writes the Godot, Unreal and USD exports of a small sample scene, for
//! checking them with each tool's own reader:
//!
//! cargo run -p tf_engines --example write_samples -- <folder>

use tf_assets::Library;
use tf_core::glam::{Quat, Vec3};
use tf_engines::{ObjectPhysics, Scene, SceneInstance, SceneObject, godot, unreal, usd};
use tf_terrain::{Heightmap, PaintLayers};

fn main() -> std::io::Result<()> {
    let out = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| tf_engines::export_folder("samples"));
    let mut terrain = Heightmap::flat(33, 17, 2.0);
    for z in 0..terrain.depth() {
        for x in 0..terrain.width() {
            terrain.set(x, z, (x as f32 * 0.3).sin() * 3.0 + z as f32 * 0.5);
        }
    }
    let mut paint = PaintLayers::for_heightmap(&terrain);
    paint.auto_paint(&terrain);
    let library = Library::with_builtins();
    let pine = library.by_key("builtin:pine_tree").expect("pine tree");
    let rock = library
        .iter()
        .find(|a| a.key.contains("rock"))
        .expect("a rock");
    let scene = Scene {
        terrain: &terrain,
        paint: &paint,
        objects: vec![
            SceneObject {
                key: pine.key.clone(),
                name: pine.name.clone(),
                stem: "pine_tree".into(),
                mesh: &pine.mesh,
                physics: ObjectPhysics::for_mesh(
                    &tf_physics::Settings::for_plant(true),
                    &pine.mesh,
                ),
            },
            SceneObject {
                key: rock.key.clone(),
                name: rock.name.clone(),
                stem: tf_engines::file_safe(rock.key.trim_start_matches("builtin:")),
                mesh: &rock.mesh,
                physics: ObjectPhysics::for_mesh(&tf_physics::Settings::default(), &rock.mesh),
            },
        ],
        instances: vec![
            SceneInstance {
                id: 1,
                object: 0,
                position: Vec3::new(10.0, terrain.sample(10.0, 8.0), 8.0),
                rotation: Quat::IDENTITY,
                scale: 1.0,
            },
            SceneInstance {
                id: 2,
                object: 0,
                position: Vec3::new(40.0, terrain.sample(40.0, 20.0), 20.0),
                rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                scale: 2.0,
            },
            SceneInstance {
                id: 3,
                object: 1,
                position: Vec3::new(30.0, terrain.sample(30.0, 10.0), 10.0),
                rotation: Quat::from_rotation_arc(Vec3::Y, Vec3::new(0.3, 1.0, 0.1).normalize())
                    * Quat::from_rotation_y(0.7),
                scale: 0.5,
            },
        ],
        sounds: Vec::new(),
        ambience: Vec::new(),
    };
    for (name, written) in [
        ("godot", godot::write(&scene, &out.join(godot::FOLDER))?),
        ("unreal", unreal::write(&scene, &out.join(unreal::FOLDER))?),
        ("usd", usd::write(&scene, &out.join(usd::FOLDER))?),
    ] {
        println!("{name}: {} files. {}", written.files.len(), written.note);
        for p in written.problems {
            println!("  note: {p}");
        }
    }
    Ok(())
}
