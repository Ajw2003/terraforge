# TerraForge

A calm, engine-agnostic editor for terrain, scenes, characters and
cinematics, written in Rust. It brings Unreal-style world-building tools to
any engine: everything it makes is exported as plain files.

![TerraForge editor with a hilly terrain and the sculpt brush](docs/screenshot.png)

**Status:** first version (milestone M0), terrain tools, and sky and weather
(M4). You can sculpt terrain, paint ground layers, import heightmaps, set the
time of day and the weather (clouds, fog, rain, snow, wind), undo anything,
and export the terrain to Unity. The plan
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
| Sculpt | Left mouse (Sculpt ground tool: Raise, Lower, Smooth, Flatten, Erode) |
| Do the opposite (raise ↔ lower) | Hold Shift while sculpting |
| Build a ramp | Sculpt ground, Ramp: click where it starts, then where it ends |
| Paint grass, dirt, rock, sand | Left mouse (Paint ground tool) |
| Remove the painted layer | Hold Shift while painting |
| Brush size | `[` and `]` |
| Switch tool | 1 = Look around, 2 = Sculpt ground, 3 = Paint ground |
| Apply or cancel a preview | Enter / Esc |
| Undo / redo | Ctrl+Z / Ctrl+Y |

The bottom bar always shows what the mouse does with the current tool.

## Comfort settings

The **Settings** tab on the right has text size, three colour themes (calm
dark, calm light, high contrast), reduce motion, Simple or Full panels, and
mouse options. Settings are saved when you close the app.

## Previews

Big changes (a ramp, an imported heightmap, a new terrain, auto paint,
eroding the whole terrain) show first as a preview. The ground that would
change is tinted blue, and a strip on top of the 3D view says what will
happen, with **Apply** (Enter) and **Cancel** (Esc). Every change, big or
small, can be undone with Ctrl+Z.

## Import a heightmap

**File > Import heightmap**, or drop a `.raw` or `.png` file on the window.
TerraForge reads square 16-bit RAW files (like Unity's "Export Raw") and
8 or 16-bit greyscale PNG files. Set **Height of white (m)** in the Scene
tab first: the brightest value becomes that height.

## Export a terrain to Unity

1. In TerraForge, click **Export terrain for Unity** (File menu or Scene tab).
   It saves a folder in `exports/` with the heightmap (`heightmap.raw` and a
   16-bit `heightmap.png`), the paint layers (`splatmap_0.png` at Unity's
   control texture size, plus a colour texture and a mask per layer),
   `terrain.json` for an import script, and `unity-import.txt` with the exact
   Unity settings.
2. In Unity, select your Terrain, open **Terrain Settings**, and click
   **Import Raw...**.
3. Use Depth **16 bit**, Byte Order **Windows**, and the Resolution and
   Terrain Size from the bottom bar or `unity-import.txt`.
4. For paint layers, make Terrain Layers in the order the note lists, each with
   its `_color.png` texture, then use Unity's Terrain Toolbox (Terrain Tools
   package) **Import Splatmaps**. The colours then match TerraForge's view.

## For developers

```
cargo test --workspace     # run the tests
cargo clippy --workspace   # lint
```

| Folder | What is in it |
|---|---|
| `apps/terraforge` | The editor app: panels, input, settings, themes |
| `crates/tf_core` | Camera and ray math |
| `crates/tf_terrain` | Heightmap, sculpt and paint brushes, erosion, ramps, paint layers, terrain mesh, hills, import and export |
| `crates/tf_render` | wgpu renderer for the 3D view |
| `docs/DESIGN.md` | Goals, accessibility rules, architecture, roadmap |
| `docs/TERRAIN.md` | Terrain tools, file formats, and the height lookup other tools use |
