# Design: performance budgets and profiling
Date: 2026-12-19. Mode: standard. Size: full. Issue #54, plus a profiler the owner asked for alongside it. Status: waiting for the owner's yes. Nothing is built.

![Mockup: the light in the bottom bar, its hover card, and the Performance tab with the profiler open](performance-budgets/mockup.svg)

## 1 Intent
Show, while you edit, whether the scene would run on the devices you are making the game for, and say in plain words what to change when it won't. Alongside it, show where TerraForge itself spends each frame, so a slow brush stroke or a slow scene can be traced to its cause.

These are two different questions, and the design keeps them apart on purpose:
- **Budgets** answer "will the game fit on a phone, a Steam Deck or a PC?" They use **counts** (triangles, draw calls, texture memory, plants), because a count is the same on every device. A triangle in view on your PC is a triangle in view on the phone.
- **The profiler** answers "why is TerraForge slow on this computer right now?" It uses **times**, because only times show where the work goes. Times don't travel: 14 ms on your PC says nothing about a phone. So the profiler never feeds the lights.

Success: open a forest scene, pick Phone, see "Triangles: Over" in the bottom bar, read "Pine tree: 180 copies in view, 1,800 triangles each. Make detail levels for it in the Library", do that, and watch the light turn amber or green. Then sculpt a 4097 terrain, open the profiler, and see that the slowest moment was "sending the ground to the graphics card".

## 2 Goals, non-goals, anti-goals
Goals (the "Done when" list of #54, plus profiling):
- Three ready-made targets (Phone, Steam Deck, PC) with editable budgets, and your own targets ("Add a target").
- Live counts and a traffic light for each, in the bottom bar and in a Performance tab.
- Plain advice for every red light, naming the biggest causes and what to change.
- Budgets saved with the scene.
- A profiler: time per part of the frame, a 4-second graph, the slowest recent moment, and the graphics card's own time where the card can measure it.
- A guided tutorial, "Check your scene fits a phone", every step undoable.
- docs/PERFORMANCE.md (new), CHANGELOG.md and the Glossary updated.

Non-goals (this round):
- Running the game on a real phone or Steam Deck and reading its frame rate. TerraForge doesn't build the game; Unity or Godot does. Section 4, approach C, keeps this for later.
- Shadow passes, post-processing and screen resolution in the counts. The budgets leave room for them instead (section 5.3).
- Changing anything automatically. Advice says what to do; you do it, and it goes in the undo list like any edit.
- A detailed graphics-card breakdown per object or per shader.

Anti-goals (worse even if it works):
- A light that is red for no reason the advice can fix. If the advice is followed, the light must move.
- A profiler that slows TerraForge down. Timers cost well under 0.1 ms a frame; counting runs four times a second, not every frame.
- Anything that moves or blinks while Reduce motion is on.
- A pop-up when a light goes red. The light changes colour and word; nothing interrupts.
- Colour alone. Every light has a word: Fine, Close, Over.

## 3 Constraints
From reading the code on 2026-12-19 (main at 0b1762b):
- **No profiling exists today.** Nothing in `crates/` or `apps/` measures frame time, draw calls or triangles drawn.
- **Code rule:** only `apps/terraforge` knows about windows and UI; new logic goes in a `crates/tf_*` crate that tests headless (docs/DESIGN.md section 4).
- **One frame of the 3D view** is built in `apps/terraforge/src/viewport.rs:18-196`: input and tools (`:31-58`), uploads to the graphics card (`:81-151`), the draw (`renderer.render`, `:166`), saved pictures (`:168`, `:174`), then handles and overlays (`:173-187`). Panels and the Inspector are drawn elsewhere by egui.
- **The draw** is `ViewportRenderer::draw_into` (`crates/tf_render/src/lib.rs:1236-1388`). Terrain chunks are already culled against the camera (`frustum.rs`, `lib.rs:1305-1313`). Placed objects and plants are drawn as instanced ranges, one draw call per kind and material, with no culling per copy (`lib.rs:1327-1353`). `plant_count` already exists (`lib.rs:427`).
- **The editor draws more than a game would.** It draws every copy of every object, at full detail, every frame. A game engine culls copies outside the view and uses detail levels. So counting what the editor draws would overstate the game's cost (section 4).
- **Detail levels** are made per Library model for export (`crates/tf_assets/src/lod.rs:85-92`): each level keeps a share of the triangles and is used until the model is smaller than a share of the screen height, Unity's own rule. The Glossary already has "Detail levels (LOD)".
- **The graphics card can time itself** only if the device was created with wgpu's `TIMESTAMP_QUERY` feature. eframe creates the device (`apps/terraforge/src/main.rs:66`, `NativeOptions` with default wgpu settings), so this needs a small change there. Not every card supports it, so it must be optional.
- **egui only redraws when something changes.** An idle editor makes no frames, so "frames per second" means nothing when idle. eframe reports each frame's CPU time (`Frame::info().cpu_usage`) and egui reports the time between frames.
- **Theme:** warning #E0B96A, error #E07A7A; green comes from `ui_kit`'s Amount colour (docs/UI-RULES.md). Reduce motion is on by default.
- **Free shortcut:** Ctrl+Shift+P (checked against `help/keys.rs` and the open PRs).
- **Work running at the same time** (another agent): PR 88 (game UI), 89, 91, 92 and 93 (engine guide and theme file) are open; 85 and 87 are merged. See section 6 for how this work stays out of their way.

## 4 Approaches
The big choice is **what the counts measure**.

A. **Count what a game camera here would draw.** For each target, count the copies whose bounds the camera sees, use the detail level the game would pick at that distance, count draw calls as one per kind and material in view (how Unity and Godot batch instanced copies), and estimate texture memory as the game stores it (compressed, with smaller copies for distance). Gains: the numbers mean something for the real game, and following the advice moves the light. Costs: a counting pass over every copy, run four times a second; the numbers are estimates and say "about".

B. **Count exactly what TerraForge's renderer draws.** Gains: exact, and the least code (a counter in `draw_into`). Costs: it counts every copy at full detail even when it's behind you, so a forest goes red at once, and making detail levels changes nothing, because the editor doesn't use them. The advice would be wrong.

C. **Measure on the device.** Export, run a small probe in Unity or Godot on the phone, read real frame times back. Gains: the true answer. Costs: needs a build, a device and a cable; nothing shows while editing, which is the point of #54. Worth doing later, on top of A.

Recommended: **A**, because it is the only one that is both live while editing and honest about the game. B's exact counts are still kept, for the profiler, where they describe this computer's work (section 5.6).

The second choice is **where it shows**.

P1. **A light in the bottom bar, and a Performance tab at the top of the right column**, the same region as the Glossary and What's new. Gains: visible in every mode while you work, one click to the details, and it touches almost none of the files the other agent is changing (section 6). Cost: budget numbers are edited in that tab, not the Inspector (see 5.8 for why).

P2. **A "Check performance" tool in Scene mode**, with its own Inspector. Gains: follows UI rule 1 to the letter. Costs: you must leave Terrain or Paint mode to see it, which is when you need it most; and adding a tool changes the `Tool` list in `app.rs`, `layout.rs`, `terrain_tools.rs` and `viewport.rs`, files the open PRs are changing.

Recommended: **P1**.

## 5 Decided
5.1 **Approach A for counts, P1 for where they show.** (Builder's recommendation, waiting for the owner's yes)

5.2 **The `tf_budget` crate.** No window, UI or GPU code; tested headless. (Builder's call)
- `Target { name, triangles, draw_calls, texture_mb, plants }` and `Budgets { targets: Vec<Target>, picked: Vec<usize> }`, serde, saved with the scene.
- `Counts`: the four numbers, each with a list of `Source { what: String, amount: u64, kind: SourceKind }` (a model, a plant kind, the ground, water, a texture), so advice can name causes.
- `count(view, scene) -> Counts`: takes the camera (view matrix, field of view, picture height) and plain scene data the app hands over: ground chunks in view with their triangle counts, each model kind's copies (position, size, triangles, materials, detail levels), plant kinds and copies, water bodies, the character, and every texture's size in pixels. The frustum test is copied into tf_budget as a small pure function (tf_render's `frustum.rs` pulls in wgpu).
- `Light::of(count, budget)`: **Fine** under 75%, **Close** from 75% to 100%, **Over** above 100%. 75% leaves room because the counts are estimates and a game adds a UI and effects on top.
- `advice(counts, target) -> Vec<Advice>`: for each light that is Over, the three biggest sources and one plain action each (5.5).
- `Profiler`: a ring of the last 240 frames, each with named parts in milliseconds; averages over the last second; the slowest frame in the last 10 seconds and its biggest part; a plain-text report. Time is passed in, so tests don't need a clock.

5.3 **Starting budgets.** These are rules of thumb for a game running at 30 to 60 frames a second at the device's usual resolution, not measurements, and every number can be changed. Each leaves room for shadows, a game UI and effects. (Builder's call; the owner may want different numbers)

| Target | Triangles in view | Draw calls in view | Texture memory | Plants in view |
|---|---|---|---|---|
| Phone (a mid-range phone from the last few years) | 300,000 | 150 | 256 MB | 3,000 |
| Steam Deck | 1,500,000 | 1,500 | 2 GB | 20,000 |
| PC (a mid-range gaming PC at 1080p) | 5,000,000 | 4,000 | 3 GB | 100,000 |

Why these shapes: phones are limited most by draw calls and memory, because their processors and shared memory are small and the system closes apps that use too much. The Steam Deck has a laptop-class graphics chip and shares 16 GB between game and system. A PC graphics card has its own memory and handles many more draw calls.

5.4 **How each count is worked out** (approach A). (Builder's call)
- **Triangles in view:** ground chunks the camera sees, at the detail tf_render already picks; for each model copy whose bounding sphere is in view, the triangles of the detail level the game would use at that distance (full detail if the model has no levels); plants the same way; water surfaces; the character. Rain and snow are left out, since a game draws them its own way.
- **Draw calls in view:** one per model kind and material with at least one copy in view; one per plant kind in view; one per ground chunk in view, times one plus the number of ground material layers; one per water body in view; one per character material; one for the sky.
- **Texture memory (whole scene, not just the view):** every picture the scene uses, at 1 byte per pixel plus a third for the smaller copies (mipmaps). 1 byte per pixel is how Unity and Godot store textures by default once compressed (BC7 on PC and Steam Deck, ASTC on phones). Shown as "about". Whole scene, because a game loads a scene's textures whether or not they are in view.
- **Plants in view:** plant copies whose bounds the camera sees.
- The camera is the editor camera, or the Timeline's shot camera while a shot plays, or the player's camera in Play mode.
- Counting runs at most four times a second, and only while the light or the Performance tab is shown. A scene with 200,000 copies takes about 1 to 2 ms to count, so this is under 1% of the time.

5.5 **Advice.** Each Over light gets a box naming the amount over and up to three causes, biggest first, each with one action that exists in TerraForge today. (Builder's call)
- Triangles, a model with no detail levels: "Pine tree: 180 copies in view, 1,800 triangles each (324,000). Make detail levels for it in the Library."
- Triangles or plants, many copies: "Grass: 2,400 in view. Spread it thinner in Paint and Scatter."
- Draw calls: "38 kinds of object are in view, with 2 materials each. Fewer kinds, or sharing one material, needs fewer draw calls."
- Texture memory: "Rock wall colour is 4096 by 4096 pixels (about 21 MB). At 2048 it would be about 5 MB."
- The ground, when it is the biggest cause: "The ground is 180,000 triangles here. In the game, the engine's own terrain detail setting decides this (in Unity, Pixel Error on the terrain)."

Close lights get no box, only their word and bar, to keep the tab calm.

5.6 **The profiler: where the timers sit.** (Builder's call)

![Where the timers sit in one frame, and where the budget counts come from](performance-budgets/where-timed.svg)

- Five stopwatch readings in `viewport.rs` split the 3D view's frame into: **Tools and camera** (or **Game step** in Play mode), **Sending to the graphics card** (with sub-parts: ground, objects, materials, character, plants, water), **Drawing the 3D view** (recording and submitting), **Saving pictures** (only while a picture or movie is being saved), and **Handles and outlines**.
- **Panels and everything else** is the frame's CPU time from eframe minus the parts above. Measuring it this way means `app.rs`'s frame function needs no timers.
- **Graphics card time:** two timestamps the card writes itself, at the start of the 3D view pass and the end of the last pass (water, then look), read back two frames later. If the card can't time itself, the row says "Not measured on this card" instead of a number.
- **Whole frame:** egui's time between frames. While nothing changes, egui doesn't redraw, so a "Keep drawing" tick box (off by default, and only while the tab is open) makes it redraw continuously to see the cost of an idle scene. Its hover card says it uses more power.
- **This computer's draw counts** (approach B's exact numbers) are shown at the bottom of the profiler as "This computer drew 412 draw calls and 2.1 million triangles", from a counter added to `draw_into`. They explain the editor's own speed; the budgets never use them.
- Shown: the last second's average as one bar split into coloured parts with words and milliseconds; a 4-second graph with lines at 16.7 ms (60 a second) and 33.3 ms (30 a second); "Slowest moment, 3 seconds ago: 38 ms. Most of it was sending the ground (31 ms)."; and **Copy report**, which puts a plain-text summary on the clipboard for bug reports.
- Reduce motion: numbers update twice a second and the graph is redrawn as a whole once a second, never scrolling.
- Timers run every frame (well under 0.1 ms); the display is only built while the section is open.

5.7 **The bottom bar.** One small light goes in the bottom bar's right-hand group, just left of Notices: a coloured dot, "Phone: 1 over" (or "Phone: fine"), and this computer's frame time in small grey text. It shows the strictest picked target. Its hover card lists the four lights. A click opens the Performance tab. A "Show the light in the bottom bar" tick box (on by default, saved in Settings) hides it. (Builder's call)

**Why the bottom bar, and why so small:** #54 asks for the counts "while editing", and the bottom bar is the one place on screen in every mode. PR 88 and PR 87 (merged) also change `layout.rs`, and the earlier read of the issues warned that the bottom bar is shared. So the change to `status_bar` is **one line**, a call to `self.performance_light(ui)` placed in the right-to-left group before Notices. Everything it draws lives in a new file, `apps/terraforge/src/performance_ui.rs`. No open PR changes `status_bar` (checked on 2026-12-19), so the line should merge cleanly.

5.8 **The Performance tab.** A fourth tab in the help region, beside Guide, Glossary and What's new, opened from Help > Performance, Ctrl+Shift+P, or the bottom-bar light, and closed like the Glossary. At the top: "Will this view fit on" with a button per target, then the four lights with bars and their numbers, then the advice box. Below, two closed sections in the Inspector style (`ui_kit::Sections`): **Where the time goes (this computer)** (Kind Play, teal: timing) and **Change the budgets** (Kind Amount, green: counts), each with a summary that changes with its contents. (Builder's call)

**The one departure from the UI rules, and why:** budget numbers are edited in the Change the budgets section of this tab, not in the Inspector (UI rule 1). The Inspector belongs to the mode you are working in, and budgets belong to no mode. Putting the numbers next to the lights means you see the light move as you change a number. The tab already uses the Inspector's section style, so it looks and works the same.

5.9 **Saving and undo.** (Builder's call)
- A new scene section, key `budgets`, file `budgets.json`, added the way docs/PROJECT-FILES.md says. A scene without it opens with the three starting targets, Phone picked.
- Every change is one undo step with a plain History line: "Set the Phone triangle budget to 400,000", "Add the target Quest 3", "Pick Steam Deck".
- Settings (not the scene) keep only "Show the light in the bottom bar". The profiler saves nothing.

5.10 **The guide "Check your scene fits a phone".** Five steps, each undoable: open Performance; pick Phone; read the lights; follow one piece of advice (for example, make detail levels for the biggest model) and watch its light change; change one budget and undo it. (Builder's call)

5.11 **Glossary words:** Draw call, Frame time, Performance budget, Profiler, Texture memory. "Triangle" and "Detail levels (LOD)" are linked from the hover cards. New shortcut row: Ctrl+Shift+P, Performance. (Builder's call)

5.12 **Done tests** (headless): the three lights at 74%, 75%, 100% and 101%; copies outside the view aren't counted; the detail level chosen matches lod.rs's screen-share rule at several distances; making detail levels for a model lowers its triangle count; draw calls count one per kind and material in view; texture memory for a 4096 picture is about 21 MB; advice names the three biggest sources in order and says nothing for Close lights; budgets save, load, and an old scene opens with the starting targets; every budget change undoes and redoes; the profiler's averages, slowest moment and report from made-up times; `draw_into`'s counter matches a hand count for a small scene. Graphics card timing and real frame rates can't be checked here and will be reported as not checked. (Builder's call)

5.13 **Docs:** new docs/PERFORMANCE.md (what the lights mean, how counts are worked out, the starting budgets and why, the profiler's parts); docs/DESIGN.md roadmap line; CHANGELOG.md; a decisions-log entry. (Builder's call)

## 6 Staying out of the other agent's way
Files this work changes, and the open PRs that also change them (checked on 2026-12-19):

| File | This work | Open PRs that change it | Clash risk |
|---|---|---|---|
| `crates/tf_budget/` (new) | all the logic | none | none |
| `crates/tf_render/src/lib.rs` | draw counter, timestamp writes | none | none |
| `apps/terraforge/src/performance_ui.rs` (new) | the light, the tab, the profiler display | none | none |
| `apps/terraforge/src/viewport.rs` | five timer readings | none | none |
| `apps/terraforge/src/help/mod.rs` | one tab, one open function | none | none |
| `apps/terraforge/src/settings.rs` | one setting | none | none |
| `apps/terraforge/src/layout.rs` | four one-line additions: the bottom-bar light, Help > Performance, the tab's panel, and "a help tab is open" | 88, 92, 93, in other places | small |
| `apps/terraforge/src/mode_panels.rs` | one line, "a help tab is open" | 88 | small |
| `apps/terraforge/src/main.rs` | ask for timestamps when the card has them | 88 (adds a module line elsewhere) | small |
| `apps/terraforge/src/app.rs` | one field and its start value | 88, 92, 93 | small |
| `project/sections.rs`, `history.rs`, `guide.rs`, `help/glossary.rs`, `help/keys.rs`, CHANGELOG.md | added entries | 88 | small, lines added near each other |

Nothing here touches play.rs, game_ui, theme.rs, release notes or the engine guide.

## 7 Left to the builder
- Names of types, functions and the exact colours of the profiler's parts (theme colours only).
- How the app gathers each model kind's copies, sizes and detail levels for `count`, whether from tf_scatter directly or a small adapter.
- Whether advice rows get a "Select them" button, if selecting every copy of a kind already exists; otherwise text only.
- The exact eframe and wgpu calls for asking for `TIMESTAMP_QUERY` only when the card has it.
- What eframe's `cpu_usage` covers; if it leaves out egui's drawing, the "Panels and everything else" row says so in its hover card.

Known gaps, not fixed this round: counts are estimates, not the game's real numbers (approach C later); shadows and post-processing aren't counted; the profiler measures TerraForge, not the exported game.

## 8 Builder check
1. Does the editor draw what a game would? No: it draws every copy at full detail. Answered by approach A (section 4).
2. Can following the advice move the light? Yes: detail levels and copy counts both change the count (5.4, 5.5).
3. Can the graphics card always be timed? No: only with `TIMESTAMP_QUERY`; the row says "Not measured on this card" otherwise (5.6).
4. Does an idle editor make frames to time? No: egui redraws only on change; "Keep drawing" covers it (5.6).
5. Does the bottom-bar change clash with open PRs? One line in a function no open PR changes (5.7, section 6).
6. Numbers for "done"? Listed in 5.12; frame rates on a real card reported as not checked.
