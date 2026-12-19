# Testing TerraForge

TerraForge has three kinds of tests:

- **Unit tests**, next to the code they test (`cargo test --workspace`).
- **Promises**, which check that every Play setting does what its words say,
  by changing it in the Inspector, pressing Play and watching the game
  (`cargo test -p terraforge promises`). docs/PROMISES.md.
- **The app tester**, which uses the whole app the way a person would, in
  random orders, and stops at the first crash.

## The app tester

One command runs it for five minutes:

```
cargo monkey
```

It starts TerraForge with no window, presses buttons, ticks boxes, sets
sliders and number boxes, types into text boxes, right-clicks controls and
tries the menu that opens, and presses keyboard shortcuts, in a random order, about 150 steps a run, then starts again from a
fresh app. Each run starts from the next ready-made state in turn (Terrain
mode, Model mode with shapes, a rigged character in the Play step, a timeline
with tracks, a lake and a river, texture painting...), so every mode gets
tested. Controls it has pressed less often are more likely to be picked, so
the runs spread across the whole app instead of pressing the same few
buttons.

After every step it checks that the app did not crash and that the checks
in `apps/terraforge/src/monkey/plan.rs` still hold. When something fails it
cuts the run down to the fewest steps that fail the same way, prints them and
saves them to `target/monkey/repro-<seed>.txt`:

```
FAILED: crashed: index out of bounds: the len is 4 but the index is 4 (at apps/terraforge/src/characters/clip_edit.rs:753)
The run had 28 steps; these 2 fail the same way:
  1. setup "Characters mode, practice person with starter clips, Play step"
  2. click Button "New clip from the pose"
```

That is the crash fixed in 0.5.0, found again in under a minute with the fix
taken out.

### Settings

Set these before `cargo monkey` (for example `MONKEY_SECONDS=1800 cargo monkey`):

| Setting | What it does | `cargo monkey` | `cargo test` |
|---|---|---|---|
| `MONKEY_SECONDS` | How long to explore | 300 | 20 |
| `MONKEY_SEED` | The same seed repeats the same steps | new each time | 1 |
| `MONKEY_STEPS` | Steps in each run | 150 | 150 |
| `MONKEY_RUNS` | Stop after this many runs | no limit | no limit |
| `MONKEY_SHRINK_SECONDS` | Time to spend cutting a failure down | 180 | 180 |
| `MONKEY_STEP_SECONDS` | A step longer than this counts as a hang | 120 | 120 |
| `MONKEY_VERBOSE` | Print every step | off | off |
| `MONKEY_REPLAY` | Replay a saved steps file instead of exploring | | |
| `MONKEY_START` | Start runs only from setups with one of these words in their names, such as `Play,Model` | every setup | every setup |

A failure prints its seed; `MONKEY_SEED=<seed> cargo monkey` repeats the whole
session, and `MONKEY_REPLAY=target/monkey/repro-<seed>.txt cargo monkey`
replays just the cut-down steps.

### Where it runs

- **Every `cargo test`**: 20 seconds from every starting state, always with
  seed 1, plus a replay of every saved crash.
- **Every pull request and every push to main** (the Checks workflow):
  formatting, clippy, the promises, all tests, then 4 minutes of the app
  tester. A pull request also gets 2 more minutes that start only from the
  setups of the parts of the app it changes (Play, Model, water...).
- **Every release**: the Release workflow runs the same checks with
  10 minutes of the app tester first, and builds the Windows, Mac and Linux
  files only if they pass.

### When it finds something

1. Replay the steps (`MONKEY_REPLAY=... cargo monkey`) and fix the bug.
2. Copy the steps file into `apps/terraforge/src/monkey/repros/` with a name
   that says what broke. `cargo test` replays every file there, so the bug
   stays fixed. Steps whose control is gone are skipped, so old files keep
   working as the app changes.

### Adding a new feature

Buttons, check boxes, sliders, number boxes, text boxes, menus and tabs need
nothing: the tester finds every control egui draws, from the same
accessibility tree screen readers use. In `apps/terraforge/src/monkey/plan.rs`:

- **`SETUPS`**: add a starting state if the feature needs one that takes many
  exact clicks to reach, such as a rigged character, a model being painted or
  a timeline with tracks. Set `start: true` to start runs from it.
- **`CHECKS`**: add anything that must be true after every step, such as "the
  picked clip is in the clip list". A broken check is reported like a crash.
- **`KEYS`**: add the feature's keyboard shortcuts.
- **`SKIP`**: only for controls that must never be pressed in a test (today:
  the updater, which uses the network and can run an installer).

Open and save dialogs go through `crate::file_dialog::FileDialog`, never
`rfd` directly (clippy warns). In tests no dialog opens: Save picks a file in
a test folder, and Open picks the newest file there with the right type.

### What it can't reach yet

There is no graphics card in a test, so the 3D view only shows "The 3D view
needs a graphics card driver". Play still runs there (with its strip of
buttons), so the tester plays the game and checks it against the Inspector
after every step. Clicks and drags in the 3D view (sculpting,
posing by dragging bones, drawing rivers) are tested by their own unit tests,
not by the app tester.

### How it works

`apps/terraforge/src/monkey/`:

- `mod.rs`: steps (one line of text each), and the harness that runs the app
  for a frame at a time with egui's accessibility tree turned on.
- `run.rs`: exploring, choosing steps, the checks, and cutting a failure down
  (delta debugging: remove half the steps, then quarters, and so on, keeping
  any cut that still fails at the same place).
- `plan.rs`: what the tester is told about TerraForge.
- `tests.rs`: the tests above. Sessions run in a child copy of the test
  program in a folder of its own, because TerraForge saves exports where it
  runs, and so a step that never ends can be stopped and reported.
- `repros/`: saved crashes, replayed on every `cargo test`.

The tester's own tests include a tiny app with the same mistake as the
New clip from the pose crash; the tester must find it and cut it down to the
one click that causes it.
