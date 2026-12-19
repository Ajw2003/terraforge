# Scene exports for Godot, Unreal and USD

The File menu has three entries, shown in Terrain, Scene and Paint and Scatter modes:

| menu entry | folder written | open it in |
|---|---|---|
| **Export scene for Godot** | `exports/godot_scene/` | Godot 4: copy the folder into the project, open `terraforge_scene.tscn` |
| **Export scene for Unreal** | `exports/unreal_scene/` | Unreal Engine 5: make a Landscape from the heightmap, then run `import_terraforge.py` |
| **Export scene as USD (.usda)** | `exports/usd_scene/` | Any USD tool: usdview, Omniverse, Houdini, Blender, Maya, Unreal or Unity's USD importers |

Each export holds **the ground** (with its paint layers) and **every placed object** (object
brushes and the Place tool), at its world position, turn and size. Each object's mesh is written
once and every copy points to it. Plants, water, characters, effects and the timeline are not in
these exports yet (see "Not in this version"). Running an export again writes over the files of
the last one in the same folder; files from objects you have since removed stay until you delete
them.

The editor's status line says what was written, and anything that was changed on the way (for
example an Unreal resample) shows as a notice.

Source of truth: `crates/tf_engines` (file layouts, axis rules, all tests) and
`apps/terraforge/src/engine_exports.rs` (menu entries, collecting the scene). Change this note
with them. `cargo run -p tf_engines --example write_samples -- <folder>` writes all three
exports of a small sample scene, for checking with outside tools.

## Axes

TerraForge works in metres, +Y up, right-handed (the same as glTF).

| target | rule | why |
|---|---|---|
| Godot 4 | no change | Godot is metres, +Y up, right-handed |
| USD | no change | the stage says `upAxis = "Y"` and `metersPerUnit = 1` |
| Unreal 5 | Unreal = (x, z, y) × 100 | Unreal is centimetres, +Z up, left-handed; this is the same mapping Unreal's own glTF importer (Interchange) uses, so meshes and placements agree |

For Unreal, a turn (quaternion x, y, z, w) becomes (−x, −z, −y, w). A test checks that turning a
point and then converting it gives the same answer as converting both and turning in Unreal.

The heightmap and layer images all use plain grid order: image column = TerraForge x, image row
= TerraForge z. (The Unity exports mirror x instead, because Unity is left-handed with +Y up.)

## Godot (`exports/godot_scene/`)

| file | contents |
|---|---|
| `terraforge_scene.tscn` | the scene (text format 3) |
| `ground/ground.glb` | the ground mesh with its paint colours as vertex colours |
| `ground/ground_shape.tres` | a `HeightMapShape3D` for collision |
| `ground/heightmap.r16`, `ground/heightmap.png` | 16-bit heightmaps (for Terrain3D or other terrain add-ons) |
| `ground/layer_N_Name.png` | one 8-bit weight map per paint layer; the layers add up to 255 at every point |
| `sounds/` | placed sounds and weather sound layers, played by the **Sounds** node's players (docs/SOUND.md) |
| `meshes/<name>.glb` | each used object's mesh |
| `README-godot.txt` | the steps, the heightmap's height range and spacing |

Scene tree:

```
TerraForgeScene (Node3D)
├─ Ground          instance of ground/ground.glb
├─ GroundBody      StaticBody3D
│  └─ GroundShape  CollisionShape3D using ground_shape.tres
└─ Objects (Node3D)
   ├─ <name>_<id>  instance of meshes/<name>.glb, one per placed copy
   └─ <name>_<id>  a solid copy: StaticBody3D, RigidBody3D, AnimatableBody3D or Area3D
      ├─ Model     instance of meshes/<name>.glb
      └─ Shape     CollisionShape3D
```

A copy of an object set to Solid or Trigger zone is a body. The body holds the place and turn; the
model and its shape under it hold the size, because Godot bodies should not be scaled. Each object
kind's shape (and, for Pushed by physics, its `PhysicsMaterial`) is written once in the scene as a
`[sub_resource]` and shared by its copies. docs/PHYSICS.md has the full table.

All paths in the scene are relative, so the folder works anywhere inside a Godot project.
`Transform3D(...)` is written the way Godot writes it: the three basis rows, then the origin.

`HeightMapShape3D` always puts its points 1 unit apart around its middle, so the shape holds
heights divided by the ground's spacing and the `GroundShape` node is scaled by the spacing and
moved to the ground's middle. Godot's glTF importer shows vertex colours by itself, so the ground
and objects look as they do in TerraForge.

## Unreal (`exports/unreal_scene/`)

| file | contents |
|---|---|
| `landscape/heightmap.png` | 16-bit heightmap for **Landscape > New > Import from File** |
| `landscape/layer_N_Name.png` | one 8-bit weight map per paint layer, at the landscape's resolution |
| `meshes/<name>.glb` | each used object's mesh |
| `objects.json` | the landscape settings and every placed object, in Unreal units (format below) |
| `import_terraforge.py` | Unreal Python script that imports the meshes and places the objects |
| `unreal-import.txt` | step by step: the numbers to type in the New Landscape panel, then the script |

**Landscape sizes.** Unreal only makes landscapes of certain sizes: components × sections ×
quads + 1 points per side, with 7, 15, 31, 63, 127 or 255 quads per section, 1×1 or 2×2 sections
per component and up to 32 components per side. The export picks the valid size closest to the
ground's resolution (an exact fit when there is one, else the fewest components), and resamples
the ground to it when needed. The ground still covers the same area: the X and Y scale are set so
it does. A resample shows as a notice.

**Heights.** In a landscape, the value 32768 sits at the actor's Z and the 16-bit range spans
512 × Z scale centimetres. The export sets the actor's Z to the middle of the ground's height
range and the Z scale so the range fits, so heights keep their full 16-bit detail. A flat ground
gets Z scale 100.

**Location.** The New Landscape panel asks for the landscape's middle. `unreal-import.txt` gives
that number; afterwards the Landscape actor's own location is its corner, which lines up with
TerraForge's origin, so objects land on the ground.

**The script** (Tools > Execute Python Script; needs the Python Editor Script Plugin, on by
default in Unreal 5):

- imports each `meshes/<name>.glb` into `/Game/TerraForge/Meshes/<name>`;
- makes one two-sided material, `M_TerraForgeVertexColour`, that shows vertex colours, and gives
  it to every imported mesh;
- removes the actors it placed last time (Outliner folder `TerraForge/Objects`) and places one
  Static Mesh Actor per copy, labelled `<name>_<id>`.

### objects.json (format `terraforge.unreal_scene`, version 1)

```json
{
  "format": "terraforge.unreal_scene",
  "version": 1,
  "units": "centimetres",
  "axes": "Unreal = (x, z, y) * 100 from TerraForge ...",
  "landscape": {
    "heightmap": "landscape/heightmap.png",
    "resolution": [505, 253],
    "layout": { "quads_per_section": 63, "sections_per_side": 2,
                "components_x": 4, "components_y": 2 },
    "location": [0, 0, 1250],
    "panel_location": [25200, 12600, 1250],
    "scale": [100, 100, 48.8],
    "layers": [ { "file": "landscape/layer_1_Grass.png", "name": "Grass" } ]
  },
  "objects": [
    { "key": "builtin:pine_tree", "name": "Pine tree", "stem": "pine_tree",
      "mesh_file": "meshes/pine_tree.glb" }
  ],
  "instances": [
    { "id": 2, "object": 0, "label": "pine_tree_2",
      "location": [1000, 600, 200], "rotation": [0, -0.7071, 0, 0.7071], "scale": 2 }
  ]
}
```

`object` is an index into `objects`. `rotation` is an Unreal quaternion (x, y, z, w) and `scale`
is one number for all three axes.

## USD (`exports/usd_scene/`)

| file | contents |
|---|---|
| `scene.usda` | the stage: open this one |
| `ground.usda` | the ground mesh |
| `meshes/<name>.usda` | each used object's mesh |
| `README-usd.txt` | what is where |

```
/World (Xform, kind = assembly, the default prim)
├─ Ground   references ground.usda
└─ Objects  (Xform, kind = group)
   └─ <name>_<id>   instanceable Xform referencing meshes/<name>.usda
```

Each copy has `xformOp:translate`, `xformOp:orient` (a `quatf`, written real part first, as USD
does) and `xformOp:scale`, in that order. Because each copy is instanceable and points to the same
file, USD tools load one mesh per object no matter how many copies there are.

Each mesh file holds one `Mesh` with points, normals and `primvars:displayColor` (the vertex
colours), plus a `UsdPreviewSurface` material that reads those colours through a
`UsdPrimvarReader_float3`, so the colours show in tools that ignore `displayColor`. Triangles are
counter-clockwise (`orientation = "rightHanded"`). Object meshes are double-sided; the ground is
not.

## Not in this version

- **Plants** (Paint plants): the plants export for Unity covers them; engine scenes will follow.
- **Water, characters, effects and the timeline.** Whole scenes with animation come through the
  planned glTF scene export (M7); the engine exports will reuse it rather than repeat it.
- **Materials made in Materials mode.** Objects keep their vertex colours.
- **Sound in Unreal and USD.** Godot places every sound; Unity has its own sound export
  (docs/SOUND.md).
- **Importing USD.** Only writing is built.
- **Physics in Unreal and USD.** Godot has it; the other two come later.

## Checked so far

Unit tests cover the axis rules, the Godot transform order, landscape sizes and height packing,
16-bit PNGs, the weight maps, and each file layout. The files have not yet been opened in Godot
or Unreal themselves; if something lands in the wrong place there, the axis rules above are the
first thing to check.
