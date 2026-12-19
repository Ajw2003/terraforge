# Output: exports, movies, 2D art and sound

This page covers what leaves TerraForge (whole-scene glTF, Godot, Unreal and USD folders, movies,
icons and sprite sheets) and sound. What each does for the person using it is in
docs/EXPORT-SCENE.md, docs/ENGINE-EXPORTS.md, docs/RENDER-ART.md and docs/SOUND.md.

## Whole-scene export: tf_export

Exporting is two steps, so every file format shares the first:

1. **Gather** the scene into a neutral `Scene` (in `crates/tf_export/src/scene.rs`): a tree of
   nodes with meshes, materials, skins, cameras, lights and animations. The app does this in
   `apps/terraforge/src/export_scene.rs`, with the helpers here for the ground, characters and the
   timeline.
2. **Write** it. `to_glb` in `crates/tf_export/src/gltf.rs` writes one binary glTF 2.0 file, which
   Unity, Godot, Unreal and Blender all open. Another format would be another writer reading the
   same `Scene`.

| File | What's in it |
|---|---|
| `crates/tf_export/src/scene.rs` | `Scene`, `Node`, `Mesh`, `Material`, `Skin`: the neutral scene |
| `crates/tf_export/src/gltf.rs` | `to_glb`: writing glTF |
| `crates/tf_export/src/terrain.rs` | `terrain_mesh`: the ground as a mesh |
| `crates/tf_export/src/character.rs` | `add_character`, `clip_animations` |
| `crates/tf_export/src/timeline.rs` | `bake`: the timeline's cameras and characters as animation |

## Exports for other engines: tf_engines

Each writes one folder laid out the way that engine expects, with a short text file saying how to
bring it in. The axis and unit rules for each engine are in docs/ENGINE-EXPORTS.md.

| File | What's in it |
|---|---|
| `crates/tf_engines/src/lib.rs` | `Scene`, `SceneObject`, `SceneInstance`, `ObjectPhysics`: what every engine export gets |
| `crates/tf_engines/src/godot.rs` | `write`: a `.tscn` scene with the ground, collision and objects |
| `crates/tf_engines/src/unreal.rs` | `write`: a Landscape heightmap, weight maps, meshes and an editor Python script; `CM` (Unreal works in centimetres) |
| `crates/tf_engines/src/usd.rs` | `write`: a USD stage |
| `crates/tf_engines/src/grid.rs` | the ground and paint masks as grids |

The Unity exports live in the app (`apps/terraforge/src/export_objects.rs`,
`apps/terraforge/src/physics_export.rs`) and in each crate's own `export.rs` (terrain, weather,
water, plants, materials, textures), read by the Unity companion package in `unity/`.

## Movies: tf_movie

`MovieWriter` takes frames as RGBA bytes and writes PNG pictures, an AVI that TerraForge writes
itself, or an MP4 through ffmpeg when it's installed (`find_ffmpeg` looks for it). The app renders
the frames in `apps/terraforge/src/timeline/render.rs`.

| File | What's in it |
|---|---|
| `crates/tf_movie/src/lib.rs` | `MovieWriter`, `Format`, `find_ffmpeg` |
| `crates/tf_movie/src/avi.rs` | `AviWriter`: motion-JPEG video with nothing installed |

## 2D art: tf_art

Item icons, card art, sprite sheets and store images. The app renders the frames with
`tf_render`; this crate does the rest on the CPU.

| File | What's in it |
|---|---|
| `crates/tf_art/src/framing.rs` | `AnglePreset`, `Lens`, `fit`: where the camera goes |
| `crates/tf_art/src/image.rs` | `Image`: shrinking a big render smoothly |
| `crates/tf_art/src/effects.rs` | `Outline`, `Shadow` |
| `crates/tf_art/src/sheet.rs` | packing frames into a sprite sheet |
| `crates/tf_art/src/manifest.rs` | the list Unity reads for its import settings |

| To change | Open | Change |
|---|---|---|
| the camera angle presets | `crates/tf_art/src/framing.rs` | `AnglePreset` |

## Sound: tf_sound

Sound files in, fading with distance, the mixer, weather sound, the sound maker and offline mixing
for movies. Nothing here opens the sound card; the app does that in
`apps/terraforge/src/sound/out.rs`.

How loud a placed sound is at a distance, full within `near`, silent past `far`:

```rust
// crates/tf_sound/src/space.rs (shortened)
pub fn gain(&self, distance: f32) -> f32 {
    let f = self.tidy();
    if distance <= f.near {
        1.0
    } else if distance >= f.far {
        0.0
    } else {
        let t = (distance - f.near) / (f.far - f.near);
        (1.0 - t) * (1.0 - t)
    }
}
```

```csharp
public float Gain(float distance)
{
    var f = Tidy();
    if (distance <= f.Near) return 1f;
    if (distance >= f.Far) return 0f;
    float t = (distance - f.Near) / (f.Far - f.Near);
    return (1f - t) * (1f - t);
}
```

```python
def gain(self, distance: float) -> float:
    f = self.tidy()
    if distance <= f.near:
        return 1.0
    if distance >= f.far:
        return 0.0
    t = (distance - f.near) / (f.far - f.near)
    return (1 - t) ** 2
```

| File | What's in it |
|---|---|
| `crates/tf_sound/src/data.rs` | `SoundData`, `decode`: WAV, OGG, MP3 and FLAC files; `RATE` |
| `crates/tf_sound/src/space.rs` | `Falloff`, `Listener`, `ear_gains`: fading and left-right |
| `crates/tf_sound/src/mixer.rs` | `Mixer`: everything playing, added up |
| `crates/tf_sound/src/ambience.rs` | weather sound: rain, wind, water, birds, insects |
| `crates/tf_sound/src/maker.rs` | the sound maker: `Preset`, `Slider`, `MakerSettings`, `make`, `MAX_SECONDS` |
| `crates/tf_sound/src/dsp.rs` | noise and filters the maker and ambience are built from |
| `crates/tf_sound/src/render.rs` | mixing offline, exactly, for movies |
| `crates/tf_sound/src/scene.rs` | `SoundSource`, `SceneSound`: what a scene keeps |
| `crates/tf_sound/src/wav.rs` | writing WAV files |

| To change | Open | Change |
|---|---|---|
| how sound fades with distance | `crates/tf_sound/src/space.rs` | `Falloff::gain` (and the Unity and Godot exports' curves, docs/SOUND.md) |
| a new placed sound's near and far | `crates/tf_sound/src/space.rs` | `impl Default for Falloff` |
| the sound maker's presets | `crates/tf_sound/src/maker.rs` | `Preset` |
| the longest sound the maker makes | `crates/tf_sound/src/maker.rs` | `MAX_SECONDS` |

## Tests

`cargo test -p tf_export` and so on; the tests are inside the files. The app's export tests are in
`apps/terraforge/src/export_scene/tests.rs`.

Source of truth: `crates/tf_export`, `crates/tf_engines`, `crates/tf_movie`, `crates/tf_art` and
`crates/tf_sound`. Change this page with them.
