# Rider and RustRover

This page is the JetBrains version of the VS Code steps in [the start page](README.md#get-set-up-once)
and [Debugging](DEBUGGING.md). Everything else in the guide applies as written.

## What works where

JetBrains Rider can't read or debug Rust: JetBrains says Rust "is not officially supported" in
Rider, and its Rust plugin installs only in IntelliJ IDEA Ultimate, CLion and PyCharm Pro
(support article updated 3 November 2026, and the Rust plugin help for 2026.3). JetBrains' own
Rust IDE is **RustRover**, which looks and works like Rider, takes the same keymap, and is free for
non-commercial use. So with JetBrains tools:

| For | Use | What you get |
|---|---|---|
| The Rust code (the engine, the app, the tests) | RustRover | code help, go to definition, breakpoints, stepping, watching values, on Windows, Mac and Linux |
| The C# side of scripts (`scripting/TerraForge.Scripting`) | Rider | the C# project with full code help, opened from `TerraForge.sln` |
| Running TerraForge and the checks | either | the terminal configurations below; Rider runs them without a debugger |

Both read the same shared run configurations from the `.run/` folder, so they appear by
themselves the first time the repository opens.

## Get set up (once)

1. **Rust**, as in [the start page](README.md#get-set-up-once). On Windows keep the default
   toolchain rustup picks (the MSVC one, `stable-x86_64-pc-windows-msvc`): RustRover's debugger on
   Windows works only with it.
2. **RustRover** from https://www.jetbrains.com/rust/ (or from the JetBrains Toolbox App, where
   you got Rider). When it asks for a licence, pick **Non-commercial use** if that fits.
3. In RustRover, **File > Open**, pick the repository folder (the one with `Cargo.toml`), and
   press **Trust Project**. It reads the crates and indexes them; the bar at the bottom shows
   progress, and the first time takes a few minutes.
4. **Settings** (Ctrl+Alt+S) **> Build, Execution, Deployment > Debugger**, the **Rust** section:
   - Leave the debugger on LLDB. On Windows with the MSVC toolchain it is the only one that works
     (GDB needs the GNU toolchain).
   - Tick **Break on panic**, so the debugger stops at the line that crashed instead of the app
     closing (the same as ticking **Rust: on panic** in VS Code).
5. **Keys like Rider.** If you changed Rider's keymap, pick the same one in **Settings > Keymap**.
   The keys on this page are the default Windows keymap; with the **Visual Studio** keymap they
   are the same as in VS Code (F5, F10, F11).
6. **For the C# side**, the .NET 10 SDK (docs/CSHARP.md). In Rider, **File > Open**, pick
   `TerraForge.sln` at the top of the repository.

## Run it in the debugger (RustRover)

1. In the list of configurations at the top right, open the **Debug (RustRover)** folder and pick
   **Run TerraForge**.
2. Press the bug button next to it (Shift+F9). It builds, then opens TerraForge with the debugger
   attached. The first build takes a few minutes.
3. To stop on a line, click left of it, beside the line number, so a red dot appears, then do the
   thing in TerraForge that runs that line. For example, put one in `Walker::step_moving` in
   `crates/tf_physics/src/walker.rs` and press Play: TerraForge stops on the first step.

| Key (default keymap) | Does | Visual Studio and VS Code |
|---|---|---|
| F9 | carry on | F5 |
| F8 | next line | F10 |
| F7 | into the function on this line | F11 |
| Shift+F8 | out of this function | Shift+F11 |
| Ctrl+F2 | stop | Shift+F5 |

While stopped, the **Debug** panel at the bottom shows the **Threads & Variables** tab: every local
value (open `self` to see the object's fields) and the call stack, newest first. Click a line in
the stack to look at that function's values. Type an expression in the box at the top of the
variables to watch it.

Leave the build profile switcher on the toolbar at **dev**. Choosing another there changes every
configuration's build, the optimised one too.

### Breakpoints that wait for the right moment

Right-click the red dot and write a **Condition**, such as `self.clock.steps == 300` in
`PlayWorld::end_step` (five seconds into play), or `self.fall_speed < 0` in `Walker::step_moving`
(only while rising after a jump).
To print a message without stopping, untick **Suspend** in the same box, tick **Evaluate and
log**, and write what to print, such as `self.center`.

### One test

Every `#[test]` has a green arrow left of it. Click it and pick **Debug**: RustRover builds just
that test and stops at your breakpoints. The arrow beside a `mod tests` line does every test in
it.

## The configurations

They live in `.run/`, one file each. RustRover runs all of them. Rider runs the terminal ones;
it may also list the RustRover ones as a kind it doesn't know, which you can ignore.

### Debug (RustRover)

Press the bug button (Shift+F9) to debug one, or the green arrow (Shift+F10) to run it without
the debugger.

| Name | Runs |
|---|---|
| **Run TerraForge** | the app, built for debugging |
| **Run TerraForge (optimised build)** | the app, built as fast as a release with breakpoints still working (the `optimised-debug` profile in `Cargo.toml`); some values show as optimised away, and the first build takes a while |
| **Debug the app's tests** | the tests inside `apps/terraforge` |
| **Debug Play mode tests (tf_play, play.rs)** | `crates/tf_play/tests/play.rs` |
| **Debug walker tests (tf_physics, walker.rs)** | `crates/tf_physics/tests/walker.rs` |
| **Debug Logic tests (tf_logic, run.rs)** | `crates/tf_logic/tests/run.rs` |

For another crate's tests, the green arrow beside its `#[test]` or `mod tests` is quickest. To
keep one, copy a configuration (**Run > Edit Configurations**, the copy button), change the
crate and file in **Command**, and leave **Store as project file** ticked so it is saved in
`.run/`.

### Terminal (Rider and RustRover)

These type a `cargo` command into the IDE's **Terminal** panel, so they work in Rider as well.

| Name | Command |
|---|---|
| **cargo run** | `cargo run`: TerraForge, built for debugging, without a debugger |
| **cargo run --release (fast)** | `cargo run --release`: TerraForge as fast as a release |
| **Every test** | `cargo test --workspace --locked` |
| **Check formatting** | `cargo fmt --all -- --check` |
| **Format the code** | `cargo fmt --all` |
| **Clippy** | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| **App tester (5 minutes)** | `cargo monkey` (docs/TESTING.md) |

To run the same checks as GitHub before a pull request, run **Check formatting**, **Clippy** and
**Every test**, one after another, and wait for each to finish. They are separate because a single
line that runs all three doesn't work in Windows PowerShell, the terminal Rider and RustRover
open on Windows.

## The C# side in Rider

`TerraForge.sln` opens one project, **TerraForge.Scripting**, with the two files every script is
built with: `scripting/TerraForge.Scripting/TerraForge.cs` (what a behaviour can use) and
`scripting/TerraForge.Scripting/Host.cs` (the program that runs the behaviours). Rider gives them
full code help, and **Build > Build Solution** (Ctrl+Shift+B) checks they still compile.

The project's settings match the project Play mode writes for a scene's scripts
(`crates/tf_csharp/src/project.rs`); a test fails if they drift apart, and another builds
`TerraForge.sln` on GitHub, where .NET is installed. Rider's own files go in `.idea/` and its
builds in `bin/` and `obj/`, which git ignores.

To try a behaviour with full code help, add a `.cs` file to the project, write it there, then
paste it into TerraForge's script editor. Don't commit it: the project is only the shared part.

## How this differs from VS Code

- **Rust is in RustRover, not Rider.** In VS Code one editor does both; here Rust is RustRover and
  C# is Rider.
- **No "which crate?" question.** VS Code's **Debug a test file in tests/** asks for a crate and a
  file each time. JetBrains configurations can't ask, so there are three ready ones and the green
  arrow beside every test.
- **No single checks task.** VS Code's **Checks, like GitHub** runs three steps in order; here
  you run **Check formatting**, **Clippy** and **Every test** in turn.
- **Formatting on save** is off until you turn it on: **Settings > Rust > Rustfmt**, tick **Use
  Rustfmt instead of built-in formatter**, then press **Configure actions on save** and tick
  **Reformat code**. Files are then laid out the way `cargo fmt` lays them out.
- **Clippy as you type**: RustRover runs `cargo check` by default. To see Clippy's hints as you
  type, as VS Code does, pick **Clippy** under **Settings > Rust > External Linters** and keep
  **Run external linter on the fly** ticked.

## Not tried or not set up yet

- **These configurations haven't been opened in Rider or RustRover yet.** They were written by
  hand in the format RustRover saves (`.run/*.run.xml`) and checked against JetBrains' help, and a
  test checks that each names a crate, test file and profile that exist. If one doesn't appear or
  won't start, **Run > Edit Configurations** shows what it's missing; fixing it there and saving
  rewrites its file in `.run/`.
- **Debugging Rust in Rider itself** isn't possible: Rider can start a program it didn't build,
  but its help says "you cannot debug a native executable", and its native debugging covers C and
  C++ only.
- **Stepping into a C# script while it plays.** The scripts run in their own program, so Rider's
  **Run > Attach to Process** should reach it, but TerraForge stops a script that takes more than
  two seconds in one step (`crates/tf_csharp/src/host.rs`), so a script paused at a breakpoint
  would be stopped. That needs a change to TerraForge first, the same as in VS Code.
