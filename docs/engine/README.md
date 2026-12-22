# The engine guide: read, change and debug TerraForge

This guide is for people who want to change how TerraForge works or looks, and who know C# or
Python better than Rust. You don't need to learn Rust first: every page explains the Rust it
shows, with the same idea in C# and Python next to it.

Start here, then read [Rust for C# and Python people](RUST-FOR-CSHARP-AND-PYTHON.md) and
[Debugging](DEBUGGING.md). After that, open the page for the part you want to change.

## Get set up (once)

1. **Rust.** Install it with rustup from https://rustup.rs (on Windows, run `rustup-init.exe` and
   let it install the Visual Studio C++ build tools when it asks). Any Rust from 1.95 on builds
   TerraForge; the checks on GitHub use 1.97.0, so `rustup default 1.97.0` matches them exactly.
2. **On Linux only**, the sound and gamepad libraries: `sudo apt install libasound2-dev libudev-dev pkg-config`.
3. **VS Code** from https://code.visualstudio.com. Open the repository folder (**File > Open
   Folder**). VS Code offers the recommended extensions in a corner pop-up: press **Install**.
   They are:
   - **rust-analyzer**: hover help, go to definition (F12), find all references (Shift+F12),
     rename, and errors as you type. Like IntelliSense.
   - **CodeLLDB**: the debugger. Breakpoints, stepping and watching values, as in Visual Studio.
   - **Even Better TOML**: for `Cargo.toml` files.
4. **Optional**: the .NET 10 SDK, only for working on C# scripts (docs/CSHARP.md).

**Using JetBrains Rider?** Rider can't read or debug Rust, so the JetBrains set-up is RustRover
for the Rust code and Rider for the C# side, with the same run configurations in both: follow
[Rider and RustRover](RIDER.md) instead of step 3.

The first build takes several minutes because it builds every library TerraForge uses. After
that, a change rebuilds in seconds to a minute.

## Run, debug and check

| To | In VS Code | In a terminal |
|---|---|---|
| Run TerraForge | **Run and Debug** (Ctrl+Shift+D), pick **Run TerraForge**, press F5 | `cargo run` |
| Run it fast (no debugger) | **Terminal > Run Task > Run TerraForge (fast)** | `cargo run --release` |
| Run one part's tests | pick **Debug a test file in tests/**, then the crate (`tf_play`) and the file (`play`) | `cargo test -p tf_play` |
| Run one test | put the cursor in it, press the **Debug** link above the test | `cargo test -p tf_physics a_jump_rises` |
| Check before a pull request | **Terminal > Run Task > Checks, like GitHub** | see [Debugging](DEBUGGING.md#the-checks-github-runs) |

[Debugging](DEBUGGING.md) has breakpoints, printing values, reading a crash and the app tester.
The same in RustRover and Rider is in [Rider and RustRover](RIDER.md).

## How the code is laid out

Rust code is split into **crates**: a crate is like a C# project (a `.csproj` that builds one
assembly) or a Python package. TerraForge is one **workspace** (like a `.sln`) with one app and
many library crates. Each crate has a `Cargo.toml` (its `.csproj`), `src/lib.rs` (the front page,
saying what the crate is and what it makes public) and usually a `tests/` folder.

The app crate draws the screen and wires everything together. The library crates do the work and
know nothing about the screen, so they can be tested without a window.

### The map

| Crate | What it does | Guide page |
|---|---|---|
| `apps/terraforge` | The editor app: the window, every mode, panel and button, undo, saving | [The interface](interface.md) |
| `crates/tf_core` | Shared maths (`glam`), rays and the editor camera | [The world](world.md) |
| `crates/tf_play` | Play mode's running game: the fixed-step clock, the player, the things in play | [Play mode](play.md) |
| `crates/tf_physics` | Physics through Rapier: solid things, trigger zones, rays, the walker | [Physics](physics.md) |
| `crates/tf_logic` | Game rules: Logic graph boxes, running them, Show as C# | [Logic and C# scripts](logic.md) |
| `crates/tf_csharp` | Finding .NET, building C# scripts and running them beside TerraForge | [Logic and C# scripts](logic.md) |
| `crates/tf_ui` | Game UI: menu and HUD screens, anchors, layout, the running UI, Godot and Unity writers | [Play mode](play.md) |
| `scripting/TerraForge.Scripting` | The C# side of scripts (`TerraForge.cs`, `Host.cs`, `Phones.cs`) | [Logic and C# scripts](logic.md) |
| `crates/tf_motion` | Phones as motion controllers through Drop Motion: the feed, tilt, twist, turn, pointer, swing, shake, throw, pretend phones | [Phones](motion.md) |
| `crates/tf_graph` | A node graph with no screen code, shared by every graph editor | [Drawing](drawing.md) |
| `crates/tf_terrain` | The height grid, sculpt and paint brushes, erosion, heightmap files | [The world](world.md) |
| `crates/tf_render` | Draws the 3D view on the graphics card (wgpu) | [Drawing](drawing.md) |
| `crates/tf_material` | Material graphs, previews and shader code | [Drawing](drawing.md) |
| `crates/tf_texture` | Procedural texture graphs | [Drawing](drawing.md) |
| `crates/tf_paint` | 3D texture painting | [Drawing](drawing.md) |
| `crates/tf_select` | One selection and one clipboard for everything | [The world](world.md) |
| `crates/tf_weather` | Sky, time of day, clouds, fog, rain, snow and wind | [The world](world.md) |
| `crates/tf_water` | Lakes and rivers | [The world](world.md) |
| `crates/tf_assets` | The Library's placeable objects and their meshes | [The world](world.md) |
| `crates/tf_scatter` | Painting many copies of objects onto the ground | [The world](world.md) |
| `crates/tf_foliage` | Grass, plants and trees | [The world](world.md) |
| `crates/tf_biome` | Biome rules: placing plants and paint by height, slope and wetness | [The world](world.md) |
| `crates/tf_terrain_graph` | The Terrain graph: building ground from linked steps, with pictures | [The world](world.md) |
| `crates/tf_model` | Polygon modeling: meshes, edit tools, modifiers, UVs | [Models, characters and the timeline](models.md) |
| `crates/tf_anim` | Characters: skeletons, posing, animation clips | [Models, characters and the timeline](models.md) |
| `crates/tf_look` | Painted and stylised looks | [Drawing](drawing.md) |
| `crates/tf_fx` | Particle effects | [Drawing](drawing.md) |
| `crates/tf_timeline` | The cinematic timeline | [Models, characters and the timeline](models.md) |
| `crates/tf_movie` | Writing rendered frames as pictures or a video | [Output](output.md) |
| `crates/tf_art` | 2D art from scenes: icons, cards, sprite sheets | [Output](output.md) |
| `crates/tf_sound` | Sound: placed sounds, weather sound, the sound maker | [Output](output.md) |
| `crates/tf_budget` | Performance budgets: counting the game's way, lights, advice, the frame profiler | [docs/PERFORMANCE.md](../PERFORMANCE.md) |
| `crates/tf_export` | Whole-scene export | [Output](output.md) |
| `crates/tf_engines` | Exports for Godot, Unreal and USD | [Output](output.md) |

The other notes in `docs/` (such as docs/PLAY-MODE.md and docs/PHYSICS.md) say what each feature
does for the person using it. This guide says how the code does it and how to change it.

### Finding your way without the guide

- Every source file starts with a `//!` note saying what it is for.
- In VS Code, Ctrl+T searches every type and function by name, and Ctrl+Shift+F searches text.
  Words on the screen (a button's label, a message) are in the code exactly as shown, so
  searching for a button's words finds the code behind it.
- Hover over any name to see its notes; F12 goes to where it is written.

## How a change goes in

1. Make a branch (`git switch -c my-change`).
2. Change the code. rust-analyzer underlines mistakes as you type; the **Problems** panel
   (Ctrl+Shift+M) lists them with the compiler's explanation.
3. Run TerraForge (F5) and try it, and run the tests for the crate you changed.
4. Add a line to `CHANGELOG.md` and change the `docs/` note for the feature, if what it does
   changed.
5. Run **Checks, like GitHub**, then push and open a pull request. GitHub runs the same checks.

## The pages

- [Rust for C# and Python people](RUST-FOR-CSHARP-AND-PYTHON.md)
- [Debugging](DEBUGGING.md), and [Rider and RustRover](RIDER.md) for the JetBrains set-up
- [Play mode](play.md): the clock, the player and the running game (`tf_play`)
- [Physics](physics.md): solid things, trigger zones, rays and the walker (`tf_physics`)
- [Logic and C# scripts](logic.md): the boxes, running rules, Show as C#, and scripts
  (`tf_logic`, `tf_csharp`, `scripting/`)
- [Phones](motion.md): phones as motion controllers through Drop Motion, and the Phones boxes
  (`tf_motion`)
- [The interface](interface.md): egui, the window and modes, where each mode's code is, and
  the theme file that changes colours and sizes without Rust (`apps/terraforge`)
- [The world](world.md): terrain, sky and weather, water, plants, placed objects, biomes, the
  Library's objects and the selection
- [Drawing](drawing.md): the renderer and shaders, looks, the node graph, materials, the texture
  maker, texture painting and particle effects
- [Models, characters and the timeline](models.md)
- [Output](output.md): exports, movies, 2D art and sound

Source of truth: this folder, `.vscode/`, `.run/` and `crates/tf_core/tests/engine_guide.rs` (the test that
checks every path named here still exists and every crate is on the map). Change them together.
