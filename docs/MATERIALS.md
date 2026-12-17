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
| Library (left column) | Your materials. **New material**, **Copy**, **Remove** (removed files move to `materials/Removed/`, nothing is deleted). |
| Tool options strip | Material name, **Tidy up** (auto-arrange), **Show whole graph** (F), and a one-line hint. |
| Viewport | The node graph. |
| Inspector | Live preview (Ball, Box, Flat square; drag to turn it), the material's settings (surface Solid / See-through / Cut out, two-sided), the selected node's settings, **Export for Unity**, and the History list. |

Controls in the graph: drag a node's title to move it, drag from a dot on
the right of a node to a dot on the left of another to link them, drag a
linked input dot to unlink or move the line, drag empty space to move the
view, wheel to zoom, Shift+click to select more, Delete to remove.
A filled dot is linked, a hollow one is not. Every node and every dot has
a hover card with a plain one-line explanation. Every node shows a small
preview of its result, and **Material output** shows the live GPU preview.

Every change is one undo step in the editor's shared history (Ctrl+Z,
Ctrl+Y). Materials save themselves as you work.

Dropping a picture file (.png, .jpg, .tga, .bmp) onto the window in
Materials mode puts it in the selected **Image** node, or adds a new one.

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

**The texture maker.** The graph itself is `crates/tf_graph`: `Graph<K>`
with stable `NodeId`s, typed pins via the `NodeKind` trait, links that
refuse loops, evaluation order (`order`) and **Tidy up**
(`arrange::auto_arrange`). The canvas is `apps/terraforge/src/graph_view.rs`:
`GraphView::show(ui, &mut graph, &look)` draws any `Graph<K>` given a
`GraphLook<K>` (titles, hover text, pin colours, previews) and returns
`GraphEvent`s (a change to record for undo, or a message). Neither knows
anything about materials.
The texture maker on the Textures page (docs/TEXTURES.md) uses both.
