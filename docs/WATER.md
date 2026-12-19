# Water: lakes, rivers and ripples

TerraForge's water is built in `crates/tf_water` (shapes, looks, waves, ripples, export),
drawn by `crates/tf_render/src/shaders/water.wgsl`, and recreated in Unity URP by
`unity/com.terraforge.companion/Runtime/Water`. The three must stay in step: if a number on
this page changes, change it in all three in the same pull request.

## In the editor

Terrain mode has three water tools:

| Tool | Key | What it does |
|---|---|---|
| Add a lake | 3 | Click low ground. The lake fills that hollow up to the water level and shows as a preview: how big, how deep, and whether it spills over the lowest edge. Enter keeps it, Esc cancels. |
| Draw a river | 4 | Hold the left button and drag along the ground, or click points one at a time, then press Enter. The river follows the ground downhill. With **Dig a bed for it** on, the bed is dug in the same step, so one undo takes back both. |
| Test ripples | 5 | Click water to drop a stone. Shift-click to skip a stone along the water from that spot. |

Pick a lake or river in the scene list to change its look. Presets come first
(**Calm lake**, **Clear pond**, **River**, **Mountain stream**, **Stormy lake**,
**Stylised ink water**), then colours, how clear, foam and wave height. Full panels
show **More settings**: style, foam width, wave length, wind response, choppiness,
reflections, refraction, ripple strength, flow speed and the ink settings.

Lakes refill to their level when you reshape the ground. A river keeps the surface
it was given when you drew it (digging its bed would otherwise lower it again).

**Reduce motion** (on by default) stops the weather clock, so waves and ripples hold
still: rings show frozen at 0.9 s old. Turn it off and set **Weather moves** to see them move.

The water takes wind, rain, light, sky, clouds, fog and the clock from the weather
(tf_weather). Stronger wind makes taller, longer waves and whitecaps; rain makes small rings.

## water.json

**File > Export water for Unity** writes `exports/water.json` (format
`terraforge-water`, version 1). Positions are TerraForge space like every TerraForge file.

```json
{
  "format": "terraforge-water",
  "version": 1,
  "axes": "TerraForge space (right-handed, Y up). Unity = (-x, y, z); flip the triangle winding too.",
  "bodies": [
    {
      "id": 1, "name": "Lake 1", "kind": "lake", "level": 12.4,
      "look": { "style": "realistic", "shallow_color": [0.2, 0.42, 0.4], "...": "every WaterLook field" },
      "mesh": {
        "positions": [x, y, z, ...],
        "flow": [x, z, ...],
        "depth": [d, ...],
        "indices": [a, b, c, ...]
      }
    }
  ]
}
```

- `kind` is `lake` or `river`. `level` is the lake's water height, or the river's height at its source.
- `flow` is the river's flow per vertex in m/s (TerraForge x, z); zero for lakes.
- `depth` is metres of water under each vertex; waves shrink where it is under 1.5 m.
- Colours are linear RGB.
- A body that no longer fits the ground (a lake whose spot is now dry) is left out, and the
  export says which.

## Waves (tf_water `waves`, C# `WaterMath.Waves`)

Four Gerstner waves. For a look and the weather's wind speed `w` (m/s):

- height = `wave_height + wind_response * min(0.004 * w², 1.0)`
- length = `wave_length * (1 + wind_response * w / 8)`
- main direction: rivers (1, 0), turned into the local flow by the shader; lakes the wind
  direction when `w > 0.1`, otherwise (0.6, 0.8).
- Each wave i takes a share of height, length and a turn from the main direction:
  (0.45, 1.00, 0°), (0.27, 0.61, 27°), (0.17, 0.39, -38°), (0.11, 0.24, 61°).
  Wavelength is at least 0.05 m. Speed = `sqrt(9.81 * wavelength / 2π)`.
- Steepness is `choppiness`, capped at `0.9 / Σ(k·A)` so crests never fold.
- River waves also move downstream: speed + dot(direction, flow).
- How far each wave has travelled (`k · speed · t`, plus `k · flow_speed · direction.x · t` on
  rivers) is worked out on the CPU in double precision and sent as an angle 0..2π
  (`wave_phase`, `BodyUniforms::at`, C# `WaterMath.WavePhases`). The shader uses
  `2π · fract(dot(direction, p) / wavelength) - wave_phase`, so its numbers stay small however
  long the clock has run and however far the water is from the origin. (Before, after a few
  hours the 32-bit numbers lost their fine digits and the surface broke up into blocks.)
- The vertex shader only moves the surface, and leaves out waves shorter than about three
  times the mesh spacing (`wave_shape.y`, `WaterMesh::spacing`): the mesh can't follow them.
  Normals and crests are worked out per pixel, so the triangles never show. Waves shorter than
  about two pixels fade out instead of sparkling.

## Small waves

On top of the four waves, four layers of gradient noise (the water's own PCG hash, not the
weather's) at 0.43, 0.97, 2.13 and 4.71 cycles per metre, each turned its own way and drifting
at its own speed and slightly off the wind (or the flow), give the surface its fine slope. A
much larger noise (about 50 m across) makes some patches rougher than others. No two layers
line up, so the surface never shows a repeating pattern. A layer fades out once its cells are
under about two pixels. Their slope comes from the noise's exact derivative, not small steps.

The small waves, shore foam and rain use their own clock, `t mod 3600` (`CLOCK_WRAP`,
`tf_water_clock` in Unity), so their numbers stay small too. In the last 8 seconds before it
wraps the shader mixes in the pattern after the wrap, so nothing jumps. Rain (0.9 rings a
second) and the shore foam bands (a quarter turn a second) line up exactly at the wrap.

Rain rings sit in 0.5 m cells, at most 0.15 from the cell's middle and 0.25 wide, so no ring
is cut off by its cell's side, and they fade out once a cell is under a few pixels.

The water writes depth: its triangles are drawn in no particular order, and without depth a
wave's far side showed over its near side as thin bright lines along the mesh. It still reads
the copy of the depth made before it.

## Ripples (tf_water `Ripples`, C# `TerraForgeRipples`)

At most 16 rings at once; a new one replaces the oldest. A ring spreads at 0.9 m/s, lasts
4 s and its little waves are 0.35 m apart. Height at distance `d`, `age` seconds after it starts:

```
front = age * 0.9
x = (d - front) / (0.35 * 1.5)
height = 0.04 * strength * exp(-x²) * (1 - age/4)² / (1 + 2 * front) * cos((d - front) * 2π / 0.35)
```

**Skipping a stone** (`skip_impacts` / `WaterMath.SkipImpacts`): from the first touch, each
hop flies `2 * (0.2 v) / 9.81` seconds and covers `v * air` metres, then `v` drops by a fifth.
The stone sinks after `max_skips` touches or once `v < 2 m/s`. Strength is
`0.25 + 0.03 * min(v, 15)` per skip and 0.8 for the last splash.

## Shader inputs

Per body (WGSL `Body`, HLSL material properties, 13 float4):

| WGSL | HLSL | Holds |
|---|---|---|
| shallow | _Shallow | rgb shallow colour, a clearness (m) |
| deep | _Deep | rgb deep colour, a foam amount |
| params | _Params | foam width (m), reflections, refraction, ripples |
| ink | _Ink | style (0 realistic, 1 ink), ink lines, ink tones, flow speed |
| ink_color | _InkColor | rgb |
| paper | _Paper | rgb |
| waves[0..3] | _Wave0.._Wave3 | direction x, z, amplitude (m), wavelength (m) |
| wave_speed | _WaveSpeed | m/s per wave |
| wave_shape | _WaveShape | x steepness, y mesh spacing (m, 0 = not known) |
| wave_phase | _WavePhase | angle (radians, 0..2π) each wave has travelled |

Per frame: the 16 rings (`frame.ripples` / global `tf_ripples`: x, z, age, strength), the
water clock (`frame.clock` / global `tf_water_clock`: x the clock mod 3600 s, y the fade before
the wrap), and the shared weather values (wind, precip, light, sky, clouds, fog).

The water draws after everything solid. It reads that picture and its depth to tint and
bend what lies below, fades into the deep colour with `exp(-distance / clearness)`, adds
the sky's reflection (Fresnel) and the sun's glint, foam along the shore and on crests in
strong wind, and fog. The ink style instead uses flat washes in a few tones, bare paper for
foam, and inked lines on the shoreline, a fainter line further out, wave tops once the wind passes about 3 m/s, and
every ripple ring.

## Unity

1. Choose **TerraForge > Set up URP for TerraForge**. It turns on **Depth Texture** and
   **Opaque Texture** in every URP asset the project uses (and makes one if there is none),
   and adds the TerraForge Look feature to their renderers. It can be undone. By hand: turn
   both on in the URP asset. The water looks through itself with them; without them it shows
   only its own colour.
2. Put `water.json` in `Assets`, add an empty GameObject with **TerraForge Water**, and
   set **Water Json**. It builds one child per lake or river (or use the component's menu,
   **Build water from file**, after a new export).
3. Add **TerraForge Weather** to the scene for wind, rain, sky and the clock. Its
   **Hold still** freezes waves and shows rings frozen, like Reduce motion. The water takes
   its light, sky colour and wind from it: without TerraForge Weather in the scene the water
   is dark and its waves still.
4. Each child has **TerraForge Water Body**: change its look there.

For rock skips and splashes in game code:

```csharp
// Rings along the throw, with the touch points and their delays for splashes and sounds.
var touches = TerraForgeRipples.Skip(hitPoint, throwDirection, speed: 12f, maxSkips: 8);
TerraForgeRipples.AddImpact(splashPoint, strength: 0.6f);
float lift = TerraForgeRipples.HeightAt(floatPosition); // for things that bob on the rings
```

All positions and directions there are Unity space.

A player build needs `TerraForge/Water` under Project Settings > Graphics > Always Included
Shaders, like the other TerraForge shaders. OpenGL ES 2 is not supported (Unity 6 removed it).

### What is checked

- **On every pull request that changes `unity/`** (`.github/workflows/unity-check.yml`, no
  Unity licence needed): the package's C# is compiled with Unity's own compiler and DLLs for
  Unity 6.0 and 6.6, and every TerraForge shader is compiled with FXC against the URP shader
  library that ships with each of them (URP 17.0 and 17.6). Unity 6.0 covers the
  Compatibility Mode path used before Unity 6.3; Unity 6.6 is there because URP took out the
  old Compatibility Mode render pass calls in the versions after 6.3, and code that still
  overrides them stops compiling.
- **In the Unity test project** (`unity/TestProject`, Unity 6.3 LTS with URP 17.3): open it in
  Unity and choose **TerraForge > Run water and look check**. It sets up URP, builds a scene
  with the sample ground and water, checks every TerraForge shader for errors, and saves
  pictures and `report.txt` to `unity/TestProject/CheckResults`. The sample `water.json` is
  written by a test in `tf_water`; after changing the exporter, run
  `TF_UPDATE_UNITY=1 cargo test -p tf_water unity_test_project`. The full steps, what each
  picture should look like and TerraForge's own pictures of the same scene are in
  [UNITY-TESTING.md](UNITY-TESTING.md).
