# Design: the Terrain graph
Date: 2026-12-19. Issue: #48. Mode: standard. Size: L. Approved by the owner on 2026-12-19
("build them both as designed"), with the proposals in section 7. Slice 1 is built
(docs/TERRAIN-GRAPH.md); section 11 lists what changed while building it.

Builds on: `2026-12-18-terrain-chunks-design.md` (chunks, patches, sizes up to 4097) and
`2026-12-19-biome-rules-design.md` (the `MaskSource` slot this graph fills).

![How the screen looks with the Terrain graph tool picked](2026-12-19-terrain-graph-screen.svg)

## 1 Intent
Build the ground from linked steps: noise, shapes, erosion, terraces, blur, blends and masks,
with a picture on every step, like Gaea or World Machine but inside the same app as painting,
plants and water. Change one slider and the pictures after it update. Press Build preview and
the whole terrain is shown on the ground, tinted blue, before anything changes.

Success: a new user opens the Terrain graph, links Noise, Mountain, Blend, Erosion and Ground,
sees each picture change as they drag sliders, builds a 2049 terrain, checks the blue preview,
applies it, and gets it all back with one Ctrl+Z.

## 2 Goals, non-goals, anti-goals
Goals (the issue's done list):
- Nodes: noise kinds, shapes, erosion, terrace, blur, blend, masks by height and slope.
- A picture on every node; the result replaces the terrain as one undoable preview.
- Graphs saved with the scene and as reusable presets.
- Works at every terrain size up to 4097, using chunks.
- Masks can feed the biome rules (#49).
- A guided tutorial in the app, in plain words, every step undoable.
- docs, CHANGELOG.md and the Glossary updated.

Non-goals (this design):
- Changing the terrain's size. The graph always builds at the terrain's current size; making a
  bigger or smaller terrain stays in Terrain > New terrain.
- Making paint, plants or water from the graph. Masks reach them through biome rules instead.
- Running on the graphics card. Everything runs on the CPU (section 4, approach C).
- Rivers carved by the graph, and graph steps that read the lakes and rivers (later, section 9).

Anti-goals (worse even if it works):
- The app pausing while a big terrain builds.
- A slider drag that waits seconds for pictures.
- Pictures that lie: a small picture that looks nothing like the built terrain.
- Losing hand sculpting without a preview first and an undo after.
- Different ground for the same graph and seed on another day, computer or core count.
- Editing the shared graph code (`crates/tf_graph`, `apps/terraforge/src/graph_view.rs`) or the
  texture maker (`crates/tf_texture`), which other work uses.

## 3 Constraints
- Code rule (docs/DESIGN.md): only `apps/terraforge` knows about windows and UI. Graph logic
  goes in a `crates/tf_*` crate with no GPU or window code, tested headless.
- `tf_graph` keeps links one-way ("Links never make a loop", `crates/tf_graph/src/lib.rs`).
  It knows only how many pins a node kind has; the meaning stays with the owner of the kind.
- The canvas (`graph_view.rs`) is already generic: an editor gives it a `Graph<K>` and a
  `GraphLook` (titles, pin names and colours, a picture per node). It draws every pin as a
  round dot; a pin's kind shows as colour plus a word in its hover card.
- `tf_texture`'s maps wrap around their edges so textures tile, and its sizes are powers of two
  (256 to 4096). Terrain sizes are a power of two plus one (257 to 4097) and must not wrap: a
  mountain at the east edge must not show up at the west edge.
- Erosion already exists as `tf_terrain::erode_terrain(&mut Heightmap, &ErosionSettings)`, with
  a seed, and the Erode brush shares its settings.
- Big changes go through `terrain_tools::Preview` (blue tint, Enter applies, Esc cancels) and
  land in history as one step. Terrain undo is stored as a `TerrainPatch` (only changed chunks)
  under the 1 GiB cap.
- One full-size field at 4097 is 4097 x 4097 x 4 bytes = 64 MiB. Twenty of them is 1.3 GiB.
- New scene parts follow docs/PROJECT-FILES.md ("Adding a feature to scene files").
- Biome rules read masks through `tf_biome::MaskSource::value(name, x, z)`, which returns `None`
  today (`NoMasks`).

## 4 Approaches
A. **A new headless crate, `tf_terrain_graph`, with its own non-wrapping height fields.** Every
   setting is in metres, so the small live pictures and the full build show the same shapes.
   Pictures are worked out at 257 points; Build works at full size on a background thread, in
   chunk tiles where it can. Erosion calls `tf_terrain`'s own code. It copies `tf_texture`'s
   ideas (a cache so a slider only redoes the nodes after it, node groups, a picture per node)
   but not its code.
   Gains: right edges, right sizes, nothing shared is changed, fully testable.
   Costs: a second set of noise code (about 200 lines, like `tf_texture/src/noise.rs`).
B. **Reuse the texture maker's nodes and maps** and add a terrain output.
   Gains: many nodes for free.
   Costs: its maps wrap, so ground leaks across edges; it has no 4097 size; colour and normal
   pins mean nothing for ground; and any change for terrain changes the texture maker too.
C. **Graphics card compute.**
   Gains: much faster at 4097.
   Costs: GPU code can't live in a headless crate, results can differ between graphics cards
   (breaks "same ground every time"), and it is far harder to test.

Recommended: **A**. Why: it is the only one that keeps edges and sizes right without touching
shared code, and repeatable results matter more than raw speed for a tool people rebuild often.
C can come later for speed, checked against A's results.

## 5 How it works

### 5.1 A graph, by example
Each box is a node, each arrow a link. Blue arrows carry heights in metres, pink arrows carry
masks (0 to 1). Dashed parts arrive in slice 2.

```mermaid
flowchart LR
    T["Current terrain<br/><i>starts from your sculpting</i>"]
    N["Noise: Sharp ridges<br/>400 m wide, 120 m tall"]
    M["Shape: Mountain<br/>radius 700 m, 300 m tall"]
    B["Blend: Add"]
    TR["Terrace<br/>8 steps"]
    E["Erosion<br/>same sliders as the Erode brush"]
    G(["Ground (output)"])
    HM["Height mask<br/>above 250 m"]
    SM["Slope mask<br/>over 35 degrees"]
    MB["Blend: Highest"]
    MO(["Mask output: Rocky"])
    BI[["Biome rules (#49)"]]

    N --> B
    M --> B
    T -. optional .-> B
    B --> TR --> E --> G
    E --> HM --> MB
    E --> SM --> MB
    MB -.-> MO -.-> BI

    classDef height fill:#2E333A,stroke:#6FA8DC,color:#E6E8EB
    classDef mask fill:#2E333A,stroke:#D9A6D9,color:#E6E8EB
    classDef out fill:#6FA8DC,stroke:#6FA8DC,color:#1E2126
    classDef later fill:#262A30,stroke:#A9B0B8,color:#A9B0B8,stroke-dasharray: 5 4
    class T,N,M,B,TR,E height
    class HM,SM,MB mask
    class G out
    class MO,BI later
    linkStyle 0,1,2,3,4,5,6,8 stroke:#6FA8DC
    linkStyle 7,9,10,11 stroke:#D9A6D9
```

### 5.2 The nodes
Grouped the way the Tool shelf and the right-click menu show them. Every size and height is in
metres or degrees; every node has a seed where it uses chance.

| Group | Node | What it does | Slice |
|---|---|---|---|
| Make | Noise | Hills or ridges from noise. Kinds: Smooth hills, Sharp ridges, Puffy, Cells. Settings: feature width (m), height (m), detail (layers), roughness, seed. | 1 |
| Make | Shape | One landform. Kinds: Mountain, Bowl (valley or crater), Slope (tilt one way), Island (drops to sea at the edges). Settings: centre (m), radius (m), height (m), softness. | 1 |
| Make | Current terrain | The ground as it is now, so the graph can build on hand sculpting. | 1 |
| Change | Height range | Squeeze or stretch heights into a new lowest and highest (m), with a curve. | 1 |
| Change | Terrace | Steps like rice fields or mesas. Settings: steps, sharpness. | 1 |
| Change | Blur | Softens. Setting: radius (m). | 1 |
| Change | Erosion | Rain and crumbling slopes, using the Erode brush's settings and code. | 1 |
| Combine | Blend | Two heights into one: Add, Subtract, Highest, Lowest, Mix. An optional mask says where. | 1 |
| Masks | Height mask | 1 where the ground is between two heights (m), with a soft edge. | 1 |
| Masks | Slope mask | 1 where the ground is between two steepnesses (degrees), with a soft edge. | 1 |
| Out | Ground | The result. One per graph, can't be deleted. | 1 |
| Out | Mask output | Names a mask so biome rules can pick it. | 2 |
| Make | Warp | Bends another input with noise, for less regular shapes. | 3 |
| Masks | Wetness mask, Curvature mask | Where water gathers; ridges and hollows. | 3 |

Why these first: they are exactly the issue's list, and with Current terrain they cover the three
common jobs (start from scratch, roughen sculpting, erode sculpting) without anything else.

### 5.3 What happens when you drag a slider, and when you Build

```mermaid
flowchart TD
    subgraph SCENE["Saved with the scene"]
      GR["Terrain graph<br/>terrain_graph/graph.json"]
    end
    subgraph LIVE["Live pictures (tf_terrain_graph, CPU, every core)"]
      EV["Picture worker<br/>257 points, keeps each node's result,<br/>redoes only nodes after a change"]
      PIC["A picture on each node<br/>+ a bigger one in the Inspector"]
    end
    subgraph BUILD["Build preview (background thread, progress bar, Cancel)"]
      FULL["Full-size run at the terrain's size<br/>point steps: in 64 x 64 chunk tiles<br/>blur and masks: tiles with a border<br/>erosion: whole field at once"]
      FREE["Frees each node's field as soon as<br/>every node after it is done"]
    end
    PV["Blue preview on the ground<br/>'Changes 92% of the ground. You can undo this.'"]
    AP["Apply (Enter)<br/>one undo step: 'Built terrain from graph'<br/>stored as a TerrainPatch"]
    CH["Chunk meshes refresh<br/>biomes 'Keep up to date' re-runs"]
    MS["Mask outputs baked at terrain size<br/>terrain_graph/masks/*.bin"]
    BIO[["tf_biome MaskSource<br/>mask condition appears in Biomes"]]

    GR --> EV --> PIC
    GR -- "Build preview" --> FULL --> FREE --> PV
    PV -- "Enter" --> AP --> CH
    PV -- "Esc: nothing changes" --> GR
    AP -. "slice 2" .-> MS -.-> BIO
```

Why each part works this way:
- **Settings in metres, not pixels.** A 400 m wide noise is 400 m wide in a 257-point picture and
  in a 4097-point build, so the picture is a true small copy of the result. With pixel settings,
  the same graph would make different landforms at each size.
- **Live pictures at 257 points.** One node at 257 points is 66,049 numbers, small enough that a
  slider drag redoes the changed node and those after it without waiting. The full size would be
  250 times more work per drag. A More setting offers 513 for a sharper look.
- **The worker keeps each node's result** and only redoes nodes whose settings or inputs changed,
  the same idea as `tf_texture::Evaluator`. Dragging the Terrace slider leaves Noise and Shape
  alone.
- **Pictures are shaded like a relief map** (light from the top left) for heights, and plain grey
  for masks. Grey height pictures hide ridges and valleys; shading shows them at a glance.
- **Build on a background thread with progress and Cancel.** A 4097 build with erosion takes as
  long as "Erode whole terrain" does today, and the app must keep drawing and answering.
- **Point steps run in chunk tiles.** Noise, shapes, terraces, blends and height ranges look at one
  point at a time, so each 64 x 64 chunk can be done on its own core. Blur and the slope mask read
  neighbours, so their tiles carry a border as wide as they read. Tiled and whole results must be
  the same number for number (a done test checks it), which is what keeps chunk edges invisible.
- **Erosion runs on the whole field.** Water runs across chunk edges, so cutting it into chunks
  would leave seams. It calls `erode_terrain`, so the Erosion node and the Erode brush always agree.
- **Fields are freed as soon as they are no longer needed.** At 4097 each field is 64 MiB; a
  straight chain of ten nodes holds two or three at once instead of ten.
- **Erosion pictures are marked "rough preview".** Drops on a 257-point picture are about 16 times
  coarser than on a 4097 terrain, so channels look softer than the build. The badge says so
  instead of letting the picture lie.
- **The graph replaces heights only.** Paint, plants, objects, lakes and rivers stay. The blue
  preview shows the water over the new ground, so a lake that would flood is seen before Apply.
- **Undo as a TerrainPatch.** Only changed chunks are kept; a full 4097 replacement is 64 MiB,
  well inside the 1 GiB undo cap.
- **Graph edits are undoable too** (adding a node, a slider), as their own History lines, the same
  way material graph edits are.

### 5.4 Where it lives in the app
A new **Terrain graph** tool in Terrain mode, after Sculpt (screen at the top of this page).
- The Viewport region shows the graph canvas, the way Materials mode shows its graph. The tool
  options strip has **Graph** and **3D view** buttons to switch, and Build preview switches to 3D
  by itself so the blue preview is seen.
- Inspector (docs/UI-RULES.md): top row is the Ground picture with its lowest and highest height,
  and Build preview. Sections: Start (ready-made graphs), Parts (the picked node's settings and a
  bigger picture), Shape (the terrain size it builds at), Files (presets), More (picture size).
- Add nodes from the Tool shelf groups, by search, or by right-clicking the canvas, all through
  the canvas as it is today.
- Every node, pin and setting gets a `.note(...)` hover card; new words go in the Glossary.

Why a tool and not a new mode tab: it is about the ground, people will switch between it and
Sculpt often, and docs/UI-RULES.md fixes the mode tabs at eleven.

### 5.5 Saving
- New scene section `terrain_graph`: `terrain_graph/graph.json` (the graph and its settings).
  Slice 2 adds `terrain_graph/masks/<name>.bin`, one byte per point per mask.
- Old scenes load with a starter graph: Current terrain linked to Ground, which builds the same
  ground as now.
- Presets (slice 2): built-in Rolling hills, Alpine range, Mesa canyons and Volcanic island;
  "Save as preset" writes `terrain-graphs/<name>.json` in the app's folder, like textures and
  biomes.

### 5.6 Masks for biome rules (slice 2)
A Mask output node gives a mask a name. On Apply, each named mask is worked out at the terrain's
size and kept with the scene. The app hands them to `tf_biome` through `MaskSource`, so the
biome Mask condition, hidden today, appears with these names. Why bake at Apply and not read the
graph live: biome rules re-run on chunks after sculpting, and a stored mask is instant to read
while re-running the graph is not.

### 5.7 Code layout

| Where | What | Slice |
|---|---|---|
| `crates/tf_terrain_graph/` (new) | `field.rs` height and mask fields that don't wrap; `nodes.rs` node kinds, groups, pin kinds, `tf_graph::NodeKind`; `noise.rs`; `ops.rs` shapes, terrace, blur, blend, masks, erosion through `tf_terrain`; `eval.rs` live pictures with the cache; `build.rs` full-size tiled run with progress, Cancel and freeing | 1 |
| same crate | `presets.rs`, `masks.rs` (baking, `MaskSource`) | 2 |
| `apps/terraforge/src/terrain_graph_ui.rs` (new) | `GraphLook`, canvas, Inspector, pictures to textures, the build job, the preview hand-off | 1 |
| small added lines | `app.rs` (a `Tool`), `layout.rs` (the tool in Terrain mode, one canvas line), `history.rs` (a `Snapshot` field), `project/sections.rs` (a section), `help/keys.rs`, `help/glossary.rs`, `Cargo.toml`, `CHANGELOG.md` | 1 |
| small added lines | `guide.rs` (the tutorial), `biomes_ui.rs` (pass the masks) | 2 |
| not touched | `crates/tf_graph`, `graph_view.rs`, `crates/tf_texture`, `crates/tf_terrain` | |

`terrain_tools.rs` stays as it is apart from reusing its `Preview`; it is already over 2,000 lines,
so the graph's UI gets its own file.

The other agent's open pull request #88 adds lines to `history.rs`, `project/sections.rs`,
`layout.rs`, `help/keys.rs`, `help/glossary.rs`, `guide.rs` and `CHANGELOG.md`. This work only adds
lines there too, so any clash is a matter of keeping both sets; building waits until #88 has
merged, or rebases onto it.

## 6 Slices

```mermaid
flowchart LR
    S1["Slice 1: first usable<br/>all section 5.2 slice-1 nodes<br/>live pictures, Build preview, Apply, undo<br/>saved with the scene, sizes up to 4097<br/>docs, CHANGELOG, Glossary for what's built"]
    S2["Slice 2: finish the issue<br/>Mask outputs to biome rules<br/>built-in and saved presets<br/>guided tutorial 'Build a mountain range'"]
    S3["Later<br/>Warp, wetness and curvature masks<br/>carving rivers, reading lakes<br/>full-detail check of one area<br/>graphics card speed-up"]
    S1 --> S2 --> S3
```

- **Slice 1** is a whole, usable tool on its own: someone can make and keep a terrain from a
  graph. It also proves the hard parts (4097, tiling, background build) first, before more nodes
  are added on top.
- **Slice 2** finishes every box on #48's done list.
- **Later** is not part of #48.

## 7 Choices for the owner
1. **Where it lives.** Proposed: a Terrain graph tool in Terrain mode (section 5.4). The other
   choice is its own mode tab, which would make twelve.
2. **Live picture size.** Proposed: 257 points, with 513 in More. Bigger looks sharper and makes
   slider drags slower.
3. **Pin looks.** Proposed: keep the shared canvas unchanged, so pins differ by colour and the word
   in their hover card (blue "Height in metres", pink "Mask, 0 to 1"). The other choice is
   different pin shapes, which means changing `graph_view.rs` for every graph editor.
4. **Slices.** Proposed: build slice 1, show it, then slice 2.

## 8 Docs to change
New docs/TERRAIN-GRAPH.md; docs/TERRAIN.md links to it; docs/DESIGN.md gains `tf_terrain_graph`;
the Glossary gains terrain graph, node, mask, terrace, noise, seed (where missing); Keyboard
shortcuts gain the tool's key; CHANGELOG.md. Slice 2 adds the biome mask condition to
docs/BIOMES.md.

## 9 Build steps
Slice 1:
1. `tf_terrain_graph`: fields, noise, every slice-1 node, live-picture worker with its cache.
   Headless tests.
2. Full-size build: tiles with borders, whole-field erosion, freeing, progress, Cancel. Tests at
   1025, 2049 and 4097.
3. App: the tool, canvas through `GraphLook`, pictures, Inspector, Graph and 3D view switch.
4. Build preview into `terrain_tools::Preview`, Apply as a `TerrainPatch`, graph edits in history.
5. Saving and loading, starter graph for old scenes.
6. Hover cards, Glossary, keys, docs, CHANGELOG. `cargo fmt --check`, `cargo clippy --workspace`,
   `cargo test --workspace`.

Slice 2:
7. Mask output, baking at Apply, `MaskSource` for `tf_biome`, the mask condition shown in Biomes.
8. Built-in presets and Save as preset.
9. The guided tutorial "Build a mountain range": six undoable steps.

## 10 Done tests
- The same graph and seed give the same heights number for number, on 1 core and on all cores.
- A tiled build gives exactly the same field as one run over the whole field (no chunk seams).
- Without erosion, a 1025 build shrunk to 257 points matches the live picture within 1% of the
  height range; with erosion, within 5% (the rough-preview badge).
- A 4097 build with a ten-node chain never holds more than four full-size fields at once.
- Cancel stops a build within one chunk tile and leaves the terrain untouched.
- Apply is one undo step; Ctrl+Z gives back the old heights exactly and leaves paint unchanged.
- A link that would make a loop is refused with `tf_graph`'s plain message.
- Save and open give the same graph; a scene saved before this loads with the starter graph and
  builds the same ground.
- Every node and pin has a hover card, and every new word is in the Glossary (a test reads both).
- Slice 2: a biome rule with a Mask condition places plants only where the mask is on, and the
  tutorial's steps each undo cleanly.

## 11 What changed while building slice 1
Small changes from the plan above, each for a reason found in the code:
- **The tool is last in Terrain mode's shelf (key 6), not after Sculpt.** Putting it after Sculpt
  would move Lake, River and Ripples to new number keys; last keeps every existing key.
- **Add a step is a menu in the tool options strip.** The canvas's right-click menu is shared by
  every graph editor and has no add menu, and the Tool shelf in Terrain mode lists tools.
- **Height range and Terrace use fixed metres** (From and To, Step height) instead of "lowest and
  highest" of the input. A range read from the input would differ between a small picture and
  the full build, so the picture would lie.
- **Blur and the slope mask read the whole field, split by rows.** Every step runs one row of
  chunks (64 rows) at a time on every core. That gives the same result as tiles with borders,
  with less code, and no seams by construction.
- **Undo keeps the old heights, as Erode whole terrain does** (64 MiB at 4097), through the
  existing terrain preview, so Apply, Cancel, biome updates and lakes behave like every other
  whole-terrain change. A whole-terrain patch would hold the same bytes.
- **Cancel stops after the row of chunks, or the erosion, it is working on.** Erosion has no
  stopping point of its own.
- **Measured:** pictures differ from a 1025 build by 0.02% of the height range on average, and
  by 1% with erosion (done tests in `crates/tf_terrain_graph/src/tests.rs`).
