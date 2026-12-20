# TerraForge design

**In short:** TerraForge is one desktop app, written in Rust, for building
terrain, scenes, characters, animation and cinematics. It works like
Unreal's built-in world and Sequencer tools, but it is not a game engine.
Everything it makes is exported in open formats, so it works with Unity,
Godot, Unreal, or a film pipeline. The screen is designed to be calm and
predictable for ADHD and autistic users.

How this doc is laid out:

1. Key words
2. Goals and non-goals
3. How the screen is designed (ADHD and autism friendly)
4. How the code is organised
5. Technology choices
6. Formats in and out
7. Roadmap
8. Open decisions
9. Weather for other systems

---

## 1. Key words

The app has its own Glossary of about 70 words (F1, or Help > Glossary);
see docs/HELP-AND-FOCUS.md. These are the words this document uses.

- **Heightmap:** a grid of numbers, one height per point. Terrain is drawn from it.
- **Brush:** a circle you drag over the scene that changes what is under it.
- **Scatter:** placing many copies of objects (trees, rocks) by painting.
- **Rig:** the hidden skeleton inside a character that makes it bendable.
- **Timeline:** a strip of time where you set what happens when (camera moves, animations, weather).
- **Crate:** a Rust library. The project is split into several crates.
- **glTF:** an open 3D file format that Unity, Godot, Blender and Unreal all read.

## 2. Goals and non-goals

Goals:

- **Unreal-style world building without the engine.** Landscape sculpting
  and painting, an object and foliage drawer with paint brushes, sky,
  fog and weather that affect foliage, character rigging and animation, and
  a Sequencer-style timeline.
- **Engine-agnostic.** No runtime is required in the game. Output is plain
  files (glTF, heightmaps, image sequences).
- **Fast and light.** Starts in seconds, no multi-gigabyte install.
- **Low to medium poly first.** Tuned for stylised work like yours in Unity.
- **Calm, clear interface.** See section 3.
- **Play and game rules inside the app** (decided 2026-12-19): Play mode with physics, game rules as a Logic graph or in C#, phones as motion controllers, and local and online multiplayer, so a whole game can be made and tested in TerraForge. Designs: docs/design/2026-12-19-play-mode-design.md, docs/design/2026-12-19-logic-graph-design.md, docs/design/2026-12-19-motion-and-multiplayer-design.md.

Non-goals (for now):

- Photoreal film rendering. Preview quality first; offline rendering later.
- Replacing Blender for detailed high-poly sculpting.

## 3. How the screen is designed

These rules come from the research in your Clear Path plan (the W3C
cognitive accessibility guidance, the UK Home Office accessibility posters,
Mayer's multimedia learning studies, and the studies on uncertainty,
attention switching and ADHD working memory). Each rule says what is
already built.

| Rule | Why | Built in this version |
|---|---|---|
| The same layout every time | Knowing what to expect lowers load and anxiety | Nine fixed regions (see docs/UI-RULES.md). Mode tabs change what is inside the Tool shelf and Inspector, never where panels are. Sizes can be dragged and View > Reset layout puts them back. |
| Plain words | Figures of speech and jargon are the hard part | "Raise", "Lower", "Smooth", "Flatten"; "Size", "Strength", "Haze". Every control has a one-sentence hover note. |
| State is always visible | Nothing should rely on memory | The bottom bar always says the current tool, what the mouse buttons do, and the last thing that happened. The message stays until something new happens; it does not fade away. The brush's effect is written under the brush buttons. |
| A visible history | Showing completed and next steps helps people follow along | History list in the Inspector, with undone steps marked. |
| Safe to try | Fear of breaking things stops people from exploring | Every terrain change can be undone (50 steps, up to 1 GiB of terrain data). Replacing the terrain is undoable instead of asking "are you sure?". |
| No interruptions | Switching focus costs a lot | No pop-up dialogs. Nothing steals focus. |
| Calm look | Busy layouts overwhelm | Muted colours, three themes (calm dark, calm light, high contrast), adjustable text size, "Reduce motion". |
| Less on screen | Cutting extra material lowers load | "Simple" panels by default; "Full" shows every option. |
| Say what will happen first | Surprises cause anxiety | Hover notes on big actions say what they replace and whether they can be undone. |
| Less to remember | Working memory is small | The Glossary (F1) explains the words in any hover note; Ctrl+/ lists every key for the current mode, in the help panel, and it can stay open. |
| Fewer things at once | Every extra panel pulls attention | Focus mode (F11) hides every panel except the 3D view and the one you last used. |

Planned:

- **Project autosave.** The "Where you left off" card already brings back the mode, the guide step, the last changes and your own note; saving the scene itself comes with project files.
- **More guides** for long jobs like rigging. The first guide, "Make a new terrain", is built.

## 4. How the code is organised

A Cargo workspace. The rule: only the `terraforge` app knows about windows
and UI. Everything else can be tested without a screen and reused by other
tools (for example a command-line exporter).

docs/engine/README.md explains the code for people who want to change it, with
a map of every crate and the Rust shown beside C# and Python.

```
apps/terraforge        the editor: panels, input, settings
crates/tf_core         rays, camera, shared math
crates/tf_terrain      heightmap, sculpt and paint brushes, erosion, paint layers, terrain mesh, hills, import and export
crates/tf_render       wgpu renderer: draws the 3D view into an image
crates/tf_select       one selection and clipboard for things and ground (docs/SELECTION.md)
crates/tf_model        polygon modeling: meshes, edit tools, modifiers, UVs, checks, glTF and OBJ export
crates/tf_weather      time of day, sun and moon, sky, clouds, fog, rain, snow, wind
crates/tf_foliage      plant painting (coverage per kind), plant placement, sway, Unity plant export
crates/tf_graph        node graphs: typed links, evaluation order, tidy layout (materials now, the texture maker next)
crates/tf_material     material nodes, node previews, live GPU preview, WGSL and Unity URP shader code (docs/MATERIALS.md)
crates/tf_fx           particle effects: emitters, forces, curves, presets, simulation, effect files, Unity Particle System export (docs/EFFECTS.md)
crates/tf_engines      scene exports for Godot, Unreal and USD: ground, paint layers and placed objects (docs/ENGINE-EXPORTS.md)
crates/tf_look         painted and stylised looks: look settings and presets, toon, hatching, paper and ink shader maths (docs/LOOKS.md)
crates/tf_export       whole-scene glTF export: a neutral scene model, the .glb writer and timeline baking (docs/EXPORT-SCENE.md)
crates/tf_biome        biome rules: plants, objects and paint by height, slope, wetness and water, re-run per chunk (docs/BIOMES.md)
crates/tf_terrain_graph the Terrain graph: build heights from linked steps (noise, shapes, erosion, terraces, masks), pictures and full-size builds (docs/TERRAIN-GRAPH.md)
crates/tf_sound        sound: reading files, the mixer, fade with distance, weather sound, the sound maker, WAV files (docs/SOUND.md)
crates/tf_ui           game UI: screens, anchors, layout groups, screen-size scaling, checks, the running UI, Godot and Unity writers (docs/GAME-UI.md)
crates/tf_budget       performance budgets: counts the game's way, traffic lights, advice, and the frame profiler (docs/PERFORMANCE.md)
```

Planned crates, added when their milestone starts:

```
crates/tf_scene        objects, hierarchy, transforms, selection
crates/tf_project      saving and loading projects, autosave
crates/tf_assets       importing glTF models and textures, thumbnails for the drawer
crates/tf_scatter      object brushes, object pools, instancing data (plants are in tf_foliage)
crates/tf_anim         skeletons, auto-rigging, IK, poses, animation clips
crates/tf_timeline     tracks, keyframes, curves, camera cuts, playback
crates/tf_physics      colliders, physics steps, rays, trigger zones, the walker (Rapier)
crates/tf_play         Play mode's runtime: the play world, players and the fixed-step loop
crates/tf_logic        the Logic graph's words, checking and running
crates/tf_input        players, devices and named actions
crates/tf_motion       phones as motion controllers (the DropMotion pipeline)
crates/tf_net          online play: sessions, hosting, Steam and direct transports
scripting/             the C# host assembly (TerraForge.Scripting.dll)
```

How the pieces talk:

```
 [ editor UI ] --edits--> [ scene + terrain data ] --draw--> [ renderer ] --> image in viewport
       |                          |                                          \--> frames for video export
       |                          \--save--> project file
       \--undo/redo history
 [ weather state ] --wind, wetness, snow--> foliage and terrain shaders
 [ timeline ] --drives over time--> camera, characters, weather
```

The renderer draws into an offscreen image rather than straight to the
window. The editor shows that image, and the same path will later write
frames to disk for cinematics.

## 5. Technology choices

| Choice | Why |
|---|---|
| **Rust** | Fast, safe with memory, good for long-running tools that must not crash. |
| **wgpu** for graphics | One API over DirectX 12 and Vulkan on Windows, Metal on Mac. Mature, used by many Rust tools. |
| **egui (through eframe)** for the interface | Quick to build and change, easy to restyle for calm themes, supports screen readers through AccessKit, runs on wgpu so the 3D view and the UI share one GPU device. Alternatives considered: Slint (nicer looks, slower to iterate) and iced (less suited to editor tools). |
| **No game engine** (for example not Bevy) | You asked to avoid engine overhead. Plain wgpu keeps us in control of what loads. |
| **glam** for math | The standard small math library in Rust graphics. |
| **RON files** for projects (planned) | Plain text, easy to read, and changes show up clearly in git. |

## 6. Formats in and out

| Format | Direction | Use | Status |
|---|---|---|---|
| 16-bit `.raw` heightmap | in and out | Unity Terrain "Import Raw" / "Export Raw" | Built |
| 16-bit PNG heightmap | in and out (8-bit in too) | Any engine, image editors | Built |
| Plants JSON (`plants.json`) | out | Every plant, its mesh and the sway and weather numbers, for a Unity reader (docs/FOLIAGE.md) | Built |
| glTF 2.0 (`.glb`, `.gltf`) | in and out | Models, scenes, skinned characters, animation. Unity reads it with the glTFast package. | Characters: built (M5). Whole scenes with the timeline: built (M7, docs/EXPORT-SCENE.md) |
| FBX binary (`.fbx`) | in | Model shape only; skeletons and animations from FBX are not read yet (auto-rig instead) | Built (shape) |
| OBJ (`.obj`) | in | Model shape | Built |
| Splat / layer masks (PNG) | out | Terrain paint layers for Unity and others | Built |
| `terrain.json` + layer colour PNGs | out | Lets a Unity import script rebuild the terrain exactly (see docs/TERRAIN.md) | Built |
| Image sequence (PNG) | out | Cinematics; turn into video with any editor | Planned (M7) |
| FBX binary (`.fbx`) | out | Static models from Model mode: shape, normals, UVs, colours. No skeletons or animations. | Built (models) |
| Godot scene (`.tscn` + `.glb`) | out | Godot 4: ground, collision, paint layers and placed objects (docs/ENGINE-EXPORTS.md) | Built |
| Unreal landscape and objects (PNG + `.glb` + Python) | out | Unreal 5: Landscape heightmap and weight maps, placed objects by script (docs/ENGINE-EXPORTS.md) | Built |
| USD (`.usda`) | out | Film pipelines and any USD tool: ground and instanced placed objects (docs/ENGINE-EXPORTS.md) | Built (out). In: later |

## 7. Roadmap

Each milestone ends with something you can use. Order can change.

- **M0 Foundation** (this first version): editor window, 3D view, fly
  camera, heightmap terrain, raise/lower/smooth/flatten brushes, undo,
  Unity heightmap export, accessibility settings.
- **M1 Terrain, finished:** more brushes (noise, erode, terrace, ramp,
  paint height), material painting with layers (grass, dirt, rock), heightmap
  import, large terrains split into chunks, save and load projects, autosave.
  Built so far: Erode and Ramp brushes, whole-terrain erosion, paint layers
  with auto paint by slope, heightmap import, layer export, previews, and
  large terrains split into chunks (sizes up to 4097, culling, level of
  detail with skirts above 1025, undo that stores only changed chunks). See
  docs/TERRAIN.md.
- **M2 Scene and object drawer:** objects with move/rotate/scale handles,
  glTF import, a drawer of placeable objects with thumbnails.
  *Built (handles):* one set of move, turn and resize handles (`gizmo.rs`)
  for Model-mode models, placed objects, the character and its bones, in
  Model, Characters and Animate mode. Model mode is the one place to adjust
  the scene: an In the scene list, Inspector rows for objects, the character
  and bones, Sculpt ground, and File > Bring in a model (.glb, .gltf, .fbx,
  .obj; a file with a skeleton becomes the character). The character keeps
  a place in the scene. See docs/GIZMOS.md and docs/MODELING.md.
- **M3 Scatter and foliage:** paint objects from the drawer with fixed size,
  random size, clamped random size, a random object from a pool, random
  rotation, align to slope, spacing and density; an erase brush; GPU
  instancing for thousands of plants; grass.
  *Built (foliage):* the Paint plants tool (key 6, in Paint and Scatter mode) with seven low-poly
  plant kinds and six mixes, a see-through preview before painting, one undo
  step per stroke, plants that sway, look wet, gather snow and sit in the fog,
  and a plants export for Unity. See docs/FOLIAGE.md.
- **M4 Sky and weather:** time of day, clouds, height fog, rain and snow,
  wind. Weather drives foliage: wind sway, wet look in rain, snow build-up.
  Presets like "foggy morning" and "storm".
  *Built:* the Sky and weather panel (six time presets, eight weather
  presets, six sliders, the rest under Advanced), sun and moon path, stars,
  drifting clouds with cloud shadows, height fog, rain and snow with wet and
  snowy ground, gusting wind. Every change is one undo step. "Rain and snow
  in the view" (Moving, Still, Hidden) and Reduce motion keep the view calm.
  Lightning flashes are left out on purpose. Foliage reads the shared
  `WeatherState` (see section 9 and docs/FOLIAGE.md).
- **M5 Characters and rigging:** import skinned glTF characters; auto-rig
  templates for two-legged, four-legged and simple chain creatures; bone
  handles; simple IK; a pose library.
  Built so far: glTF/GLB with skeletons and clips, FBX and OBJ shapes; a
  7-step guide; auto-rig for two legs (Unity Humanoid bone names), four legs,
  bendy chains and stiff objects; automatic skin weights; drag a hand or foot
  and the limb follows; ready-made and saved poses; clip playback; export as
  .glb for Unity. See docs/CHARACTERS.md.
  *Built (bone handles):* click a bone in the Pose tool for rings that turn
  it, and arrows on the root, hands and feet. See docs/GIZMOS.md.
- **M6 Timeline:** tracks for camera, objects, characters, weather and time
  of day; keyframes with easing curves; camera cuts; scrubbing and playback.
  *Built (posing on the Timeline):* Animate mode has Look, Select, Move, Turn
  and Resize; moving, turning or resizing the character or a placed object
  keys its position track at the play head, and turning or moving a bone
  keys the character's Pose track, made if it has none (bone turns by name,
  blended between keys, clips win for the bones they move).
  Pose tracks are baked into the whole-scene glTF, not yet sent to Unity.
  See docs/TIMELINE.md.
- **Later work** (left out of the shared gizmos work on purpose, design
  2026-12-18): more than one character per scene; textures and UVs from
  imported glTF shown in the view; editing the shape of a rigged character
  in place; moving Model-mode models over time on the Timeline; move and
  turn handles in Scene mode's Select tool; patrol paths or AI.
- **M7 Export and render:** glTF export of whole scenes and animations;
  terrain plus layer export; render the timeline to an image sequence.
  *Built (whole-scene glTF):* File > Export whole scene (.glb) writes the
  ground, water, placed objects, plants (as GPU copies), the character with
  its clips and Pose track, the sun, every shot camera plus a shot camera that cuts between
  them, and the timeline baked frame by frame, in one file. The `tf_export`
  crate keeps a format-neutral scene model so other formats can reuse it.
  See docs/EXPORT-SCENE.md.
  *Built (engine exports):* File > Export scene for Godot, for Unreal and as
  USD, each with the ground, its paint layers and every placed object. Next:
  plants, water and characters in these exports, reusing the glTF scene
  export once it lands. See docs/ENGINE-EXPORTS.md.
- **Sound (issues 46 and 47):** *Built:* placed sounds, weather sound that
  follows the weather and water, a Sound track on the Timeline, movies with
  sound, the sound maker (Sound mode), and sound in the Godot, Unity and glTF
  exports. See docs/SOUND.md.
- **Interface helpers (across milestones):** *Built:* the Glossary (F1,
  opened at the words in any hover note), the Keyboard shortcuts list
  (Ctrl+/) and Focus mode (F11). See docs/HELP-AND-FOCUS.md.
- **Performance budgets and profiling (issue #54):** *Built:* lights for
  Phone, Steam Deck, PC and your own targets in the bottom bar and the
  Performance tab (Ctrl+Shift+P), plain advice for every red light, budgets
  saved with the scene, and a profiler of this computer's frames. See
  docs/PERFORMANCE.md.
- **M8 Low-poly modelling:** make and edit simple meshes in the app
  (extrude, bevel, loop cut, vertex colours), with the same calm interface.
- **M9 Play and game rules** (designs 2026-12-19): stage 1 physics (plan: docs/design/2026-12-19-physics-plan.md), stage 2 Play mode, stage 3 the Logic graph, stage 4 C#, stage 5 phones as motion controllers, stage 6 multiplayer.
- **Game UI (issue #53):** *Built:* Menus and HUD mode (screens with anchors, layout groups, screen-size scaling, ready-made main menu, pause, settings and HUD, checks for small text and contrast), screens over Play with buttons that reach the Logic graph and C#, and Godot, Unity (Canvas with TextMeshPro) and UI Toolkit exports. See docs/GAME-UI.md.

## 8. Open decisions

- **Name:** "TerraForge" is a placeholder. The GitHub repo can be renamed
  any time without losing anything.
- **License:** none yet, and the repo is private.
- **Interface toolkit:** egui is the current choice (section 5).
- **Dockable panels:** the fixed layout is on purpose. A "rearrange panels"
  option could come later, off by default.
- **FBX export:** models are written; characters (skeletons and animations) only if you need it for a specific tool.

## 9. Weather for other systems

`tf_weather` has two halves. `WeatherSettings` is what the user sets; it is
saved and undoable, and the timeline will blend between two of them with
`lerp`. `WeatherState::compute(&settings, seconds)` works out everything
else reads once per frame: the main light (sun by day, moon at night), sky
and fog colours, wind direction and speed, rain, snow, wetness and snow on
the ground.

- Wind for plants: `state.wind_at(position)` in Rust, or `wind_at()` in
  WGSL. Both give the same gusting wind in metres per second.
- Shaders prepend `tf_weather::WGSL` and bind `WeatherUniforms` at group 0,
  binding 1. That gives `wind_at`, `fog_amount`, `cloud_shadow`,
  `apply_wet_and_snow` and `snow_mask`. `snow_mask` is 0 when there is no
  snow on the ground, so bare ground never shows specks of white.
- When Reduce motion is on, the weather clock stops, so anything driven by
  `seconds` holds still without extra code.

![Weather presets rendered by the editor](weather-presets.png)
