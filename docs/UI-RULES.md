# TerraForge interface rules

Every feature (terrain, scatter, weather, rigging, timeline and later ones) follows this checklist.
The layout itself is built in `apps/terraforge/src/layout.rs`.

## Fixed layout (never moves)
- Top bar: menus in words, nine mode tabs (Scene, Terrain, Model, Paint and Scatter, Materials, Sky and Weather, Characters and Rigging, Effects, Animate), save state, Undo/Redo, Settings.
- Left edge: Tool shelf (tools for the current mode, icon + name).
- Left column: Scene list (top), Library drawer of placeable objects (bottom).
- Centre: Viewport, with a one-row tool options strip on top.
- Right column: help panel (top: Guide, Glossary and Keyboard shortcuts tabs; one line when idle), Inspector (below).
- Bottom: Timeline (Animate mode; can shrink to one row), then Status bar (selection, tool hint, Notices count).
- Modes change what is inside the Tool shelf and Inspector, never panel positions.
- Each mode shows only the regions it needs (see "Panels each mode shows" below). A region the mode does not use is left out and the Viewport and Inspector grow into its space; regions never swap places. Settings > "Show every panel in every mode" keeps every region on screen instead.
- Focus mode (F11, View > Focus mode) hides every region except the Top bar, tool options strip, Viewport, Status bar and the region last clicked. It hides; it never moves. See docs/HELP-AND-FOCUS.md.
- Materials mode shows its node graph in the Viewport region and its material list in the Library region; the regions stay where they are.
- Effects mode shows its stage in the Viewport region; presets, emitters and their settings are in the Inspector.

## Checklist for every feature
1. Uses the fixed regions only: tools in the Tool shelf, settings in the Inspector, no new floating window.
2. Switching to its mode moves no panel.
3. Every tool and setting has a plain name that says what it does ("Raise ground", not "Sculpt: Draw").
4. Every control has a hover card: name, one sentence, shortcut. Write it with `.note("...")` from `crate::help::Note`, never egui's `on_hover_text` (clippy warns).
5. Technical words are defined in the hover card and listed in the Glossary (`help/glossary.rs`); the hover card then gets its "In the Glossary" line by itself. New keyboard shortcuts go in `help/keys.rs`.
6. Every icon has a text label.
7. Every number shows its unit.
8. Inspector section works in Simple view with 3 to 6 settings; the rest sits under Advanced.
9. Every change goes into the one undo list, with a plain History line ("Spread 120 pine trees").
10. Changes to more than one object, or that replace data, show a preview (ghost + count + "You can undo this") first and a Status bar line after.
11. No pop-up over the work. Notices go to the Notices list.
12. Theme colours only; colour plus a word for every state; no motion when Reduce motion is on.

A job with more than three steps also gets a guide in the Guide panel (steps marked done/current/next, Next step and Back).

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
| Model | yes | yes (model list) | | | |
| Paint and Scatter | yes | | yes | | |
| Materials | yes (nodes) | | yes (materials, textures) | | |
| Sky and Weather | | | | | |
| Characters and Rigging | yes | | | yes (rigging steps) | |
| Effects | | | | | |
| Animate | | | | | yes |

A guide started from Help > Guides shows in every mode until it is stopped. The Glossary (F1) and Keyboard shortcuts (Ctrl+/) bring the Guide region in the same way until they are closed.

### Adding a mode, or a panel to a mode
1. Add the mode's row to `Mode::panels`. Leave out every region it does not use (`..none`).
2. If the mode has more than one tool in `Mode::tools`, show the Tool shelf (a test checks this).
3. File menu: put the mode's items in an `if self.file_menu_shows(&[Mode::YourMode]) { ui.separator(); ... }` block in `layout.rs`, listing every mode where the item is useful (scene-wide exports also list `Mode::Scene`).
4. Do not draw a region yourself from another mode's code; ask `self.shown_panels()` if you need to know what is on screen.
