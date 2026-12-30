# Decisions log

Choices made while building Terra Forge and while writing its specs, newest first. Each entry says who decided and why, so later work can follow or undo it on purpose. Entries marked "Documentation agent proposal - needs the user's approval" are not approved yet.

## 2026-12-30 - An MCP connector for AI agents

The owner asked for an MCP connector so an AI agent can work in Terra Forge, and picked from the plan (docs/design/2026-12-30-mcp-connector-design.md): both ways in (with no window first, then live in the open editor), the agent's save keeps a `.before-ai.tfscene` backup, and a press any button tool. Hand-written JSON-RPC over stdio with serde_json, no MCP library: the protocol needs four methods, and a library would add dependencies for a few dozen lines.

## 2026-12-20 - Your own methods, enums and structs in Logic

- Mode: built by Claude
- Decided by: the owner said "Build it as drawn" to slice 4's design (methods, enums and structs in one PR). Choices made by Claude:
  - A Method box starts the method's chain, as a When box does, so methods need no new idea on the canvas; Return and Call are boxes, and Call's Result is a pin.
  - Methods, enums and structs belong to one behaviour, as nested types and methods of its C# class, and are listed in the Inspector like Fields.
  - A method that gives something back must Return on every path, Break can't be used inside a Switch, and a struct can't hold itself, each because C# refuses the same.
  - Calls stop at 200 deep with `StackOverflowException`, so a method calling itself forever stops play at once instead of freezing the editor.
  - An enum or struct can be deleted only when nothing uses it.
- Why: these are the last of C#'s building blocks the owner asked for, and they behave as in C# so nothing has to be unlearnt.

## 2026-12-20 - Unity's library in Logic

- Mode: built by Claude
- Decided by: the owner said "Start slice 3" to Unity's library (Mathf, string methods, Vector2, Color, Debug.Log), slice 3 of the approved Logic types design. Choices made by Claude:
  - Unity's names and answers wherever Unity has them: Mathf's rounding takes a half to the even number, `==` on Vector2 and Color is Unity's near match, and their text is Unity's ToString. The C# library gets copies of Mathf, Vector2, Color and Debug so the graph's C# runs the same.
  - Vector2 and Color use Unity's member names; Position keeps the capitals it already has, since the owner chose to keep Position.
  - Quaternion, the Things boxes, a thing's colour, Random.Range for ints and Time.deltaTime wait for a slice that changes the play world, so no box promises what play can't do.
- Why: so the boxes a Unity learner reaches for most behave exactly as they will in Unity.

## 2026-12-20 - Lists, arrays and loops in Logic

- Mode: built by Claude
- Decided by: slice 2 of the owner's request for all of C#'s building blocks in Logic (the entry below), built after the owner approved building slices 1 and 2 with `Position` and `Thing` kept. Choices made by Claude:
  - A variable's type picker has a shape (one value, List or array) and a C# type, so any type can be a list without a 24-line menu.
  - Lists and arrays are shared like C# references, and For each, a number past the end and a negative array length stop play with C#'s own exception names, so the graph fails where C# fails and says what a learner will search for.
  - Else if is how Show as C# writes an If whose No goes straight to one more If, not a new box.
  - A While gets the same 10,000 a step limit as Repeat, so one that never stops can't freeze the editor.
- Why: lists, arrays and loops are core C# that the Logic graph couldn't express, and they have to behave exactly as in C# so nothing has to be unlearnt.

## 2026-12-20 - C# types, fields and local variables in Logic

- Mode: built by Claude
- Decided by: the owner asked that Logic's variables have C# types under their C# names, that lists, arrays and all of C#'s and Unity's building blocks exist as boxes, that "a variable is not just a number, it is a temporary value declared inside a function that exists only there", that Logic never goes against normal C#, and that the box list's groups fold, can be searched and have a hover note on every box saying what it does and where to use it. The owner approved the design (docs/design/2026-12-20-logic-types-design.md) and chose to keep `Position` and `Thing` as the C# names of Terra Forge's own types rather than Unity's `Vector3` and `GameObject`. Choices made by Claude:
  - Built in slices: this one is types, fields, locals, constants, casts and the box list; lists, arrays and more loops are slice 2; Unity's library (Mathf, Quaternion, Color, Vector2) slice 3; your own methods slice 4.
  - Today's named variables already behaved like fields (lasting while playing, one set per copy), so they became `public float` fields, and naming an undeclared variable on Set variable or Change variable declares one, so old scenes and quick scores keep working and C# still gets its declaration.
  - Scope is checked the way the C# compiler does it, and C#'s conversion, division and comparison rules replace Logic's own: an int divided by 0 pauses play, a float divided by 0 is Infinity (it was 0), floats compare exactly (they were within 0.0001). Where a link C# would refuse is made anyway, play turns the value into the right type so the game still runs, and Things to fix says which cast C# needs.
  - Group names, box titles and the open-at-start groups stay as they were (When and Do open, "Decide and wait"), and Things, positions and time stay in Values, because the guided tutorials (PR 99) and the Show me walkthroughs click them by name. For the same reason a group's box count is in its hover note, not its title, and each box's C# is in its hover note rather than beside its name.
  - A field's Show in Inspector tick from the design was left out: graph fields are per behaviour, not per copy, so it would have promised more than it did. Fields have Public and Constant.
  - Screens match names ignoring case, spaces and punctuation, so a HUD bound to "high score" finds `highScore`, and they read a C# script's public number and bool fields as well as `Vars`.
- Why: so the Logic graph teaches the same C# a Unity user writes, and so nothing learnt in the graph has to be unlearnt in code.

## 2026-12-20 - Groups in the In the scene list

- Mode: approved design, built by Claude
- Decided by: the owner asked for "a way to organize the scene hierarchy and group together objects", approved the design, and chose "click in 3d view selects just one, shift click selects the group". Design: docs/design/2026-12-20-scene-groups-design.md. Choices made by Claude:
  - A group is a folder that picks together, not a parent that things move with. Physics, Play, the Logic graph, the Timeline, painting and the handles all read world places, and a ball pushed by physics would fight a moving parent in Play; a folder changes none of that and old scenes open unchanged. Moving, turning and resizing together come from the handles that already move several picked things.
  - Groups hold models, placed objects and placed sounds, not the character (one per scene, with its bones under it) or the ground.
  - Groups live in ModelDoc, so every change is one History line and undo brings membership back with deleted things. Opening and shutting a group is kept apart (saved, not a History line).
  - Exports keep groups as parent nodes (model .fbx and .glb; whole-scene .glb inside Objects), placed at the middle of their models in model exports and at the origin in the whole-scene file, so every object keeps its world place. Godot, Unreal and USD stay flat for now.
- Why: tidy a scene with many objects and move sets of them together, without changing how anything moves.

## 2026-12-19 - Guided tutorials for everything built so far (issue #67)

- Mode: approved design, built by Claude
- Decided by: the owner asked for "everything made thus far covered with easy to use guided tutorials for doing common things one would do when making a video game or using the engine", approved the design ("Build it") with Claude's three picks: a step that ticks moves straight on, "What do you want to make?" shows on new installs only, and the per-part check is part of this work. Design: docs/design/2026-12-19-guided-tutorials-design.md. Choices made by Claude:
  - One short guide per job (3 to 6 steps), built on the existing Guide panel rather than a new window, so nothing pops up over the work.
  - Steps tick from a short list of signs: mode, tool, a History change of a part with words in its line, a bottom bar line, Play, or a check. History already records every change, so features need no new hooks; exports and saves are seen by their bottom bar line.
  - Back holds the step until Next step, so a step whose sign still shows doesn't tick again at once.
  - Practice scenes are made by code, not shipped files, and go through File > New scene's autosave first.
  - The buttons each step presses live in the run-through test, not the guide, so the app carries no test data. The run-throughs run in a child test program in a temporary folder, as the app tester's sessions do, because exports go next to where TerraForge runs.
  - A step a test can't do without a window is done through the function the 3D view calls; five functions became `pub(crate)` and `scatter_dab` was split out of `scatter_input` for this. Steps that need the graphics card, .NET or a picked file are pressed past and listed in docs/GUIDES.md.
  - No Glossary words added: guide, path and practice scene are plain words, and each Glossary word must also go in the Unity companion's Glossary.
  - The Unity scene hand-off points to the companion's own Start here page, because no TerraForge export writes the scene.json its Import a scene page reads (docs/design/2026-12-19-guided-tutorials-audit.md).
  - The Menus and HUD guide (pull request 88) keeps the words its author wrote; it got signs, a run-through and a place in "A small game".
- Why: let anyone make a whole game world in TerraForge from inside the app, without hunting for buttons or out-of-date tutorials.
## 2026-12-19 - Rider and RustRover set-up for the engine guide

- Mode: built by Claude
- Decided by: the owner uses JetBrains Rider more than VS Code and asked that the debugging set-up "needs to work there too". Choices made by Claude:
  - JetBrains says Rust is not supported in Rider (support article, November 2026), and Rider can't debug a native program it didn't build. So the Rust side uses RustRover, JetBrains' Rust IDE (free for non-commercial use), and Rider gets the C# side and cargo commands.
  - Shared run configurations in `.run/`, which both IDEs read: Cargo ones for debugging in RustRover, terminal ones (`cargo ...`) that also run in Rider. The checks are three configurations rather than one, because one line that chains them doesn't run in Windows PowerShell.
  - `TerraForge.sln` at the top of the repository with a project for `scripting/TerraForge.Scripting`, kept the same as the project Play mode writes by a test, so Rider opens the C# side with code help.
  - Debugging a C# script while it plays is left for later: TerraForge stops a script that takes more than two seconds in a step, so a paused one would be stopped.
- Why: the owner works in Rider.

## 2026-12-19 - The engine guide: changing TerraForge without knowing Rust

- Mode: approved design, built by Claude
- Decided by: the owner asked for every part of TerraForge (the interface, physics and logic) to be easy to read and change themselves, knowing C# and not Rust; "in rust is fine as long as there is an explanation for everything and an easy way to compare it to say c# or python", and left the approach to Claude ("whatever fits that goal best"). Design: docs/design/2026-12-19-engine-guide-design.md. Choices made by Claude:
  - The engine stays in Rust; nothing moves to C#. Logic split across two languages and two programs is harder to debug alone, and moving only the game rules would leave the interface and physics out.
  - A guide in docs/engine/ with C# and Python beside the Rust, rather than comments in the code or an in-app code viewer. The viewer can come later on top of the guide.
  - VS Code with rust-analyzer and CodeLLDB is the set-up the guide assumes, because it debugs Rust the way Visual Studio debugs C# on Windows, Mac and Linux, for free.
  - A test (crates/tf_core/tests/engine_guide.rs) fails when the guide names a file or a name that has moved, so the guide can't quietly go out of date.
  - An `optimised-debug` build profile, so the debugger can stop on lines in a build as fast as a release. Release builds are unchanged.
  - Built in three parts: Play, physics and Logic first, then the interface (with its look moved into a file), then the rest.
  - The theme file (part 2) is JSON (`theme.json` in TerraForge's folder), because the app already reads JSON and needs no new library. It only overrides: the built-in look stays in `apps/terraforge/src/theme.rs`, and a file with every value written out changes nothing (tested). It is read again about once a second while TerraForge runs; a mistake keeps the last look that worked and names the line in Notices. Colours keep egui's own bytes, so see-through built-in colours read back exactly. The Inspector's section colours and 3D-view colours are not in it yet.
- Why: let the owner change the engine without asking for help.

## 2026-12-19 - Mac and Linux builds (issue #56)

- Mode: approved design, built by Claude
- Decided by: the owner approved the design (docs/design/2026-12-19-mac-linux-builds-design.md): one Release workflow, unsigned Apple silicon disk image for now, Linux AppImage, no in-app install guide. Choices made while building, by Claude:
  - A failed platform build no longer marks the release as a pre-release. The updater skips pre-releases, so that would hide the update from the platforms that built. The release is marked a pre-release only when all three builds fail; otherwise copies on the failed platform keep the newest release that has their file (the updater already looks past a release without its file).
  - The Mac and Linux swaps run as small shell scripts (packaging/macos/apply-update.sh, packaging/linux/apply-update.sh) that wait for TerraForge to close, so the release workflow can check the same script the app runs. The app embeds them.
  - On Linux the new AppImage keeps the old file's name, so shortcuts and launchers still work.
  - The Release workflow runs the app tester checks (checks.yml) before anything is built, as the Windows release did after pull request #69.
  - The Mac and Linux jobs don't repeat the full test run on Linux (the checks job does that); the Mac job runs it, since the checks job runs on Linux only.
  - The Mac job runs on `macos-latest` (Apple silicon), because GitHub no longer offers `macos-14`; the app is still built for macOS 12 or newer.
  - The AppImage is built with appimagetool 1.9.1 and the type 2 runtime of 2025-11-08, pinned by SHA-256. The runtime needs only fusermount, not libfuse2.
  - The ALSA sound library is not put inside the AppImage (AppImage leaves it out on purpose; every desktop Linux has it). The Linux job installs libasound2-dev and pkg-config so the sound work can build.
  - "Disk image" and "AppImage" were not added to the Glossary: no text in the app uses them, and every Glossary word has to be in the Unity companion's Glossary too.
- Why: keep updates flowing on every platform whose build works, and check what users will run.

## 2026-12-19 - Sound in scenes and the sound maker (issues 46 and 47)

- Mode: standard
- Decided by: the user approved the design ("Yes, keep building"), docs/design/2026-12-19-scene-sound-design.md
- Decision:
  - Weather sound is made by TerraForge from numbers (rain, wind, water, birds, insects), with the user's own file allowed per layer; no recordings ship with the app.
  - One fade curve everywhere: full volume within near, `(1 - t)^2` to silence at far. Unity gets it as a custom rolloff curve; Godot gets its nearest built-in model.
  - `tf_sound` has no sound card code; the app plays through cpal. Linux builds need libasound2-dev and pkg-config.
  - Movies mix their sound offline before the first frame; MP4 takes it as ffmpeg's second input, AVI and pictures get a WAV beside them.
  - The sound maker is a tenth mode tab, Sound; editor sound starts on at 70 % and fades in.
  - Builder's calls: Glossary gains five words only (it is kept to 65); FLAC is written as WAV in exports; saving over a Library sound moves the old file to `sounds/replaced/`; Godot's looping comes from its import settings, said in docs/SOUND.md.

## 2026-12-19 - Play mode, game rules, motion control and multiplayer

- Decided by: the user (Eden)
- Decision: TerraForge runs games itself. "Playing games or running game logic" is no longer a non-goal (docs/DESIGN.md section 2).
  - Play mode runs on TerraForge's own Rust runtime with Rapier physics, not an embedded engine, to stay light and look the same as editing.
  - Game rules are written as a Logic graph or in C#, with Terra Forge's plain names (`EveryStep`, `WhenSomethingEnters`) and a Coming from Unity page. C# is an optional add-on using an installed .NET 10 SDK.
  - Logic is its own mode tab, after Animate. Play starts with F5 or Ctrl+P. Third-person play is in the first Play mode release.
  - The logic suits any game: ready-made systems (score, turns, health, items, checkpoints, saved progress, cameras, multiplayer) and templates. The earlier Thrower player was replaced by a Motion control player.
  - Phones as motion controllers use the DropMotion pipeline, rewritten as open source in `tf_motion`, with three ways to connect: the computer's own Wi-Fi (Windows, Linux), the same Wi-Fi (all systems), a travel router (all systems). Each game sets up its own web address once with a guide.
  - Online play: host runs the game; direct (join codes, same network) first, Steam next.
  - Physics settings are kept per Library object (every copy shares them) and per Model-mode model, not per placed copy (the plan's choice, to keep thousands of copies simple).
- Why: the user wants the whole game pipeline inside TerraForge, free and open source, with built-in guided lessons.

## 2026-12-19 - The app tester

- Mode: unattended
- Decided by: the implementation agent, from Eden's request for a tool that tests every part in many orders
- Decision:
  - The tester drives the real app (`EditorApp`) a frame at a time with no window and finds controls through egui's accessibility tree, so new controls are tested with no extra code. Features add starting states, checks, keys and skips in `apps/terraforge/src/monkey/plan.rs`.
  - Steps are lines of text (`click Button "New clip from the pose"`), found again by kind, words and position, so saved crashes still replay as the app changes; a step whose control is gone is skipped.
  - Failures are cut down by delta debugging and must fail at the same file and line.
  - Sessions run in a child test program in a folder of its own, because exports are saved next to where the app runs, and a watchdog reports a step that never ends.
  - `cargo test` runs 20 seconds with seed 1; CI runs 4 minutes with seed 1 on pull requests and 10 minutes before a release. Fixed seeds keep checks repeatable; `cargo monkey` uses a new seed each time to look further.
  - The updater's buttons are skipped (network, installer). The 3D view needs a GPU and is left to unit tests.
- Why: the New clip from the pose crash came from a button changing a list that the panel had already read; only pressing buttons in many orders finds that kind of bug before release.

## 2026-12-18 - Merging main into shared gizmos

- Mode: unattended
- Decided by: the Manager
- Decision: bring origin/main (clip editor, interface extras, terrain chunks, Unity checks, updater) into `shared-gizmos` with one merge commit, keeping both sides' behaviour:
  - Main's behaviour wins where the two meet; the shared gizmos features sit on top of it.
  - Characters mode Pose tool: gizmo bone turns and moves go through main's pose-change path (`set_shown_pose`), so while a clip is being edited a gizmo drag keys the clip at the play head, as a bone-line drag does, with the same "Keyed the ... at ... s" History line.
  - History snapshots keep every slot from both sides.
  - Number keys and tools keep main's shortcuts and ours; the Keyboard shortcuts list gains Animate's 2 to 5 (Select, Move, Turn, Resize), G / R / S and Shift / Ctrl + click, and Ctrl + drag snapping in Model, Characters (Pose handles) and Animate; the Glossary gains "Handles".
  - Timeline keeps main's changes and `TrackKind::Pose`; every match covers both.
- Adjustment made because of these rules: main's clip editor lets you pose while a clip shows, to key it, so the shared gizmos "block bone drags while a clip is showing" rule is gone in both modes. In Characters mode the Pose tool never blocks. In Model mode a bone drag, and the picked bone's angle sliders and Reset, key the clip being edited at the play head (History line ends "(keyed at ... s)"), and change the pose as before when no clip is edited. The `CLIP_SHOWING` message and its test were replaced by tests that check the keying. The Keyboard shortcuts test now skips a tool with no number key in its mode (Sculpt ground in Model mode, decision Q3).
- Why: the Manager's merge rules; posing over a clip is how main's clip editor makes keys, so blocking it would undo main's feature.

## 2026-12-18 - Fixes after the final review

- Mode: unattended
- Decided by: the Manager
- Decision: the final review passed with non-blocking notes. Fix them before merging:
  - World-space Resize on a turned model: show only the even-resize square, so a drag never stretches along an axis the user did not drag.
  - A Pose-tool bone pick in Characters mode also sets Model mode's bone pick, so undo keeps them in step. Clicking a handle without dragging keeps the bone picked.
  - While a clip is showing, bone drags in Model mode are blocked with the same message Characters mode uses.
  - Typing in an Inspector number box makes one History line per edit, not one per keystroke.
  - Undo after bringing in a character also restores the body-type choice and the character view state.
  - The bottom-bar hint reads "Strip above the view: keep to X, Y or Z".
- Why: each is small and would surprise someone using the editor.

## 2026-12-18 - Builder choices in Steps 3 to 7

- Mode: unattended
- Decided by: the implementation agent, accepted by the Manager
- Decision: the shared gizmos build (docs/design/2026-12-18-shared-gizmos-spec.md, steps 3 to 7) chose these where the spec left it to the builder:
  - Picking anything other than the Ground row clears the ground pick.
  - Tool shelf hover says "No number key in this mode." whenever another tool in the mode has the same key (today only Sculpt ground in Model mode).
  - Mode::tool_for_key helper added for the number-key test.
  - Inspector turn rows don't jump at half a turn.
  - In Edit shape, Move, Turn and Resize clicks still pick nothing.
  - Pose tool: hovering a handle names it in the status bar; the gizmo follows the bone's joint during a drag.
  - Animate: Move changes only position, Turn only turn, Resize only size, so a picked group turns each thing in place.
  - Animate: clicks and box picks find objects where the Timeline shows them; Edit shape is ignored; picked models are left out; G, R and S switch tools only with no Ctrl, Shift or Alt.
  - Pose tracks: the "a clip wins" note stays in the status line after the drag; bones show in Animate only with Select, Move, Turn or Resize; ignored names message: "N bone names in Pose keys are not on this character, so those keys are ignored."

## 2026-12-18 - Arrow moves follow the closest point on the axis

- Mode: unattended
- Decided by: the Manager
- Decision: keep the design's closest-point-between-ray-and-axis maths for arrow moves; the spec's test value (2.000) was wrong for that maths and now asserts 200/101.
- Why: the closest point is the standard method and is what the design says; a plane method was the alternative.
- Also noted: the turn readout names world axes only, so a Local ring not lined up with the world reads "around the view".

## 2026-12-18 - Shared gizmos build spec: answers to the spec's questions Q1 to Q3

- Mode: unattended
- Decided by: the Manager
- Q1. Bone picks are undo steps: `ModelDoc.picked_bone`, kept in step with `chars.selected_bone`. Why: the design says every pick is one undo step.
- Q2. Clicking the Ground row sets `ModelDoc.picked_ground` and is an undo step like other picks. Why: same rule; the Inspector then shows Ground.
- Q3. Sculpt ground has no number key in Model mode; its hover card says "No number key in this mode." Why: giving it a new key could clash with the interface-extras work on shortcuts; leaving "Key: 2" would be wrong.

## 2026-12-18 - Shared gizmos build spec: choices the design left unstated (P1 to P14)

- Mode: unattended
- Decided by: Documentation agent proposal - accepted by the Manager (unattended, 2026-12-18)
- Decision: the build spec (docs/design/2026-12-18-shared-gizmos-spec.md) follows these, each named
  there by its number:
  - P1. Gizmo size is 90 egui points with no extra UI-scale factor, because `ui_scale` is already
    egui's zoom (`apps/terraforge/src/theme.rs:8`); multiplying again would scale twice.
  - P2. A placed object's sink changes only by the up part of a move (`sink -= dy`), so sideways
    moves keep its height above the ground.
  - P3. With any object or the character in the pick, the Turn ring is world up in both World and
    Local, and drag-anywhere Turn uses up and Resize is even, whatever the Axis strip says.
  - P4. Ctrl snapping rounds the signed distance of an arrow move, each world part of a free move,
    the angle of a turn, and each resize factor to 10 %, never below 10 %.
  - P5. The gizmo also shows in Edit shape, around the picked points, edges or faces.
  - P6. Bringing in: a face takes the slot of its first corner's colour (exact match); triangles
    left with fewer than 3 different points after merging are dropped; a file with no colours gets
    one slot "Colour 1" in the default grey.
  - P7. In Animate, the key time is fixed when the drag starts (the snapped play head), and starting
    a drag pauses playback.
  - P8. Alt+A in whole-models picks nothing of any kind, the same as Esc.
  - P9. Make an editable copy picks the new model and uses the object's full placement, slope lean
    included.
  - P10. World or Local is not saved; it starts at World.
  - P11. Sculpt ground has no number key in Model mode; its hover card says "No number key in this
    mode." (same as question Q3, answer a).
  - P12. Several files dropped at once are brought in one by one, in drop order, each its own undo
    step.
  - P13. A Pose key holds every bone of the skeleton, as a map from bone name to a local turn, plus a
    local position only for bones with no parent.
  - P14. In Animate, Esc with Select, Move, Turn or Resize picks nothing (character, objects, bone),
    as one undo step, instead of Scene's select-nothing.
- Why: the design fixes the behaviour but not these details; each pick is the smallest one that
  keeps the design's numbers, its anti-goals and existing files working.
- Options considered: P1 (a) 90 egui points, (b) 90 times `ui_scale`. P2 (a) sink follows only the
  up part, (b) keep the world height, changing sink on slopes. P7 (a) fixed time and pause,
  (b) key wherever the play head is each frame. P13 (a) every bone, (b) only the bones changed.
  The others had one plain answer in the design's spirit.
- Can be undone: yes; each is a few lines in the spec's named steps, before or after building.

## 2026-12-18: Shared gizmos, one-place scene editing, importing and posing

Design: docs/design/2026-12-18-shared-gizmos-design.md. Mode: unattended (Eden typed "unattended on"). Decided by: the Manager.

| # | Decision | Why |
|---|---|---|
| 1 | One gizmo module (`gizmo.rs`) plus a "scene thing" layer (`things.rs`) used by Model, Animate and Characters. | Eden asked for the same controls everywhere; copies per mode would drift apart. |
| 2 | Separate Move, Turn and Resize gizmos, shown for the tool in use; drag-anywhere stays when the mouse is not on a handle. | Keeps today's tools, keys (G, R, S) and Axis strip working; one gizmo at a time stays calm. |
| 3 | Gizmo size fixed at 90 screen points times UI scale; muted red, green, blue for X, Y, Z. | Readable at any distance; calm look per docs/UI-RULES.md. |
| 4 | Ctrl while dragging snaps: 0.1 m, 15 degrees, 10%. | Common editor habit; no new keys to learn. |
| 5 | World or Local space, one shared choice, World by default. | World is what Unreal and Blender start with; one choice means the same behaviour in every mode. |
| 6 | Placed objects and the character turn around up only and resize evenly; mixed picks show only what all can do. | That is what their stored data holds (yaw, one size). |
| 7 | Model mode picks models, placed objects, the character and its bones; the Models list becomes "In the scene" with Models, Objects, Character and Ground. | Eden wants to adjust the character, ground and building in one place. |
| 8 | Sculpt ground added to Model mode's Tool shelf, last, so number keys don't change. | Ground in the same place; no shortcut changes. |
| 9 | The character gets a saved place (`CharacterDoc.place`); old files load with none. | It had no place outside Timeline keys. |
| 10 | Model mode brings in .glb, .gltf, .fbx, .obj: rigged files become the character, others become editable models. | Eden asked to bring in and change existing models and characters. Scenes hold one character, so a rigged file replaces it (one undo brings it back). |
| 11 | Animate mode gets Look, Select, Move, Turn, Resize; gizmo changes key the Place track at the play head. | Same controls as Model; keying is what a change means in Animate. |
| 12 | New `TrackKind::Pose` keyed by bone name; keys store the base pose, never clip motion. | Lets posed bones animate; names survive re-import. |
| 13 | Unity export skips Pose tracks with a note; scene glTF export bakes them if it already samples per frame, else skips with a note. | Keeps exports working without guessing their formats. |
| 14 | Model-mode models are not pickable in Animate. | They are not Timeline targets yet. |
| 15 | Left for later: more than one character, textures from imported glTF in the view, editing a rigged character's shape, models on the Timeline, handles in Scene mode, patrol paths. | Each is its own sizeable piece; none blocks the asked workflow. |

## 2026-12-18: terrain chunks (docs/systems/terrain-chunks.md)

Each entry below is a **Documentation agent proposal - needs the user's
approval**. The design (docs/design/2026-12-18-terrain-chunks-design.md)
left these open or did not mention them.

1. **No CPU copy of chunk meshes.** Chunk meshes are built when they must be
   sent and then dropped; the GPU holds the only copy. Why: a full-detail
   copy of every chunk at 4097 would take about 830 MB of memory. A 65 x 65
   chunk builds quickly. (Spec 3.1, 3.2.)
2. **One vertex buffer and one index buffer per chunk, `u32` indices.** The
   design left shared index buffers open. Per-chunk buffers are simpler
   because edge chunks differ in size and skirts differ by chunk. Same-size
   re-sends reuse the buffers. (Spec 2.3.)
3. **Skirts drawn from both sides** (two windings per strip). Why: the gap a
   skirt must hide can be seen from either chunk's side, and the terrain
   pipeline culls back faces (`crates/tf_render/src/lib.rs:544`). (Spec 1.4.)
4. **Hysteresis on.** A chunk gets finer at once, and coarser only when the
   coarser step fits in 2.4 pixels (3 x 0.8). This never breaks the 3-pixel
   rule. (Spec 1.5.)
5. **`FrameSettings` gains `fov_y` and `picture_height`.** `picture_height`
   0 means "not known", which gives full detail. Each drawing path (editor
   view, movie frame, render-art picture) sets it right before sending
   chunks. (Spec 2.1, 3.7.)
6. **Hidden dirty chunks are dropped from the GPU**, not rebuilt, and are
   built again when seen. Why: no chunk is ever left on the GPU with old
   heights, so culling boxes always match. (Spec 3.1.)
7. **Ground material cover is re-sent only when paint changes**, not on
   sculpt frames. Cover depends only on paint
   (`apps/terraforge/src/material_uses.rs:233-237`). (Spec 3.7.)
8. **The Erode brush's changed area includes the reach of its drops**
   (kernel reach plus 2 cells). Used to mark chunks and store undo. Today
   the view refreshes only the circle, which can miss Erode's outer
   changes. (Spec 1.6.)
9. **`update_terrain_vertices` is kept** for single-mesh users, writing into
   chunk 0 and recomputing its box. It now takes `&mut self`. (Spec 2.3.)
10. **Undo patches store each chunk's own points only** (no shared edge
    points), so a stroke that reaches a neighbour chunk later still undoes
    exactly. (Spec 1.8.)
11. **History terrain cap counts undo and redo entries, and always keeps the
    newest step.** `Changed` gains `terrain_area`, so undoing a patch
    re-sends only its chunks. (Spec 3.8.)
12. **Ground material layers are drawn layer by layer over all visible
    chunks**, not chunk by chunk. Same picture, fewer pipeline switches.
    (Spec 2.4.)
13. **Stroke work moves into `stroke_frame`**, a method with no window
    input, so stroke and undo tests run headless. (Spec 3.4.)
14. **The LOD distance uses the chunk box with skirts included.** This only
    ever makes a chunk count as nearer, so it gets the same or more detail.
    (Spec 1.3, 1.5.)
15. **No cap on chunk rebuilds per frame.** A cap would show the wrong
    detail for a few frames; listed as a known gap instead. (Spec, Known
    gaps 4.)

## 2026-12-18: Unity window parity, piece 1 (docs/design/2026-12-18-unity-parity-design.md)

Eden asked for everything the TerraForge app does to be editable in Unity, with a good-looking
window. Design calls made without asking:

1. **The window frame is UI Toolkit, styled from C# code, not USS files.** Why: CI compiles
   every C# file on 2022.3, 6.0, 6.3 and 6.6, but cannot check a style sheet, so a typo in USS
   would only show up in Eden's editor.
2. **Three themes copied from the app (calm dark, calm light, high contrast), with Follow Unity
   as the default.** Unity's own fields keep Unity's skin, so the default never fights it.
3. **Pages not rebuilt yet run their old controls inside the new frame** (an IMGUI box), so
   nothing is lost while the rest are rebuilt piece by piece.
4. **Unity's own tools do the heavy lifting** in later pieces (Terrain, Timeline, Animation
   Rigging, Humanoid avatars, ProBuilder where installed), wrapped in TerraForge pages, rather
   than copies of the app's editors. Why: they already save, undo and build with Unity.
5. **The Unity Glossary repeats every app word**, with Unity meanings where they differ
   (Inspector) and Unity-only words added. A Rust test fails if an app word is missing.
6. **Keys follow the app where Unity has no meaning for them:** F1 Glossary, Ctrl+/ shortcuts,
   F11 Focus mode, Esc stops a brush. Unity's own W/E/R, F and fly keys are left alone.

## 2026-12-18: Unity window parity, piece 2 (Ground shape)

1. **Sculpting works on the TerraForge scene's own terrain**, not on any terrain in the scene.
   Why: save back writes only that terrain, so a stroke elsewhere would be lost.
2. **The brushes are ports of the app's (raise, lower, smooth, flatten, ramp, erode), not
   Unity's terrain tools.** Unity's tools stay one click away on the page for anything else.
3. **New ground, imported heightmaps and erosion keep the grid size.** Why: paint layers and
   plant cells are stored per grid point, so a new size would shift them off the ground.
4. **After a whole-ground change, the terrain's height range refits the way the importer does**
   (a quarter of the range below the lowest point, half above the highest), so heights never
   clip.
5. **Heightmaps save as 16-bit RAW, little-endian by default**, the format Unity, World
   Machine and Gaea all read. Import also takes PNG, resampled to the grid.

## 2026-12-18: Unity window parity, piece 3 (Paint and Scatter)

1. **Ground paint ports the app's paint kinds and limits** (Paint, Remove, Blend, Patches,
   Speckles; slope and height bands with the same soft edges), so a stroke in Unity gives the
   same ground as in TerraForge.
2. **Layers added in Unity get their own file names** (`terrain/unity_layer_N.u8`), so Save
   back can never write two layers into one file after a rename, copy or reorder.
3. **Copy splits a layer half and half, and Remove hands its ground to a layer you pick**,
   as the app does, so the ground looks the same right after either.
4. **Objects gain Steepest ground and Sink; plants gain Leave bare ground steeper than.** Sink
   is stored as TerraForge's ground offset, so it survives Save back.
5. **Plant settings change every plant of that kind** and are undoable; the coverage brush is
   unchanged.

## 2026-12-18: Unity window parity, piece 4 (Shapes and models)

1. **Shapes are live components (TerraForge Shape) whose mesh is rebuilt from their settings**,
   so a shape keeps its size, detail and modifiers like in the app, and the scene file stays
   small. Save as a mesh asset turns one into a plain mesh.
2. **Only Mirror, Repeat in a row and Smooth by subdividing are ported as modifiers.** Bevel,
   Solidify, Boolean and Decimate, and the whole Edit shape mode, come from Unity's ProBuilder,
   which does them well and saves with Unity. The page offers to add ProBuilder when missing.
3. **Move, Turn and Resize use Unity's own handles and snap settings** rather than a copy of the
   app's gizmo, so Unity's keys and undo work as Unity users expect.
4. **Models go under a Models group in the TerraForge scene** and are not TerraForge objects, so
   Save back leaves them out; they stay in Unity.
5. **glTF needs glTFast**, as the Library page already does; FBX and OBJ need nothing.


## 2026-12-18: Unity window parity, piece 5 (Materials)

1. **Materials are ordinary Unity material assets** on URP Lit (Lighting: Lit) or TerraForge's
   Look Lit shader (Lighting: Painted), saved in Assets/TerraForge/Materials, so they work in any
   Unity tool and survive without the package.
2. **Presets make their picture in C#** (tileable stone, wood, grass, sand, painted paper and
   bricks) and save it as a PNG, rather than shipping texture files with the package.
3. **Surface (Solid, See-through, Cut out) sets URP Lit's blend, depth and keyword settings the
   way URP's own material editor does**, so the Inspector shows the same choice afterwards.
   Roughness is shown as 1 minus Unity's Smoothness, matching the app's word.
4. **Node materials are left to Unity's Shader Graph**, which matches the app's node editor;
   the page points to it instead of a copy.
5. **Use on the selection remembers the material for a TerraForge object's whole kind**, through
   the same record the Objects page uses, so new objects the brush places get it too.

## 2026-12-18: Unity window parity, piece 6 (Characters)

1. **The skeleton guess and the skin weights are ported from tf_anim to C#** (body types,
   joint dots, crotch and arm finding, weights by distance to bones with side limits and
   smoothing), because Unity has no tool that rigs a model with no skeleton. The work runs in
   TerraForge's space and is mirrored into Unity's, where a character's left is -X.
2. **Bones are plain Unity transforms and the mesh becomes a Skinned Mesh Renderer**, with the
   skinned mesh saved in Assets/TerraForge/Characters, so the result works with every Unity tool.
3. **Humanoid uses Unity's own avatar system**: the model file's Rig setting for imported
   models, AvatarBuilder for skeletons made here. This stands in for the app's clip retargeting.
4. **Ready-made poses, dragging hands and feet, and starter clips are ported**; Humanoid
   characters get Humanoid clips (body muscles and root), others get clips that turn bones.
   Clips preview in the Scene view with Unity's Animation Mode.
5. **Pinned hands and feet in Play mode and Timeline use Unity's Animation Rigging** (optional
   package, set up by name so the companion builds without it).

## 2026-12-18: Unity window parity, piece 7 (Animate)

1. **Animate is built on Unity's Timeline**, the same target the timeline.json import uses.
   Everything the page adds is an ordinary Timeline track and Animation Clip, so the Timeline
   and Animation windows can change it afterwards.
2. **Keys go into one Animation Clip per track that runs the whole timeline.** Each key gets
   TerraForge's ease (Smooth start and stop, Steady, Smooth start, Smooth stop, Hold) as its
   curve tangents. Turns take the short way round. Clip extrapolation can't be set from code,
   so key clips stretch to the end whenever the timeline grows, and keyed values hold.
3. **A character that plays clips is keyed through an outer "mover" object**, as the timeline
   import does, so moving it never fights its clips. Poses are keyed on an override track under
   its clip track: Humanoid muscles for Humanoid characters, bone turns for others.
4. **Cuts follow TerraForge's rule**: cutting to a camera ends the shot showing at the playhead,
   and the new camera shows until the next cut or the end. Cameras come from the Scene view.
5. **Weather keys drive the existing Timeline weather component**, so a keyed timeline and an
   imported one behave the same.
6. **The page's playhead moves objects for real**, because Unity offers no public way to start
   the Timeline window's preview. The page says this, and points to the Timeline window for a
   preview that puts things back.
7. **Render out uses Unity Recorder** (optional package, added with a button) in place of the
   app's own renderer.
8. Fixed on the way: the Characters page's Animation Rigging check passed an assembly-qualified
   name to Assembly.GetType, which throws. It now uses Type.GetType.

## 2026-12-18: Unity window parity, piece 8 (Effects)

1. **Ready-made effects ship inside the package** (EffectPresets~), written by TerraForge's own
   Unity export, so Unity makes exactly the app's presets without porting their code. A tf_fx
   test fails when a preset changes and the copies don't, and says how to write them again.
2. **Making a preset copies it into Assets/TerraForge/Effects and builds it** with the same
   builder as an exported effect, then puts it on the selected object or where the Scene view
   looks.
3. **Effects stay ordinary Particle Systems.** The page changes the selected effect part by
   part with TerraForge's words (how many, life, speed, size, colour over life, gravity, wind,
   air drag, wobble, swirl, shape, trails, bouncing); values Unity holds as curves are left to
   Unity's particle editor, which the page opens. Visual Effect Graph is not used, because the
   app's effects map onto Particle System modules one to one.
4. **Saving goes to prefabs**: changes can be saved to the effect's prefab or as a new one.

## 2026-12-18: Unity window parity, the last older pages

1. **Import and save, Library models, Lakes and rivers and Pictures are rebuilt in UI Toolkit**,
   so no page of the window is drawn with the older controls any more. They do the same jobs
   with the same importers; only the look and the help changed.
2. **The fallback that drew older pages inside a frame is gone.** A page with no builder now
   shows a short note instead.
3. **Timeline import points to the Animate page**, which plays and changes an imported timeline
   the same as one made in Unity.

## 2026-12-18: Unity window parity, paint textures on models

1. **A Paint on models page does the app's Paint texture tool in Unity**, in C# in the editor:
   base colour, roughness, metal, height and glow in paint and fill layers, with opacity and
   Normal, Multiply, Screen and Overlay blends. Polybrush was not used, because it paints vertex
   colours and the app paints textures.
2. **Strokes are measured in metres on the model.** Each texel's place on the model is worked
   out once when painting starts, so a stroke crosses UV seams the way it does in the app.
   Models without a UV layout, or whose faces share places on the picture, are laid out with
   Unity's unwrapper on a copy of the mesh. TerraForge shapes are saved as a mesh asset first,
   since they make their mesh again from their settings.
3. **Smart masks follow the app's five kinds** (worn edges, dirt in gaps, shadowed, facing up,
   from the bottom) with amount, softness, breakup and seed, and the app's six smart materials
   and seven brushes. Edges and shade are worked out from nearby points of the surface, which is
   close to the app's bake but not the same, so smart masks can look a little different.
4. **The model shows the painting live through a material property block**, so nothing in the
   scene changes until Save, which writes _BaseColor, _MetallicSmoothness, _Normal and, when
   used, _Emission (the app's names) for URP Lit or Standard. Layers are kept in a Layers~
   folder that Unity does not import, so a painting can be opened again.
5. **Ctrl+Z works through Unity's undo** by keeping a hidden step counter in the undo list and
   swapping the changed tiles of the pictures back and forth.
6. Left out for now: the Clone tool, stencils, picture sizes over 2048 and blend modes beyond
   the four above. Project a picture lands on every face that looks towards the Scene view,
   without checking whether another part of the model is in front.

## 2026-12-18: Unity window, ground in the way and ProBuilder 6

1. Eden saw the ground and its grass and objects hidden unless the camera was very close. The cause was a second ground: the water and look check's own test ground and water were still in the open scene, and the Mirror test sample was imported over them. The higher ground covers the lower one from further away, and from close up the camera is under it, where ground isn't drawn.
2. The import now looks for other ground or water where the TerraForge ground goes (another terrain, a big flat mesh, or lakes and rivers outside a TerraForge scene) and offers a new Unity scene, or to hide what is in the way. The ground pages show the same warning with a Hide them button. Hiding turns objects off and deletes nothing, so Undo brings them back.
3. Water added on the Lakes and rivers page now goes in with the TerraForge scene when there is one, as an imported scene's water already does. The water check names its own objects (Water check ground, Water check water) so they are easy to tell apart.
4. ProBuilder 6 (Unity 6) has no tool window; editing points, edges and faces is a Scene view tool context. Edit faces, edges and points now makes the selection a ProBuilder mesh if needed and turns that context on, falling back to the window on ProBuilder 5. Menu items are checked before they run, so a missing one never logs an error. New ProBuilder shape and Lay out UVs were added.

## 2026-12-19: Biome rules (issue #49)

Design: docs/design/2026-12-19-biome-rules-design.md, approved by the owner ("build as written").

1. **Rules write into the existing plants, objects and paint** and remember what they wrote per
   chunk (`tf_biome::Made`), so drawing, every export and Unity work unchanged, and a re-run
   changes only the rules' own output. Hand edits since (paint, plant cells, moved, resized or
   deleted objects) stay the owner's.
2. **Biomes are chosen by their conditions, top of the list first**, with soft edges. A hand-painted
   biome map can come later through the mask slot (`MaskSource`), which the terrain graph (#48)
   will fill; until then mask conditions place nothing and are not offered.
3. **Wetness is where rain water gathers**, worked out from the ground (steepest-neighbour flow,
   log scale, 20,000 m² upstream counts as 100%). Distance from water is an exact distance field
   from lake points and river paths.
4. **The update after a change joins that change's undo step** (one Ctrl+Z undoes the sculpt and
   the biome update). There is no "add to the last step" in history, so the hooks fill the same
   Snapshot before its one push: finish_stroke, apply_preview, commit_water_change, remove_water
   and place_paste.
5. **Paint layers are kept by their fixed id** (`PaintLayer::id`, from the ground textures work),
   not position or name, in the record and in paint rules picked in the Inspector, so reordering,
   renaming or adding layers keeps them valid. Presets keep the layer's name (ids belong to one
   scene) and are looked up by name.
6. Small shared-code additions: `TerrainPatch::chunks()`, `tf_foliage::change_preview`, one
   Snapshot field, one scene section, one Tool, a key row, four Glossary words (also in the Unity
   companion's TfGlossary.cs), one guide. Nothing in tf_graph, graph_view.rs or Play mode.
7. Objects get one per spacing square, nudged inside it, so a chunk's result never depends on its
   neighbours. Known gap: wetness and distance are worked out for the whole terrain after each
   change, which can pause a 4097 terrain briefly.

## 2026-12-19: C# scripts run in a program of their own

Design: docs/design/2026-12-19-logic-graph-design.md, section 6, approved by the owner ("Go with both", "I want the visual scripting and c# coding").

1. **Scripts run in a separate program, not inside TerraForge.** The design recommended hosting
   .NET inside the app with `netcorehost` and Roslyn. Building with `dotnet build` and running the
   result as its own program (the design's approach B) was chosen instead: a crash, a stack
   overflow or a script that never returns can't take TerraForge or the scene down, TerraForge
   ships nothing from .NET and links no C++ host code, and the same code works on Windows, Mac
   and Linux. The cost is one round trip over a pipe each fixed step (about 0.08 ms a step
   with one script, physics included, on the build machine) and a few seconds to build the first time; the same scripts reuse their build.
2. **The step order is fixed**: graphs first, then scripts, with the same events, keys and messages
   read once for both, so the same input always gives the same game. A message sent by either
   arrives at both one step later.
3. **Scripts save inside the scene file** (`logic/behaviours.json`, a `script` field on the
   behaviour), not as files in a `scripts/` folder as the design said, so a scene stays one file
   and undo, autosave and recovery cover scripts with no new code. Open in VS Code, which wants
   files on disk, is left for later and can write them out then.
4. **The question before running a scene file's scripts comes when Play is pressed**, as a small
   window with Run the scripts, Play without them and Cancel, rather than in the Inspector,
   because that is the moment a script would run and the Inspector may be showing another mode.
5. Not built yet: `[Action]` methods as graph boxes, graph variables shared with `Vars`, changing
   scripts while playing, Open in VS Code, the lessons, and third-person play (still in the motion
   design for later).


## 2026-12-19: Player controller and third-person play

Design: docs/design/2026-12-19-play-mode-design.md (section 3, "Third-person character", build
step 4), asked for by the owner.

1. **The players are Rust, not Logic graph presets yet.** The design has each ready-made player
   be a graph preset. The graph can't yet read the mouse, move a camera or pick animation clips,
   so the controller lives in `tf_play` and the graph presets come once it can.
2. **One controller for First- and Third-person**: speeding up and slowing down, a little steering
   in the air, a jump allowed 0.12 s after leaving a ledge and kept 0.12 s before landing, and a
   lower jump when Space is let go early. The walker (`tf_physics`) takes a speed and an optional
   jump from it (`Walker::step_moving`); its old `step` works as before.
3. **Missing clips are made, not refused.** The design says to play the clips that exist and say
   which are missing. Most imported characters have no Run, Jump or Fall, so simple ones are made
   for the skeleton (`library::moving_clips`) and Notices names them.
4. **The camera scales with the character**: 4 m behind for a person-sized one, further for a
   bigger one, so a 3 m knight stays in view.
5. **A game's character is brought in from its file, not copied into this repository.** A
   character from another project plays through File > Open a model in Characters mode; none of
   its files are in Terra Forge.
6. **Imported characters take their colours from their colour picture**, one colour per point,
   so a textured model no longer shows white. Real texturing on characters is later work.

## 2026-12-19: Game UI is drawn with egui's painter, and its anchors are said one axis at a time

Design: docs/design/2026-12-19-game-ui-design.md, asked for by the owner ("menus and hud maker and a ui system in general", "similar to Unity's TMP Pro and Canvas systems but better and less finicky").

1. **Screens are drawn with egui's painter over the 3D view**, not a new wgpu UI renderer. All the
   layout, scaling and checks live in `tf_ui` with a small `Measure` trait for text, so a renderer
   of its own can come later without changing saved screens.
2. **Each axis either sticks to a point or stretches between two** (`tf_ui::Axis`), instead of
   Unity's anchors, pivot, anchored position and size delta, whose numbers change meaning when an
   anchor changes. Godot's anchors and offsets map onto it directly; the Unity importer turns the
   down axis over.
3. **Screens that pause the game draw on top** and take the mouse and keys alone, so a menu is
   never hidden under the HUD whatever the list order.
4. **The game waits by not stepping** while a pausing screen is up, rather than pausing the play
   clock, so the Pause button in the play strip keeps meaning what it says.
5. **Unity gets both** a Canvas with TextMeshPro built by the companion package (what Unity games
   use today) and UI Toolkit files. The companion package now depends on com.unity.ugui 2.0.0.
6. **Esc still stops play** in the editor; a pause menu opens from a Logic key box (the guide
   uses P).
7. Not built yet: pictures and icons, other fonts, transitions, text boxes and drop-down lists,
   gamepad buttons, name tags in the world, languages, and UI in the Unreal, USD and glTF exports.

## 2026-12-19: Drop Motion in the Logic graph

Design: docs/design/2026-12-19-drop-motion-logic-design.md, approved by the owner ("Runtime first").

1. **Phones come through Drop Motion's runtime first**, not a relay rewritten in Rust as the
   motion design's build step 2 says. The runtime already does the hotspot, the HTTPS page and the
   QR join on real phones, so the boxes work now; Terra Forge's own relay can replace the feed later
   behind `Phones::apply` without changing a box. Windows only until then; pretend phones work
   everywhere.
2. **The gesture maths is Drop Motion's, copied into Rust in the motion frame** (Unity's axes),
   with its thresholds, so Drop Motion's Unity tests are `tf_motion`'s tests. Only the Move outputs
   turn ahead into Terra Forge's -z.
3. **Twist and Turn are separate boxes.** Twist is a key twist (the pointer sample's reading,
   after the owner's test-10 note); Turn is turning left and right (Drop Motion's Unity `Twist`).
4. **Phones are read once a fixed step**, keeping the fastest spin and biggest jolt since the last
   step, so the same input gives the same game and a flick between steps still counts once.
5. **Select on a phone recentres it**, as in every Drop Motion sample, besides the Recentre phone box.
6. **Phone numbers, not players**: boxes take a Phone number 1 to 8, because players (tf_input,
   build step 1 of the motion design) don't exist yet.
7. Found, not changed: two Moves of the same thing in one step keep only the last in a graph (the
   second reads where physics has it, not where the first put it), but both count in C#. The C#
   check for phones keeps to one Move a step.

## 2026-12-19: Performance budgets and profiling

Design: docs/design/2026-12-19-performance-budgets-design.md (issue #54), approved by the owner.

1. **Advice points to Far scenery, not to "make detail levels".** Every Library model already has
   detail levels (Balanced unless changed in Prepare models), and the counts use them. So the advice
   for a heavy model is to switch to Far scenery, and to spread fewer copies once it is already there.
2. **One picked target, not the strictest of several.** The bottom-bar light shows the target picked
   with the buttons in the Performance tab. Picking several at once added a choice without making the
   light clearer.
3. **Placed objects are counted where they are stored.** In Play mode or while the Timeline moves
   them, they may stand somewhere else; the counts follow the camera but not those moves.
4. **Texture memory counts the pictures loaded for materials, plus ground layer paint and painted
   models' maps.** A picture opened only for a material preview counts too, which errs on the safe side.
5. **eframe gives a frame's whole time one frame late,** so each frame's parts wait a frame and are
   recorded with it; Panels and everything else is that time minus the measured parts.
6. **The changes to shared files are one line each where the other open work also changes them**
   (the bottom bar, the Help menu, the help tabs, the panels a mode shows, main.rs, app.rs), and the
   budgets sit next to the look in the undo list and the scene file, away from where the game UI work
   adds its entries.

## 2026-12-20: Show me how walks you to the fix, and a calmer Menus and HUD

Design: docs/design/2026-12-20-show-me-walkthroughs-design.md, asked for by the owner ("show me
doesn't actually show you what it should, a tutorial or hint should take you to the next place
you need to go and walk you through setting it up"). The owner picked the outline always on and
a Take me back button.

1. **A walk is a guide.** Show me how runs in the guided tutorials' Guide panel with the same
   ticking steps, instead of a second hint system, so there is one place and one way for steps.
   Walks fill `{name}` and the like from the check, and use `Sign::When` so a step already done
   ticks at once.
2. **Checks say what kind they are** (`tf_ui::IssueKind`), so the editor knows where the fix
   is. The players' messages stay word for word.
3. **The outline is found, not placed.** Controls mark themselves with `.spot(...)`; a step
   names a spot in its `place`. Mode and tool steps get the tab or tool outline with no change
   to the guides' words, so `guide/list.rs` isn't edited.
4. **A new Set variable box is already called score**, so in the Score walk "Name it Score"
   ticks by itself (names ignore capitals, as the check does). The walk doesn't rename a box
   for you; for Health it outlines the name box with "Type Health".
5. **The tag sits under the control's right end**, because lists of full-width buttons leave
   that part empty and the left part holds the next item's name.
6. **Where it sits asks once.** The 16 preset buttons and the Across and Down rows set the same
   thing; they are now a picture with nine squares and two Stretch boxes. A place that matches
   no preset (an older "sticks to" with a different pivot) reads Custom, and clicking a square
   replaces it, as clicking a preset did.
7. Not changed: the top bar (the same in every mode, and four open pull requests edit it), and
   History in the Inspector.
