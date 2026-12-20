# Gizmos: moving, turning and resizing things

**In short:** when you pick something and use Move, Turn or Resize, small
handles show on it: arrows move it, rings turn it, little squares resize it.
The same handles work on models, placed objects (trees, rocks, buildings),
the character and the character's bones, in Model, Characters and Animate
mode. Dragging anywhere else in the view still works as before.

Spec: docs/design/2026-12-18-shared-gizmos-spec.md. Design:
docs/design/2026-12-18-shared-gizmos-design.md.

## Using it

| Do this | What happens |
|---|---|
| Pick something, then **Move** (key **W**) | Coloured arrows show: red X, green Y, blue Z. Drag an arrow to move along it. Drag a small square between two arrows to move flat on those two (the square wears the colour of the axis it stands across). Drag the grey dot in the middle to move on the view's flat plane. |
| **Turn** (key **E**) | Rings show. Drag a ring to turn around its axis. The grey outer ring turns around the view. Drag inside the rings to turn freely, like rolling a ball. |
| **Resize** (key **R**) | Squares show at the arrow tips. Drag one to resize along that axis. Drag the middle square left or right to resize evenly. In World space, a turned model shows only the middle square, because a model resizes along its own axes. |
| **Move, turn and resize** (key **T**) | Every handle of the three at once, as Unity's T. Dragging away from the handles moves. |
| **Q** | The Select tool. **G** does nothing now and says where Move went. |
| Hold **Ctrl** while dragging | Goes in steps: 0.1 m, 15° or 10 %. This works for handles and for dragging anywhere. |
| Hold **Shift** while dragging | Fine control: the drag goes a tenth as far as the mouse. Let go of Shift and it carries on from there. |
| Press **X**, **Y** or **Z** while dragging | Keeps the drag to that axis, from where you pressed, even on a drag anywhere. **Shift+X / Y / Z** keeps a move or resize to the flat plane across that axis. The same key again goes back to the handle you began on. |
| **Esc** or a **right click** while dragging | Puts everything back as it was. Nothing goes into History. |
| **X** when not dragging | Swaps World and Local (Model, Animate, and Characters with the Pose or Move joint markers tool). |
| **Z** when not dragging | Swaps where the handles sit with several things picked: the **Middle** of them all, or the **Origin** of the thing picked last (Unity's Pivot / Center). Turns and resizes go around that point. |
| Drag anywhere that is not a handle | Works as before: Move, Turn or Resize, kept to X, Y or Z if you chose one in **Keep to**. |
| **Point: World / Local** and **Sit: Middle / Origin** in the strip above the view | World lines the handles up with the scene. Local lines them up with the picked thing's own turn. Both start at World and Middle each time you open the editor. Sit is not shown in Edit shape, where the handles stay in the middle of the picked points. |
| Point at a handle | It turns yellow and thicker, as in Unity, and the status bar names it, for example "Move along X: drag it. Ctrl: steps, Shift: fine, Esc: put back." |
| Click away from the handles with Move, Turn or Resize | Picks what you clicked, as the Select tool does (Model and Animate mode, not in Edit shape). |

While you drag, only the handle you hold stays on screen, with a thin line
along its axis. The status bar shows how far, for example "Moving by 1.20 m
(x 1.20, y 0.00, z 0.00).", "Turning by 30° around Y." or "Turning freely
by 42°.". A turn around
any axis that is not the world's X, Y or Z (for example a Local ring on a
turned model) reads "around the view".

Handles stay the same size on screen however far away the thing is. When
handles overlap, the middle one wins, then arrows and resize squares, then
the move squares, then rings, then the free turn inside the rings.

Every drag is one line in History, and Ctrl+Z undoes it. In Model and
Animate mode, picking is a line in History too. In Characters mode,
clicking a bone to pick it is not a History line, but it is the same bone
pick as Model mode's, so an undo there keeps them in step. Clicking a handle
without dragging keeps the bone picked.

## What each thing can do

| Thing | Move | Turn | Resize |
|---|---|---|---|
| Model (Model mode) | yes | around any axis | along any axis or evenly (evenly only in World space once it is turned) |
| Placed object | yes; moving up or down sets how far it sits above or in the ground | around up (Y) only | evenly only |
| The character | yes | around up (Y) only | evenly only |
| A joint marker (Move joint markers) | yes, along an axis, across a flat plane or freely | no | no |
| A bone | only the root (moves the whole skeleton) and hands and feet (the arm or leg follows) | around any axis | no |

Placed objects and the character turn only around up and resize only evenly,
because that is all they store. While one of them is picked:

- the Turn ring is world up, even in Local space;
- dragging anywhere with Turn turns around up, and with Resize resizes
  evenly, whatever **Keep to** says.

When you pick several things, only the handles that all of them can use
show. For example, with a model and a tree picked, Turn shows only the up
ring and Resize shows only the middle square. In Model mode they move, turn
and resize together around their middle. In Animate mode a turn or a resize
changes each thing where it stands (see [TIMELINE.md](TIMELINE.md)).

A bone that can only be turned shows no handles with Move, and no bone
shows handles with Resize. Dragging then says "This bone can only be turned.
Pick the root, a hand or a foot to move it."

## Where it works

- **Model mode** is where you set up the scene. Click a model, a placed
  object or the character to pick it; Shift+click adds, Ctrl+click adds or
  takes out just that one. The list on the left
  is called **In the scene**: Groups, Models, Objects, Character (with its
  bones under it once it is picked), Sounds and Ground. Clicking a group's
  row picks everything in it, and Shift+click on a thing in a group adds the
  whole group, so the handles move it as one (docs/MODELING.md, "Groups"). While a clip is being edited in
  Characters mode, bone drags key that clip at the play head, as posing
  there does. See [MODELING.md](MODELING.md).
- **Characters mode**, Pose tool: click a bone to pick it and show its
  handles. The handles follow the bone's joint while you drag. Dragging a
  bone line still makes an arm or leg reach, as before. While a clip is
  being edited, a handle drag keys it at the play head, like a bone-line
  drag. See
  [CHARACTERS.md](CHARACTERS.md).
- **Animate mode** has a Tool shelf now: Look, Select, Move, Turn, Resize
  and Move, turn and resize (keys 1 to 5, and Q, W, E, R, T with no Ctrl,
  Shift or Alt). A turn of the character or a placed object keys only its
  turn around up, so a free turn or an X or Z ring does nothing to them. Moving, turning or
  resizing the character or a placed object there writes a key at the play
  head on its position track, and makes the track if it has none. Turning or
  moving a bone keys the character's pose. Models do not move on the
  Timeline yet. See [TIMELINE.md](TIMELINE.md).

## Code

```
apps/terraforge/src/gizmo.rs     the handles: hit test, drawing, drag maths, snapping,
                                 readout (pure maths plus egui drawing, tested)
apps/terraforge/src/things.rs    one way to read and change any pickable thing:
                                 Thing { Model, Object, Character, Bone }, its place,
                                 what it can do, its name, its part of the undo snapshot,
                                 picking, drags, and Animate keys on Place and Pose tracks
apps/terraforge/src/modeling/    Model mode (and Animate's Select, Move, Turn, Resize):
                                 mouse input, drawing, In the scene list, Inspector
apps/terraforge/src/characters/  the character's stored place, the Pose tool's handles
apps/terraforge/src/timeline/    playing Pose tracks, the Pose track's Inspector section
crates/tf_timeline/src/pose.rs   PoseKey (bone turns by name) and its blending
crates/tf_model/src/import.rs    from_triangles: a brought-in file becomes an editable model
```

`gizmo::drag(view, start, mouse, snap)` returns a `Change`: a move, a turn
around an axis, or a resize. For the keys during a drag, call
`gizmo::drag_keys(ctx)` each frame of the drag: it gives Ctrl (`snap`),
Shift (`fine`), Esc or a right click (`cancel`) and X / Y / Z (`axis`).
Call `GizmoState::begin_steer(press)` when the drag starts and pass the
mouse through `GizmoState::steer(mouse, fine)` to get the point to hand to
`drag`; it goes a tenth as far while Shift is held. On `axis`, swap the
handle with `gizmo::switch_handle(kind, now, first, axis, plane, allowed)`
and keep the drag's press point. On `cancel`, put back the copy you saved
at the start: `things::cancel_things_drag` does this for picked things.
`Change::readout_on(handle)` gives the status bar words. `Change::to_parts(pivot)` turns it into the
matrix, turn and size that Model mode's `transform_picked` already takes.
Today's drag-anywhere maths lives beside it in `gizmo::anywhere`, unchanged.

## Making your things movable

To make a new kind of thing pickable and movable with the handles, add it to
`things.rs`:

```rust
pub enum Thing { Model(u64), Object(u64), Character, Bone(usize), /* MyThing(u64) */ }
```

Then fill in its arm in each of these:

- `thing_place(thing) -> Option<ThingPlace>`: where it is, its turn and its
  size, in world space. Return None when it no longer exists.
- `set_thing_place(thing, place)`: store a new place. Keep to what your data
  can hold (for example only a turn around up).
- `thing_moves(thing) -> Moves`: what it can do (moves, turns, turns around
  any axis, resizes, resizes along one axis). The handles shown follow this.
- `thing_name(thing)`: the name used in History and the status bar.
- `thing_exists(thing)`: whether it is still there.
- `thing_undo_part(thing)`: which `history::Snapshot` field holds it, so a
  drag saves that part once at the start and pushes one History line at the
  end. A new part also needs a field in `ThingsDrag`, filled in
  `things_drag_start` and pushed in `finish_things_drag`.
- `apply_things_change(...)`: how a drag's `Change` applies to it, starting
  from the copy saved when the drag started.
- Picking: `is_picked` and `set_picked`; give it a ray test in the click
  pick (`click_pick`) and a point for the box pick (`box_pick`, both in
  `modeling/view.rs`), store its pick in `ModelDoc` (so Ctrl+Z restores
  it), and add a row to the In the scene list.
- If it should move on the Timeline, give it a `tf_timeline::Target` and key
  its Place track the way the character and objects do.

## Not done yet

- Moving Model-mode models on the Timeline.
- Handles in Scene mode's Select tool (use Model mode to move placed objects).
- More than one character per scene.
- Editing the points and faces of a rigged character in place.
- Pose tracks sent to Unity.
