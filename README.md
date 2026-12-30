# TerraForge

A calm, engine-agnostic editor for terrain, scenes, characters and
cinematics, written in Rust. It brings Unreal-style world-building tools to
any engine: everything it makes is exported as plain files.

![TerraForge editor: nine fixed regions, a hilly terrain, the sculpt brush and the "Make a new terrain" guide](docs/screenshot.png)

**Status:** first version (milestone M0), terrain tools, and sky and weather
(M4). You can sculpt terrain, paint ground layers, import heightmaps, set the
time of day and the weather (clouds, fog, rain, snow, wind), undo anything,
and export the terrain to Unity. The plan
and roadmap are in [docs/DESIGN.md](docs/DESIGN.md).

## Install on Windows

1. Open the [Releases page](https://github.com/Ajw2003/terraforge/releases)
   and download `TerraForge-<version>-windows-x64-setup.exe` from the
   newest release.
2. Run it. Windows may show "Windows protected your PC" because the
   installer is not signed: click **More info**, then **Run anyway**.
3. The installer needs no admin rights. It puts TerraForge in
   `%LOCALAPPDATA%\Programs\TerraForge`, adds it to the Start menu (and the
   desktop, if you tick that box), and makes `Documents\TerraForge`, where
   TerraForge keeps your materials, textures, models, exports and autosaves.
4. To update, run the newer installer over the old one. To remove it, use
   **Settings > Apps**. Your `Documents\TerraForge` folder is left alone.

## Install on Mac

TerraForge runs on Macs with Apple silicon (M1 or newer) and macOS 12 or
newer.

1. Open the [Releases page](https://github.com/Ajw2003/terraforge/releases)
   and download `TerraForge-<version>-macos-arm64.dmg` from the newest
   release.
2. Open it and drag **TerraForge** onto **Applications**.
3. The first time, macOS says it can't check TerraForge for malicious
   software, because the app is not signed with an Apple Developer account
   yet. Click **Done**, open **System Settings > Privacy & Security**,
   scroll down to "TerraForge was blocked" and click **Open Anyway**, then
   **Open Anyway** again. After that it opens like any other app.
4. TerraForge keeps your materials, textures, models, exports and autosaves
   in `Documents/TerraForge`, which it makes the first time it opens.
   To remove it, drag TerraForge from Applications to the Trash; your
   `Documents/TerraForge` folder is left alone.

Open it from the Applications folder, not from the disk image, so it can
update itself. Video export to MP4 uses ffmpeg (`brew install ffmpeg`).

## Install on Linux

TerraForge comes as an AppImage: one file that runs on 64-bit Linux with
glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 and later).

1. Open the [Releases page](https://github.com/Ajw2003/terraforge/releases)
   and download `TerraForge-<version>-linux-x64.AppImage` from the newest
   release. Put it where you keep programs, for example `~/Applications`.
2. Mark it as runnable: in your file manager, **Properties > Permissions >
   Allow executing file as program**, or in a terminal:

   ```
   chmod +x TerraForge-*-linux-x64.AppImage
   ```

3. Double-click it, or run it from a terminal. TerraForge keeps your work in
   `Documents/TerraForge`, which it makes the first time it opens.
4. To remove it, delete the file; your `Documents/TerraForge` folder is left
   alone.

If it does not open, it may need FUSE: install `fuse3` (or `fuse` on older
systems), or run it with `--appimage-extract-and-run`. It uses the ALSA
sound library and your graphics driver's Vulkan, which desktop Linux
systems already have. Video export to MP4 uses ffmpeg from your package
manager.

## Updates

TerraForge updates itself on Windows from version 0.2.0 on, and on Mac and
Linux from the first version released for them. When it opens it looks for
a newer release (Settings > Updates can turn that off, and Help > Check for
updates checks any time). When one is ready, the top bar shows
**Update ... ready**: press it, then **Install and restart**. TerraForge
closes, keeping changes not saved in the autosave, installs the new version
and opens it again. On a Mac it replaces TerraForge.app where it is; on
Linux it replaces the AppImage file, keeping its name. If it can't write
there (for example an AppImage in a folder that needs admin rights), it
offers the releases page instead.

**Help > What's new** shows what changed in each version, with no internet
needed. After an update a notice points to it, and when an update is ready
its notes show there before you install it.

### Make a new release

1. Change `version` under `[workspace.package]` in `Cargo.toml` (for
   example to `0.2.0`), gather the release notes for it, read them through,
   and merge that to `main`:

   ```
   cargo release-notes 0.2.0 "One sentence that says what this version is about."
   ```

   That turns the lines in `release-notes/next/` into
   `release-notes/0.2.0.md` (see `release-notes/README.md`). The checks fail
   until the version in `Cargo.toml` has its notes file.
2. Tag that commit with the same version and push the tag:

   ```
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. The **Release** workflow on the Actions tab runs the checks, makes the
   release with the notes from `release-notes/`, then builds the Windows installer, the Mac disk image and the
   Linux AppImage side by side. It checks each one installs, opens and
   updates, and puts it on the release. If the tag and `Cargo.toml`
   disagree, it stops and says so. About 20 minutes after the release
   appears, copies of TerraForge already installed offer it as an update.
   If one platform's build fails, the other two still go out, and copies on
   the failed platform keep the last release that has their file; run that
   job again from the run's page once it is fixed.
   To build the three without publishing, use **Run workflow** on that
   workflow's page; each is kept as a download on the run's page for 3
   days, as long as the account has GitHub Actions storage left.

The packaging files are in `packaging/`: `windows/terraforge.iss` (Inno
Setup), `macos/` and `linux/`. Tagged builds attach their files straight to
the release, so they do not use your GitHub Actions artifact storage.

### Build the installer on your own PC

1. Install [Rust](https://rustup.rs) (let it install the Visual Studio C++
   build tools when it asks), [Git](https://git-scm.com/download/win) and
   Inno Setup 6:

   ```
   winget install JRSoftware.InnoSetup
   ```

   Open a new terminal afterwards so it finds them.
2. Get the code and build:

   ```
   git clone https://github.com/Ajw2003/terraforge.git
   cd terraforge
   powershell -ExecutionPolicy Bypass -File packaging\windows\build-installer.ps1
   ```

   The first build takes a while. When it is done it prints where the
   installer is: `target\installer\TerraForge-<version>-windows-x64-setup.exe`.
3. Run that file to install, or upload it to a release by hand: on the
   release's page, **Edit**, drag the file into the assets box, then
   **Update release**.

### Build the Mac disk image or Linux AppImage on your own computer

On a Mac with Apple silicon, install [Rust](https://rustup.rs) and Apple's
command line tools (`xcode-select --install`), then from the repository
folder:

```
sh packaging/macos/build-dmg.sh
```

It prints where the disk image is:
`target/dmg/TerraForge-<version>-macos-arm64.dmg`.

On 64-bit Linux, install Rust, curl and the sound and gamepad libraries' build
files (Ubuntu or Debian: `sudo apt install libasound2-dev libudev-dev pkg-config`),
then:

```
sh packaging/linux/build-appimage.sh
```

It prints where the AppImage is:
`target/appimage/TerraForge-<version>-linux-x64.AppImage`.

### Sign the Mac app

Signed and notarised, the Mac app opens without the Open Anyway step. It
needs the [Apple Developer Program](https://developer.apple.com/programs/)
(US$99 a year). Then add these repository secrets (**Settings > Secrets and
variables > Actions**), and the Release workflow signs and notarises by
itself; until they exist it skips signing:

- `MACOS_CERTIFICATE`: a **Developer ID Application** certificate exported
  from Keychain Access as a `.p12` file, as base64
  (`base64 -i certificate.p12 | pbcopy`).
- `MACOS_CERTIFICATE_PASSWORD`: the password you gave that `.p12` file.
- `APPLE_API_KEY`: the contents of an App Store Connect API key (`.p8`
  file), made under **Users and Access > Integrations > App Store Connect
  API** with the Developer role.
- `APPLE_API_KEY_ID`: that key's ID.
- `APPLE_API_ISSUER`: the Issuer ID shown above the list of keys.

## Build and run from source on Windows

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
| Show the whole terrain (or the character, in Characters mode) | F |
| Sculpt | Left mouse (Sculpt ground tool: Raise, Lower, Smooth, Flatten, Erode) |
| Do the opposite (raise ↔ lower) | Hold Shift while sculpting |
| Build a ramp | Sculpt ground, Ramp: click where it starts, then where it ends |
| Paint grass, dirt, rock, sand | Left mouse (Paint ground tool) |
| Remove the painted layer | Hold Shift while painting |
| Brush size | `[` and `]` |
| Switch tool | 1 = Look around, 2 = Sculpt ground or Move joint markers, 3 = Paint ground or Pose bones, 4 = Add joints in Characters mode (in Terrain mode: 3 = Add a lake, 4 = Draw a river, 5 = Test ripples; in Scene mode: 3 = Prepare models, 4 = Render images) |
| Pose a character | Pose bones tool: drag a hand or foot and the arm or leg follows; drag any other bone to point it |
| Play your scene, or stop | F5 or Ctrl+P (Esc stops too); while playing W A S D walk, Space jumps, Shift runs, Tab frees the mouse |
| Play or pause a clip | Space (Characters mode) |
| Apply or cancel a preview | Enter / Esc |
| Undo / redo | Ctrl+Z / Ctrl+Y |
| Save / save as / open / new scene | Ctrl+S / Ctrl+Shift+S / Ctrl+O / Ctrl+N |
| Explain a word in a hover note | F1 (opens the Glossary) |
| Every keyboard shortcut | Ctrl+/ |
| Hide every panel but the one in use | F11 (Focus mode) |

The bottom bar always shows what the mouse does with the current tool.
Press Ctrl+/ in the app for the full list of keys for the mode you are in.
See docs/HELP-AND-FOCUS.md for the Glossary, the shortcut list and Focus mode.

## Saving scenes

**File > Save scene** (Ctrl+S) saves everything in the scene to one
`.tfscene` file, and **File > Open scene...** (Ctrl+O) brings it all back.
The top bar says whether the scene is saved. Changes are also autosaved every
2 minutes to `autosave/`, and when you close the app, without touching your
scene file. Details, and how a new feature adds itself to scene files, are in
[docs/PROJECT-FILES.md](docs/PROJECT-FILES.md).

## Comfort settings

The **Settings** tab on the right has text size, three colour themes (calm
dark, calm light, high contrast), reduce motion, Simple or Full panels, and
mouse options. Settings are saved when you close the app.

To change the themes' colours, spacing and text sizes yourself, press **Make
a theme file** in Settings and edit `theme.json` in any text editor: TerraForge
shows each save within a second. The names in it are explained in
[docs/engine/interface.md](docs/engine/interface.md#the-theme-file).

## Previews

Big changes (a ramp, an imported heightmap, a new terrain, auto paint,
eroding the whole terrain) show first as a preview. The ground that would
change is tinted blue, and a strip on top of the 3D view says what will
happen, with **Apply** (Enter) and **Cancel** (Esc). Every change, big or
small, can be undone with Ctrl+Z.

## Import a heightmap

**File > Import heightmap**, or drop a `.raw` or `.png` file on the window.
TerraForge reads square 16-bit RAW files (like Unity's "Export Raw") and
8 or 16-bit greyscale PNG files. Set **Height of white (m)** in the Inspector
first: the brightest value becomes that height.

## Export a terrain to Unity

1. In TerraForge, click **Export terrain for Unity** (File menu, or the Inspector in Terrain mode).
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

## Export a scene to Godot, Unreal or USD

The File menu has **Export scene for Godot**, **Export scene for Unreal** and
**Export scene as USD (.usda)**. Each saves a folder in `exports/` with the
ground, its paint layers and every placed object, plus a text file with the
steps for that program. Godot opens `terraforge_scene.tscn` as it is; Unreal
makes a Landscape from the heightmap and then runs `import_terraforge.py`;
any USD tool opens `scene.usda`. Plants, water and characters are not in these
yet. Details: `docs/ENGINE-EXPORTS.md`.

## Lakes and rivers

In Terrain mode, **Add a lake** fills a hollow with water, **Draw a river** lays a river
along the ground and can dig its bed, and **Test ripples** drops or skips a stone. Presets
such as **Calm lake**, **River** and **Stylised ink water** come first; the water follows the
weather's wind and rain. **File > Export water for Unity** writes `water.json`. Details, the
maths and the Unity setup are in [docs/WATER.md](docs/WATER.md). In Unity,
**TerraForge > Set up URP for TerraForge** turns on the URP settings water and looks need, and
`unity/TestProject` has a **TerraForge > Run water and look check** menu item that shows the
sample water in every look; [docs/UNITY-TESTING.md](docs/UNITY-TESTING.md) walks through it
step by step, with reference pictures. The Unity package needs Unity 6 or later. CI compiles its
C# and shaders for Unity 6.0 and 6.6 on every pull request that changes it.

## Models (props, buildings)

Open **Model** at the top and add a shape in the Inspector. Press **Edit
shape** (Tab) to extrude, inset, bevel, cut and lay out UVs; add modifiers
such as Mirror and Bevel under **Whole models**. Tools with amounts show a
preview first, and every step can be undone. **File > Export models for
Unity (.fbx)** saves them in `exports/`, centred at 0 0 0 so a prop arrives
ready to place (.glb and .obj are in the Inspector too). Help > Guides > **Make a game
prop** walks through it, and docs/MODELING.md lists every tool and key.

## Painted and stylised looks

Pick **Look** in the scene list to turn the whole scene into **Ink on paper**, **Soft toon**,
**Watercolour**, **Flat and golden** or **Bold cartoon**. Hold the mouse over a look to
preview it, and use **Before / After** to compare. Sliders set light bands, outlines,
hatching, paper and colour strength, and every change can be undone. Materials mode has
matching painted nodes. **File > Export look for Unity** writes `look.json` for the Unity
companion. Details: [docs/LOOKS.md](docs/LOOKS.md).

![The six looks](docs/looks.png)

## Characters and rigging

Open **Characters and Rigging** at the top, then follow the Guide on the right.
Each step shows a preview first, and every change can be undone.

1. **Bring in a model:** File > Open a model (.glb, .gltf, .fbx, .obj), drag the
   file onto the window, or try a practice model. A model with its own
   skeleton skips to step 6.
2. **Stand it up and face it forward.**
3. **Pick the body type:** two legs, four legs, bendy chain, one piece, or
   custom (start from one bone).
4. **Check the joint markers:** drag any dot that is in the wrong place.
   Mirror keeps left and right the same. For a creature with more heads,
   wings or legs, pick **Add joints** (key 4): click a dot, then click the
   model to add a joint after it. Delete removes the picked joint.
5. **Make the skeleton and skin.** Colours show which bone moves each part.
6. **Try a pose:** ready-made poses, or drag bones with Pose bones.
7. **Play a clip:** pick one and press Play or Space.

**File > Export character for Unity (.glb)** saves the model, skeleton, skin
and clips in `exports/`. In Unity, add the glTFast package and drag the file into
Assets. Two-legged characters use Unity's Humanoid bone names. Details:
[docs/CHARACTERS.md](docs/CHARACTERS.md).

![Characters mode](docs/characters.png)

## Export the whole scene as one glTF

**File > Export whole scene (.glb)** (Scene and Animate modes) saves the ground,
water, placed objects, plants, character, sun, cameras and the timeline's
animation in one file in `exports/scene_<project>/`. Blender, Godot, Unreal and
Unity (glTFast) open it. Details: [docs/EXPORT-SCENE.md](docs/EXPORT-SCENE.md).

## Icons, card art, sprite sheets and store images

In Scene mode, the **Render images** tool (key 4) saves PNG pictures for 2D use:
**Item icons** of Library objects at 128, 256 and 512 px with a see-through
background and a drop shadow, **Card art**, **Sprite sheets** from a character's
animation (or the weather over time), and **Store images** of exactly what the 3D
view shows, up to 4K. Pick what to make, press **Preview**, then **Save pictures**.
Next to the pictures, `terraforge-images.json` tells the TerraForge package in
Unity how to import each one, and cuts sheets into frames. Details:
[docs/RENDER-ART.md](docs/RENDER-ART.md).

## For developers

**Want to change how TerraForge works or looks?** Start with the engine guide,
[docs/engine/README.md](docs/engine/README.md): setting up VS Code so F5 runs
TerraForge in a debugger (or RustRover and Rider, docs/engine/RIDER.md), Rust
explained for people who know C# or Python, and a page for each part of the
engine saying where things are and how to change them.

```
cargo test --workspace     # run the tests
cargo clippy --workspace   # lint
cargo monkey               # the app tester: 5 minutes of random clicks, keys and typing
```

The app tester uses every control in every mode in random orders and stops at
the first crash, cut down to the fewest steps that cause it. How to run it and
how a new feature adds itself: [docs/TESTING.md](docs/TESTING.md).

| Folder | What is in it |
|---|---|
| `apps/terraforge` | The editor app: panels, input, settings, themes |
| `crates/tf_core` | Camera and ray math |
| `crates/tf_terrain` | Heightmap, sculpt and paint brushes, erosion, ramps, paint layers, terrain mesh, hills, import and export |
| `crates/tf_render` | wgpu renderer for the 3D view |
| `crates/tf_anim` | Characters: model import, auto-rig, skin weights, poses, IK, clips, .glb export |
| `crates/tf_engines` | Scene exports for Godot, Unreal and USD |
| `docs/engine/` | The engine guide: reading, changing and debugging the code |
| `docs/DESIGN.md` | Goals, accessibility rules, architecture, roadmap |
| `docs/TERRAIN.md` | Terrain tools, file formats, and the height lookup other tools use |
| `docs/CHARACTERS.md` | Characters: rig format, clips, the .glb file for Unity |
| `docs/ENGINE-EXPORTS.md` | Scene exports for Godot, Unreal and USD: files and axis rules |
| `docs/TESTING.md` | Tests and the app tester: running it, saved crashes, adding a feature |
| `docs/PROJECT-FILES.md` | Scene files, autosave, and how a feature adds itself to saves |
| `docs/MCP.md` | The MCP connector: AI agents reading and building scenes, and adding a tool |
