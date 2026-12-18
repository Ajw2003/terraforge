//! Unreal Engine 5 export: the ground as a Landscape heightmap with weight
//! maps, the objects' meshes, and an editor Python script that imports the
//! meshes and places every object.
//!
//! Axes. Unreal is left-handed, +Z up, in centimetres. Its glTF importer
//! turns a glTF point (x, y, z) in metres into (x, z, y) * 100, and
//! TerraForge's axes are glTF's, so the one rule for this export is
//! **Unreal = (x, z, y) * 100**. Swapping y and z mirrors the world, which is
//! the change of handedness; a rotation by `a` around axis `v` becomes a
//! rotation by `-a` around the swapped axis, so a quaternion (x, y, z, w)
//! becomes (-x, -z, -y, w). Meshes need no change: the importer applies the
//! same rule to them, so meshes and placements line up.
//!
//! Landscape. Unreal only builds landscapes whose size is
//! `components * sections * quads + 1` points per side, so the heights are
//! resampled to the nearest such size ([`landscape_layout`]). Heightmap
//! value 32768 is the landscape's own height, and the full 16-bit range spans
//! 512 * Z scale centimetres.

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;
use tf_assets::write_glb;
use tf_core::glam::{Quat, Vec3};

use crate::grid::{layer_masks_grid, png8, png16, resample_heights};
use crate::{Scene, SceneInstance, Written, file_safe, num, rel};

pub const FOLDER: &str = "unreal_scene";
pub const OBJECTS_FILE: &str = "objects.json";
pub const SCRIPT_FILE: &str = "import_terraforge.py";
pub const HEIGHTMAP: &str = "landscape/heightmap.png";
pub const README: &str = "unreal-import.txt";
pub const FORMAT: &str = "terraforge.unreal_scene";
pub const VERSION: u32 = 1;

/// Centimetres per TerraForge metre.
pub const CM: f32 = 100.0;

/// Quads per landscape section that Unreal offers.
pub const SECTION_QUADS: [usize; 6] = [7, 15, 31, 63, 127, 255];
/// Most components along one side that [`landscape_layout`] picks, as in
/// Unreal's largest recommended landscape (32 x 32 components).
pub const MAX_COMPONENTS: usize = 32;

/// A TerraForge position in Unreal centimetres.
pub fn to_unreal(p: Vec3) -> Vec3 {
    Vec3::new(p.x, p.z, p.y) * CM
}

/// A TerraForge rotation in Unreal's axes, as (x, y, z, w) for `unreal.Quat`.
pub fn rotation_to_unreal(q: Quat) -> [f32; 4] {
    let q = q.normalize();
    [-q.x, -q.z, -q.y, q.w]
}

/// The landscape settings to type into Unreal's New Landscape panel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LandscapeLayout {
    pub quads_per_section: usize,
    /// 1 for "1x1 Section", 2 for "2x2 Sections".
    pub sections_per_side: usize,
    pub components_x: usize,
    pub components_y: usize,
}

impl LandscapeLayout {
    pub fn quads_per_component(&self) -> usize {
        self.quads_per_section * self.sections_per_side
    }

    /// Points along Unreal X (TerraForge x).
    pub fn resolution_x(&self) -> usize {
        self.components_x * self.quads_per_component() + 1
    }

    /// Points along Unreal Y (TerraForge z).
    pub fn resolution_y(&self) -> usize {
        self.components_y * self.quads_per_component() + 1
    }
}

/// The landscape size Unreal accepts that is closest to `points_x` by
/// `points_y`. Ties go to the fewest components.
pub fn landscape_layout(points_x: usize, points_y: usize) -> LandscapeLayout {
    let mut best: Option<((usize, usize), LandscapeLayout)> = None;
    for &q in &SECTION_QUADS {
        for s in [1, 2] {
            let per = q * s;
            let fit = |points: usize| {
                let quads = points.saturating_sub(1) as f32;
                let c = (quads / per as f32)
                    .round()
                    .clamp(1.0, MAX_COMPONENTS as f32) as usize;
                // The rounded count or its neighbour, whichever is closer.
                [c.saturating_sub(1).max(1), c, (c + 1).min(MAX_COMPONENTS)]
                    .into_iter()
                    .min_by_key(|&c| (c * per + 1).abs_diff(points))
                    .unwrap_or(1)
            };
            let layout = LandscapeLayout {
                quads_per_section: q,
                sections_per_side: s,
                components_x: fit(points_x),
                components_y: fit(points_y),
            };
            let error =
                layout.resolution_x().abs_diff(points_x) + layout.resolution_y().abs_diff(points_y);
            let key = (error, layout.components_x * layout.components_y);
            if best.is_none_or(|(k, _)| key < k) {
                best = Some((key, layout));
            }
        }
    }
    best.map(|(_, l)| l).unwrap_or(LandscapeLayout {
        quads_per_section: 63,
        sections_per_side: 1,
        components_x: 1,
        components_y: 1,
    })
}

/// Everything about the landscape, in Unreal's units.
#[derive(Clone, Debug, Serialize)]
pub struct LandscapeInfo {
    pub heightmap: String,
    pub resolution: [usize; 2],
    pub layout: LandscapeLayout,
    /// The Landscape actor's location after import: its first corner.
    pub location: [f32; 3],
    /// What to type as Location in the New Landscape panel, which takes the
    /// middle of the landscape.
    pub panel_location: [f32; 3],
    pub scale: [f32; 3],
    pub layers: Vec<LayerInfo>,
}

#[derive(Clone, Debug, Serialize)]
pub struct LayerInfo {
    pub name: String,
    pub file: String,
}

/// How the heights become a Unreal heightmap: actor height (cm), Z scale,
/// and the 16-bit values in grid order.
pub fn landscape_heights(heights: &[f32]) -> (f32, f32, Vec<u16>) {
    let (lo, hi) = heights
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &h| (lo.min(h), hi.max(h)));
    if heights.is_empty() || hi <= lo {
        let z = if heights.is_empty() { 0.0 } else { lo * CM };
        return (z, 100.0, vec![32768; heights.len()]);
    }
    let mid = (lo + hi) * 0.5 * CM;
    // The 16-bit range covers 512 * scale_z cm; leave a hair of room so the
    // highest and lowest points never clip.
    let scale_z = (hi - lo) * CM / 511.9;
    let values = heights
        .iter()
        .map(|&h| {
            let v = 32768.0 + (h * CM - mid) * 128.0 / scale_z;
            v.round().clamp(0.0, 65535.0) as u16
        })
        .collect();
    (mid, scale_z, values)
}

/// Height in centimetres of a heightmap value, the way Unreal reads it.
pub fn unreal_height(value: u16, location_z: f32, scale_z: f32) -> f32 {
    location_z + (value as f32 - 32768.0) / 128.0 * scale_z
}

#[derive(Serialize)]
struct SceneFile<'a> {
    format: &'static str,
    version: u32,
    units: &'static str,
    axes: &'static str,
    landscape: &'a LandscapeInfo,
    objects: Vec<ObjectInfo>,
    instances: Vec<InstanceInfo>,
}

#[derive(Serialize)]
struct ObjectInfo {
    key: String,
    name: String,
    stem: String,
    mesh_file: String,
}

#[derive(Serialize)]
struct InstanceInfo {
    id: u64,
    object: usize,
    label: String,
    location: [f32; 3],
    rotation: [f32; 4],
    scale: f32,
}

const AXES: &str = "Unreal axes and centimetres. Unreal = (x, z, y) * 100 from TerraForge; \
    rotations are unreal.Quat (x, y, z, w). See docs/ENGINE-EXPORTS.md.";

/// Write the Unreal folder into `dir`.
pub fn write(scene: &Scene, dir: &Path) -> std::io::Result<Written> {
    let mut out = Written::default();
    let hm = scene.terrain;
    let layout = landscape_layout(hm.width(), hm.depth());
    let (rx, ry) = (layout.resolution_x(), layout.resolution_y());
    let heights = resample_heights(hm, rx, ry);
    let (z, scale_z, values) = landscape_heights(&heights);
    out.save(dir.join(HEIGHTMAP), png16(&values, rx, ry)?)?;

    let mut layers = Vec::new();
    let masks = layer_masks_grid(hm, scene.paint, rx, ry);
    for (i, (layer, mask)) in scene.paint.layers().iter().zip(&masks).enumerate() {
        let file = format!("landscape/layer_{}_{}.png", i + 1, file_safe(&layer.name));
        out.save(dir.join(&file), png8(mask, rx, ry)?)?;
        layers.push(LayerInfo {
            name: layer.name.clone(),
            file,
        });
    }

    let size = hm.size();
    let scale = [
        size.x * CM / (rx - 1).max(1) as f32,
        size.y * CM / (ry - 1).max(1) as f32,
        scale_z,
    ];
    let land = LandscapeInfo {
        heightmap: HEIGHTMAP.into(),
        resolution: [rx, ry],
        layout,
        location: [0.0, 0.0, z],
        panel_location: [size.x * CM * 0.5, size.y * CM * 0.5, z],
        scale,
        layers,
    };
    if (rx, ry) != (hm.width(), hm.depth()) {
        out.problems.push(format!(
            "Unreal landscapes come in set sizes, so the ground was resampled from {} x {} to {rx} x {ry} points. It covers the same area.",
            hm.width(),
            hm.depth()
        ));
    }

    for o in &scene.objects {
        out.save(dir.join(mesh_file(&o.stem)), write_glb(o.mesh, &o.name))?;
    }
    let file = SceneFile {
        format: FORMAT,
        version: VERSION,
        units: "centimetres",
        axes: AXES,
        landscape: &land,
        objects: scene
            .objects
            .iter()
            .map(|o| ObjectInfo {
                key: o.key.clone(),
                name: o.name.clone(),
                stem: o.stem.clone(),
                mesh_file: mesh_file(&o.stem),
            })
            .collect(),
        instances: scene
            .instances
            .iter()
            .filter_map(|i| Some(instance_info(i, &scene.objects.get(i.object)?.stem)))
            .collect(),
    };
    let json = serde_json::to_string_pretty(&file).map_err(std::io::Error::other)?;
    out.save(dir.join(OBJECTS_FILE), json)?;
    out.save(dir.join(SCRIPT_FILE), SCRIPT)?;
    out.save(dir.join(README), readme(&land))?;
    out.note = format!(
        "In Unreal: make a Landscape from {HEIGHTMAP} (Resolution {rx} x {ry}, Scale {} x {} x {}), then run {SCRIPT_FILE} to place the objects. {README} in {} has the steps.",
        num(scale[0]),
        num(scale[1]),
        num(scale[2]),
        rel(dir.parent().unwrap_or(dir), dir)
    );
    Ok(out)
}

pub fn mesh_file(stem: &str) -> String {
    format!("meshes/{stem}.glb")
}

fn instance_info(i: &SceneInstance, stem: &str) -> InstanceInfo {
    InstanceInfo {
        id: i.id,
        object: i.object,
        label: format!("{stem}_{}", i.id),
        location: to_unreal(i.position).to_array(),
        rotation: rotation_to_unreal(i.rotation),
        scale: i.scale,
    }
}

fn readme(land: &LandscapeInfo) -> String {
    let l = &land.layout;
    let sections = if l.sections_per_side == 2 {
        "2x2 Sections"
    } else {
        "1x1 Section"
    };
    let [px, py, pz] = land.panel_location.map(num);
    let [sx, sy, sz] = land.scale.map(num);
    let mut layers = String::new();
    for layer in &land.layers {
        let _ = writeln!(layers, "  {}  {}", layer.file, layer.name);
    }
    format!(
        "TerraForge scene for Unreal Engine 5
====================================

1. The ground (a Landscape)
   Landscape mode (Shift+2) > Manage > New > Import from File.
   Heightmap File:        {heightmap}
   Section Size:          {q}x{q} Quads
   Sections Per Component: {sections}
   Number of Components:  {cx} x {cy}
   Overall Resolution:    {rx} x {ry}
   Location:              X {px}  Y {py}  Z {pz}
   Rotation:              0, 0, 0
   Scale:                 X {sx}  Y {sy}  Z {sz}
   Press Import. The Location above is the middle of the landscape (that is
   what this panel asks for); afterwards the Landscape actor's own Location
   reads X 0  Y 0  Z {pz}. If Unreal changed any number, type it back.

2. Paint layers
   The ground's paint is saved as one weight map per layer (8-bit greyscale,
   {rx} x {ry}, the layers add up to 255 at every point):
{layers}   Add a layer with the same name to your landscape material, then in
   Landscape mode > Paint, right-click the layer > Import from file.

3. The placed objects
   Tools > Execute Python Script > {SCRIPT_FILE} (in this folder).
   It needs the Python Editor Script Plugin, which Unreal 5 turns on by
   default. It imports meshes/*.glb into /Game/TerraForge, gives them a
   material that shows their vertex colours, and places one Static Mesh
   Actor per object in the Outliner folder TerraForge/Objects. Running it
   again replaces the meshes and the actors it placed before.

Axes: Unreal = (x, z, y) * 100 from TerraForge: TerraForge's x becomes
Unreal X, its z becomes Unreal Y and its height becomes Unreal Z, in
centimetres. objects.json already holds Unreal values.
",
        heightmap = land.heightmap,
        q = l.quads_per_section,
        cx = l.components_x,
        cy = l.components_y,
        rx = land.resolution[0],
        ry = land.resolution[1],
    )
}

/// The editor script. It reads objects.json from its own folder.
pub const SCRIPT: &str = r#""""Place a TerraForge scene in the open Unreal level.

Run it in the Unreal Editor 5 with Tools > Execute Python Script, or in the
Output Log: py "C:/path/to/import_terraforge.py".

It imports every mesh in meshes/ into /Game/TerraForge, gives each one a
material that shows its vertex colours, and places one Static Mesh Actor per
placed object in the Outliner folder TerraForge/Objects. Run it again after a
new export: the meshes are replaced and the actors it placed before are
removed first. The ground is a Landscape; unreal-import.txt says how to make it.
"""

import json
import os

import unreal

HERE = os.path.dirname(os.path.abspath(__file__))
DEST = "/Game/TerraForge"
FOLDER = "TerraForge/Objects"
MATERIAL = "M_TerraForgeVertexColour"


def load_scene():
    with open(os.path.join(HERE, "objects.json"), encoding="utf-8") as f:
        scene = json.load(f)
    if scene.get("format") != "terraforge.unreal_scene":
        raise RuntimeError("objects.json is not a TerraForge Unreal export")
    return scene


def vertex_colour_material():
    path = DEST + "/" + MATERIAL
    if unreal.EditorAssetLibrary.does_asset_exist(path):
        return unreal.EditorAssetLibrary.load_asset(path)
    tools = unreal.AssetToolsHelpers.get_asset_tools()
    material = tools.create_asset(MATERIAL, DEST, unreal.Material, unreal.MaterialFactoryNew())
    lib = unreal.MaterialEditingLibrary
    colour = lib.create_material_expression(material, unreal.MaterialExpressionVertexColor, -400, 0)
    lib.connect_material_property(colour, "", unreal.MaterialProperty.MP_BASE_COLOR)
    rough = lib.create_material_expression(material, unreal.MaterialExpressionConstant, -400, 200)
    rough.set_editor_property("r", 1.0)
    lib.connect_material_property(rough, "", unreal.MaterialProperty.MP_ROUGHNESS)
    # Leaves and grass are drawn from both sides in TerraForge.
    material.set_editor_property("two_sided", True)
    lib.recompile_material(material)
    unreal.EditorAssetLibrary.save_loaded_asset(material)
    return material


def find_static_mesh(paths):
    for path in paths:
        asset = unreal.EditorAssetLibrary.load_asset(str(path))
        if isinstance(asset, unreal.StaticMesh):
            return asset
    return None


def import_mesh(obj):
    dest = DEST + "/Meshes/" + obj["stem"]
    task = unreal.AssetImportTask()
    task.set_editor_property("filename", os.path.join(HERE, obj["mesh_file"]))
    task.set_editor_property("destination_path", dest)
    task.set_editor_property("automated", True)
    task.set_editor_property("replace_existing", True)
    task.set_editor_property("save", True)
    unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    mesh = find_static_mesh(task.get_editor_property("imported_object_paths"))
    if mesh is None:
        mesh = find_static_mesh(unreal.EditorAssetLibrary.list_assets(dest, recursive=True))
    return mesh


def remove_old_actors(actors):
    removed = 0
    for actor in actors.get_all_level_actors():
        if str(actor.get_folder_path()) == FOLDER:
            actors.destroy_actor(actor)
            removed += 1
    return removed


def main():
    scene = load_scene()
    actors = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    material = vertex_colour_material()
    meshes = []
    for obj in scene["objects"]:
        mesh = import_mesh(obj)
        if mesh is None:
            unreal.log_warning("TerraForge: could not import " + obj["mesh_file"])
        else:
            mesh.set_material(0, material)
            unreal.EditorAssetLibrary.save_loaded_asset(mesh)
        meshes.append(mesh)

    removed = remove_old_actors(actors)
    placed = 0
    instances = scene["instances"]
    with unreal.ScopedSlowTask(len(instances), "Placing TerraForge objects") as task:
        task.make_dialog(True)
        for inst in instances:
            if task.should_cancel():
                break
            task.enter_progress_frame(1)
            mesh = meshes[inst["object"]]
            if mesh is None:
                continue
            x, y, z = inst["location"]
            qx, qy, qz, qw = inst["rotation"]
            rotation = unreal.Quat(qx, qy, qz, qw).rotator()
            actor = actors.spawn_actor_from_object(mesh, unreal.Vector(x, y, z), rotation)
            if actor is None:
                continue
            s = inst["scale"]
            actor.set_actor_scale3d(unreal.Vector(s, s, s))
            actor.set_actor_label(inst["label"])
            actor.set_folder_path(FOLDER)
            placed += 1

    land = scene["landscape"]
    unreal.log(
        "TerraForge: placed {} objects (removed {} from the last run). "
        "Landscape: {} x {} points, scale {}, location {}; see unreal-import.txt.".format(
            placed, removed, land["resolution"][0], land["resolution"][1], land["scale"], land["location"]
        )
    )


main()
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_scene::{Owned, temp_dir};

    fn rotate(q: [f32; 4], v: Vec3) -> Vec3 {
        Quat::from_xyzw(q[0], q[1], q[2], q[3]) * v
    }

    #[test]
    fn positions_swap_y_and_z_in_centimetres() {
        assert_eq!(
            to_unreal(Vec3::new(1.0, 2.0, 3.0)),
            Vec3::new(100.0, 300.0, 200.0)
        );
    }

    #[test]
    fn rotations_match_the_mirrored_world() {
        // Whatever the rotation, turning a point and then converting it must
        // land where converting first and turning in Unreal lands.
        let rotations = [
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Quat::from_rotation_x(0.4),
            Quat::from_rotation_arc(Vec3::Y, Vec3::new(0.3, 1.0, -0.2).normalize())
                * Quat::from_rotation_y(1.3),
        ];
        let v = Vec3::new(0.7, -1.2, 2.5);
        for q in rotations {
            let tf_then_ue = to_unreal(q * v);
            let ue_then_turn = rotate(rotation_to_unreal(q), to_unreal(v));
            assert!(
                tf_then_ue.abs_diff_eq(ue_then_turn, 1e-3),
                "{q:?}: {tf_then_ue} vs {ue_then_turn}"
            );
        }
        // A quarter turn around TerraForge's up axis turns +x to -z, which in
        // Unreal is from +X to -Y.
        let q = rotation_to_unreal(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        assert!(rotate(q, Vec3::X).abs_diff_eq(Vec3::NEG_Y, 1e-5));
    }

    #[test]
    fn landscape_sizes_are_ones_unreal_accepts() {
        for (w, d) in [
            (257, 257),
            (513, 129),
            (1025, 1025),
            (2, 2),
            (4097, 4097),
            (100, 300),
        ] {
            let l = landscape_layout(w, d);
            assert!(SECTION_QUADS.contains(&l.quads_per_section));
            assert!((1..=2).contains(&l.sections_per_side));
            assert!((1..=MAX_COMPONENTS).contains(&l.components_x));
            assert!((1..=MAX_COMPONENTS).contains(&l.components_y));
            assert_eq!((l.resolution_x() - 1) % l.quads_per_component(), 0);
        }
        // Unreal's recommended sizes fit exactly.
        let l = landscape_layout(1009, 1009);
        assert_eq!((l.resolution_x(), l.resolution_y()), (1009, 1009));
        let l = landscape_layout(505, 253);
        assert_eq!((l.resolution_x(), l.resolution_y()), (505, 253));
        // TerraForge's 257-point terrain is one point off a single component.
        let l = landscape_layout(257, 257);
        assert_eq!(l.resolution_x(), 256);
        assert_eq!(l.components_x * l.components_y, 1);
    }

    #[test]
    fn heights_read_back_as_unreal_reads_them() {
        let heights = [-3.0, 0.0, 10.0, 41.0];
        let (z, scale_z, values) = landscape_heights(&heights);
        for (h, v) in heights.iter().zip(&values) {
            let cm = unreal_height(*v, z, scale_z);
            assert!(
                (cm - h * CM).abs() < 0.5 * scale_z / 128.0 + 1e-3,
                "{h} m read back as {cm} cm"
            );
        }
        let (z, scale_z, values) = landscape_heights(&[2.0, 2.0]);
        assert_eq!(values, vec![32768, 32768]);
        assert_eq!(unreal_height(32768, z, scale_z), 200.0);
    }

    #[test]
    fn writes_every_file_and_unreal_values() {
        let owned = Owned::new();
        let dir = temp_dir("unreal");
        let written = write(&owned.scene(), &dir).unwrap();
        for f in [
            OBJECTS_FILE,
            SCRIPT_FILE,
            HEIGHTMAP,
            README,
            "meshes/pine_tree.glb",
            "meshes/bush.glb",
            "landscape/layer_2_Dirt.png",
        ] {
            assert!(
                dir.join(f).exists(),
                "{f} missing; wrote {:?}",
                written.files
            );
        }
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join(OBJECTS_FILE)).unwrap())
                .unwrap();
        assert_eq!(json["format"], FORMAT);
        let second = &json["instances"][1];
        assert_eq!(second["label"], "pine_tree_2");
        assert_eq!(second["location"][0], 1000.0);
        assert_eq!(second["location"][1], 600.0);
        assert_eq!(second["location"][2], 200.0);
        assert_eq!(json["objects"][1]["mesh_file"], "meshes/bush.glb");
        // 9 x 5 points at 2 m: 16 m by 8 m. The nearest Unreal size is one
        // 7-quad section (8 x 8 points), so the ground is resampled.
        let land = &json["landscape"];
        let rx = land["resolution"][0].as_f64().unwrap();
        let sx = land["scale"][0].as_f64().unwrap();
        assert!(
            ((rx - 1.0) * sx - 1600.0).abs() < 1e-2,
            "covers 16 m: {land}"
        );
        assert_eq!(land["location"][0], 0.0);
        assert_eq!(land["panel_location"][0], 800.0);
        let script = std::fs::read_to_string(dir.join(SCRIPT_FILE)).unwrap();
        assert!(script.contains("terraforge.unreal_scene"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
