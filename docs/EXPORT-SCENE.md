# Whole-scene glTF export

**File > Export whole scene (.glb)** (Scene and Animate modes) writes the whole
scene as one binary glTF 2.0 file:

```
exports/scene_<project>/<project>.glb
exports/scene_<project>/materials/...   node-graph materials the file names (Unity URP shaders)
```

Blender, Godot 4, Unreal (glTF importer) and Unity (glTFast) open it. The
editor's message says what went in; anything left out goes to Notices.

## What is in the file

| Part | How it is written |
|---|---|
| Ground | One mesh, node `Terrain`, with paint-layer colours as vertex colours and UVs over the whole terrain (0..1). A ground over about 2.1 million points is thinned to every Nth point; the note says so. The terrain export keeps every point. |
| Water | Node `Water` with one child per lake or river: its surface mesh and a see-through (alpha blend) material from its shallow colour. Every look setting is in the material's `extras.terraforge_water`. |
| Placed objects | Node `Objects` with one child per placed object, named `<object name> <instance id>`. Objects in a group from Model mode's In the scene list sit under a node named after the group (groups inside groups nest the same way); group nodes are at the origin, so every object keeps its world place. Objects of one kind share one mesh. A material made in the node editor is named in `extras.terraforge_material` and `extras.unity_shader`, and exported to `materials/`. A solid object or trigger zone carries its physics in `extras.terraforge_physics` (docs/PHYSICS.md). |
| Plants | Node `Plants` with one child per plant kind. Every plant is a copy, written with `EXT_mesh_gpu_instancing` (position, turn, size). Viewers without that extension show one plant per kind at the origin. Per-plant shade and sway are not written. |
| Character | A node named after the character, holding the bones (Unity Humanoid names in each bone's `extras.unityHumanBone`) and `<name>_Model`, the skinned mesh. Each clip is its own animation, named `<character>: <clip>`, with `extras.loop` and `extras.length`. |
| Sun | Node `Sun`, a `KHR_lights_punctual` directional light at the weather's time of day (the moon at night). |
| Cameras | Node `Cameras` with one camera per Timeline camera track, plus `Shot camera`, which follows whichever camera the cuts pick and jumps at each cut. With no camera tracks, one camera `Editor view` keeps the view you were looking from. |
| Timeline | One animation named after the sequence (see below). |

Neither extension is required: a viewer that does not know them still opens
the file.

## The timeline animation

The Timeline is sampled at every frame (its frames per second, from 0 to its
length), so the file moves exactly as the editor plays it, easing included.
Keys on a straight line are then dropped (to within 0.1 mm and 0.01°), so a
steady move keeps only its two ends. A part that never moves gets no channel.

- **Cameras** move and turn. A camera's lens is set to its first frame.
  glTF cannot animate a lens without `KHR_animation_pointer`, so the lens of
  every frame is in `extras.terraforge.fov`.
- **Shot camera** has two keys at each cut: the old camera 1 ms before the
  cut, and the new camera at the cut, so it jumps instead of sliding.
- **Placed objects and the character** follow their Place tracks. Objects
  still lean with the slope, as in the 3D view.
- **The character's bones** move when it has clip strips or a Pose track.
  Its clips on the Timeline become bone rotations on every frame, blends
  included. A Pose track's keys are the pose the clips are laid over, so a
  playing clip wins for the bones it moves.
- **Weather and time of day** cannot be animated in glTF. Their values per
  frame are in `extras.terraforge.settings` for an importer to replay.

The animation's `extras.terraforge`:

| Field | Meaning |
|---|---|
| `fps`, `length`, `frames` | The sequence's frame rate, length in seconds and frame count |
| `shots` | `[{camera, start, end, node}]`: which camera each shot uses, in seconds, and its node index |
| `fov` | `[{node, degrees: [...]}]`: each camera's lens per frame |
| `settings` | `{<setting>: [...]}`: each animated scene setting per frame |
| `settings_wrap` | Settings that wrap around (time of day wraps at 24) |

## About the whole scene

The scene's `extras.terraforge` (on `scenes[0]`) holds `format`
(`"terraforge-scene"`), `version` (1), `axes`, the terrain's size and
resolution, the weather settings and the timeline's name.

## Axes and units

Metres, +Y up, right-handed, as glTF has it. The terrain's corner is at the
origin and it grows along +X and +Z. glTF importers in Unity, Unreal and
Blender turn this into their own axes by themselves.

## What is left out

- Particle effects (no glTF form; use File > Export effect for Unity).
- The scene look (outlines, hatching, paper; use Export look for Unity).
- Rain, snow, clouds and fog (in `extras` only).
- Painted textures on models made in Model mode.

## For other formats

`tf_export` is a format-neutral scene model, so writers for other formats
start from the same gathered scene:

```rust
// apps/terraforge/src/export_scene.rs
let gathered = app.export_scene_model(SceneExportOptions::default());
let scene: &tf_export::Scene = &gathered.scene;
```

- `Scene` holds nodes (parents always come before children), meshes,
  materials, skins and animations. `Scene::validate` checks it.
- `tf_export::gltf::to_glb(&scene)` writes a .glb;
  `to_json_and_bin` gives the JSON and binary parts.
- `tf_export::bake` samples a `Sequence` onto scene nodes;
  `add_character` and `clip_animations` add a rigged character.
- Node index i in the file is node i of the `Scene`.
