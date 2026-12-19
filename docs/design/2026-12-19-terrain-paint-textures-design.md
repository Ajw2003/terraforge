# Design: paint the ground with textures, more layers, drag to reorder
Date: 2026-12-19. Mode: standard. Size: small. Asked for by Aj on 2026-12-19 ("a small update
that changes terrain painting and allows painting with textures and adding more layers and
clicking and dragging to re organize layers").

## 1 Intent
Make Paint ground quicker to set up: paint a layer with a texture or picture in one pick, have
room for more than 8 layers, and put layers in order by dragging them.

## 2 What was there
- A layer could already look like its colour or a node material (`ground:<layer name>` in
  `MaterialUses`). A texture reached the ground in three steps: Make a material from this, go
  to the Paint tool, pick the material.
- Move up / Move down buttons and `PaintLayers::move_layer` existed.
- `MAX_LAYERS = 8` only because "two RGBA splat images hold eight". Nothing else depends on it:
  the 3D view blends vertex colours for any number of layers and draws each material layer in
  its own pass; Unity, Godot and the other exports loop over every layer and write
  `ceil(n / 4)` splat images; the Unity importer takes any count.

## 3 Decided
- **Looks like** lists, after the materials, the textures of the Textures page and
  "A picture file...". A texture is baked in the background (the same bake as "Make a
  material from this", same folder) and the material that already reads that folder is reused,
  or one is made. A picture becomes a material with one Image node on its base colour. The new
  material and the layer's look are one History step. Both still export through the existing
  node-material path (`bake_tile`), so Unity needs nothing new.
- **16 layers.** 2 bytes per point per layer: 32 MiB per layer at 4097 x 4097, and a whole-
  terrain undo step grows the same way (History already drops old steps past 1 GiB). Four
  splat images. The Unity companion's own cap goes to 16 too.
- **Drag to reorder:** the layer's name button senses click and drag. Click still picks it;
  dragging shows a line in the gap it would drop into, and release moves it (one History step,
  "Moved layer Sand to place 1"). The brush keeps painting with the layer it had.
- **Fixed layer ids.** `PaintLayer::id`, never reused within a terrain (`PaintLayers` keeps a
  next id that only grows), kept by move, rename and colour changes; new, inserted and copied
  layers get a new one. Saved as `layer_ids` in `terrain/grid.json`; older scenes number their
  layers 1, 2, 3... A texture bake finds its layer by id, so a layer moved or renamed while it
  bakes still gets the texture.

## 4 Left out
- Texture thumbnails in the Layers list.
- Per-layer tile size (everything repeats every 2 metres, as before).

## 5 For other work
The biome-rules branch (docs/design/2026-12-19-biome-rules-design.md) writes paint through
`PaintLayers` and keeps per-chunk paint records. It should name a rule's layer and key its
records by `PaintLayer::id` and look the place up with `PaintLayers::index_of` when it runs, so
dragging or adding layers does not repaint the wrong ground. A layer whose id is gone should
skip that rule and say so in Notices.
