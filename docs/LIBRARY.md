# Library: keeping models in order and sending them to Unity

The Library is the object drawer on the left (trees, plants, rocks and your own models), with
search, folders, tags and favourites added, and the **Prepare models** tool (key 3 in Scene mode)
for detail levels, mesh clean-up and sending models to a Unity project.

## Finding models

- **Search names, tags and folders**: type part of a name, a tag or a folder.
- **Favourites**: shows only favourites. Right-click a model and pick **Mark as favourite**;
  favourites show a small "fav" mark.
- The folder and tag lists under the search box narrow the drawer further. **Clear** shows
  everything again.
- Right-click a model for **Move to folder** and favourites.

## Placing a model

Drag a model from the drawer onto the ground. It lands where you let go, standing on the ground.
Ctrl+Z undoes it. The scatter brush works as before.

## Prepare models (key 3)

Click models in the drawer to choose them (Ctrl+click adds more). The inspector on the right shows:

1. **Folder and tags.** Pick a folder or make one (a slash makes a folder inside a folder), and add
   tags like `pirate`. Click a tag to take it off.
2. **Detail levels (LODs).** Pick a ready-made set: One level, Gentle, Balanced (the usual
   choice) or Far scenery. A picture of each level and its triangle count shows before anything is
   sent. **Show edges** draws the triangles. **Advanced: set the levels by hand** lets you change
   how much each level keeps and when Unity switches to it.
   If a model can't lose more triangles without changing shape (a plain box, for example), its
   levels keep more than asked and a note under the pictures says so.
3. **Clean up the mesh.** Each step shows what it would change first (points and triangles before
   and after); nothing changes until **Apply**. **Take off** goes back to the model without that step.
   - **Merge close points**: points closer than the merge distance become one point. Fixes seams
     and makes the detail levels hold their shape.
   - **Remove loose parts**: removes pieces smaller than a share of the model's size (default 2%),
     like a stray triangle floating next to it.
   - **Recalculate normals**: works out light direction again. Smooth shading up to an angle,
     and optionally turns faces to point outward.
   Clean-up steps are kept in `library.json`; your model file is never changed.
4. **Prepare for games: Send to Unity.** Pick the Unity project folder once. **Check what will be
   written** lists the files and writes nothing. **Send to Unity** writes them (see below).

Every change in the Library (folders, tags, favourites, levels, clean-up) can be undone with the
Undo button or Ctrl+Z.

## Where things are kept

- `models/library.json`, next to your models folder: folders, tags, favourites, detail level
  settings and clean-up steps for each model.
- The Unity project folder is remembered with the app's settings.

## What Unity gets

`<Unity project>/Assets/TerraForge/Library/`:

| file | contents |
|---|---|
| `terraforge-library.json` | the list of models (format below) |
| `<folder>/<Name>/<Name>_LOD0.glb`, `_LOD1.glb`, ... | one mesh per detail level, clean-up applied |

The TerraForge companion package (`unity/com.terraforge.companion`, needs glTFast) turns each
model into `<folder>/<Name>/<Name>.prefab` with a LOD Group, using the shared
`TerraForge Objects` material (shader `TerraForge/Plants`, vertex colour, sway off). It does this by
itself when the files arrive, or by hand in **TerraForge > Open TerraForge window > Library models > Make prefabs now**.
Tags, the category and "Favourite" become asset labels, so `l:pirate` in the Project window finds
those prefabs. Sending again replaces the files and prefabs of the models sent.

### terraforge-library.json (format `terraforge.library`, version 1)

```json
{
  "format": "terraforge.library",
  "version": 1,
  "axes": "TerraForge axes: metres, +Y up, right-handed. ...",
  "assets": [
    {
      "key": "builtin:pine_tree", "name": "Pine tree", "category": "Trees",
      "folder": "", "tags": [], "favourite": false, "height": 9.1,
      "prefab": "Pine tree/Pine tree.prefab",
      "material": { "name": "TerraForge Objects", "shader": "TerraForge/Plants",
                    "vertex_colours": true, "two_sided": true, "sway": 0.0, "material_file": "" },
      "lods": [
        { "file": "Pine tree/Pine tree_LOD0.glb", "triangles": 74, "keep_percent": 100.0, "screen_height": 0.5 },
        { "file": "Pine tree/Pine tree_LOD1.glb", "triangles": 33, "keep_percent": 45.0, "screen_height": 0.2 },
        { "file": "Pine tree/Pine tree_LOD2.glb", "triangles": 25, "keep_percent": 20.0, "screen_height": 0.03 }
      ]
    }
  ]
}
```

- Paths are relative to the folder holding the JSON. `folder` uses `/`; empty means the top.
- `key` is stable across sessions (`builtin:...` or `file:<path>`).
- `screen_height` is Unity's `LOD.screenRelativeTransitionHeight`: a level is drawn until the model
  is smaller than this share of the screen height. Values always go down; below the last one Unity
  hides the model.
- `triangles` is the count actually written, which can be more than `keep_percent` asks for (see above).
- Meshes are binary glTF 2.0 like the placed-objects export: `POSITION`, `NORMAL`, `COLOR_0`,
  32-bit indices. Colour is in the vertices, so the material must use vertex colour.
- Axes: glTFast negates X when it loads glTF, which is exactly the rule Unity = (-x, y, z), so no
  extra turn is needed.
- A reader should refuse a different `format` or a `version` above 1.

Source of truth: `crates/tf_assets/src/unity_library.rs` (files),
`unity/com.terraforge.companion/Editor/LibraryImporter.cs` (Unity side). Change this note with them.

## Words used

- **LOD (level of detail)**: a simpler copy of a model that Unity draws when it is far away, so the
  scene runs faster. A LOD Group switches between the copies by on-screen size.
- **Triangle**: the flat pieces a model's surface is made of. Fewer triangles draw faster.
- **Normals**: the direction each point faces, used for lighting. Wrong normals make a model look
  dark or blotchy.
- **Loose part**: a piece of a model that doesn't touch the rest.
- **Clean-up**: steps that fix a mesh without changing your model file.
