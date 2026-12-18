# Terra Forge's editing in the Unity editor

Ask (Eden, 2026-12-18): everything the Terra Forge app does, inside Unity, with a GUI that looks
good. Reading: Terra Forge's own editing (its nine modes and help tools) inside the TerraForge
window of the Unity companion package (`unity/com.terraforge.companion`), using Unity's own tools
where they fit and wrapping them in the window.

## 1. What the app does, and what the Unity window does today

| App mode or tool | In the app | In the Unity window today | Gap |
|---|---|---|---|
| Scene | Scene list, Library drawer, Prepare models, Render images, save and open scenes | Import and save (scene export, save back, timeline import), Library models, Pictures | No scene list, no placing from the Library in the Scene view |
| Terrain | New flat or hilly terrain, chunks up to 4097, Sculpt (Raise, Lower, Smooth, Flatten, Ramp, Erode), import heightmap, erode whole terrain, lakes and rivers | Ground comes in from an export; shape changes point to Unity's terrain tools | No new terrain, no sculpt brushes of our own, no heightmap import, no lakes or rivers made in Unity |
| Model | Add shapes, Edit shape (extrude, inset, bevel, cut, UVs), modifiers, import glTF, FBX and OBJ, shared Move, Turn, Resize handles with World or Local and snap, In the scene list | Objects brush; Unity's own move tools | No shapes, no import page, no handle options, no scene list |
| Paint and Scatter | Ground paint (Paint, Remove, Blend, Patches, Speckles, only on slopes or heights), layers (add, rename, reorder, up to 8), auto paint by slope, fill; scatter objects and plants with brushes | Ground paint (one brush), layer colours, Objects and Plants brushes | Brush kinds, slope and height limits, layer editing, auto paint, fill |
| Materials | Node materials and textures, use on scene parts, painted nodes | Materials from an objects export | No material editing, no presets |
| Sky and Weather | Time, clouds, fog, rain, snow, wind, presets | Same (presets, settings, more settings) | None |
| Characters and Rigging | Guided steps: bring in, stand up, body type, joint markers, skeleton and skin, poses, clips, clip editor | Characters come in through the timeline | No character page, no posing, no clips |
| Effects | Presets, emitters with sectioned settings (starts, spawning, shape, start, over life, forces, trail, water, look), live preview | Build a prefab from an exported effect | No effect editing in Unity |
| Animate | Timeline with Place, Pose, camera and weather tracks, keys, easing, render out | Timeline import | No making or keying timelines in the window |
| Looks and water | Six looks with sliders, Before and After; lakes, rivers, ripples | Look and Water pages | Look sliders live in the Inspector only |
| Help | Guide panel, F1 Glossary, Ctrl+/ shortcuts, F11 Focus mode, hover notes | Step-by-step panel per page, tooltips | No Glossary, no shortcut sheet, no Focus mode |
| Look of the window | Calm dark, calm light, high contrast; sections with icons, colours and summaries | IMGUI list and default controls | Whole look |

## 2. Plan, in pieces

Each piece is merged into main once the Unity check (C# and shaders on 2022.3, 6.0, 6.3 and
6.6) passes and the Rust tests stay green.

1. **Window look and help tools.** The window rebuilt in UI Toolkit: the page list grouped like
   the app's nine modes, painted icons, Terra Forge's three themes (following Unity's skin by
   default), the app's section style (icon, colour bar, title, summary, one open at a time),
   a status bar with Notices, a Glossary (F1), a Keyboard shortcuts sheet (Ctrl+/) and Focus mode
   (F11). Start here, Sky and weather, Look and Settings rebuilt natively; the other pages keep
   their controls inside the new frame until their own piece.
2. **Terrain.** Make a new flat or hilly terrain (size, height, resolution up to 4097, split into
   Unity Terrain tiles as chunks), sculpt brushes in the Scene view (Raise, Lower, Smooth,
   Flatten, Ramp, Erode) with undo, import a RAW or PNG heightmap, and lakes and rivers.
3. **Paint and Scatter.** Ground paint brush kinds, slope and height limits, layer list editing,
   auto paint by slope, fill; Objects and Plants pages in the new style.
4. **Model.** Add shapes, bring in glTF, FBX and OBJ, the In the scene list, Move, Turn and Resize
   with World or Local and snap (Unity's own handles), Edit shape through ProBuilder when it is
   installed.
5. **Materials.** Make and edit TerraForge materials (URP Lit and Look Lit), presets, use on the
   selection.
6. **Characters and Rigging.** The app's guided steps on Unity's Humanoid set-up and the
   Animation Rigging package: stand up, body type, bones, ready-made poses, Pose bones with
   handles, clips.
7. **Animate.** Make a Unity Timeline from the window: tracks for objects, cameras, characters
   and weather, add keys at the playhead, easing.
8. **Effects.** Edit a TerraForge effect in the window with presets and the app's sections, live
   in the Scene view, saved back as `.effect.json` and the prefab.

## 3. Design calls (logged in docs/decisions-log.md)

- **UI Toolkit, styled from C#.** The window is built with UI Toolkit, and its colours, sizes and
  hover states are set in C# rather than a USS file, so the Unity check compiles every part of
  the look on each Unity version (it can't check a USS file).
- **Themes follow Unity first.** Unity's own fields keep Unity's skin, so the window's theme
  follows Unity's Light or Dark skin by default. Settings can pick Calm dark, Calm light or High
  contrast, as in the app.
- **Pages not yet rebuilt stay in an IMGUI frame** inside the new window, so nothing is lost while
  each piece lands.
- **Unity's own tools where they fit**: Terrain tiles as chunks, Unity's move handles, Timeline,
  Animation Rigging, Particle Systems.
