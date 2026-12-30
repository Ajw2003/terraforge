# TerraForge interface rules

Every feature (terrain, scatter, weather, rigging, timeline and later ones) follows this checklist.
The layout itself is built in `apps/terraforge/src/layout.rs`.

## Fixed layout (never moves)
- Top bar: menus in words, Play and how you play, save state, Undo/Redo, Settings.
- Mode row, under the top bar: twelve mode tabs (Scene, Terrain, Model, Paint and Scatter, Materials, Sky and Weather, Characters and Rigging, Effects, Sound, Animate, Logic, Menus and HUD), each a painted picture and its full name (short names under 1500 points wide). Guides say "Press Terrain in the row of modes".
- Left edge: Tool shelf (tools for the current mode, painted picture + name, `ui_kit::Glyph`).
- Left column: Scene list (top), Library drawer of placeable objects (below), and the help panel at its foot (Guide, Glossary, Keyboard shortcuts and the other help tabs; one line when idle). Lists and help live on the left, like Unity's Hierarchy and Unreal's Outliner.
- Centre: Viewport, with a one-row tool options strip on top.
- Right column: the Inspector only, so what you change is never beside what you read. History and Phones open as tabs beside it (Window > History, Edit > Undo history, Window > Phones).
- Bottom: Timeline (Animate mode; can shrink to one row), then Status bar (selection, tool hint, Notices count).
- Modes change what is inside the Tool shelf and Inspector, never panel positions.
- Window menu shows or hides the Tool shelf, the left column and the Timeline. Layout menu has Default, Wide graph and view, Small screen, Save my layout, My layout and Reset layout.
- Each mode shows only the regions it needs (see "Panels each mode shows" below). A region the mode does not use is left out and the Viewport and Inspector grow into its space; regions never swap places. Settings > "Show every panel in every mode" keeps every region on screen instead.
- Focus mode (F11, View > Focus mode) hides every region except the Top bar, tool options strip, Viewport, Status bar and the region last clicked. It hides; it never moves. See docs/HELP-AND-FOCUS.md.
- Materials mode shows its node graph in the Viewport region and its material list in the Library region; the regions stay where they are.
- Effects mode shows its stage in the Viewport region; presets, emitters and their settings are in the Inspector.
- Sound mode shows the made sound's shape and Play in the Viewport region, its presets and sliders in the Inspector, and saved sounds in the Library region.
- Menus and HUD mode shows the open game screen in the Viewport region, its screens, elements and Add list in the Library region, and the picked element's settings and the Checks in the Inspector.

## Checklist for every feature
1. Uses the fixed regions only: tools in the Tool shelf, settings in the Inspector, no new floating window.
2. Switching to its mode moves no panel.
3. Every tool and setting has a plain name that says what it does ("Raise ground", not "Sculpt: Draw").
4. Every control has a hover card: name, one sentence, shortcut. Write it with `.note("...")` from `crate::help::Note`, never egui's `on_hover_text` (clippy warns). A control that can be grey (`add_enabled`) also gets `.disabled_note("why it is grey and what to do")`, because the hover card doesn't show on grey controls (test `every_grey_control_says_why`).
5. Technical words are defined in the hover card and listed in the Glossary (`help/glossary.rs`); the hover card then gets its "In the Glossary" line by itself. New keyboard shortcuts go in `help/keys.rs`.
6. Every icon has a text label.
7. Every number shows its unit.
8. Inspector follows "Inspector sections" below: what you need now at the top, the rest in closed sections with an icon, a colour and a one-line summary.
8a. The Inspector shows one thing at a time and names it in a header (`ui_kit::editing_header`): "Box · Start timer, in Rules 1". Lists of parts (fields, methods, screens, objects) go in the left column; picking one shows it in the Inspector. Nothing above the picked thing's fields appears or disappears while you work (warnings go under the canvas or in the Status bar).
8b. A typed name changes the thing only on Enter or clicking away, and Esc puts the old one back (`ui_kit::commit_text`), so a half-typed name never renames or links anything.
9. Every change goes into the one undo list, with a plain History line ("Spread 120 pine trees").
10. Changes to more than one object, or that replace data, show a preview (ghost + count + "You can undo this") first and a Status bar line after.
11. No pop-up over the work. Notices go to the Notices list.
12. Theme colours only; colour plus a word for every state (`ui_kit::status` pill: Off grey, Starting amber, On green, Needs a look red); no motion when Reduce motion is on.
13. Every choice is a box. Tabs and choices (`Button::selectable`, `selectable_value`) are drawn as a filled box with an edge, the picked one in the accent blue (theme.rs `Boxes`), so a choice never looks like plain text. Buttons that add something start with the painted + (`Glyph::Plus`) and keep their words ("Add a behaviour").

A job with more than three steps also gets a guide in the Guide panel (steps marked done/current/next, Next step and Back).
A check that tells you to fix something gets a Show me how walk that takes you there and outlines the control (docs/GUIDES.md); a button that only picks something already picked shows nothing. Each step names the sign TerraForge sees when it is done, so it ticks by itself, and every guide has a run-through test. A new mode or tool fails a test until a guide covers it. How to write one: docs/GUIDES.md.

## Inspector sections (the standard for every mode)

Goal: clear at a glance what you need right now, with everything else tucked away in labelled sections.
Code: `apps/terraforge/src/ui_kit.rs`.

1. **Top: what you need now.** One `ui_kit::heading` row and at most 3 to 5 controls for the most common job in this mode (for Effects: Play, Start again, Moment). No scrolling to reach it.
2. **Everything else in sections.** Use `ui_kit::Sections::new("mode-name")` and `sections.show(ui, key, Kind, title, summary, |ui| ...)`. Only one section is open at a time, and it stays open when you come back. Pick a sensible first open section with `.first_open(key)`.
3. **Each section has:** a `Kind` (gives its icon and colour), a plain title ("How they move"), and a summary that says the current state when closed ("3.0 to 6.0 m/s, gravity 1.0"). The summary must change when the settings change.
4. **Same sort of setting, same Kind, in every mode.** Colours mean the same thing everywhere:

| Kind | Colour | Use it for |
|---|---|---|
| Start | blue | presets, quick start |
| Play | teal | preview, playback, whole-item timing |
| Parts | sand | lists of parts (emitters, layers, bones, objects) |
| Amount | green | when and how many, counts, density |
| Shape | indigo | where it is, shape, size, placement |
| Motion | orange | movement, forces, speed |
| Look | purple | colour, material, appearance |
| World | cyan | surroundings, water, wind, stage |
| Links | pink | links to other items |
| Files | grey | open, save, export |
| More | dark grey | rarely used settings |

5. **Sizes.** Section rows are 46 px tall: 15 px title over a 12.5 px summary, 18 px icon, 4 px colour bar on the left. Settings inside use normal 15 px text.
6. **Picked item.** When the mode has a picked part (an emitter, a layer), show a `ui_kit::heading` with its name, then that part's own sections under it.
7. Icons are painted (no emoji font), and each always has its word next to it. Help > "What the section colours mean" shows the legend.
8. **Lists in the left column** get a title band, `ui_kit::list_header(ui, Kind, title, count, buttons)`: the Kind's colour down the left edge, its icon, the title, how many, and the list's buttons (Add) at the right. Pick the Kind by what the list holds, with the table above (Logic: Behaviours Parts, Fields Amount, Methods Play, Enums and Structs Shape, Controls Motion, Layers World; Game rules on and Phones Links).
9. **Small helpers.** `ui_kit::does(ui, text)`: the italic "what this is for" line under a heading. `ui_kit::counts`: big count tiles in their Kind colours ("11 boxes, 1 field"). `ui_kit::tag(colour, word)`: a dot and a word on a row, such as a field's type in its canvas pin colour.
10. **Mode tabs and tools carry pictures, not section colours**, so a colour keeps one meaning: the open one is the accent blue like every picked choice.

11. **States on buttons** (Saved, Notices) carry `ui_kit::dot(Tone, dark)` beside their word.

Check the look of every mode with the picture tour, which draws each mode with the real code and no window:
`TF_TOUR=some/folder cargo test -p terraforge ui_tour -- --ignored`.

## Theme (dark)
Background #1E2126, panel #262A30, raised #2E333A, border #3A4048, text #E6E8EB, second text #A9B0B8,
accent #6FA8DC, warning #E0B96A, error #E07A7A. Text at 15 px, headings at 19 px, small hints at 12.5 px. No blinking or bouncing.

## Panels each mode shows

Always shown: Top bar, tool options strip, Viewport, Inspector, Status bar.
The rest is declared per mode in `Mode::panels` in `apps/terraforge/src/mode_panels.rs`:

| Mode | Tool shelf | Scene list | Library | Guide | Timeline |
|---|---|---|---|---|---|
| Scene | yes | yes | yes | | |
| Terrain | yes | yes (lakes and rivers) | | | |
| Model | yes | yes (In the scene list) | | | |
| Paint and Scatter | yes | | yes | | |
| Materials | yes (nodes) | | yes (materials, textures) | | |
| Sky and Weather | | | | | |
| Characters and Rigging | yes | | | yes (rigging steps) | |
| Effects | | | | | |
| Sound | | | yes (saved sounds) | | |
| Animate | yes | | | | yes |
| Logic | | | yes (behaviours, boxes) | | |
| Menus and HUD | | | yes (screens, elements, Add) | | |

A guide started from Help > Guides, and the Help > Guides list and "What do you want to make?" themselves, show in every mode until they are stopped or closed. The Glossary (F1) and Keyboard shortcuts (Ctrl+/) bring the Guide region in the same way until they are closed.

### Adding a mode, or a panel to a mode
1. Add the mode's row to `Mode::panels`. Leave out every region it does not use (`..none`).
2. If the mode has more than one tool in `Mode::tools`, show the Tool shelf (a test checks this).
3. File menu: put the mode's items in an `if self.file_menu_shows(&[Mode::YourMode]) { ui.separator(); ... }` block in `layout.rs`, listing every mode where the item is useful (scene-wide exports also list `Mode::Scene`).
4. Do not draw a region yourself from another mode's code; ask `self.shown_panels()` if you need to know what is on screen.
