# Design: game UI, with a menus and HUD maker
Date: 2026-12-19. Size: full. Issue #53 (pipeline plan #68). Asked for by the owner on 2026-12-19
in the main channel: "menus and hud maker and a ui system in general", then "similar to Unity's
TMP Pro and Canvas systems but better and less finicky. We need layout groups and resolution
settings as well as anchoring and buttons with events".

## 1 Intent
Games made with Play mode, Logic graphs and C# scripts have no way to show a menu, a score or a
health bar; the only text is Show text in the strip above the view. This adds a UI system for the
game itself, and a place to make it:

- **Screens:** a game has named screens (Main menu, Pause, Settings, HUD...). Each is a tree of
  elements: panels, text, buttons, bars, sliders, toggles, and layout groups that arrange them.
- **Menus and HUD mode:** a 12th mode tab where you build screens on a canvas the size of a chosen
  game screen, with anchors, layout groups and screen-size settings, and four ready-made screens.
- **In Play mode** the screens show over the game, buttons can be pressed with the mouse or the
  keyboard, and button presses reach the Logic graph and C#.
- **Exports** for Godot (Control scenes) and Unity (a Canvas with TextMeshPro built by the
  companion package, plus UI Toolkit files).

Success: start from the ready-made Main menu, Pause and HUD; bind the HUD's score text to the
`Score` variable; press F5 and see the main menu over the paused game, press Play, see the score
go up as the Logic graph changes it, press P (a Logic key box) for the pause menu, and press
Quit to stop play. Switch the preview from 1080p to a phone and to ultra-wide and see
every element stay where it belongs. Export to Godot and Unity and get the same screens.

## 2 What "better and less finicky than Canvas and TextMeshPro" means here
Unity's pain points, and what this does instead:

| Unity | Here |
|---|---|
| RectTransform mixes anchors, pivot, anchored position and sizeDelta; stretched elements change what the numbers mean. | Each axis is either **Sticks to** a point (left, centre, right or any %) with a position and a size, or **Stretches** between two points with a gap at each end. The numbers always mean what their labels say. Nine plus four one-click presets with pictures. |
| Canvas Scaler has three modes and a Match slider most people guess at. | **Screen size** has one choice, *Grows with the screen* (reference size plus a plain "Follow width ... Follow height" slider, default in the middle) or *Same size everywhere*, and a preview that flips between seven real screens (phone, Steam Deck, laptop, 1080p, 1440p ultra-wide, 4K, old 4:3) so you see it, not guess. |
| Layout groups fight Content Size Fitters and need Layout Elements to grow children. | A **Row**, **Column** or **Grid** places its children; each child says only *Fill the space* or not. A group can *Fit its contents*. One element, no extra components. |
| TMP needs font assets, SDF atlases and Auto Size tuning; text overflows silently. | Text is crisp at any size with no font asset step. **When text is too long:** Wrap, Shrink to fit (down to a smallest size you set), or Cut off with "...". Outline and shadow switches for text over the game. |
| Showing a score means a script that sets `.text` every frame. | **Fill-ins:** `Score: {Score}` shows the variable live; a bar or slider names its variable. No code. |
| OnClick wiring by dragging objects into a list; easy to break by renaming. | A button has **When pressed** actions in words (Show screen, Hide this screen, Send message, Set a variable, Stop play) and also fires *When a button is pressed* in the graph and `WhenButtonPressed` in C#, by the button's name. |
| No accessibility checks. | **Checks** list: text smaller than 18 px at 1080p on any preview screen, contrast below 4.5 to 1 (3 to 1 for big text), buttons smaller than 44 px, elements off screen, buttons with no action and nothing listening, fill-ins naming no variable. Players get a built-in *Menu and text size* setting. |

## 3 Goals, non-goals, anti-goals
Goals (the "Done when" list of #53, plus the owner's additions):
- New crate `tf_ui`, no window or GPU code: the screen model, screen-size scaling, anchors and
  layout groups, text fill-ins, checks, the ready-made screens, the running UI (pointer and
  keyboard to presses and values) and the Godot, Unity and UI Toolkit writers. Tested headless.
- Menus and HUD mode with the canvas, preview sizes, drag to move and resize, anchor presets,
  the elements tree, the Inspector, undo for every change and a Checks section.
- Ready-made screens: Main menu, Pause, Settings, HUD.
- Play mode shows screens, frees the mouse when a screen has buttons, pauses the game behind a
  screen that pauses it, and moves through buttons with the arrow keys and Enter.
- Logic: *When a button is pressed* (event), *Show screen* and *Hide screen* (actions). C#:
  `WhenButtonPressed(string button)`, `ShowScreen(string)`, `HideScreen(string)`, and `Vars` of C#
  behaviours show in fill-ins.
- Exports: Godot `.tscn` Control scenes, a TerraForge `screens.json` that the Unity companion turns
  into a Canvas with TextMeshPro, Canvas Scaler and layout groups, and UI Toolkit `.uxml`/`.uss`.
- A guide "Make a main menu and a HUD", every step undoable; docs/GAME-UI.md, CHANGELOG.md, the
  Glossary and docs/DESIGN.md updated.

Non-goals (this round): pictures and icons in the UI (needs texture loading in the overlay; next),
custom fonts, animation and transitions, drop-down lists and text boxes the player types in,
gamepad buttons (keyboard only), world-space UI (name tags over heads), several languages,
UI in the Unreal, USD and glTF exports.

Anti-goals: a pop-up window for the editor (it lives in the fixed regions); motion when Reduce
motion is on; a UI that only works with a Logic graph (buttons work by themselves); numbers whose
meaning changes when an anchor changes.

## 4 Constraints
- Code rule: only apps/terraforge knows about windows; new logic in a `tf_*` crate (DESIGN.md 4).
- Play draws the 3D view with a wgpu callback and puts egui on top (play.rs `play_strip`). The game
  UI is drawn the same way, with egui's painter inside the 3D view's rectangle, so its text uses
  egui's fonts. tf_ui measures text through a small `Measure` trait so layout tests run without egui.
- Logic words come from one list (`tf_logic::vocab`), used by the graph and by Show as C#.
  Variables live per behaviour copy (`Instance::vars`); C# has `Vars` per behaviour.
- C# runs in its own process and talks JSON lines (tf_csharp host.rs, scripting/Host.cs);
  CI builds and tests it with .NET 10; there is no .NET in the build container.
- Esc stops play and Tab frees the mouse in the editor (play.rs); the game can't take those keys.
- Scene sections follow docs/PROJECT-FILES.md; undo through history.rs Snapshot.
- Another branch is building a first- and third-person player controller now; this stays out of
  `tf_play::player` and the player code in play.rs.

## 5 Approaches
The big choice is how the UI is drawn while playing.

A. **egui painter over the 3D view (chosen).** tf_ui works out every rectangle; the app paints
   rounded rectangles and text with egui. Gains: the same code draws the editor canvas and the
   game, text is crisp at any size with no font atlas step, no new renderer. Costs: limited to the
   shapes egui draws (fine for panels, text, bars), egui's built-in fonts for now.
B. A new wgpu UI renderer in tf_render with its own text (e.g. glyphon). Gains: could run outside
   the editor later. Costs: weeks of renderer work for the same pictures today.
C. Use egui widgets as the game UI. Gains: least code. Costs: looks like the editor, no anchors
   or screen-size scaling, can't export.

A keeps everything that matters (anchors, scaling, layout, exports) in tf_ui, so B can come later
without changing saved screens.

## 6 The model (tf_ui)
- `UiDoc { scaling: Scaling, screens: Vec<Screen> }`, saved as `ui/screens.json`.
- `Scaling { reference: [1920,1080], fit: GrowWithScreen { follow: 0.5 } | SameSize, safe_margin: % }`.
  Scale = `exp(lerp(ln(w/rw), ln(h/rh), follow))` (Unity's Match formula) or 1, times the player's
  *Menu and text size* (the built-in value `UiScale`, 0.75 to 1.5).
- `Screen { name, shown_at_start, pauses_game, dim_behind, elements: Vec<Element> }`. Later screens
  draw on top.
- `Element { id, name, shown, place: Place, kind, children }`; ids are unique in a doc.
- `Place { x: Axis, y: Axis }`, `Axis::Stick { at, pivot, pos, size }` or `Axis::Stretch { from, to,
  start_gap, end_gap }`, all in reference pixels and 0..1 fractions. Inside a group, a child's place
  is ignored except its size, and `fill: [bool;2]` says if it takes the spare room.
- Kinds: `Panel { look }`, `Text { text, style }`, `Button { text, style, look, actions }`,
  `Bar { value, max, fill, back }`, `Slider { value, min, max, step, style }`,
  `Toggle { value, text, style }`, `Group { arrange: Row|Column|Grid{columns}, gap, padding, align,
  fit_contents, look }`.
- `TextStyle { size, colour, align: [Start|Centre|End;2], overflow: Wrap|Shrink{smallest}|CutOff,
  outline, shadow }`. Fill-ins `{Name}` read numbers (shown without needless decimals).
- `Action`: `ShowScreen(name)`, `HideScreen(name)` (empty name: this screen), `SendMessage(name)`,
  `SetValue(name, number)`, `StopPlay`.

## 7 Running (tf_ui::run)
`UiRun` holds which screens are shown, the focused button, hover and press state, and values set by
sliders and toggles. Each frame the app gives it the view rectangle, the pointer, clicks and keys;
it returns `Pressed { button }` events, values to set, screen changes, messages and Stop. A button
press happens on release over the same button (as on every OS). Arrow keys move focus to the
nearest button in that direction, Enter and Space press, only while a screen that pauses the
game is up, so game keys keep working under a HUD.

Values: a fill-in, bar, slider or toggle names a value. The game answers it from the scene's
behaviours' variables first, then any behaviour's, then C# `Vars`, then values set by the UI
itself. A slider or toggle writes back to the variables of that name, so a graph can read it.

## 8 Logic and C#
New words: *When a button is pressed* (event, named Button; C# `WhenButtonPressed(string button)`),
*Show screen* and *Hide screen* (actions, named Screen; C# `ShowScreen("Pause")`). Button presses
reach graphs and scripts in the same step, like keys. C# behaviours report changed `Vars` each step
so fill-ins can show them, and UI-set values are copied into `Vars` of the same name.

## 9 Editor (Menus and HUD mode)
- Tool shelf: Add Text, Button, Panel, Bar, Slider, Toggle, Row, Column, Grid.
- Scene list region: screens (with Shown at start and Pauses the game ticks), and under the picked
  screen its elements as an indented tree with Up, Down, Put inside and Take out.
- Viewport region: the canvas, letterboxed at the preview screen's shape, over a calm backdrop.
  Click to pick, drag to move, drag the corner handle to resize, an 8 px snap (Ctrl turns it off),
  anchor points drawn as small marks. A *Try it* switch presses buttons for real (actions are
  written to the strip) without starting play.
- Tool options strip: preview screen picker and zoom to fit.
- Inspector: heading with the element's name, then sections: What it says (text and fill-ins),
  Where it sits (Sticks to / Stretches, presets, numbers), Look, When pressed (buttons), Value
  (bars, sliders, toggles), In a group (Fill the space), and Checks. With no element picked:
  the screen's settings and the whole game's Screen size section.
- Ready-made screens from "Add a ready-made screen": Main menu (title, Play, Settings, Quit; pauses
  the game; shown at start), Pause (Go on, Settings, Quit), Settings (Menu and text size slider,
  Back), HUD (score fill-in top left, health bar top right).

## 10 Exports
- **Godot 4:** one `ui/<Screen>.tscn` per screen: `Control` root with full-rect anchors, `Panel`/
  `PanelContainer` with StyleBoxFlat, `Label` with font size and outline, `Button`, `ProgressBar`,
  `HSlider`, `CheckBox`, `HBoxContainer`/`VBoxContainer`/`GridContainer`, anchors and offsets from
  the axis rules (Godot's model is the same as ours), and `content_scale` notes in a README for the
  project setting (Godot scales the whole window with *canvas_items* stretch).
- **Unity:** `screens.json` (the saved model) plus the companion's *Build UI from TerraForge*
  (Editor/UiImporter.cs): a Canvas per screen with a Canvas Scaler (Scale With Screen Size, the
  same reference and Match), Images, TextMeshProUGUI (Auto Size for Shrink to fit), Buttons,
  Sliders, Toggles, Horizontal/Vertical/Grid Layout Groups with Layout Elements, and a
  `TerraForgeUiEvents` component that turns presses into UnityEvents and does the built-in actions.
- **UI Toolkit:** `ui/<Screen>.uxml` with a shared `ui/screens.uss` (absolute % positions and flex
  rows and columns).
All three are written by File > Export game UI, to `exports/game_ui/`.

## 11 Testing
tf_ui: axis maths at every preview size, presets, group layout (row, column, grid, fill, fit),
scaling formula against Unity's, shrink to fit, fill-ins, every check, focus moving, press on
release only, actions, and writers (golden fragments and Godot anchors). tf_logic: the new boxes
in graphs and Show as C#. App: mode switch, add ready-made screens, undo, save and load, play
shows the start screens and a press reaches a graph; the app tester learns the new mode. Unity C#
compiles in the Unity check CI. Nothing here has been seen on a real screen until the owner runs it.

## 12 Defaults picked (say if you want them different)
- Tab name **Menus and HUD**.
- Reference size 1920 x 1080, Follow width-height 0.5, text 28 px, buttons 360 x 72.
- Esc keeps stopping play; a pause menu opens from a Logic key box (the HUD lesson uses P).
- Unity gets both Canvas with TextMeshPro and UI Toolkit files.
