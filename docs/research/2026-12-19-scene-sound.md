# Research: sound in scenes, weather sound, audio track on the Timeline (issue #46)

Date: 2026-12-19. Repository: /home/claude/terraforge (`main`, one commit,
`bc8eb6a`). All line numbers are from that working tree as found.

## Questions

1. `cpal` and `symphonia`: current versions and licences. What system packages
   does cpal need to build on Linux, Windows and macOS? Can
   `cargo test --workspace` pass on a machine with no sound card if cpal is only
   used inside `apps/terraforge` and only opened at run time?
2. ffmpeg: the exact arguments to add a WAV file as a second input when video
   frames arrive as rawvideo on stdin (as `crates/tf_movie/src/lib.rs` does),
   giving H.264 + AAC MP4 with sound and picture in sync.
3. Godot 4 `AudioStreamPlayer3D`: attenuation models, what `unit_size` and
   `max_distance` do, is a custom distance curve possible; how a `.tscn`
   refers to a `.wav` / `.ogg` stream.
4. Unity: `AudioSource` with `AudioRolloffMode.Custom` and `SetCustomCurve`;
   Timeline `AudioTrack` / `AudioPlayableAsset` made from editor code; which
   audio formats Unity imports (FLAC?).
5. Repo: how the timeline goes to Unity (`crates/tf_timeline/src/unity.rs`,
   `TimelineImporter.cs`); the Rust writer of Unity's `scene.json`
   (`SceneFile.cs`); where the movie render reads the timeline sample per
   frame (`apps/terraforge/src/timeline/render.rs`).
6. Repo: is Ctrl+Shift+M or any Ctrl+Shift+letter used? List free ones.
7. glTF: is `KHR_audio_emitter` ratified, or still a draft?

## How I searched

- Repo: `grep -n` / `sed -n` over the files named in the brief, plus
  `grep -rn "terraforge-scene\|scene.json"`, `grep -rln "slope_follow\|ground_offset"`
  (whole repo), `grep -rn "for Unity" layout.rs`, and for keys
  `grep -rn "Modifiers::COMMAND\|modifiers.command\|key_pressed\|consume_key\|Key::[A-Z]\b"`
  over `apps/terraforge/src`.
- Crates: crates.io JSON API with `curl` (`/api/v1/crates/<name>`,
  `/api/v1/crates/<name>/<version>`, `.../dependencies`); the cpal README on
  docs.rs; alsa-sys `build.rs` on docs.rs. `Cargo.lock` has no cpal or
  symphonia today (`grep -n '^name = "cpal"$' Cargo.lock`: no match).
- Local tools: `pkg-config --exists alsa` → not found; `ls /usr/include/alsa`
  → no such folder; `dpkg -l | grep libasound` → only `libasound2t64`
  1.2.11 (run-time library) and `libasound2-data`, no `-dev`; `ffmpeg -version`
  → `6.1.1-3ubuntu5`.
- ffmpeg: ran the command below for real with a 3 s / 5 s sine WAV and 90
  black 64x48 RGBA frames from `python3`, then `ffprobe` on the result
  (scratch folder `/tmp/ffsync_measure`, outside the repo; see "What I could
  not check").
- Web: Unity docs (docs.unity3d.com redirects to docs.unity.com; I followed
  the redirect the server gave), Unity Timeline package docs 1.8, Godot
  source header on GitHub, a Godot 4.3 docs mirror, OMI and Khronos pages.

## Findings

### 1. cpal and symphonia

| Crate | Latest | Released | Licence | MSRV |
|---|---|---|---|---|
| cpal | **0.18.2** | 2026-08-16 | **Apache-2.0** | 1.85 |
| symphonia | **0.6.1** | 2026-08-13 | **MPL-2.0** | 1.85 |

Source: crates.io API, `curl https://crates.io/api/v1/crates/cpal` and
`.../symphonia` (fields `max_stable_version`, `versions[0].license`,
`rust_version`). Sub-crates symphonia-core, -bundle-mp3, -bundle-flac,
-codec-vorbis, -format-riff, -format-ogg are all 0.6.1, MPL-2.0 (same API).
The workspace asks for Rust 1.95 (`Cargo.toml:9`), so both MSRVs are fine.

**symphonia features (0.6.1)**, from `/api/v1/crates/symphonia/0.6.1`:
- `default` = `opt-simd, all-meta, adpcm, flac, mkv, ogg, pcm, vorbis, wav`.
- So WAV (`wav` + `pcm`), OGG Vorbis (`ogg` + `vorbis`) and FLAC (`flac`) are
  on by default. **MP3 is not**: it needs the `mp3` feature
  (`dep:symphonia-bundle-mp3`).

**cpal system needs**

- cpal 0.18.2 `default` features = `[]` (API, `/api/v1/crates/cpal/0.18.2`).
- Linux: cpal depends, not optionally, on `alsa ^0.11` and `libc` for
  `cfg(any(target_os = "linux", ...))` (API, `.../cpal/0.18.2/dependencies`);
  `alsa 0.11` depends on `alsa-sys ^0.4.0`, which has build-dependency
  `pkg-config ^0.3.7` (API, `.../alsa/0.11.0/dependencies`,
  `.../alsa-sys/0.4.0/dependencies`). cpal's README: "On Linux, building
  cpal requires the ALSA development files: `libasound2-dev` on Debian and
  Ubuntu, `alsa-lib-devel` on Fedora." and "ALSA is needed even when using
  JACK, PipeWire, or PulseAudio." PipeWire / PulseAudio / JACK back ends are
  optional features needing their own `-dev` packages
  (https://docs.rs/crate/cpal/latest, page shows 0.18.2). The README does not
  name `pkg-config`, but alsa-sys's build script finds ALSA with
  `pkg_config::Config::new().statik(false).probe("alsa")`, i.e. **pkg-config
  is needed and ALSA is linked dynamically** (docs.rs alsa-sys build.rs; page
  was alsa-sys **0.6.1**, not the 0.4.x that cpal pulls in — see "could not
  check").
- Windows: default back end WASAPI; ASIO is optional and "Requires ASIO
  drivers and LLVM/Clang"; minimum Windows 8 (cpal README). Dependencies are
  the `windows` / `windows-core 0.62` crates (API). No extra system package
  named for the default build.
- macOS: default back end CoreAudio; minimum "macOS 14.2" (cpal README).
  Dependencies are `coreaudio-rs`, `objc2-*` crates (API). The README names no
  extra package. (That Apple's command-line tools are needed to link the
  frameworks is from memory, not checked.)

**`cargo test --workspace` with no sound card**

- The workspace has `members = ["crates/*", "apps/*"]` and
  `default-members = ["apps/terraforge"]` (`Cargo.toml:3-4`), so even plain
  `cargo test` builds `apps/terraforge`. Any cpal dependency there is
  **compiled for every test run**.
- **Build:** needs `libasound2-dev` + `pkg-config` on Linux. **This machine
  has pkg-config but not the ALSA dev files** (`pkg-config --exists alsa` →
  not found; no `/usr/include/alsa`), so adding cpal would make
  `cargo test --workspace` **fail to build here** until `libasound2-dev` is
  installed. No sound card is needed to build.
- **Run:** ALSA is linked dynamically (above), so the `apps/terraforge` test
  binary needs `libasound.so.2` present to start. This machine has it
  (`libasound2t64 1.2.11`). A sound card is not needed as long as no test
  opens a device. Whether `cpal::default_host()` / device listing on a
  card-less machine returns `None` quietly or prints ALSA errors was not run.
- CI: the only Linux workflow (`.github/workflows/unity-check.yml:32`) runs no
  `cargo` (grep for `cargo` in it: no match); Rust is built only on Windows
  (`.github/workflows/windows-release.yml:16`, `:100`), where WASAPI needs
  nothing extra.

### 2. ffmpeg: WAV as a second input with rawvideo on stdin

Today (`crates/tf_movie/src/lib.rs:146-167`):

```
ffmpeg -hide_banner -loglevel error -y -f rawvideo -pix_fmt rgba -s WxH -r FPS -i -
       -c:v libx264 -preset medium -crf 18 -pix_fmt yuv420p -movflags +faststart OUT.mp4
```

With sound (the input options before `-i -` stay; the WAV goes after it):

```
ffmpeg -hide_banner -loglevel error -y
       -f rawvideo -pix_fmt rgba -s WxH -r FPS -i -
       -i SOUND.wav
       -map 0:v:0 -map 1:a:0
       -c:v libx264 -preset medium -crf 18 -pix_fmt yuv420p
       -c:a aac -b:a 192k
       -shortest
       -movflags +faststart OUT.mp4
```

Measured with ffmpeg 6.1.1 on this machine (90 frames at 30 fps = 3.0 s,
stereo 48 kHz WAV), `ffprobe -show_entries stream=codec_name,start_time,duration`:

| WAV length | `-shortest` | h264 start / dur | aac start / dur | file dur |
|---|---|---|---|---|
| 3.0 s | no | 0.000 / 3.000 (90 frames) | 0.000 / 3.000 | 3.000 |
| 3.0 s | yes | 0.000 / 3.000 | 0.000 / 3.000 | 3.000 |
| 5.0 s | no | 0.000 / 3.000 | 0.000 / **5.000** | **5.000** |
| 5.0 s | yes | 0.000 / 3.000 | 0.000 / 2.986 | 3.000 |

So both streams start at 0 and stay in step when the WAV starts at the first
rendered frame. Without `-shortest` a longer WAV makes the file longer than
the picture. Facts used:
- "As a general rule, options are applied to the next specified file." (so
  `-f rawvideo ... -r` belong to `-i -`, nothing to the WAV);
- `-shortest`: "Finish encoding when the shortest output stream ends.";
- `-map`: "Create one or more streams in the output file.";
- `-ss` before `-i`: "seeks in this input file to position"; `-itsoffset`:
  "The offset is added to the timestamps of the input files."
  (https://ffmpeg.org/ffmpeg.html).

Things in the code that bear on this:
- ffmpeg is spawned in `MovieWriter::create` before any frame
  (`tf_movie/src/lib.rs:146-177`), so the WAV must already exist when the
  render starts (`render.rs:216`).
- A part render starts at `first = round(from * fps)` (`render.rs:193-206`).
  The WAV must then be cut to start at `first / fps`, either when written or
  with `-ss <first/fps>` placed before `-i SOUND.wav` (not measured).
- The end frame is not rendered: N frames = N/fps seconds (`render.rs:194-195`),
  which is why `-shortest` (or a WAV of exactly that length) is needed.
- AVI / PNG sequence formats do not go through ffmpeg (`Format`,
  `tf_movie/src/lib.rs:30-60`); sound for those is out of this answer.

### 3. Godot 4 AudioStreamPlayer3D

- `enum AttenuationModel { ATTENUATION_INVERSE_DISTANCE,
  ATTENUATION_INVERSE_SQUARE_DISTANCE, ATTENUATION_LOGARITHMIC,
  ATTENUATION_DISABLED }`; defaults `unit_size = 10.0`, `max_distance = 0.0`,
  `attenuation_model = ATTENUATION_INVERSE_DISTANCE`. No `Curve` member in the
  class (https://github.com/godotengine/godot/blob/master/scene/3d/audio_stream_player_3d.h).
- Descriptions (Godot 4.3 class reference, read on a mirror,
  https://rokojori.com/en/labs/godot/docs/4.3/audiostreamplayer3d-class):
  - INVERSE_DISTANCE (0): "Attenuation of loudness according to linear distance."
  - INVERSE_SQUARE_DISTANCE (1): "... according to squared distance."
  - LOGARITHMIC (2): "... according to logarithmic distance."
  - DISABLED (3): "No attenuation of loudness according to distance. The sound
    will still be heard positionally, unlike an AudioStreamPlayer."
  - `unit_size`: "The factor for the attenuation effect. Higher values make the
    sound audible over a larger distance."
  - `max_distance`: "The distance past which the sound can no longer be heard
    at all." Only used when above 0.0, and it cuts off linearly, unlike
    `unit_size`.
- **Custom curve:** none built in (no Curve property in the header or the
  reference). The usual way would be `ATTENUATION_DISABLED` plus a script that
  sets `volume_db` from a `Curve` each frame — my inference, not from a doc.
- **`.tscn` reference:** the repo already writes Godot 4 scenes as
  `[gd_scene load_steps=N format=3]`, `[ext_resource type="PackedScene"
  path="meshes/x.glb" id="3_x"]` and `instance=ExtResource("3_x")` /
  `shape = ExtResource("2_shape")`, with no `uid`
  (`crates/tf_engines/src/godot.rs:69-116`). A sound would follow the same
  shape: `[ext_resource type="..." path="sounds/rain.ogg" id="5_rain"]` and
  `stream = ExtResource("5_rain")` on the `AudioStreamPlayer3D` node. **Which
  `type=` string Godot 4 writes for an imported sound (`AudioStream` vs
  `AudioStreamWAV` / `AudioStreamOggVorbis`) I could not read from a primary
  page** (see below). From memory, not checked: an imported `.wav` loads as
  `AudioStreamWAV`, `.ogg` as `AudioStreamOggVorbis`, `.mp3` as
  `AudioStreamMP3`, and the editor writes the plain file path (the `.import`
  side file holds the converted data), not a path into `.godot/imported`.

### 4. Unity

- `AudioRolloffMode` (Unity 6000.7): `Custom` "Use this when you want to use a
  custom rolloff.", `Linear`, `Logarithmic` "Use this mode when you want a
  real-world rolloff."
  (https://docs.unity.com/en-us/engine/6000.7/script-reference/unityengine/audiorolloffmode).
- `public void SetCustomCurve(AudioSourceCurveType type, AnimationCurve curve)`.
  "The curve will be scaled so that it is applied over AudioSource.maxDistance
  from the AudioSource." The curve is rescaled internally to 0..1, so
  `GetCustomCurve` may return a different curve
  (https://docs.unity.com/en-us/engine/6000.6/script-reference/unityengine/audiosource/setcustomcurve).
  The page does not say `rolloffMode` must be `Custom`. Curve types:
  `CustomRolloff`, `ReverbZoneMix`, `SpatialBlend`, `Spread`
  (https://docs.unity.com/en-us/engine/6000.7/script-reference/unityengine/audiosourcecurvetype).
  Practical reading: set `rolloffMode = AudioRolloffMode.Custom`,
  `maxDistance = D`, then `SetCustomCurve(AudioSourceCurveType.CustomRolloff,
  curve)` with time 0..1 meaning 0..D (inferred from the two pages above).
- Timeline (package docs 1.8.13): `AudioTrack` — "A Timeline track that can
  play AudioClips", `[TrackBindingType(typeof(AudioSource))]`,
  `public TimelineClip CreateClip(AudioClip clip)` returns a clip using an
  `AudioPlayableAsset`
  (https://docs.unity3d.com/Packages/com.unity.timeline@1.8/api/UnityEngine.Timeline.AudioTrack.html).
  `AudioPlayableAsset` has `clip`, `loop` ("Use this to loop the audio clip
  when the duration of the timeline clip exceeds that of the audio clip."),
  `duration` (length to play once)
  (https://docs.unity3d.com/Packages/com.unity.timeline@1.8/api/UnityEngine.Timeline.AudioPlayableAsset.html).
  From editor code that fits the importer's pattern:
  `ctx.timeline.CreateTrack<AudioTrack>(null, name)` (as for `AnimationTrack`,
  `TimelineImporter.cs:182`), `track.CreateClip(audioClip)` then set
  `tc.start`, `tc.duration`, `tc.clipIn` (as `TimelineImporter.cs:258-262`),
  and `ctx.director.SetGenericBinding(track, audioSource)` (as
  `TimelineImporter.cs:185`). An AudioTrack may also be left unbound (from
  memory, not checked).
- Versions in the repo: the package asks for `com.unity.timeline 1.7.6`
  (`unity/com.terraforge.companion/package.json`), the test project uses
  `1.8.6` (`unity/TestProject/Packages/manifest.json:5`) on Unity
  `6000.3.31f1` (`unity/TestProject/ProjectSettings/ProjectVersion.txt:1`).
  The pages read were 1.8.13; `AudioTrack.CreateClip` and `AudioPlayableAsset`
  also exist on the 1.7 docs (search results list both), not read.
- Formats Unity imports (Unity 6000.3 manual): `.mp3`, `.aiff/.aif`, `.wav`,
  `.ogg`, **`.flac`**, plus tracker modules `.mod .xm .it .s3m`
  (https://docs.unity.com/en-us/engine/6000.3/manual/audio/files/compatibility.md).
  The 2022.3 manual's table also lists FLAC, though its one-line summary
  leaves it out (https://docs.unity3d.com/2022.3/Documentation/Manual/AudioFiles.html).

### 5. Repo: timeline to Unity, scene.json, per-frame sample

**Timeline to Unity**
- Rust: `tf_timeline::unity::to_json` (`crates/tf_timeline/src/unity.rs:122-197`)
  builds `{format "terraforge-timeline", version 1, name, length, fps,
  cameras, shots, objects, characters, settings}` (`unity.rs:184-196`;
  `FORMAT`/`VERSION` at `unity.rs:17-18`). It walks `seq.tracks` with an
  exhaustive `match &track.kind` (`unity.rs:127-171`) — a new `TrackKind`
  variant (`crates/tf_timeline/src/sequence.rs:77`) must get an arm here
  (Pose tracks are skipped, `unity.rs:169-170`).
- Called from `export_timeline` in `apps/terraforge/src/timeline/render.rs:383-429`;
  written to `exports/timeline_<shot>/timeline.json` (`render.rs:417-428`)
  together with the character `.glb`.
- C#: `TimelineFile.Parse` (`unity/com.terraforge.companion/Editor/TimelineFile.cs`)
  **refuses any version other than 1** (`TimelineFile.cs:98-99`,
  `SupportedVersion = 1` at `:16`); it reads keys by name (`:113`, `:130`).
- `TimelineImporter.Plan` reads it and lists what will be made / skipped
  (`TimelineImporter.cs:38-96`); `Import` makes a `TimelineAsset` `.playable`
  under the generated folder, a `PlayableDirector` on a root object, then
  `MakeCameras`, `MakeShots`, `MakeCharacters`, `MakeObjectTracks`,
  `MakeWeather` (`TimelineImporter.cs:101-140`). Tracks are made with
  `ctx.timeline.CreateTrack<...>` and bound with `SetGenericBinding`
  (`:182-185`, `:200-209`, `:246-278`, `:363-366`, `:398`).

**Unity's scene.json: no Rust writer found.**
- `SceneFile.cs` describes `{format "terraforge-scene", version 1, name,
  weather, water, terrain{width, depth, spacing, heights, layers, ground_color},
  assets[], objects[]{id, asset, x, z, ground_offset, yaw, scale, slope_follow},
  plants{...}}` (`Runtime/Scene/SceneFile.cs:11-128`); comment says it follows
  "export-notes.md, section 13" (`:8`), but no `export-notes.md` exists in the
  repo (`find . -name export-notes.md`: none).
- `grep -rln "slope_follow\|ground_offset"` over the whole repo finds only
  Unity C# files, the sample `Samples~/TestScene/scene.json`, and
  `unity/tools/make_test_scene.py` (writes it at `:107-108`, `"format":
  "terraforge-scene"` at `:73`). No `.rs` file.
- The only Rust use of `"terraforge-scene"` is `apps/terraforge/src/export_scene.rs:25`,
  which is the glTF scene export: it goes into the `.glb`'s
  `scene.extras.terraforge` (`export_scene.rs:497-513`), a different shape
  (`axes`, `terrain.size_x`, `weather`, `timeline`), not `scene.json`.
- The app's Unity exports are separate files (`layout.rs:426-598`: terrain,
  `water.json`, `weather.json`, `look.json`, placed objects, `plants.json`,
  character, models, timeline, effect). In Unity, `SceneBundle.ReadScene`
  reads `scene.json` with `JsonUtility.FromJson<SceneFile>`
  (`SceneFile.cs:187-199`) and refuses only `version > 1` (`:195`); Unity's
  "Save back to TerraForge" rewrites it (`Editor/SaveBack.cs:150-164`).

**Per-frame timeline sample in the movie render**
- `render_step` loops frames within a time budget (`render.rs:280-324`) and
  calls `render_movie_frame` (`render.rs:326-381`).
- `let t = self.tl.seq.frame_time(frame);` (`render.rs:335`), where
  `frame_time = frame / fps` (`crates/tf_timeline/src/sequence.rs:344-346`).
- `self.show_timeline_at(t)` (`render.rs:336`; `timeline/mod.rs:318`) poses
  the character from `timeline_sample(t)`.
- `self.timeline_sample(t).shot` picks the camera (`render.rs:365-368`);
  `timeline_sample` is `seq.sample(time, ...)` (`timeline/mod.rs:307-315`),
  returning `Sample { shot, cameras, places, clips, settings, poses }`
  (`sequence.rs:203-213`).
- `self.weather_at(t)` (`render.rs:369`) samples it again for `settings`
  (`timeline/mod.rs:364-372`).
- The frame is written with `add_frame` (`render.rs:375-380`); the writer is
  finished in `stop_render` (`render.rs:242-276`).

### 6. Ctrl+Shift+letter shortcuts

How egui matches keys (checked on egui docs pages that were **0.36.2 / 0.37.0**;
the app uses egui **0.38.1**, `Cargo.lock:782-783`):
- `consume_key` / `consume_shortcut` use `Modifiers::matches_logically`
  (input_state/mod.rs, lines 712-762 on the 0.37.0 page): "Checks that the
  ctrl/cmd matches, and that the shift/alt of the argument is a subset of the
  pressed key". So a **Ctrl+X handler also fires on Ctrl+Shift+X** unless a
  Ctrl+Shift+X handler consumes it first; a plain-key handler
  (`Modifiers::NONE`) does **not** fire on Ctrl+Shift.
- `key_pressed(k)` ignores modifiers entirely.
- egui-winit makes Copy/Cut/Paste events only for `command_only()` + C/X/V
  (egui-winit 0.37.0 lib.rs 1538-1554), so Ctrl+Shift+C/X/V are not
  copy/cut/paste.

Sources: https://docs.rs/egui/latest/egui/struct.Modifiers.html,
https://docs.rs/egui/latest/src/egui/input_state/mod.rs.html,
https://docs.rs/egui-winit/latest/src/egui_winit/lib.rs.html.

Used Ctrl+Shift letters:

| Letter | How | Where |
|---|---|---|
| Z | Ctrl+Shift+Z redo (explicit) | `app.rs:900-906`; `help/keys.rs:62` |
| S | Ctrl+Shift+S save as (explicit) | `app.rs:915-921`; `help/keys.rs:67` |
| A | Ctrl+Shift+A pick none, clip editor (explicit) | `characters/clip_edit.rs:343`, `:363` |
| V | Ctrl+Shift+V = `Paste(true)`, clip editor (explicit) | `clip_edit.rs:351-356` |
| Y, O, N | Ctrl+Y / Ctrl+O / Ctrl+N via `consume_shortcut`, so Ctrl+Shift also fires (every mode) | `app.rs:899`, `:917-918` |
| F | `key_pressed(Key::F)` ignores modifiers (every mode: frame) | `app.rs:1040` |
| K | `pressed(Key::K)` ignores modifiers (Animate: key camera) | `app.rs:1076`, `:1116` |
| B, R, J, I, L, T, E | Ctrl+letter via `consume_shortcut` (Model mode only) | `modeling/keys.rs:97-103` |
| D | Ctrl+D duplicate via `consume_key` (Characters clip editor) | `clip_edit.rs:365`, `:394` |

**Ctrl+Shift+M: not used** anywhere. `M` is bound only as a plain key in
Model mode (`modeling/keys.rs:123`, `consume_key(Modifiers::NONE, ...)`,
`:127`), which Ctrl+Shift does not trigger.

**Free Ctrl+Shift letters:** C, G, H, **M**, P, Q, U, W, X.
Notes on these: Ctrl+Q is listed as "Quit TerraForge" (`help/keys.rs:70`) but
no handler for it was found in `apps/terraforge/src`
(`grep -rn "Key::Q"`: only tool keys); W/Q (with A, S, D, E) are read with
`key_down` while flying with the right mouse held (`viewport.rs:223-225`), so
a Ctrl+Shift+W pressed while flying would also move the camera. Operating
system / desktop shortcuts were not checked. The other agent's graph editor
work may add keys (`graph_view.rs` today reads only Delete/Backspace, `:476`).

### 7. glTF KHR_audio_emitter

- **Not ratified; still a draft**, as far as I could see:
  - OMI's spec page: "Status: Draft", "Written against the glTF 2.0 spec"
    (https://omigroup.github.io/gltf-extensions/KHR_audio_emitter).
  - Khronos PR #2137 "KHR_audio_emitter": thread shows draft changes
    ("`playing` was changed back to `autoPlay` in the latest draft of the
    spec") and a question whether it is superseded; no comment says ratified
    (https://github.com/KhronosGroup/glTF/pull/2137).
  - PR #2632 "KHR_audio_graph" calls itself "layer 2" and says it "depends on
    #2137 as-is" (https://github.com/KhronosGroup/glTF/pull/2632), i.e. #2137
    was still the open base when that was written.
  - Khronos's 16 July 2026 press release on ratification work names
    KHR_interactivity and node selectability/hoverability/visibility, not
    audio (https://www.khronos.org/news/press/gltf-interactivity-extension-submitted-for-ratification).

## What I could not check, and why

- **PR #2137 open/merged state and dates**: the GitHub page text did not
  include them; `api.github.com` and `gh` are refused for that repository in
  this session; github.com's `extensions/` README was refused
  (robots_disallowed). So "draft" rests on the OMI page and PR threads, not
  on the Khronos extension list.
- **Godot docs**: docs.godotengine.org pages came back as sidebar only
  through the fetch tool, and curl to that host was refused by the proxy
  (HTTP 403). sources.debian.org showed a bot check, so I stopped there. The
  attenuation text came from a third-party mirror of the 4.3 reference plus
  the header on GitHub. The `.tscn` `type=` string for audio is unchecked.
- **alsa-sys 0.4.x build script**: read 0.6.1 only; cpal 0.18.2 pulls alsa
  0.11 → alsa-sys ^0.4.0. Dynamic linking via pkg-config is assumed the same.
- **cpal on a card-less machine**: not built or run (no ALSA dev files here,
  and I install nothing).
- egui 0.38.1 key matching: read on 0.36.2 / 0.37.0 docs pages; patch
  differences not checked.
- ffmpeg `-ss` before the WAV for part renders: not measured.
- The ffmpeg test left a scratch folder `/tmp/ffsync_measure` (two WAVs and
  one MP4, outside the repo); deleting it was blocked by a guard here.

## Open questions

A. Linux build dependency: (a) add cpal to `apps/terraforge` and document
   `libasound2-dev` + `pkg-config` as needed to build on Linux —
   **suggested**, since Rust CI is Windows-only; (b) put cpal behind a cargo
   feature that is off for tests; (c) keep live playback out and only write
   WAVs for the movie and exports.

B. MP3 input: (a) enable symphonia `mp3` feature too — **suggested**, Unity
   and Godot both import MP3; (b) WAV / OGG / FLAC only (symphonia defaults).

C. Timeline file for Unity: (a) add an optional `"audio"` key at version 1,
   which the current importer ignores — **suggested**, because
   `TimelineFile.cs:98` rejects any other version; (b) bump to version 2 and
   ship a new package at the same time.

D. Shortcut: (a) Ctrl+Shift+M — **suggested**, free in every mode;
   (b) another free letter from C, G, H, P, U, X.

E. Distance falloff to engines: (a) export a curve and use Unity
   `AudioRolloffMode.Custom` + `SetCustomCurve`, and for Godot the nearest
   built-in model with `unit_size` / `max_distance` — **suggested**;
   (b) limit TerraForge to the models both engines have (linear / inverse /
   log) so no curve is needed.

## Sources

- Files and lines as cited above, under /home/claude/terraforge.
- https://crates.io/api/v1/crates/cpal, https://crates.io/api/v1/crates/symphonia,
  https://crates.io/api/v1/crates/symphonia/0.6.1,
  https://crates.io/api/v1/crates/cpal/0.18.2,
  https://crates.io/api/v1/crates/cpal/0.18.2/dependencies,
  https://crates.io/api/v1/crates/alsa/0.11.0/dependencies,
  https://crates.io/api/v1/crates/alsa-sys/0.4.0/dependencies
- https://docs.rs/crate/cpal/latest (cpal 0.18.2 README)
- https://docs.rs/crate/alsa-sys/latest/source/build.rs (alsa-sys 0.6.1)
- https://ffmpeg.org/ffmpeg.html
- https://github.com/godotengine/godot/blob/master/scene/3d/audio_stream_player_3d.h
- https://rokojori.com/en/labs/godot/docs/4.3/audiostreamplayer3d-class (mirror)
- https://docs.unity.com/en-us/engine/6000.7/script-reference/unityengine/audiorolloffmode
- https://docs.unity.com/en-us/engine/6000.6/script-reference/unityengine/audiosource/setcustomcurve
- https://docs.unity.com/en-us/engine/6000.7/script-reference/unityengine/audiosourcecurvetype
- https://docs.unity3d.com/Packages/com.unity.timeline@1.8/api/UnityEngine.Timeline.AudioTrack.html
- https://docs.unity3d.com/Packages/com.unity.timeline@1.8/api/UnityEngine.Timeline.AudioPlayableAsset.html
- https://docs.unity.com/en-us/engine/6000.3/manual/audio/files/compatibility.md
- https://docs.unity3d.com/2022.3/Documentation/Manual/AudioFiles.html
- https://docs.rs/egui/latest/egui/struct.Modifiers.html (page was 0.36.2)
- https://docs.rs/egui/latest/src/egui/input_state/mod.rs.html (page was 0.37.0)
- https://docs.rs/egui-winit/latest/src/egui_winit/lib.rs.html (page was 0.37.0)
- https://omigroup.github.io/gltf-extensions/KHR_audio_emitter
- https://github.com/KhronosGroup/glTF/pull/2137
- https://github.com/KhronosGroup/glTF/pull/2632
- https://www.khronos.org/news/press/gltf-interactivity-extension-submitted-for-ratification
