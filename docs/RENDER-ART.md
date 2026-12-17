# Render images: icons, card art, sprite sheets and store images

Scene mode has a **Render images** tool (key 3). It saves PNG pictures of what is in a
TerraForge scene, for 2D use in Unity: item icons, card art, sprite sheets and store images.
The scene is never changed, so there is nothing to undo.

The code is in `crates/tf_art` (picture maths, framing, sheets, the list for Unity),
`crates/tf_render/src/offscreen.rs` (draws any part of the scene into a picture of any size
and reads it back) and `apps/terraforge/src/render_art.rs` (the Inspector panel).

## Making pictures

1. Pick the **Render images** tool in the Tool shelf.
2. In the Inspector, pick what to make. Each choice sets good settings for that job:

   | Make | Shows | Size | Background | Angle |
   |---|---|---|---|---|
   | **Item icons** | Objects highlighted in the Library, or the selected objects | Any of 128, 256 and 512 px, one file each | See-through, with a drop shadow, in studio light | Three-quarter |
   | **Card art** | Objects or the character | Card 512 x 768, Large card 768 x 1152, Square 1024 px | Sky, in the scene's light | Front |
   | **Sprite sheet** | Frames of a character animation, or the weather over time | 64 to 512 px frames | See-through | Side, flat lens |
   | **Store image** | Exactly what the 3D view shows | Full HD, 4K, Square, Phone tall, Store banner | The scene's own sky | The view's own camera |

3. Press **Preview**. The picture shows in the Inspector on a checkerboard, so see-through
   parts are easy to see. Nothing is saved.
4. Press **Save pictures**. The line above the button says how many files will be saved,
   where, and how many files with the same names will be replaced.

**Angle** presets: Front, Three-quarter, Side, Back, Top and Isometric. Objects are framed so
they fill the picture with a little space around them.

**More settings** (open by default in Full panels) has: Smoothing (draws the picture 1 to 4
times bigger and shrinks it, for clean edges), Background, Light (Studio light from the front
left, or the scene's own weather and time of day), Lens (Normal perspective or Flat, no
perspective), your own angle (turn and tilt in degrees), space around the subject, an outline
(width and colour), the drop shadow (distance, softness, darkness), sheet columns and gap,
the weather sheet's length in seconds, the file name and the folder (`exports/art` by default).

Saving runs one picture per frame of the editor, with a progress bar and a **Stop** button,
so the editor keeps working while a big batch saves.

## What is saved

Each picture is a PNG with straight (not premultiplied) alpha, in sRGB colours, the same colours
the renderer draws. Next to the pictures TerraForge keeps `terraforge-images.json`, a list of
every picture in that folder and how Unity should import it:

```json
{
  "format": "terraforge-images",
  "version": 1,
  "images": [
    {
      "file": "hero_walk_side_sheet.png",
      "kind": "sprite_sheet",
      "shows": "Hero: Walk",
      "width": 392, "height": 392,
      "pixels_per_unit": 58.2,
      "pivot": [0.52, 0.115],
      "filter": "bilinear",
      "compression": "none",
      "max_size": 512,
      "mipmaps": false,
      "frames": [ { "name": "hero_walk_side_sheet_0", "x": 1, "y": 263, "w": 128, "h": 128 } ],
      "fps": 8.0,
      "loop": true
    }
  ]
}
```

- `kind` is `icon`, `sprite_sheet` or `still`.
- Rectangles and pivots count from the **bottom left**, like Unity. A sheet's pivot is inside
  each frame. For a character it is the point between its feet, so sprites stand on the ground.
- `pixels_per_unit` makes one TerraForge metre one Unity unit, so sprites come in at their real
  size. Icons use 100.
- Saving again replaces the entry for the same file name and keeps the others.

## In Unity

Copy the folder (the PNGs and `terraforge-images.json`) into `Assets`. The TerraForge Companion
package sets each listed picture's import settings, and cuts sprite sheets into one sprite per
frame when the 2D Sprite package is installed. The settings, and why, are in the shared export
notes under "Unity PNG import settings". Settings are set once for each saved version, so a
change you make by hand in Unity stays until TerraForge saves that picture again.

## For developers

- `tf_render::Renderer::render_offscreen` draws any mix of scene parts (`DrawParts`) at any
  size, optionally with only some objects, and reads the picture back. It is shared with the
  timeline's video render. `release_offscreen` frees the picture memory.
- `tf_art` has no GPU code and is fully covered by unit tests (`cargo test -p tf_art`).
- `crates/tf_render/tests/offscreen.rs` draws a real picture. It needs a graphics adapter;
  on a machine without one it is skipped.
