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

80 promises, run a few at a time, in about 6 seconds. They run in every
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
| Inspector > Physics, on a Model-mode model and on a placed Library object | Solid, Trigger zone, each Moves option, Weight, Bounce, Grip, Show shapes, Can skip on water, and "Play gets every Physics setting the Inspector shows" |
| Inspector > Physics > Shape (on models, whose shapes are known exactly) | Automatic, Box, Ball, Capsule, Exact |
| Top bar > How you play | First-person, Free camera |
| Play strip | Stop, Pause, Go on, Step, Normal, Half, Quarter |
| Logic mode, every box (43) | each box's help line, such as "Wait: waits this many seconds, then goes on. Other chains keep running meanwhile." |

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

Today:

- **Bounce** (`KnownBroken`): "1 bounces back as high as it fell". Dropped
  3 m with Bounce 1, a model comes back about 0.1 m and a boulder about 0.5 m.
  Physics averages a thing's bounce with the ground's, and the ground has none.
- **Grip** (`KnownBroken`): "0 slides like ice". Pushed to 4 m/s with Grip 0
  it slides about 0.2 m. Physics averages a thing's grip with the ground's
  (0.7).
- **When something touches this, by the player** (`KnownBroken`): the player
  walking into a solid thing never starts it. The player's body stops just
  short of what it walks into, so physics never sees them touch. (A thing
  falling on it does start it.)
- **Can skip on water** (`NotYet`): Play doesn't float or skip things on water
  yet; the setting only goes into the exports.

## Adding a promise

1. Find the place: `promises/physics.rs` (Inspector > Physics),
   `promises/play.rs` (How you play, the strip), `promises/logic.rs` (Logic
   boxes), or a new file for a new area, added to `all()` in `promises/mod.rs`.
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
  yet (see below).

## Found while writing these

- On the starter terrain's 35 degree slope, near the middle of the map, the
  first-person player gets stuck: it can't walk up it or jump, though the
  walker is meant to climb slopes up to 45 degrees. Not a promise yet, because the
  setting isn't offered on screen; it needs its own fix.
