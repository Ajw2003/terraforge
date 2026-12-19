# Placed objects: export format for Unity

**File > Export placed objects for Unity** writes the folder `exports/unity_objects/`:

| file | contents |
|---|---|
| `objects.json` | every placed object, the objects they use and the pools (below) |
| `meshes/<name>.glb` | each used object's mesh, exactly as the editor draws it |
| `materials/<name>/` | each material that an exported object uses (Materials mode, **Use on placed objects**), exported as **Export for Unity** writes it |

The ground is exported on its own (the heightmap export). Object positions are world positions,
so they line up with the ground wherever the ground importer puts it, as long as both use the same
left/right mapping (see "Axes").

Source of truth: `apps/terraforge/src/export_objects.rs` (file) and
`crates/tf_scatter/src/placements.rs` (`Instance::placement`). Change this note with them.

## objects.json (format `terraforge.objects`, version 2)

```json
{
  "format": "terraforge.objects",
  "version": 2,
  "axes": "TerraForge axes: metres, +Y up, right-handed ...",
  "terrain": { "resolution_x": 257, "resolution_z": 257, "size_x": 256.0, "size_z": 256.0,
               "min_height": -3.2, "max_height": 41.0 },
  "objects": [
    { "id": 0, "key": "builtin:pine_tree", "name": "Pine tree", "category": "trees",
      "mesh_file": "meshes/pine_tree.glb", "height": 6.0 },
    { "id": 8, "key": "file:C:/models/oak.glb", "name": "oak", "category": "my_models",
      "mesh_file": "meshes/model_oak_8.glb", "source_file": "C:/models/oak.glb", "height": 7.5 }
  ],
  "pools": [
    { "name": "Forest edge", "entries": [ { "object": 0, "chance": 50.0, "percent": 50.0 } ] }
  ],
  "instances": [
    { "id": 1, "object": 0,
      "position": [12.5, 3.1, 40.2], "rotation": [0.0, 0.38, 0.0, 0.92], "scale": 1.1,
      "ground": { "x": 12.5, "z": 40.2, "sink": 0.0, "turn_degrees": 45.0, "lean_with_slope": 0.0 } }
  ]
}
```

- `objects` lists only objects that are placed or in a pool. `id` is what `instances[].object` and
  `pools[].entries[].object` point to. `key` is stable across sessions; `id` is only stable inside one file.
- `instances[].id` never changes while the object exists and is never reused, also after undo.
  Use it to match objects between two exports (for example to update a Unity scene in place).
- `position` is the object's base (its mesh origin) in world metres. `rotation` is a quaternion
  `[x, y, z, w]`. `scale` is the same on all three axes. Together: `world = position + rotation * (scale * vertex)`.
- `ground` is how the brush placed it, for rebuilding on ground that changed:
  `position = (x, ground_height(x, z) - sink, z)`;
  `up = normalize(lerp((0,1,0), ground_normal(x, z), lean_with_slope))` (straight up when 0);
  `rotation = from_to((0,1,0), up) * rotate_y(turn_degrees)`.
- `objects[].physics` is there only when the object is solid or a trigger zone: its collider, how
  it moves, its weight, bounce and grip. The record and how it maps to Unity are in docs/PHYSICS.md.
  Version 2 added it; nothing else changed, so a version 1 reader can ignore it.
- `objects[].material` is there only when the object uses a material:
  `{ "name": "Bark", "shader": "TerraForge/Materials/Bark", "folder": "materials/Bark",
  "settings_file": "materials/Bark/Bark.tfmaterial.json", "box_uv_toggle": "_TFBoxUV" }`.
  Make a Unity material from that shader and tick the box named by `box_uv_toggle`, because the
  meshes have no texture positions; the shader then projects pictures from the sides of a box in
  object space, once per metre, as the editor does. With a material, the vertex colours are not used.
- Pools: `chance` is the slider value (0 to 100); `percent` is the share of the pool (shares add up to 100).
  Picking: choose entry i with probability percent_i / 100.

## Meshes

Binary glTF 2.0: `POSITION`, `NORMAL`, `COLOR_0` (linear RGB, float) and 32-bit indices, one white
material (metallic 0, roughness 1). The colour is in the vertices, so the Unity material must use vertex
colour: the TerraForge shading in section 7 of the weather notes (`export-notes.md`), with albedo = vertex
colour. A plain Lit material shows white.
Mesh origin is where the editor's origin is (the base of built-in objects sits at y = 0).
Faces are drawn from both sides in the editor; use a two-sided (Cull Off) material for leaves and grass.

## Axes

Everything in the file is in TerraForge's axes (right-handed). The project's rule for Unity is
**Unity = (-x, y, z)** (`TerraForgeSpace.ToUnity` in the companion package):

- Position `(-px, py, pz)`.
- Rotation `(qx, -qy, -qz, qw)`; a turn of `t` degrees around Y becomes `-t`.
- Scale unchanged.
- Meshes: Unity's glTF importers (glTFast, UnityGLTF) also negate X, so the `.glb` files match with no extra step.

Check with the marker scene from the weather notes: an asymmetric object (for example a leaning tree)
near the +X, +Z corner must point the same way in both programs.
