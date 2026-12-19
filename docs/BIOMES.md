# Biomes: filling the ground by rules

The **Biomes** tool (in **Paint and Scatter** mode, key **7**) fills the terrain with plants,
Library objects and ground paint by rules about height, slope, wetness and distance from water,
and keeps them right when you sculpt. Help > Guides > **Fill a world with biomes** walks through it.

Code: `crates/tf_biome` (rules, wetness, distance from water, the record of what the rules made)
and `apps/terraforge/src/biomes_ui.rs` (the tool, its preview, undo and saving).
Design: docs/design/2026-12-19-biome-rules-design.md.

## Words

- **Biome:** a kind of place, such as a lake shore or a pine slope, with its own rules. It grows
  where its conditions fit.
- **Biome rule:** one line of a biome: what it places (plants, objects or paint), how much, and
  extra conditions of its own.
- **Wetness:** how much rain water runs to a spot, worked out from the shape of the ground (every
  point sends its water to its steepest neighbour downhill). Stream lines and valley floors read
  100%, ridges 0%. It is not the weather's wetness.
- **Distance from water:** metres to the nearest point under a lake or a river.

## How it works

1. **Which biome:** biomes are checked top of the list first. Where two fit, the higher one wins.
   Every condition has a soft edge (height 2 m, slope 3°, wetness 5%, water 2 m), so borders fade.
   Ground no biome fits is left alone.
2. **What it places:**
   - Plants: a kind and a coverage. Rules only ever add plants (the higher of what was there and
     what the rule wants), using the plant painter's own coverage grid, so plants look and export
     exactly like painted ones.
   - Objects: a scatter pool or one Library object, with density (per 100 m²), spacing (each object
     gets its own square this wide), a size range, sink and lean with the slope. They are ordinary
     placed objects.
   - Paint: a paint layer and a strength, mixed into the ground paint.
3. **Same ground, same result:** placement uses the plant hash (docs/FOLIAGE.md section 3), seeded
   by the rule's id and the slot, so a chunk's result never depends on other chunks or on the order
   things ran in.
4. **Preview:** Preview the biomes shows paint in blue on the ground, plants and objects as blue
   ghosts, and a count ("Adds about 4,210 plants, places about 120 objects, repaints 18% of the
   ground. You can undo this."). Apply (Enter) makes it one undo step; Cancel (Esc) changes nothing.
5. **Keeping it right:** once biomes are applied, **Keep biomes up to date** is on. When a sculpt
   stroke, a ground paste, erosion, a new terrain, or a lake or river change ends, the biomes run
   again on the chunks it changed, plus chunks whose wetness or distance from water moved, inside
   the same undo step. With it off, the changed chunks wait and the Inspector offers
   **Update N changed chunks** (with a preview).
6. **Hand edits stay yours:** the rules remember, per chunk, what they wrote (`tf_biome::Made`).
   A re-run changes a cell or point only while it still holds what the rules wrote; one you painted
   since is left alone. An object the rules placed and you moved, resized or deleted is yours, and
   the rules leave its slot alone. Paint is kept by each layer's fixed id (`PaintLayer::id`), so
   moving, renaming or adding layers keeps it working. A paint rule picked in the Inspector keeps
   its layer's id too; ready-made biomes and presets name their layer, which is looked up by name
   until you pick it.

## Masks (for later)

A condition can ask for a named mask (0 to 100%), read through `tf_biome::MaskSource`. Until the
terrain graph (issue #48) provides masks, the app passes `NoMasks`, a mask condition places
nothing, and the Inspector does not offer it.

## Presets

Built in: **Lake shore**, **Dry rocks**, **Pine mountain**, **Meadow valley**. They use the four
starting paint layers (Grass, Dirt, Rock, Sand) and built-in Library objects. **Save as preset**
writes the picked biome to `biomes/<name>.json` in the folder TerraForge started in; those show
under Your presets in every scene. A rule whose object, pool or layer a scene does not have is
skipped and named in Notices.

## Saving

Scene section `biomes`: `biomes/biomes.json` (the biomes, Keep up to date and the chunks waiting)
and `biomes/made.bin` (what the rules made, little-endian, deterministic). Objects in the record are
matched to placed objects by id when a scene opens, so Library numbers may change between runs.

## Known gaps

- Wetness and distance from water are worked out for the whole terrain each time a change ends.
  On a 4097 terrain that can pause the app for a moment after a stroke.
- Exports are unchanged: biome output is ordinary plants, objects and paint.
