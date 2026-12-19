# Design: Play mode, with collision and physics
Date: 2026-12-19. Mode: standard. Size: full. Status: approved by the owner on 2026-12-19. Nothing is built.

Related design: `2026-12-19-logic-graph-design.md` (game rules as a graph or in C#). Play mode is built first; the logic graph runs inside it.

## 1 Intent
Press one key in any mode and play the scene you are making: walk on the terrain, bump into rocks, steer with a phone held in your hand, and watch the weather, water and look carry on. Press the same key, or Esc, to stop, and the scene is exactly as it was, unless you chose to keep a value you tuned while playing.

This turns Terra Forge from a world and art editor into the first part of a game engine, so docs/DESIGN.md's non-goal "Playing games or running game logic" is replaced (section 9).

Success: on a 1025 terrain with a few hundred placed objects, a new user can press Play, walk around with physics at 60 steps a second, stop, and find nothing changed, guided by a built-in lesson.

## 2 Goals, non-goals, anti-goals
Goals:
- Play from any mode with one key (F5) or the Play button in the top bar. Stop with F5 or Esc. Pause and step one frame at a time. Play slowly (half or quarter speed).
- Ready-made players: Free camera, First-person walker, Third-person character (the scene's rigged character with its clips), and Motion control (phones as controllers, through the same pipeline as DropMotion). Each player is a logic graph preset, so it can be changed (see the logic graph design).
- Several players at once, each with their own device (keyboard and mouse, gamepad or phone), and online play. These are designed in `2026-12-19-motion-and-multiplayer-design.md`; Play mode leaves room for them from the start (section 5, Input).
- Collision and physics for everything already in a scene: terrain, placed objects, plants (tree trunks), Model-mode models, the character and water.
- A Physics section in the Inspector for each object, in plain words, with good guesses so most scenes need no setup.
- Tune values while playing, then Keep or Discard them when play stops.
- Plain-word problems: if something goes wrong while playing, play pauses and the bottom bar says what and where. Nothing crashes the editor.
- A lesson track that teaches Play mode and physics step by step (section 7).

Non-goals (this round):
- Building a standalone game (an .exe that runs without Terra Forge). The runtime crate is kept free of editor code so that becomes possible later (section 8).
- Sound (issue #46), menus and HUD (issue #53), navigation (issue #58).
- Networking and multiplayer.
- Vehicles, ragdolls, cloth and soft bodies.

Anti-goals (worse even if it works):
- Play changing the edit scene without the user choosing Keep.
- A second renderer, so play looks different from editing.
- Mouse capture the user can't see or get out of.
- Pop-up dialogs, sudden flashes or camera shake (Reduce motion turns off any shake or bob).
- Slower editing when not playing.

## 3 Constraints
- The code rule (docs/DESIGN.md section 4): only `apps/terraforge` knows about windows and UI. New crates have no window or UI code.
- The scene is spread across `EditorApp` fields today (`apps/terraforge/src/app.rs`: terrain, paint, scatter, foliage, models, chars, water, weather, look, tl). There is no single scene struct to copy.
- The renderer already draws terrain chunks, placed objects, plants, water, the character, weather and looks (`crates/tf_render`). The timeline already advances time and poses each frame (`apps/terraforge/src/timeline/mod.rs`, `timeline_frame`).
- The ground lookup (`Heightmap::sample`, `sample_normal` in `crates/tf_terrain/src/heightmap.rs`) and the water skip maths (`crates/tf_water`, Test ripples) already exist.
- The layout has nine fixed regions and nine mode tabs (docs/UI-RULES.md). Play must not move panels.
- Undo holds 50 steps and 1 GiB of terrain data (`apps/terraforge/src/history.rs`).

## 4 Approaches
A. Terra Forge's own runtime in Rust, with the Rapier physics engine (Apache-2.0, written in Rust). Gains: light, one renderer, so play looks exactly like editing; fits the Rust-first goal; Rapier has heightfield, convex, capsule and triangle-mesh colliders, sensor colliders for trigger zones, and a kinematic character controller with slopes, steps and snap to ground. Costs: Terra Forge owns its game loop, so later engine features are its own work too.
B. Embed Godot 4.6 through LibGodot (Godot can now run inside other apps). Gains: a full engine at once, with physics, UI and builds for every platform. Costs: a second renderer and scene format, so looks, water and weather would have to be rebuilt in Godot; a much bigger download; two editors in one window.
C. Play through Unity with a live link. Gains: Unity's player and builds. Costs: needs Unity open and installed; not "everything inside Terra Forge"; not free for every user.

Recommended: A. The owner asked for Terra Forge to stay light and mostly Rust, and A is the only way play looks exactly like editing. Exports to Unity and Godot stay, so games can still be finished in an engine.

## 5 Decided
### Runtime and crates
- New crate `crates/tf_physics`: wraps Rapier 3D. Builds colliders from Terra Forge data, steps the world, answers ray and shape casts, reports touches and trigger entries. No UI, no GPU. Tested headless.
- New crate `crates/tf_play`: the runtime. Holds a `PlayWorld` (a copy of the scene's things, each with an id, a transform and optional physics), the fixed-step loop, the players, and the event queue the logic graph reads. No UI, no GPU, no egui, so a standalone player can reuse it later.
- `apps/terraforge/src/play/`: the Play button, keys, mouse capture, the Inspector's live values, the Keep or Discard step, and drawing `PlayWorld` with the existing renderer.

### Starting and stopping
- Pressing Play builds a `PlayWorld` from the current scene (terrain as a Rapier heightfield, objects, plants, models, the character, water bodies, weather, look). Edit data is never changed while playing.
- The view switches to the player's camera. The Tool shelf shows the player choice and Pause, Step, Speed; the Inspector shows Live values (section 5, tuning); the bottom bar says how to stop ("F5 or Esc stops. Your scene is unchanged.").
- Stop throws `PlayWorld` away. If any value was tuned, the Inspector lists them with Keep and Discard, and Keep makes one undo step.
- Play starts from the editor camera's position for Free camera and First-person; from the character's place for Third-person.
- If the window loses focus, play pauses and the mouse is released.

### Timing
- Physics and logic run at a fixed 60 steps a second; drawing runs at the screen's rate with smoothing between steps.
- Pause, Step (one fixed step), and speeds of 1, 1/2 and 1/4. Weather time and water waves follow the play clock, so pausing freezes everything.
- More than 5 steps owed in one frame (a slow frame) drops the rest and says so in the bottom bar, so play never spirals.

### Physics settings on each object (Inspector, Physics section)
- **Solid**: yes or no. Default yes for rocks, buildings, Model-mode models and tree trunks; no for grass, flowers and small plants.
- **Shape**: Automatic (default), Box, Ball, Capsule, Exact. Automatic picks a box for box-like models, a capsule for tall thin ones, and a convex hull otherwise. Exact uses the triangle mesh and is only allowed when the object stays still.
- **Moves**: Stays still (default), Pushed by physics, Moved by logic. These map to Rapier fixed, dynamic and kinematic bodies.
- **Weight** (kg), **Bounce** (0 to 1), **Grip** (friction, 0 to 1). Shown only when Moves is Pushed by physics, in Full panels; Simple panels show Solid, Shape and Moves.
- If logic moves an object set to Stays still, it still moves, and the bottom bar suggests Moved by logic once, so collisions stay smooth.
- **Trigger zone**: makes the object a zone that reports when something enters or leaves, with no collision. Used by the logic graph.
- A Show shapes toggle draws every collider as a calm outline, in the editor and while playing.
- Plants are painted per kind, so plant kinds get one setting each (in Paint plants), not one per plant.
- Settings save in the scene file as a new `physics/` section, following docs/PROJECT-FILES.md "Adding a feature to scene files". Old files load with the defaults.

### Water
- Each lake and river is a sensor volume with a surface height. Things inside get a simple float force from their size and weight, plus drag. Anything that hits the surface fast and flat can skip, using the existing skip maths from Test ripples, and makes ripples. Skipping is a setting on the object (Can skip on water), so any game can use it.

### Players
- Free camera: the editor's fly controls, no collision.
- First-person walker: a capsule with Rapier's character controller (max climb 45 degrees, step 0.3 m, snap to ground), WASD to move, mouse to look, Space to jump, Shift to run. Gravity added each step.
- Third-person character: the scene's character on the same controller, camera behind with collision so it never goes into hills; plays Idle, Walk, Run and Jump clips by name when they exist, and says which are missing.
- Motion control: phones join by QR code and become controllers (tilt, swing, point, buttons), using DropMotion's pipeline. The preset gives each phone a pointer and a Swing event; the logic graph decides what they do. Details in the motion and multiplayer design.
- Each player is a logic graph preset with its values (speed, jump height, mouse sensitivity) as Live values. Until the logic graph is built, players are Rust code with the same values, and become graphs in its first step.
- Input: every player reads named actions (Move, Look, Jump, Use, Point, Swing, Tilt), never raw keys, so the same game works with a keyboard, a gamepad or a phone and with several players. Keyboard and mouse first; a gamepad through the `gilrs` crate in the same step if it is simple, otherwise later. Every key shown in the Keyboard shortcuts list (Ctrl+/) while playing.

### Tuning while playing
- Live values: the player's values, the selected object's physics values, weather sliders, and later the logic graph's variables. Changing one while playing applies at once and marks it for Keep or Discard.

### Problems
- A collider that can't be built (an empty model, a broken mesh) is left out, play still starts, and the bottom bar names the object, with a Show me button that selects it.
- An object falling below the terrain by more than 100 m is stopped and named once in the bottom bar.
- Any error from a logic graph or C# script pauses play and says where (see the logic graph design).

### Exports
- Physics settings go out with the existing exports: Unity colliders and Rigidbodies through the Unity companion, Godot StaticBody3D, RigidBody3D and CollisionShape3D in the .tscn, and the whole-scene glTF as extras until a physics extension for glTF is settled.

## 6 Data flow
```
 edit scene (EditorApp fields) --Play--> PlayWorld (tf_play) --colliders--> tf_physics (Rapier)
        ^                                   |  fixed step: input -> players and logic -> physics -> events
        |                                   v
   Keep (one undo step) <--- Live values   renderer draws PlayWorld each frame (same as editing)
```

## 7 Built-in lessons
A new Lessons view extends the guides (`apps/terraforge/src/guide.rs`), which today are fixed lists with a manual Next. Lessons add three things, used by this design and the logic graph design:
1. A step can check itself: the app watches for the step's result (for example "play has started") and ticks it, so the user never has to say it is done.
2. Show me: highlights the control the step needs, with a still outline (no motion when Reduce motion is on).
3. Practice scenes: each lesson can open a small sample scene, and returns to the user's own scene when it ends.

Lessons are short (3 to 6 steps, a few minutes), grouped into tracks, shown done, now and next, and resumed from where the user left off. No timers, no scores.

Play mode track:
1. Play your scene: press F5, look around, press Esc. Checks: play started, play stopped.
2. Walk on your world: pick First-person, walk to a hill, jump. Checks: walked 10 m, jumped.
3. Make things solid: turn Solid on for a rock, play, walk into it. Checks: Solid set, touched the rock.
4. Push things around: set a box to Pushed by physics, play, push it. Checks: box moved.
5. Use your phone: join with the QR code and tilt to roll a ball. Checks: a phone joined, the ball moved.
6. Tune and keep: change jump height while playing, stop, press Keep. Checks: value kept.

Every new word (collider, trigger zone, fixed step) goes in the Glossary, and every control has a hover note.

## 8 Later (not this design)
- Build a standalone game from `tf_play` (an .exe and a folder), then Mac and Linux players. This would be its own design; issue #55 covers uploading to stores.
- Sound in play (issue #46), menus and HUD (#53), navigation (#58), animation state machine (#59).

## 9 Docs to change
- docs/DESIGN.md: replace the non-goal "Playing games or running game logic" with Play mode and the logic graph as goals; add `tf_physics` and `tf_play` to the code layout; add a roadmap milestone.
- New docs/PLAY-MODE.md and docs/PHYSICS.md; README Controls table gets F5; Glossary and Keyboard shortcuts gain the new words and keys; CHANGELOG.md.

## 10 Build steps
1. `tf_physics`: colliders from heightmap, boxes, balls, capsules, hulls and meshes; step; ray cast; touch and trigger events. Tests headless.
2. Physics section in the Inspector, Show shapes, scene file section, exports.
3. `tf_play` and the app's Play button: start, stop, pause, step, speeds, Free camera and First-person walker, nothing changed after stop.
4. Third-person character, water float and skipping. (Motion control comes with the motion and multiplayer design.)
5. Live values with Keep and Discard.
6. Lessons view with self-checking steps, Show me and practice scenes, and the Play mode track.

## 11 Done tests (headless where possible)
- Building a `PlayWorld` and stopping leaves every edit field byte-for-byte the same (hash before and after).
- A ball dropped on a sloped heightfield rolls downhill; a box on flat ground comes to rest.
- The walker climbs a 30 degree slope, stops at a 60 degree one, steps up a 0.3 m ledge and not a 0.5 m one.
- Entering and leaving a trigger zone gives exactly one enter and one leave event.
- Ten seconds of play at fixed steps gives the same positions on two runs with the same input.
- A flat fast stone on the lake skips at least twice; a dropped stone sinks.
- Keep applies the tuned values as one undo step; Discard changes nothing.
- An object with an empty mesh is left out with one message and play still starts.
- Frame rate on a real graphics card can't be measured in CI and will be reported as not checked.

## 12 Decided by the owner (2026-12-19)
1. Play key: F5, with Ctrl+P too.
2. Third-person play is in the first release.
