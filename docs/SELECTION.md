# Selection, copy and paste

**In short:** one selection and one clipboard for the whole scene. A
selection holds things (objects today; characters and cameras later) and at
most one area of ground. Copy and paste carry both together, so a hill
copies with the trees on it.

![Pasting a copied ground area: the orange tint shows where it will land](select-paste-preview.png)

## Using it

| Do this | What happens |
|---|---|
| In **Scene** mode, pick **Select** in the Tool shelf, or press **2** | Left drag now draws a selection box. |
| Drag a box over the 3D view | Selects what you can see inside the box: things, and the ground under it. Ground hidden behind a hill is left out. |
| **Shift** + drag | Adds to the selection. |
| **Ctrl** + drag | Takes away from the selection. |
| Click empty ground | Selects nothing. |
| **Drag selects** in the panel | Things and ground (default), Things only, or Ground only. |
| **Ctrl+C** or **Copy** | Copies what is selected. |
| **Ctrl+V** or **Paste** | Switches to Scene mode's Select tool. The copy follows the mouse as an orange tint and outline. Click the ground to place it; **Esc** stops. |
| **Esc** (not pasting) | Selects nothing. |

Every select, copy and paste is one line in History, and Ctrl+Z undoes it.

Placed objects picked in Model mode or Animate mode are the same pick as
here: picking an object there selects it here, and the other way round.
Those modes change only the objects in the selection; the ground area stays
as it is. See [GIZMOS.md](GIZMOS.md).
The pasted copy becomes the selection, shown in blue. While something is
selected, the status bar says what, for example "Selected: 12 objects and a ground area
of 34 x 20 m".

Pasted ground has two settings:

- **Pasted ground height:** "Match the ground there" (default) keeps the
  copied shape and raises or lowers it so its edge meets the ground where you
  paste. "Keep the copied heights" puts back the exact heights.
- **Soft edge (m):** how many metres in from the edge the paste fades into
  the old ground. 0 is a hard edge.

Ground paint (grass, dirt, rock, sand and your own layers) comes along with
the ground and fades across the same soft edge. A layer the terrain no
longer has is pasted as its first layer.

While a terrain preview (Apply / Cancel strip) is showing, selecting and
pasting wait: apply or cancel the preview first.

## Code

```
crates/tf_select                 selection, box picking, ground copy, clipboard (no UI, tested)
crates/tf_scatter/src/select.rs  placed objects (trees, rocks, your models) as selectable things
apps/terraforge/src/select_tool.rs   the Select tool: input, drawing, panel, shortcuts
apps/terraforge/src/history.rs   one undo list: Snapshot has selection and clipboard fields
                                 beside heights, paint, objects, characters and weather
```

## Making your things selectable

Implement `tf_select::SceneItems` for the list that holds your things:

```rust
impl SceneItems for MyThings {
    fn kind(&self) -> ItemKind;                                  // add a variant for a new kind
    fn positions(&self, ground: &Heightmap) -> Vec<(u64, Vec3)>; // id and base point of each thing
    fn copy(&self, ids: &[u64], ground: &Heightmap) -> Vec<(Vec2, Payload)>;
    fn paste(&mut self, items: &[(Vec2, Payload)], ground: &Heightmap) -> Vec<u64>;
}
```

- Ids must stay the same while a thing exists (a counter, not a list index).
- `copy` returns world x, z and your own data (`Payload` is `Arc<dyn Any + Send + Sync>`);
  `paste` gets the new x, z and the same data back, adds the things and returns their new ids.
- Add your list to `item_sources` and `item_sources_mut` in `select_tool.rs`, and your part
  of the undo snapshot (a field on `history::Snapshot`) to `snapshot_for_paste`, so one Ctrl+Z
  takes a whole paste back.

## Not done yet

- Delete, cut and duplicate.
- Moving the selection with handles in Scene mode. (Placed objects can be
  moved with handles in Model mode, and keyed with handles in Animate mode.)
