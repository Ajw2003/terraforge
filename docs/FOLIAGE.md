# Plants: painting, weather, and Unity

![Plants in calm weather, a storm and light snow](foliage.png)

The **Paint plants** tool (in **Paint and Scatter** mode, key **6**) paints grass, flowers, ferns, bushes and trees onto the
terrain. Plants sway with the wind, look wet in rain, gather snow and sit in the fog, from the same
weather the sky uses. **File > Export plants for Unity (.json)** writes every plant so Unity can show
the same scene.

Code: `crates/tf_foliage` (painting, placement, sway, export) and
`crates/tf_render/src/shaders/foliage.wgsl` (drawing). The editor side is
`apps/terraforge/src/plants_ui.rs`.

## 1. How painting works

Plants are not stored one by one. Each plant kind has a **coverage grid**: one byte (0 to 255) per
1 x 1 m cell. The brush raises (or, with Shift, lowers) coverage toward the chosen mix. Plants are then
worked out from coverage with a fixed rule (section 3), so the same coverage always gives the same
plants in the same places, in TerraForge and in Unity.

Why coverage and not a list of plants: a meadow holds hundreds of thousands of grass tufts, which a
list cannot undo or save cheaply. Coverage also matches how Unity's own terrain "detail" layers work.
Single, hand-placed objects (a particular tree, a rock) belong to the object drawer and scatter brush,
not here.

- **Kinds:** short grass, tall grass, wildflowers, ferns, bushes, pine trees, leafy trees.
- **Mixes (presets):** Meadow, Long grass, Forest floor, Bushes, Pine forest, Leafy woodland.
  Advanced shows each kind's share and the steepest slope that gets plants.
- **Preview:** before you click, the plants the brush would add show see-through and blue
  (amber for plants it would remove), with a count. The preview uses the same rule as painting, so what
  you see is what you get.
- **Undo:** one step per stroke. The stroke stores only the cells it changed (`Snapshot::Plants`).
- **Speed:** plants are rebuilt only in the 32 x 32 m tiles a stroke touched.
- **Biomes:** the Biomes tool (docs/BIOMES.md) writes into the same coverage grids by rules, so
  its plants follow this placement rule and export the same way. `tf_foliage::change_preview`
  shows what such a change adds before it is applied.

## 2. Plant kinds

| id | slot (m) | per slot | jitter | size | stiffness (m/s) | fade (m) |
|---|---|---|---|---|---|---|
| short_grass | 1 | 3 | 1.0 | 0.75 to 1.3 | 6 | 110 |
| tall_grass | 1 | 2 | 1.0 | 0.75 to 1.3 | 4 | 150 |
| wildflowers | 1 | 1 | 1.0 | 0.75 to 1.3 | 5 | 110 |
| fern | 1 | 0.6 | 1.0 | 0.75 to 1.3 | 8 | 150 |
| bush | 2 | 0.5 | 0.8 | 0.7 to 1.3 | 14 | 350 |
| pine_tree | 4 | 1 | 0.6 | 0.75 to 1.25 | 30 | never |
| leafy_tree | 4 | 1 | 0.6 | 0.75 to 1.25 | 22 | never |

Kind index k is the row number, starting at 0 (`PlantKind::ALL` order). `plants.json` carries all of
these numbers, so a reader does not need this table.

Meshes are small, flat-shaded, low poly (grass about 30 triangles, trees about 100 to 200). Each vertex
has a position, a normal, a linear RGB colour and **bend** (0 at the root, 1 at the top).

## 3. Placement rule (coverage to plants)

Units: metres. Coordinates: TerraForge world (Y up, right-handed, terrain corner at the origin).

```
hash(a: i64, b: i64, c: u32, d: u32) -> f32 in [0, 1):     // all integer maths wraps
    h  = (a as u64) * 0x9E3779B97F4A7C15
       ^ (b as u64) * 0xC2B2AE3D27D4EB4F
       ^ (c as u64) * 0x165667B19E3779F9
       ^ (d as u64) * 0x27D4EB2F165667C5
    h ^= h >> 31;  h *= 0x7FB5D329728EA185
    h ^= h >> 27;  h *= 0x81DADEF4BC2B5B45
    h ^= h >> 33
    return (h >> 40) / 16777216.0
```
`a as u64` keeps the bits of a negative number (two's complement). In C#, use `unchecked` and `ulong`.
Check values: hash(0,0,0,0) = 0; hash(3,-2,1,1000) * 2^24 = 12138599;
hash(-17,40,5,9) * 2^24 = 1879089; hash(123456,-654321,6,13) * 2^24 = 1269727.

For kind k with slot size S, every slot (sx, sz) (sx = 0, 1, 2 ... while the slot is on the terrain):
```
cell     = floor(((sx, sz) + 0.5) * S / cell_size)       // the one cell the slot reads
c        = coverage[k][cell.z * width + cell.x]           // 0..255; 0 means no plants
expected = c / 255 * per_slot
count    = floor(expected) + (hash(sx, sz, k, 1000) < fract(expected) ? 1 : 0)
for i in 0 .. count:
    h(n)   = hash(sx, sz, k, i*8 + n)
    p      = ((sx, sz) + 0.5 + (h(1) - 0.5, h(2) - 0.5) * jitter) * S      // (x, z)
    skip if p is off the terrain (outside 0 .. size on either axis)
    root   = (p.x, ground_height(p.x, p.z) - sink, p.z)                  // sink = 0.03
    yaw    = h(3) * 2 pi            // mesh (x, z) -> (x cos - z sin, x sin + z cos)
    scale  = min_scale + (max_scale - min_scale) * h(4)
    phase  = h(5) * 2 pi            // sway offset, so neighbours do not move together
    shade  = 0.85 + 0.3 * h(6)      // colour multiplier
```
`ground_height` blends the four nearest height points (bilinear), clamped at the edges, the same as
`Heightmap::sample`. Raising coverage only ever adds plants; the first ones stay where they are.

## 4. Sway (vertex shader)

From `crates/tf_foliage/src/sway.wgsl` (Rust copy: `sway.rs`). Weather values are the shared ones
(`weather.wind` = (dir.x, dir.z, speed, gusts), `weather.precip` = (rain, snow, wetness, snow_cover),
`weather.time.x` = seconds, frozen while weather may not move).

```
local    = turn(vertex.position, yaw) * size          // size = scale, shrunk by fade (section 5)
world    = root + local + sway(root, local.y, vertex.bend, stiffness, phase)

sway(root, height, bend, stiffness, phase):
    wind   = wind_at(root);  speed = length(wind);  dir = wind / max(speed, 0.0001)
    lean   = 0.5 * speed / (speed + stiffness) * (1 - 0.5 * snow_cover)
    freq   = 0.8 + 6 / (stiffness + 2)
    wave   = sin(t * freq + phase + dot(root.xz, wind_dir) * 0.35)
    flutter= wave * (0.25 + 0.5 * gusts) * lean
    across = sin(t * freq * 1.3 + phase * 2) * 0.3 * flutter
    side   = (-dir.z, dir.x)
    w      = bend^2 * max(height, 0)
    push   = (dir.xz * (lean + flutter) + side * across) * w
    droop  = (0.12 * wetness + 0.25 * snow_cover) * 4 / (stiffness + 4) * w
    drop   = dot(push, push) / max(2 * height, 0.01) + droop
    return (push.x, -drop, push.y)
```
Stiffness is the wind speed at which the top leans half of its furthest (0.5 of its height).
When the clock is frozen (Reduce motion, or weather view Still or Hidden), plants still lean with the
wind but do not move.

## 5. Look (fragment shader)

From `crates/tf_render/src/shaders/foliage.wgsl`, `plant_color`. Faces are drawn from both sides
(Cull Off); on a back face the normal is flipped.

```
fade (small kinds only): size *= 1 - smoothstep(0.75 * fade, fade, horizontal distance to camera)
albedo  = vertex.color * shade * (1 - 0.35 * wetness)
top     = smoothstep(0.35, 0.85, n.y)
blotch  = value_noise(world.xz * 0.9 + world.y * 0.7)
amount  = snow_cover * (top * 1.1 + bend * 0.35)
snowy   = smoothstep(max(blotch - 0.08, 0), blotch + 0.08, amount)   // snow_mask: 0 when amount is 0
albedo  = mix(albedo, (0.90, 0.92, 0.95), snowy)
light   = light_color * cloud_shadow(world)
colour  = albedo * (light * (max(n.l, 0) + max(-n.l, 0) * 0.35 * (1 - snowy))
                    + mix(sky_horizon, sky_zenith, 0.5 + 0.5 * n.y) * 0.45)
colour += light * pow(max(reflect(-l, n).view, 0), 24) * wetness * 0.3 * (1 - snowy)
colour  = mix(colour, fog_color, fog_amount(camera, world))
```
`value_noise`, `cloud_shadow`, `fog_amount`, `wind_at` and the weather values are the shared
functions in `crates/tf_weather/src/weather.wgsl` (ported in the Unity weather package).

## 6. `plants.json` (File > Export plants for Unity)

Written to `exports/plants.json`. Format `terraforge-plants`, version 1. TerraForge axes; the reader
does the left/right flip.

```json
{
  "format": "terraforge-plants",
  "version": 1,
  "coordinates": "TerraForge world: metres, Y up, right-handed ...",
  "cell_size": 1.0,
  "sink": 0.03,
  "sway": { "max_lean": 0.5 },
  "kinds": [
    {
      "id": "short_grass", "label": "Short grass",
      "stiffness": 6.0, "fade_distance": 110.0,
      "slot": 1.0, "per_slot": 3.0, "jitter": 1.0, "min_scale": 0.75, "max_scale": 1.3,
      "mesh": { "positions": [x, y, z, ...], "normals": [...], "colors": [r, g, b, ...], "bend": [...] },
      "count": 1234,
      "fields": ["x", "y", "z", "yaw", "scale", "phase", "shade"],
      "data": [ /* count x 7 numbers */ ]
    }
  ]
}
```
- `mesh` is a plain triangle list: every three vertices make a triangle (no index list). Colours are
  linear RGB. `bend` goes in a spare vertex channel (for example uv1.x) for the sway.
- `data` lists every plant: root position (already sunk into the ground), yaw in radians, scale,
  phase, shade. A plant's world vertex is `root + turn(position, yaw) * scale` before sway.
- Every kind is listed, also those with `count` 0.

### In Unity

Flip with the shared rule **Unity = (-x, y, z)**: root `(-x, y, z)`, yaw unchanged (Unity
`Euler(0, yaw in degrees, 0)`; plants turn the opposite way to objects, so unlike objects their yaw
keeps its sign), mesh positions and
normals `(-x, y, z)` with the triangle order reversed. The simplest exact match runs sections 4 and 5 in
TerraForge space, as the weather shaders do: convert the Unity world position to TerraForge at the top
of the shader and back at the end. Per plant the shader needs root, yaw, scale, phase, shade (instance
data) and the kind's stiffness and fade (per draw).

### Scene bundle

For a bundle that Unity can paint on and send back, write each kind's coverage grid
(`FoliageMap::layer(kind)`, row by row, index z * width + x) as `plants/<id>.u8`, with the kind's
placement numbers from section 2, and rebuild plants with section 3. `FoliageMap::from_layers` reads
the grids back.
