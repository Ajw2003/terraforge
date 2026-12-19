# Design: sound in scenes and a sound maker
Date: 2026-12-19. Mode: standard. Size: full. Issues #46 and #47. Approved by the owner on 2026-12-19 ("Yes, keep building" in the main channel), with the picks below.

## 1 Intent
TerraForge has no sound at all, so test scenes, cut-scenes and trailers come out silent, and small games need dozens of short sounds that are slow to record or buy. This adds both halves:
- **Sound in scenes (#46):** sounds you place in the world, background sound that follows the weather, water and time of day, and a Sound track on the Timeline that ends up in MP4 movies and in the Unity, Godot and glTF exports.
- **Sound maker (#47):** make short game sounds (jump, pickup, hit, click, splash, explosion, power-up) from presets and plain-word sliders, in the spirit of sfxr, hear them live, and save them as WAV in the Library, ready to use on a placed sound or the Timeline. No game logic.

Success: open a rainy scene by a river and hear rain, wind and water that change as the camera and the weather move; make a "splash" in the sound maker, put it on a placed sound by the lake and on the Timeline, render an MP4 and hear it; export to Unity and Godot and find every sound in the same place.

## 2 Goals, non-goals, anti-goals
Goals (the "Done when" lists of #46 and #47):
- A new crate, `tf_sound`, with no window, UI or sound-card code: reading sound files, mixing, 3D fade with distance, weather sound, the sound maker's synthesis, and writing WAV. Tested headless.
- Placed sounds: add, move, preview, rename and delete; one undo step each.
- Weather sound that follows `WeatherState` and the lakes and rivers.
- A Sound track on the Timeline; MP4 movies carry the sound.
- Unity and Godot exports place every sound; the whole-scene glTF lists them in extras.
- Settings: Master volume and Sound in the editor. Reduce motion keeps working (5.10).
- Sound maker: seven presets, plain-word sliders with live preview, Randomise and Vary (each one undo step), Save as WAV into the Library, and made sounds usable on placed sounds and Timeline strips.
- Two guides: "Add sound to a scene" and "Make a sound", every step undoable.
- docs/SOUND.md, CHANGELOG.md, the Glossary and docs/DESIGN.md updated.

Non-goals (this round):
- Any game logic: sounds don't react to play, collisions or scripts.
- Echo and room sound (reverb), Doppler, surround, head-tracked 3D (HRTF).
- Sound in the Unreal and USD exports.
- Hearing sound while scrubbing the Timeline.
- Thunder (lightning is left out on purpose, docs/DESIGN.md:202).
- Music making or editing recorded files (cutting, effects); the maker makes short sounds from scratch.

Anti-goals (worse even if it works):
- Sound that starts suddenly or loudly. Everything fades in, and the maker's preview is capped.
- Any pop-up, or anything that steals focus, when a file can't be read; it goes to Notices.
- A movie whose sound drifts out of time with its pictures.
- A scene file that only opens on the computer that made it (sound files go inside it, as models do).
- Tests that need a sound card.

## 3 Constraints
Full research with sources: docs/research/2026-12-19-scene-sound.md.
- Code rule: only apps/terraforge knows about windows and UI; new logic goes in a `tf_*` crate that tests headless (docs/DESIGN.md section 4).
- `WeatherState` gives rain, snow, wind speed, gusts, daylight and the clock each frame (crates/tf_weather/src/state.rs:30-67). With Reduce motion on, the weather clock stops (docs/DESIGN.md section 9). Reduce motion is on by default (apps/terraforge/src/settings.rs:150).
- Timeline tracks are a saved serde enum, `TrackKind` (crates/tf_timeline/src/sequence.rs:77), saved in the scene's `timeline` section (apps/terraforge/src/project/sections.rs:137). A new variant is additive; an older TerraForge opens such a timeline as a new one.
- Unity reads the timeline through `tf_timeline::unity::to_json` (unity.rs:127-171); Unity's TimelineFile.cs:98 refuses any version but 1, so sound goes in as an optional extra key.
- Unity exports are one file per part from the File menu (apps/terraforge/src/layout.rs:426-554, e.g. "Export weather for Unity (weather.json)"); no Rust code writes Unity's scene.json. Unity has a weather component (unity/com.terraforge.companion/Runtime/Weather/TerraForgeWeather.cs). Unity reads WAV, OGG, MP3 and FLAC; `AudioRolloffMode.Custom` takes our own fade curve; Timeline `AudioTrack` clips can be made from editor code.
- Godot 4's `AudioStreamPlayer3D` has four fixed fade models (no custom curve), `unit_size` and a hard `max_distance` cut. Its scene file refers to sound files with ext_resource lines, as godot.rs:69-116 does for meshes.
- MP4 goes through ffmpeg fed raw frames on stdin (crates/tf_movie/src/lib.rs:108-180). A WAV as second input with `-map 0:v:0 -map 1:a:0 -c:a aac -b:a 192k -shortest` keeps sound and picture in sync (tested with ffmpeg 6.1.1). The WAV must exist before the render starts and begin at the first rendered frame.
- Model mode is the one place to adjust the scene, with one shared set of handles (docs/DESIGN.md:181; apps/terraforge/src/things.rs:1-10, `Thing` at :32).
- Nine fixed mode tabs (apps/terraforge/src/layout.rs:28-40); each mode declares its regions in `Mode::panels` (mode_panels.rs:68-). Materials and Effects already show their own work in the Viewport region (docs/UI-RULES.md).
- Imported model files are copied into the scene file (docs/PROJECT-FILES.md:64); the Library keeps models in order in `models/library.json` (library_ui.rs:1-29).
- Libraries: `cpal` 0.18 (Apache-2.0) for the sound card; `symphonia` 0.6 (MPL-2.0) for reading files, with its `mp3` feature for MP3. On Linux cpal needs `libasound2-dev` and `pkg-config` to build. Windows and macOS need nothing extra. CI builds Rust only on Windows.
- Ctrl+Shift+M is free (apps/terraforge/src/help/keys.rs).
- `KHR_audio_emitter` (glTF sound) is still a draft, not ratified.
- Work running now elsewhere: game logic and the graph editor (crates/tf_graph, graph_view.rs, Play mode), #49 biome rules, #56 Mac and Linux builds. This work stays out of tf_graph, graph_view.rs and Play mode.

## 4 Approaches
The big choice is where the weather sounds come from.

A. Made by TerraForge from numbers (procedural). Rain, wind, water, birds and night insects are built from shaped noise and simple tones in `tf_sound`, with the same building blocks the sound maker uses. Gains: nothing to download or license, tiny, the same every time (so tests and movies repeat exactly), and it follows the weather properly (heavier rain is a different sound, not just louder). Costs: less rich than recordings; birds and insects sound simple. Each layer can be swapped for your own file.
B. Ship free (CC0) recordings. Gains: the most natural sound. Costs: several MB in the app and repo, licence checks, loops that repeat audibly, and only louder or quieter as weather changes.
C. No built-in weather sound: you pick a file per layer. Gains: least code. Costs: a new scene is silent until you go and find files.

Recommended: A, because it works with nothing to install, follows the weather, keeps tests and movies repeatable, shares its parts with the sound maker, and still takes your own recordings.

Sound card and files: `cpal` in a small app module, with all decoding and mixing in `tf_sound` using `symphonia`. `rodio` and `kira` were set aside: they bring their own mixer and distance rules, which the exports would then have to copy.

## 5 Decided
5.1 Approach A, with "Use your own file" per weather layer. (Manager's pick, waiting for the owner's yes)

5.2 The `tf_sound` crate (Manager's call):
- `SoundData`: a decoded sound, stereo f32 at 48 kHz. Read with symphonia (WAV, OGG Vorbis, MP3, FLAC), resampled to 48 kHz when needed. A file that can't be read gives a plain error for Notices.
- `Falloff { near, far }` in metres: full volume within `near`, then a smooth fade `(1 - t)^2` to silence at `far`. One curve everywhere.
- Stereo placement: equal-power pan from where the sound is relative to the listener's right. No Doppler, no reverb.
- `Mixer`: sums any number of voices (placed sounds, weather layers, Timeline strips, the maker's preview) with per-voice volume and fades, then master volume, then a soft limiter so peaks stay under 1.0.
- `Ambience`: five layers (Rain, Wind, Water, Day birds, Night insects), each a procedural loop that joins without a click. `levels(&WeatherState, water_nearness)` gives each layer's loudness: Rain follows rain (snow makes it near-silent); Wind follows wind speed and gusts; Water follows how near the listener is to a river (loudest) or a lake shore; Day birds follow daylight and quiet in rain and strong wind; Night insects follow darkness and quiet in snow. Levels glide over about 1 second.
- `maker`: the sound maker's synthesis (5.8), pure functions from settings to `SoundData`.
- `wav`: write 16-bit 48 kHz stereo (or mono for maker sounds) WAV; `render(...)` mixes a stretch of time offline, sample-exact.
- Nothing in the crate opens a sound card.

5.3 Hearing it in the editor (Manager's call): `apps/terraforge/src/sound_out.rs` opens the default output with cpal. The listener is the editor camera, or the shot camera while the Timeline plays. No sound card: the app carries on silently and Notices says so once. Linux builds need `libasound2-dev` and `pkg-config`; the README's build steps say so, and the #56 work is told.

5.4 Placed sounds (Manager's call):
- Added in Model mode with "Add a sound" (a file, or a sound from the Library); listed in In the scene as "Sound: <name>" with a small speaker marker in the view; moved with the shared move handles (a new `Thing::Sound(id)`; turning and resizing don't apply).
- Inspector rows: Name, Sound (file or Library sound), Volume (0 to 100 %), Full volume within (m), Silent beyond (m), Loop (on: plays all the time; off: plays once when triggered), Play and Stop to preview, and rings showing near and far while the sound is picked.
- One undo step each for add, move (a whole drag), each setting change and delete, with plain History lines ("Placed the sound Campfire").
- One-shot sounds play in the editor only from Preview or the Timeline.

5.5 Weather sound (Manager's call): Sky and Weather mode's Inspector gets a "Sound" section (Kind World), summary like "Rain loud, wind soft, water off". Inside: Weather sound on or off, a volume per layer, and per layer "Made by TerraForge" or "Use your own file". Saved and undoable. The Timeline's Scene track already keys the weather, so weather sound follows it in playback and movies.

5.6 Timeline Sound track (Manager's call):
- `TrackKind::Sound { strips: Vec<SoundStrip> }`. A `SoundStrip` has the sound (file or Library sound), start, length, trim, volume, fade in, fade out, loop, and "Plays from": Everywhere (music, voice) or a placed sound's spot (heard with distance from the shot camera).
- "Add track > Sound", then "Add a sound at the play head". Strips drag and trim like clip strips and show a loudness outline worked out once.
- Playback plays strips with the play head; scrubbing is silent.
- Unity: `to_json` adds an optional `"audio"` key (version stays 1); TimelineImporter.cs makes Audio Tracks with Audio clips bound to an AudioSource.

5.7 Movies (Manager's call): before the first frame, the render range is mixed offline into a WAV starting at the first rendered frame (placed sounds, weather sound from the timeline's weather, strips, heard from the shot camera). MP4: ffmpeg takes it as a second input (AAC, `-shortest`). AVI and image sequences: the WAV is written beside them with the same name. An "Include sound" tick in the render section, on by default.

5.8 Sound maker (Manager's call):
- Where: a tenth mode tab, **Sound**, after Effects (Manager's pick; the owner can change it). Its Viewport region shows the made sound's shape (a still loudness outline) with a big Play button; the Inspector holds the presets and sliders; the Library region lists saved sounds. Tool shelf, Scene list, Guide and Timeline are left out (`Mode::panels`).
- Presets at the top: Jump, Pickup, Hit, Click, Splash, Explosion, Power-up. Choosing one replaces the settings (one undo step).
- Sliders in plain words, each with its unit and a hover note, in sections: Sound (Tone: Beep, Buzz, Smooth, Noise; Pitch in Hz; Pitch slide; Wobble), Timing (Start, Hold, Fade out, in seconds; Punch), Colour (Brightness, Thinness, Crunch), Repeat (Repeat speed, Arpeggio: pitch jump and when). Simple shows the first two sections; Full shows all.
- Live preview: any slider change plays the sound again once the slider is let go, at no more than the master volume and with a 5 ms fade at each end so it never clicks; "Play on change" can be turned off.
- Randomise (makes a new sound within the chosen preset's kind) and Vary (nudges every slider a little), each one undo step with the seed kept so it comes back exactly.
- Save to Library: writes `sounds/<name>.wav` (mono, 16-bit, 48 kHz) plus `sounds/<name>.tfsound.json` holding the settings, so a saved sound can be opened and changed again. The list in the Library region shows, plays, renames and deletes saved sounds (delete is undoable until the app closes).
- Saving and using: a Library sound can be picked on a placed sound (5.4) or a Timeline strip (5.6), or dragged onto the Timeline's Sound track.
- The sound being made is saved in the scene (so an unfinished sound isn't lost) and the maker's undo steps share the one undo list.

5.9 Exports (Manager's call):
- Sound files used by the scene are copied next to the export. Weather layers are written as seamless WAV loops.
- Unity: File > "Export sound for Unity (sound.json)" writes `sound.json` (sounds: file, position, volume, near, far, loop; ambience: layers, files, volumes) and a `sounds/` folder. The Unity window gets a Sound page that imports it: one GameObject with an AudioSource per sound (Custom rolloff curve sampled from our fade), and a new runtime component `TerraForgeWeatherSound` that reads `TerraForgeWeather` each frame and sets layer volumes with the same rules as the app. SceneFile.cs gets an optional `sound` path, like `water`, so a full bundle brings sound in too.
- Godot: the Godot export adds an `AudioStreamPlayer3D` per sound under a "Sounds" node (inverse-square fade, unit size from near, max distance = far; close to ours, not identical, and docs/SOUND.md says so), plus a plain `AudioStreamPlayer` per weather layer at the scene's current weather volume.
- Whole-scene glTF: an empty node per sound with its settings in `extras` (`terraforgeSound`), since the glTF sound extension is still a draft.

5.10 Settings (Manager's call): a "Sound" group with Master volume (0 to 100 %, default 70 %) and Sound in the editor (on or off, on by default; Manager's pick). Sound in the editor fades in over 1 second, never all at once. Reduce motion stops the speaker markers from pulsing and any moving outline, but doesn't silence sound, since sound isn't motion. Ctrl+Shift+M turns Sound in the editor on and off (row in help/keys.rs).

5.11 Saving (Manager's call): a new scene-file section `sound`: placed sounds, weather-sound settings and the maker's current sound (`sound/sound.json`), and every sound file the scene uses stored inside the scene file (`sound/files/<name>`), written back to `sounds/` if missing, as models are. Timeline strips are saved in the existing `timeline` section and refer to sounds by the same names. `project/tests.rs` checks it all comes back.

5.12 Help (Manager's call): guides "Add sound to a scene" (add a sound, move it, set how far it reaches, turn on weather sound, add a sound to the Timeline) and "Make a sound" (pick a preset, change two sliders, Vary, save to Library, put it on a placed sound). Glossary: Sound source, One-shot, Loop, Fade with distance, Weather sound, Master volume, Sound track, Sound maker, Preset, Pitch slide, Arpeggio.

5.13 Done tests, all headless (Manager's call): reading WAV and OGG made in the test; falloff at near, middle and far; pan keeps loudness steady; mixer sums and the limiter keeps peaks under 1.0; each weather layer silent when its weather is absent; procedural loops join without a click; offline render gives the same bytes twice; strip trim, fade and loop timing; each maker preset makes a sound of the expected length that isn't silent and never clips; the same settings and seed make the same bytes; Randomise and Vary stay inside each slider's range; a saved maker sound reopens with the same settings; scene file round trip; Godot text has an AudioStreamPlayer3D per sound; sound.json has every sound; glTF extras present; an MP4 has a sound stream (skipped without ffmpeg); the Unity C# compiles in the existing Unity check. Hearing it on a real sound card can't be checked here and will be reported as not checked.

5.14 One pull request that closes #46 and #47, built in steps with a commit each (sound crate, placed sounds, weather sound, Timeline and movies, sound maker, exports, help and docs). (Manager's call)

## 6 Left to the builder
- Names of types and functions; how voices pass between the UI thread and the cpal callback.
- The exact recipes for the five weather layers and the seven presets, within 5.2 and 5.8.
- The resampler, as long as it is not plain nearest-sample.
- The look of the speaker marker and the loudness outline, within docs/UI-RULES.md.

Known gaps this round: Unreal and USD exports have no sound; one-shot placed sounds don't play by themselves in the editor; Godot weather sound doesn't change with weather.

## 7 Builder check
Not run as a separate review (the owner turned the review plugin off). Two choices are the owner's and are asked with this design: whether the sound maker gets its own tenth mode tab named Sound (Manager's pick) or lives inside Effects mode, and whether Sound in the editor starts on (Manager's pick, at 70 % and fading in) or off.
