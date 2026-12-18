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
| Pick something, then **Move** (key **G**) | Coloured arrows show: red X, green Y, blue Z. Drag an arrow to move along it. Drag the grey dot in the middle to move on the view's flat plane. |
| **Turn** (key **R**) | Rings show. Drag a ring to turn around its axis. The grey outer ring turns around the view. |
| **Resize** (key **S**) | Squares show at the arrow tips. Drag one to resize along that axis. Drag the middle square left or right to resize evenly. |
| Hold **Ctrl** while dragging | Snaps: 0.1 m, 15° or 10 %. |
| Drag anywhere that is not a handle | Works as before: Move, Turn or Resize, kept to X, Y or Z if you chose one in **Keep to**. |
| **Space: World / Local** in the strip above the view | World lines the handles up with the scene. Local lines them up with the picked thing's own turn. It starts at World each time you open the editor. |
| Point at a handle | It gets brighter and thicker, and the status bar names it, for example "Move along X". |

While you drag, only the handle you hold stays on screen, with a thin line
along its axis. The status bar shows how far, for example "Moving by 1.20 m
(x 1.20, y 0.00, z 0.00)." or "Turning by 30° around Y.".

Handles stay the same size on screen however far away the thing is. When
handles overlap, the middle one wins, then arrows and squares, then rings.

Every drag is one line in History, and Ctrl+Z undoes it. Picking is a line
in History too.

## What each thing can do

| Thing | Move | Turn | Resize |
|---|---|---|---|
| Model (Model mode) | yes | around any axis | along any axis or evenly |
| Placed object | yes; moving up or down sets how far it sits above or in the ground | around up (Y) only | evenly only |
| The character | yes | around up (Y) only | evenly only |
| A bone | only the root (moves the whole skeleton) and hands and feet (the arm or leg follows) | around any axis | no |

Placed objects and the character turn only around up and resize only evenly,
because that is all they store. When you pick several things, they move,
turn and resize together around their middle, and only the handles that all
of them can use show. For example a model and a tree together show only the
up ring and the middle square.

## Where it works

- **Model mode** is where you set up the scene. Click a model, a placed
  object or the character to pick it; Shift+click adds. The list on the left
  is called **In the scene**: Models, Objects, Character (with its bones
  under it once it is picked) and Ground. See [MODELING.md](MODELING.md).
- **Characters mode**, Pose tool: click a bone to pick it and show its
  handles. Dragging a bone line still makes an arm or leg reach, as before.
  See [CHARACTERS.md](CHARACTERS.md).
- **Animate mode** has a Tool shelf now: Look, Select, Move, Turn and Resize
  (keys 1 to 5, and G, R, S). Moving the character or a placed object there
  writes a key at the play head on its position track, and makes the track
  if it has none. Turning a bone keys the character's pose. Models do not
  move on the Timeline yet. See [TIMELINE.md](TIMELINE.md).

## Code

```
apps/terraforge/src/gizmo.rs     the handles: hit test, drawing, drag maths, snapping,
                                 readout (pure maths plus egui drawing, tested)
apps/terraforge/src/things.rs    one way to read and change any pickable thing:
                                 Thing { Model, Object, Character, Bone }, its place,
                                 what it can do, its name, and its part of the undo snapshot
apps/terraforge/src/modeling/    Model mode: picking across kinds, In the scene list, Inspector
apps/terraforge/src/characters/  the character's stored place, the Pose tool's handles
apps/terraforge/src/timeline/    Animate: keys on Place and Pose tracks
crates/tf_timeline/src/pose.rs   PoseKey (bone turns by name) and its blending
crates/tf_model/src/import.rs    from_triangles: a brought-in file becomes an editable model
```

`gizmo::drag(view, start, mouse, snap)` returns a `Change`: a move, a turn
around an axis, or a resize. `Change::to_parts(pivot)` turns it into the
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
- `thing_undo_part(thing)`: which `history::Snapshot` field holds it, so a
  drag saves that part once at the start and pushes one History line at the
  end.
- Picking: give it a ray test in the click pick and a base point for the box
  pick, store its pick in `ModelDoc` (so Ctrl+Z restores it), and add a row
  to the In the scene list.
- If it should move on the Timeline, give it a `tf_timeline::Target` and key
  its Place track the way the character and objects do.

## Not done yet

- Moving Model-mode models on the Timeline.
- Handles in Scene mode's Select tool (use Model mode to move placed objects).
- More than one character per scene.
- Editing the points and faces of a rigged character in place.
- Pose tracks sent to Unity.
