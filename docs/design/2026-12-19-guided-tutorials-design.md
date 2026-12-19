# Design: guided tutorials for everything built so far (issue #67)

Status: approved by the owner on 2026-12-19 ("Build it"), with the three picks in section 8:
steps move straight on when they tick, the first-run picker shows on new installs only, and the
per-part check is part of this work. Built: docs/GUIDES.md; findings:
docs/design/2026-12-19-guided-tutorials-audit.md.

Changes while building: the buttons each step presses live in the run-through test
(`guide/runthrough.rs`), not in the guide itself, so the app doesn't carry test data. A tick
doesn't rewrite the bottom bar, because the bar is often saying where a file went. No Glossary
words were added: guide, path and practice scene are plain words. Pull request 88 merged while
this was built, so the Menus and HUD guide keeps its words and has signs and a run-through.

Pictures: `docs/design/guided-tutorials/` (coverage map, the guide panel, first run, how steps
are noticed).

## 1 The goal

The owner asked for "everything made thus far covered with easy to use guided tutorials for doing
common things one would do when making a video game or using the engine". Issue #67 adds, for
every part of TerraForge: a built-in guide that notices when a step is done, a practice scene,
plain words, and a first-run path where a new user picks what they want to make and follows it end
to end.

Success: someone opens TerraForge for the first time, picks "A world to walk around", and ends up
walking through their own terrain with a lake, a forest and weather, without reading anything
outside the app and without hunting for a button. Every part in the issue's list has at least one
guide, and a test fails if a guide names a button that no longer exists.

## 2 What is there today

- `apps/terraforge/src/guide.rs`: six guides (Make a new terrain, Make a game prop, Make a short
  shot, Fill a world with biomes, Add sound to a scene, Make a sound). Each step is a name and a
  sentence. You press Next step yourself; nothing is noticed.
- Characters mode has its own rigging steps (`characters/panels.rs`), which do check whether a step
  can be left. They are not listed in Help > Guides.
- The Unity companion has its own tutorials (`Documentation~/Tutorials.md` and its window).
- The app tester (`monkey/`) can press TerraForge's real buttons by their names.
- File > New scene keeps unsaved changes in the autosave before it clears the scene.

## 3 Where this meets the other agent's work

| Their work | What it is | Overlap | What this design does |
|---|---|---|---|
| Engine guide, PRs 89, 92, 93 (merged), 91 (open) | `docs/engine/`: reading and changing TerraForge's Rust code, for C# and Python people | None in files. Different reader: the engine guide is for changing the engine, these tutorials are for using it | The Logic and C# guides end with a pointer to `docs/engine/logic.md` and `docs/CSHARP.md`. Nothing in `docs/engine/` is copied or edited |
| Menus and HUD, PR 88 (open) | Adds the Menus and HUD mode and one guide, `GAME_UI`, to `guide.rs` | Same file. PR 88 changes the `ALL` list in `guide.rs` | Building waits for PR 88 to merge, or rebases onto it. Its guide text stays as written; this work only adds its step checks and puts it in the "A small game" path |
| Promises, PR 94 (open) | Checks every Play setting does what it says, adds app tester setups in `monkey/plan.rs` | Both use the app tester | Run-through tests go in a new file, not in `monkey/plan.rs` |
| Terrain graph (#48), performance budgets (#54), Drop Motion (threads in this channel) | Still being built | Each will need a guide | They sit on a waiting list in the coverage test (section 6). Each feature adds its guide in the same format when it lands; the test then expects it |

## 4 What it is

### 4.1 Guides (picture 1)

One guide per job, 3 to 6 steps each, named for what you make ("Plant a forest"), not for a tab.
Why: people come to make something, and a short guide fits in the help panel without scrolling.

27 guides: the 7 there today (counting the rigging steps), the one in PR 88, and 19 new ones:
Paint the ground with textures, Bring in a heightmap, Add a lake and a river, Set the sky and
weather, Plant a forest, Copy part of the world, Get your own model game-ready, Paint a texture on
a model, Make a texture from boxes, Make a material, Give the scene a painted look, Make an
effect, Render icons and store pictures, Save, open and get work back, Send your scene to a game
engine, Walk around your world, Make things fall and roll, Make a coin that adds to a score, Write
a rule in C#.

The Unity companion keeps its own tutorials. "Send your scene to a game engine" ends by handing
over to them, so nothing is written twice.

### 4.2 The guide panel (picture 2)

Same place as today, the Guide tab at the top of the right column. Added to it:

- **Steps that tick themselves.** Each step names one sign TerraForge can see, and a line under
  the step says what it is ("TerraForge ticks this when a lake is added"). The step then reads
  "Done, seen" and the next one opens. Back always works. Why: issue #67 asks for it, and it
  saves the "did I do it right?" doubt.
- **Show me where.** Switches to the mode and tool the current step needs. It never does the step.
  Why: removes the hunting, and you stay in charge.
- **Practice scene.** A button that opens a scene ready for the guide (hills with a dry valley for
  the lake guide, a cube for the texture painting guide). Built by code, not shipped as files, so
  it always matches the current version. Your own scene goes to its autosave first, as File > New
  does, and the bottom bar says where.
- **Path line.** "Path: A world to walk around · guide 3 of 6" when the guide is part of a path.
- Help > Guides opens a list in the Guide tab, grouped in closed sections (one open at a time, as
  in the Inspector) instead of 27 rows in a menu.

### 4.3 How a step is noticed (picture 4)

Each step has one `done_when` sign, picked from a short list:

| Sign | Example |
|---|---|
| A mode is open | "Press Terrain at the top" |
| A tool is picked | "Pick Add a lake" |
| A change of a kind was made | a History step that touched water, terrain, plants, models... Every change already makes one, so no feature needs new code |
| The scene was saved, or a file was exported | "Press Save", "Press Export for Godot" |
| Play started | "Press Play (F5)" |
| You say so | Steps TerraForge can't see, such as "look at it on a phone-sized screen". Next step stays |

Why a short fixed list: it needs only a few small hooks (save, export, Play) and reads History,
mode and tool that already exist, so the other agent's files are barely touched.

### 4.4 First run: "What do you want to make?" (picture 3)

The first time TerraForge opens (and from Help > What do you want to make?), the Guide tab shows
five paths. A path is a list of guides; when one finishes, the next starts and the bottom bar says
so.

| Path | Guides |
|---|---|
| A world to walk around | New terrain, Paint the ground, Lake and river, Plant a forest, Sky and weather, Walk around your world |
| A small game | New terrain, Make things fall and roll, Coin and score, Menu and HUD, Walk around, Send to a game engine |
| Models for a game | Game prop, Paint a texture, Make a material, Get it game-ready, Send to a game engine |
| A character that moves | Rig and animate a character, Short shot, Render pictures |
| Pictures and video | Painted look, Make an effect, Short shot, Render pictures |

Why in the help panel: rule 11 of UI-RULES.md, no pop-up over the work. Why five: they fit without
scrolling. The path and step are saved in the Where you left off note.

## 5 Code

- `guide.rs` becomes a folder: `guide/mod.rs` (types, `RunningGuide`), `guide/list.rs` (the
  guides' words), `guide/done.rs` (signs and the check), `guide/practice.rs` (practice scenes),
  `guide/paths.rs`, `guide/tests.rs`. The panel stays in `layout.rs`'s `guide_panel`.
- `Step` gets `done_when`, `place` (mode and tool for Show me where) and `presses` (the button
  names the step tells you to press, for the run-through test).
- `RunningGuide` gets the path and the History count when the step started. Old "where you left
  off" notes still load (new fields default).
- Small hooks: save, export and Play set one "last event" the guide reads.
- Glossary: "guide", "practice scene" and "path", in the app and in the Unity companion's
  Glossary (a test needs both).
- Docs: `docs/GUIDES.md` (the list and how to write a guide), HELP-AND-FOCUS.md and UI-RULES.md
  (the guide rule says how steps are noticed).

## 6 Tests

- **Run-through, one per guide.** The app tester opens the practice scene, presses exactly the
  buttons each step lists, and checks the step ticked. Rename a button without fixing the guide
  and it fails. This is the issue's "checked by a real run-through", done by the computer every
  time, with what it found written down when it fails.
- **Coverage.** Every mode and every tool is named by at least one guide's `place`, or is on a
  waiting list with its issue number (terrain graph, performance budgets, Drop Motion).
- **Words.** Each step's how-to is 45 words or fewer; each guide has 3 to 6 steps; ids are unique;
  every step except "you say so" ones has a sign.
- The existing guide tests stay.

## 7 Parts

1. The engine: signs, Show me where, practice scenes, paths, first run, the grouped list. The 7
   existing guides get their signs, practice scenes and run-through tests.
2. The 19 new guides, each with a practice scene and a run-through test.
3. The issue's per-part check (hover notes, Glossary words, preview and undo, bottom bar,
   shortcuts) for every part, with findings written in `docs/design/` and small gaps fixed.
   Bigger gaps get noted on issue #67 rather than fixed here.

Each part is its own pull request.

## 8 Choices for the owner

1. When a step ticks, move straight to the next step (recommended, with Back always there), or
   tick it and wait for Next step?
2. Show the first-run picker only on a brand-new install (recommended), or also once to people who
   already use TerraForge?
3. Part 3 (the per-part check) in this task, or as a separate task later?

## 9 Not in this round

Videos, voice-over, arrows drawn over the interface, guides you write yourself, other languages.
