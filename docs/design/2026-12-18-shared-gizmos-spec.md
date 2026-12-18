# Build spec: shared gizmos, one-place scene editing, importing and posing

Date: 2026-12-18. Mode: unattended. Branch: `shared-gizmos` (GitHub main 7fd16ba).
Design (approved, the source of every behaviour here): docs/design/2026-12-18-shared-gizmos-design.md.
Decisions: docs/decisions-log.md. Research: the task notes' research.md (it read 2c507fa; every
line number below was checked again on 7fd16ba).

## Summary

One set of on-screen handles (a **gizmo**: arrows move, rings turn, small squares resize) is
added in a new file, `gizmo.rs`. A second new file, `things.rs`, lets the gizmo move four kinds of
thing the same way: Model-mode models, placed Library objects, the character, and the
character's bones. Model mode becomes the one place to adjust all of them and the ground, and
can bring in model files. Animate mode gets the same tools; a gizmo change there writes a key at
the play head. A new Timeline track kind, Pose, keys bone turns so a pose can be animated.

The work is eight build steps. Each step compiles, passes `cargo test --workspace` and
`cargo clippy --workspace` on its own, and is one commit. Do them in order.

Words used below:
- **Thing**: one model, placed object, the character, or one bone.
- **Pick**: what is chosen for changing. Every pick is one History (undo) step.
- **Yaw-only thing**: a placed object or the character. They turn only around up (Y) and only
  resize evenly, because that is all their stored data holds.
- **Drag-anywhere**: today's Move/Turn/Resize: left-drag anywhere in the view, kept to the Axis
  strip choice (`modeling/view.rs:421-514`).
- **Play head time `t`**: `self.tl.seq.snap(self.tl.play.time)`.
- **Builder's choice**: left open by the design (its section 6). Decide it, keep it inside the
  numbers given, and say what you chose in the commit message.
- **P1 to P14**: a choice the design left unstated that this spec had to make, logged in
  docs/decisions-log.md as "Documentation agent proposal - accepted by the Manager (unattended, 2026-12-18)". Build it
  as written; if a proposal is turned down, change only the lines that name it.
- **Pending Q1/Q2/Q3**: the spec follows the suggested answer to a question in "Problems
  found". If the Manager picks another answer, change only the lines marked with that question.

## Problems found

The design and the code differ in these places. The spec does not invent a fix for any of them;
where a choice was needed, it follows a logged proposal or a question with a suggested answer.

1. **Number keys are not positional.** Each tool has one fixed key string (`Tool::key`,
   `app.rs:137-147`); a number picks the first tool in the mode's list with that string
   (`app.rs:942`). The design (5.4) assumes keys follow shelf order. Adding Sculpt ground last
   still changes no existing key (in Model mode, `2` finds Select first), but Sculpt ground's key
   string is `"2"`, so it gets no number key in Model mode and its Tool shelf hover card would say
   "Key: 2" (`layout.rs:632`). **Q3** (suggested: the hover card says "No number key in this mode";
  proposal P11).
2. **Bone picks are not undoable today.** `selected_bone` lives in `CharacterState`
   (`characters/mod.rs:233`), which History never restores; the design says every pick is one undo
   step and names `chars.selected_bone` for bone picks. **Q1** (suggested: add
   `ModelDoc.picked_bone`, kept in step with `chars.selected_bone`).
3. **The Ground row has no pick state.** Design 5.4 says "Clicking a row picks it" and lists a
   Ground row, but `enum Thing` (5.3) has no Ground and no field is named. **Q2** (suggested:
   `ModelDoc.picked_ground: bool`).
4. **UI scale would count twice.** `Settings.ui_scale` (`settings.rs:112`) is already egui's zoom
   factor (`theme.rs:8`), so egui points already grow with it. "90 screen points times the UI
   scale" (5.1) would scale twice. The spec uses 90 egui points (proposal P1).
5. **Two matches listed as exhaustive are not.** Design section 3 lists `tf_export` timeline and
   `export_scene.rs` as exhaustive `TrackKind` matches. Both use `_ =>`
   (`crates/tf_export/src/timeline.rs:169-172`, `apps/terraforge/src/export_scene.rs:480-486`) and
   compile with a new variant. `tf_export::bake` already samples every frame
   (`timeline.rs:117-150`), so design 5.7's "bake" branch applies (step 7).
6. **Turn readout wording.** Design 5.1 says "same words as today", but today's turn text has no
   axis: `"Turning by {:.0}°."` (`modeling/view.rs:529`). The spec uses the design's words
   ("Turning by 30° around Y.").
7. **`CharacterDoc` is not serde.** It derives only `Clone, Debug, Default, PartialEq`
   (`characters/mod.rs:104`); character.json is written through a private `Saved` struct
   (`project/sections.rs:564-597`). The serde default for the new place goes on `Saved`.
8. **`Placements` has no per-item edit.** No `get_mut`; only `get` (`crates/tf_scatter/src/placements.rs:102`) and `retain_mut` (148).
   Step 3 adds one.
9. **Axis colours and "theme colours only".** UI-RULES item 12 says "Theme colours only"
   (`docs/UI-RULES.md:30`); the theme has no muted green, and design 5.1 asks for muted red, green
   and blue. Design section 6 says UI-RULES wins on pixel tuning. Exact colours are builder's
   choice; they must be muted and each state also has a word (the hovered handle's name in the
   status bar, step 1).

10. **Replacing the character leaves Model mode.** `replace_character` calls
    `set_mode(Mode::Characters)` and `frame_character()` (`characters/mod.rs:389-411`), but design
    5.6 has a rigged file brought in from Model mode stay in Model mode, picked. Step 4 splits it so
    Characters mode keeps today's behaviour.

## Rules for every step

- Write only what the step says. Add no feature the design does not have.
- After the step: `cargo test --workspace` and `cargo clippy --workspace` pass; `cargo run --release`
  starts; every existing test still passes unchanged unless the step says otherwise.
- Every change to the scene is exactly one History line. A drag is one line, pushed when the
  mouse is let go, only if something changed.
- Messages go in `self.message` (the status bar), in the existing style: plain words, ending
  with a full stop, "Ctrl+Z undoes it." after a change. Exact wording beyond the lines quoted here
  is builder's choice.
- App tests that need an `EditorApp` build one with `EditorApp::start` in a temp folder, as
  `project/tests.rs:17-38` does. Copying or sharing those two helpers is builder's choice.

---

## Step 1: the gizmo module (maths, hit testing, drawing) with unit tests

Nothing uses it yet. New file `apps/terraforge/src/gizmo.rs`, declared `mod gizmo;` in
`apps/terraforge/src/main.rs` beside the other modules.

### 1.1 Screen projector

Move `Screen` (`modeling/view.rs:20-48`) into `gizmo.rs`, or keep it and re-export it from
`gizmo.rs`: builder's choice (design section 6). Either way `gizmo::Screen` must exist with
`project` and `metres_per_point` unchanged.

### 1.2 Types and constants

```rust
pub const SIZE: f32 = 90.0;          // egui points from the centre to an arrow tip (P1)
pub const HIT_RADIUS: f32 = 8.0;     // egui points
pub const SHAFT_WIDTH: f32 = 2.0;    // arrow shafts
pub const RING_WIDTH: f32 = 1.5;
pub const FACING_LIMIT_DEG: f32 = 10.0;
pub const SNAP_MOVE: f32 = 0.1;      // metres
pub const SNAP_TURN_DEG: f32 = 15.0;
pub const SNAP_RESIZE: f32 = 0.1;    // 10 %

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis3 { X, Y, Z }           // unit() -> Vec3, label() -> "X" | "Y" | "Z"

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handle {
    MoveAxis(Axis3), MoveFree, TurnAxis(Axis3), TurnView, ResizeAxis(Axis3), ResizeAll,
}
// Handle::name(): "Move along X", "Move on the view plane", "Turn around X",
// "Turn around the view", "Resize along X", "Resize evenly".

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space { #[default] World, Local }   // label(): "World", "Local"

/// Which handles to draw and hit. Built by the caller from the tool and the picked things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    pub move_axes: bool, pub move_free: bool,
    pub turn_axes: [bool; 3], pub turn_view: bool,
    pub resize_axes: bool, pub resize_all: bool,
}

pub struct View<'a> {
    pub screen: &'a Screen,
    pub camera: &'a tf_core::FlyCamera,
    pub aspect: f32,
    pub pivot: Vec3,
    pub orientation: Quat,   // IDENTITY in World space
    pub allowed: Allowed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragStart { pub handle: Handle, pub pivot: Vec3, pub orientation: Quat, pub at: Pos2 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Move(Vec3),                                   // world offset
    Turn { axis: Vec3, angle: f32 },              // world unit axis, radians
    Resize { orientation: Quat, factor: Vec3 },   // factor per gizmo axis
}

/// Everything the app keeps about the gizmo between frames. Field layout is builder's choice.
pub struct GizmoState { pub space: Space, pub hovered: Option<Handle> /* , drag state */ }
```

### 1.3 Functions

```rust
pub fn hit(view: &View, at: Pos2) -> Option<Handle>;
pub fn draw(painter: &egui::Painter, view: &View, hovered: Option<Handle>, active: Option<Handle>);
pub fn drag(view: &View, start: &DragStart, at: Pos2, snap: bool) -> Change;
/// Today's drag-anywhere maths, moved here unchanged (modeling/view.rs:481-514).
pub fn anywhere(kind: Kind, axis: Option<Vec3>, total: Vec2, camera: &FlyCamera,
                screen: &Screen, pivot: Vec3) -> Change;   // Kind = Move | Turn | Resize
impl Change {
    /// (op, turn, size) in the form `transform_picked` takes (modeling/mod.rs:991).
    pub fn to_parts(&self, pivot: Vec3) -> (Mat4, Quat, Vec3);
    pub fn snapped(self) -> Change;
    pub fn readout(&self) -> String;
}
```

Behaviour:
- **Layout.** `L = SIZE * screen.metres_per_point(pivot, camera.fov_y)` metres. Axis `a` in world is
  `orientation * a.unit()`. Arrow `a`: from the pivot to `pivot + axis * L`. Ring `a`: the circle
  of radius `L` around `pivot`, square to `axis`, drawn as a projected polyline of 64 points. View
  ring: a screen circle around the projected pivot, radius builder's choice (larger than `SIZE`).
  Centre dot / centre square: on the projected pivot. Resize squares: at the arrow tips. Square
  and dot sizes, and where a shaft starts, are builder's choice.
- **Size on screen** is fixed: an arrow square to the view is `SIZE` points long at any distance.
- **Hit.** Distance from `at` to each allowed handle's drawn shape (segment, polyline, point).
  Only handles within `HIT_RADIUS` count. Priority class first: centre (`MoveFree`, `ResizeAll`),
  then arrows and squares (`MoveAxis`, `ResizeAxis`), then rings (`TurnAxis`, `TurnView`). Within a
  class the nearest wins.
- **Draw.** X muted red, Y muted green, Z muted blue, free and view handles light grey (exact
  colours builder's choice, Problem 9). Shafts `SHAFT_WIDTH`, rings `RING_WIDTH`. A hovered handle
  is brighter and 1 pt thicker. While `active` is `Some`, draw only that handle, plus, for an axis
  handle, a 1 pt line through the pivot along its axis in its colour (the look of
  `modeling/view.rs:795-809`). Nothing moves on its own (Reduce motion needs nothing extra).
- **Drag maths** (`drag`), with `start.pivot`, `start.orientation` and the axis `w` in world:
  - `MoveAxis`: if the angle between `w` and the view direction (`pivot - camera.position`) is
    under `FACING_LIMIT_DEG` (or over 180 minus it), return the screen-projected result that
    `anywhere(Move, Some(w), at - start.at, ...)` gives. Otherwise take the point on the line
    `pivot + s*w` closest to the mouse ray, for `at` and for `start.at`; return
    `Move(w * (s_now - s_start))`.
  - `MoveFree`: hit the plane through `pivot` square to `camera.forward()` with the rays for `at`
    and `start.at`; return the difference. A ray parallel to the plane gives `Move(ZERO)`.
  - `TurnAxis` / `TurnView`: `c` = projected pivot; `d = angle(at - c) - angle(start.at - c)`
    (screen angles, `atan2(y, x)` with screen y down), wrapped to -π..π. Axis `w` (`TurnView`:
    `-camera.forward()`). `sign = +1` if `w · (camera.position - pivot) >= 0`, else `-1`.
    `angle = -d * sign`. Result `Turn { axis: w, angle }`. (A ring seen face-on: moving the mouse
    anticlockwise on screen turns anticlockwise as seen.)
  - `ResizeAxis`: `u` = the axis' screen direction (unit). `s(p) = (p - c) · u`. If
    `|s(start.at)| < 1.0` the factor is 1. Else `f = max(s(at) / s(start.at), 0.01)`. Result
    `Resize { orientation, factor: ONE + a.unit() * (f - 1) }`.
  - `ResizeAll`: `f = exp((at.x - start.at.x) * 0.005)`; `factor = splat(f)`.
  - `snap == true` (Ctrl held) applies `snapped()`.
- **`snapped`** (P4): Move along one axis: the signed distance rounds to `SNAP_MOVE`. Free move:
  each world component rounds to `SNAP_MOVE`. Turn: angle rounds to `SNAP_TURN_DEG`. Resize: each
  factor component that is not 1 rounds to the nearest `SNAP_RESIZE`, at least `SNAP_RESIZE`.
- **`to_parts`**: Move `(T(d), IDENTITY, ONE)`. Turn: `q = Quat::from_axis_angle(axis, angle)`,
  `(T(p)·R(q)·T(-p), q, ONE)`. Resize: `R = orientation`, `S = scale(factor)`,
  `(T(p)·R·S·R⁻¹·T(-p), IDENTITY, factor)`. With `orientation == IDENTITY` this equals today's
  `drag_change` output.
- **`readout`**: Move `"Moving by {:.2} m (x {:.2}, y {:.2}, z {:.2})."` (today's words,
  `modeling/view.rs:521-527`). Turn `"Turning by {:.0}° around {X|Y|Z|the view}."` (axis named when it
  is within 1e-3 of a world or gizmo axis, else "the view"). Resize even `"Resizing to {:.0}%."`
  (today's), along one axis `"Resizing to {:.0}% along X."`.
- **`anywhere`** is `drag_change` (`modeling/view.rs:481-514`) moved without changing a number:
  Move uses metres-per-point and the axis' screen direction; Turn uses `total.x * 0.01` radians
  around the axis or `-camera.forward()`; Resize uses `exp(total.x * 0.005)`.

### 1.4 Tests (in `gizmo.rs`, `#[cfg(test)]`)

Camera for tests: `FlyCamera` at (0, 0, 10) looking along -Z, rect 800 x 600, pivot at the origin.

| Test | Asserts |
|---|---|
| `move_axis_follows_the_mouse_ray` | Mouse from the projected origin to the projection of (2, 1, 0) with `MoveAxis(X)` gives `Move` ≈ (2, 0, 0) (1e-3). |
| `move_axis_facing_the_camera_falls_back` | `MoveAxis(Z)` gives the same `Change` as `anywhere(Move, Some(Z), ...)`. |
| `move_free_stays_on_the_view_plane` | Result · `camera.forward()` ≈ 0 and the projected end point is under the mouse (1 pt). |
| `turn_ring_follows_the_mouse` | `TurnAxis(Z)`, mouse a quarter turn anticlockwise on screen around the pivot: angle ≈ +90° about +Z; clockwise: ≈ -90°. |
| `turn_view_uses_the_view_direction` | `TurnView` axis ≈ (0, 0, 1). |
| `resize_axis_is_a_screen_ratio` | Twice as far along the X arrow: factor (2, 1, 1); past the pivot: x factor is 0.01. |
| `resize_all_matches_today` | 100 pt right: factor `exp(0.5)` on all three. |
| `snapping` | Move 0.26 m along X gives 0.3; free (0.26, 0.04, -0.13) gives (0.3, 0.0, -0.1); 37° gives 30°; factor 1.26 gives 1.3; 0.02 gives 0.1. |
| `hit_radius_is_eight_points` | 7.9 pt from the X arrow shaft hits `MoveAxis(X)`; 8.1 pt misses. |
| `centre_beats_arrows_beats_rings` | A point within 8 pt of the centre and an arrow returns the centre handle; within 8 pt of an arrow and a ring returns the arrow. |
| `only_allowed_handles_hit` | With `turn_axes: [false, true, false]`, a point on the X ring returns None. |
| `size_is_fixed_on_screen` | The X arrow tip is 90 ± 0.5 pt from the projected pivot with the camera 10 m and 40 m away. |
| `to_parts_matches_drag_change` | For Move/Turn/Resize with orientation IDENTITY, `to_parts` equals the old `drag_change` numbers for the same input (golden values written in the test). |
| `readouts` | "Moving by 1.20 m (x 1.20, y 0.00, z 0.00)." and "Turning by 30° around Y." exactly. |

Done when: 1. the 14 tests pass; 2. nothing outside `gizmo.rs` (and `main.rs`'s `mod` line, and
`Screen`'s move or re-export) changed.

---

## Step 2: Model mode uses the gizmo for its models

Files: `modeling/mod.rs`, `modeling/view.rs`, `modeling/panels.rs`, `modeling/keys.rs`,
`app.rs` (one field).

1. **State.** Add `pub gizmo: gizmo::GizmoState` to `EditorApp` (`app.rs`), default
   `Space::World`, not saved (P10). Extend `modeling::Drag` (`modeling/mod.rs:179-186`) with
   `pub start: Option<gizmo::DragStart>` (None for drag-anywhere).
2. **Pivot and orientation.** Pivot: `model_pivot()` (`modeling/mod.rs:963-987`), unchanged.
   Orientation: World → IDENTITY; Local → the active model's `transform.rotation` (whole models
   and Edit shape alike).
3. **Allowed handles** (Move, Turn, Resize tools only; no gizmo for other tools): Move →
   `move_axes, move_free`; Turn → `turn_axes: [true; 3], turn_view`; Resize →
   `resize_axes, resize_all`. The gizmo shows in whole models with models picked, and in Edit
   shape with points picked (P5).
4. **Input** (`model_drag_input`, `modeling/view.rs:421-453`): every frame, while no drag runs,
   set `self.gizmo.hovered = gizmo::hit(...)` at the hover position. On `drag_started_by(Primary)`:
   hit-test at `press_origin()`. A hit starts a `Drag` with `start = Some(DragStart{..})`. No hit
   starts today's drag-anywhere `Drag` (`start = None`), byte-for-byte today's code. During the
   drag: with `start` Some, `change = gizmo::drag(view, start, pointer, ctrl)`; with None,
   `change = gizmo::anywhere(...)` from `total` (Ctrl also snaps it). Then
   `let (op, turn, size) = change.to_parts(pivot); self.transform_picked(&before, op, turn, size);`
   and `self.message = change.readout()`.
5. **End.** `finish_model_drag` (`modeling/view.rs:456-478`) is unchanged: one
   `Snapshot::models(drag.before)` per drag, labels "Moved/Turned/Resized {what}".
6. **Hover word.** While a handle is hovered and no drag runs, the status bar shows its
   `Handle::name()` plus the drag hint (builder's wording), so each handle state has a word.
7. **Draw.** In `draw_model_overlay` (`modeling/view.rs:656-810`), after the picked outlines,
   call `gizmo::draw` with `hovered` and the active handle. The axis line block (795-809) stays
   for drag-anywhere drags kept to an axis.
8. **Tool options.** `model_tool_options` (`modeling/panels.rs:74-101`), Move/Turn/Resize branch:
   after "Keep to" and the four axis buttons, add a separator, "Space", and two selectables
   "World" / "Local" bound to `self.gizmo.space`, with hover texts (builder's wording; "Local
   uses the picked thing's own turn.").
9. **Hint.** `model_hint` (`modeling/keys.rs:240-242`): Move/Turn/Resize text becomes
   "Drag a handle, or drag anywhere   Ctrl: snap   Inspector: keep to X, Y or Z   G / R / S: move, turn, resize".
   (Changed after the final review: the part "Inspector: keep to X, Y or Z" now reads
   "Strip above the view: keep to X, Y or Z"; see docs/decisions-log.md.)

Tests (in `modeling/view.rs` tests, plus one app test):
- `gizmo_drag_is_one_history_step`: an `EditorApp` with one cube picked, tool Move; start a
  handle drag on `MoveAxis(X)`, update twice, finish: the cube moved along X only, History grew
  by exactly 1, Ctrl+Z puts the cube back. (Split the egui-free parts of `model_drag_input` into
  `model_drag_begin(at, screen)`, `model_drag_update(at, ctrl, screen)` so the test can drive them;
  names builder's choice.)
- `drag_anywhere_is_unchanged`: the same drag started away from every handle gives the same
  `transform` as the old formula for that `total` (golden values).
- `local_space_uses_the_active_model_turn`: a model turned 90° about Y, Local, `MoveAxis(X)` moves
  it along world -Z.

Done when: 1. the three tests pass; 2. G, R, S, the Axis strip and drag-anywhere behave as
before (manual check: drag in empty space with Axis X moves along X); 3. one History line per drag.

---

## Step 3: the things layer: objects, character place, bones in Model mode, scene list, Inspector rows, Sculpt ground in Model

Files: new `apps/terraforge/src/things.rs` (declared in `main.rs`); `modeling/mod.rs`,
`modeling/view.rs`, `modeling/panels.rs`, `modeling/keys.rs`; `characters/mod.rs`,
`characters/view.rs`, `characters/panels.rs`; `project/sections.rs`, `project/tests.rs`;
`timeline/mod.rs`; `layout.rs`; `app.rs`; `mode_panels.rs` (comment only);
`crates/tf_scatter/src/placements.rs`.

### 3.1 The character's place

- In `characters/mod.rs`:
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
  pub struct CharacterPlace { pub position: Vec3, pub turn: f32 /* degrees about +Y */, pub size: f32 /* 1 = as imported */ }
  ```
  Add `pub place: Option<CharacterPlace>` to `CharacterDoc` (`characters/mod.rs:104-115`).
  `position` is where the model's own origin goes, the same meaning as `tf_timeline::Place`
  (`place_matrix`, `characters/mod.rs:346-352`).
- New `pub fn character_home(&self) -> tf_timeline::Place`: `CharacterDoc.place` as a `Place`
  when Some; else `Place { position: self.character_offset(), turn: 0.0, size: 1.0 }`.
- `character_placement()` (`characters/mod.rs:585-590`): the Timeline place when it gives one (as
  today), else `place_matrix(&self.character_home())`. With `place == None` this is exactly
  today's `Mat4::from_translation(self.character_offset())`.
- `default_place()` (`timeline/mod.rs:365-371`) returns `self.character_home()`.
- `frame_character()` (`characters/mod.rs:593-605`): frame the mesh bounds' eight corners moved by
  `character_placement()`.
- Characters mode uses the placement matrix instead of the offset: in `character_input`
  (`characters/view.rs:363-367`), `marker_input` and `bone_input`, world point = `placement *
  model point`, model point = `placement.inverse() * world point`; the same in
  `draw_character_overlay` (`characters/view.rs:558-559`). `render_art.rs:1246,1297,1341` keep
  `character_offset()` (icon framing, not the scene).
- `replace_character` (`characters/mod.rs:389-411`) builds the new doc with `place: None` (step 4
  changes this for Model mode).
- Save: in `project/sections.rs` `characters::Saved` (564-571) add
  `#[serde(default)] place: Option<CharacterPlace>`; write it in `save` and read it in `load`.
  Undo: it is part of `CharacterDoc`, so `Snapshot::characters` covers it.

### 3.2 Placed objects

Add to `Placements` (`crates/tf_scatter/src/placements.rs`):
`pub fn get_mut(&mut self, id: u64) -> Option<&mut Instance>`. After any change set
`self.scatter.objects_dirty = true`.

### 3.3 `things.rs`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Thing { Model(u64), Object(u64), Character, Bone(usize) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThingPlace { pub position: Vec3, pub turn: Quat, pub size: Vec3 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moves { pub moves: bool, pub turns: bool, pub turns_freely: bool,
                   pub resizes: bool, pub resizes_per_axis: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoPart { Models, Objects, Characters, Timeline }

impl EditorApp {
    pub fn thing_place(&self, t: Thing) -> Option<ThingPlace>;
    pub fn set_thing_place(&mut self, t: Thing, p: ThingPlace);  // Inspector rows
    pub fn thing_moves(&self, t: Thing) -> Moves;
    pub fn thing_name(&self, t: Thing) -> String;
    pub fn thing_undo_part(&self, t: Thing) -> UndoPart;
    pub fn picked_things(&self) -> Vec<Thing>;       // active first
    pub fn active_thing(&self) -> Option<Thing>;
}
```
Names, helpers and the drag struct are builder's choice; the behaviour below is not.

| Thing | Place read | Place write | Moves | Name | Undo part (Model mode) |
|---|---|---|---|---|---|
| `Model(id)` | `transform` translation, rotation, scale | as `transform_picked` does (`modeling/mod.rs:1002-1007`) | all true | model name | Models |
| `Object(id)` | position `i.position(&terrain)`, turn `from_rotation_y(i.yaw)`, size `splat(i.scale)` | x, z from position; `sink -= new.y - old.y` (P2; a negative sink lifts it); yaw from the turn's Y part; `scale` from size.x, at least 0.01 | moves, turns, resizes; not `turns_freely`, not `resizes_per_axis` | `target_name(&Target::Object(id))` (`timeline/mod.rs:387-400`) | Objects |
| `Character` | `character_home()`: position, `from_rotation_y(turn)`, `splat(size)` | `CharacterDoc.place = Some(..)`; size at least 0.01 | as Object | `character_name()` | Characters |
| `Bone(b)` | joint world position (`placement * pose world`), turn `placement rotation * bone world rotation`, size ONE | see 3.6 | turns, turns_freely; moves only when `reach_of` is `Shift` (root) or `Limb` (hand, foot) (`characters/view.rs:287-307`); no resize | the bone's `label` | Characters |

### 3.4 Pick state

Add to `ModelDoc` (`modeling/mod.rs:21-36`), all restored by `Snapshot::models`:
```rust
pub picked_character: bool,
pub picked_bone: Option<usize>,      // Pending Q1
pub picked_ground: bool,             // Pending Q2
pub active_thing: Option<Thing>,     // the last clicked; the first in the list after a box pick
```
- Models keep `picked`/`active` (unchanged). Objects use the shared `selection`
  (`ItemKind::Object`), so Scene and Model share object picks. Model-mode picks change only
  `selection.items`; `selection.ground` is left as it is.
- `picked_things()` = `active_thing` first (if still picked), then models (`picked_ids()`), then
  objects (`selection.ids(Object)` that still exist), then `Character` if `picked_character` and
  a character exists, then `Bone(b)` if `picked_bone` is valid. Filter out things that no longer
  exist.
- A bone pick is always alone: picking a bone clears models, objects, character and ground picks
  (it keeps `picked_character` true so bones stay drawn; `picked_things()` then returns only the
  bone). Any other pick clears `picked_bone`.
- After every pick step and after undo or redo (`after_history_step`, `app.rs:535-549`, when
  `changed.models`), set `chars.selected_bone = models.doc.picked_bone` (Pending Q1).
- One pick is one History step. The snapshot holds `models` and, when objects change,
  `selection` (one `Snapshot { models, selection, .. }`). Label "Picked {what}" ("Picked nothing"
  when empty).

### 3.5 Picking in the 3D view (Model mode)

In `model_input` (`modeling/view.rs:169-199`):
- **Click** with Select, or with Move/Turn/Resize when not on a handle: nearest hit along the
  mouse ray among: models (`ray_face` on `world_meshes()`, today's code), placed objects (their
  Library mesh `asset.mesh` triangles moved by `instance.transform(&terrain)`, or their bounds box
  when the mesh has no triangles; exact or bounds is builder's choice, design section 6, as long
  as a click on a visible building picks it), and the character (`ch.deformed(Some(&view_pose))`
  positions moved by `character_placement()`, with `ch.mesh.indices`). Make `ray_triangle`
  (`modeling/view.rs:92-113`) reachable from `things.rs` (`pub(crate)` or move it). Shift adds,
  as today. When the character is picked, a click within 12 points (`PICK_RADIUS`) of a bone line
  picks that bone, before the mesh test. A click on nothing picks nothing (unless Shift).
- **Box pick** (`box_pick`, `modeling/view.rs:331-363`): models as today; objects by
  `i.position(&terrain)` and the character by its placement's origin projected inside the box.
  Shift adds, Ctrl takes away, for every kind. `active_thing` = the first picked in list order.
- In Edit shape (`doc.editing`) picking is today's points/edges/faces code, unchanged.

### 3.6 Changing picked things

- **Pivot**: mean of `thing_place().position` of `picked_things()` (models: translation, as
  today). In Edit shape, today's `model_pivot`.
- **Orientation**: World → IDENTITY. Local → `thing_place(active_thing).turn`.
- **Allowed handles** from all picked things' `Moves` (P3):
  Move → `move_axes`, `move_free` if all move. Turn → `turn_axes = [f, true, f]`,
  `turn_view = f`, where `f` = all `turns_freely`. Resize → `resize_axes` if all
  `resizes_per_axis`, `resize_all` if all resize. If any picked thing is yaw-only, the Turn ring
  axis is world up in both spaces (P3).
- **Drag-anywhere** with a yaw-only thing in the pick: Turn turns around world up and Resize is
  even, whatever the Axis strip says (P3). Otherwise exactly as today.
- **Applying a `Change`** (each frame, from the state at drag start):
  - Models: `transform_picked(&before, op, turn, size)` via `change.to_parts(pivot)`.
  - Object: `new = op.transform_point3(old_position)`; x, z = new; `sink = old_sink - (new.y - old.y)`;
    `Turn` adds `angle * axis.y.signum()` to yaw (only when the axis is within 1e-3 of ±Y); `Resize`
    multiplies `scale` by `factor.x`.
  - Character: same rules on `CharacterDoc.place` (turn in degrees).
  - Bone `b` (pose = `CharacterDoc.pose` at drag start, or rest): `R` = placement rotation, `s` =
    placement size. Turn: `pose.rotate_world(skel, b, R⁻¹ * q * R)`. Move root:
    `pose.local[b].translation += R⁻¹ * d / s`. Move hand/foot: target = start joint world
    position + `d`, in model space, then `ik::reach_two_bone(&mut pose, skel, b, target, None)`
    (`crates/tf_anim/src/ik.rs:12-58`). Write `CharacterDoc.pose`. The rig's rest pose never
    changes.
- **One drag = one History step**, pushed on release if anything changed. The snapshot holds the
  start copy of every part the picked things touch (`models`, `objects`, `characters`). Label
  "{Moved|Turned|Resized} {what}": the name for one thing, else counts ("2 models and 3
  objects"); wording builder's choice. Set `models.committed = models.doc` after pushing, and make
  `commit_model_edits` (`modeling/mod.rs:422-433`) return while a things drag runs.
- Edit shape drags keep step 2's path (`models.drag`) unchanged.

### 3.7 Bones in Model mode

When `picked_character` is true and the character is rigged, draw its bones in
`draw_model_overlay` with today's look (`characters/view.rs:615-627`: 2 pt lines, joint dots, the
picked bone 4 pt in the accent colour), using `character_placement()`. Gizmo for a picked bone:
Turn → rings (all three) and view ring; Move → arrows and centre dot only for root, hands and
feet; other bones with Move, and any bone with Resize, show no gizmo, and a drag says "This bone
can only be turned. Pick the root, a hand or a foot to move it." (builder's wording).

### 3.8 Keys in Model mode (`modeling/keys.rs`)

- G, R, S, K, A, X/Delete, Shift+D, E, I, M, J, Ctrl shortcuts, Enter, Tab: unchanged code.
- Esc (`Cancel`, 157-172) and Alt+A (`None`, 190-195) in whole models: "Picked nothing" now
  clears every pick (models, objects, character, bone, ground) as one step (P8). In Edit shape:
  unchanged.
- X/Delete, A, Shift+D, Ctrl+C/V, Ctrl+J, F act on models only, as today.
- Tab (`toggle_edit_shape`, `modeling/mod.rs:551-570`): when no model is active but an object,
  the character or a bone is picked: `self.message = "Edit shape works on models. Use Make an
  editable copy first."` and nothing else happens.

### 3.9 "In the scene" list (`modeling/panels.rs` `model_list`, 23-72)

Heading "In the scene". Groups, each with a small heading:
1. **Models**: today's rows (Shown/Hidden toggle, click, Shift+click), unchanged.
2. **Objects**: one row per placed object, text `thing_name(Object(id))`. Click picks it (Shift adds).
3. **Character**: one row with `character_name()`, when a character exists. When it or a bone is
   picked, its bones follow as rows indented one level, in skeleton order, text = bone `label`.
   Clicking a bone row picks the bone.
4. **Ground**: one row "Ground". Click sets `picked_ground = true` and clears other picks
   (Pending Q2).
Every row click is one pick step (3.4). Empty groups show a weak one-line note (builder's
wording). `layout.rs` `scene_list` (671-675) is unchanged (it already calls `model_list` in Model
mode). Update the comment in `mode_panels.rs:27` ("the model list" → "the In the scene list").

### 3.10 Inspector rows (`modeling/panels.rs` `model_inspector`, 103-155)

Order: PaintTexture tool → today; preview pending → today; tool Sculpt → `self.sculpt_panel(ui)`
then stop; then `add_shape_section` (today); then by `active_thing()`:
- `Model` with an active model → today's Whole models / Edit shape sections.
- `Object(id)`: name (label); Place x, y, z (m), Turn (°, the yaw), Size (x); "Stand on ground"
  (sets `sink = 0`); "Make an editable copy" (below).
- `Character`: name (label); position x, y, z (m); turn (°); size (x); "Stand on ground" (sets
  `position.y = ground(x, z) - mesh_min_y * size`); "Go to Characters mode" (`set_mode(Mode::Characters)`;
  rigging and clips stay there).
- `Bone(b)`: the bone's label and its three angle sliders: move the "Picked bone" block of
  `pose_section` (`characters/panels.rs:422-477`) into `pub(crate) fn picked_bone_section(&mut
  self, ui, skel, current: &Pose, b: usize)` and call it from both places. It keeps
  `track_slider` undo (one step per slider drag, `Snapshot::characters`).
- `picked_ground` → a note ("The ground is shaped with Sculpt ground.", builder's wording) and a
  button "Sculpt ground" that sets `self.tool = Tool::Sculpt`.
- Nothing → today's hint, reworded to "Pick something in the In the scene list or with the Select
  tool to change it." (builder's wording).
- DragValue rows: one History step per drag (or per typed value), like `timeline_drag`
  (`timeline/mod.rs:253-286`): store the start copy on `drag_started`, push on release.
  Object rows use `Snapshot::objects`, character rows `Snapshot::characters`. Ranges: size 0.01 to
  1000; turn unlimited (shown in degrees).
- **Make an editable copy**: one step (`model_step`, `Snapshot::models`, label "Made an editable
  copy of {name}"). Mesh: `tf_model::import::from_triangles` (step 4) is not there yet in this
  step, so this button is added in step 4 (see 4.4). In step 3 the object Inspector shows every
  row except this button.

### 3.11 Sculpt ground in Model mode

- `Mode::tools()` Model (`layout.rs:101-109`): append `Tool::Sculpt` after `Tool::PaintTexture`.
- `tool_options` (`layout.rs:703-752`): add `Tool::Sculpt if self.mode == Mode::Model =>
  ui.label(self.brush.mode.help())` before the Model catch-all at line 710.
- `inspector` (`layout.rs:889`): Model mode goes to `model_inspector`, which shows
  `sculpt_panel` for Sculpt (3.10).
- Painting: `sculpt_input` (`viewport.rs:262-361`) already runs in every mode when the tool is
  Sculpt; `model_input` ignores Sculpt (`_ => {}`, `modeling/view.rs:197`). Same undo
  (`Snapshot::heights` per stroke), same options, same `[` `]` brush keys.
- Tool shelf hover card: in Model mode Sculpt ground says "No number key in this mode." instead
  of "Key: 2" (`layout.rs:632`) (Pending Q3).

### 3.12 Tests for step 3

| Where | Test | Asserts |
|---|---|---|
| `tf_scatter` | `get_mut_changes_one_object` | Changing `yaw` through `get_mut(id)` changes only that instance; unknown id gives None. |
| `things.rs` | `object_height_moves_sink` | Move (0, 1, 0) gives `sink` -1 above flat ground; move (3, 0, 0) on a slope keeps `sink`. |
| `things.rs` | `object_turns_around_up_only` | `thing_moves(Object)` has `turns_freely == false`, `resizes_per_axis == false`; a Y turn of 30° adds 30° to yaw. |
| `things.rs` | `mixed_picks_show_what_all_can_do` | Model + object picked: Turn allowed is `[false, true, false]`, no view ring; Resize allows only `resize_all`. |
| `things.rs` | `group_turns_around_the_mean` | Two objects 2 m apart turned 180° about Y swap places. |
| `things.rs` | `object_pick_is_shared_and_one_step` | Picking an object in Model mode puts it in `selection`; one Ctrl+Z empties both the pick and `selection`. |
| `things.rs` | `bone_pick_is_alone` | Picking a bone with a model and an object picked leaves only the bone in `picked_things()`; `chars.selected_bone` equals it; undo restores both. |
| `things.rs` | `character_place_drives_placement` | With `place` None, `character_placement()` equals the old translation; with a place turned 90°, a model point (1, 0, 0) lands at position + (0, 0, -1)·size. `default_place()` equals the place. |
| `things.rs` | `turning_a_bone_changes_only_the_pose` | A bone turn changes `CharacterDoc.pose.local[b].rotation`, leaves the skeleton's rest untouched, one History step. |
| `things.rs` | `edit_shape_on_an_object_says_why` | Tab with only an object picked sets the exact message and does not enter Edit shape. |
| `project/tests.rs` | add to `change_everything` / `check_everything` | A character place round-trips through save and open. |
| `project/tests.rs` | `old_character_json_has_no_place` | A character.json written without `place` loads with `place == None`. |
| `layout.rs` (or `app.rs`) tests | `number_keys_keep_their_tools` | In Model mode keys 2..7 pick Select, Move, Turn, Resize, Knife, Paint texture; in Terrain mode 2 picks Sculpt ground. |
| `mode_panels.rs` | existing three tests | Still pass. |

Done when: 1. the tests pass; 2. in Model mode a building (placed object), the character and its
bones can be picked and moved with the gizmo, each drag one History line; 3. Sculpt ground is the
last tool in Model's shelf and works as in Terrain mode.

---

## Step 4: bringing models in, with the `tf_model::import` converter and tests

Files: new `crates/tf_model/src/import.rs` (`pub mod import;` in `crates/tf_model/src/lib.rs`);
`modeling/mod.rs`, `modeling/panels.rs`; `characters/mod.rs`; `layout.rs`; `app.rs`.
`tf_model` must not depend on `tf_anim` (`crates/tf_model/Cargo.toml:8-18` keeps it a
dev-dependency only).

### 4.1 Converter

```rust
/// Triangles to an editable mesh: points closer than MERGE_DISTANCE merged, smooth shading,
/// one material slot per distinct colour ("Colour 1", "Colour 2", ... in first-seen order).
pub const MERGE_DISTANCE: f32 = 0.0001;
pub fn from_triangles(positions: &[Vec3], colours: &[[f32; 3]], indices: &[u32]) -> Mesh;
```
- Merge: points within `MERGE_DISTANCE` of an earlier kept point become that point (first kept
  wins; a grid of `MERGE_DISTANCE` cells and their neighbours keeps it fast; method builder's
  choice).
- One `Face` per triangle (`Face::new(vec![a, b, c])`, same winding), `smooth = true`, UVs zero.
  Triangles with fewer than 3 different points after merging are dropped (P6). Indices out of
  range are skipped.
- Material: the colour of the triangle's first corner (exact `f32` equality); slot
  `MaterialSlot { name: "Colour N", color: [r, g, b, 1.0], node_material: None }`. With
  `colours` empty or shorter than `positions`, every face uses one slot "Colour 1" with the
  default slot colour `[0.8, 0.8, 0.8, 1.0]` (P6).
- `loose_edges`, `seams`, `sharp` empty.

Tests in `import.rs`:

| Test | Asserts |
|---|---|
| `two_triangles_share_their_edge` | A quad as 2 triangles with 6 separate corners gives 4 points, 2 faces. |
| `merge_distance` | Points 0.00005 m apart merge; 0.0002 m apart stay two. |
| `a_cube_comes_in_closed` | 12 triangles, 36 corners: 8 points, 12 faces, `check::check_mesh` reports no points on top of each other and no holes. |
| `one_slot_per_colour` | Two red and one blue triangle: slots "Colour 1" (red) and "Colour 2" (blue); faces point at the right slot. |
| `faces_are_smooth` | Every face has `smooth == true`. |
| `collapsed_triangles_are_dropped` | A triangle whose corners merge to two points is not in `faces`. |
| `no_colours_gives_one_slot` | Empty `colours`: one slot "Colour 1", colour `[0.8, 0.8, 0.8, 1.0]`. |

### 4.2 Bring in (Model mode)

New on `EditorApp` (in `modeling/mod.rs`; names builder's choice):
`pub fn bring_in_model(&mut self, path: &Path, shape_only: bool)` and
`pub fn bring_in_model_dialog(&mut self, shape_only: bool)` (rfd, title "Bring in a model",
filter `tf_anim::import::EXTENSIONS`).
1. `tf_anim::import::load(path)` (`crates/tf_anim/src/import/mod.rs:68`). On error:
   `"Could not open {path}: {e}."` to the status bar and the Notices list (as `import_model`,
   `characters/mod.rs:435-439`).
2. **Rigged and not `shape_only`** → the character:
   - New `CharacterDoc` as `replace_character` builds it today (`characters/mod.rs:390-402`: step
     `Pose`, `skeleton_from_file`, rest pose), plus `place`: the old `CharacterDoc.place` if it
     was Some; else standing on the ground in front of the camera: spot = `new_model_spot()`
     (`modeling/mod.rs:521-531`, make it `pub(crate)`), `position = spot - (centre_x, min_y,
     centre_z)` of the mesh bounds, turn 0, size 1.
   - Pick it: `picked_character = true`, `active_thing = Character`, other picks cleared.
   - **One** History step holding `characters`, `models` and `selection` (start copies). Label
     "Brought in {name}". Stays in Model mode; the camera does not move. Timeline tracks are not
     touched (Place and Pose tracks stay).
   - Refactor `replace_character` so Characters mode keeps today's behaviour (switch to
     Characters mode, frame the character) and Model mode can skip both; how is builder's choice.
   - Status: `"{name} is now the character. Ctrl+Z brings back the old one."` when a character
     was there before; else `"Brought in {name} as the character. Ctrl+Z undoes it."` (builder's
     wording). Then the import notes, joined with spaces. Then, after step 7 lands, the count of
     ignored Pose-key bone names (7.6).
3. **Not rigged, or `shape_only`** → a Model-mode model:
   - `mesh = tf_model::import::from_triangles(&ch.mesh.positions, &ch.mesh.colors, &ch.mesh.indices)`.
   - `Model::new(&clipboard::unique_name(&ch.name, &doc.list.names()), mesh)`, translation =
     `new_model_spot()` lifted by `-min_y`, as `add_shape` does (`modeling/mod.rs:533-549`).
   - Pick it (`picked = {id}`, `active = id`, `active_thing = Model(id)`, other picks cleared).
     One step holding `models` and `selection`. Label "Brought in {name}". Status
     `"Brought in {name}. Ctrl+Z undoes it."` plus the import notes.
4. File menu (`layout.rs`): in the `file_menu_shows(&[Mode::Model])` block (492-506), before the
   export button: "Bring in a model..." (hover: "A .glb, .gltf, .fbx or .obj file. A model with a
   skeleton becomes the character; others become models you can edit.") and "Bring in as a shape
   only..." (hover: "Brings in only the shape, as a model you can edit, even if the file has a
   skeleton."). The existing "Open a model..." (350-356) stays as it is in every mode.
5. Drag and drop (`handle_dropped_models`, `app.rs:755-780`): in Model mode, every supported
   file goes to `bring_in_model(path, false)`, in drop order, each its own step (P12). Other modes:
   unchanged.

### 4.3 Tests (app)

| Test | Asserts |
|---|---|
| `bring_in_an_obj_makes_a_model` | Write a small OBJ to a temp folder; bring it in: one new model, picked and active, standing on the ground; one Ctrl+Z removes it. |
| `bring_in_a_rigged_glb_replaces_the_character` | Build `tf_anim::samples::Sample::Person.build()`, rig it (`rig::fit_markers`, `rig.rs:202`, then `Character::rig`, `character.rs:134`, as `crates/tf_anim/tests/rigging.rs` does), write `tf_anim::export::to_glb` (`export.rs:137`) to a temp file, give the old character a place, bring the file in: it is the character, rigged, at the old place, picked, mode still Model; one Ctrl+Z brings the old character back. |
| `shape_only_keeps_the_character` | Same file with `shape_only`: a new model, the character unchanged. |

### 4.4 Make an editable copy (objects)

The button from 3.10, now built: mesh = `from_triangles` of the Library asset's `mesh.vertices`
positions and colours and `mesh.indices` (`crates/tf_assets/src/mesh.rs:7-19`); transform from
`instance.placement(&terrain)` (position, rotation including slope lean, size)
(`placements.rs:47-60`); name `unique_name(asset name)`; picked and active (P9). One step
(`Snapshot { models, selection }`), label "Made an editable copy of {name}". Test
`editable_copy_keeps_the_shape`: the new model has the asset's triangle count (after merging,
`mesh.triangle_count()` equals the asset's non-degenerate triangle count) and its translation
equals the instance position.

Done when: 1. the 10 tests pass; 2. Palace Levy (.gltf) brought in from Model mode becomes the
character with 23 bones, its notes ("Textures are not shown yet.") in the status bar.

---

## Step 5: the Characters mode Pose tool gizmo

Files: `characters/view.rs`, `characters/panels.rs`, `characters/mod.rs`, `app.rs` (Tool help text).

- **Click** with the Pose tool still picks the bone (`bone_input`, `characters/view.rs:486-488`).
- **Gizmo** on the picked bone (`chars.selected_bone`), drawn in `draw_character_overlay` when
  the tool is Pose and no preview shows: rings (three axes and the view ring) on any bone; arrows
  and the centre dot also on the root (`Reach::Shift`) and hands and feet (`Reach::Limb`). Other
  bones show no arrows. Pivot: the bone's joint in world space. Orientation: World → IDENTITY;
  Local → placement rotation * bone world rotation. Space comes from `self.gizmo.space`.
- **Drag start**: hit-test the gizmo first at `pick_point` (`characters/view.rs:19-26`). A hit
  starts `chars.drag = Some(Drag { before: doc.clone(), label: "Turned the {bone}" | "Moved the
  {bone}", what: DragWhat::Bone(b), moved: false })` and keeps the `DragStart`. No hit → today's
  bone-line IK drag, unchanged (`characters/view.rs:473-527`). If a clip is showing, both say
  today's message (`characters/view.rs:476-478`) and do not drag.
- **Drag update**: from the start pose apply the `Change` exactly as 3.6 does for bones (Ctrl
  snaps). `finish_drag` (`characters/view.rs:530-541`) is unchanged: one `Snapshot::characters`.
- **Tool options** (`character_tool_options`, `characters/panels.rs:120-122`): Pose text becomes
  "Drag a hand or foot and the arm or leg follows. Drag any other bone to point it. Click a bone
  for handles: rings turn it." then the World / Local choice.
- **Tool help** (`app.rs:107`): "Click a bone to pick it and show its handles. Drag a hand or foot
  to make it reach."

Tests (`characters/view.rs`): `pose_gizmo_handles_follow_reach` (root and a hand allow arrows and
rings; an upper arm allows rings only); `gizmo_turn_is_one_step` (turning the picked bone 30°
about X changes that bone's local rotation, one History line, Ctrl+Z restores);
`ik_drag_is_unchanged` (a drag starting on a hand's bone line away from the gizmo gives the same
pose as `ik::reach_two_bone` to the same target, with `place == None`).

Done when: 1. the tests pass; 2. dragging a bone line still does today's IK drag.

---

## Step 6: Animate tool shelf, gizmo keys on Place tracks

Files: `layout.rs`, `mode_panels.rs`, `app.rs`, `viewport.rs`, `select_tool.rs`, `things.rs`,
`timeline/mod.rs`, `timeline/inspector.rs`, `timeline/overlay.rs` or `modeling/view.rs` (drawing).

1. `Mode::tools()` (`layout.rs:118`): `Self::Animate => &[Tool::Look, Tool::Select, Tool::Move,
   Tool::Turn, Tool::Resize]`. Keys 1-5 follow from `Tool::key` (Look 1, Select 2, Move 3, Turn 4,
   Resize 5).
2. `Mode::panels()` Animate (`mode_panels.rs:109-112`): `tool_shelf: true, timeline: true`.
   The test `a_mode_with_tools_shows_the_tool_shelf` now covers Animate.
3. **Keys** in `timeline_keys` (`app.rs:1006-1036`, which runs only when no text field has focus
   and the right mouse is up, `app.rs:924-926`): G → Move, R → Turn, S → Resize. Today Animate
   uses Space, Left, Right, Home, End, K and Delete; none of G, R, S is taken, so nothing changes
   meaning.
4. **Input routing** (`viewport.rs:36-40`): in Animate mode call the things-layer input (the same
   function Model mode uses for Select/Move/Turn/Resize, with an `animate` flag) instead of
   `select_input`. Look keeps today's camera behaviour.
5. **What can be picked in Animate**: the character and placed objects (click and box, as 3.5).
   A click on a Model-mode model picks nothing and says "Models don't move on the Timeline yet."
   Bones are not pickable until step 7. Joint markers are not shown.
6. **Esc** in Animate with Select/Move/Turn/Resize picks nothing (things), one step (P14). In
   `select_shortcuts` (`select_tool.rs:558-568`) skip the `select_nothing` branch in Animate so
   Esc is handled once.
7. **Where things stand in Animate**: the Place track wins (as today, `timeline/mod.rs:328-333`
   and `show_objects`). `thing_place` in Animate reads the Place track value at `t` when the target
   has a track, else `home_place` (`timeline/mod.rs:375-384`).
8. **A gizmo or drag-anywhere change on the character or an object** writes a key at `t` on its
   Place track (`TrackKind::Place`), making the track if it has none, named as
   `add_place_track` / `add_object_track` do ("{name}: position", `timeline/mod.rs:582-590,
   622-628`), status "Added {name}: position." before the readout. Base = the track's value at
   `t`, else `home_place`. Move changes `position`; Turn adds degrees to `turn` (not wrapped);
   Resize multiplies `size` (at least 0.05 and at most 20, the Inspector's limits,
   `timeline/inspector.rs:499`). Key time is fixed at drag start, and starting a drag pauses
   playback (P7). Each frame rebuilds the keys from the start copy of the sequence.
   **One drag = one History step**: `Snapshot::timeline(start copy)`, label "{Moved|Turned|Resized}
   {what} at {secs(t)}". `CharacterDoc.place` and the objects' stored places are not changed.
9. **Tool options**: Move/Turn/Resize use `model_tool_options` (already routed for non-Model
   modes, `layout.rs:743`); Select shows "Click the character or a placed object, or drag a box.
   Shift adds, Ctrl takes away." in Animate (builder's wording).
10. **Drawing**: the gizmo and the character's pick (bones are drawn only from step 7) over the
   view in Animate; objects' picks already show through `draw_selection`
   (`select_tool.rs:346`), which draws in every mode.
11. **Messages**: `add_object_track`'s and the "Picked object position" button's "Pick one placed
   object with the Select tool in Scene mode first." (`timeline/mod.rs:607-608`,
   `timeline/inspector.rs:835`) become "Pick one placed object with the Select tool first."

Tests (`things.rs` or `timeline/mod.rs`):

| Test | Asserts |
|---|---|
| `animate_shows_its_tools` | `Mode::Animate.tools()` is the five tools; `panels().tool_shelf` is true. |
| `moving_the_character_in_animate_keys_it` | No tracks; Move the character 2 m along X at t = 1 s: a track "{name}: position" exists with one key at 1.0 whose position is home + (2, 0, 0); `CharacterDoc.place` unchanged; History grew by 1; Ctrl+Z removes the track. |
| `resize_keys_size` | Resize an object 2x: its Place key at `t` has `size` 2 × the base. |
| `a_second_drag_replaces_the_key` | Two drags at the same `t` leave one key. |
| `models_are_not_picked_in_animate` | Clicking a model gives the exact message and picks nothing. |

Done when: 1. the tests pass; 2. Animate shows the Tool shelf; 3. Space, arrows, Home, End, K,
Delete work as before.

---

## Step 7: `TrackKind::Pose`, `PoseKey`, `Blend`, sampling, panel and Inspector, exports, tests

Files: `crates/tf_timeline/src/{sequence.rs, pose.rs, lib.rs, unity.rs}`,
`crates/tf_timeline/tests/timeline.rs`, `crates/tf_export/src/{timeline.rs, tests.rs}`,
`apps/terraforge/src/timeline/{mod.rs, inspector.rs, panel.rs, render.rs}`, `things.rs`,
`modeling/view.rs` (bone drawing in Animate), `modeling/mod.rs` (4.2 status line).

### 7.1 Data (`crates/tf_timeline/src/pose.rs`)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoneKey {
    pub rotation: Quat,                  // local rotation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation: Option<Vec3>,       // local translation, only for bones with no parent
}

/// One pose on a Pose track: bones by NAME, so keys survive a re-import with the same names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PoseKey { pub bones: std::collections::BTreeMap<String, BoneKey> }

impl PoseKey {
    /// Every bone of the skeleton (P13).
    pub fn from_pose(skel: &Skeleton, pose: &Pose) -> PoseKey;
    /// `base` with each named bone set; returns the pose and how many names the skeleton lacks.
    pub fn apply(&self, skel: &Skeleton, base: &Pose) -> (Pose, usize);
}
impl Blend for PoseKey { /* below */ }
```
- `apply`: start from `base` (or rest when `base.local.len() != skel.len()`); for each name found
  by `skel.find(name)` (`crates/tf_anim/src/skeleton.rs:51`) set `local[i].rotation`, and
  `local[i].translation` when `translation` is Some and the bone has no parent. Names not found
  are ignored and counted.
- `Blend::blend(a, b, t)`: for a name in both: shortest-path slerp of rotations (flip `b` when
  the dot product is below 0), lerp of translations (if one side has none, the other's value). A
  name in only one key keeps that key's value.
- Export from `lib.rs`: `pub use pose::{BoneKey, PoseKey};`.

### 7.2 Track kind (`sequence.rs`)

```rust
/// A character's bone turns over time.
Pose { target: Target, keys: Channel<PoseKey> },
```
Add it after `Scene` in `TrackKind` (`sequence.rs:75-88`). It is a new serde variant only, so
sequences saved before load unchanged.

**Every exhaustive `match` on `TrackKind` in the workspace (10), and its new arm:**

| # | Where (7fd16ba) | New arm |
|---|---|---|
| 1 | `Track::key_times`, `sequence.rs:101-110` | `TrackKind::Pose { keys, .. } => keys.times().collect()` |
| 2 | `Track::key_count`, `sequence.rs:112-119` | `keys.len()` |
| 3 | `Track::remove_item`, `sequence.rs:122-131` | `keys.remove(index).is_some()` |
| 4 | `Track::move_item`, `sequence.rs:135-149` | `keys.move_key(index, time)` |
| 5 | `Track::set_ease`, `sequence.rs:152-160` | `keys.keys.get_mut(index).map(|k| &mut k.ease)` |
| 6 | `Track::ease_of`, `sequence.rs:162-169` | `keys.keys.get(index).map(|k| k.ease)` |
| 7 | `Sequence::sample`, `sequence.rs:339-363` | `if let Some(v) = keys.sample(time) { out.poses.push((target.clone(), v)) }` |
| 8 | `unity::to_json`, `crates/tf_timeline/src/unity.rs:134-176` | `TrackKind::Pose { .. } => {}` (skipped) |
| 9 | `track_section`, `apps/terraforge/src/timeline/inspector.rs:469-521` | Pose section (7.4) |
| 10 | `track_help`, `apps/terraforge/src/timeline/panel.rs:629-640` | `"Pose: the character's bone turns, keyed when you turn a bone in Animate mode."` |

Wildcard matches that compile unchanged and need no arm: `Sequence::track_for`
(`sequence.rs:271-277`, so Place/Clips lookups never return a Pose track), `cameras`/`scene_track`
`matches!` (257, 267), `set_key_now` (`timeline/inspector.rs:767-776`), the lane drawing `_ =>`
(`timeline/panel.rs:525-566`, which already draws keys, ease and drag for any key track),
`uses_character` (`timeline/render.rs:387-391`), `focus_camera`/`key_camera`
(`timeline/mod.rs:520-536`), `tf_export` `camera_at` (`timeline.rs:169-172`), `export_scene.rs`
missing-object filter (480-486), and the `if let` uses listed in research Q4.

Also in `sequence.rs`:
- `Sample` (189-199) gains `pub poses: Vec<(Target, PoseKey)>` (it derives `Default`; nothing
  builds it literally).
- New `pub fn pose_track_for(&self, target: &Target) -> Option<&Track>`.

### 7.3 Playback (`timeline/mod.rs` `show_timeline_at`, 318-335)

`edited` = `CharacterDoc.pose` (when its length matches) or rest. If `sample.poses` has an entry
for `CHARACTER`, `base = key.apply(skel, &edited).0`, else `base = edited`. When there is a pose
key or any playing clip, `show.pose = character_pose(&ch, &base, playing)`
(`crates/tf_timeline/src/pose.rs:8-24`). So clips playing at that time still override the bones
they animate. Render out (`render_movie_frame`, `timeline/render.rs:335-337`) uses the same
function.

### 7.4 Bones in Animate (`things.rs`)

- With the character picked in Animate, its bones draw (3.7's look) at the shown pose and
  placement; clicking within 12 points of a bone line picks it (alone).
- Turning (Turn) or moving (Move, root and hands/feet only) a bone writes the whole pose at `t`
  on the character's Pose track. Base pose = the Pose track value at `t` applied over `edited`,
  else `edited`, else rest; never motion from clips. The gizmo's change goes on that base (3.6
  bone rules); the key is `PoseKey::from_pose(skel, &new_pose)`. If the character has no Pose track,
  make one named "{name}: pose", status "Added {name}: pose.". One drag = one
  `Snapshot::timeline`, label "Posed the {bone} at {secs(t)}". Key time and pause as P7.
- If a playing clip has a track for that bone name with weight above 0 at `t`, the status adds
  "A clip moves this bone here, so the clip wins while it plays."
- `CharacterDoc.pose` is not changed in Animate.

### 7.5 Inspector (`timeline/inspector.rs` `track_section`, 469-521)

Pose arm: a weak line "{n} bones keyed at the play head." (or "No key at the play head." when
`keys.sample(t)` is None), and "Turn a bone with the Turn tool in the 3D view to key the pose
here." (builder's wording). Keys, ease and Remove work through `item_section` (220-285) and the
Advanced section (522-538), as for Place tracks. No new "Add a track" button.

### 7.6 Exports and status

- **Unity** (`export_timeline`, `timeline/render.rs:382-441`): `to_json` skips Pose tracks (arm 8);
  when the sequence has a Pose track, the success message adds " Pose tracks are not sent to Unity
  yet."
- **Whole-scene glTF** (`crates/tf_export/src/timeline.rs` `bake`, 133-150): skip a character only
  when it has neither a clips track nor a Pose track (`pose_track_for`). Per frame,
  `base = PoseKey::apply(&sample pose key, skel, &c.base).0` when the sample has one, else
  `c.base`; then `character_pose(c.character, &base, playing)` as today. Update the module doc
  line "every bone of every character that has clip strips" to "...clip strips or a Pose track".
- **Replacing the character** (4.2): count the distinct bone names in the character's Pose keys
  that the new skeleton lacks; when above 0, the status adds "{n} bone names in Pose keys are not
  on this character, so those keys are ignored." (builder's wording).

### 7.7 Tests

| Where | Test | Asserts |
|---|---|---|
| `tf_timeline/src/pose.rs` | `from_pose_then_apply_round_trips` | `apply(from_pose(skel, p), rest)` equals `p` (rotations 1e-5, root translation). |
| same | `apply_ignores_and_counts_unknown_names` | A key with one unknown name returns count 1 and changes no bone for it. |
| same | `blend_slerps_and_lerps` | Halfway between 0° and 90° about X is 45°; root translation halfway; a bone only in `a` keeps `a`'s value. |
| `tf_timeline/tests/timeline.rs` | `pose_track_key_operations` | `key_times`, `key_count`, `remove_item`, `move_item`, `set_ease`, `ease_of` work on a Pose track like a Place track. |
| same | `pose_track_samples_into_poses` | `sample(t).poses` has one entry for the target, blended between two keys. |
| same | `old_sequences_still_load` | A JSON string of a sequence with Camera, Place, Clips and Scene tracks written before this change deserialises and equals the built sequence. |
| same | `pose_tracks_round_trip_json` | A sequence with a Pose track serialises and loads equal. |
| `tf_timeline` (unity) | `unity_skips_pose_tracks` | `to_json` of a sequence with only a Pose track has empty `objects` and `characters`. |
| `tf_export/src/tests.rs` | `pose_track_is_baked` | A rigged character with a Pose track and no clips track gets rotation channels on the keyed bone's node. |
| app | `turning_a_bone_in_animate_keys_the_pose` | Pick the character and a bone in Animate, turn it: a "{name}: pose" track with one key at `t`; `CharacterDoc.pose` unchanged; one Ctrl+Z removes the track; at `t` the shown pose has the turned bone. |
| app | `clips_win_over_pose_keys` | With a clip playing that animates the bone, `show_timeline_at` shows the clip's rotation for that bone. |

Done when: 1. the tests pass; 2. the success example in design section 1 works end to end:
Palace Levy brought in, placed beside a building, bones turned, place and bone turns keyed in
Animate, played back.

---

## Step 8: docs

The docs already describe the finished feature (written ahead of the code on 2026-12-18):
docs/GIZMOS.md, docs/MODELING.md, docs/TIMELINE.md, docs/CHARACTERS.md, the roadmap in
docs/DESIGN.md. In step 8:
1. Check each statement in those files against the built code; fix any that differ.
2. Update `docs/UI-RULES.md` "Panels each mode shows": Model scene list "yes (In the scene list)";
   Animate Tool shelf "yes".
3. Update `docs/EXPORT-SCENE.md`'s list of what the timeline moves: bones of a character with a
   Pose track.
4. Add a CHANGELOG.md entry ("Added: shared gizmos ...") and rewrite docs/handoff.md.

Done when: every sentence in those docs matches the code.

---

## How each anti-goal is protected

| Anti-goal (design section 2) | Protected by |
|---|---|
| Breaking drag-anywhere Move/Turn/Resize | A drag starts the gizmo only when it begins on a handle (hit test first); otherwise today's code path runs with today's maths moved unchanged into `gizmo::anywhere`. Tests `to_parts_matches_drag_change`, `drag_anywhere_is_unchanged`. |
| Breaking the Axis strip | Stays in `model_tool_options`; still steers drag-anywhere; World/Local is added after it, not instead. |
| Breaking G/R/S | `modeling/keys.rs:100-102` untouched; Animate gains the same three keys where none was used. |
| Breaking Pose-tool IK dragging | Bone-line drags run today's `bone_input` code; only the offset becomes the placement matrix, equal to today's when `place` is None. Test `ik_drag_is_unchanged`. |
| Breaking any existing shortcut | No key string changes (`Tool::key` untouched); Sculpt ground added last; Model keys unchanged except Esc/Alt+A clearing the new pick kinds too; Ctrl+R and other Ctrl shortcuts are key presses, Ctrl-snap only applies during a mouse drag. Test `number_keys_keep_their_tools`. |
| A busy, loud gizmo | One gizmo for the tool in use; muted colours; 2 pt shafts, 1.5 pt rings; only the active handle while dragging; no motion. |
| More than one undo step per drag, or picks that skip History | Every drag pushes once on release; every pick goes through `model_step` or a combined snapshot. Tests in steps 2, 3, 5, 6, 7. |
| Breaking files saved before | `#[serde(default)] place` on `Saved`; `TrackKind::Pose` is a new variant only. Tests `old_character_json_has_no_place`, `old_sequences_still_load`. |
