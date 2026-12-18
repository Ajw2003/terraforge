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

use crate::grid::{ground_mesh, layer_masks_grid, pack16, png8, png16, raw16};
use crate::{Scene, SceneInstance, Written, file_safe, num, rel};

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

/// The `.tscn` text.
pub fn scene_text(scene: &Scene) -> String {
    let hm = scene.terrain;
    let resources = 2 + scene.objects.len();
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
        let _ = write!(
            s,
            "\n[node name=\"{}\" parent=\"Objects\" instance=ExtResource(\"{}\")]\ntransform = {}\n",
            node_name(&o.stem, i),
            object_id(i.object, &o.stem),
            instance_transform(i)
        );
    }
    s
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
        assert!(
            text.starts_with("[gd_scene load_steps=5 format=3]"),
            "{text}"
        );
        assert!(text.contains("path=\"meshes/pine_tree.glb\" id=\"3_pine_tree\""));
        assert!(text.contains("path=\"meshes/bush.glb\" id=\"4_bush\""));
        assert!(text.contains(
            "[node name=\"pine_tree_2\" parent=\"Objects\" instance=ExtResource(\"3_pine_tree\")]"
        ));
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
