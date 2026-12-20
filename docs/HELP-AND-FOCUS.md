# Glossary, Keyboard shortcuts, What's new and Focus mode

Helpers that keep the screen calm and keep answers one key away.
The code lives in `apps/terraforge/src/help/`. The design and the research
behind it are in `docs/design/2026-12-18-interface-extras-design.md` and
`docs/design/2026-12-18-interface-extras-research.md`.

## Where they show

All three use the regions that are already there. Nothing floats over the
work.

- The **Glossary** and **Keyboard shortcuts** are tabs in the help panel at
  the top of the right column, above the Inspector, next to the Guide tab
  ("Rigging steps" in Characters mode). Tabs only show when there is more
  than one thing to show. Each tab has a close button.
- **What's new** is a tab there too (see below).
- **Performance** (Ctrl+Shift+P, Help > Performance, or the light next to Notices) is a tab there too: budget lights for target devices and the profiler. See docs/PERFORMANCE.md.
- In a mode that has no help panel (Terrain, for example), opening any of these tabs
  brings the help panel in until you close it. No other panel moves.
- **Focus mode** hides panels; it never moves them.

## Guides

Step-by-step guides, the Help > Guides list and "What do you want to make?"
use the Guide tab of the same help panel. See docs/GUIDES.md.

## Glossary (F1)

- About 60 plain explanations of the words the app uses: heightmap, brush,
  rig, keyframe, UV map, URP and so on. The list is in
  `help/glossary.rs`, in alphabetical order (a test checks this).
- Every hover note that uses a glossary word gets one more line at the
  bottom, for example "In the Glossary: heightmap, brush (F1)". At most four
  words are named, in the order they appear in the note.
- Press **F1** while a hover note is showing and the Glossary opens with
  those words at the top under "From the hover note". Press F1 anywhere else,
  or use **Help > Glossary**, and it opens at the full list.
- The search box matches words and meanings.

Words are matched whole, ignoring capitals, with plural endings ("brushes")
and words made of two parts ("loop cut", "n-gon"). Each term lists the
spellings that count for it.

### Adding a word

Add a `Term` to `GLOSSARY` in `help/glossary.rs`, in its alphabetical place,
with a one or two sentence meaning in plain words and every spelling a hover
note might use. Hover notes pick it up by themselves.

### Hover notes

Every hover note goes through `crate::help::Note` (`.note("...")` and
`.disabled_note("...")`), which adds the Glossary line and lets F1 find the
words. `apps/terraforge/clippy.toml` makes clippy warn when code calls
egui's `on_hover_text` directly, so new controls cannot skip it.

## What's new

- **Help > What's new**, or **What's new in ...** in Settings > Updates,
  opens the release notes: what changed in each version, in plain words. They
  are built into the app, so this works with no internet.
- After an update, a notice says so ("TerraForge was updated to ..."). What's
  new then shows every version since TerraForge last ran open, marked "New
  since you last opened TerraForge". With nothing new, this version shows
  open. Earlier versions are folded under "Earlier versions".
- When an update is ready to install, its notes from the releases page show
  at the top, so you can read them before you install. A release with no
  notes on its page offers the releases page instead.
- A build made between releases also lists the lines waiting for the next
  version, under "In this build, not released yet".
- The notes are `release-notes/` at the top of the repository;
  `release-notes/README.md` says how to add a line. The code is
  `apps/terraforge/src/release_notes.rs` and `whats_new_panel` in
  `help/mod.rs`. The last version whose notes count as seen is saved in
  Settings (`notes_seen`).

## Keyboard shortcuts (Ctrl+/)

- **Ctrl+/** or **Help > Keyboard shortcuts** opens the list.
- It shows the keys that work in every mode, then the keys for the current
  mode. "Show keys for every mode" lists all nine modes.
- The table is `SHORTCUTS` in `help/keys.rs`. Tests check that every tool's
  number key is listed for its mode, that no mode lists a key twice, and that
  no mode lists a number key for a tool it does not have.

When you add a shortcut, add its row to `SHORTCUTS` with the modes where it
works.

## Focus mode (F11)

- **F11** or **View > Focus mode** hides everything except the 3D view, the
  top bar, the tool options strip, the status bar and the last panel you
  clicked in (Inspector, Tool shelf, Scene list and Library, Timeline or the
  help panel). If you last clicked in the 3D view, only the view stays.
- The status bar says "Focus mode: F11 shows every panel" while it is on.
- Opening the Glossary or Keyboard shortcuts in Focus mode keeps the help
  panel on screen with the panel you were using.
- Focus mode wins over Settings > "Show every panel in every mode" while it
  is on. Press F11 again to bring every panel back where it was.

The rules are one function, `help::visible`, with tests.

## Keys

| Key | Does |
|---|---|
| F1 | Open the Glossary (at the hover note's words, if one is showing) |
| Ctrl+/ | Open the Keyboard shortcuts list |
| F11 | Turn Focus mode on or off |

None of the three keys fire while you are typing in a text box.
