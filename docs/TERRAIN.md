# Terrain tools

**In short:** the terrain is a grid of heights (the heightmap) plus a set of
paint layers that say which ground material covers each point. The Sculpt
ground tool changes heights, the Paint ground tool changes layers, and both
can be undone. Big changes show a preview first.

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
| Sculpt ground (2) | Raise / Lower | Builds up or digs down. Shift does the opposite. |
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
of the terrain it covers, and the material it uses. For the chosen layer:
rename it, pick what it **Looks like** (its colour or any material from
Materials mode), move it up or down, copy it, or remove it and say which
layer takes over its ground (with a preview). **New layer** adds a layer with
your own colour and name just after the chosen one. Up to 8 layers. Every
change is one undo step.

Whole-terrain actions, each with a preview: New flat or hilly terrain,
Import heightmap, Auto paint by slope, Fill with a layer, Erode whole
terrain (Full panels).

## How it fits together

| Code | What it holds |
|---|---|
| `tf_terrain::Heightmap` | Heights, lookup, raycast |
| `tf_terrain::Brush`, `BrushMode` | Raise, Lower, Smooth, Flatten, Erode (Ramp is `tf_terrain::Ramp`) |
| `tf_terrain::erosion`, `ErosionSettings`, `erode_terrain` | Slope crumbling, water erosion over a channel width, and the spike clean-up (`spike_fix`, `SPIKE_LIMIT`), seeded so results repeat |
| `tf_terrain::build_mesh`, `TerrainVertex` | Terrain mesh: position, normal, colour and grid UVs (48 bytes, UV at shader location 3). UVs come from the grid only, so sculpting never stretches them. |
| `tf_terrain::PaintLayers`, `PaintBrush`, `PaintKind`, `PaintLimits` | Layer weights (`u16` per layer per point), painting (`paint_on` with brush types and slope or height limits), layer insert, copy, move, remove into another layer, coverage, auto paint, splat and mask images |
| `tf_terrain::import_heightmap` | RAW (16-bit, Windows or Mac byte order) and PNG (8 or 16-bit) |
| `tf_terrain::to_raw16`, `to_png16` | Heightmap export |
| `apps/terraforge/src/terrain_tools.rs` | Sculpt and Paint panels, previews, import and export actions |
| `apps/terraforge/src/history.rs` | Undo. Each step stores only the part that changed (heights, paint, or both). |

Every heightmap or paint file TerraForge reads or writes follows the Unity
rule `Unity = (-x, y, z)`: file row `r` is TerraForge's z index `r` (row 0 =
near edge, z = 0), and within a row column `c` is TerraForge's x index
`width - 1 - c` (x from high to low). `tf_terrain::file_to_grid` does the
mapping.

## Lookup for tools that place things on the ground

Scatter, foliage and anything else that sits on the terrain should use these
and nothing deeper, so the terrain can later be split into chunks without
breaking them. World units are metres; the terrain's corner is at world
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
```

Outside the terrain, `sample`, `sample_normal` and `paint.sample` use the
nearest edge, so check `contains` first when that matters.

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
