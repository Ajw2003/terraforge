# Design: interface extras (Focus mode, Glossary, Keyboard cheat sheet)
Date: 2026-12-18. Mode: standard. Size: full. Approved by Eden on 2026-12-18 ("Build as planned", then "approve").

## 1 Intent
Build the three interface extras that docs/DESIGN.md:78-80 lists as planned: Focus mode that hides every panel except the one in use, an in-app Glossary of key words opened from any hover note, and a Keyboard cheat sheet panel that can stay open. Eden asked on 2026-12-18 to get the remaining Terra Forge work going. Success: all three work in every mode, follow docs/UI-RULES.md, are documented, and merge into main with fmt, clippy and every test passing.

## 2 Goals, non-goals, anti-goals
Goals: calm, predictable help that never covers the work; one place to look up words and keys; a way to clear the screen down to the work.
Non-goals: rebinding keys; rewriting existing key handlers (other branches are editing them); translating the glossary.
Anti-goals: a pop-up or floating window over the work (UI-RULES rules 1 and 11); a layout that changes while you click around in Focus mode; a hover card that now behaves differently (delay, size) from today.

## 3 Constraints
- No new floating window; fixed regions only (docs/UI-RULES.md:19, 29).
- Regions never swap places; a region left out lets Viewport and Inspector grow (docs/UI-RULES.md:12).
- State is always visible: the status bar stays (docs/DESIGN.md:70).
- `shown_panels()` is the one place deciding optional regions (apps/terraforge/src/mode_panels.rs:117-128); top bar, right column, tool options and status bar are drawn unconditionally (layout.rs:161-166, 195-199, 202-212).
- egui 0.38.1 keeps no readable record of the tooltip text; 527 on_hover_text and 11 on_disabled_hover_text calls exist (research section 4).
- Shortcuts are scattered over 8 files with no source of truth (research section 3).
- F1, F11 and Ctrl+/ are free in every mode; Ctrl+Space is not (research section 3).
- Settings use serde(default) and are saved by eframe storage (settings.rs:107-160).
- Four other branches edit layout.rs and app.rs now; keep changes contained.

## 4 Approaches
A. Help slot + note helper + frozen focus region. Glossary and Keys open as tabs in the Guide slot at the top of the right column. One `note()` helper replaces every hover call and adds a glossary line plus F1. Focus mode keeps the region last pressed before it was turned on. Gains: no new window, works in every mode, every hover card can open the Glossary. Costs: a large mechanical diff over 538 call sites (easy to redo after a rebase).
B. Help inside the Inspector, F1 only from the Help menu. Gains: tiny diff. Costs: the Glossary is not really "opened from any hover note"; the Inspector gets crowded and loses its content while help is open.
C. Fixed centred windows like Settings. Gains: simplest code. Costs: breaks UI-RULES rules 1 and 11.
Recommended: A, because it is the only one that meets both the design doc wording and the interface rules.

## 5 Decided
- Help slot: the Guide slot at the top of the right column holds the Glossary and Keys. When more than one of Guide (or Rigging steps in Characters mode), Glossary, Keys is open, the slot shows tabs; one shows at a time. An open Glossary or Keys makes the slot show in every mode at the running height, like a running guide, until its Close button. Open state is session-only. (user)
- Glossary: a static table of 40-60 words with one plain sentence each, consistent with docs/DESIGN.md section 1. Panel: search box (word or definition, case-insensitive), alphabetical list, the words a hover note pointed to shown highlighted at the top. Also opened from Help > Glossary. (Manager's call)
- From any hover note: one extension trait on egui::Response, `note()` and `disabled_note()`, replaces every on_hover_text and on_disabled_hover_text call in apps/terraforge/src. The card shows the same text; when it contains glossary words it adds one last line "In the Glossary: heightmap, brush (F1)" as plain weak text, so the card behaves exactly as today. While a note is hovered, F1 opens the Glossary at its words; F1 otherwise just opens the Glossary. clippy.toml disallows the old methods so new code uses the helper. (user)
- Keys: one table of every shortcut (keys, plain action, modes). The panel shows Every-mode keys, then the current mode's, with a "Show keys for every mode" checkbox. Opened with Ctrl+/ and Help > Keyboard shortcuts. Existing handlers are not rewritten. Tests check every Tool::key() is in the table for its mode, no duplicate keys within one mode, no empty text. (Manager's call)
- Focus mode: F11 and View > Focus mode. Keeps top bar, tool options strip, status bar, Viewport, and the one region the pointer last pressed before focus was turned on (Tool shelf, left column, Help slot, Inspector, Timeline or Viewport). Frozen while on. Overrides "Show every panel". Status bar shows "Focus mode: F11 shows every panel" while on. Session-only. (user)
- Keys: F11 focus, F1 Glossary, Ctrl+/ Keys; none fire while typing in a text box. (Manager's call)
- Docs: new docs/HELP-AND-FOCUS.md; README Controls table; DESIGN.md sections 1, 3 and 7; UI-RULES.md rules 4-5, the Help slot and Focus mode. (Manager's call)

## 6 Left to the builder
Module and type names, exact glossary word list and definitions (from research section 5), table layout of the Keys panel, how region rects are recorded, test names.

## 7 Builder check
1. Build the user's three picks now or wait? Theirs: Eden answered "Build as planned" on 2026-12-18.
2. Region kept when focus is turned on from the menu: presses in the top bar, tool options strip and status bar do not count; the last press elsewhere counts; nothing pressed yet means Viewport only. Minor (Manager's call).
3. F1 or Ctrl+/ while in Focus mode and the Help slot is not kept: the Help slot becomes the kept region, because the user asked for it; the status line says so. Minor (Manager's call).
4. Clickable links in the card: no. The last line is plain weak text and F1 is the way to open the Glossary from a card, so hover cards behave exactly as today. Help > Glossary opens it too. Minor (Manager's call).
5. Mode change in Focus mode: the kept region shows only if the new mode normally has it (or it is the Inspector or an open Help slot); otherwise Viewport only. The frozen choice stays and comes back in a mode that has it. Minor (Manager's call).
6. Help slot kept in Focus mode: it takes the whole right column height; the Inspector is hidden. Minor (Manager's call).
7. Matching: whole words, case-insensitive, plural s or es allowed, multi-word terms matched as a phrase; at most 4 words on the line. Minor (Manager's call).
8. Scope: note() replaces on_hover_text and on_disabled_hover_text (the only kinds used); clippy.toml bans those plus on_hover_ui and on_hover_text_at_pointer in the app crate. Cards egui draws itself are out of scope. Minor (Manager's call).
9. "Show keys for every mode": session-only; no new saved setting; README Comfort settings is not changed, the Controls table is. Minor (Manager's call).
