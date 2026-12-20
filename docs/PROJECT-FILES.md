# Scene files, saving and autosave

A scene is saved as one `.tfscene` file: the terrain and its paint, placed
objects and pools, painted plants, sky and weather, the scene look, lakes
and rivers, biome rules, the
character, models and their painted textures, the effect, the timeline, the game rules, the game's screens from Menus and HUD
(`ui/screens.json`), the sound (placed sounds,
weather sound, the sound maker's sound and every sound file used), the materials and textures the
scene uses, the Build tab's settings and icon (`build/settings.json`, `build/icon.png`;
docs/BUILD-GAME.md), and the camera and mode you were in. A built game's `game.tfgame` is the
same format with one more entry, `build/game.json`.

- **File > Save scene** (Ctrl+S) saves to the scene's file. The first time it
  asks where. **Save scene as...** (Ctrl+Shift+S) picks a new file.
- **File > Open scene...** (Ctrl+O) opens one. Dropping a `.tfscene` file on
  the window, or passing it on the command line, opens it too.
- **File > New scene** (Ctrl+N) starts a fresh scene.
- The top bar says **Saved**, **Not saved** or **Not saved yet**; hover it to
  see the file and when it was last saved or autosaved. Clicking it saves.
- Undo is not saved in the file. Opening a scene starts a fresh undo list.

Not saved in a scene: the selection, the clipboard, brush and render
settings, and window layout (those are app settings). Library folders, tags
and detail levels stay with the library itself in `models/library.json`.

## Autosave

Every **2 minutes**, if the scene changed, TerraForge writes a copy to
`autosave/<scene name>.tfscene` (or `autosave/Untitled.tfscene`) in the
folder it started in. It waits while you are in the middle of a stroke. It
also autosaves when you close the app, and before New scene or opening
another scene replaces unsaved changes; the message line says where they
went. Settings > **Autosave every** changes the minutes (0 turns it off).

An autosave never replaces your scene file. Opening one (File > **Open an
autosave...**, or **Continue** on the start card after a close with unsaved
changes) brings the changes back, marked Not saved, and Ctrl+S then saves
over the scene it is a copy of.

## The file

```
"TERRAFORGE-SCENE"  u32 format (1)  u32 entry count
per entry: u32 name length, name, u64 data length, u64 check, data
```

Numbers are little-endian. The check is FNV-1a 64 of the data, so a damaged
file is found before anything in the scene is touched. Saving writes
`<file>.saving` and renames it over the old file, so a crash mid-save keeps
the old file whole.

Entry names are `section/name`, such as `terrain/heights.bin` or
`weather/weather.json`. Most entries are JSON; the terrain's heights and
paint are raw little-endian arrays because they are large (a 1025 x 1025
terrain is about 13 MB). `scene/info.json` says which TerraForge saved the
file and, for an autosave, which scene it is a copy of.

Opening is forgiving:

- A section the file does not have (saved before it existed) starts as in a
  new scene.
- A section that cannot be read starts as in a new scene, and Notices says
  which part.
- Sections from a newer TerraForge are kept and written back on save.

Materials and textures are shared libraries in `materials/` and `textures/`.
Opening a scene adds or updates the ones it holds, by file name, and leaves
the others alone. Imported model files are copied into the scene file, so a
scene still opens on another computer; they are written back to `models/`
there if missing.

## Adding a feature to scene files

Everything lives in `apps/terraforge/src/project/`. To make a new part of
the scene save and open:

1. In `sections.rs`, add a `Section` to `SECTIONS`:

   ```rust
   Section {
       key: "looks",                 // never change once released
       what: "the scene's look",     // plain words for messages
       save: |app, out| out.json("look.json", &app.look),
       load: |app, i| {
           app.look = i.json("look.json")?;
           Ok(())
       },
       reset: |app| app.look = Default::default(),
   },
   ```

   Put it after any section it depends on (sections load in list order,
   after every section's `reset`). Use `out.put`/`i.get` for raw bytes, and
   `i.starting_with` for several files. If loading needs to rebuild meshes
   or previews, `after_scene_replaced` already calls
   `after_history_step(Changed::all())` and rebuilds the terrain mesh.
2. Make the saved types `serde::Serialize + Deserialize`, with
   `#[serde(default)]` so files from older versions still open when a field
   is added.
3. In `project/tests.rs`, change the new part in `change_everything` and
   compare it in `check_everything`. `every_part_of_a_scene_comes_back` then
   saves, opens in a fresh editor and checks it came back.

Undo needs nothing extra: save state follows the undo history, so any change
that adds an undo step marks the scene Not saved.
