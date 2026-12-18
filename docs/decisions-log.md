# Decisions log

Choices made while building Terra Forge, newest first. Each entry says who decided and why, so later work can follow or undo it on purpose.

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
