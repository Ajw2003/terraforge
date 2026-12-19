# Textures

The **Textures** page of Materials mode makes tiling textures from linked
nodes, like Substance Designer but with plain names: noise, bricks,
planks, blur, warp, colour. You see every step as a small picture, the
finished texture on a ball, box or flat square, and bake it to PNG files
for Unity URP, or straight into a TerraForge material.

![Textures page](textures.png)

Presets, baked at 512 x 512 (base colour, normal map, height):

![Presets](texture-presets.jpg)

## Using it

Open **Materials**, then click **Textures** at the left of the tool
options strip (**Materials** goes back). The regions are the same as on
the Materials page:

| Where | What is there |
|---|---|
| Tool options strip | Materials / Textures switch, texture name, **Tidy up**, **Show whole graph** (F). |
| Tool shelf | **Add node**, in groups: Noise and patterns, Colour, Combine, Change, Pictures and painting. **Show more nodes** opens the rest. |
| Library (left column) | **Start from a preset** first (Stone, Wood, Grass, Sand, Painted paper, Bricks, Blank), then your textures with **Duplicate** and **Remove** (removed files move to `textures/Removed/`). Right-click a texture to **Copy** it, **Paste as a new texture** or **Paste over this one**. |
| Viewport | The node graph, on the same canvas as materials. |
| Inspector | Preview (**On a shape**: Ball, Box, Flat square, drag to turn), the seven **Finished maps** (click one to see it large, two by two so you can check the edges meet), the picked node's settings or the texture's settings (name, **Size**), then **Use it**: **Make a material from this** and **Export for Unity**, then History. |

Graph controls are the material graph's: drag a title to move a node, drag
from a dot on the right to a dot on the left to link, drag empty space to
move the view, wheel to zoom, Delete to remove. Every node, dot, preset and
setting has a hover card. Copy and paste work as in the material graph
(Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+D, Ctrl+Shift+C and Ctrl+Shift+V, and the
right-click menus); nodes paste from one texture into another.

Each node's settings show the 3 to 6 most used first; the rest are under
**Advanced** (open by default with **Full** detail in Settings). Sizes are
given as **% of width**, so a texture looks the same at every size.
**Variation** picks a random layout (**Try another** steps through them).
**Inputs with no line** set the value an input uses until something is
linked to it.

Every change is one step in the editor's shared undo list. Textures save
themselves as you work, to `textures/<name>.tftex`.

While you edit, textures are worked out at 256 x 256 (only the nodes that
changed are worked out again). Bakes use the texture's **Size** (256 to
4096) and run in the background.

Dropping a picture file on the window puts it in the picked **Picture**
node, or adds one.

### Nodes

Every node's output tiles: its left edge meets its right, its top meets its
bottom. Pins are coloured by what they carry: grey (one number per pixel),
colour, bumps (normal map), or "same as the input" (amber).

| Group | Nodes |
|---|---|
| Noise and patterns | Noise (Clouds, Perlin, Ridges, Speckles, Cells), Bricks, Tiles, Planks, Cells, and under Show more: Scales, Waves, Gradient (across, down, round), Grey value |
| Colour | Solid colour, Colour from grey (a gradient map), and under Show more: Adjust colour (hue, colour strength, lightness), To grey |
| Combine | Blend: Cover, Add, Subtract, Multiply, Screen, Overlay, Lighter or Darker of the two, Difference, with a Mask |
| Change | Levels, Blur, Warp, and under Show more: Curves (drag points, double-click to add, right-click to remove), Invert, Find edges, Bumps from height (normal), Shadows in creases (ambient occlusion from height), Make seamless, Repeat and shift |
| Pictures and painting | Picture (a PNG, JPG, TGA or BMP, stretched to the texture), Painted layer |

Patterns have extra outputs: Bricks and Tiles give **Shape** and **Random**
(one grey per brick, for colour changes); Planks add **Grain**; Cells give
**Distance**, **Borders** and **Random**; Picture and Painted layer give
**Colour** and **Alpha** / **Mask**.

**Texture output** takes Base colour, Normal, Roughness, Metallic, Height,
Emissive (glow) and Ambient occlusion. With nothing linked to Normal, the
normal map is made from Height using the output's **Bump depth**.

## Files

- `textures/<name>.tftex`: one file per texture, RON text
  (`tf_texture::TextureDoc::to_text` / `from_text`): name, size, graph.
- **Make a material from this** bakes into `textures/<name>/` and adds a
  material whose Image nodes read those files (Base colour, Normal map,
  Metallic through Split R, Roughness through Split R, and Emissive when
  something glows), then shows it on the Materials page. Doing it again
  rewrites the pictures and the material shows them; no second material is
  made.
- **Export for Unity** writes `exports/unity_textures/<name>/`:

| File | Unity slot | Import settings |
|---|---|---|
| `<name>_BaseColor.png` | Base Map | sRGB on |
| `<name>_Normal.png` | Normal Map | Texture Type: Normal map |
| `<name>_MetallicSmoothness.png` | Metallic Map, Smoothness Source: Metallic Alpha | sRGB off. R = G = B = metallic, A = 1 - roughness |
| `<name>_Occlusion.png` | Occlusion Map | sRGB off |
| `<name>_Height.png` | Height Map (parallax), if wanted | 16-bit grey, sRGB off |
| `<name>_Roughness.png` | not used by URP Lit; for other engines | sRGB off |
| `<name>_Emission.png` | Emission Map (only when something glows) | sRGB on |
| `<name>.tftexture.json` | | the list above as data (format 1) |
| `README.txt` | | the steps to set it up by hand |

Every PNG is square, its first row is the top of the picture, and normal
maps have green pointing up the picture (OpenGL style), which is what
Unity expects. No channel needs flipping. Use Linear colour space.

## For other parts of the code

- `crates/tf_texture`: `TextureDoc`, the nodes (`TexOp`, `TexNode`), the
  maths (`ops::compute`), `Evaluator` (cached work-out of a graph at a
  size), `final_maps` / `bake` (the seven finished `Map`s), `export`
  (`write_maps`, `export_unity`) and `presets::build`. It has no UI and no
  GPU code. `cargo run --release -p tf_texture --example preset_sheet -- out.png 256`
  saves a picture of every preset.
- `apps/terraforge/src/textures.rs`: the page. It reuses
  `graph_view.rs` for the canvas and `tf_material::MaterialPreview` for
  the 3D preview (the maps go in as in-memory pictures).
- **Painted layers (for 3D texture painting).** A **Painted layer** node
  reads layer `<layer>` of the texture through `tf_texture::Sources::painted`.
  In the editor that is `textures/<texture>/painted/<layer>.png` (names go
  through `tf_texture::texture::file_stem`). A painting tool can write that
  PNG (any size; it is stretched to the texture's size, alpha is the
  **Mask** output), then call `PictureFiles::reload` (or bump `Sources::version`)
  so the graph works it out again. `TextureDoc::painted_layers` lists the
  layer names a texture uses.
