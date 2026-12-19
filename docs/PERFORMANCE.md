# Performance budgets and profiling

TerraForge answers two questions while you edit, and keeps them apart:

- **Will the game fit on the devices I'm making it for?** The budget lights.
  They use counts (triangles, draw calls, texture memory, plants), because a
  triangle in view is the same on a phone as on your PC.
- **Why is TerraForge slow on this computer right now?** The profiler. It
  uses times, because only times show where the work goes. Times don't
  travel to another device, so they never change a light.

Design: docs/design/2026-12-19-performance-budgets-design.md (issue #54).
Code: `crates/tf_budget` (counts, lights, advice, profiler; no window or GPU
code), `crates/tf_render/src/stats.rs` (what the editor drew, the graphics
card's own time), `apps/terraforge/src/performance_ui.rs` (the light, the
tab and the timers' readings in `viewport.rs`).

![The Performance tab with the triangle light over its budget, and the light in the bottom bar](performance.png)

## Where to find it

- **The light** in the bottom bar, just left of Notices, in every mode: a
  coloured dot and words such as "Phone: 1 over", and this computer's work
  per frame in small grey numbers. Hover it for the four counts; click it to
  open the Performance tab. The tick box "Show the light in the bottom bar"
  in the tab hides it (saved in Settings).
- **The Performance tab** at the top of the right column, beside the
  Glossary: Help > Performance, Ctrl+Shift+P, or the light. It holds the
  target buttons, the four lights with bars and numbers, advice for each
  light that is over, and two sections: Where the time goes (this computer)
  and Change the budgets.
- **The guide** Help > Guides > Check your scene fits a phone.

## The lights

| Word | Colour | Means |
|---|---|---|
| Fine | green | under 75% of the budget |
| Close | amber | from 75% up to the budget |
| Over | red | over the budget |

75% leaves room, because the counts are estimates and a game adds its own
menus and effects on top.

## How the counts are worked out

The editor draws every copy of every model at full detail. A game skips
copies the camera can't see and draws far copies with fewer triangles. So
the counts are worked out the game's way (`tf_budget::count`), not read from
the editor's drawing; otherwise following the advice would never move a
light. They are worked out at most four times a second, and only while the
light or the tab is shown.

- **Triangles in view:** the ground chunks the camera sees, at the detail the
  editor picked for them; each placed model whose bounding sphere is in view,
  at the detail level a game would use at that distance (the model's own
  detail levels from Scene mode, Prepare models; Balanced when unset), and
  none below its last level, where the game stops drawing it; painted plants
  in view; lakes and rivers, the character, models made in Model mode and
  painted models. Rain and snow are left out.
- **Draw calls in view:** one for the sky; one per ground chunk in view, times
  one plus the number of ground material layers; one per kind of model and
  material in view; one per kind of plant in view; one per lake or river,
  character mesh, Model-mode model set and painted model.
- **Texture memory (whole scene):** every picture loaded for the scene's
  materials, the ground layers' paint and painted models' maps, at 1 byte per
  pixel plus a third for the smaller copies (mipmaps). That is how Unity and
  Godot store textures by default once compressed (BC7 on PC and Steam Deck,
  ASTC on phones), so it says "about". The whole scene counts, because a game
  loads a scene's pictures whether or not they are in view.
- **Plants in view:** painted plants whose bounds the camera sees.

The camera is whichever draws the 3D view: the editor camera, the shot camera
while the Timeline plays, or the player's camera in Play mode.

## Starting budgets

Rules of thumb for a game at 30 to 60 frames a second at the device's usual
resolution, not measurements. Each leaves room for shadows, a game's menus
and effects. Change them in Change the budgets; Reset to the starting numbers
puts them back.

| Target | Triangles in view | Draw calls in view | Texture memory | Plants in view |
|---|---|---|---|---|
| Phone (a mid-range phone from the last few years) | 300,000 | 150 | 256 MB | 3,000 |
| Steam Deck | 1,500,000 | 1,500 | 2 GB | 20,000 |
| PC (a mid-range gaming PC at 1080p) | 5,000,000 | 4,000 | 3 GB | 100,000 |

Phones are limited most by draw calls and memory: their processors are small
and the system closes apps that use too much shared memory. The Steam Deck
has a laptop-class graphics chip and shares 16 GB between game and system. A
PC graphics card has its own memory and handles many more draw calls.

Add a target makes your own (for a headset or an older phone), starting from
the picked one's numbers. Every change to the targets is one undo step, and
the targets and the picked one are saved with the scene (section `budgets`,
`budgets.json`). A scene without them opens with the three starting targets
and Phone picked.

## Advice

Each light that is Over gets a box: how far over, then the three biggest
causes, each with one thing TerraForge can do about it today
(`tf_budget::advice`):

- a model with slow detail levels: switch it to Far scenery in Scene mode,
  Prepare models; one already on Far scenery: spread fewer copies;
- plants: paint them thinner with Paint plants;
- the ground: the game engine's own terrain setting decides it (Pixel Error
  in Unity);
- draw calls: fewer kinds of model and plant in view, or models that share a
  material; fewer ground material layers;
- a big picture: what it would take at half the size.

Close lights get no box, to keep the tab calm.

## The profiler

![Where the timers sit in one frame](design/performance-budgets/where-timed.svg)

![Where the time goes, open in the Performance tab](performance-profiler.png)

Five stopwatch readings in `viewport.rs` split each frame of the 3D view:

| Part | What it covers |
|---|---|
| Tools and camera (Game step in Play mode) | camera, brushes, scatter and picking; in Play, physics, Logic and C# |
| Sending to the graphics card | ground, objects, materials, character, plants, water and models that changed |
| Drawing the 3D view | recording and handing over the draw |
| Saving pictures | pictures or a movie being saved, only while one is |
| Handles and outlines | selection, handles, markers, the strips over the view |
| Panels and everything else | the frame's whole work time from eframe minus the parts above |

- **Graphics card:** two timestamps the card writes itself at the start of the
  3D view and the end of its last pass (water, then the look), read back a
  few frames later. TerraForge asks for the card's timestamp feature when it
  has it (`performance_ui::wgpu_options`); a card without it shows "Not
  measured on this card".
- **This computer drew:** the editor's own draw calls and triangles, counted
  in `ViewportRenderer::draw_into`. They explain the editor's speed; the
  lights never use them.
- **The last 4 seconds:** work per frame, with lines at 16.7 ms (60 a second)
  and 33.3 ms (30 a second).
- **Slowest moment** in the last 10 seconds and its biggest part, so you can
  sculpt first and look afterwards.
- **Copy report** puts a plain-text summary on the clipboard for bug reports.
- **Keep drawing:** TerraForge only draws when something changes, so an idle
  scene makes no frames. Tick this to draw every frame while the tab is open.
  It uses more power.
- With Reduce motion on, the numbers change twice a second and the graph once
  a second, all at once.

The timers cost well under 0.1 ms a frame. eframe reports a frame's whole
time one frame late, so each frame is recorded when the next one ends.

## Known gaps

- The counts are estimates, not the game's own numbers. Measuring on the
  device itself (export, run a probe in Unity or Godot) is later work.
- Shadow passes and post-processing aren't counted; the budgets leave room
  for them instead.
- Placed objects are counted where they are stored, not where Play or the
  Timeline has moved them.
- Every Library model counts as one material.
