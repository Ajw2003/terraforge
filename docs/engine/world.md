# The world: ground, sky, water, plants and placed things

This page covers the crates that make the world you build on: the terrain, the sky and weather,
lakes and rivers, plants, placed objects, biome rules, the Library's objects, and the selection.
None of them draws anything or knows about the screen; the renderer
([Drawing](drawing.md)) draws what they hold, and the interface ([The interface](interface.md))
calls them. What each feature does for the person using it is in docs/TERRAIN.md,
docs/WATER.md, docs/FOLIAGE.md, docs/BIOMES.md, docs/LIBRARY.md and docs/SELECTION.md.

## The ground: tf_terrain

The ground is a **heightmap**: a grid of heights, one point every `spacing` metres. Everything on
the ground asks it for heights rather than keeping its own, so a tree stays on the hill when the
hill moves.

```rust
// crates/tf_terrain/src/heightmap.rs (shortened)
pub struct Heightmap {
    width: usize,
    depth: usize,
    spacing: f32,
    heights: Vec<f32>,          // one row of `width` points after another
}

impl Heightmap {
    pub fn get(&self, x: usize, z: usize) -> f32 {
        self.heights[z * self.width + x]
    }
    /// Height at a world position, blended between the four nearest points.
    pub fn sample(&self, world_x: f32, world_z: f32) -> f32 { /* ... */ }
}
```

```csharp
public class Heightmap
{
    int width, depth;
    float spacing;
    float[] heights;            // one row of `width` points after another

    public float Get(int x, int z) => heights[z * width + x];
    public float Sample(float worldX, float worldZ) { /* ... */ }
}
```

```python
class Heightmap:
    def __init__(self, width, depth, spacing, heights):
        self._width, self._depth, self._spacing = width, depth, spacing
        self._heights = heights   # a flat list, row after row

    def get(self, x: int, z: int) -> float:
        return self._heights[z * self._width + x]
```

The fields are private (no `pub`), so other crates can only use the methods. That's how the grid
and its size can never get out of step.

| File | What's in it |
|---|---|
| `crates/tf_terrain/src/heightmap.rs` | `Heightmap`: the grid, heights at any point, slopes and normals |
| `crates/tf_terrain/src/brush.rs` | `Brush`, `BrushMode` (raise, lower, smooth, flatten...), `Falloff`: sculpting |
| `crates/tf_terrain/src/layers.rs` | `PaintLayers`, `PaintLayer`, `PaintBrush`: which ground material covers each point; `MAX_LAYERS`, `default_layers` |
| `crates/tf_terrain/src/erosion.rs` | `ErosionSettings`, `erode_terrain`: wearing the ground down like rain and rivers do |
| `crates/tf_terrain/src/chunks.rs` | the ground cut into chunks of `CHUNK_CELLS` cells, with less detail far away |
| `crates/tf_terrain/src/mesh.rs` | turning heights into triangles for drawing |
| `crates/tf_terrain/src/patch.rs` | `TerrainPatch`: undo records holding only the chunks a stroke changed |
| `crates/tf_terrain/src/ramp.rs` | `Ramp`: an even slope between two points |
| `crates/tf_terrain/src/generate.rs` | `add_hills`: the hills a new terrain starts with |
| `crates/tf_terrain/src/import.rs`, `crates/tf_terrain/src/export.rs` | heightmap files in (RAW, PNG) and out |

| To change | Open | Change |
|---|---|---|
| how sculpt brushes fade at their edge | `crates/tf_terrain/src/brush.rs` | `Falloff` |
| what a sculpt brush does | `crates/tf_terrain/src/brush.rs` | its case of `BrushMode` |
| the paint layers a new terrain starts with | `crates/tf_terrain/src/layers.rs` | `default_layers` |
| the most paint layers | `crates/tf_terrain/src/layers.rs` | `MAX_LAYERS` (the Unity companion has the same limit) |
| erosion's starting values | `crates/tf_terrain/src/erosion.rs` | `impl Default for ErosionSettings` |
| chunk size | `crates/tf_terrain/src/chunks.rs` | `CHUNK_CELLS` |
| the hills of a new terrain | `crates/tf_terrain/src/generate.rs` | `add_hills` |

## Sky and weather: tf_weather

Two halves, kept apart on purpose: `WeatherSettings` is what the person sets (saved and undoable),
and `WeatherState` is what everything else reads, worked out from the settings every frame (how
wet the ground is right now, where the sun is, how hard the wind blows). `WGSL` is shader code
with the same wind, fog and wet-ground maths, so the graphics card agrees with the CPU.

| File | What's in it |
|---|---|
| `crates/tf_weather/src/settings.rs` | `WeatherSettings`, `WeatherPreset`, `TimePreset`; words for the clock and compass |
| `crates/tf_weather/src/state.rs` | `WeatherState` and `WeatherUniforms` (the numbers shaders get) |
| `crates/tf_weather/src/lib.rs` | `WGSL` (shared shader maths) and `snow_mask` |
| `crates/tf_weather/src/export.rs` | `weather.json` for Unity |

| To change | Open | Change |
|---|---|---|
| the weather presets (Clear, Light rain, Storm...) | `crates/tf_weather/src/settings.rs` | `WeatherPreset` |
| the weather a new scene starts with | `crates/tf_weather/src/settings.rs` | `impl Default for WeatherSettings` |
| how weather feeds the rest (wetness, snow cover, wind) | `crates/tf_weather/src/state.rs` | `WeatherState` |

## Lakes and rivers: tf_water

A lake is a water level and a spot under water: its shape is found by flooding the ground from
that spot (`flood_lake`), so it follows the ground when the ground changes. A river is a line of
points with a width whose surface only goes downhill. Waves are four Gerstner waves sized by the
wind; `gpu.rs` holds the numbers the water shader reads, and the Unity companion ports the same
maths (docs/WATER.md).

| File | What's in it |
|---|---|
| `crates/tf_water/src/body.rs` | `WaterDoc` (every lake and river), `WaterBody`, `WaterShape` |
| `crates/tf_water/src/lake.rs` | `Lake`, `flood_lake` |
| `crates/tf_water/src/river.rs` | `River`, `RiverPoint` |
| `crates/tf_water/src/waves.rs` | `Wave`, `waves`, `WIND_HEIGHT_MAX`: waves from the wind |
| `crates/tf_water/src/ripples.rs` | rings where things hit the water: `RIPPLE_SPEED`, `RIPPLE_LIFETIME` |
| `crates/tf_water/src/look.rs` | `WaterLook`, `WaterStyle`, `PRESETS`: colours and the look presets |
| `crates/tf_water/src/mesh.rs` | water surfaces as triangles |
| `crates/tf_water/src/gpu.rs` | `BodyUniforms`, `Conditions`: what the water shader reads |
| `crates/tf_water/src/export.rs` | `water.json` for Unity |

| To change | Open | Change |
|---|---|---|
| the water look presets | `crates/tf_water/src/look.rs` | `PRESETS` |
| how big wind makes the waves | `crates/tf_water/src/waves.rs` | `WIND_HEIGHT_PER_SPEED2` and `WIND_HEIGHT_MAX` |
| how ripples spread and fade | `crates/tf_water/src/ripples.rs` | `RIPPLE_SPEED`, `RIPPLE_LIFETIME` and `RIPPLE_WAVELENGTH` |
| how the water is drawn | `crates/tf_render/src/shaders/water.wgsl` | see [Drawing](drawing.md) |

## Plants: tf_foliage

Painting plants changes a **map** of how thickly each kind grows per square metre
(`FoliageMap`), so a stroke is cheap to undo. `FoliageCache` turns the map into the actual plants,
the same every time, rebuilding only the 32 m tiles that changed.

| File | What's in it |
|---|---|
| `crates/tf_foliage/src/kinds.rs` | `PlantKind` (every built-in plant and its mesh), `Mix`, `MixPreset` |
| `crates/tf_foliage/src/map.rs` | `FoliageMap`, painting it, `FoliageDiff` for undo |
| `crates/tf_foliage/src/instances.rs` | `FoliageCache`, `FoliageInstance`: the plants themselves |
| `crates/tf_foliage/src/sway.rs` | `sway_offset`, `MAX_LEAN`: bending in the wind |
| `crates/tf_foliage/src/export.rs` | plants for Unity and other engines |

| To change | Open | Change |
|---|---|---|
| a plant's shape, colour or size | `crates/tf_foliage/src/kinds.rs` | its case of `PlantKind` |
| the ready-made plant mixes | `crates/tf_foliage/src/kinds.rs` | `MixPreset` |
| how far plants lean in the wind | `crates/tf_foliage/src/sway.rs` | `MAX_LEAN` (and the same in `SWAY_WGSL` in `crates/tf_foliage/src/lib.rs`) |

## Placed objects: tf_scatter

Rocks, trees and your own models placed on the ground. An `Instance` keeps where it stands on the
ground, not a fixed height, so objects follow the terrain when it's reshaped.

| File | What's in it |
|---|---|
| `crates/tf_scatter/src/placements.rs` | `Instance`, `Placements`: every placed object |
| `crates/tf_scatter/src/brush.rs` | `ScatterBrush`: painting objects |
| `crates/tf_scatter/src/choice.rs` | `Pool`, `PoolEntry`, `weighted_pick`: which object goes down next |
| `crates/tf_scatter/src/size.rs` | `SizeSettings`, `SizeMode`, `MIN_SIZE` |
| `crates/tf_scatter/src/ground.rs` | `Ground`: anything with a height and a slope (the terrain is one) |

## Biome rules: tf_biome

A `Biome` grows where its `Conditions` fit (height, slope, wetness, distance from water, masks),
and its `Rule`s say what it places. `plan` works out what the rules want in some chunks, so the
rules run again only where the ground changed.

| File | What's in it |
|---|---|
| `crates/tf_biome/src/rules.rs` | `Biome`, `Rule`, `Conditions`, `What`; the soft-edge widths (`HEIGHT_EDGE`, `SLOPE_EDGE`...) |
| `crates/tf_biome/src/fields.rs` | `Fields`: wetness and distance from water for the whole terrain |
| `crates/tf_biome/src/run.rs` | `plan`: what the rules want where |
| `crates/tf_biome/src/made.rs` | what the rules made, kept so it can be taken away again |
| `crates/tf_biome/src/presets.rs` | `PRESETS`: the ready-made biomes |

| To change | Open | Change |
|---|---|---|
| the ready-made biomes | `crates/tf_biome/src/presets.rs` | `PRESETS` |
| how soft a biome's edges are | `crates/tf_biome/src/rules.rs` | `HEIGHT_EDGE`, `SLOPE_EDGE`, `WETNESS_EDGE`, `WATER_EDGE`, `MASK_EDGE` |

## The Terrain graph: tf_terrain_graph

Steps (`TerrainOp`) linked in a `tf_graph::Graph` build heights. Every setting is in metres, so
`Evaluator` can work out small pictures that match what `build` makes at the terrain's own size.
`Field` is the grid passed between steps; unlike the texture maker's maps, it does not wrap at the
edges. The app side is `apps/terraforge/src/terrain_graph_ui.rs`. Notes for people using it:
docs/TERRAIN-GRAPH.md.

| File | What's in it |
|---|---|
| `crates/tf_terrain_graph/src/nodes.rs` | `TerrainOp`: every step, its pins (`PinInfo`) and words; `catalogue` |
| `crates/tf_terrain_graph/src/ops.rs` | `compute`: what each step does, shared by pictures and builds |
| `crates/tf_terrain_graph/src/eval.rs` | `Evaluator`: pictures, redoing only steps that changed |
| `crates/tf_terrain_graph/src/build.rs` | `build`, `Progress`: the full-size build, with Cancel |
| `crates/tf_terrain_graph/src/picture.rs` | `picture`: relief-map pictures of heights, grey for masks |

| To change | Open | Change |
|---|---|---|
| add a step | `crates/tf_terrain_graph/src/nodes.rs` | `TerrainOp`, `catalogue` |
| what a new step does | `crates/tf_terrain_graph/src/ops.rs` | `compute` |
| a step's settings in the Inspector | `apps/terraforge/src/terrain_graph_ui.rs` | `step_settings` |
| how pictures are shaded | `crates/tf_terrain_graph/src/picture.rs` | `picture` |

## The Library's objects: tf_assets

The meshes behind the Library drawer: built-in objects, your imported models, their thumbnails,
lower-detail versions and clean-up tools.

| File | What's in it |
|---|---|
| `crates/tf_assets/src/builtin.rs` | `all`: every object that ships with TerraForge, each a `Builtin` |
| `crates/tf_assets/src/library.rs` | `Library`, `Asset`, `Category` |
| `crates/tf_assets/src/catalog.rs` | `Catalog`: folders, tags, favourites |
| `crates/tf_assets/src/mesh.rs` | `MeshData`, `MeshBuilder`: small meshes with a colour per point |
| `crates/tf_assets/src/gltf_import.rs`, `crates/tf_assets/src/glb_export.rs` | your models in and out as glTF |
| `crates/tf_assets/src/lod.rs` | `LodPreset`, `build_lods`: lower-detail versions |
| `crates/tf_assets/src/cleanup.rs` | `merge_by_distance`, `remove_loose_parts`, `recalculate_normals` |
| `crates/tf_assets/src/thumbnail.rs` | drawing drawer pictures on the CPU |
| `crates/tf_assets/src/unity_library.rs` | sending objects to a Unity project |

| To change | Open | Change |
|---|---|---|
| a built-in object, or add one | `crates/tf_assets/src/builtin.rs` | `all` |
| the detail-level presets | `crates/tf_assets/src/lod.rs` | `LodPreset` |

## Selection and clipboard: tf_select

One `Selection` and one `Clipboard` for everything: objects and an area of ground copy together,
so a hill copies with the trees on it. Each part of the scene that owns things implements the
`SceneItems` interface.

| File | What's in it |
|---|---|
| `crates/tf_select/src/lib.rs` | `Selection`, `SceneItems`, `ItemId`, `ItemKind` |
| `crates/tf_select/src/clipboard.rs` | `Clipboard`, `ItemCopy`, `PasteResult` |
| `crates/tf_select/src/ground.rs` | `GroundArea`, `GroundCopy`: copying and pasting ground |
| `crates/tf_select/src/pick.rs` | `ScreenBox`: what a box dragged on screen covers |

## Shared maths: tf_core

`Ray`, the editor camera (`FlyCamera` in `crates/tf_core/src/camera.rs`) and a small random
number maker (`Rng` in `crates/tf_core/src/rng.rs`) that gives the same numbers every time. Maths
types (`Vec3`, `Quat`, `Mat4`) come from `glam`, like `System.Numerics` in C#; `tf_core::glam`
re-exports it so every crate uses the same one.

## Tests

These crates keep their tests inside their files (`#[cfg(test)] mod tests` at the bottom), so
`cargo test -p tf_terrain` (or any crate name) runs them. Each test's name says what it checks.

Source of truth: `crates/tf_terrain`, `crates/tf_weather`, `crates/tf_water`, `crates/tf_foliage`,
`crates/tf_scatter`, `crates/tf_biome`, `crates/tf_terrain_graph`, `crates/tf_assets`, `crates/tf_select` and `crates/tf_core`.
Change this page with them.
