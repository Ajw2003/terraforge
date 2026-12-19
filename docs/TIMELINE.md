# Timeline: shots, cameras, characters and movies

The Timeline is how TerraForge makes short films and game cut-scenes. It works like a simple
Unreal Sequencer: tracks down the side, time along the top, keys and clip strips in the rows.
It works in **Animate** mode. In other modes the panel only says how many tracks the shot has.

![The Timeline in Animate mode: a character walks across in the shot camera](timeline.png)

## Using it

1. Press **Animate** in the top bar.
2. In the Inspector, press a preset: **Slow push in**, **Turn around the middle** or
   **Character walks across** (needs a character with a skeleton and a walking clip). Each preset
   is one History line and Ctrl+Z takes it away.
3. Press **Play** (or Space). **Look through: Shot camera** shows what the movie will show;
   **Free view** lets you fly around and shows each camera as a marker.
4. Pick a track name, a key or a clip strip. The Inspector shows its settings. Drag keys and strips
   along their row; drag the play head on the ruler.
5. **File > Render movie** (or **Render movie** in the Inspector) and **File > Export timeline for Unity**.

Keys (Animate mode, pointer over the editor): Space play or pause, Left and Right one frame,
Home and End start and end, K key the picked camera from the current view, Delete remove the
picked key, strip or track, Q / W / E / R / T select, move, turn, resize and move-turn-resize (only
with no Ctrl, Shift or Alt held), X world or local handles, Z middle or origin pivot, 1 to 5 the tools. With Select, Move, Turn or Resize, Esc picks nothing (one History line).

### Moving things in the view

Animate mode has a Tool shelf: **Look**, **Select**, **Move**, **Turn** and **Resize**. Pick the
character or a placed object with Select (click, or drag a box; Shift adds, Ctrl takes away).
Move, Turn and Resize also pick with a click away from the handles. Clicks and boxes find things
where the Timeline shows them at the play head. Then drag the handles (see [GIZMOS.md](GIZMOS.md))
or drag anywhere with Move, Turn or Resize.

A drag writes a key at the play head on each picked thing's position track, and makes the track if
it has none; the status bar says, for example, "Added Palace Levy: position.". What each tool keys:

- **Move** changes only the position.
- **Turn** changes only the turn (around up). With several things picked, each one turns where it
  stands; they do not swing around their middle.
- **Resize** changes only the size, kept between 0.05 and 20.

Starting a drag pauses playback, and the key goes at the time the drag started. A second drag at the
same time changes that key. Each drag is one History line. The scene's own place for the character
or object does not change; in Animate mode and in the movie the track wins.

With Select, Move, Turn or Resize, the picked character shows its bones. Click within 12 points of a
bone line to pick that bone (on its own). Then turn it (any bone) or move it (the root, hands and
feet). This keys the whole pose at the play head on the character's Pose track, made if needed
("Palace Levy: pose"). The pose it starts from is the Pose track's value there over the character's
own pose, never motion from clips. If a playing clip moves that bone at that time, the status bar
says "A clip moves this bone here, so the clip wins while it plays." during the drag, and still says
it after the drag ends.

Models from Model mode cannot be picked here. Clicking one picks nothing (as a click on empty space
does) and says "Models don't move on the Timeline yet." A box leaves them out, and models picked in Model mode are ignored here. Edit
shape does not apply in Animate mode.

### Tracks

| Track | What it keys | Notes |
| --- | --- | --- |
| Camera | position, turn, tilt, lens (field of view) | **Key camera from this view** keys where you are looking from. If you move the shot camera without keying, a "Not keyed" strip shows over the view with **Key camera** and **Back to the shot**. |
| Character position | position, turn, size | **Stand on the ground here** puts the key on the terrain. Also made by moving, turning or resizing the character in the view. Without keys the character stands at its place from Model mode. |
| Picked object position | position, turn, size of one placed object | Pick one object with the Select tool, then **Picked object position**, or move, turn or resize it in the view. Until one object is picked, the button is greyed out and its hover note says "Pick one placed object with the Select tool first." Only the view and the movie move it; the scene keeps it where it was placed. |
| Character clips | clip strips (the clips made in Characters and Rigging) | Strips overlap to cross-fade. Each strip has start, length, speed, loop, fade in, fade out, and (Advanced) where in the clip it starts. |
| Character pose ("Name: pose") | the turn of every bone, by bone name (and the position of bones with no parent, such as the root) | Made by turning or moving a bone in the view. The Inspector says how many bones are keyed at the play head ("No key at the play head." when none). Keys blend smoothly. Clips playing at the same time win for the bones they move. Bone names the character does not have are skipped, so keys still work after bringing in a character with the same bone names. Not sent to Unity yet. |
| Weather | time of day, clouds, fog, rain, snow; Advanced: wind speed, wind from, gusts, fog height | Time and weather presets first, then sliders. Every change keys it at the play head. Sunrise, sunset and the sun's path stay as set in Sky and Weather mode. In Animate mode clouds and rain move with the play head, so the view shows what the movie will. |
| Camera cuts | which camera the movie uses from when | **Cut to this camera here** on a camera track; the cut diamonds drag. |


### Easing

Each key says how the value moves to the next key:

| Shown name | id in the file | Shape |
| --- | --- | --- |
| Smooth start and stop | `smooth` | slow, fast, slow (Hermite slopes 0, 0) |
| Steady | `steady` | straight line (slopes 1, 1) |
| Smooth start | `smooth_start` | slow then fast (slopes 0, 2) |
| Smooth stop | `smooth_stop` | fast then slow (slopes 2, 0) |
| Hold, then jump | `hold` | stays, then jumps at the next key |

### Render out

Size 1280×720, 1920×1080 or 3840×2160; MP4 (H.264, needs `ffmpeg` on the PATH), AVI (built in,
motion JPEG, plays in VLC and imports into editors) or a folder of PNG pictures. Advanced lets you
render part of the shot. Files go to `exports/movies/`. The editor keeps working while it renders;
**Stop rendering** is in the Inspector. The end time is not rendered: a 10 s shot at 30 frames per
second is 300 frames. **Include sound** puts placed sounds, weather sound and the Sound tracks into
an MP4, or writes them as a WAV beside an AVI or the pictures (docs/SOUND.md).

**Sound tracks** (Add track > Sound) hold sounds placed in time: music, voices and sound effects,
each with a start, length, trim, volume, fades, loop and where it plays from. See docs/SOUND.md.

## timeline.json (format `terraforge-timeline`, version 1)

**File > Export timeline for Unity** writes `exports/timeline_<shot>/`:

```
timeline.json
characters/<name>.glb     the character, when a track uses it (same file as Export character for Unity)
sounds/<file>             the sound files of Sound tracks (listed under "audio")
```

Everything is in TerraForge space (right-handed, Y up, metres, degrees). The Unity side flips
(Unity = (-x, y, z), export-notes.md section 0.1a).

```json
{
  "format": "terraforge-timeline", "version": 1,
  "name": "Shot 1", "length": 10.0, "fps": 30,
  "cameras":    [ { "id": 1, "name": "Camera 1", "curves": { "position.x": [..], "position.y": [..],
                    "position.z": [..], "turn": [..], "tilt": [..], "fov": [..] } } ],
  "shots":      [ { "camera": 1, "start": 0.0, "end": 10.0 } ],
  "objects":    [ { "track": 2, "name": "..", "target": { "kind": "character", "id": 0, "name": ".." },
                    "curves": { "position.x": [..], "position.y": [..], "position.z": [..],
                                "turn": [..], "size": [..] } } ],
  "characters": [ { "track": 3, "name": "..", "target": { .. }, "file": "characters/Practice_person.glb",
                    "clips": [ { "clip": "Walk in place", "start": 0.0, "duration": 10.0,
                                 "clip_in": 0.0, "speed": 1.0, "loop": true,
                                 "ease_in": 0.3, "ease_out": 0.0 } ] } ],
  "settings":   { "track": 4, "name": "Weather",
                  "curves": { "time_of_day": [..], "clouds": [..], "fog": [..], "fog_height": [..],
                              "rain": [..], "snow": [..], "wind_speed": [..], "wind_from": [..],
                              "gusts": [..] },
                  "wrap": { "time_of_day": 24.0, "wind_from": 360.0 } }   // or null: no Weather track
}
```

A curve is a list of keys `{ "t": seconds, "v": value, "in": slope, "out": slope, "ease": id }`.
`in` and `out` are slopes in value per second, worked out from the ease, so a Unity
`AnimationCurve` with `new Keyframe(t, v, in, out)` for every key plays exactly the TerraForge
motion. For `hold`, set that key's `outTangent` to `float.PositiveInfinity` (the file has 0).
Angles are already unwrapped (a turn from 350 to 370 is 20 degrees), so do not wrap them before
making the curve. Settings listed in `wrap` go round; wrap the evaluated value again.

`objects[].target.kind` is `"character"` or `"object"`. `id` 0 is the character open in the editor.
Pose tracks are left out of timeline.json for now; the export's message says "Pose tracks are not
sent to Unity yet." The whole-scene glTF export (docs/EXPORT-SCENE.md) does bake them, frame by
frame, into the character's bone animation.
`shots` lists each stretch of time and the camera `id` it uses, in order, end to end.

### Rebuilding it in Unity (for the Unity companion task)

- One `TimelineAsset` named `name`, frame rate `fps`, duration `length`, on a `PlayableDirector`.
- Each camera: a GameObject with a `Camera`. Animate it with an `AnimationClip` on an
  `AnimationTrack`: `localPosition.x = -position.x` (negate every key's `v`, `in` and `out`),
  `localPosition.y`, `localPosition.z` as they are; rotation as `localEulerAnglesRaw`
  x = `-tilt`, y = `180 - turn`, z = 0 (negate `in`/`out` for both); `field of view` = `fov`
  (vertical degrees, the same in both). Check: TerraForge turn 0, tilt 0 looks along -Z; in Unity that
  is Euler (0, 180, 0), looking along -Z.
- `shots`: either one Cinemachine track with a shot per entry, or an Activation track per camera
  active from `start` to `end`. Both give hard cuts.
- `objects` with kind `character`: animate the character root (the imported .glb) the same way;
  `turn` becomes Unity yaw `-turn` (section 0.1a: rotation about Y by y becomes -y), `size` is a
  uniform `localScale`.
- `characters`: one `AnimationTrack` bound to the character's `Animator`; one `TimelineClip` per
  strip with `start`, `duration`, `clipIn` = `clip_in`, `timeScale` = `speed`, `easeInDuration` =
  `ease_in`, `easeOutDuration` = `ease_out`, and the clip's loop set from `loop`. Overlapping strips
  cross-fade in TerraForge; in Unity set the blend so the overlap blends the same way.
- `settings`: each curve is the `weather.json` field of the same name (export-notes.md section 2),
  in the same units (hours, 0..1 amounts, metres, m/s, compass degrees the wind comes from). Every
  other weather.json field stays as in the scene's weather.json. Evaluate the curves each frame,
  wrap `time_of_day` into 0..24 and `wind_from` into 0..360, write them into the weather settings
  and recompute the weather state (section 3) with the Timeline time as the clock.
- `objects` with kind `object`: `id` is the placed object's id in the scene bundle's objects list.
  Position is the object's base in world space (the scene keeps its own placement; the Timeline
  overrides it while it plays).

Not tested in Unity yet.
