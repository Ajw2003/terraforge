//! USD export: a text stage (`.usda`) with the ground and every placed
//! object, for film pipelines, Omniverse, Houdini, Blender and usdview.
//!
//! USD can be set to TerraForge's axes exactly (`upAxis = "Y"`,
//! `metersPerUnit = 1`, right-handed), so nothing is converted. Each object's
//! mesh is its own file in `meshes/`, and every placed copy is an
//! instanceable reference to it, so a forest of one tree stores the tree once.
//! Meshes carry their colours as `primvars:displayColor` with a
//! `UsdPreviewSurface` material that reads them, so they show in colour in
//! viewers and renderers alike.

use std::fmt::Write as _;
use std::path::Path;

use tf_assets::MeshData;
use tf_core::glam::Vec3;

use crate::grid::ground_mesh;
use crate::{Scene, SceneInstance, Written, num, rel};

pub const FOLDER: &str = "usd_scene";
pub const STAGE_FILE: &str = "scene.usda";
pub const GROUND_FILE: &str = "ground.usda";
pub const README: &str = "README-usd.txt";

/// Write the USD folder into `dir`.
pub fn write(scene: &Scene, dir: &Path) -> std::io::Result<Written> {
    let mut out = Written::default();
    let ground = ground_mesh(scene.terrain, scene.paint);
    out.save(dir.join(GROUND_FILE), asset_layer("Ground", &ground, false))?;
    for o in &scene.objects {
        out.save(
            dir.join(mesh_file(&o.stem)),
            asset_layer(&prim_name(&o.stem), o.mesh, true),
        )?;
    }
    out.save(dir.join(STAGE_FILE), stage(scene))?;
    out.save(dir.join(README), readme(scene))?;
    out.note = format!(
        "Open {STAGE_FILE} in {} with any USD tool (usdview, Omniverse, Houdini, Blender). {README} there has the details.",
        rel(dir.parent().unwrap_or(dir), dir)
    );
    Ok(out)
}

pub fn mesh_file(stem: &str) -> String {
    format!("meshes/{stem}.usda")
}

/// A name USD accepts for a prim: letters, digits and `_`, not starting
/// with a digit.
pub fn prim_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    s
}

fn header(default_prim: &str, doc: &str) -> String {
    format!(
        "#usda 1.0\n(\n    defaultPrim = \"{default_prim}\"\n    doc = \"{doc}\"\n    metersPerUnit = 1\n    upAxis = \"Y\"\n)\n\n"
    )
}

/// The top-level stage: the ground and one instanceable reference per
/// placed object, each with its own place, turn and size.
pub fn stage(scene: &Scene) -> String {
    let mut s = header(
        "World",
        "TerraForge scene. Axes: metres, +Y up, right-handed.",
    );
    s.push_str("def Xform \"World\" (\n    kind = \"assembly\"\n)\n{\n");
    let _ = write!(
        s,
        "    def Xform \"Ground\" (\n        prepend references = @./{GROUND_FILE}@\n    )\n    {{\n    }}\n\n"
    );
    s.push_str("    def Xform \"Objects\" (\n        kind = \"group\"\n    )\n    {\n");
    let mut first = true;
    for i in &scene.instances {
        let Some(o) = scene.objects.get(i.object) else {
            continue;
        };
        if !first {
            s.push('\n');
        }
        first = false;
        let _ = write!(
            s,
            "        def Xform \"{name}\" (\n            instanceable = true\n            prepend references = @./{file}@\n        )\n        {{\n{ops}        }}\n",
            name = instance_name(&o.stem, i),
            file = mesh_file(&o.stem),
            ops = xform_ops(i, "            "),
        );
    }
    s.push_str("    }\n}\n");
    s
}

/// `<stem>_<id>`, as a prim name.
pub fn instance_name(stem: &str, i: &SceneInstance) -> String {
    prim_name(&format!("{stem}_{}", i.id))
}

/// Translate, then orient, then scale. USD writes quaternions real part
/// first: (w, x, y, z).
fn xform_ops(i: &SceneInstance, indent: &str) -> String {
    let q = i.rotation.normalize();
    format!(
        "{indent}double3 xformOp:translate = {}\n{indent}quatf xformOp:orient = ({}, {}, {}, {})\n{indent}float3 xformOp:scale = ({s}, {s}, {s})\n{indent}uniform token[] xformOpOrder = [\"xformOp:translate\", \"xformOp:orient\", \"xformOp:scale\"]\n",
        tuple(i.position),
        num(q.w),
        num(q.x),
        num(q.y),
        num(q.z),
        s = num(i.scale),
    )
}

fn tuple(v: Vec3) -> String {
    format!("({}, {}, {})", num(v.x), num(v.y), num(v.z))
}

/// One mesh as its own layer: an Xform model named `root` holding the mesh
/// and a material that shows its vertex colours.
pub fn asset_layer(root: &str, mesh: &MeshData, double_sided: bool) -> String {
    let vertices = mesh.vertices.len();
    let mut s = String::with_capacity(vertices * 100 + mesh.indices.len() * 8 + 2000);
    s.push_str(&header(root, "Made by TerraForge."));
    let (lo, hi) = mesh.bounds();
    let looks = format!("/{root}/Looks/VertexColour");
    let _ = write!(
        s,
        "def Xform \"{root}\" (\n    kind = \"component\"\n)\n{{\n    def Mesh \"Mesh\" (\n        prepend apiSchemas = [\"MaterialBindingAPI\"]\n    )\n    {{\n        uniform bool doubleSided = {}\n        float3[] extent = [{}, {}]\n",
        if double_sided { 1 } else { 0 },
        tuple(lo),
        tuple(hi)
    );
    s.push_str("        int[] faceVertexCounts = [");
    join(&mut s, (0..mesh.indices.len() / 3).map(|_| "3".to_string()));
    s.push_str("]\n        int[] faceVertexIndices = [");
    join(&mut s, mesh.indices.iter().map(|i| i.to_string()));
    let _ = writeln!(s, "]\n        rel material:binding = <{looks}>");
    s.push_str("        normal3f[] normals = [");
    join(&mut s, mesh.vertices.iter().map(|v| tuple(v.normal.into())));
    s.push_str("] (\n            interpolation = \"vertex\"\n        )\n");
    s.push_str("        uniform token orientation = \"rightHanded\"\n        point3f[] points = [");
    join(
        &mut s,
        mesh.vertices.iter().map(|v| tuple(v.position.into())),
    );
    s.push_str("]\n        color3f[] primvars:displayColor = [");
    join(&mut s, mesh.vertices.iter().map(|v| tuple(v.color.into())));
    s.push_str("] (\n            interpolation = \"vertex\"\n        )\n");
    s.push_str("        uniform token subdivisionScheme = \"none\"\n    }\n\n");
    let _ = write!(
        s,
        "    def Scope \"Looks\"
    {{
        def Material \"VertexColour\"
        {{
            token outputs:surface.connect = <{looks}/Surface.outputs:surface>

            def Shader \"Surface\"
            {{
                uniform token info:id = \"UsdPreviewSurface\"
                color3f inputs:diffuseColor.connect = <{looks}/Colour.outputs:result>
                float inputs:metallic = 0
                float inputs:roughness = 1
                token outputs:surface
            }}

            def Shader \"Colour\"
            {{
                uniform token info:id = \"UsdPrimvarReader_float3\"
                float3 inputs:fallback = (1, 1, 1)
                string inputs:varname = \"displayColor\"
                float3 outputs:result
            }}
        }}
    }}
}}
"
    );
    s
}

fn join(s: &mut String, items: impl Iterator<Item = String>) {
    for (k, item) in items.enumerate() {
        if k > 0 {
            s.push_str(", ");
        }
        s.push_str(&item);
    }
}

fn readme(scene: &Scene) -> String {
    let size = scene.terrain.size();
    format!(
        "TerraForge scene as USD
=======================

Open {STAGE_FILE}. It holds:
  /World/Ground     the ground mesh ({GROUND_FILE}), its paint in the vertex colours
  /World/Objects    {count} placed objects; each is an instanceable reference
                    to its model in meshes/, with its own translate, orient
                    and scale

Axes: metres (metersPerUnit = 1), +Y up (upAxis = \"Y\"), right-handed, the
same as TerraForge, so nothing is converted. The ground runs from x = 0 to
{sx} m and z = 0 to {sz} m. Tools that prefer +Z up (Houdini can, Blender
does) turn the stage on import because upAxis says Y.

Colours: every mesh has primvars:displayColor (linear) and a
UsdPreviewSurface material that reads it, so the colours show in viewers and
in renderers that read UsdPreviewSurface.

The files are plain text (.usda). To make them smaller, convert with
usdcat: usdcat {STAGE_FILE} -o scene.usdc --flatten
",
        count = scene.instances.len(),
        sx = num(size.x),
        sz = num(size.y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_scene::{Owned, temp_dir};
    use tf_core::glam::Quat;

    #[test]
    fn prim_names_are_valid() {
        assert_eq!(prim_name("pine_tree"), "pine_tree");
        assert_eq!(prim_name("model-oak 2"), "model_oak_2");
        assert_eq!(prim_name("3d_rock"), "_3d_rock");
        assert_eq!(prim_name(""), "_");
    }

    #[test]
    fn stage_references_each_mesh_with_its_transform() {
        let owned = Owned::new();
        let text = stage(&owned.scene());
        assert!(text.starts_with("#usda 1.0\n"));
        assert!(text.contains("defaultPrim = \"World\""));
        assert!(text.contains("metersPerUnit = 1"));
        assert!(text.contains("upAxis = \"Y\""));
        assert!(text.contains("prepend references = @./ground.usda@"));
        assert_eq!(text.matches("instanceable = true").count(), 3);
        assert!(text.contains("def Xform \"pine_tree_2\""));
        assert!(text.contains("double3 xformOp:translate = (10, 2, 6)"));
        // A quarter turn around +Y, real part first.
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2).normalize();
        let orient = format!(
            "quatf xformOp:orient = ({}, 0, {}, 0)",
            num(turn.w),
            num(turn.y)
        );
        assert!(text.contains(&orient), "{text}");
        assert!(text.contains("float3 xformOp:scale = (2, 2, 2)"));
        // Braces balance.
        assert_eq!(text.matches('{').count(), text.matches('}').count());
    }

    #[test]
    fn asset_layer_holds_mesh_and_material() {
        let owned = Owned::new();
        let scene = owned.scene();
        let mesh = scene.objects[0].mesh;
        let text = asset_layer("pine_tree", mesh, true);
        assert!(text.contains("defaultPrim = \"pine_tree\""));
        assert!(text.contains("uniform bool doubleSided = 1"));
        assert!(text.contains("rel material:binding = </pine_tree/Looks/VertexColour>"));
        assert!(text.contains("uniform token info:id = \"UsdPreviewSurface\""));
        let counts = text.split("int[] faceVertexCounts = [").nth(1).unwrap();
        let counts = counts.split(']').next().unwrap().split(", ").count();
        assert_eq!(counts, mesh.triangle_count());
        let points = text.split("point3f[] points = [").nth(1).unwrap();
        let points = points.split(']').next().unwrap().matches('(').count();
        assert_eq!(points, mesh.vertices.len());
        assert_eq!(text.matches('{').count(), text.matches('}').count());
    }

    #[test]
    fn writes_every_file() {
        let owned = Owned::new();
        let dir = temp_dir("usd");
        let written = write(&owned.scene(), &dir).unwrap();
        for f in [
            STAGE_FILE,
            GROUND_FILE,
            README,
            "meshes/pine_tree.usda",
            "meshes/bush.usda",
        ] {
            assert!(
                dir.join(f).exists(),
                "{f} missing; wrote {:?}",
                written.files
            );
        }
        let ground = std::fs::read_to_string(dir.join(GROUND_FILE)).unwrap();
        assert!(ground.contains("uniform bool doubleSided = 0"));
        assert!(ground.contains("defaultPrim = \"Ground\""));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
