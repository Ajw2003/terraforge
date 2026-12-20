# Terrain tools

**In short:** the terrain is a grid of heights (the heightmap) plus a set of
paint layers that say which ground material covers each point. The Sculpt
ground tool changes heights, the Paint ground tool changes layers, and both
can be undone. Big changes show a preview first.

To build the ground from linked steps (noise, shapes, erosion, terraces and
masks) instead of by hand, use the Terrain graph tool: docs/TERRAIN-GRAPH.md.

## Key words

- **Heightmap:** a grid of numbers, one height per point.
- **Paint layer:** one ground material, such as grass or rock. Each point
  mixes the layers by weight, and the weights add up to 1.
- **Splat map:** an image that stores four paint layers at once, one in each
  colour channel (red, green, blue, alpha). Unity calls the same data an
  alphamap.
- **Erosion:** wearing land down the way weather does. Slope crumbling moves
  soil off steep spots; water erosion lets rain drops carry soil downhill.
  After erosion, a clean-up pass pulls lone spikes, and ridges or cracks only
  one point wide, back in line with their neighbours, so lighting stays smooth.
- **Falloff (Edge):** how a brush fades from its centre to its edge.

## Tools

| Tool | Brush | What it does |
|---|---|---|
| Sculpt ground (2; also last in Model mode's Tool shelf, with no number key there) | Raise / Lower | Builds up or digs down. Shift does the opposite. |
| | Smooth | Evens out bumps. |
| | Flatten | Levels to the height where the stroke started. |
| | Ramp | Click the start, then the end: an even slope between them. Size sets the half-width. The ramp follows the mouse as a preview until the second click. |
| | Erode | Steep spots crumble and rain drops cut small channels, only inside the circle. Erosion settings (Rain, Channel width, Soften after, Remove spikes, and in Full panels Digging, Soil settling, Soil carried, Straight channels, Drying, Water travel, Crumble slopes steeper than, Pattern number) are shared with Erode whole terrain. |
| Paint ground (3) | Paint | Paints the chosen layer. Shift removes it. |
| | Remove | Takes the chosen layer away; the other layers fill in. Shift paints instead. |
| | Blend | Softens the edges between all layers under the circle. |
| | Patches | Paints in uneven patches. Patch size sets how wide they are. |
| | Speckles | Paints small spots. Spots (%) sets how many. |

Paint ground opens ready to paint when you switch to Paint and Scatter,
and picking a layer or a brush type switches back to it. In Full panels,
**Only paint on** limits any brush to slopes between two angles (°) or
heights between two values (m), with a soft edge so there is no hard line.

The **Layers** list shows each layer's colour (click to change it), how much
of the terrain it covers, and the material it uses. Drag a layer's name up
or down the list to move it; a line shows where it will go. For the chosen
layer: rename it, pick what it **Looks like**, move it up or down, copy it,
or remove it and say which layer takes over its ground (with a preview).
**New layer** adds a layer with your own colour and name just after the
chosen one. Up to 16 layers. Every change is one undo step.

**Looks like** offers:

- **Its colour:** the flat colour.
- **A material** from Materials mode.
- **A texture** from the Textures page of Materials mode. TerraForge bakes
  the texture's pictures in the background (a spinner shows under the
  menu), makes a material that reads them (or reuses the one "Make a
  material from this" made), and paints the layer with it. Picking it again
  bakes the pictures again, so later texture edits show.
- **A picture file...** (PNG, JPG, TGA or BMP). It becomes a material that
  uses the picture as its base colour.

Textures and pictures repeat every 2 metres, like any ground material, and
export to Unity the same way (see "Layers that use a node material"). The
new material and the layer's new look are one undo step.

Whole-terrain actions, each with a preview: New flat or hilly terrain,
Import heightmap, Auto paint by slope, Fill with a layer, Erode whole
terrain (Full panels).

## How it fits together

| Code | What it holds |
|---|---|
| `tf_terrain::Heightmap` | Heights, lookup, raycast |
| `tf_terrain::Brush`, `BrushMode` | Raise, Lower, Smooth, Flatten, Erode (Ramp is `tf_terrain::Ramp`) |
| `tf_terrain::erosion`, `ErosionSettings`, `erode_terrain` | Slope crumbling, water erosion over a channel width, and the spike clean-up (`spike_fix`, `SPIKE_LIMIT`), seeded so results repeat |
| `tf_terrain::build_mesh`, `TerrainVertex` | One mesh for a whole terrain: position, normal, colour and grid UVs (48 bytes, UV at shader location 3). UVs come from the grid only, so sculpting never stretches them. The editor draws chunks instead (see Big terrains and chunks); examples and tests still use this. |
| `tf_terrain::ChunkGrid`, `build_chunk_mesh`, `choose_step`, `TerrainPatch` | Chunks: the grid of 64 x 64 cell pieces, one mesh per chunk at a detail step, the detail rule, and undo records that hold only some chunks |
| `apps/terraforge/src/terrain_view.rs` | Which chunks the graphics card holds and which must be sent again |
| `tf_terrain::PaintLayers`, `PaintBrush`, `PaintKind`, `PaintLimits` | Layer weights (`u16` per layer per point), painting (`paint_on` with brush types and slope or height limits), layer insert, copy, move, remove into another layer, coverage, auto paint, splat and mask images. Up to `MAX_LAYERS` (16) layers, each with a fixed `id` |
| `apps/terraforge/src/ground_looks.rs` | Painting a layer with a texture or a picture file: makes or reuses the material and sets the layer's look in one undo step |
| `tf_terrain::import_heightmap` | RAW (16-bit, Windows or Mac byte order) and PNG (8 or 16-bit) |
| `tf_terrain::to_raw16`, `to_png16` | Heightmap export |
| `apps/terraforge/src/terrain_tools.rs` | Sculpt and Paint panels, previews, import and export actions |
| `apps/terraforge/src/history.rs` | Undo. Each step stores only the part that changed (heights, paint, or both). Strokes and pastes store only the chunks they changed. History keeps at most 50 steps and at most 1 GiB of terrain data. |

Every heightmap or paint file TerraForge reads or writes follows the Unity
rule `Unity = (-x, y, z)`: file row `r` is TerraForge's z index `r` (row 0 =
near edge, z = 0), and within a row column `c` is TerraForge's x index
`width - 1 - c` (x from high to low). `tf_terrain::file_to_grid` does the
mapping.

## Lookup for tools that place things on the ground

Scatter, foliage and anything else that sits on the terrain should use these
and nothing deeper. The terrain is drawn in chunks (see Big terrains and
chunks), but these lookups read the whole heightmap and paint, so chunks
never change what they return. World units are metres; the terrain's corner is at world
(0, 0) and it grows along +X and +Z.

```rust
let hm: &Heightmap = &app.terrain;
let paint: &PaintLayers = &app.paint;

hm.contains(x, z)            // is (x, z) on the terrain?
hm.sample(x, z)              // ground height in metres, blended between points
hm.sample_normal(x, z)       // unit surface normal (Vec3), blended
hm.slope_degrees(x, z)       // 0 = flat, 90 = wall
hm.raycast(&ray, max_dist)   // where a mouse ray hits the ground
hm.size()                    // width and length in metres (Vec2)

paint.sample(layer, x, z, hm.spacing())   // 0..1 weight of a layer
paint.strongest_at(x, z, hm.spacing())    // index of the main layer there
paint.layers()[i].name                    // "Grass", "Rock", ...
paint.layers()[i].id                      // fixed id, see below
paint.index_of(id)                        // where that layer is now
```

A layer's place in the list changes when someone drags it, and layers come
and go. To remember a layer (a rule that paints it, a saved record of its
weights), keep its `id` and look its place up with `index_of` when you need
it. Ids are never given to another layer of the same terrain; scenes save
them, and scenes saved before ids existed number their layers 1, 2, 3...

Outside the terrain, `sample`, `sample_normal` and `paint.sample` use the
nearest edge, so check `contains` first when that matters.

Biome rules (docs/BIOMES.md) read the ground through these lookups too, and re-run on the chunks
a sculpt stroke, paste, erosion or water change touched.

## Big terrains and chunks

**In short:** the terrain is drawn in square pieces called chunks, so big
terrains (2049 and 4097 points a side) stay quick to sculpt, paint, undo and
look at. Terrains of 1025 points or fewer look exactly as before.

- **Chunk:** a piece of up to 64 x 64 cells (65 x 65 points). Neighbouring
  chunks share their edge points. On sizes that are not 64 x n + 1, the
  last row and column of chunks are smaller.
- **Detail step:** a chunk is drawn with every 1st, 2nd, 4th, 8th or 16th
  point.
- **Skirt:** a strip hanging straight down from a chunk's inner edge, so no
  gap shows where two chunks with different detail meet. The outer edges of
  the terrain have none.

What happens:

| Thing | Terrains of 1025 points or fewer | Bigger terrains (up to 4097) |
|---|---|---|
| Chunks the camera can't see | Not drawn | Not drawn |
| Detail | Every point, always | The coarsest step whose cells still look 3 pixels or smaller from the camera. With 1 m spacing, a 60° view and a 1080-pixel picture: every point out to about 620 m, then every 2nd, 4th, 8th and 16th point further out. A 4K picture or a narrow lens keeps more detail |
| Skirts | None | Under every inner edge, as deep as the chunk's height range plus one cell |
| Brush stroke | Re-sends only the chunks under the brush | Same |
| Undo of a stroke or paste | Stores only the chunks it changed | Same |

Detail is worked out for whichever camera draws: the 3D view, each movie
frame, and Render images. A chunk gets finer at once and gets coarser only
once the coarser step fits in 2.4 pixels, so it does not flicker at the
boundary.

History keeps at most 50 steps, and drops its oldest steps once it holds
more than 1 GiB of terrain data. A whole-terrain step on a 4097 terrain
with four layers holds about 192 MiB, so about five fit.

Sizes: New flat or hilly terrain offers 129, 257, 513, 1025, 2049 and 4097
points (Full panels). Heightmap import and scene files take any size. Unity
reads up to 4097, so 4097 still exports as one Unity terrain.

Not yet: Erode whole terrain, Auto paint, new hilly terrain, Unity export
and saving run in one go and can pause for a few seconds at 4097. The
Smooth and Erode brushes copy the whole heightmap every frame. Exporting a
big terrain as several Unity terrains, and loading chunks from disk, are not
built.

## Unity export folder

**Export terrain for Unity** writes one folder. A Unity import script should
read `terrain.json` and nothing else needs guessing:

| File | What it is |
|---|---|
| `terrain.json` | Size, position, heightmap and alphamap settings, and each layer's colour, texture, splat channel and mask |
| `heightmap.raw` | 16-bit little-endian, `resolution` x `resolution`, row 0 = TerraForge's near edge (z = 0), column 0 = highest x. 0 = `position.y`, 65535 = `position.y + size.height` |
| `heightmap.png` | The same heights as a 16-bit greyscale PNG |
| `splatmap_N.png` | RGBA, `alphamap.resolution` square (Unity's control texture size, a power of two). Layer 1 = red of image 0, layer 5 = red of image 1. Every texel adds up to 255 |
| `layer_N_Name_color.png` | 8 x 8 flat colour (sRGB), or 256 x 256 for a layer that uses a node material. Use as the Terrain Layer's diffuse texture, tile size 2 x 2, metallic 0, smoothness 0 |
| `layer_N_Name_mask.png` | One layer as greyscale, same size as the splat maps |
| `layer_N_Name_normal.png`, `layer_N_Name_maskmap.png` | Only for a layer that uses a node material (see below) |
| `unity-import.txt` | The same steps for doing it by hand |

TerraForge is right-handed and Unity is left-handed, so the export maps
TerraForge `(x, y, z)` to Unity `(-x, y, z)`, the one rule every exporter
follows. The files already hold each row's columns from high x to low, so
Unity column 0 sits at the terrain's Unity x = `-width`. To match TerraForge
in Unity, rebuild with `TerrainData.heightmapResolution = resolution`, `size =
(width, height, length)`, the terrain object's position = `position`
(`(-width, lowest, 0)`),
`alphamapResolution = alphamap.resolution`, one `TerrainLayer` per entry in
`layers` in order, and `SetHeights` / `SetAlphamaps` with array row `r` = file
row `r`. (Texture2D.LoadImage puts the image's top row last, so a script that
reads the PNGs through Texture2D reverses the rows.) This mapping is not yet
checked inside Unity. The viewport
blends layer colours in linear space the way Unity's terrain shader does, so
the ground colours match; sun, sky and fog come from the weather export.

### Layers that use a node material

A paint layer can use a material from Materials mode (**Use this material
on > Ground layers**). In the 3D view the material repeats every 2 metres,
with texture position `-world.xz / 2`. Unity terrain layers cannot run a
custom shader, so the export works out one repeat on the CPU
(`tf_material::bake_tile`, 256 x 256) and the layer's entry in
`terrain.json` gains:

- `material`: the material's name.
- `texture`: the base colour (sRGB).
- `normalMap`: tangent space, red along the picture's width, green toward
  its top, which is Unity's convention. Not sRGB.
- `maskMap`: Unity's layout, red metallic, green occlusion (always 1), blue
  height (always 0.5), alpha smoothness (1 - roughness). Not sRGB.
- `tileOffset`: `[-width, 0]` in metres. With the terrain at x = `-width`
  and tile size 2 x 2, this makes Unity's repeat line up with TerraForge's.

Nodes that read the world position, surface direction, view direction or
time are worked out for one spot at time 0, and glow and opacity are left
out. The export lists the layers this happens to. Not yet checked inside
Unity.
