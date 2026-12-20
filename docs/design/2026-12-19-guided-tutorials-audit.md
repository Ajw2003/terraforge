# Issue #67 check: every part against the guide checklist

Written 2026-12-19 with the guided tutorials (docs/GUIDES.md). Two sources:
the run-throughs, which press every button the guides name, and a read of
the code against issue #67's list. Counts from the code read come from a
search (a control with no `.note` within 12 lines of it), checked by hand
on samples, so they are close, not exact.

## Fixed in this pull request

- **Guides for every part.** 27 guides, each with a run-through; the issue's
  "built-in guide", "practice scene", "notices when a step is done",
  "first-run path" and "checked by a real run-through" items.
- **Older guides that named moved buttons**, found by the run-throughs:
  Make a game prop (Mirror is under Modifiers > Add a modifier, the export is
  under Export, the check under Check for problems, Smart project under UV
  map), Make a short shot (Key camera from this view; Export timeline for
  Unity is under Unity), Make a new terrain (Export terrain for Unity is
  under Heightmap files), Fill a world with biomes (the buttons read
  "Add Meadow valley"; Lake shore changes nothing without water).
- **Model mode with Sculpt ground picked** hides Add a shape, and arriving
  from Terrain mode keeps Sculpt ground picked. Guides that add shapes now
  say to pick Look around, and Show me where picks it.
- **Bottom bar hints**: Logic mode showed the terrain fly hint over its box
  canvas, Sound mode the same over its sound view, and Sculpt ground in
  Model mode only "fly". Each now has its own line.
- **Screen readers**: the five shared slider helpers (the label above, then
  the slider) now tie the slider to its label, in app.rs, scatter.rs,
  weather_ui.rs, look_ui.rs and sound/maker_ui.rs.

## Still open

| Part | What's missing |
|---|---|
| Effects | About 33 controls with no hover note (effects/panel.rs: Copy emitter, Start again, the fade choices, Remove, the shape list...). Glossary words: seed, burst, trail, gradient. |
| Model mode | About 28 controls with no hover note (modeling/panels.rs: the place, turn and size numbers, Remove, Apply all modifiers). Apply all modifiers replaces the mesh with no preview (it can be undone). Glossary: subdivide. |
| Texture painting | About 19 controls with no hover note (texture_paint/panels.rs: picture size, strength, the pick buttons). |
| Characters | About 9 controls with no hover note (clip_edit.rs ghost sliders, Delete). About 25 clip sheet keys (clip_edit.rs) are listed only on the sheet, not in Keyboard shortcuts. Glossary: IK and FK, ghosts. |
| Library and Prepare | 6 controls with no hover note (the category buttons, Close). Glossary: prefab. |
| Materials, Texture maker | About 8 controls with no hover note. Glossary: noise, tiling, cut out. |
| Terrain, Water, Timeline, Logic, Sound | A few controls each with no hover note. Glossary: falloff, shot, frames per second, script. |
| Sky and weather | Weather presets change everything at once with no preview (they can be undone). |
| Every part | Combo boxes, and sliders outside the shared helpers, have no name of their own for screen readers (about 35 combo boxes, most of 173 sliders). Ripples can only be tested with the 3D view drawn (the water outlines are made while drawing). |

## Unity scene import

The Unity companion's Import a scene page reads a folder with a
`scene.json` (unity/com.terraforge.companion/Editor/SceneFile.cs), and its
words say "In TerraForge, use File > Export for Unity". TerraForge has no
such menu item, and no export writes `scene.json`: the only one is the
companion's own sample scene. The whole-scene export writes a .glb, and the
terrain, water, weather, look, sound, plants, objects, timeline and effects
each have an export of their own. So in Unity a TerraForge scene comes in
piece by piece, or as the .glb through glTFast, and the "Send your scene to a
game engine" guide says only that, and hands over to the companion's own
Start here page. Making one export that writes `scene.json` would let the
companion's Import a scene work as written.
