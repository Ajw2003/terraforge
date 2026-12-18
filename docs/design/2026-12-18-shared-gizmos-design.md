# Design: shared move, turn and resize gizmos; one-place scene editing; importing and posing
Date: 2026-12-18. Mode: unattended. Size: full.

## 1 Intent

Eden asked (2026-12-18, in their words):
1. "let model and animate use the same controls so you can move and rotate objects or bones the same way with visual gizmos to show. Then I also need model to be able to manipulate any model in the scene and to accept new models as well I want to be able to adjust a character and the terrain it will sit on and the building on that terrain it will patrol all in once place"
2. "I also want to be able to import and modify existing models, geometry or characters and be able to pose and animate them as well use a character from plunderspell for reference"

What it is: one set of on-screen handles (a gizmo: arrows to move, rings to turn, box handles to resize) used the same way for Model-mode models, placed Library objects, the character and the character's bones, in Model mode and Animate mode (and on bones in Characters mode). Model mode becomes the one place to adjust everything in the scene: models, placed objects, the character, its bones and the ground. Model mode can bring in model files. Bones can be keyed on the Timeline so a pose can be animated.

Success: with the Palace Levy from PlunderSpell (rigged glTF, 23 bones), Eden can, in Model mode, bring it in, stand it on sculpted ground next to a building, move and turn the building and the character with the gizmo, turn its bones with the same gizmo, then in Animate mode key the character's place and bone turns over time and play it back. Every step is one undo step.

## 2 Goals, non-goals, anti-goals

Goals
- G1 One gizmo module, one look, one set of keys and options, used by Model, Animate and Characters (bones).
- G2 Model mode picks and changes any model in the scene: Model-mode models, placed Library objects, the character, its bones.
- G3 Model mode brings in .glb, .gltf, .fbx and .obj files (File menu and drag and drop).
- G4 The character keeps a place (position, turn, size) in the scene, saved with the project.
- G5 Ground sculpting is available inside Model mode.
- G6 Animate mode: moving or turning a character or object with the gizmo keys it at the play head; turning bones keys a new Pose track; playback shows it.
- G7 Docs and roadmap updated.

Non-goals (logged as later work)
- More than one character per scene.
- Textures and UVs from imported glTF shown in the view (Palace Levy shows its material's base colour, not its texture).
- Editing the shape (points, faces) of a rigged character in place.
- Moving Model-mode models over time on the Timeline.
- Move/turn handles in Scene mode's Select tool.
- Patrol paths or AI.

Anti-goals (would make it worse even if it works)
- Breaking existing drag-anywhere Move/Turn/Resize, the Axis strip, G/R/S keys, Pose-tool IK dragging, or any existing shortcut.
- A busy, loud gizmo: it must stay calm (muted colours, thin lines) per docs/UI-RULES.md.
- More than one undo step per drag, or picks that skip History.
- Breaking files saved before this change (old character.json, old sequences).

## 3 Constraints

From the research log (/mnt/project-files/.task-notes/cmsg_012dcUXC4HcNP5frCCrPfxbrBYsAprqfgiWD1n7vu6wHWg/research.md):
- No gizmo code exists anywhere (research Q1).
- Model drag code: `modeling/view.rs` `model_drag_input`, `drag_change`, `finish_model_drag`; pivot `modeling/mod.rs` `model_pivot`; apply `transform_picked`. `Axis` lives in `modeling/mod.rs`. Keys in `modeling/keys.rs` (G/R/S switch tools; X is Delete).
- Tool shelf per mode: `layout.rs` `Mode::tools()`. Animate shows no Tool shelf (`mode_panels.rs`).
- Bone posing: `characters/view.rs` `bone_input`, `reach_of`; runs only in Characters mode; uses `character_offset()`.
- Placed objects: `tf_scatter` `Instance` {x, z, sink, yaw, follow_slope, scale}; turn is yaw only; size is one number.
- Character: `CharacterDoc` has no place; it stands on the terrain middle (`characters/mod.rs` `character_offset`). One character (`CHARACTER = Target::Character(0)`). Saved in `character.json` (`project/sections.rs`).
- Timeline track kinds Camera, Place, Clips, Scene (`tf_timeline/src/sequence.rs`). `Blend` exists for Place, CameraPose, Settings, not Pose. Exhaustive matches: sequence.rs (key_times, key_count, remove_item, move_item, set_ease, ease_of, sample), unity.rs `to_json`, timeline inspector, panel `track_help`; on main also `tf_export` timeline and `export_scene.rs`.
- Import: `tf_anim::import::load` (glTF keeps skeleton, skin, clips; drops UVs and textures; FBX/OBJ shape only). No converter between `tf_anim::Mesh` (triangles) and `tf_model::Mesh` (polygons).
- Undo: `history.rs` `Snapshot` has one optional slot per system; one step may cover several.
- Work on branch `shared-gizmos` from GitHub main 7fd16ba. Five other threads edit the same repo (terrain chunking, scene glTF export, Godot/Unreal/USD export, Unity export checks, interface extras: panels and shortcuts).
- lean-rules: no Claude credit in commits or PR text.

## 4 Approaches

A. Shared gizmo module plus one "scene thing" layer (recommended by research).
   What: `gizmo.rs` holds the drawing, hit testing and drag maths, knowing nothing about models or bones. A thin layer in the app turns each kind of thing (model, object, character, bone) into a place it can read and write, with the moves it allows. Model, Animate and Characters call both.
   Gains: one look and behaviour everywhere; the maths is unit-testable; new kinds plug in later.
   Costs: touches several modes at once; needs a small common pick list.

B. Draw handles in each mode separately, reusing Model's drag maths by copy.
   Gains: smaller first change per mode. Costs: three copies drift apart, which is exactly what Eden asked to end.

C. Convert everything (objects, character) into Model-mode models while in Model mode.
   Gains: Model mode only knows models. Costs: loses links to the Library and the rig; round trips are lossy; animation can't follow.

Recommended: A, because it is the only one that gives the same controls everywhere and keeps objects and the character what they are.

## 5 Decided

All (Manager's call), logged in docs/decisions-log.md.

### 5.1 Gizmo module (`apps/terraforge/src/gizmo.rs`)
- Pure functions plus an egui drawing function. Inputs: a screen projector (the existing `modeling::view::Screen` or an equivalent moved into gizmo.rs), camera, pivot, orientation (a Quat), which handles are allowed, hovered and active handle.
- Handle kinds: `MoveAxis(X|Y|Z)`, `MoveFree` (centre dot, moves on the plane facing the camera), `TurnAxis(X|Y|Z)` (rings), `TurnView` (outer ring, turns around the view direction), `ResizeAxis(X|Y|Z)` (small squares on the axis ends), `ResizeAll` (centre square).
- Size: a fixed 90 screen points from centre to arrow tip, times the editor's UI scale. It does not grow or shrink with distance.
- Colours: X muted red, Y muted green, Z muted blue, free and view handles light grey. Hover makes the handle brighter and 1 pt thicker. While dragging, only the active handle is drawn, plus a thin line along its axis (the existing axis line look). Arrow shafts 2 pt, rings 1.5 pt.
- Hit radius 8 screen points. Picking order when handles overlap: centre, then arrows or squares, then rings.
- Drag maths:
  - MoveAxis: closest point between the mouse ray and the axis line through the pivot, minus that point at drag start. If the axis points nearly at the camera (under 10 degrees), fall back to the existing screen-projected method.
  - MoveFree: mouse ray hits the camera-facing plane through the pivot.
  - TurnAxis/TurnView: angle of the mouse around the projected pivot on screen, from drag start; sign so dragging the ring's near side follows the mouse.
  - ResizeAxis: factor = distance along the axis on screen now / at start (at least 0.01). ResizeAll: the existing `exp(dx * 0.005)`.
- Snapping: holding Ctrl while dragging snaps move to 0.1 m steps (of the total offset), turn to 15 degrees, resize to 10% steps.
- Space: a "World / Local" choice in the tool options strip, shared by every mode, default World. Local uses the thing's own turn (a bone's world turn for bones). Placed objects and the character only turn around up, so their rings show Y only in both spaces.
- Readout: the status line shows the change while dragging ("Moving by 1.20 m (x 1.20, y 0.00, z 0.00).", "Turning by 30° around Y."), same words as today.

### 5.2 Tools and keys (same in Model and Animate)
- Move (G), Turn (R), Resize (S) as today. Dragging a gizmo handle uses that handle. Dragging anywhere else keeps today's behaviour (drag anywhere, kept to the Axis strip choice). The Axis strip stays.
- The gizmo shows for the tool in use only: Move shows arrows and centre dot, Turn shows rings, Resize shows squares. No combined gizmo.
- Animate mode gets a Tool shelf: Look, Select, Move, Turn, Resize. `mode_panels.rs` shows the Tool shelf and tool options strip in Animate. Keys G/R/S in Animate switch tools unless a text field has focus; if a key already does something in Animate, keep the old meaning and report it.
- Characters mode Pose tool: dragging a bone line keeps today's IK drag. Clicking picks the bone and shows the gizmo: rings (turn) on any bone; arrows (move) on the root bone (moves the whole skeleton) and on hands and feet (moves the IK target, using `ik::reach_two_bone`). Other bones show no arrows.

### 5.3 What can be picked and changed (the "scene thing" layer)
- `enum Thing { Model(u64), Object(u64), Character, Bone(usize) }` in a new `apps/terraforge/src/things.rs`.
- For each: read place (position, turn Quat, size Vec3), write place, which handles are allowed, a plain name, and which History snapshot slot it needs.
  - Model: full position, turn, size per axis (today's `transform_picked`).
  - Object: position (x, z, and height by changing `sink`; a negative sink lifts it above ground), turn around up only (yaw), even size only (`scale`). Axis resize squares hidden.
  - Character: new stored place (5.5); position, turn around up only, even size only.
  - Bone: turn any bone (changes its local rotation in the current pose); move only root (translation) and hands/feet (IK target). No resize.
- Pick list: Model mode's existing `ModelDoc.picked`/`active` keeps models; placed objects use the shared `selection` (ItemKind::Object), so Scene mode and Model mode share object picks; a new `picked_character: bool` and the existing `chars.selected_bone` cover the character and a bone. All picks are one undo step, as today.
- With several things picked, Move/Turn/Resize act on all of them around their mean position. A bone pick is always alone (picking a bone clears other picks).
- Mixed picks: if any picked thing turns around up only, Turn shows only the Y ring and Resize only the centre square. Local space uses the active thing's turn (last clicked; first in the list after a box pick).
- Bone turns outside Animate change `CharacterDoc.pose` (saved in character.json, undone with `Snapshot::characters`); the rig's rest pose never changes.

### 5.4 Model mode reaches the whole scene
- Click pick (Select tool, and click with Move/Turn/Resize when not on a handle): nearest hit along the mouse ray among models (faces), placed objects (their mesh triangles in world space, or their bounds box when the mesh is not loaded), and the character (its posed triangles). Box pick includes objects and the character by their centre point, as models are today.
- Bones: when the character is picked, its bones draw as lines (today's look). A click within 12 points of a bone line picks the bone. Esc or clicking empty space picks nothing.
- Models list (left) becomes "In the scene" with groups: Models, Objects (placed Library objects, by name and number), Character (one row, with its bones as indented rows when picked), Ground (one row). Clicking a row picks it. Hidden toggles stay for models.
- Inspector for a picked object: name, position, turn (degrees), size, "Stand on ground" (sink 0), "Make an editable copy" (adds a Model-mode model from its mesh at its place). For the character: name, position, turn, size, "Stand on ground", "Go to Characters mode" (rigging and clips stay there). For a bone: name and its three angles (the Characters panel's bone sliders, reused). For Ground: a note and the sculpt tool button.
- Edit shape (Tab) works on Model-mode models only; on anything else the status says "Edit shape works on models. Use Make an editable copy first."
- Ground: Model mode's Tool shelf adds Sculpt ground (the Terrain mode tool, same options strip, same undo). The terrain is already drawn in all modes.
- New Model tool shelf order: Look, Select, Move, Turn, Resize, Knife, Paint texture, Sculpt ground. Existing number-key meanings stay exactly as they are (for example 1, 2, 3 in Edit shape); Sculpt ground comes last so no existing tool changes number.

### 5.5 The character's place
- `CharacterDoc` gets `place: Option<CharacterPlace>` with `position: Vec3`, `turn: f32` (degrees around up), `size: f32` (1 = as imported). Serde default `None`, so old files load.
- `character_offset()` / `character_placement()` use it when set; otherwise today's terrain middle. The Timeline's default place (`default_place`) uses it too. Characters mode bone dragging and overlay use the real placement, not just the offset.
- Saved inside character.json (it is part of `CharacterDoc`), undone with `Snapshot::characters`.

### 5.6 Bringing models in (Model mode)
- File menu in Model mode: "Bring in a model..." (.glb, .gltf, .fbx, .obj). Dropping such a file onto the window while in Model mode does the same.
- If the file has a skeleton, it becomes the scene's character (as Characters mode's open does today, with its clips and steps marked done), standing where the old character stood if it had a place, else on the ground in front of the camera, and is picked. The character's Place and Pose tracks stay. One undo step brings the old character back. The status says so: "Palace Levy is now the character. Ctrl+Z brings back the old one."
- If it has no skeleton, it becomes a new Model-mode model: triangles from `tf_anim::Mesh` become `tf_model::Mesh` faces, with points closer than 0.0001 m merged so edit tools work, smooth shading, one material slot per distinct vertex colour (named "Colour 1"...). It is placed standing on the ground in front of the camera, and picked.
- A model with a skeleton can be brought in as a plain shape instead with "Bring in as a shape only...".
- The converter lives in `tf_model` (`tf_model::import::from_triangles(positions, colours, indices) -> Mesh`) with unit tests. tf_model must not depend on tf_anim; the app passes plain slices.
- File notes from the importer (for example "Textures are not shown yet.") appear in the status line.

### 5.7 Animate mode
- Gizmo on the character or a placed object writes a key at the play head on its position track (`TrackKind::Place`), making the track if it has none ("Added Palace Levy: position"). The drag is one undo step (a Timeline snapshot). Characters mode-only things (markers) are not shown.
- Model-mode models can't be picked in Animate ("Models don't move on the Timeline yet.").
- Resize on the character or an object keys `size` on its Place track.
- In Animate and render out the Place track wins over `CharacterDoc.place`; elsewhere `CharacterDoc.place` is used.
- New track kind `TrackKind::Pose { target: Target, keys: Channel<PoseKey> }`. `PoseKey` holds bones by name (so keys survive a re-import with the same names): per bone a local rotation (Quat), and for the root only a translation. `Blend` for PoseKey: per-bone slerp, root translation lerp. A bone missing from one of the two keys uses the other key's value. Names the character doesn't have are ignored.
- A pose key stores the base pose (the Pose track value at the play head, else `CharacterDoc.pose`, else rest) with the gizmo's change, never motion from clips.
- Turning or moving a bone with the gizmo in Animate keys the whole current pose at the play head on the character's Pose track, making "Palace Levy: pose" if missing.
- Playback: `Sample` gains `poses: Vec<(Target, PoseKey)>`. When a Pose track gives a pose, it is the base pose; clips playing at that time still override the bones they animate (today's `character_pose(ch, base, playing)`).
- Timeline panel and Inspector show Pose tracks like Place tracks (keys, ease, remove). `track_help` gets a line: "Pose: the character's bone turns, keyed when you turn a bone in Animate mode."
- Exports: Unity export (`unity.rs to_json`) skips Pose tracks and its export message says "Pose tracks are not sent to Unity yet." The whole-scene glTF export bakes Pose tracks into the character's animation if `tf_export` already samples the character per frame; otherwise it skips them with the same kind of note. Every other exhaustive match gets an arm that compiles and does the plain sensible thing.
- Sequences saved before this change load unchanged (serde enum, new variant only).

### 5.8 Docs
- docs/MODELING.md: gizmo, scene list, bringing in models, Sculpt ground in Model.
- docs/TIMELINE.md: tools in Animate, auto keys, Pose tracks.
- docs/CHARACTERS.md: Pose tool gizmo, character place.
- New docs/GIZMOS.md: how the gizmo works, keys, snapping, World/Local, for users and for code (how to plug a new kind of thing in).
- docs/DESIGN.md roadmap: M2 handles built (models, objects, character, bones); M5 bone handles built; M6 Pose tracks built; later work listed from section 2 non-goals.
- lean-rules living docs that don't exist yet are created short: docs/decisions-log.md, CHANGELOG.md, docs/handoff.md.

## 6 Left to the builder
- File and function names inside the modules, and how the gizmo state struct is laid out.
- Exact pixel tuning within the numbers above, if UI-RULES.md asks for something stricter (UI-RULES wins; note it).
- Whether `Screen` moves to gizmo.rs or stays and is re-exported.
- Ray-against-object picking: exact triangles or bounds, whichever the loaded data allows, as long as a click on a visible building picks it.
- Wording of messages, following the style of existing messages.

## 7 Builder check

Nine questions came back. None needed Eden (unattended); each answer is now part of section 5 as well.

1. Animate and Model-mode models. (Minor, Manager's call) In Animate, Model-mode models can't be picked; a click on one says "Models don't move on the Timeline yet." Only the character, its bones and placed objects are pickable there.
2. Where the current pose lives. (Answered) In `CharacterDoc.pose`, which exists today, is saved in character.json and is undone with `Snapshot::characters`. The rig's rest pose is never changed by the gizmo.
3. Objects as Timeline targets. (Answered) `Target::Object(u64)` exists today (`timeline/mod.rs` `home_place`, `add_object_track`). No new target.
4. Size in Place keys. (Answered) `Place` has `position`, `turn` and `size`. Resize in Animate keys size on the Place track.
5. Mixed picks. (Minor, Manager's call) If any picked thing turns around up only (object, character), Turn shows only the Y ring and Resize shows only the centre square, for the whole group. Local space uses the active thing's turn (the last one clicked; the first in the list for box picks).
6. Replacing the character. (Minor, Manager's call) Place tracks for the character stay. Pose keys store bones by name, not number, so they still work on a skeleton with the same names; keys naming bones the new character doesn't have are ignored and the status says how many. The new character takes the old character's place if it had one.
7. Keying while a clip plays. (Minor, Manager's call) A pose key stores the base pose (Pose track value, else `CharacterDoc.pose`, else rest) with the gizmo's change, never motion from clips. If a clip animates that bone at the play head, the status says "A clip moves this bone here, so the clip wins while it plays."
8. Number keys. (Answered by the anti-goals) Existing number-key meanings stay exactly as they are (for example 1, 2, 3 for points, edges, faces in Edit shape). Sculpt ground is added at the end of Model's shelf, so no existing tool changes number.
9. Character place versus its Place track. (Minor, Manager's call) In Animate mode and render out, the Place track wins, as today. Everywhere else `CharacterDoc.place` is used. Moving the character in Model mode changes `CharacterDoc.place`; moving it in Animate keys the track.

Saved: 2026-12-18, unattended (no approval stop).
