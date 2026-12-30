# Promises: every setting does what it says

Every setting someone can change in TerraForge says what it does, in its
hover note or help line. A **promise** is one of those sentences, with a check
that proves it in Play mode, end to end: the setting is changed with the
Inspector's own controls, Play is pressed with the Play button, the game runs,
and what happens is measured.

This exists because of a bug in 0.7.0: a Model-mode model set to
**Moves: Pushed by physics** stayed still in Play mode. Play swapped the
setting for Stays still on the way in, a leftover from the first Play mode
build. Every test passed, because each part was tested on its own and nothing
checked that the setting someone picked was the one the game used.

## What runs, and where

```
cargo test -p terraforge promises
```

301 promises, run a few at a time, in about 11 seconds. They run in every
`cargo test`, and the Checks workflow runs them on their own first (the
"Promises" step), so a broken one is the first thing a pull request shows:

```
BROKEN   Inspector > Physics > Moves: "Pushed by physics" on a Model-mode model

Inspector > Physics > Moves: "Pushed by physics" on a Model-mode model
    it says: Falls, rolls and gets pushed around.
    but: set to Pushed by physics 3 m up, it didn't fall: its base went from 0.00 to 0.00 m in 2 seconds
```

`PROMISES=Moves cargo test -p terraforge promises` runs only the promises with
"Moves" in their name or words.

## What is covered

| Where | Promises |
|---|---|
| Inspector > Physics, on a Model-mode model and on a placed Library object | Solid, Trigger zone, each Moves option, Weight, Bounce, Grip, Layer, Show shapes, Can skip on water, and "Play gets every Physics setting the Inspector shows" |
| Inspector > Physics > Shape (on models, whose shapes are known exactly) | Automatic, Box, Ball, Capsule, Exact |
| Top bar > How you play | First-person, Third-person, Free camera |
| Play strip | Stop, Pause, Go on, Step, Normal, Half, Quarter, Phones |
| Logic mode, every box (257) | each box's help line, such as "Wait: waits this many seconds, then goes on. Other chains keep running meanwhile." Events, actions, loops, maths, text, lists and arrays, your own methods, enums and structs, things while playing, physics and layers, touching and no longer touching, a thing's life, frames, late steps, timers and game speed, saved values, JSON and levels, sounds that loop, stop and change volume and pitch, the character's own clips over its walking, particle effects, colours and the sunlight, the player's walking, jumping, facing and animations, keys and the mouse, and phones (with a pretend phone added from the Phones tab while playing) |
| Logic mode, boxes picked from a list | Show screen, Hide screen, When a button is pressed, Every copy of and Find by name keep working after the screen, button or model they point at is renamed |

Physics promises are kept by **both** a model and a placed object, because
their settings reach Play by different roads; the 0.7.0 bug was on the
models' road only.

The promises run on flat ground, so what happens depends on the setting
being checked and not on the starter terrain's hills.

## Why a new setting can't skip its promise

- **When the code is built.** Every field of `tf_physics::Settings` is listed
  in `promises/physics.rs`, and every option of `Moves`, `Shape`,
  `PlayerKind` and `tf_logic::Op` has its own arm of a `match` with no
  catch-all. A new field, option or Logic box stops the tests from building
  until its promise is written next to the others.
- **On screen.** `every_control_has_a_promise` opens the Physics section for
  a model and for a placed object, presses every button in it once (some rows
  only show for some choices, like Weight for Pushed by physics), opens How
  you play and plays with the strip paused and not. Any control whose words no
  promise names fails the test, with where to add it:

  ```
  These controls have no promise, so nothing checks that they do what they say in Play:

    Inspector > Physics on a Model-mode model: "Floats" (add it in promises/physics.rs)
  ```

## The app tester checks Play too

The app tester (docs/TESTING.md) now plays the game: Play runs without a
graphics card, so its steps go on while playing, and it starts runs from two
Play setups (a ball 3 m up pushed by physics, a box moved by game rules, a
boulder). After every step it checks:

- **Play was given the physics settings the Inspector shows**, for every
  model and placed object. This found the 0.7.0 bug in one step.
- **Things set to Stays still don't move while playing** (when no game rules
  could move them).

Runs mix those with everything else it does: changing settings in the
Inspector, undo, Play and Stop (F5, Ctrl+P), walking and jumping.

On a pull request that changes Play, physics or Logic code (or another part
of the app with its own setups, such as Model mode or water), the Checks
workflow runs 2 more minutes of the app tester that start only from those
parts' setups (`MONKEY_START=Play cargo monkey`).

## Known to be broken, and not done yet

A promise that is broken today, but needs its own fix, is listed as
`KnownBroken` with what is wrong. Its check still runs on every pull request.
While it fails it is printed, not failed on; once it passes, the tests fail
until it is changed back to `Check`, so a fixed promise can't quietly break
again. Adding one shows up in review.

A setting that is offered but not done in Play at all is `NotYet`, with the
reason, and printed on every run.

Today none is known to be broken. Bounce, Grip and When something touches
this by the player were, when the promises were first written; the physics
fixes in 0.9.0 mended them, and they are checked like the rest.

- **Can skip on water** (`NotYet`): Play doesn't float or skip things on water
  yet; the setting only goes into the exports.

## Adding a promise

1. Find the place: `promises/physics.rs` (Inspector > Physics),
   `promises/play.rs` (How you play, the strip), `promises/logic.rs` (the
   list of Logic boxes, events, actions and helpers), `promises/values.rs`
   (maths, text, lists, loops, methods, enums, structs, rotations) and
   `promises/things.rs` (things, screens, sounds, physics, keys, the mouse
   and phones), or a new file for a new area, added to `all()` in `promises/mod.rs`.
2. Write the promise: where it is, the words on its control as on screen
   (sliders go by their hover note), what it says, and a check.
3. The check uses `Stage` (`promises/stage.rs`): `Stage::new()`, `add` a
   thing, `physics(&thing, &["Pushed by physics"])` to click Inspector
   controls, `set(label, value)` for sliders, `rules(key, ...)` for game rules
   (`Rules` builds them box by box), `play()`, `wait(seconds)` or
   `h.hold(&["W"], frames)`, then measure with `pose`, `eye`, `variable` or
   `game()`. Return `want(ok, || "what happened instead")`.
4. Check that it fails without the feature (take it out, or swap the setting),
   then passes with it.

## What this can't catch

- **Words that are wrong in a way no check measures.** A promise checks what
  its check measures. A check that's too loose (a ball "falls" if it drops
  1.5 m in 2 seconds) can pass while the feeling in the game is wrong.
- **Settings outside the covered places.** Terrain, water, sky, materials,
  effects, characters, the timeline and exports have their own unit tests
  and the app tester, but no promises yet. The same pattern extends to them.
- **What only a person can see.** There is no graphics card in a test, so how
  things look (the outlines Show shapes draws are counted, not looked at) and
  how play feels are not checked.
- **C# scripts.** Logic boxes are checked; C# scripts are checked by
  `crates/tf_csharp`'s tests, which need the .NET SDK.
- **Hills.** Promises run on flat ground. Walking on slopes is not promised
  yet.
- **The pick lists themselves.** A box that points at a screen, button or
  object is set up the way picking it from its list sets it (its fixed key),
  then the thing is renamed; the list's drop-down isn't clicked.
- **Sound you hear.** With no sound card, Play a sound is checked by the
  sound the game asks the mixer for, from where, not by listening.
- **A real phone's stick.** The pretend phone has no stick, so Phone stick is
  fed the message Drop Motion sends for a real phone's stick.

