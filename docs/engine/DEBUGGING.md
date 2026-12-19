# Debugging TerraForge

Debugging Rust in VS Code works like debugging C# in Visual Studio: breakpoints, stepping,
hovering values, a call stack. This page assumes the setup in [the start page](README.md#get-set-up-once).
Using Rider or RustRover? [Rider and RustRover](RIDER.md) has the same steps there; the rest of
this page (printing values, crashes, tests, the checks) is the same in any editor.

## Run it in the debugger

1. Open **Run and Debug** (Ctrl+Shift+D).
2. Pick **Run TerraForge** in the list at the top and press F5. It builds, then opens TerraForge
   with the debugger attached. The first build takes a few minutes.
3. To stop on a line, click left of its line number so a red dot appears, then do the thing in
   TerraForge that runs that line. For example, put one in `Walker::step_moving` in
   `crates/tf_physics/src/walker.rs` and press Play: TerraForge stops on the first step.

| Key | Does | Visual Studio |
|---|---|---|
| F5 | carry on | F5 |
| F10 | next line | F10 |
| F11 | into the function on this line | F11 |
| Shift+F11 | out of this function | Shift+F11 |
| Shift+F5 | stop debugging | Shift+F5 |

While stopped, the **Variables** panel shows every local value (open `self` to see the object's
fields), **Watch** keeps the values you add, and **Call Stack** shows how you got here, newest
first. Click a line in the call stack to look at that function's values.

### The configurations

| Name | Runs |
|---|---|
| **Run TerraForge** | the app, built for debugging |
| **Run TerraForge (optimised build)** | the app, built as fast as a release, with breakpoints still working (the `optimised-debug` profile in `Cargo.toml`); some values show as "optimised away", and it builds into its own folder, so the first time takes a while |
| **Debug a crate's tests in src/** | the tests inside one crate's source files; it asks which crate |
| **Debug the app's tests** | the tests inside `apps/terraforge` |
| **Debug a test file in tests/** | one file of a crate's `tests/` folder; it asks for the crate and the file |

They live in `.vscode/launch.json`. To run one test on its own, use the **Debug** link that
rust-analyzer puts above every `#[test]`: it builds just that test and stops at your breakpoints.

### Breakpoints that wait for the right moment

Play mode runs 60 steps a second, so a breakpoint in a step stops at once and again on every step.
Right-click the red dot, pick **Edit Condition**, and write a condition, such as
`self.clock.steps == 300` in `PlayWorld::end_step` (five seconds into play), or `self.fall_speed < 0` in
`Walker::step_moving` (only while rising after a jump). Conditions use names, numbers, `==`, `<`, `and` and `or`,
much like Python. Or right-click left of a line and
pick **Add Logpoint** to print a message without stopping, like `feet at {self.center}`.

### Stop where it crashes

In the **Breakpoints** panel, tick **Rust: on panic**. The debugger then stops at the line that
crashed, with every value still there to look at, instead of the app just closing.

## Printing values

The quickest way to see what's going on, as in C# and Python:

```rust
dbg!(self.fall_speed);                       // prints the file, the line and the value
eprintln!("on ground: {}", self.on_ground);  // prints a line of your own
eprintln!("pose: {:?}", pose);               // {:?} prints any value that has Debug
```

The output shows in VS Code's **Debug Console**, or in the terminal when you used `cargo run`.
Take these out before a pull request; the app has no console window in a release build.

In a C# script, `Console.WriteLine` shows its last line in the strip above the view while
playing (docs/CSHARP.md).

## When it crashes

Without the debugger, a crash (a panic) prints a message and the file and line:

```
thread 'main' panicked at apps/terraforge/src/characters/clip_edit.rs:753:
index out of bounds: the len is 4 but the index is 4
```

With `RUST_BACKTRACE=1` (the debug configurations set it), it also prints the call stack. Read it
from the top and look for the first line that names a TerraForge file; the lines above it are
inside Rust's own libraries.

On a Mac or Linux terminal: `RUST_BACKTRACE=1 cargo run`. In PowerShell:
`$env:RUST_BACKTRACE=1; cargo run`.

## Tests

| To run | Command |
|---|---|
| every test | `cargo test --workspace` |
| one crate's tests | `cargo test -p tf_physics` |
| tests whose name contains some words | `cargo test -p tf_physics jump` |
| one test file | `cargo test -p tf_play --test play` |
| and see what they print | add `-- --nocapture` at the end |

The physics, Play and Logic crates have no screen code, so their tests run in seconds and are the
best place to try a change: write a test that does what you want ("a jump rises about the jump
height"), run it, change the code until it passes. `crates/tf_physics/tests/walker.rs` and
`crates/tf_play/tests/play.rs` show how a test builds a small world and runs it.

## The app tester

`cargo monkey` uses the whole app for five minutes the way a person might, in random orders,
and stops at the first crash with the fewest steps that cause it. docs/TESTING.md has the
settings. Crashes it found before are replayed by every test run, from
`apps/terraforge/src/monkey/repros/`.

## The checks GitHub runs

Every pull request runs these (`.github/workflows/checks.yml`). Run them yourself first with
**Terminal > Run Task > Checks, like GitHub**, or:

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

- **Formatting** fails when a file isn't laid out the standard way. `cargo fmt --all` (or the task
  **Format the code**) fixes it; VS Code also formats Rust files on save with these settings.
- **Clippy** fails on any warning. Its message says how to fix it.
- **Tests**, then **the app tester** for four minutes on GitHub.

`--locked` means "use exactly the library versions in `Cargo.lock`". If it fails saying the lock
file needs to change, you added or changed a library: run the same command without `--locked`
once and commit the new `Cargo.lock`.

## Making builds quicker

- `cargo check` finds mistakes without building a program, much faster than a build. rust-analyzer
  does this for you as you type.
- Work in one crate and run its tests (`cargo test -p tf_play`) rather than the whole app.
- The libraries TerraForge uses are always built with optimisation, even in debug builds (the
  `[profile.dev.package."*"]` lines in `Cargo.toml`), so a debug build of the app still plays
  smoothly enough to try things.

## Not set up yet

- Stepping into the C# side of a script (`scripting/TerraForge.Scripting/Host.cs` and your
  script). The scripts run as their own program, so the C# extension's **Attach to .NET process**
  should reach it, but that hasn't been tried or written up.
