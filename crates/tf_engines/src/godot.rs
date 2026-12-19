//! Godot 4 export: a scene file (`.tscn`) that puts the ground and every
//! placed object where TerraForge has them, with collision for the ground.
//!
//! Godot uses the same axes as TerraForge (metres, +Y up, right-handed) and
//! imports `.glb` files without turning them, so nothing is converted.
//!
//! The folder can go anywhere inside a Godot project: the scene refers to its
//! files by paths relative to itself, which Godot 4 reads.

use std::fmt::Write as _;
use std::path::Path;

use tf_assets::write_glb;
use tf_core::glam::{Mat3, Vec3};
use tf_physics::{Moves, Resolved};

use crate::grid::{ground_mesh, layer_masks_grid, pack16, png8, png16, raw16};
use crate::{ObjectPhysics, Scene, SceneInstance, SceneObject, Written, file_safe, num, rel};

pub const FOLDER: &str = "godot_scene";
pub const SCENE_FILE: &str = "terraforge_scene.tscn";
pub const GROUND_MESH: &str = "ground/ground.glb";
pub const GROUND_SHAPE: &str = "ground/ground_shape.tres";
pub const HEIGHTMAP_R16: &str = "ground/heightmap.r16";
pub const HEIGHTMAP_PNG: &str = "ground/heightmap.png";
pub const README: &str = "README-godot.txt";

/// Write the Godot folder into `dir`.
pub fn write(scene: &Scene, dir: &Path) -> std::io::Result<Written> {
    let mut out = Written::default();
    let hm = scene.terrain;

    out.save(
        dir.join(GROUND_MESH),
        write_glb(&ground_mesh(hm, scene.paint), "Ground"),
    )?;
    out.save(dir.join(GROUND_SHAPE), ground_shape(scene))?;

    let (lo, hi) = hm.range();
    let packed = pack16(hm.heights(), lo, hi);
    out.save(dir.join(HEIGHTMAP_R16), raw16(&packed))?;
    out.save(
        dir.join(HEIGHTMAP_PNG),
        png16(&packed, hm.width(), hm.depth())?,
    )?;
    let masks = layer_masks_grid(hm, scene.paint, hm.width(), hm.depth());
    let mut mask_files = Vec::new();
    for (i, (layer, mask)) in scene.paint.layers().iter().zip(&masks).enumerate() {
        let file = format!("ground/layer_{}_{}.png", i + 1, file_safe(&layer.name));
        out.save(dir.join(&file), png8(mask, hm.width(), hm.depth())?)?;
        mask_files.push((layer.name.clone(), file));
    }

    for o in &scene.objects {
        out.save(dir.join(mesh_file(&o.stem)), write_glb(o.mesh, &o.name))?;
    }
    for s in &scene.sounds {
        out.save(dir.join(sound_file(&s.file)), s.bytes.clone())?;
    }
    for a in &scene.ambience {
        out.save(dir.join(sound_file(&a.file)), a.bytes.clone())?;
    }
    out.save(dir.join(SCENE_FILE), scene_text(scene))?;
    out.save(dir.join(README), readme(scene, lo, hi, &mask_files))?;
    out.note = format!(
        "Copy the {} folder into your Godot project and open {SCENE_FILE}. {README} there has the details.",
        rel(dir.parent().unwrap_or(dir), dir)
    );
    Ok(out)
}

pub fn mesh_file(stem: &str) -> String {
    format!("meshes/{stem}.glb")
}

/// Where a sound goes in the Godot folder.
pub fn sound_file(file: &str) -> String {
    format!("sounds/{file}")
}

/// Godot's stream type for a sound file, by its ending.
fn stream_type(file: &str) -> &'static str {
    match file
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("ogg") | Some("oga") => "AudioStreamOggVorbis",
        Some("mp3") => "AudioStreamMP3",
        _ => "AudioStreamWAV",
    }
}

/// Decibels for a 0..1 loudness, as Godot's `volume_db` wants.
fn decibels(volume: f32) -> f32 {
    if volume <= 0.0001 {
        -80.0
    } else {
        (20.0 * volume.log10()).max(-80.0)
    }
}

/// The sound nodes and their resources: (ext_resource lines, node text).
fn sound_parts(scene: &Scene, first_id: usize) -> (String, String) {
    let mut res = String::new();
    let mut nodes = String::new();
    if scene.sounds.is_empty() && scene.ambience.is_empty() {
        return (res, nodes);
    }
    nodes.push_str("\n[node name=\"Sounds\" type=\"Node3D\" parent=\".\"]\n");
    let mut id = first_id;
    for s in &scene.sounds {
        let rid = format!("{id}_sound_{}", s.id);
        id += 1;
        let _ = writeln!(
            res,
            "[ext_resource type=\"{}\" path=\"{}\" id=\"{rid}\"]",
            stream_type(&s.file),
            sound_file(&s.file)
        );
        // Inverse-square fade from unit_size, cut off at max_distance:
        // close to TerraForge's fade, not the same curve.
        let _ = write!(
            nodes,
            "\n[node name=\"Sound_{}\" type=\"AudioStreamPlayer3D\" parent=\"Sounds\"]\ntransform = {}\nstream = ExtResource(\"{rid}\")\nvolume_db = {:.2}\nattenuation_model = 1\nunit_size = {:.2}\nmax_distance = {:.2}\nautoplay = {}\ndoppler_tracking = 0\nmetadata/terraforge_name = \"{}\"\n",
            s.id,
            transform(Mat3::IDENTITY, s.position),
            decibels(s.volume),
            s.near.max(0.1),
            s.far.max(s.near + 0.1),
            s.looping,
            s.name.replace('"', "'")
        );
    }
    for a in &scene.ambience {
        let rid = format!("{id}_weather_{}", file_safe(&a.name));
        id += 1;
        let _ = writeln!(
            res,
            "[ext_resource type=\"{}\" path=\"{}\" id=\"{rid}\"]",
            stream_type(&a.file),
            sound_file(&a.file)
        );
        let _ = write!(
            nodes,
            "\n[node name=\"Weather_{}\" type=\"AudioStreamPlayer\" parent=\"Sounds\"]\nstream = ExtResource(\"{rid}\")\nvolume_db = {:.2}\nautoplay = true\n",
            file_safe(&a.name),
            decibels(a.volume),
        );
    }
    (res, nodes)
}

/// The `.tscn` text.
pub fn scene_text(scene: &Scene) -> String {
    let hm = scene.terrain;
    let subs = sub_resources(scene);
    let resources =
        2 + scene.objects.len() + scene.sounds.len() + scene.ambience.len() + subs.len();
    let (sound_res, sound_nodes) = sound_parts(scene, 3 + scene.objects.len());
    let mut s = String::new();
    let _ = writeln!(s, "[gd_scene load_steps={} format=3]\n", resources + 1);
    let _ = writeln!(
        s,
        "[ext_resource type=\"PackedScene\" path=\"{GROUND_MESH}\" id=\"1_ground\"]"
    );
    let _ = writeln!(
        s,
        "[ext_resource type=\"Shape3D\" path=\"{GROUND_SHAPE}\" id=\"2_shape\"]"
    );
    for (i, o) in scene.objects.iter().enumerate() {
        let _ = writeln!(
            s,
            "[ext_resource type=\"PackedScene\" path=\"{}\" id=\"{}\"]",
            mesh_file(&o.stem),
            object_id(i, &o.stem)
        );
    }
    s.push_str(&sound_res);
    for sub in &subs {
        s.push('\n');
        s.push_str(sub);
    }
    s.push('\n');
    s.push_str("[node name=\"TerraForgeScene\" type=\"Node3D\"]\n\n");
    s.push_str("[node name=\"Ground\" parent=\".\" instance=ExtResource(\"1_ground\")]\n\n");
    s.push_str("[node name=\"GroundBody\" type=\"StaticBody3D\" parent=\".\"]\n\n");
    // HeightMapShape3D is centred on its node and one metre apart, so scale
    // it by the point spacing (its heights are divided by the same amount)
    // and move its centre to the middle of the ground.
    let sp = hm.spacing();
    let centre = Vec3::new(
        (hm.width() - 1) as f32 * 0.5 * sp,
        0.0,
        (hm.depth() - 1) as f32 * 0.5 * sp,
    );
    let _ = writeln!(
        s,
        "[node name=\"GroundShape\" type=\"CollisionShape3D\" parent=\"GroundBody\"]\ntransform = {}\nshape = ExtResource(\"2_shape\")\n",
        transform(Mat3::from_diagonal(Vec3::splat(sp)), centre)
    );
    s.push_str("[node name=\"Objects\" type=\"Node3D\" parent=\".\"]\n");
    for i in &scene.instances {
        let Some(o) = scene.objects.get(i.object) else {
            continue;
        };
        let name = node_name(&o.stem, i);
        let model = object_id(i.object, &o.stem);
        match &o.physics {
            None => {
                let _ = write!(
                    s,
                    "\n[node name=\"{name}\" parent=\"Objects\" instance=ExtResource(\"{model}\")]\ntransform = {}\n",
                    instance_transform(i)
                );
            }
            Some(p) => body_nodes(&mut s, i, &name, &model, i.object, o, p),
        }
    }
    s.push_str(&sound_nodes);
    s
}

/// The Godot node type for a body with these settings.
pub fn body_type(p: &ObjectPhysics) -> &'static str {
    if p.settings.trigger_zone {
        "Area3D"
    } else {
        match p.settings.moves {
            Moves::StaysStill => "StaticBody3D",
            Moves::PushedByPhysics => "RigidBody3D",
            Moves::MovedByLogic => "AnimatableBody3D",
        }
    }
}

/// A placed copy that takes part in physics: a body where the copy stands
/// (turned, but not sized, because Godot bodies should not be scaled), with
/// the model and its collision shape under it, both sized.
fn body_nodes(
    s: &mut String,
    i: &SceneInstance,
    name: &str,
    model: &str,
    index: usize,
    o: &SceneObject,
    p: &ObjectPhysics,
) {
    let _ = write!(
        s,
        "\n[node name=\"{name}\" type=\"{}\" parent=\"Objects\"]\ntransform = {}\n",
        body_type(p),
        transform(Mat3::from_quat(i.rotation), i.position)
    );
    if body_type(p) == "RigidBody3D" {
        let _ = writeln!(s, "mass = {}", num(p.settings.weight_kg.max(0.001)));
        let _ = writeln!(
            s,
            "physics_material_override = SubResource(\"{}\")",
            material_id(index, &o.stem)
        );
    }
    let size = Mat3::from_diagonal(Vec3::splat(i.scale));
    let _ = write!(
        s,
        "\n[node name=\"Model\" parent=\"Objects/{name}\" instance=ExtResource(\"{model}\")]\ntransform = {}\n",
        transform(size, Vec3::ZERO)
    );
    let _ = write!(
        s,
        "\n[node name=\"Shape\" type=\"CollisionShape3D\" parent=\"Objects/{name}\"]\ntransform = {}\nshape = SubResource(\"{}\")\n",
        transform(size, shape_offset(&p.shape) * i.scale),
        shape_id(index, &o.stem)
    );
}

/// The shape and material resources, one set per library object, written
/// once and shared by every placed copy.
fn sub_resources(scene: &Scene) -> Vec<String> {
    let mut out = Vec::new();
    for (index, o) in scene.objects.iter().enumerate() {
        let Some(p) = &o.physics else {
            continue;
        };
        out.push(shape_resource(&shape_id(index, &o.stem), &p.shape));
        if body_type(p) == "RigidBody3D" {
            out.push(format!(
                "[sub_resource type=\"PhysicsMaterial\" id=\"{}\"]\nfriction = {}\nbounce = {}\n",
                material_id(index, &o.stem),
                num(p.settings.grip),
                num(p.settings.bounce)
            ));
        }
    }
    out
}

/// Where the shape's middle sits in the model. Hulls and meshes carry their
/// own points, so they need no offset.
fn shape_offset(shape: &Resolved) -> Vec3 {
    match shape {
        Resolved::Box { center, .. }
        | Resolved::Ball { center, .. }
        | Resolved::Capsule { center, .. } => *center,
        Resolved::Hull(_) | Resolved::Mesh { .. } => Vec3::ZERO,
    }
}

/// One shape as a `[sub_resource]`.
pub fn shape_resource(id: &str, shape: &Resolved) -> String {
    match shape {
        Resolved::Box { half, .. } => format!(
            "[sub_resource type=\"BoxShape3D\" id=\"{id}\"]\nsize = {}\n",
            vector(*half * 2.0)
        ),
        Resolved::Ball { radius, .. } => format!(
            "[sub_resource type=\"SphereShape3D\" id=\"{id}\"]\nradius = {}\n",
            num(*radius)
        ),
        // Godot's capsule height counts both caps.
        Resolved::Capsule {
            half_height,
            radius,
            ..
        } => format!(
            "[sub_resource type=\"CapsuleShape3D\" id=\"{id}\"]\nradius = {}\nheight = {}\n",
            num(*radius),
            num(2.0 * (half_height + radius))
        ),
        Resolved::Hull(points) => format!(
            "[sub_resource type=\"ConvexPolygonShape3D\" id=\"{id}\"]\npoints = {}\n",
            points_array(points.iter().copied())
        ),
        // The triangles' corners one after another, three to a triangle.
        Resolved::Mesh { points, triangles } => format!(
            "[sub_resource type=\"ConcavePolygonShape3D\" id=\"{id}\"]\ndata = {}\n",
            points_array(
                triangles
                    .iter()
                    .flatten()
                    .filter_map(|&k| points.get(k as usize).copied())
            )
        ),
    }
}

fn vector(v: Vec3) -> String {
    format!("Vector3({}, {}, {})", num(v.x), num(v.y), num(v.z))
}

fn points_array(points: impl Iterator<Item = Vec3>) -> String {
    let parts: Vec<String> = points.flat_map(|p| p.to_array()).map(num).collect();
    format!("PackedVector3Array({})", parts.join(", "))
}

fn shape_id(index: usize, stem: &str) -> String {
    format!("shape_{}_{stem}", index + 3)
}

fn material_id(index: usize, stem: &str) -> String {
    format!("material_{}_{stem}", index + 3)
}

fn object_id(index: usize, stem: &str) -> String {
    format!("{}_{stem}", index + 3)
}

/// `<stem>_<id>`: unique among the objects, stable between exports, and free
/// of the characters Godot does not allow in node names.
pub fn node_name(stem: &str, i: &SceneInstance) -> String {
    format!("{stem}_{}", i.id)
}

/// The Godot transform of a placed copy.
pub fn instance_transform(i: &SceneInstance) -> String {
    transform(Mat3::from_quat(i.rotation) * i.scale, i.position)
}

/// `Transform3D(...)`: the basis row by row (Godot writes `basis.rows`),
/// then the origin. The basis columns are the node's x, y and z axes.
pub fn transform(basis: Mat3, origin: Vec3) -> String {
    let mut parts = Vec::with_capacity(12);
    for row in 0..3 {
        for col in 0..3 {
            parts.push(num(basis.col(col)[row]));
        }
    }
    parts.extend(origin.to_array().map(num));
    format!("Transform3D({})", parts.join(", "))
}

/// The ground collision as a `HeightMapShape3D` resource. Heights are divided
/// by the point spacing because the shape's node is scaled by it.
pub fn ground_shape(scene: &Scene) -> String {
    let hm = scene.terrain;
    let sp = hm.spacing().max(f32::MIN_POSITIVE);
    let mut s = String::with_capacity(hm.heights().len() * 10 + 200);
    s.push_str("[gd_resource type=\"HeightMapShape3D\" format=3]\n\n[resource]\n");
    let _ = writeln!(s, "map_width = {}", hm.width());
    let _ = writeln!(s, "map_depth = {}", hm.depth());
    s.push_str("map_data = PackedFloat32Array(");
    for (k, h) in hm.heights().iter().enumerate() {
        if k > 0 {
            s.push_str(", ");
        }
        s.push_str(&num(h / sp));
    }
    s.push_str(")\n");
    s
}

fn readme(scene: &Scene, lo: f32, hi: f32, masks: &[(String, String)]) -> String {
    let hm = scene.terrain;
    let size = hm.size();
    let mut layers = String::new();
    for (name, file) in masks {
        let _ = writeln!(layers, "  {file}  {name}");
    }
    format!(
        "TerraForge scene for Godot 4
============================

Open {SCENE_FILE}. It holds:
  Ground        the ground mesh, with the paint in its vertex colours
  GroundBody    collision for the ground (a HeightMapShape3D)
  Objects       {count} placed objects, each a copy of its model in meshes/

Physics: an object set to Solid in TerraForge is a body with its model and
a collision shape under it: StaticBody3D for Stays still, RigidBody3D for
Pushed by physics (with its weight, bounce and grip), AnimatableBody3D for
Moved by logic, and Area3D for a trigger zone. The body holds the place and
turn; the model and the shape under it hold the size.

Axes: Godot and TerraForge both use metres, +Y up and right-handed axes, so
everything is in the same place in both. The ground runs from x = 0 to
{sx} m and z = 0 to {sz} m.

The folder can sit anywhere in your project: the scene finds its files by
paths relative to itself.

Using a terrain plugin (for example Terrain3D) instead of the mesh
------------------------------------------------------------------
  {HEIGHTMAP_R16}   16-bit little-endian, {w} x {d} points
  {HEIGHTMAP_PNG}   the same heights as a 16-bit greyscale PNG
  Row 0 is z = 0 and column 0 is x = 0 (no mirroring).
  0 is {lo} m and 65535 is {hi} m: height offset {lo} m, height range {range} m.
  One point every {spacing} m.

Paint layer masks (8-bit, one pixel per point, same layout; they add up to 255):
{layers}
The ground mesh and the objects' meshes use vertex colours. Godot shows them
when the material's Vertex Color > Use as Albedo is on, which Godot turns on
by itself for glTF files with vertex colours.
",
        count = scene.instances.len(),
        sx = num(size.x),
        sz = num(size.y),
        w = hm.width(),
        d = hm.depth(),
        lo = num(lo),
        hi = num(hi),
        range = num(hi - lo),
        spacing = num(hm.spacing()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_scene::{Owned, temp_dir};
    use tf_core::glam::Quat;

    #[test]
    fn every_sound_gets_a_player_and_its_file() {
        let owned = Owned::new();
        let scene = owned.scene();
        let text = scene_text(&scene);
        assert!(
            text.contains("[node name=\"Sounds\" type=\"Node3D\" parent=\".\"]"),
            "{text}"
        );
        assert!(
            text.contains("[node name=\"Sound_7\" type=\"AudioStreamPlayer3D\" parent=\"Sounds\"]")
        );
        assert!(text.contains("type=\"AudioStreamOggVorbis\" path=\"sounds/fire.ogg\""));
        assert!(text.contains("Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 5, 1, 5)"));
        assert!(text.contains("unit_size = 2.00\nmax_distance = 20.00\nautoplay = true"));
        // Half loudness is about -6 dB.
        assert!(text.contains("volume_db = -6.02"));
        assert!(
            text.contains(
                "[node name=\"Weather_Wind\" type=\"AudioStreamPlayer\" parent=\"Sounds\"]"
            )
        );
        // Every ExtResource the nodes use is declared once.
        for id in ["5_sound_7", "6_weather_Wind"] {
            assert_eq!(text.matches(&format!("id=\"{id}\"")).count(), 1, "{id}");
        }
        let dir = temp_dir("godot_sound");
        write(&scene, &dir).unwrap();
        assert!(dir.join("sounds/fire.ogg").exists());
        assert!(dir.join("sounds/weather_wind.wav").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn transform_writes_basis_rows_then_origin() {
        // Identity with an origin: the example from Godot's TSCN docs.
        assert_eq!(
            transform(Mat3::IDENTITY, Vec3::new(1.0, 2.0, 3.0)),
            "Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 2, 3)"
        );
        // 90 degrees around Y: the x axis turns to -z. Godot writes rows, so
        // the first row is (x.x, y.x, z.x) = (0, 0, 1).
        let i = SceneInstance {
            id: 1,
            object: 0,
            position: Vec3::ZERO,
            rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            scale: 2.0,
        };
        let t = instance_transform(&i);
        let n: Vec<f32> = t
            .trim_start_matches("Transform3D(")
            .trim_end_matches(')')
            .split(", ")
            .map(|v| v.parse().unwrap())
            .collect();
        let want = [0.0, 0.0, 2.0, 0.0, 2.0, 0.0, -2.0, 0.0, 0.0];
        for (a, b) in n[..9].iter().zip(want) {
            assert!((a - b).abs() < 1e-5, "{t}");
        }
    }

    #[test]
    fn scene_lists_every_resource_and_object() {
        let owned = Owned::new();
        let scene = owned.scene();
        let text = scene_text(&scene);
        // Two ground files, two models, two sounds and the pine's trunk shape.
        assert!(
            text.starts_with("[gd_scene load_steps=8 format=3]"),
            "{text}"
        );
        assert!(text.contains("path=\"meshes/pine_tree.glb\" id=\"3_pine_tree\""));
        assert!(text.contains("path=\"meshes/bush.glb\" id=\"4_bush\""));
        // Pines have a solid trunk, so each one is a body holding its model.
        assert!(
            text.contains("[node name=\"pine_tree_2\" type=\"StaticBody3D\" parent=\"Objects\"]")
        );
        assert!(text.contains(
            "[node name=\"Model\" parent=\"Objects/pine_tree_2\" instance=ExtResource(\"3_pine_tree\")]"
        ));
        assert!(text.contains("shape = SubResource(\"shape_3_pine_tree\")"));
        // Bushes are walked through, so they stay plain models.
        assert!(text.contains(
            "[node name=\"bush_5\" parent=\"Objects\" instance=ExtResource(\"4_bush\")]"
        ));
        assert_eq!(text.matches("parent=\"Objects\"").count(), 3);
        // The collision is scaled by the spacing (2 m) and centred: 9 x 5
        // points are 16 m by 8 m.
        assert!(
            text.contains("transform = Transform3D(2, 0, 0, 0, 2, 0, 0, 0, 2, 8, 0, 4)"),
            "{text}"
        );
        // Every resource is declared before it is used.
        let declared = text.find("id=\"2_shape\"").unwrap();
        let used = text.find("ExtResource(\"2_shape\")").unwrap();
        assert!(declared < used);
        let declared = text.find("id=\"shape_3_pine_tree\"").unwrap();
        let used = text.find("SubResource(\"shape_3_pine_tree\")").unwrap();
        assert!(declared < used);
    }

    /// The 12 numbers at the start of `text`, which begins `Transform3D(`,
    /// are close to `want`.
    fn close(text: &str, want: &[f32; 12]) {
        let inside = text
            .trim_start_matches("Transform3D(")
            .split(')')
            .next()
            .unwrap();
        let got: Vec<f32> = inside.split(", ").map(|v| v.parse().unwrap()).collect();
        assert_eq!(got.len(), 12, "{inside}");
        for (a, b) in got.iter().zip(want) {
            assert!((a - b).abs() < 1e-5, "{inside}");
        }
    }

    fn with_physics(settings: tf_physics::Settings, owned: &Owned) -> String {
        let mut scene = owned.scene();
        scene.objects[0].physics = ObjectPhysics::for_mesh(&settings, scene.objects[0].mesh);
        scene_text(&scene)
    }

    #[test]
    fn a_body_is_turned_but_its_model_and_shape_are_sized() {
        let owned = Owned::new();
        let text = scene_text(&owned.scene());
        // The second pine is turned 90 degrees and twice the size. The body
        // holds only the turn; the model under it holds the size.
        let body = text
            .split("[node name=\"pine_tree_2\" type=\"StaticBody3D\" parent=\"Objects\"]\ntransform = ")
            .nth(1)
            .unwrap();
        close(
            body,
            &[0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 10.0, 2.0, 6.0],
        );
        let model = text
            .split("[node name=\"Model\" parent=\"Objects/pine_tree_2\" instance=ExtResource(\"3_pine_tree\")]\ntransform = ")
            .nth(1)
            .unwrap();
        close(
            model,
            &[2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0],
        );
    }

    #[test]
    fn each_way_of_moving_has_its_godot_body() {
        let owned = Owned::new();
        let pushed = with_physics(
            tf_physics::Settings {
                moves: Moves::PushedByPhysics,
                shape: tf_physics::Shape::Box,
                weight_kg: 25.0,
                bounce: 0.5,
                grip: 0.8,
                ..Default::default()
            },
            &owned,
        );
        assert!(
            pushed.contains("type=\"RigidBody3D\" parent=\"Objects\"]"),
            "{pushed}"
        );
        assert!(pushed.contains("mass = 25\n"));
        assert!(pushed.contains("[sub_resource type=\"PhysicsMaterial\" id=\"material_3_pine_tree\"]\nfriction = 0.8\nbounce = 0.5\n"));
        assert!(
            pushed.contains("physics_material_override = SubResource(\"material_3_pine_tree\")")
        );
        assert!(pushed.contains(
            "[sub_resource type=\"BoxShape3D\" id=\"shape_3_pine_tree\"]\nsize = Vector3("
        ));

        let logic = with_physics(
            tf_physics::Settings {
                moves: Moves::MovedByLogic,
                ..Default::default()
            },
            &owned,
        );
        assert!(logic.contains("type=\"AnimatableBody3D\" parent=\"Objects\"]"));
        assert!(!logic.contains("PhysicsMaterial"));

        let zone = with_physics(
            tf_physics::Settings {
                trigger_zone: true,
                shape: tf_physics::Shape::Ball,
                ..Default::default()
            },
            &owned,
        );
        assert!(zone.contains("type=\"Area3D\" parent=\"Objects\"]"));
        assert!(
            zone.contains(
                "[sub_resource type=\"SphereShape3D\" id=\"shape_3_pine_tree\"]\nradius = "
            )
        );
    }

    #[test]
    fn shapes_are_written_the_way_godot_reads_them() {
        let capsule = shape_resource(
            "c",
            &Resolved::Capsule {
                center: Vec3::Y,
                half_height: 1.0,
                radius: 0.5,
            },
        );
        // Godot's height counts both caps: 2 x (1 + 0.5).
        assert_eq!(
            capsule,
            "[sub_resource type=\"CapsuleShape3D\" id=\"c\"]\nradius = 0.5\nheight = 3\n"
        );
        let mesh = shape_resource(
            "m",
            &Resolved::Mesh {
                points: vec![Vec3::ZERO, Vec3::X, Vec3::Z],
                triangles: vec![[0, 2, 1]],
            },
        );
        assert_eq!(
            mesh,
            "[sub_resource type=\"ConcavePolygonShape3D\" id=\"m\"]\ndata = PackedVector3Array(0, 0, 0, 0, 0, 1, 1, 0, 0)\n"
        );
        let hull = shape_resource("h", &Resolved::Hull(vec![Vec3::ZERO, Vec3::ONE]));
        assert!(hull.contains("ConvexPolygonShape3D"));
        assert!(hull.contains("points = PackedVector3Array(0, 0, 0, 1, 1, 1)"));
    }

    #[test]
    fn ground_shape_divides_heights_by_spacing() {
        let owned = Owned::new();
        let text = ground_shape(&owned.scene());
        assert!(text.starts_with("[gd_resource type=\"HeightMapShape3D\" format=3]"));
        assert!(text.contains("map_width = 9\nmap_depth = 5\n"));
        let data = text.split("PackedFloat32Array(").nth(1).unwrap();
        let values: Vec<f32> = data
            .trim_end()
            .trim_end_matches(')')
            .split(", ")
            .map(|v| v.parse().unwrap())
            .collect();
        assert_eq!(values.len(), 45);
        assert_eq!(values[0], -1.0, "-2 m at 2 m spacing");
        assert_eq!(values[44], 3.0, "6 m at 2 m spacing, last point");
    }

    #[test]
    fn writes_every_file() {
        let owned = Owned::new();
        let dir = temp_dir("godot");
        let written = write(&owned.scene(), &dir).unwrap();
        for f in [
            SCENE_FILE,
            GROUND_MESH,
            GROUND_SHAPE,
            HEIGHTMAP_R16,
            HEIGHTMAP_PNG,
            README,
            "meshes/pine_tree.glb",
            "meshes/bush.glb",
            "ground/layer_1_Grass.png",
        ] {
            assert!(
                dir.join(f).exists(),
                "{f} missing; wrote {:?}",
                written.files
            );
        }
        let r16 = std::fs::read(dir.join(HEIGHTMAP_R16)).unwrap();
        assert_eq!(r16.len(), 9 * 5 * 2);
        // Point (8, 4) is the highest: the last value in grid order.
        assert_eq!(&r16[r16.len() - 2..], &[0xFF, 0xFF]);
        assert!(written.note.contains(SCENE_FILE));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
