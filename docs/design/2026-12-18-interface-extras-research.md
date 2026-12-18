# Research: interface extras (Focus mode, Glossary, Keyboard cheat sheet)

Date: 2026-12-18. Repo: /home/claude/terraforge at commit 61bd4ac (branch main). All paths below are relative to that repo unless they start with `/` or `https://`.

## Question (from the brief)

We plan to add three extras listed under "Planned" in docs/DESIGN.md section 3: (a) Focus mode, which hides every panel except the one in use; (b) an in-app Glossary, "opened from any hover note"; (c) a Keyboard cheat sheet panel that can stay open. docs/UI-RULES.md forbids new floating windows and pop-ups over the work. The brief asked seven questions:
1. Do any of the three already exist?
2. How does the layout decide which regions are drawn, what does `Panel::show` return, how could we record the region the pointer last pressed, and where does per-frame input handling live?
3. Every keyboard shortcut, whether there is one source of truth, and whether Ctrl+Space, F1, F11, Ctrl+/ and Shift+/ are free.
4. How hover notes work, and the realistic ways to open the Glossary from a hover note.
5. A candidate glossary word list.
6. Settings, the View and Help menus, the status bar, and the Guide region.
7. Tests, CI commands, and which docs would need updating.

## How I searched

- Read the files with `cat -n`, `sed -n` and `grep -rn` across `apps/terraforge/src`, `crates/`, `docs/`, `README.md` and `.github/workflows`. Main reads: layout.rs, mode_panels.rs, app.rs (lines 30-152, 199-330, 420-470, 838-1101), modeling/keys.rs, select_tool.rs:530-570, viewport.rs:195-330 and 430-450, terrain_tools.rs:700-780, settings.rs, theme.rs, main.rs, the workflow file, README.md, and docs/DESIGN.md, UI-RULES.md, MODELING.md, TIMELINE.md, SELECTION.md, WATER.md and TEXTURE-PAINTING.md.
- The egui and eframe source is **not on disk**: `~/.cargo/registry` has no `egui-0.38*` folder, `find / -name "egui-0.38*"` found nothing, and there is no `target/` folder. Cargo.lock pins egui 0.38.1 and eframe 0.38.1. I read the egui, egui-winit and eframe 0.38.1 docs and source on docs.rs (URLs are cited inline).
- I did not build or run anything. A build needs a crate download and would create `target/`.

---

## 1. Does any of the three already exist?

**No. None of them exists in the code.** They appear only as plans in the docs.

- `grep -rniE "focus mode|glossary|cheat|shortcut sheet|keys list|key list|keyboard sheet"` over `*.rs` and `*.md` found only these:
  - docs/DESIGN.md:78 `**Focus mode** that hides every panel except the one in use.`
  - docs/DESIGN.md:79 `**In-app glossary** of key words, opened from any hover note.`
  - docs/DESIGN.md:80 `**Keyboard cheat sheet** panel that can stay open.`
  - docs/UI-RULES.md:23 `5. Technical words are defined in the hover card and listed in the Glossary.` This rule refers to a Glossary that does not exist yet.
- The word "focus" in the code always means something else: egui keyboard focus (modeling/keys.rs:32-39, library_ui.rs:699, scatter.rs:861, timeline/inspector.rs:919-925) or the timeline camera (`focus_camera`, timeline/mod.rs:517, app.rs:1025).
- The word "shortcut" in the code means only shortcut handlers (app.rs:841, modeling/keys.rs:61, select_tool.rs:538) and `ElementMode::shortcut()` (crates/tf_model/src/select.rs:31). Nothing calls `ElementMode::shortcut()`; see section 3.
- Closest existing pieces:
  - docs/DESIGN.md:24-32, "1. Key words", defines 7 words: Heightmap, Brush, Scatter, Rig, Timeline, Crate and glTF.
  - The README "Controls" table (README.md:67-89) and the key lists in docs/MODELING.md:39-43, docs/TIMELINE.md:21-23, docs/SELECTION.md:12-22, docs/WATER.md:12-16 and docs/TEXTURE-PAINTING.md:9,26,27.
  - The status bar hint line per tool (terrain_tools.rs:727-779, modeling/keys.rs:226-246, select_tool.rs ~528-533).
  - "Settings > Show every panel in every mode" (settings.rs:131-132, mode_panels.rs:120-122). It is the opposite of Focus mode and uses the same mechanism.
- No git branch has this work: `git branch -a` shows only main and origin/main, and `git log --all --oneline | grep -iE "focus|glossar|cheat|shortcut|keys"` matched only timeline "keys" commits.

## 2. Layout, region drawing, and per-frame input

### Which regions are drawn

- `EditorApp::layout` (layout.rs:157-228) draws the regions in this order. egui requires outer panels first and the CentralPanel last.
  1. `Panel::top("top_bar")`, fixed at 40 px (layout.rs:161-163). **Always drawn.**
  2. `Panel::bottom("status_bar")`, fixed at 34 px (layout.rs:164-166). **Always drawn.**
  3. `let shown = self.shown_panels();` (layout.rs:169).
  4. If `shown.timeline`: `Panel::bottom(format!("timeline_{g}"))`. It is either fixed at 34 px or resizable with default 190 and range 80-400, depending on `layout_state.timeline_small` (layout.rs:170-181).
  5. If `shown.tool_shelf`: `Panel::left("tool_shelf")`, fixed at 132 px (layout.rs:183-187).
  6. If `shown.left_column()`: `Panel::left(format!("left_column_{g}"))`, resizable 180-420, default 230 (layout.rs:188-194). Inside it (layout.rs:618-644): the Scene list is a `Panel::top(format!("scene_list_{g}"))` when the Library is also shown, and the Library is a `CentralPanel`. When only the Scene list is shown, it takes a `CentralPanel` for the whole column.
  7. `Panel::right(format!("right_column_{g}"))`, resizable 260-520, default 320 (layout.rs:195-199). **Always drawn.** Inside it (layout.rs:732-760): the Guide is a `Panel::top("guide")` when `shown_panels().guide`, and the Inspector is a `CentralPanel`.
  8. `CentralPanel::no_frame()` (layout.rs:201-223). Inside it: `Panel::top("tool_options")` at 40 px (**always drawn**), then a nested `CentralPanel::no_frame()` that holds the viewport, or the material or texture canvas in Materials mode.
  9. After the panels it calls `settings_window`, `notices_window` and `left_off_card` (layout.rs:225-227).
- `g = self.layout_state.generation` (layout.rs:159). View > Reset layout increments it (layout.rs:567-577), which gives the resizable panels new ids so egui forgets their dragged sizes (layout.rs:138-147).
- `Panels` (mode_panels.rs:22-61) has five booleans: `tool_shelf`, `scene_list`, `library`, `guide` and `timeline`, plus `Panels::EVERY` (:40-46), a private `NONE` (:49-55) and `left_column()` (:58-60). The module doc (mode_panels.rs:8-9) says: "The Top bar, the tool options strip, the Viewport, the Inspector and the Status bar are always shown, so they are not in [`Panels`]."
- `Mode::panels()` (mode_panels.rs:63-115) has one row per mode, matching the table in docs/UI-RULES.md:43-53.
- `EditorApp::shown_panels()` (mode_panels.rs:117-128) returns `Panels::EVERY` when `settings.show_every_panel` is on. Otherwise it returns `mode.panels()`, and it forces `guide = true` while a guide is running.
- `file_menu_shows()` (mode_panels.rs:130-133) decides which File menu items show.
- Tests in mode_panels.rs:136-163 check that a mode with more than one tool shows the Tool shelf, that only Animate shows the Timeline, and that EVERY covers every region.
- **What this means for Focus mode:** `shown_panels()` is already the one place that decides which optional regions show (docs/UI-RULES.md:61 says "ask `self.shown_panels()`"). But it cannot hide the right column (Inspector), the tool options strip, the top bar or the status bar, because those are drawn unconditionally at layout.rs:161-166, 195-199 and 202-212. Hiding the Inspector or the viewport would need new conditions in `layout()`, or a wider `Panels` struct.

### What `Panel::show` returns in egui 0.38.1

- `pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R>`. `show_inside` is a deprecated alias. `show_collapsible` returns `Option<InnerResponse<R>>`. Source: https://docs.rs/egui/0.38.1/egui/containers/panel/struct.Panel.html
- The returned `InnerResponse` comes from `frame.show(...)`. Its `response.rect` is the panel's outer rect after clamping. The panel also stores that rect in `PanelState` (`outer_rect`) in context memory under its id. Source: https://docs.rs/crate/egui/0.38.1/source/src/containers/panel.rs
- `Frame::show` ends with `ui.allocate_rect(self.outer_rect(), Sense::hover())` (https://docs.rs/crate/egui/0.38.1/source/src/containers/frame.rs). So the response has a correct `rect` and `hovered()` / `contains_pointer()`, but **no click sense**: `clicked()` will not fire on a panel response.
- `CentralPanel::show` also returns the `InnerResponse` from `frame.show` and stores no `PanelState` (same panel.rs source).
- **Today the app ignores every return value.** All the `.show(ui, |ui| ...)` calls in layout.rs:161-223 and 618-644 drop the result.

### Recording which region the pointer last pressed (a clean way)

- egui 0.38.1 `PointerState` has `any_pressed()` ("Was any pointer button pressed (`!down -> down`) this frame?"), `press_origin()`, `interact_pos()` and `primary_pressed()`. Source: https://docs.rs/egui/0.38.1/egui/struct.PointerState.html
- `Context` has `layer_id_at(pos) -> Option<LayerId>` ("Top-most layer at the given position") and `is_pointer_over_egui()`. Source: https://docs.rs/egui/0.38.1/egui/struct.Context.html
- The app already uses this pattern once. The "Where you left off" card closes itself with `i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| ...!r.contains(p))` (layout.rs:972-978).
- A clean approach that follows from the above:
  1. Keep the `InnerResponse` from each `Panel::show` / `CentralPanel::show` in `layout()`.
  2. Right after each one, if `ctx.input(|i| i.pointer.any_pressed())` and `interact_pos()` is inside `resp.response.rect`, store a `Region` value on `EditorApp`.
  3. Nested regions (Scene list inside the left column, Guide inside the right column, tool options and viewport inside the central panel) are drawn after their parent, so a later write naturally overwrites the parent's write.
- Caveat: menus, the Settings and Notices windows (`egui::Window`) and the left-off card (`egui::Area`) sit over the panels on higher layers. To ignore presses that land on them, check that `ctx.layer_id_at(pos)` has `order == Order::Background`. This check is my inference from the API, not tested.
- Timing: `layout()` runs **after** `handle_shortcuts()` in the same frame (app.rs:1057 then :1061). A key handled in `handle_shortcuts` therefore sees the region recorded in the previous frame, which is fine for a "toggle Focus mode" key.

### Per-frame input order

`impl eframe::App for EditorApp` (app.rs:1043-1091):
- `raw_input_hook` (app.rs:1044-1048): only in Model mode, it calls `modeling::take_tab` to strip Tab before egui moves keyboard focus (modeling/keys.rs:32-57).
- `ui()` (app.rs:1050-1073) runs, in order:
  1. Theme apply, when settings changed (app.rs:1051-1054).
  2. `look_hover = None`.
  3. **`handle_shortcuts(ctx)`** (app.rs:1057).
  4. `handle_dropped_scene`, then `handle_dropped_models`.
  5. **`layout(ui, frame)`** (app.rs:1061). Panel contents read their own input here, for example the viewport camera keys and the graph Delete key.
  6. The `commit_*` calls, `autosave_tick` and `update_title` (app.rs:1062-1072).
- `handle_shortcuts` (app.rs:841-1003) runs, in order:
  1. Undo/redo.
  2. Save, save as, open and new. These run "even while typing in a field" (app.rs:859).
  3. Model mode: `model_shortcuts`. Every mode except Materials: `select_shortcuts` (app.rs:883-888).
  4. Materials mode handles dropped files and **returns** (app.rs:890-898).
  5. Dropped heightmap.
  6. Esc (app.rs:902-912), then Enter when no text field has focus (app.rs:914-922).
  7. **Returns early if `ctx.egui_wants_keyboard_input() || pointer.secondary_down()`** (app.rs:924-926). Its comment: "typing in a field, or flying with WASD".
  8. Number keys and `[` `]` (app.rs:927-976), F (app.rs:980-990), Space (app.rs:991-997), and in Animate mode `timeline_keys` (app.rs:998-1000, 1006-1036).
- `save()` (app.rs:1075-1080) writes settings, the left-off note, the layout state and the Unity project path to eframe storage.

## 3. Every keyboard shortcut

There is **no single source of truth**. Key handling lives in at least 8 places: app.rs, modeling/keys.rs, select_tool.rs, viewport.rs, graph_view.rs, materials.rs, textures.rs and texture_paint/mod.rs. The descriptive text lives in yet more places:
- `Tool::key()` (app.rs:137-147) and the "Key: X" endings in `Tool::help()` (app.rs:124-130).
- Hard-coded "Key: ..." in hover notes (for example characters/panels.rs:309, :588; timeline/inspector.rs:280, 408, 442, 665; materials.rs:576, 995; textures.rs:1264, 2079; select_tool.rs:471-507; effects/view.rs:404, 417; viewport.rs:195-199).
- Menu labels with keys (layout.rs:312-333, 539-555).
- The status bar hints (terrain_tools.rs:727-779, modeling/keys.rs:226-246, select_tool.rs ~528-533).
- The docs (README.md:67-89, MODELING.md:39-43, TIMELINE.md:21-23, SELECTION.md:12-22, WATER.md:12-16, TEXTURE-PAINTING.md:9,26,27).

Only `Tool::key()` is used both to show a key (layout.rs:608) and to handle it (app.rs:942).

### How egui matches keys (this matters for "free" keys)

- `consume_key` and `consume_shortcut` use `Modifiers::matches_logically`, so **extra Shift and Alt are ignored** but Ctrl/Cmd must match. Source: https://docs.rs/egui/0.38.1/egui/struct.InputState.html and https://docs.rs/egui/0.38.1/egui/struct.Modifiers.html
- `key_pressed(k)` ignores modifiers entirely; it is "Was the given key pressed this frame?" (InputState docs). So every `key_pressed(Key::F)`, `key_pressed(Key::Space)`, `key_pressed(Key::Num1..7)`, `[`, `]`, Delete, arrows, Home, End and K below **also fires with Ctrl, Shift or Alt held**, unless an earlier `consume_*` call removed the event.

### Global (every mode)

| Keys | Action | Where | Notes |
|---|---|---|---|
| Ctrl+Z | Undo | app.rs:843, 851, 857-858 | consume_shortcut; runs even while typing |
| Ctrl+Y, Ctrl+Shift+Z | Redo | app.rs:844-845, 849-850, 855-856 | |
| Ctrl+S | Save scene | app.rs:861, 867, 874-875 | runs even while typing (app.rs:859) |
| Ctrl+Shift+S | Save scene as | app.rs:860, 866, 872-873 | |
| Ctrl+O | Open scene | app.rs:862, 868, 877-878 | |
| Ctrl+N | New scene | app.rs:863, 869, 880-881 | |
| Ctrl+Q | Quit (egui built-in) | egui `Options::quit_shortcuts` default Cmd/Ctrl+Q (https://docs.rs/egui/0.38.1/egui/struct.Options.html) | the app does not change it |
| Ctrl+Plus, Ctrl+=, Ctrl+Minus, Ctrl+0 | Zoom the UI (egui built-in) | egui `Options::zoom_with_keyboard` default true; keys in https://docs.rs/crate/egui/0.38.1/source/src/gui_zoom.rs | the app does not turn it off (main.rs:35-48); this zoom is separate from `settings.ui_scale` (theme.rs:8) |
| Ctrl+C / Ctrl+X / Ctrl+V | Arrive as Copy / Cut / Paste events (egui-winit) | https://docs.rs/crate/egui-winit/0.38.1/source/src/lib.rs | |
| Tab, Shift+Tab, arrow keys (when a widget is focused), Esc | egui keyboard focus: next, previous, direction, clear | https://docs.rs/crate/egui/0.38.1/source/src/memory/mod.rs | |

### Every mode except Materials (handle_shortcuts after the Materials return)

| Keys | Action | Modes | Where |
|---|---|---|---|
| Esc | Cancel a ramp, then a character preview, then an effect preview, then a terrain or water preview | not Materials | app.rs:903-912 |
| Enter | Apply a terrain or water preview (not a ramp), then a character preview, then an effect preview | not Materials, not while typing | app.rs:914-922 |
| 1 | Look around tool | not Materials | app.rs:928-930 |
| 2-7 | Pick this mode's tool with that `Tool::key()`. If the mode has none, the status says which mode has it | not Materials | app.rs:931-956; keys in app.rs:137-147 |
| `[` / `]` | Brush size smaller / larger (÷1.2 / ×1.2). Paint texture has its own limits | not Materials | app.rs:957-976 |
| F | Frame: the effect (Effects), the picked models (Model), the character (Characters, if loaded), otherwise the whole terrain | not Materials | app.rs:980-990 |
| Space | Characters: play or pause the clip. Effects: play or pause the effect | Characters, Effects | app.rs:991-997 |

`Tool::key()` (app.rs:137-147) gives:
- 1 = Look.
- 2 = Sculpt, Markers or Select.
- 3 = Paint, Pose, Lake, Move or Prepare.
- 4 = Scatter, River, Turn or RenderImages.
- 5 = Erase, Ripple or Resize.
- 6 = Plants or Knife.
- 7 = PaintTexture.

Which tool a key picks depends on the mode's tool list (layout.rs:91-120).

All the number, bracket, F and Space keys are skipped while typing in a field or while the right mouse button is held (app.rs:924-926).

### Select / copy / paste (every mode except Model and Materials)

`select_shortcuts` (select_tool.rs:538-570), called at app.rs:886-888:
- Ctrl+C (Copy event) copies the selection.
- Ctrl+V (Paste or PasteImage event, or Key V with Ctrl) starts a paste.
- Esc stops pasting, or with the Select tool selects nothing. This only happens when no preview, ramp or character preview is open.
- It is skipped while typing.

### Model mode (modeling/keys.rs:61-125), skipped while typing or flying

- Ctrl+B Bevel, Ctrl+R Loop cut, Ctrl+J Join models, Ctrl+I Invert selection, Ctrl+L Linked, Ctrl+T Triangulate (keys.rs:88-93).
- Alt+A Select none, Shift+D Duplicate, Shift+N Point faces outside (keys.rs:94-96).
- Plain keys (keys.rs:97-116), all via `consume_key(NONE, ...)`, so extra Shift and Alt still match:
  - Enter applies.
  - Esc cancels.
  - G Move, R Turn, S Resize, K Knife.
  - A All, X or Delete Delete.
  - E Extrude, I Inset, M Merge, J Connect.
- Ctrl+C / Ctrl+V copy and paste models (keys.rs:69-80).
- Tab toggles Edit shape (keys.rs:32-57, 117-118; app.rs:1044-1048).
- Then the global number keys, `[` `]` and F (frame picked models) still run.
- **Doc/code mismatch:** docs/MODELING.md:60 says "Points, edges or faces (keys 1, 2, 3 as in Blender)". `ElementMode::shortcut()` returns "1"/"2"/"3" (crates/tf_model/src/select.rs:31-37), but nothing calls it, and in Model mode 1/2/3 pick the Look/Select/Move tools (app.rs:927-956 with layout.rs:101-109).

### Materials mode (handle_shortcuts returns at app.rs:897)

- F fits the graph to the view: material graph at materials.rs:631-633, texture graph at textures.rs:1305-1307.
- Delete or Backspace removes the picked nodes, only while the pointer is over the canvas and nothing is being typed (graph_view.rs:473-476).
- Shift+click adds a node to the picked set (graph_view.rs:7, :223).
- The global undo, redo, save, open and new keys still work. Number keys, Esc, Enter and Space do not.

### Animate mode (timeline_keys, app.rs:1006-1036)

- Space plays or pauses.
- Left / Right step one frame.
- Home / End jump to the start / end.
- K keys the camera at the play head (says so if there is no camera track).
- Delete removes the picked key, strip or track.
- All use `key_pressed`, so they ignore modifiers.
- docs/TIMELINE.md:21 says "pointer over the editor", but the code has no pointer check, only the typing and right-mouse checks at app.rs:924-926.

### Viewport camera and mouse modifiers (inside layout, per panel)

- Fly while dragging with the right mouse button: W/S forward and back, A/D left and right, Q/E down and up, Shift ×3 (viewport.rs:212-232). These are `key_down`, read only while flying.
- Mouse wheel: fly speed while flying, or dolly; middle drag pans (viewport.rs:238-260).
- Shift while sculpting: raise becomes lower and the other way round (viewport.rs:300, 320-327).
- Shift while painting the ground: remove (viewport.rs:300-306).
- Shift with Plants: remove (viewport.rs:440).
- Shift with Scatter or Erase: swap place and erase (scatter.rs:716, 763).
- Ctrl+click on a Library tile: add it to the set (scatter.rs:627).
- Select tool: Shift adds, Ctrl takes away (select_tool.rs:262-270). Model picking: Shift and Ctrl (modeling/view.rs:203).
- Water Ripple: Shift+click throws a skipping stone (water_ui.rs:314).
- Paint texture: Ctrl+drag moves the stencil or the projected picture, Alt+click sets the clone source (texture_paint/mod.rs:661-690).
- Library tag box: Enter adds the tag (library_ui.rs:699).

### Are the candidate keys free?

| Combo | Bound in the app? | Bound by egui / eframe / egui-winit? | Verdict |
|---|---|---|---|
| **F1** | No. No `Key::F1` anywhere (grep for `Key::` across apps and crates) | egui-winit only maps `NamedKey::F1 => Key::F1` and does nothing else with it (egui-winit lib.rs) | **Free in every mode** |
| **F11** | No | Mapped to `Key::F11` only. No fullscreen handling found in egui-winit lib.rs. eframe has no built-in F11 that I found | **Free in every mode**. The fullscreen toggle would have to be written by us, if that is wanted |
| **Ctrl+Space** | Not as a combo, but `key_pressed(Key::Space)` ignores modifiers, so today **Ctrl+Space also plays or pauses** in Characters and Effects (app.rs:991-997) and Animate (app.rs:1012) | None found. egui-winit sends no Text event when Ctrl is held | **Usable if consumed first.** A handler must `consume_shortcut(Ctrl+Space)` before app.rs:991 and :1012 read Space, or those will also fire |
| **Ctrl+/** | No `Key::Slash` anywhere | `KeyCode::Slash` maps to `Key::Slash` (egui-winit lib.rs). No built-in use | **Free in every mode.** On non-US layouts the logical key may not be `/`; not checked |
| **Shift+/ (?)** | No `Key::Questionmark` anywhere | The logical key "?" becomes `Key::Questionmark` through `Key::from_name` (`"?" \| "Questionmark" => Self::Questionmark`, https://docs.rs/crate/egui/0.38.1/source/src/data/key.rs). It also sends Text("?") to a focused text field | **Free**, but it must be skipped while typing (`egui_wants_keyboard_input`), and the physical key for "?" differs by keyboard layout |

Other key combos already taken:
- Esc and Enter: global, and Model mode.
- Tab: Model mode, and egui focus elsewhere.
- 1-7, `[`, `]`, F, Space.
- G R S K A X E I M J and Delete: Model mode.
- K, arrows, Home, End and Delete: Animate mode.
- Ctrl+ Z Y S O N C V B R J I L T: global or Model mode.
- Ctrl+Shift+ Z and S.
- Alt+A, Shift+D, Shift+N: Model mode.
- Ctrl+Q, Ctrl+Plus, Ctrl+=, Ctrl+Minus, Ctrl+0: egui built-ins.
- W A S D Q E: only while the right mouse button is held over the viewport.

## 4. Hover notes and the Glossary link

### How hover notes are shown today

- `grep` counts in apps/terraforge/src:
  - `.on_hover_text(`: **527** call sites.
  - `.on_disabled_hover_text(`: **11** (materials.rs:520; textures.rs:936, 1203; characters/panels.rs:39, 353, 491; timeline/inspector.rs:75, 673, 806, 817, 834).
  - `on_hover_ui`, `on_hover_text_at_pointer` and `show_tooltip_*`: **0**.
- Largest per file: render_art.rs 69, textures.rs 52, texture_paint/panels.rs 47, layout.rs 43, terrain_tools.rs 37, library_ui.rs 36, modeling/panels.rs 34, characters/panels.rs 34, materials.rs 31, effects/panel.rs 30, timeline/inspector.rs 28, scatter.rs 25.
- Several small helpers take a `help: &str` and call `on_hover_text` inside, so one call site serves many controls:
  - `tool_button` (modeling/panels.rs:15-19)
  - `wide_button` (texture_paint/panels.rs:16)
  - `heading` (library_ui.rs:295)
  - `part_of_width` (textures.rs:802)
  - `pair` (textures.rs:845)
- The delay before a note appears is `style.interaction.tooltip_delay = s.hover_speed.delay()` (theme.rs:25): Fast 0.3 s, Slow 1.0 s (settings.rs:78-84).
- Tooltip text is plain strings. It does not follow the "name, one sentence, shortcut" card format of UI-RULES.md:22 everywhere, and keys are written in by hand ("Key: G").

### What egui 0.38.1 offers (read from docs.rs; source not on disk)

- `Response::on_hover_text(text)` calls `self.describe_for_accessibility(text.text())` and then `self.on_hover_ui(|ui| ui.add(Label::new(text)))`. `on_hover_ui` calls `Tooltip::for_enabled(&self).show(add_contents)`. Source: https://docs.rs/crate/egui/0.38.1/source/src/response.rs
- `Response::is_tooltip_open()` means "Was the tooltip open last frame?" and calls `Tooltip::was_tooltip_open_last_frame(&self.ctx, self.id)`. `Response::show_tooltip_ui` / `show_tooltip_text` always show a tooltip. Source: https://docs.rs/egui/0.38.1/egui/response/struct.Response.html
- Tooltip state (https://docs.rs/crate/egui/0.38.1/source/src/containers/tooltip.rs):
  - Per layer, `widget_with_tooltip`. It is only accessed inside that file; **no public function returns "the widget whose tooltip is showing"**.
  - Per widget, `widget_tooltips` (bounding rect, count).
  - Tooltip area id = `widget_id.with(tooltip_count)` on `Order::Tooltip`.
  - Public helpers: `Tooltip::was_tooltip_open_last_frame(ctx, widget_id)`, `next_tooltip_id`, `tooltip_id`, `should_show_tooltip`, `seconds_since_last_tooltip`.
- **The tooltip text is not stored anywhere readable.** It is painted as a Label. Its only other copy goes to the AccessKit node description, and only if that widget already has an AccessKit node (response.rs source above).
- **Interactive tooltips:** a tooltip that holds interactive widgets becomes interactable. It stays open while the pointer moves toward it or over it, and buttons and links in it "will stick around when you try to click them" (tooltip.rs source). Plain tooltips let hover pass through.
- `WidgetInfo` comes from `Response::widget_info(make_info)` and is for accessibility. The tooltip text is not passed into it.
- Reading the shapes painted on the `Order::Tooltip` layer: I found no public API for reading painted shapes back in these pages. **Not checked further; treat it as unavailable.**

### Realistic options for "open the Glossary from any hover note"

All options except D need the 527 + 11 call sites to go through one helper. `on_hover_text` is an inherent method of `Response`, so an extension trait cannot override it under the same name. Each call site has to be renamed, for example `.on_hover_text(` becoming `.note(`. The helpers listed above cover more controls per site.

- **A. Interactive hover card with a word link.** The helper calls `on_hover_ui`, shows the text, and adds a small "Glossary: <word>" button for each glossary word found in the text. Clicking it opens the Glossary region at that word.
  - Pros: literally "opened from any hover note"; uses an egui-supported behaviour (interactive tooltips stay open while you move to them).
  - Cons: the card changes look and size. Interactive tooltips stay open longer, which may feel less calm. The card needs a word matcher, such as a list of terms and their spellings. Reduce-motion and accessibility effects need checking.
- **B. Plain card, plus a key that opens the Glossary for "the note under the mouse".** The helper keeps `on_hover_text` and, when `response.hovered()` (or `is_tooltip_open()`), writes the text into `ctx.data_mut(|d| d.insert_temp(Id::new("hover_note"), text))` or onto `EditorApp`. A key such as F1 (free, see section 3) or a status bar button opens the Glossary filtered to the words in that note. The card can end with a short line such as "F1: glossary".
  - Pros: the card stays non-interactive; works from the keyboard; small change per site.
  - Cons: users must learn a key. With the mouse it needs a second step (status bar), because the note disappears when the pointer leaves.
- **C. A + B together.** A key plus a link for the mouse. Most complete; most work.
- **D. No call-site change.** Read the AccessKit description of the hovered widget. It needs AccessKit forced on, a way to get the hovered widget id, and a way to read node descriptions back. I could not confirm a public path for the last two. **Fragile; not recommended.**
- **E. Lowest effort.** Help > Glossary (and a Glossary region) with search, plus the hover notes keep defining words inline as UI-RULES.md:23 asks. This does not meet "opened from any hover note"; it is listed only as a fallback.

Where the Glossary would sit is a design question, not answered here. The relevant facts:
- The UI rules allow only the fixed regions (UI-RULES.md:19, 29).
- Two exceptions already exist. Settings and Notices are `egui::Window`s that are centred, not draggable and opened only when asked (`fixed_window`, layout.rs:1038-1053, used at :939-963). The left-off card is an `egui::Area` (layout.rs:966-1035).

## 5. Candidate Glossary words (56)

Definitions are in plain words, taken from or consistent with the cited text. Locations are examples, not every use.

| # | Word | Plain definition | Where it is used |
|---|---|---|---|
| 1 | Heightmap | A grid of numbers, one height per point; the terrain is drawn from it. | DESIGN.md:26; guide.rs:24; layout.rs:361 |
| 2 | Brush | A circle you drag over the scene that changes what is under it. | DESIGN.md:27; scatter.rs:247; status hints terrain_tools.rs:748-753 |
| 3 | Scatter | Placing many copies of objects (trees, rocks) by painting them on. | DESIGN.md:28; app.rs:82, 108 |
| 4 | Rig / rigging | The hidden skeleton inside a character that lets it bend, and the job of adding it. | DESIGN.md:29; layout.rs:60; characters/panels.rs:19 |
| 5 | Skeleton | The set of linked bones inside a character. | render_art.rs:1332; layout.rs:462 |
| 6 | Bone | One stiff part of a skeleton that moves the part of the model around it. | app.rs:81, 106 |
| 7 | Joint markers | Dots that show where a character's joints are before the skeleton is made. | app.rs:80, 105 |
| 8 | Skin (skinning) | Joining the model to its skeleton so the surface bends with the bones; 0 makes sharp robot-like bends, 1 makes soft ones. | characters/panels.rs:343-348; DESIGN.md:195 |
| 9 | Pose | One position of all a character's bones. | app.rs:81; DESIGN.md:192 |
| 10 | Clip | A recorded animation, such as a walk, that can be played on a character. | layout.rs:462; characters/panels.rs:588 |
| 11 | IK (inverse kinematics) | Moving a hand or foot and letting the arm or leg work out how to follow. | DESIGN.md:110, 192; CHARACTERS.md:44; the UI says "drag a hand or foot" (app.rs:106) |
| 12 | Humanoid | Unity's standard set of bone names for two-legged characters. | DESIGN.md:194; CHARACTERS.md:110 |
| 13 | Timeline | A strip of time where you set what happens when. | DESIGN.md:30; UI-RULES.md:12 |
| 14 | Track | One row on the Timeline for one thing (camera, character, weather). | TIMELINE.md:4, 27 |
| 15 | Key (keyframe) | A saved value at one moment on the Timeline; between keys the value moves smoothly. | guide.rs:96; timeline/inspector.rs:280, 665; DESIGN.md:199 |
| 16 | Play head | The line on the Timeline that marks the current moment. | guide.rs:96; timeline/panel.rs:163 |
| 17 | Easing | How a value speeds up or slows down between two keys ("Smooth start", "Smooth start and stop"). | TIMELINE.md:39-45; DESIGN.md:199 |
| 18 | Camera cut | A jump from one camera to another at a moment in the shot. | timeline/panel.rs:163; DESIGN.md:199 |
| 19 | Field of view (lens) | How wide the camera sees, in degrees. | timeline/inspector.rs:704 |
| 20 | glTF (.glb, .gltf) | An open 3D file format that Unity, Godot, Blender and Unreal read; keeps skeletons and clips. | DESIGN.md:32; characters/panels.rs:197; layout.rs:352, 462 |
| 21 | FBX | A 3D file format; TerraForge reads only the shape and writes static models. | characters/panels.rs:197; layout.rs:473; DESIGN.md:149, 154 |
| 22 | OBJ | A simple 3D file format that holds only the shape. | layout.rs:352; DESIGN.md:150 |
| 23 | glTFast | A Unity package that imports glTF files. | app.rs:820; DESIGN.md:148 |
| 24 | Mesh | The surface of a model, made of points, edges and faces. | app.rs:115; MODELING.md:50 |
| 25 | Point / edge / face | A corner, a line between two corners, and a flat piece of surface. | modeling/panels.rs:787-789 |
| 26 | n-gon | A face with more than four corners. | MODELING.md:51 |
| 27 | Low-poly | A model built from few faces, for a simple stylised look. | guide.rs:48; DESIGN.md:45 |
| 28 | Triangles / triangulate | The smallest faces; triangulate cuts faces into triangles. | library_ui.rs:557; modeling/panels.rs:948-951 |
| 29 | Extrude | Pulls faces, edges or points out, making new sides. | guide.rs:56; MODELING.md table; modeling/mod.rs:121 |
| 30 | Inset | Makes a smaller face inside a face. | guide.rs:56; MODELING.md table |
| 31 | Bevel | Rounds or cuts off edges, with a width and a number of steps. | guide.rs:56, 60; MODELING.md table |
| 32 | Loop cut | Cuts a ring around a model. | guide.rs:56; MODELING.md table |
| 33 | Subdivide | Cuts faces or edges into smaller ones. | modeling/mod.rs:126; MODELING.md:80 |
| 34 | Modifier | A change (such as Mirror or Bevel) laid over a model that changes nothing for good until it is applied. | guide.rs:60; layout.rs:476; modeling/panels.rs:494-512 |
| 35 | Mirror | A modifier that builds one half and copies it to the other side. | guide.rs:59-60 |
| 36 | UV map | How a model's surface is laid out flat, so a picture can be wrapped onto it. | guide.rs:48; modeling/panels.rs:1056 |
| 37 | Unwrap / seam | Unwrap lays faces flat; seams are the edges where it cuts the surface open. | modeling/panels.rs:1059, 1071; MODELING.md:52 |
| 38 | Smooth shading / hard edge | Whether light makes a surface look rounded, and where that rounding stops. | library_ui.rs:966; MODELING.md:52-53 |
| 39 | Texture | A picture that gives a surface its colour or bumps. | look_ui.rs:125; TEXTURES.md:1-7 |
| 40 | Material | Everything about how a surface looks: colour, shine, bumps. | MATERIALS.md:3-6 |
| 41 | Node / node graph | Boxes linked by lines that build up a material or texture step by step. | MATERIALS.md:3-5; UI-RULES.md:15; status hint terrain_tools.rs:732 |
| 42 | Shader | The small program the graphics card runs to draw a surface. | materials.rs:1093; MATERIALS.md:3 |
| 43 | URP | Unity's Universal Render Pipeline, the Unity setup TerraForge exports to. | materials.rs:1093; LOOKS.md:6 |
| 44 | Base colour | The colour of a surface with no light or shadow. | textures.rs:173 |
| 45 | Normal map | Bumps stored as colours (flat is blue-purple); Unity uses it as the Normal Map. | textures.rs:175; TEXTURES.md:55, 72 |
| 46 | Roughness / metallic | Shiny or matte (black is shiny); bare metal or not (white is metal). | textures.rs:177-178; app.rs:129 |
| 47 | Ambient occlusion | Dark where light hardly reaches, such as gaps between bricks. | textures.rs:181 |
| 48 | Glow (emission) | Light a surface gives off by itself. | textures.rs:183; app.rs:129 |
| 49 | Mask map | One picture that packs several surface settings, for Unity. | terrain_tools.rs:1050; MATERIALS.md:84 |
| 50 | Paint layer / splat map | A ground material painted on the terrain, and the picture that stores where each one is. | layout.rs:372; terrain_tools.rs:565; TERRAIN.md:93 |
| 51 | Erosion | Wearing the ground down the way rain and crumbling do. | terrain_tools.rs:227-233; TERRAIN.md:17, 30 |
| 52 | Detail levels (LOD) | Lower-detail copies of a model that Unity draws when it is small on screen. | library_ui.rs:724-725; app.rs:115 |
| 53 | Particle / emitter | Tiny pieces that make an effect; each emitter makes one kind. | layout.rs:84; effects/panel.rs:121; EFFECTS.md:4 |
| 54 | Preset | A ready-made set of settings to start from. | render_art.rs:745; effects, weather, looks, water |
| 55 | Stencil / clone / project | Paint-texture helpers: paint only where a picture is light; copy from one spot to another; lay a picture onto the model. | texture_paint/mod.rs:60-61, 1107; TEXTURE-PAINTING.md:26-27 |
| 56 | Sprite sheet | The frames of an animation in a grid in one picture, for 2D games. | render_art.rs:63, 75 |

Further candidates if the list should grow:
- Hatching (look_ui.rs:111), Light bands / toon (look_ui.rs:81), Outline (look_ui.rs:103).
- Sway and Gusts (app.rs:111; weather_ui.rs:114), Ramp (viewport.rs:387), 16-bit RAW / byte order (terrain_tools.rs:543-544).
- Autosave and .tfscene (layout.rs:245, 320), Inspector, Viewport, Tool shelf (UI-RULES.md:7-12).
- Crate (DESIGN.md:31). It is developer-only; probably leave it out of an in-app glossary.

Some words are used in the docs but never in UI strings: IK, Humanoid, WGSL, n-gon, instancing and URP-only terms (a case-sensitive word-boundary grep over UI strings found 0 for IK, WGSL and Humanoid). They are lower priority for an in-app glossary.

## 6. Settings, menus, status bar, Guide region

### Settings

- `Settings` struct (settings.rs:107-133), with `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]` and `#[serde(default)]`. Fields:
  - `ui_scale: f32`, `theme: Theme`, `detail: Detail`, `reduce_motion`, `show_grid`, `show_hints`
  - `look_speed: f32`, `invert_y`, `hover_speed: HoverSpeed`, `guide_pacing: GuidePacing`
  - `show_left_off`, `weather_view: WeatherView`, `autosave_minutes: u32`, `show_every_panel`
- Defaults are at settings.rs:142-160. Notably `reduce_motion: true`, `detail: Simple`, `hover_speed: Fast` and `show_every_panel: false`.
- Because of `#[serde(default)]`, a new field such as `focus_mode` or `cheat_sheet_open` loads with its default from older saves.
- Persistence:
  - Loaded with `load(cc, eframe::APP_KEY)` (app.rs:298, helper at app.rs:1093-1101).
  - Saved in `save()` with `eframe::set_value(storage, eframe::APP_KEY, &self.settings)` (app.rs:1076), along with `LEFT_OFF_KEY`, `LAYOUT_KEY` and `UNITY_PROJECT_KEY` (app.rs:30-32, 1077-1079).
  - The eframe feature `persistence` is on (Cargo.toml:34).
  - eframe stores this in `storage_dir(app_id)`: `C:\Users\UserName\AppData\Roaming\APP_ID\data` on Windows and `~/.local/share/APP_ID` on Linux (https://docs.rs/eframe/0.38.1/eframe/fn.storage_dir.html). APP_ID here is "TerraForge" (main.rs:45). The file name `app.ron` is from memory, not checked.
  - The UI says "Settings are saved when you close TerraForge." (layout.rs:1139)
- Applying settings: `theme::apply` runs when settings differ from `applied_settings` (app.rs:1051-1054). It sets zoom, visuals, animation time (0 with reduce motion) and tooltip delay (theme.rs:7-35).
- The Settings window (`settings_window`, layout.rs:955-963; contents layout.rs:1055-1140) is a centred, fixed `egui::Window` opened by the top bar "Settings" button (layout.rs:243-249).
- `LayoutState` (layout.rs:138-147: `generation`, `timeline_small`) is saved separately under `LAYOUT_KEY`. A per-session UI state such as "cheat sheet open" could go in `LayoutState` instead of `Settings`. That is a design choice, not made here.

### View and Help menus

- **View** (layout.rs:551-578):
  - "Show picked models   F" (Model mode only)
  - "Show whole terrain   F"
  - Grid lines checkbox
  - "Control hints in the bottom bar" checkbox
  - separator
  - "Where you left off"
  - "Reset layout", which bumps `generation`, resets `timeline_small` and sets a status message
- **Help** (layout.rs:579-586): a "Guides" heading and one button per guide in `guide::ALL` (guide.rs:110: Make a new terrain, Make a game prop, Make a short shot). Nothing else.
- **Edit** (layout.rs:537-550): Undo and Redo with keys in the labels.
- The menus are plain `ui.menu_button`s, not egui's MenuBar, so the mode tabs fit on the same row (layout.rs:306-308).

### Status bar (layout.rs:907-935)

Left to right:
1. Bold tool name, `status_tool_name()` (terrain_tools.rs:707-725).
2. If `settings.show_hints`: the tool hint, `status_hint()` (terrain_tools.rs:727-779). It delegates to `model_hint()` (modeling/keys.rs:226-246) and `select_hint()` (select_tool.rs ~528-533). Materials has its own fixed hint (terrain_tools.rs:731-733).
3. "Selected: ..." when the Select tool has a selection.
4. The scatter preview line, or `self.message`, the last thing that happened. It stays until replaced (DESIGN.md:66).
5. At the right: a "Notices: N" button that toggles the Notices window.

There is no Focus-mode or cheat-sheet indicator today.

### Guide region

- `GUIDE_IDLE: f32 = 64.0` and `GUIDE_RUNNING: f32 = 330.0` (layout.rs:153-154).
- In `right_column` (layout.rs:732-760), the height is `GUIDE_RUNNING` when a guide is running or the mode is Characters, otherwise `GUIDE_IDLE` (layout.rs:735-739).
- It is drawn as `Panel::top("guide").exact_size(guide_height)`, so it is not resizable, with a vertical ScrollArea (layout.rs:740-754).
- It is shown only when `shown_panels().guide` is true: in Characters mode (mode_panels.rs:102-106), whenever a guide is running (mode_panels.rs:124-126), or with Show every panel (mode_panels.rs:120-122).
- In practice the 64 px idle state shows only with "Show every panel" on and no guide running. It then reads "No guide running. Start one from Help > Guides." (layout.rs:765).
- Characters mode puts its rigging steps here (`character_guide`, characters/panels.rs:17).
- Running-guide contents: steps marked done, current or next; Back, Next step / Finish and Stop guide (layout.rs:762-830).

## 7. Tests, checks and docs to update

### Test conventions

- Unit tests sit inside modules as `#[cfg(test)] mod tests { use super::*; ... }`, for example mode_panels.rs:136-163.
- One larger suite is its own file, `project/tests.rs`, declared with `#[cfg(test)] mod tests;` at project/mod.rs:10. It is a round-trip test that builds a headless editor with `EditorApp::start(dir, Settings::default(), LeftOff::default(), LayoutState::default(), None)` (project/tests.rs:30-38).
- Files with tests: effects/mod.rs, effects/view.rs, export_objects.rs, guide.rs, history.rs (23 tests), left_off.rs, library_ui.rs, material_uses.rs, materials.rs, mode_panels.rs, modeling/mod.rs, modeling/view.rs, plants_ui.rs, project/file.rs, project/mod.rs, project/tests.rs (7), render_art.rs (8), terrain_tools.rs (7), texture_paint/mod.rs, textures.rs, timeline/mod.rs and water_ui.rs.
- The app crate has no `tests/` folder.
- Pure functions that need no GPU can be tested this way, for example a shortcut table, glossary lookup and matching, or "which regions show in Focus mode" in the style of `shown_panels`.

### What CI runs

- There is only one workflow: `.github/workflows/windows-release.yml`. It triggers on `push` of tags `v*` and on `workflow_dispatch` (lines 6-9). Steps:
  - Read the version with `cargo metadata` (25-35).
  - `cargo build --release --locked -p terraforge` (37-38).
  - Install Inno Setup and build the installer (40-52).
  - Install and uninstall checks (54-67, 84-89).
  - A 20-second start check with `continue-on-error` (69-82).
  - Artifact upload or release publish (94-116).
- **CI runs no `cargo test`, `cargo clippy` or `cargo fmt`, and nothing runs on pull requests or pushes to main.**
- Local commands are documented in README.md:203-206: `cargo test --workspace` and `cargo clippy --workspace`. Toolchain: `rust-version = "1.95"` (Cargo.toml:9).

### Docs that list features, keys or the roadmap

These would need updating:
- docs/DESIGN.md:
  - section 3 table (62-72) and "Planned" (74-80), where the three items move to "built"
  - section 1 Key words (24-32), which could point to the Glossary
  - section 7 Roadmap (157-203), which **does not mention these UI extras at all** (they are only in section 3)
- docs/UI-RULES.md:
  - fixed layout (6-16)
  - checklist rule 4 "hover card: name, one sentence, shortcut" (22) and rule 5 Glossary (23)
  - "Panels each mode shows" (38-55), if Focus mode changes what shows
- README.md:
  - Status (9-13)
  - Controls table (67-89), which already lacks several keys: Model keys, Animate keys, Materials F/Delete, Ctrl+C/V, Esc to select nothing
  - "Comfort settings" (101-105)
- Key lists in feature docs, if the cheat sheet becomes the source of truth: docs/MODELING.md:39-43 and :60 (the 1/2/3 mismatch above), docs/TIMELINE.md:21-23, docs/SELECTION.md:12-22, docs/WATER.md:12-16, docs/TEXTURE-PAINTING.md:9, 26, 27.
- Code-level docs: layout.rs module comment (1-15), mode_panels.rs module comment (1-17).

## What I could not check, and why

- **egui/eframe source on disk:** not present, and fetching crates was not allowed. Every egui fact above comes from docs.rs pages for 0.38.1 (cited URLs). Some docs.rs answers were summaries by the fetch tool, and line numbers inside egui files were not available.
- Whether eframe native reacts to F11 anywhere outside egui-winit lib.rs: not found in the parts read; not fully proven.
- How egui matches `consume_shortcut` against the logical or physical key on non-US layouts (for Ctrl+/ and "?"): not checked.
- Whether egui's keyboard "click" on a focused button (Space/Enter) also fires with Ctrl held: not checked.
- Reading painted tooltip shapes or AccessKit descriptions back: no public API found; not proven absent.
- Running the tests: not done. It needs a crate download and creates `target/`.

## Open questions (for the Manager or user)

1. Where does the Glossary live?
   - (a) In the Inspector region, as a section that replaces the mode's contents while it is open.
   - (b) **(suggested)** In the right column's Guide slot, the top of the right column, at GUIDE_RUNNING height while open. It already changes height by state and shows in every mode when needed.
   - (c) As a fixed, centred window like Settings and Notices (layout.rs:1038-1053). This bends UI-RULES rules 1 and 11.
2. How does a hover note open the Glossary?
   - (a) A link inside an interactive hover card (option A).
   - (b) A plain card plus a free key (F1) that opens the Glossary for the words in the current note (option B).
   - (c) **(suggested)** Both (option C), done through one helper that replaces `.on_hover_text(` at all 527 + 11 sites.
3. What does "the one in use" mean for Focus mode?
   - (a) **(suggested)** The region the pointer last pressed, recorded from each panel's `InnerResponse.rect` in `layout()`. The top bar, status bar and viewport stay, so the user is never lost.
   - (b) The viewport only, hiding everything but the top and status bars.
   - (c) A user-picked region.
4. Should shortcuts get one source of truth (a single table that the handlers, hover notes, status hints and cheat sheet all read)?
   - (a) **(suggested)** Yes for the cheat sheet and hover text, with handlers checked against the table by a unit test.
   - (b) No; the cheat sheet copies the keys by hand.
5. Which key toggles Focus mode and which opens the cheat sheet?
   - (a) **(suggested)** F11 for Focus mode and F1 for the Glossary or keys, both free in every mode and not used by egui.
   - (b) Ctrl+Space for Focus mode. It must be consumed before the Space handlers at app.rs:991 and :1012.
   - (c) Shift+/ for the cheat sheet. It depends on keyboard layout and must be skipped while typing.
