# Modeling

TerraForge's modeling works like Blender's for low and medium poly game
models: crates, props, buildings, rocks, simple characters. This page covers
the `tf_model` crate, which holds all the modeling work with no UI. The
editor's Model mode (a later change) puts these tools on the tool shelf and
in the inspector.

Units and axes match the rest of TerraForge: metres, right-handed, Y up.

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
each one means in plain words: edges with more than two faces, flipped
neighbours, inside-out pieces, zero-area faces, loose points, points on top
of each other and bent faces. Each finding names the fix the editor offers.

## Export

- **glTF binary (.glb)**: one node per model with its place, turn and size,
  one sub-mesh per material slot (in slot order), normals that follow
  smooth, flat and hard edges, and UVs. Unity reads it with glTFast or
  UnityGLTF; Godot and Blender read it directly. Axes are not flipped here:
  Unity's importer turns glTF into Unity space itself (see
  docs/export-notes: Unity = (-x, y, z)).
- **OBJ and MTL**: shapes, UVs and material colours in world space, for any
  other tool.

FBX is not written. glTF carries everything a static model needs and Unity
reads it with an official package.

## Material slots

A `MaterialSlot` has a name, a colour and an optional `node_material` name.
The node material editor fills in that name; export writes it to the glTF
material's extras as `terraforge_material`.
