# Terrain graph

**In short:** build the ground from linked steps (noise, landform shapes,
erosion, terraces, blur, blends and masks) with a picture of every step.
Press Build preview and the whole terrain is worked out and shown on the
ground in blue before anything changes. Enter applies it as one undo step.

Status: slice 1 of issue #48 (2026-12-19). Design, with diagrams:
`docs/design/2026-12-19-terrain-graph-design.md`. Still to come (slice 2):
mask outputs for biome rules, ready-made and saved graphs, and a guide.

## Key words

- **Step (node):** one box in the graph. It makes ground, changes it, or
  makes a mask.
- **Link:** a line from one step's output dot (right) to another's input dot
  (left). Links only flow one way; a link that would loop is refused.
- **Heights:** a blue dot. Ground heights in metres.
- **Mask:** a pink dot. Numbers from 0 to 1 that say where something
  applies. Grey dots take heights or a mask, the same as what goes in.
- **Relief map:** how a step's picture shows heights: seen from above, lit
  from the top left so hills and valleys stand out. Masks show as grey,
  white where they are on.
- **Ground:** the one step every graph has. Build preview replaces the
  terrain's heights with what goes into it.

## Using it

1. Terrain mode, **Terrain graph** tool (key 6). The graph shows where the
   3D view is; **Graph** and **3D view** in the tool options strip switch.
2. **Add a step** in the strip lists every step by group. A new step lands
   in the middle of the view, picked.
3. Drag from an output dot to an input dot to link. Click a step to change
   it in the Inspector, with a bigger picture of its result.
4. **Build preview** (strip or Inspector) works out the whole terrain on a
   background thread, with a progress bar and Cancel; you can keep working.
   When it is done the 3D view shows the blue preview with how much of the
   ground changes. Enter (or Apply) applies it, Esc (or Cancel) drops it.
5. Ctrl+Z undoes the whole build in one step. Graph edits (adding a step,
   a slider drag, a link) are undo steps of their own.

A new or older scene starts with **Current terrain** linked into **Ground**,
which builds the ground exactly as it is. Put steps between them to roughen,
erode or terrace your own sculpting.

Copy, cut, paste, duplicate and delete work as in the material and texture
graphs (Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+D, Delete, and the right-click menu).

## Steps

Every size and height is in metres, every slope in degrees, so a picture is a
true small copy of the built terrain (erosion aside, below).

| Group | Step | Settings |
|---|---|---|
| Make ground | Noise: Smooth hills, Sharp ridges, Puffy, Cells | Feature width (m), Height (m), Detail (layers), Roughness, Pattern |
| | Shape: Mountain, Bowl, Slope, Island | Centre (m from the middle), Radius (m), Height (m), Softness; Slope also Direction (degrees) |
| | Current terrain | none: the ground as it is now |
| Change ground | Height range | From (m), To (m), Curve |
| | Terrace | Step height (m), Sharpness |
| | Blur | Radius (m) |
| | Erosion | The Erode brush's settings and code |
| Combine | Blend: Add, Subtract, Highest, Lowest, Mix | Strength; optional Where mask |
| Masks | Height mask | From, To, Soft edge (m) |
| | Slope mask | From, To, Soft edge (degrees) |
| | Ground | the result |

## How it works

- `crates/tf_terrain_graph` does the work with no UI: `Field` (numbers that
  do not wrap at the edges, unlike the texture maker's tiling maps),
  `noise` (laid out in metres), `ops::compute` (one function per step, shared
  by pictures and builds), `Evaluator` (pictures), `build` (full size).
- **Pictures** are worked out at 257 points across (513 in the Inspector's
  Pictures section). The evaluator keeps each step's result and redoes only
  steps whose settings or inputs changed, so dragging Terrace leaves Noise
  alone. Current terrain's picture follows the ground as you sculpt.
- **Build preview** works only on the steps that feed Ground, at the
  terrain's own size. Each step runs on every core, one row of chunks
  (64 rows) at a time; a point is worked out the same way whatever the core
  count, so the same graph always builds the same ground. Each step's numbers
  are freed as soon as every step after it is done: at 4097 points a step
  takes 64 MiB, and a straight chain holds two or three at once.
- **Erosion** runs over the whole terrain at once through
  `tf_terrain::erode_terrain`, because water runs across chunk edges. Its
  picture is marked **Rough preview**: rain on a 257-point picture of a big
  terrain cuts softer channels than the build. Cancel stops after the
  erosion it is running.
- The build becomes an ordinary terrain preview (`terrain_tools::Preview`),
  so Apply, Cancel, biomes that keep themselves up to date, lakes refilling,
  and undo all work as for Erode whole terrain. Undo keeps the old heights
  (64 MiB at 4097), well inside History's 1 GiB terrain limit.
- Saved in the scene file as the `terrain_graph` section
  (`terrain_graph/graph.json`).

## Code

| File | What |
|---|---|
| `crates/tf_terrain_graph/src/nodes.rs` | Steps, their pins and words |
| `crates/tf_terrain_graph/src/ops.rs` | What each step does |
| `crates/tf_terrain_graph/src/noise.rs` | Ground noise |
| `crates/tf_terrain_graph/src/eval.rs` | Pictures, with the cache |
| `crates/tf_terrain_graph/src/build.rs` | Full-size build, progress, Cancel |
| `crates/tf_terrain_graph/src/picture.rs` | Relief-map pictures |
| `crates/tf_terrain_graph/src/doc.rs` | The saved graph and its starter |
| `apps/terraforge/src/terrain_graph_ui.rs` | Canvas, strip, Inspector, build job |

To add a step: a `TerrainOp` variant with its pins, title and help in
`nodes.rs`, its maths in `ops::compute`, an entry in `catalogue()`, and its
settings in `step_settings` in `terrain_graph_ui.rs`. The test
`every_step_has_words` checks the words.
