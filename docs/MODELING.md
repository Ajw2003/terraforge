# Modeling

TerraForge's modeling works like Blender's for low and medium poly game
models: crates, props, buildings, rocks, simple characters. This page covers
the editor's **Model** mode first, then the `tf_model` crate, which holds all
the modeling work with no UI.

Units and axes match the rest of TerraForge: metres, right-handed, Y up.

## Model mode in the editor

Pick **Model** at the top. Help > Guides > **Make a game prop** walks through
a whole prop step by step.

- **In the scene list (left):** everything you can change here, under
  **Player** (always first; the character is its body, and a rigged
  character's bones show under it while it or a bone is picked; see
  docs/PLAY-MODE.md, "The player"), **Groups** (your own folders, see
  "Groups" below), **Models**, **Objects** (trees, rocks and buildings placed
  from the Library or by scattering), **Sounds**, **World** (Terrain, Sky and
  weather, Look and each lake or river; a click opens Scene mode with it
  picked) and **Ground**. Click a row to pick just it,
  **Ctrl+click** (Cmd on a Mac) to add it or take it out, and **Shift+click**
  to pick every row from the last one clicked down or up to it (a group's
  row in that run brings what it holds). A bone row and the Ground row are
  always picked on their own.
- **Finding things** (`apps/terraforge/src/hierarchy.rs`): **Search the scene**
  at the top shows only rows whose name has what you type (Esc empties it),
  in Model and Scene mode alike, and **All, Player, Models, Objects, Sounds
  and World** under it show only that kind. Each row has a small picture of
  its kind. Picking a thing in the 3D view opens the groups it is in and
  scrolls its row into view.
- **Right-click a row** for what you can do with it: **Rename** (F2, models),
  **Duplicate** (Ctrl+D or Shift+D, models), **Delete** (Del; models, objects and
  sounds, one Ctrl+Z), **Frame in the view** (F), **Group** (Ctrl+G) and
  **Open its Logic**. A group's row has Rename, Duplicate, Delete and Frame.
  **Double-click** a thing's row to frame it; F frames the player, an
  object or a sound when it is what the Inspector shows.
  - ![A model row's right-click menu](scene-list-menu.png)
- **Prefabs:** right-click a model, object, sound, group or the player and
  pick **Save as prefab** (also in a group's Inspector and the player's).
  The prefab keeps everything inside: each model's shape, modifiers,
  materials, painting, physics and Logic rules with their values, each
  object's place, turn, size, physics and rules, sounds with their files,
  inner groups, and for the player its values and body. It is saved as
  `prefabs/<name>.tfprefab` beside the program, so every scene can use it.
  The **Prefabs** tab beside the Library lists them with a search box and
  folder chips: drag a tile onto the ground for a copy, or double-click it
  for a copy in the middle of the view (one Ctrl+Z). A copy is a group with
  the prefab's mark and a blue name; its Inspector says which prefab it came
  from. A scene keeps a copy of each prefab its copies use, so it opens on
  another computer. Right-click a tile to place one, pick its copies or
  delete it (it moves to `prefabs/deleted`).
  - ![The Prefabs tab with a Cube prefab and its copy in the scene list](prefab-drawer.png)
- **Linked copies:** a copy follows its prefab until something in it is
  changed here; where the copy stands, and its name, are its own. A changed
  copy gets an orange dot on its prefab mark. Right-click it, or look in its
  Inspector, for **Apply to the prefab** (the prefab takes the change, and
  so does every copy that still followed it; copies changed on their own
  keep their change), **Revert to the prefab** (throw the change away, in
  the same place) and **Unlink from the prefab** (a plain group). Ctrl+Z
  undoes each in the scene; Apply's change to the prefab file stays.
  A tile's right-click menu has **Export...** to save a `.tfprefab` file
  for another computer; **Import...** in the drawer, or dropping the file
  on the window, adds it there (the same prefab is updated, not doubled).
  - ![A changed copy's right-click menu with Apply, Revert and Unlink](prefab-copy-changed.png)
- **Hiding:** the eye at the start of every model, object, sound and group
  row hides it in the 3D view while you work, so it is out of the way and
  can't be clicked or box-picked. A hidden row is greyed out, and so is
  everything in a hidden group. **H** hides everything picked; **Alt+H**
  shows everything again (one Ctrl+Z each). Hiding is for editing only:
  hidden things still play, still have physics and still go out in every
  export. A thing hidden with its own eye stays hidden when its group is
  shown again. Hidden objects and sounds are saved in models.json
  (`groups.hidden`); a model keeps its own `visible` flag.
  - ![The In the scene list with eyes: Ball 3 and Pine tree 2 hidden and greyed, three balls picked with Ctrl+click](scene-list-eyes.png)
    (Drawn by `cargo test -p terraforge scene_groups::picture -- --ignored`.) Picking anything other than the Ground row
  drops the ground pick.
- **Groups:** folders in the In the scene list that hold models, placed
  objects, placed sounds and other groups (up to 8 deep). A thing in a group
  is listed in it and no longer under its kind. A group is only a folder:
  making, nesting, ungrouping or deleting it never moves anything, so
  physics, Play, the Logic graph and the Timeline see the same things as
  before. Design: [design/2026-12-20-scene-groups-design.md](design/2026-12-20-scene-groups-design.md).
  - ![The In the scene list with a group picked: Balls holds 12 models, 4 of them in Back row, and the Inspector shows the group](scene-groups.png)
    (Drawn by `cargo test -p terraforge scene_groups::picture -- --ignored`, with no graphics card, so the 3D view is empty.)
  - **Make one:** pick things and press **Ctrl+G**, **Group the picked
    things** at the top of the list, or **Group** in the Inspector. Things
    that share a name start make "Ball group"; others "Group 1". **New
    empty group** makes one to fill later.
  - **Pick it:** click its row to pick everything in it, so Move, Turn and
    Resize change it as one, around its middle (one Ctrl+Z). Click a thing
    in the 3D view to pick just that thing; **Ctrl+click** adds just that
    thing or takes it out, also inside a group; **Shift+click** a thing in a
    group to add its whole group, and Shift+click again for the group
    around that one. With the Select tool (Q), drag a box to pick everything
    in it (Shift adds, Ctrl takes out). The Inspector shows "In the group ..." with **Pick the
    whole group** for a thing in a group.
  - **Organise:** drag a row onto a group's row to put it in, between rows to
    put it there, or onto **Drop here to take it out of its group** (shown
    while dragging) or a row under Models, Objects or Sounds to take it out.
    Dragging a picked row takes every picked row. Double-click a group's
    name to rename it. The arrow opens or shuts a group; that is saved with
    the scene but is not a History line.
  - **Show or hide:** the group's Shown/Hidden hides everything in it in the
    3D view and stops it being clicked there. Each thing keeps its own
    Shown, so one hidden on its own stays hidden. Play and exports are
    unchanged by hiding.
  - **Inspector for a group:** name, what it holds, Hide or Show, **Ungroup**
    (Ctrl+Shift+G: the folder goes, everything stays), **Duplicate** (copies
    its models into a new group just after it; placed objects and sounds are
    not copied, as Duplicate copies models only), **Delete** (the group and
    everything in it, one Ctrl+Z), Paste settings onto its models, and
    Export its models.
  - **Exports:** the model export (.fbx and .glb) writes each group as an
    empty parent named after it, at the middle of its models, with each
    model under it at the same world place, so Unity's Hierarchy shows the
    same folders. The whole-scene .glb puts grouped placed objects under a
    node named after the group inside `Objects`. Godot, Unreal and USD
    exports stay flat.
  - Groups are saved in the scene file's models section (`models.json`,
    fields `groups` and `shut_groups`); files from before have none. Code:
    `apps/terraforge/src/scene_groups.rs` and `scene_groups/`.
- **Tools (left):** Look around (left drag turns around the models), Select,
  Move, Turn, Resize, Knife, Paint texture and Sculpt ground. Move, Turn and
  Resize show handles on what is picked (see [GIZMOS.md](GIZMOS.md)), and
  dragging anywhere else still works and can keep to X, Y or Z in the strip
  above the view. Sculpt ground works as in Terrain mode; it has no number
  key here (its hover card says "No number key in this mode.").
- **Inspector (right):** Add a shape, then the active thing (the one you
  clicked last; after a box pick, the first in the list):
  - a model: **Whole models** (name, place, turn and size, shading,
    modifiers, material slots, copy, export, checks) or **Edit shape** (pick
    points, edges or faces; shape tools; UV map);
  - a placed object: name, place, turn, size, **Stand on ground** and
    **Make an editable copy** (a new model with the same shape, at the
    object's place, slope lean included, picked, so you can edit it);
  - the character: name, position, turn, size, **Stand on ground** and **Go
    to Characters mode** (rigging and clips stay there);
  - a bone: its three angle sliders;
  - the ground: a note and a **Sculpt ground** button.

  For a placed object, the character or a bone, each drag of a number is
  one History line, and so is each typed number: the line is made when you
  press Enter or leave the box, not at every key. A model's place, turn and
  size boxes also wait until you stop typing. Size goes from 0.01 to 1000.
  Turn has no limit and does not jump back when it passes half a turn.
- **Previews:** Extrude, Inset, Bevel, Loop cut, Subdivide and Merge touching
  show the result first. Change the amounts, then **Apply** (Enter) or
  **Cancel** (Esc).
- **Undo:** every step, including picking, is in the one History with the
  rest of the scene (Ctrl+Z, Ctrl+Y). One drag is one step.
- **Copy and paste:** Ctrl+C / Ctrl+V copy whole models, or picked parts in
  Edit shape (they land where they were, also in another model). A pasted or
  duplicated model keeps everything the original had: shape, materials,
  shading, modifiers, place, physics, game rules and painting. **Copy
  settings** takes the ticked modifiers, materials, shading, place, turn or
  size from one model onto every picked model.
- **Export:** File > Export models for Unity (.fbx), or the Inspector
  buttons (.fbx, .glb, and .obj with Settings > detail Full), save the picked
  models (all if none are picked) with modifiers applied in `exports/`.
  **Put it at 0 0 0 in the file** (on at first) moves the export so the
  middle of its base sits at 0 0 0; several models keep their places
  relative to each other. Untick it to keep scene positions.

Keys that work: Q / W / E / R / T (select, move, turn, resize, or all three
handles at once, as in Unity), X (handles follow the world or the picked
thing's turn), Z (handles in the middle or on the origin of the thing picked
last), Tab (edit shape), K (knife), A and Alt+A (all, none), Ctrl+I
(invert), Ctrl+L (linked), Ctrl+E, I, Ctrl+B, Ctrl+R (extrude, inset, bevel,
loop cut), M (merge), J (connect), Delete, Shift+D (duplicate), Ctrl+J
(join), Ctrl+T (triangulate), Shift+N (point faces outside), F (show
picked). G says where Move went. While dragging: Ctrl goes in steps, Shift
gives fine control, X / Y / Z keep to an axis (Shift+X / Y / Z to the flat
plane across it) and Esc or a right click puts it back. See
[GIZMOS.md](GIZMOS.md). A, Delete, Shift+D, Ctrl+C, Ctrl+V, Ctrl+J and F
work on models only. In whole models, Esc and Alt+A pick nothing, of any kind, as
one History line. Tab with no model picked, but a placed object, the
character or a bone picked, says "Edit shape works on models. Use Make an
editable copy first." and stays in whole models.

### Picking in the view

Click a model, a placed object or the character to pick it (Shift adds).
The Select tool picks this way, and so do Move, Turn and Resize when the
click is not on a handle. In Edit shape, a click with Move, Turn or Resize
picks nothing; use Select there.

A box (Select tool) picks a model when the middle of its bounds is inside,
a placed object when its base point is inside, and the character when the
point its place is measured from is inside. Shift adds, Ctrl takes away.

When the character is picked its bones show, and a click within 12 points
of a bone line picks that bone. A bone is always picked on its own. Esc, or
a click on empty space without Shift, picks nothing. Placed objects picked
here are the same pick as in Scene mode's Select tool.

Moving a placed object up or down changes how far it sits above or into the
ground. Placed objects and the character turn only around up and resize
only evenly. Turning a bone here changes the character's pose, the same pose
Characters mode shows. While a clip is being edited in Characters mode (the
Play and edit clips step), a bone drag or the bone's angle sliders here key
that clip at the play head instead, as posing in Characters mode does, and
the History line ends "(keyed at ... s)". In World space, a turned
model shows only the middle Resize square (see [GIZMOS.md](GIZMOS.md)).

### Bringing models in

**File > Bring in a model...**, or drop a file on the window while in Model
mode (.glb, .gltf, .fbx or .obj; several files come in one by one, each its
own step).

- **A file with a skeleton** becomes the character. It takes the old
  character's place, or stands on the ground in front of the camera if
  there was none, and is picked. You stay in Model mode and the camera does
  not move. Its timeline tracks stay. The status bar says, for example,
  "Palace Levy is now the character. Ctrl+Z brings back the old one." (or
  "Brought in Palace Levy as the character. Ctrl+Z undoes it." when there
  was no character), then any notes from reading the file. If the
  character's Pose keys name bones the new skeleton does not have, it adds,
  for example, "3 bone names in Pose keys are not on this character, so
  those keys are ignored."
- **A file without a skeleton** becomes a model you can edit: points closer
  than 0.1 mm are joined, faces are smooth, and each colour in the file
  becomes a material slot named "Colour 1", "Colour 2" and so on. It stands
  on the ground in front of the camera and is picked.
- **File > Bring in as a shape only...** always makes a model, even from a
  file with a skeleton, and leaves the character as it is.

Each bring-in is one step in History. Undoing a character bring-in also
puts back the body type picked in Characters mode and what it was showing
(the clip and its time). A file that cannot be read gives
"Could not open {file}: {reason}." in the status bar and in Notices.

The shaded view draws every shown model with its modifiers in all modes;
lines, points and picked parts are drawn only in Model mode.

Code for bringing in: `crates/tf_model/src/import.rs` (`from_triangles`
turns triangles into an editable mesh; `tf_model` does not use `tf_anim`).
Code for picking across kinds and the handles: `apps/terraforge/src/things.rs`
and `apps/terraforge/src/gizmo.rs`.

## Shapes

A `Mesh` is a list of points and a list of faces. A face can have any number
of corners (an n-gon), its own UV for each corner, a material slot and a
smooth or flat look. Edges can be marked as **seams** (where UV unwrapping
cuts) and **hard edges** (where smooth shading stops).

Starting shapes (`Primitive`): plane, cube, grid, circle, cylinder, cone,
UV ball, ico ball and ring (torus). Each has presets and comes with UVs.

## Selecting

Points, edges or faces (keys 1, 2, 3 as in Blender). Selections stay
consistent the Blender way: picking all edges of a face picks the face.
Also: all, invert, linked (whole piece), grow, shrink, edge loop and edge
ring.

## Edit tools (`ops`)

| Tool | What it does |
| --- | --- |
| Extrude | Pulls faces, edges or points out, making new sides |
| Extrude each face | Pulls each face out on its own |
| Inset | Makes a smaller face inside a face, or inside a group of faces |
| Bevel | Rounds or cuts off edges, with a width and number of steps |
| Loop cut | Cuts rings around a model, with a count and slide |
| Knife | Cuts a face along a line of points |
| Connect | Joins two points on a face with a new edge |
| Merge | Joins points at the middle, the cursor, first or last |
| Merge by distance | Joins points closer than a distance |
| Bridge | Joins two edge loops (or two faces' outlines) with a tube |
| Fill | Makes a face from an edge loop or points |
| Subdivide | Cuts faces or edges into smaller ones |
| Delete and dissolve | Removes points, edges or faces, or merges faces across an edge |
| Duplicate | Copies the selection inside the model |
| Flip and fix outside | Turns faces round, or makes them all point outside |
| Smooth, flat, auto smooth | Shading, with hard edges above an angle |
| Seams, hard edges, materials | Marks edges and sets material slots |

Every tool takes the mesh and a selection and returns the new selection, or a
plain-words error. Undo is a copy of the mesh before the step.

## Modifiers (non-destructive)

A model keeps a list of modifiers that run in order on a copy of its shape.
Each can be turned off, and **Apply** bakes the first one into the shape.

- **Mirror**: copies across X, Y or Z, joins the middle, keeps points from crossing.
- **Array**: repeats the shape in a row, with optional joining.
- **Bevel**: rounds edges sharper than an angle.
- **Subdivision**: smooth (Catmull-Clark) or simple, 1 to 4 levels. Hard edges stay sharp.
- **Solidify**: gives a sheet a thickness, with rim faces.
- **Boolean**: join, cut or overlap with another model, in world space.
- **Decimate**: fewer faces, by a ratio (keeps the outline, borders between
  materials and UV seams) or by merging flat areas.

A modifier may leave the shape with at most 200,000 faces
(`modifiers::FACE_LIMIT`). One that would pass that is held back, and the
Inspector says so under it in orange: Subdivision stops at the last level that
fits, Array makes the copies that fit, and Mirror, Bevel and Solidify are left
out. Boolean is left out when the two shapes have more than 20,000 faces
together (`BOOLEAN_FACE_LIMIT`), since it compares every face of one with the
other. Without the limit a few Subdivisions, stacked or applied and added
again, made shapes of millions of faces that took minutes to work out.

## Copy and paste

`clipboard::ModelClip` holds one of:

- **Geometry**: the selected faces in world space. Pasting into another model
  (or the same one) puts them in the same place in the world.
- **Models**: whole models with their modifiers, materials and place. Pasted
  copies get names like "Crate 2". What the scene keeps for a model by its
  id, outside `tf_model::Model` (its Physics settings, its game rules and
  its texture painting), is copied too, as `modeling::ModelExtras` beside
  the clip, and put on the new model. Duplicate does the same. Both are one
  undo step. A new part of the scene doesn't build until the test
  `every_part_of_a_scene_is_sorted_for_copied_models` says whether it keeps
  anything per model.
- **Settings**: modifiers, materials, place, turn, size and shading, picked
  one by one, applied to other models (Blender's "copy attributes").

Model mode will put a `ModelClip` on the editor's one clipboard
(docs/SELECTION.md), with models added as a selectable kind of thing, so
Ctrl+C and Ctrl+V work the same as for objects and ground. Copying between
scenes works because a clip holds plain data, not links into the scene.

## UVs

- **Smart project**: cuts the model into pieces by face direction. Good
  for hard-surface props with no seams.
- **Unwrap**: cuts along seams and lays each piece flat with little stretch
  (LSCM). Closed pieces with no seams fall back to smart project and the
  result says to mark seams.
- **Seams from islands**: marks seams where the current UV map is cut.
- Pieces are packed into the square at the same texel density, turned to
  fit, with a margin. `stretch` and `has_overlap` report problems.

## Checks

`check_mesh` finds problems that cause trouble in game engines and says what
each one means in plain words: edges with more than two faces, faces turned
the other way to their neighbours (only the odd ones out are named),
inside-out pieces, zero-area faces, loose points, points on top of each other
and bent faces. Each finding names the fix the editor offers. The panel also
lists holes (edges with one face) with Show and Fill the holes; holes are
fine on flat parts like leaves, so they are not counted as a problem.

## Export

- **glTF binary (.glb)**: one node per model with its place, turn and size,
  one sub-mesh per material slot (in slot order), normals that follow
  smooth, flat and hard edges, and UVs. Unity reads it with glTFast or
  UnityGLTF; Godot and Blender read it directly. Axes are not flipped here:
  Unity's importer turns glTF into Unity space itself (see
  docs/export-notes: Unity = (-x, y, z)).
- **FBX binary (.fbx, version 7.4)**: one model per object with its place,
  turn and size, faces kept whole (Unity cuts them into triangles), normals
  per face corner, one UV map, and one plain-colour material per slot.
  Metres and Y up are written into the file's settings, so Unity imports it
  at the right size with no extra turn and no extra package. Written without
  the closed FBX SDK, following the layout Blender's exporter uses; tests
  read it back with TerraForge's FBX reader, and Assimp reads it too.
  Unity's own importer has not been tried yet. Skeletons and animations
  are not written to FBX.
- **OBJ and MTL**: shapes, UVs and material colours in world space, for any
  other tool.

## Material slots

A `MaterialSlot` has a name, a colour and an optional `node_material` name.
The node material editor fills in that name; export writes it to the glTF
material's extras as `terraforge_material`.

## Texture painting

The Paint texture tool (key 7) paints colour, roughness, metal, height and glow onto a model in layers. See [TEXTURE-PAINTING.md](TEXTURE-PAINTING.md).
