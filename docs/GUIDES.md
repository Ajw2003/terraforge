# Guides: step-by-step help built into TerraForge

Every job people do in TerraForge has a short guide in the Guide panel, at
the top of the right column. The code is `apps/terraforge/src/guide.rs` and
the `guide/` folder next to it. The design is
`docs/design/2026-12-19-guided-tutorials-design.md` (issue #67).

## What a user sees

- **Help > Guides** lists every guide in closed sections, one open at a
  time, grouped by what you make: Build a world; Models, textures and
  materials; Characters and animation; Play and game rules; Looks, effects,
  sound and pictures; Files and game engines.
- **Help > What do you want to make?** offers five paths. The first time
  TerraForge opens on a computer (no saved settings yet), it shows by itself.
  A path runs short guides one after another; when one finishes, the next
  starts and the bottom bar says so. "Just look around for now" closes it.
- **A running guide** shows its steps as Done, Done, seen, Now and Next.
  The current step shows what to do and a line that says what TerraForge
  looks for: "TerraForge ticks this when the lakes and rivers change."
- **Steps tick by themselves.** When TerraForge sees a step done, it marks
  it "Done, seen" and opens the next one. Back goes to the step before and
  waits for Next step there, so a step doesn't tick again straight away.
  Next step is always there, for steps TerraForge can't see and to skip.
- **Show me where** goes to the mode and tool the current step uses. It
  never does the step.
- **Open the practice scene**, on guides that have one, starts a new scene
  made ready for the guide. Unsaved changes to the open scene go to its
  autosave first, as File > New scene does.
- In **Characters and Rigging**, the Rigging steps keep the Guide tab, and a
  running guide keeps one line with its current step above them.
- The guide, its step and its path are saved in the "Where you left off"
  note.
- Settings > Guides > One at a time still hides the Next steps.
- In a window narrower than 1760 points the top bar shortens the long tab
  names ("Paint and Scatter" to "Paint"); the guide's words follow, so they
  always name what is on screen. Write the full names in `guide/list.rs`.

## The guides

| Group | Guide | Practice scene |
|---|---|---|
| Build a world | Make a new terrain | |
| | Paint the ground with textures | Hills |
| | Bring in a heightmap | A sample heightmap file |
| | Add a lake and a river | Hills with a dry valley |
| | Set the sky and weather | Hills |
| | Plant a forest | Hills |
| | Fill a world with biomes | Hills with a dry valley |
| | Copy part of the world | Hills |
| Models, textures and materials | Make a game prop | |
| | Get your own model game-ready | |
| | Paint a texture on a model | A cube |
| | Make a texture from boxes | |
| | Make a material | |
| Characters and animation | Rig and animate a character | |
| | Make a short shot | Hills |
| Play and game rules | Walk around your world | Hills |
| | Make things fall and roll | Hills |
| | Make a coin that adds to a score | Hills |
| | Write a rule in C# | Hills |
| | Make a main menu and a HUD | Hills |
| Looks, effects, sound and pictures | Give the scene a painted look | Hills |
| | Make an effect | |
| | Add sound to a scene | Hills |
| | Make a sound | |
| | Render icons and store pictures | |
| Files and game engines | Save, open and get work back | |
| | Send your scene to a game engine | Hills |
| | Check your scene fits a phone | |

The paths (`guide/paths.rs`): A world to walk around, A small game, Models
for a game, A character that moves, Pictures and video.

## Writing a guide

A guide is a `GuideDef` in `guide/list.rs`, added to `ALL`.

- **One job, 3 to 6 steps**, named for what you make ("Plant a forest"),
  not for a tab. A step's `how` is 45 words at most. Use the names on
  screen exactly, in the order you meet them, and say when something can be
  undone. Tests check the lengths.
- **Every step has a `sign`**, the one thing TerraForge can see when it is
  done:
  - `Sign::Mode(Mode::Terrain)`: the mode is open.
  - `Sign::Tool(Tool::Lake)`: the tool is picked.
  - `Sign::Change(Part::Water, "Added Lake")`: a History step made since
    the step began touched that part, and its line contains those words
    (any line when empty). Every change already makes a History line, so
    this needs no new code in the feature.
  - `Sign::Said("Saved the terrain to")`: the bottom bar changed to a line
    that starts with those words. For exports and saves, which have no
    History line.
  - `Sign::Playing`: Play mode runs.
  - `Sign::When("ripples are on the water", |a| ...)`: anything else; the
    words finish "TerraForge ticks this when ...".
  - `Sign::You`: TerraForge can't see it; the user presses Next step. At
    most two of these per guide (a test checks).
- **`place`** says where the step happens, for Show me where: `at(mode)` or
  `with(mode, tool)`. A tool step must name a tool of that mode (tested).
  Model mode's Inspector shows Add a shape only with Look around picked, so
  steps that add shapes use `with(Mode::Model, Tool::Look)`.
- **`practice`**: a `Practice` in `guide/practice.rs`, or `None`. Practice
  scenes are made by code, never shipped as files, so they always open in
  the current version.

### The tests

- `guide/tests.rs`: lengths, unique ids, places, at most two `Sign::You`
  steps, paths name real guides, an old "where you left off" note still
  loads, and **every mode and every tool is in a guide** (by a step's place
  or sign, or by its name in a step's words). A new mode or tool fails this
  until it has a guide, or a line in `WAITING` with its issue number.
- `guide/runthrough.rs`: **every guide done end to end** by the app tester
  (docs/TESTING.md), in a folder of its own. Each step lists the buttons it
  tells you to press, by their names on screen; the test presses exactly
  those and checks the step ticked. A renamed button or a sign that no
  longer fires fails with the step, what is on screen and what the bottom
  bar said. It also checks Help > Guides starts a guide and a path goes on
  to its next guide. Run one guide with
  `GUIDE=lake_and_river cargo test -p terraforge every_guide_runs_through`.
  A new guide needs a run-through (tested).

What the run-throughs do without a window: a click or drag in the 3D view
or on a box canvas is done through the same functions the view calls
(`stroke_frame`, `preview_lake`, `scatter_dab`, `place_paste`,
`graph.connect`). A few steps need the graphics card, the .NET SDK or a
file you pick, so the run-through presses Next step past them and doesn't
check their sign: testing ripples (the water's outline is made by the 3D
view), painting on a model, changing a texture box's setting, lifting a
model with Move, editing a C# script and playing it, changing a look's
sliders, changing an emitter, adding a sound file (for a placed sound and
for a Sound track) and rendering a movie.

### When a feature lands

The terrain graph (#48), performance budgets (#54) and Drop Motion in the
Logic graph are being built in their own branches. Each adds its guide here
when it lands, in the same form; the coverage test asks for it as soon as
the feature adds a mode or a tool. The Menus and HUD guide keeps the words
its author wrote, with signs and a run-through added, and is part of the
"A small game" path.

## Where it doesn't reach

The Unity companion has its own tutorials, in its window and
`unity/com.terraforge.companion/Documentation~/Tutorials.md`. "Send your
scene to a game engine" ends by handing over to them. The engine guide
(`docs/engine/`) is for changing TerraForge's code; the Logic and C# guides
point to it here rather than in the app.
