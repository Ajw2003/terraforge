# Modeling

TerraForge's modeling works like Blender's for low and medium poly game
models: crates, props, buildings, rocks, simple characters. This page covers
the editor's **Model** mode first, then the `tf_model` crate, which holds all
the modeling work with no UI.

Units and axes match the rest of TerraForge: metres, right-handed, Y up.

## Model mode in the editor

Pick **Model** at the top. Help > Guides > **Make a game prop** walks through
a whole prop step by step.

- **Models list (left):** every model. Click to pick, Shift+click to add,
  Shown/Hidden to hide one.
- **Tools (left):** Look around (left drag turns around the models), Select,
  Move, Turn, Resize and Knife. Move, Turn and Resize can keep to X, Y or Z
  in the strip above the view.
- **Inspector (right):** Add a shape, then **Whole models** (name, place,
  turn and size, shading, modifiers, material slots, copy, export, checks) or
  **Edit shape** (pick points, edges or faces; shape tools; UV map).
- **Previews:** Extrude, Inset, Bevel, Loop cut, Subdivide and Merge touching
  show the result first. Change the amounts, then **Apply** (Enter) or
  **Cancel** (Esc).
- **Undo:** every step, including picking, is in the one History with the
  rest of the scene (Ctrl+Z, Ctrl+Y).
- **Copy and paste:** Ctrl+C / Ctrl+V copy whole models, or picked parts in
  Edit shape (they land where they were, also in another model). **Copy
  settings** takes the ticked modifiers, materials, shading, place, turn or
  size from one model onto every picked model.
- **Export:** File > Export models for Unity (.fbx), or the Inspector
  buttons (.fbx, .glb, and .obj with Settings > detail Full), save the picked
  models (all if none are picked) with modifiers applied in `exports/`.
  **Put it at 0 0 0 in the file** (on at first) moves the export so the
  middle of its base sits at 0 0 0; several models keep their places
  relative to each other. Untick it to keep scene positions.

Blender keys that work: Tab (edit shape), G / R / S / K (move, turn, resize,
knife), A and Alt+A (all, none), Ctrl+I (invert), Ctrl+L (linked), E, I,
Ctrl+B, Ctrl+R (extrude, inset, bevel, loop cut), M (merge), J (connect),
X or Delete, Shift+D (duplicate), Ctrl+J (join), Ctrl+T (triangulate),
Shift+N (point faces outside), F (show picked).

The shaded view draws every shown model with its modifiers in all modes;
lines, points and picked parts are drawn only in Model mode.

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

## Copy and paste

`clipboard::ModelClip` holds one of:

- **Geometry**: the selected faces in world space. Pasting into another model
  (or the same one) puts them in the same place in the world.
- **Models**: whole models with their modifiers, materials and place. Pasted
  copies get names like "Crate 2".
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
