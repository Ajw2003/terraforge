# The interface: the window, the modes, the panels and the look

What each mode does for the person using it is in the other notes in `docs/`, and the rules every
screen follows are in docs/UI-RULES.md. This page is how the code draws the interface and how to
change it. Read [Rust for C# and Python people](RUST-FOR-CSHARP-AND-PYTHON.md) first if Rust is
new.

To change only colours, spacing or text sizes, you don't need Rust at all: see
[The theme file](#the-theme-file).

## How egui draws: immediate mode

TerraForge's interface uses **egui** (https://github.com/emilk/egui). It works differently from
WinForms, WPF or Unity's UI Toolkit, and the same as Unity's older IMGUI (`OnGUI`) and Dear ImGui.

- **WinForms and WPF keep controls.** You make a `Button` once, add it to a form, and attach a
  `Click` handler that runs later.
- **egui keeps nothing.** Every frame, the code draws every control again, and the call that draws
  a button tells you whether it was clicked in that frame. There are no handlers to attach and no
  controls to find later: the code that draws the button is the code that runs when it's pressed.

The Reset settings button in Settings, from `apps/terraforge/src/layout.rs`:

```rust
if ui
    .button("Reset settings")
    .note("Puts every setting in this window back to how it started.")
    .clicked()
{
    *s = Settings::default();
}
ui.label(RichText::new("Settings are saved when you close TerraForge.").weak());
```

```csharp
// The same in Unity's IMGUI, inside OnGUI(), which also runs every frame
if (GUILayout.Button(new GUIContent("Reset settings", "Puts every setting in this window back to how it started.")))
{
    settings = Settings.Default();
}
GUILayout.Label("Settings are saved when you close TerraForge.");
```

```python
# The same in Dear ImGui (imgui-bundle), inside the frame function
if imgui.button("Reset settings"):
    settings = Settings()
imgui.set_item_tooltip("Puts every setting in this window back to how it started.")
imgui.text_disabled("Settings are saved when you close TerraForge.")
```

What follows from that:

- **A control's value is your own field.** `ui.checkbox(&mut s.show_grid, "Grid lines on the
  ground")` draws the tick box from `s.show_grid` and changes `s.show_grid` when clicked. There is
  no separate control holding a copy, so the screen can never be out of step with the data.
- **Showing or hiding is an `if`.** A panel shows when the code that draws it runs.
- **Layout is the order of the calls.** `ui.horizontal(|ui| { ... })` puts what's inside on one
  row; otherwise each call goes below the last. The `|ui| { ... }` is a closure (a lambda) that
  draws the inside.
- **`ui` is where you're drawing.** Every drawing function takes `ui: &mut egui::Ui`, the panel or
  row being filled, much like a `Graphics` object in WinForms painting.
- **Hover notes** use `.note("...")` from `apps/terraforge/src/help/note.rs`, never egui's own
  `on_hover_text`, so notes that use Glossary words can point to the Glossary.

## One frame, start to finish

`eframe` (egui's window library) calls `EditorApp::ui` in `apps/terraforge/src/app.rs` whenever
the screen needs drawing: every frame while something moves, and after any mouse move or key
otherwise. It:

1. Re-reads the theme file if it was saved (`ThemeWatch::poll`) and applies the look when the
   settings or the file changed (`theme::apply`).
2. Handles keyboard shortcuts (`EditorApp::handle_shortcuts`), dropped files and updates.
3. Draws the whole window (`EditorApp::layout` in `apps/terraforge/src/layout.rs`): the top bar
   and menus, then the nine regions. Which regions show in each mode is decided in
   `apps/terraforge/src/mode_panels.rs`; what's inside the Inspector is the `match self.mode` in
   `EditorApp::inspector`.
4. Saves finished changes into the undo list and the scene: the `commit_...` calls, one per kind
   of change (weather, materials, Logic, models...).
5. Plays sound, autosaves, and sets the window's title.

All of TerraForge's state is in one struct, `EditorApp` in `apps/terraforge/src/app.rs`: the
terrain, the camera, every mode's state, the settings, the undo list. Each mode's file adds its
own methods to `EditorApp` with its own `impl EditorApp { ... }` block, the way a C# `partial
class` spreads one class over many files. That's why `layout.rs` can call
`self.sculpt_panel(ui)`, which is written in `apps/terraforge/src/terrain_tools.rs`.

## Where it lives

| File | What's in it |
|---|---|
| `apps/terraforge/src/main.rs` | the start: opens the window and makes the `EditorApp` |
| `apps/terraforge/src/app.rs` | `EditorApp` (all state), `Tool` (every tool's name, note and key), the frame (`EditorApp::ui`), undo and redo, shortcuts |
| `apps/terraforge/src/layout.rs` | `Mode`, the nine regions, the top bar and menus, the Tool shelf, the Inspector for each mode, the Settings window |
| `apps/terraforge/src/mode_panels.rs` | which regions and File menu items each mode shows |
| `apps/terraforge/src/theme.rs` | the built-in look of the three themes, the theme file and reading it again on save |
| `apps/terraforge/src/settings.rs` | `Settings`: everything in the Settings window, saved when TerraForge closes |
| `apps/terraforge/src/ui_kit.rs` | the Inspector's coloured, one-open-at-a-time sections (`Sections`, `Kind`) |
| `apps/terraforge/src/help/` | hover notes (`note.rs`), the Glossary (`glossary.rs`), Keyboard shortcuts (`keys.rs`), Focus mode (`mod.rs`) |
| `apps/terraforge/src/guide.rs` | the step-by-step guides in the help panel |
| `apps/terraforge/src/history.rs` | the undo list: `History`, and `Snapshot`, the parts of the scene as they were before a change |
| `apps/terraforge/src/project/` | saving and opening scenes, autosave; each part of the scene is one `Section` in `sections.rs` |
| `apps/terraforge/src/viewport.rs` | the 3D view: the camera, sculpting with the mouse, showing the rendered picture |
| `apps/terraforge/src/gizmo.rs` | the Move, Turn and Resize handles |
| `apps/terraforge/src/graph_view.rs` | the node graph canvas used by Materials, Textures and Logic |
| `apps/terraforge/src/monkey/` | the app tester (docs/TESTING.md) |

Each mode's own files:

| Mode | Files |
|---|---|
| Scene | `apps/terraforge/src/select_tool.rs`, `apps/terraforge/src/library_ui.rs`, `apps/terraforge/src/render_art.rs` |
| Terrain | `apps/terraforge/src/terrain_tools.rs`, `apps/terraforge/src/terrain_view.rs`, `apps/terraforge/src/water_ui.rs` |
| Model | `apps/terraforge/src/modeling/`, `apps/terraforge/src/things.rs`, `apps/terraforge/src/texture_paint/` |
| Paint and Scatter | `apps/terraforge/src/scatter.rs`, `apps/terraforge/src/plants_ui.rs`, `apps/terraforge/src/biomes_ui.rs`, `apps/terraforge/src/ground_looks.rs` |
| Materials | `apps/terraforge/src/materials.rs`, `apps/terraforge/src/textures.rs`, `apps/terraforge/src/material_uses.rs` |
| Sky and Weather | `apps/terraforge/src/weather_ui.rs`, `apps/terraforge/src/look_ui.rs` |
| Characters and Rigging | `apps/terraforge/src/characters/` |
| Effects | `apps/terraforge/src/effects/` |
| Sound | `apps/terraforge/src/sound/` |
| Animate | `apps/terraforge/src/timeline/` |
| Logic | `apps/terraforge/src/logic_ui.rs`, `apps/terraforge/src/csharp_ui.rs`, `apps/terraforge/src/physics_ui.rs` |
| Play | `apps/terraforge/src/play.rs` (see [Play mode](play.md)) |

Words on the screen are in the code exactly as shown, so Ctrl+Shift+F for a button's label finds
the line that draws it, and the code that runs when it's pressed is right under it.

## The theme file

Every colour of the three themes (Calm dark, Calm light, High contrast) and every size can be
changed without Rust:

1. Open **Settings** and press **Make a theme file**. TerraForge writes `theme.json` in its folder
   (Documents/TerraForge for an installed copy, the repository folder when run from source), with
   every value as it is now. The Settings window then shows where it is.
2. Open it in any text editor, change a value and save. TerraForge shows the change within a
   second, while it runs.
3. A mistake (a missing comma, a misspelt name, a colour that isn't one) shows in Notices with its
   line, and TerraForge keeps the last look that worked until you fix it.
4. Delete a line to go back to the built-in value for it, or delete the file for the whole
   built-in look.

```json
{
  "about": "...",
  "calm_dark": {
    "accent": "#6fa8dc",
    "panel": "#262a30",
    "text": "#e6e8eb"
  },
  "sizes": {
    "body_text": 15.0,
    "control_height": 28.0
  }
}
```

Colours are written `#rrggbb`, as in CSS. A few built-in colours are see-through and have two more
digits (`#rrggbbaa`, the way egui keeps them, with the colour already darkened by how see-through
it is); write `#rrggbb` over one to make it solid. The file only needs the values you change; the
one TerraForge writes has them all so you can see what there is.

| Colour | What it colours |
|---|---|
| `background` | the darkest background: text boxes and lists |
| `panel` | every side panel and bar |
| `window` | windows such as Settings and Notices |
| `raised` | stripes and raised areas, such as every other row of a list |
| `window_border` | the line around windows |
| `lines` | separator lines and the edges of boxes |
| `text` | ordinary text |
| `button` | buttons and tick boxes |
| `button_hovered` | a button under the mouse |
| `button_text` | words on buttons |
| `slider_rail` | the rail of a slider, behind the handle |
| `accent` | the selected button, chosen items, selected text |
| `on_accent` | the outline and words on something selected |
| `link` | links |
| `warning` | warnings, such as a theme file mistake |
| `error` | errors |

| Size | What it sets |
|---|---|
| `item_spacing` | the space between controls, across and down, in points |
| `button_padding` | the space inside a button around its words, across and down |
| `control_height` | the height of buttons, boxes and sliders |
| `slider_width` | the length of sliders |
| `corner_radius` | how round the corners of windows and menus are |
| `heading_text`, `body_text`, `button_text`, `small_text`, `code_text` | text sizes |
| `animation_seconds` | how long menus and panels take to open when Reduce motion is off |

Settings' **Text and button size** still scales everything on top of these, and the theme you pick
in Settings picks which set of colours is used.

Not in the file yet: the colours of the Inspector's section kinds (`Kind::colour` in
`apps/terraforge/src/ui_kit.rs`) and colours drawn in the 3D view, such as the gizmo
(`apps/terraforge/src/gizmo.rs`). Those are changed in the code.

### Changing the built-in look

The file only overrides. To change what TerraForge looks like for everyone, change the code it
starts from in `apps/terraforge/src/theme.rs`: `calm_dark`, `calm_light` and `high_contrast` give
each theme's colours, and `impl Default for Sizes` the sizes. Each name in the file is one line in
`colour_slots`, which says which part of egui's look (`egui::Visuals`) it is.

## To change...

| To change | Open | Change |
|---|---|---|
| colours, spacing or text sizes | your theme file, or `apps/terraforge/src/theme.rs` | see [The theme file](#the-theme-file) |
| a button's or label's words | search for the words | the text in the `ui.button("...")` or `ui.label("...")` call |
| a hover note | search for the words | the text in its `.note("...")` |
| a menu | `apps/terraforge/src/layout.rs` | `EditorApp::menus` |
| what the Inspector shows in a mode | `apps/terraforge/src/layout.rs` | `EditorApp::inspector`, which calls each mode's panel |
| which regions a mode shows | `apps/terraforge/src/mode_panels.rs` | `Mode::panels` |
| a mode's tools | `apps/terraforge/src/layout.rs` | `Mode::tools` (the tools themselves are `Tool` in `apps/terraforge/src/app.rs`) |
| a keyboard shortcut | `apps/terraforge/src/app.rs` | `EditorApp::handle_shortcuts`, and the list in `apps/terraforge/src/help/keys.rs` |
| a setting's starting value | `apps/terraforge/src/settings.rs` | `impl Default for Settings` |
| the region sizes TerraForge starts with | `apps/terraforge/src/layout.rs` | `LayoutState` |

### Add a setting

1. Add a field to `Settings` in `apps/terraforge/src/settings.rs` with a `///` note, and its
   starting value in `impl Default for Settings`. Saved settings from before keep loading because
   of `#[serde(default)]`.
2. Draw it in `settings_contents` in `apps/terraforge/src/layout.rs`, for example
   `ui.checkbox(&mut s.my_setting, "Plain words for it").note("One sentence on what it does.");`.
3. Read `self.settings.my_setting` wherever it should act.

### Add a section to an Inspector

Inspectors use `Sections` from `apps/terraforge/src/ui_kit.rs`: each section has a key, a `Kind`
(which gives its icon and colour), a title, a one-line summary for when it's closed, and a closure
that draws what's inside. Only one is open at a time. Find a panel that already uses it, such as
`EditorApp::scatter_options` in `apps/terraforge/src/scatter.rs`, and add one more `show` call.

### Make a change undoable

Before changing the scene, keep what you're about to change in a `Snapshot`
(`apps/terraforge/src/history.rs`), make the change, then `self.history.push("Plain words for
it", snapshot)`. The words show in History and in Edit > Undo. For example, `Snapshot::objects`
keeps the placed objects as they were.

### Add a mode

A mode touches several places; the compiler finds most of them once `Mode` has the new case,
because the `match self.mode` blocks stop building until they say what the new mode does:

1. `apps/terraforge/src/layout.rs`: add the case to `enum Mode` and `Mode::ALL`, and give it
   `Mode::label`, `Mode::help` and `Mode::tools`, and its Inspector in `EditorApp::inspector`.
2. `apps/terraforge/src/mode_panels.rs`: its row in `Mode::panels`.
3. Its own file with `impl EditorApp { ... }` for its panels, added to the `mod` list in
   `apps/terraforge/src/main.rs`.
4. docs/UI-RULES.md lists the mode tabs; add it there and give it its own note in `docs/`.

## Tests that cover it

The app's tests live next to the code (`#[cfg(test)] mod tests` at the bottom of many files):
`cargo test -p terraforge`. The tests in `apps/terraforge/src/theme.rs` check that a theme file
with every value changes nothing, a short file changes only what it names, mistakes say what is
wrong and where, and the watch follows saves, mistakes and deletes. The app tester
(`cargo monkey`) presses every control in every mode.

Source of truth: `apps/terraforge`. Change this page with it.
