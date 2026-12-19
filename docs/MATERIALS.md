# Materials

The **Materials** tab is a node-based material and shader editor, like
Unreal's Material Editor but with plain names. You link small boxes
(nodes) to build up how a surface looks, see the result live, and export
the material to Unity URP.

![Materials mode](materials.png)

## Using it

| Where | What is there |
|---|---|
| Tool shelf | **Add node**. Click a node to add it to the graph. The short starting list covers most materials; **Show more nodes** opens the rest. |
| Library (left column) | Your materials. **New material**, **Duplicate**, **Remove** (removed files move to `materials/Removed/`, nothing is deleted). Right-click a material to **Copy** it, **Paste as a new material** or **Paste over this one** (it keeps its name and file, so the parts that use it change too). |
| Tool options strip | Material name, **Tidy up** (auto-arrange), **Show whole graph** (F), and a one-line hint. |
| Viewport | The node graph. |
| Inspector | Live preview (Ball, Box, Flat square; drag to turn it), the material's settings (surface Solid / See-through / Cut out, two-sided), the selected node's settings, **Export for Unity**, and the History list. |

Controls in the graph: drag a node's title to move it, drag from a dot on
the right of a node to a dot on the left of another to link them, drag a
linked input dot to unlink or move the line, drag empty space to move the
view, wheel to zoom, Shift+click to select more, Delete to remove.

Copy and paste: Ctrl+C copies the picked nodes and the links between them,
Ctrl+X cuts them, Ctrl+V pastes them under the mouse (in this material or
another one), Ctrl+D duplicates them and Ctrl+A picks every node. Ctrl+Shift+C
copies one node's settings and values, and Ctrl+Shift+V gives them to the
picked nodes of the same sort (such as a picture from one Picture node to
another). With no node picked, Ctrl+C copies the whole material and Ctrl+V
adds it as a new one. The same are on the right-click menus of nodes and of
empty graph space. In **Use this material on**, right-click a part to
**Copy its material** or **Paste material** onto it. The material output is
never copied. Every paste is one undo step.
A filled dot is linked, a hollow one is not. Every node and every dot has
a hover card with a plain one-line explanation. Every node shows a small
preview of its result, and **Material output** shows the live GPU preview.

Every change is one undo step in the editor's shared history (Ctrl+Z,
Ctrl+Y). Materials save themselves as you work.

Dropping a picture file (.png, .jpg, .tga, .bmp) onto the window in
Materials mode puts it in the selected **Image** node, or adds a new one.

### Using a material on scene parts

In the Inspector, **Use this material on** lists three groups:

- **Placed objects**: every object in the Paint and Scatter library. Ticking
  one draws every placed copy of it with the selected material.
- **Character**: the character loaded in Characters and Rigging, once there
  is one.
- **Ground layers**: every paint layer. Ticking one draws that layer's part
  of the ground with the material, blended with the other layers by how much
  of it is painted.

Unticking goes back to the part's own colours. Each part uses at most one
material, and ticking it for another material moves it. Each change is one
undo step.

How pictures are laid on:

- Placed objects and imported models have no texture positions of their
  own, so pictures are laid on from the sides of a box in the object's own
  space, repeating once per metre (box projection).
- A character gets the same projection, made once on its rest shape, so the
  pictures stay on the skin when it is posed or animated. While **Show which
  bone moves each part** is ticked, the character shows the bone colours
  instead.
- The ground is laid on from above, repeating every 2 metres along x and z.
- Meshes from the modelling tools use their own texture positions (see
  "For other parts of the code").

The material's colour replaces the part's vertex colours. The 3D view lights
it like the rest of the scene: sun, sky, cloud shadows, wet and snow cover,
and fog. Movies rendered from the Timeline show the materials too.

The choices are saved in `materials/object_materials.json`, a JSON object
from a key to the material's file name without `.tfmat`. Keys: the object's
library key (`"builtin:boulder"`), `"character:<name>"` and
`"ground:<layer name>"`, for example
`{ "builtin:boulder": "Bark", "ground:Rock": "Wet_stone" }`.

### In Unity

- **Placed objects**: see [export-objects.md](export-objects.md). The Unity
  shader's **Box UV** setting gives the same box projection.
- **Character**: **Export character for Unity** cuts the model's points where
  the box sides meet, writes the box projection as the model's own texture
  positions (`TEXCOORD_0`), names the model's material after the node
  material and writes the material into `exports/materials/<name>/`. Leave
  **Box UV** off on that material. See [CHARACTERS.md](CHARACTERS.md).
- **Ground layers**: Unity terrain layers cannot run a custom shader, so
  **Export terrain for Unity** works out one 2 m repeat of the material on
  the CPU into a colour texture, a normal map and a mask map. Nodes that read
  the place, direction or time give one still picture, and glow and opacity
  are left out; the export says so when that happens. See
  [TERRAIN.md](TERRAIN.md).

### Nodes

Starting list: Number, Colour, Image, Texture position (UV), Time, Add,
Subtract, Multiply, Divide, Blend between two (lerp), Edge glow (Fresnel),
and Material output (Base colour, Metallic, Roughness, Normal, Emissive
(glow), Opacity).

Under **Show more nodes**: Power, Smaller of two, Larger of two, One minus,
Remove minus sign, Wave (sine), Repeat 0 to 1, Round down, Flip sign, Make
length 1, Keep between 0 and 1, Keep between, Hard step, Soft step, Dot
product, Split into R, G, B, Combine R, G, B, Remove colour, Slide over
time, Cloudy noise, Position in the world, Surface direction, Direction to
the camera, Vertex colour.

Normal maps: set an Image node's kind to **Normal map** and link it to
Output's Normal. Numbers and colours can be ticked **Editable in Unity** so
they show as settings on the Unity material.

Up to 8 pictures per material (the GPU and Unity both limit texture slots).

## Files

- `materials/<name>.tfmat`: one file per material, RON text
  (`tf_material::Material::to_text` / `from_text`). It holds the graph
  (nodes, links, positions), the surface mode and picture paths.
- `exports/unity_materials/<name>/`: written by **Export for Unity**:
  - `<name>.shader`: a URP Lit shader named `TerraForge/Materials/<name>`
    (ForwardLit, ShadowCaster,
    DepthOnly, DepthNormals passes) with the graph compiled to HLSL.
  - `<name>.tfmaterial.json`: format 1. The shader name, surface mode,
    two-sided, cut-out level, and every texture (file, Unity property, sRGB
    or not, normal map or not), number and colour setting (Unity property,
    label, value; colours in both linear and sRGB). A Unity tool can build
    the material from it.
  - `Textures/`: copies of the pictures the material reads.
  - `README.txt`: the steps to set it up in Unity by hand.

Spaces: the graph works in TerraForge space with glTF texture positions
((0, 0) at the top-left). The Unity shader converts position and
directions with Unity = (-x, y, z) and flips texture positions, as
`export-notes.md` 0.1a decides, so the material looks the same.

## For other parts of the code

**Drawing a material on scene objects.** `tf_material::codegen::generate(&material, Lang::Wgsl)`
returns `Generated { function, images, settings }`. `function` is one WGSL
function, `fn material_surface(s: SurfaceIn) -> Surface`. Put
`codegen::WGSL_HELPERS` first (it declares `SurfaceIn`, `Surface` and the
helper functions), then declare `tf_sampler: sampler` and
`tf_image_0 .. tf_image_<n-1>: texture_2d<f32>` (one per entry of `images`,
in order), then the function. Call it from your fragment shader and light
the returned surface with your own lighting. `wgsl::preview_shader` and
`preview.rs` are a complete working example; `wgsl::validate` checks a
shader with naga before it reaches the driver.

**Materials on scene objects.** `tf_material::scene_material(&material, &images)`
returns a `SceneMaterial` (shader code, decoded pictures with mips, surface
settings and a `key` that changes whenever any of them do).
`Renderer::set_object_material(device, queue, mesh_index, Some(&scene))`
draws that instanced mesh with it; `None` goes back to vertex colours.
Pipelines are cached by `key`, so calling it again with an unchanged
material costs nothing. The shader is `tf_render`'s
`shaders/object_material.wgsl` around the generated function; it fills
`SurfaceIn.uv` with the box projection and the tangent frame from
`tf_box_uv`. The Unity shader has the same projection behind the
`_TFBoxUV` toggle (keyword `_TF_BOX_UV`); keep the two in step.

**Whole meshes with a material (characters, modelled meshes).**
`Renderer::set_material_mesh(device, queue, id, &vertices, &indices, &scene)`
draws one mesh of `MaterialMeshVertex` points with a material;
`update_material_mesh_vertices` moves its points without rebuilding it (for
posing), `remove_material_mesh(id)` takes it away. `id` is yours to choose;
`1 << 62` is the character's. A point uses its own `uv` ((0, 0) at the
picture's top-left) when `box_normal` is zero, and the box projection of
`box_pos` along `box_normal` otherwise. `tf_material::box_unwrap` makes
box-projected texture positions for a whole mesh, cutting points where the
box sides meet. For a mesh from `tf_model`, `material_uses::uv_mesh_vertices`
turns its points into `MaterialMeshVertex`es (it flips `v`, since `tf_model`
keeps (0, 0) at the bottom-left), and `MaterialsState::scene_named(stem, ..)`
finds the material a slot's `node_material` names.

**Ground layers with a material.** `Renderer::set_ground_materials(device,
queue, width, depth, layers)` takes, per layer, the material and how much of
it is painted at each grid point (`PaintLayers::material_cover`). Each is drawn
over the terrain with alpha blending. `tf_material::bake_tile` works a
material out on the CPU into flat pictures, as the terrain export does.

**The texture maker.** The graph itself is `crates/tf_graph`: `Graph<K>`
with stable `NodeId`s, typed pins via the `NodeKind` trait, links that
refuse loops, evaluation order (`order`) and **Tidy up**
(`arrange::auto_arrange`). The canvas is `apps/terraforge/src/graph_view.rs`:
`GraphView::show(ui, &mut graph, &look)` draws any `Graph<K>` given a
`GraphLook<K>` (titles, hover text, pin colours, previews) and returns
`GraphEvent`s (a change to record for undo, or a message). Neither knows
anything about materials.
The texture maker on the Textures page (docs/TEXTURES.md) uses both.
