# Sound

**In short:** placed sounds that fade with distance, weather sound that
follows rain, wind, water and the time of day, a Sound track on the
Timeline that goes into MP4 movies, and a sound maker for short game
sounds. Every sound goes to Unity and Godot with its place. Design:
docs/design/2026-12-19-scene-sound-design.md.

## Where things are

| Job | Where |
|---|---|
| Place a sound | Model mode, Inspector: **Add a sound...** or **Add a Library sound**. It lands in front of the camera and is picked. |
| Move it | Model mode, Move tool (W). Sounds only move; they don't turn or resize. |
| Volume and reach | Model mode, Inspector with the sound picked: Volume, **Full volume within**, **Silent beyond**, Loop. The two rings in the 3D view show the distances. |
| Weather sound | Sky and Weather mode, the **Sound** section. |
| Sound on the Timeline | Animate mode, Inspector: add a **Sound** track, then add a sound at the play head. |
| Make a sound | **Sound** mode (the tenth tab). |
| Turn sound off, master volume | Settings > Sound. Ctrl+Shift+M turns sound in the editor on and off. |

Guides: Help > Guides > **Add sound to a scene** and **Make a sound**.

## Placed sounds

A placed sound plays a file (WAV, OGG, MP3 or FLAC). With **Loop** on it
plays all the time; with Loop off it plays only when the Timeline starts it
(a Sound strip set to play from it) or when you press Play.

Distance: full volume within *near*, then a smooth fade, `(1 - t)²`, to
silence at *far* (`tf_sound::Falloff`). Left and right follow where the
sound is from the camera, with equal-power placement, so turning never
makes a sound louder or quieter. There is no echo (reverb) or Doppler.

## Weather sound

Five layers, each a loop TerraForge makes from numbers, so nothing needs
downloading and a scene always sounds the same (`tf_sound::ambience`):

| Layer | Loud when |
|---|---|
| Rain | It rains. Snow makes it quiet. |
| Wind | The wind is strong; gusts make it swell. |
| Water | The camera is near a river (loudest) or a lake. Heard up to 60 m away. |
| Day birds | It is day. They go quiet in rain and strong wind. |
| Night insects | It is night. They go quiet in snow and rain. |

Each layer has a volume and can use your own file instead ("Use your own
file..."); it still follows the weather. Loudness glides over about a second,
so nothing jumps. The weather keyed on the Timeline's Weather track drives
weather sound in Animate mode and in movies too. There is no thunder:
lightning is left out on purpose.

## The Timeline's Sound track

A Sound strip has its sound, where it starts, how long it lasts, a trim
(where in the sound it begins), volume, fade in, fade out, loop, and
**Plays from**: Everywhere (music, voice) or a placed sound's spot (heard
with distance from the shot camera). Strips are dragged and trimmed like
clip strips and show a still outline of the sound's loudness. Sound plays
with the play head in Animate mode; scrubbing is silent.

## Movies

Before the first frame, the whole render range is mixed offline into a WAV
that starts at the first rendered frame: looping placed sounds, weather
sound from the Timeline's weather and the Sound strips, heard from the shot
camera. MP4 takes it as a second input to ffmpeg (AAC, `-shortest`), so
sound and pictures share one clock. AVI and image sequences get the WAV
beside them with the same name. **Include sound** is in the render section,
on by default. The mix uses the same mixer as the editor, and the same scene
always gives the same sound.

## The sound maker (Sound mode)

Short game sounds in the spirit of sfxr (`tf_sound::maker`):

- Seven presets: Jump, Pickup, Hit, Click, Splash, Explosion, Power-up.
- Sliders in plain words with units: Tone (Beep, Buzz, Smooth, Noise),
  Pitch, Pitch slide, Wobble, Start, Hold, Fade out, Punch, and in Full
  detail Brightness, Thinness, Crunch, Repeat speed, Pitch jump and Jump at.
- **Play when a slider is let go** plays each change once, at the master
  volume, with a 5 ms fade at each end so it never clicks.
- **Randomise** makes a new sound of the last preset's kind; **Vary** nudges
  every slider a little. Each is one undo step and keeps its seed, so undo
  and redo bring back exactly the same sound.
- **Save to Library** writes `sounds/<name>.wav` (mono, 16-bit, 48 kHz) and
  `sounds/<name>.wav.tfsound.json` with the settings, so **Open** in the
  Library list brings it back to change. Saving over a sound moves the old
  file to `sounds/replaced/` first.

The sound being made is saved in the scene, so an unfinished sound is not
lost.

## Saving

The scene file's `sound` section holds `sound/sound.json` (placed sounds,
weather sound settings, the sound maker's sound) and `sound/files/<name>`,
every sound file a placed sound, weather layer or Sound strip uses. A scene
opens with its sounds on any computer. Files nothing uses are left out.

## Exports

| Export | Sound |
|---|---|
| Godot (File > Export scene for Godot) | An `AudioStreamPlayer3D` per placed sound under a **Sounds** node (inverse-square fade from `unit_size` = near, cut off at `max_distance` = far: close to TerraForge's fade, not the same), and an `AudioStreamPlayer` per weather layer at the weather's loudness now. Files are in `sounds/`. Godot loops a sound from its import settings: turn on Loop in the Import tab for looping sounds. |
| Unity (File > Export sound for Unity) | `exports/sound/sound.json` and `sounds/`. The Sound page of the TerraForge window makes an AudioSource per sound, with TerraForge's fade as a custom rolloff curve, and a **Weather sound** object whose `TerraForgeWeatherSound` follows `TerraForgeWeather` with the same rules as the app. |
| Unity Timeline (Export timeline for Unity) | Sound tracks go under `"audio"` in `timeline.json` (version stays 1) with their files in `sounds/`; the importer makes Audio Tracks. |
| Whole-scene glTF | An empty node per placed sound, named `Sound: <name>`, with `extras.terraforgeSound` (id, file, volume, near, far, loop). glTF's own sound extension is still a draft. |
| Unreal, USD | No sound yet. |

FLAC files are written as WAV in exports, since Unity and Godot don't read
FLAC.

## Code

- `crates/tf_sound`: reading files (symphonia), the mixer, fade and
  placement, weather sound, the sound maker, offline mixing and WAV writing.
  No sound card or window code; tested headless.
- `apps/terraforge/src/sound/`: the editor's sound state and undo
  (`mod.rs`), the sound card through cpal (`out.rs`), Inspector parts
  (`ui.rs`), Sound mode (`maker_ui.rs`), movie sound (`movie.rs`) and exports
  (`export.rs`).
- `crates/tf_timeline/src/sound.rs`: Sound strips.

Building on Linux needs the ALSA development files and pkg-config
(`sudo apt-get install libasound2-dev pkg-config`). With no sound card,
TerraForge says so once in Notices and works silently; movies still get
their sound.
