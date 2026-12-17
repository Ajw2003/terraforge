# TerraForge

A calm, engine-agnostic editor for terrain, scenes, characters and
cinematics, written in Rust. It brings Unreal-style world-building tools to
any engine: everything it makes is exported as plain files.

![TerraForge editor with a hilly terrain and the sculpt brush](docs/screenshot.png)

**Status:** first version (milestone M0) plus sky and weather (M4). You can
sculpt terrain, set the time of day and the weather (clouds, fog, rain, snow,
wind), undo anything, and export the heightmap to Unity. The plan
and roadmap are in [docs/DESIGN.md](docs/DESIGN.md).

## Run it on Windows

1. Install Rust from [rustup.rs](https://rustup.rs). When it asks, let it
   install the Visual Studio C++ build tools.
   If Rust is already installed, run `rustup update` (version 1.95 or newer is needed).
2. Open a terminal in this folder and run:

   ```
   cargo run --release
   ```

   The first build downloads and compiles everything, which takes a few
   minutes. Later runs start in seconds.

If the window does not open, update your graphics driver. You can also pick
the graphics API yourself: `set WGPU_BACKEND=dx12` or `set WGPU_BACKEND=vulkan`,
then run again.

## Controls

| Action | How |
|---|---|
| Fly around | Hold right mouse, move the mouse to look, W A S D to move, Q / E for down / up, Shift to go faster |
| Change fly speed | Mouse wheel while holding right mouse |
| Slide the view | Hold middle mouse and drag |
| Move forward or back | Mouse wheel |
| Show the whole terrain | F |
| Sculpt | Left mouse (Sculpt ground tool) |
| Do the opposite (raise ↔ lower) | Hold Shift while sculpting |
| Brush size | `[` and `]` |
| Switch tool | 1 = Look around, 2 = Sculpt ground |
| Undo / redo | Ctrl+Z / Ctrl+Y |

The bottom bar always shows what the mouse does with the current tool.

## Comfort settings

The **Settings** tab on the right has text size, three colour themes (calm
dark, calm light, high contrast), reduce motion, Simple or Full panels, and
mouse options. Settings are saved when you close the app.

## Export a terrain to Unity

1. In TerraForge, click **Export heightmap for Unity (.raw)**. The bottom
   bar shows where the file was saved and the exact Unity settings to use.
2. In Unity, select your Terrain, open **Terrain Settings**, and click
   **Import Raw...**.
3. Use Depth **16 bit**, Byte Order **Windows**, and the Resolution and
   Terrain Size from the bottom bar.

## For developers

```
cargo test --workspace     # run the tests
cargo clippy --workspace   # lint
```

| Folder | What is in it |
|---|---|
| `apps/terraforge` | The editor app: panels, input, settings, themes |
| `crates/tf_core` | Camera and ray math |
| `crates/tf_terrain` | Heightmap, brushes, terrain mesh, hills, export |
| `crates/tf_render` | wgpu renderer for the 3D view |
| `docs/DESIGN.md` | Goals, accessibility rules, architecture, roadmap |
