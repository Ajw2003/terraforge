# Game UI implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Games made in Terra Forge get screens (menus, HUD, settings) built in a new Menus and HUD mode, shown in Play mode, wired to Logic graphs and C#, and exported to Godot and Unity.

**Architecture:** A headless crate `crates/tf_ui` owns the model, scaling, layout, fill-ins, checks, ready-made screens, the running UI and three writers. `tf_logic` gains three words and a shared value lookup; `tf_csharp` and the C# host carry button presses, screen changes and `Vars`. The app adds the mode, draws screens with egui's painter in the editor canvas and over Play, and adds an export entry and the Unity companion importer.

**Tech Stack:** Rust 2024, serde, egui 0.38 painter for drawing; C# (.NET 10 host; Unity 6 uGUI + TextMeshPro in the companion).

**Spec:** `docs/design/2026-12-19-game-ui-design.md`.

## Global Constraints

- `tf_ui` has no egui, wgpu or window code; text size comes through `tf_ui::Measure`.
- Saved types are `Serialize + Deserialize` with `#[serde(default)]`; a scene without `ui/` opens with no screens.
- Words, exactly: tab "Menus and HUD"; "Sticks to", "Stretches"; "Grows with the screen", "Same size everywhere", "Follow width", "Follow height"; "Fill the space", "Fit its contents"; "When text is too long": "Wrap", "Shrink to fit", "Cut off"; boxes "When a button is pressed", "Show screen", "Hide screen".
- Defaults: reference 1920 x 1080, follow 0.5, text 28 px, buttons 360 x 72, safe margin 0 %.
- Checks: text under 18 px at 1080p-equivalent on any preview screen; contrast under 4.5:1 (3:1 at 24 px and up); buttons under 44 px either way; element outside the screen; button with no action and no listener; fill-in with no such value.
- Hover notes through `.note(...)`; new words in the Glossary; keys in help/keys.rs; every change undoable; Reduce motion respected (no motion is added at all).
- Stay out of `tf_play::player` and the player code in play.rs (another branch).
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo monkey` clean; a CHANGELOG.md line per change.

## File structure

```
crates/tf_ui/
  src/lib.rs        re-exports, Rect, Colour, ids
  src/model.rs      UiDoc, Screen, Element, Kind, Place, Axis, TextStyle, Look, Action, Group
  src/scale.rs      Scaling, Fit, PREVIEWS, scale factor, safe area
  src/layout.rs     Measure, Estimate, lay_out(screen, view, scale) -> Laid (rects per element)
  src/text.rs       fill-ins, number words, overflow (shrink, cut off)
  src/check.rs      Issue, check(doc, values)
  src/ready.rs      main_menu(), pause(), settings(), hud()
  src/run.rs        UiRun, Input, Output: shown screens, hover, focus, presses, values
  src/godot.rs      tscn writer
  src/unity.rs      UXML and USS writer
crates/tf_logic/src/{vocab,run,csharp,scripts}.rs   ButtonPressed, ShowScreen, HideScreen, values
crates/tf_csharp/src/host.rs, scripting/TerraForge.Scripting/{Host,TerraForge}.cs
apps/terraforge/src/game_ui/{mod,canvas,panels,draw,play,export}.rs
apps/terraforge/src/{layout,mode_panels,history,app,play}.rs, project/sections.rs, help/, guide.rs, monkey/plan.rs
unity/com.terraforge.companion/Editor/UiImporter.cs, Runtime/Ui/TerraForgeUiEvents.cs
docs/GAME-UI.md, docs/DESIGN.md, docs/UI-RULES.md, CHANGELOG.md, docs/decisions-log.md
```

### Task 1: tf_ui model, scaling and layout
**Produces:** `UiDoc`, `Screen`, `Element { id, name, shown, place, kind, children, fill }`, `Axis::{Stick, Stretch}`, `Scaling::scale(view: [f32;2]) -> f32`, `PREVIEWS: [(name, w, h)]`, `trait Measure { fn text(&self, s: &str, px: f32, wrap: Option<f32>) -> [f32;2] }`, `lay_out(&Screen, view: Rect, scale: f32, &dyn Measure) -> Laid` where `Laid::rect(id) -> Option<Rect>` and `Laid::order` is draw order.
- [ ] Tests: stick left/centre/right at 1920 and 3440 wide; stretch gaps; pivot; nested; Unity Match formula at follow 0, 0.5, 1; same size; safe margin; Row/Column/Grid with gap, padding, align and fill; fit contents; hidden elements take no room.
- [ ] Implement, `cargo test -p tf_ui`, commit.

### Task 2: text, checks, ready-made screens, running UI
**Produces:** `text::fill(&str, &dyn Fn(&str) -> Option<f32>) -> String`, `text::fit(...)`, `check(&UiDoc, &dyn Fn(&str)->bool, listened: &dyn Fn(&str)->bool) -> Vec<Issue>`, `ready::{main_menu, pause, settings, hud}`, `UiRun::new(&UiDoc)`, `UiRun::frame(&UiDoc, &Laid per screen, Input) -> Output { pressed, set, messages, stop, changed }`, `UiRun::shown()`, `UiRun::pauses_game()`, `UiRun::wants_mouse()`.
- [ ] Tests: fill-ins (whole numbers, decimals, unknown names), shrink to fit, contrast maths (WCAG), each check, ready screens pass their own checks, press on release only, arrow focus, Enter presses, actions show and hide, slider drag sets a value, UiScale.
- [ ] Implement, test, commit.

### Task 3: writers
**Produces:** `godot::screen_tscn(&UiDoc, &Screen) -> String`, `unity::uxml(&Screen) -> String`, `unity::uss(&UiDoc) -> String`, `write_all(&UiDoc, dir) -> io::Result<Vec<PathBuf>>`.
- [ ] Tests: Godot anchors and offsets for stick and stretch, containers for groups, unique node names, button text escaping; UXML structure; files written.
- [ ] Implement, test, commit.

### Task 4: Logic and C#
**Produces:** `Op::{ButtonPressed, ShowScreen, HideScreen}`; `Game::press_buttons(&[String])`, `Game::take_screen_changes() -> Vec<ScreenChange>`, `Game::value(&str) -> Option<f32>`, `Game::set_value(&str, f32)`; `ScriptStep.buttons`, `ScriptStep.values`, `ScriptCommand::{ShowScreen, HideScreen, Value}`.
- [ ] Tests: a graph shows a screen on a button press; values read scene variables first; set_value writes into variables; Show as C# for the three words; host JSON parsing of new commands.
- [ ] Host.cs and TerraForge.cs: `WhenButtonPressed`, `ShowScreen`, `HideScreen`, changed `Vars` sent back, UI values copied in. Commit.

### Task 5: Menus and HUD mode
- [ ] Mode tab, panels, tool shelf, screens and elements list, canvas (pick, move, resize, snap, anchors drawn), preview picker, Inspector sections, Checks, Try it, ready-made screens; history Snapshot::ui; scene section `ui/screens.json`.
- [ ] Tests: add ready-made screen, undo, save/load round trip, mode switch. Commit.

### Task 6: Play mode and export
- [ ] play.rs: start a UiRun with the session, draw screens over the view, free the mouse while a screen with buttons is up, pause behind pausing screens, feed presses to the game and apply its screen changes, values for fill-ins.
- [ ] File > Export game UI writes Godot, screens.json and UI Toolkit files to exports/game_ui/.
- [ ] Unity companion: UiImporter.cs (Canvas, Canvas Scaler, TMP, layout groups, buttons, sliders, toggles), TerraForgeUiEvents.cs.
- [ ] Tests: play shows the start screen and pauses; a press reaches a graph. Commit.

### Task 7: help, guide, tester, docs
- [ ] Glossary (Anchor, HUD, Layout group, Reference size, Screen (game UI), Fill-in), keys, guide "Make a main menu and a HUD", monkey plan setups, docs/GAME-UI.md, DESIGN.md, UI-RULES.md, CHANGELOG, decisions-log.
- [ ] fmt, clippy -D warnings, all tests, `cargo monkey`. Push, open PR.
