# Design: biome rules
Date: 2026-12-19. Issue: #49. Mode: standard. Size: full. Approved by the owner on 2026-12-19
("build as written" in the main channel), including the three picks in section 7.

## 1 Intent
Let people fill a world in minutes with rules ("pine trees on slopes under 30 degrees above 80 m,
reeds within 6 m of water") and keep it right after sculpting. Rules write into the plants, placed
objects and ground paint that already exist, so everything else (drawing, export, Unity, undo,
hand painting) keeps working unchanged. Success: a 1025 terrain gets three biomes applied in a few
seconds with a see-through preview first, one Ctrl+Z takes it all back, and sculpting a hill
updates only the chunks under the brush.

## 2 Goals, non-goals, anti-goals
Goals (the issue's done list):
- A list of biomes. Each biome has a list of rules: what to place, density, spacing, size range and
  conditions (height, slope, wetness, distance from water, and a mask slot).
- Preview before apply (see-through ghosts, counts, "You can undo this"); one undo step.
- Re-run only the chunks whose ground changed.
- Works with existing plants (tf_foliage coverage), scatter pools and Library objects (tf_scatter),
  and paint layers (tf_terrain).
- Biomes saved with the scene and as presets.
- A guide "Fill a world with biomes", every step undoable.
- docs, CHANGELOG.md and the Glossary updated.

Non-goals (this round):
- Masks from the terrain graph (#48). The data has a mask slot so #48 can plug in (section 5); no
  mask can be picked until then.
- Painting a biome map by hand. Biomes are chosen by their conditions only (section 5).
- Any change to export formats. Exports already carry plants, objects and paint.

Anti-goals (worse even if it works):
- Rules wiping out what someone painted or placed by hand.
- The app pausing while sculpting because rules re-run on every brush frame.
- Different results each time for the same ground (rules must be repeatable).
- Touching the node graph code (crates/tf_graph, graph_view.rs) or Play mode and game logic, which
  other work is changing now.

## 3 Constraints
- Code rule: logic in a new headless crate, only apps/terraforge knows about UI (docs/DESIGN.md 4).
- Ground lookups go through `Heightmap::sample`, `sample_normal`, `slope_degrees` and
  `PaintLayers::sample` (docs/TERRAIN.md, "Lookup for tools that place things on the ground").
- Plants are coverage grids, one byte per 1 m cell per kind, turned into plants by a fixed rule
  (docs/FOLIAGE.md 3). Objects are `tf_scatter::Instance`s with ids that are never reused.
  Paint is per-point u16 weights per layer that sum to full.
- The terrain is split into 64 x 64 cell chunks (`tf_terrain::chunks`), and strokes already know
  which chunks they touched (`TerrainPatch`).
- Lakes are a level plus a seed (`flood_lake` gives wet points); rivers are paths with a width.
  There is no distance-from-water field yet.
- Undo is the one list in history.rs (50 steps, 1 GiB terrain cap). Scene sections follow
  docs/PROJECT-FILES.md.
- Code facts with file:line sources: docs/research/2026-12-19-biome-rules.md.

## 4 Approaches
A. Rules write into the existing plants, objects and paint, and remember what they wrote, so a
   re-run changes only its own output. Gains: nothing downstream changes; hand edits survive;
   chunk re-runs are cheap. Costs: a record of the last output per chunk (saved with the scene).
B. Biomes as a separate layer drawn on top (own plants and objects, merged at export). Gains: clean
   separation. Costs: every renderer, exporter and the Unity side would need to know about it.
C. One-shot "fill" with no memory. Gains: smallest. Costs: re-running after sculpting would
   duplicate or wipe things; fails "re-run on changed chunks" and "keeps it right".

Recommended: A. The owner chose A ("build as written").

## 5 Decided
- **Approach A.** (user)
- **New crate `tf_biome`** (headless, depends on tf_core, tf_terrain, tf_foliage, tf_scatter,
  tf_water). It works out what each rule wants per chunk; the app only applies it. (user)
- **Biome:** a name, a colour (for its preview tint), conditions for where it grows, and a list of
  rules. **Biomes are chosen by their conditions, top of the list first**: where two biomes both
  fit, the higher one wins, with a soft edge of a few metres so borders do not look cut.
  Ground no biome fits is left alone. (user)
- **Rule:** what to place, plus its own conditions (inside the biome's). Three kinds: (user)
  - Plants: a plant kind and a target coverage (0 to 100%).
  - Objects: a scatter pool or one Library object, with density (per 100 m2), smallest spacing
    (m), size range, sink and follow-slope (same meaning as the scatter brush).
  - Paint: a paint layer and a strength.
- **Conditions** (each optional, each with a soft edge like `PaintLimits`): height from..to (m),
  slope from..to (degrees), wetness from..to (0 to 100%), distance from water from..to (m),
  mask (a slot; see below). (user)
- **Wetness** means "how much rain water runs to this spot", worked out from the ground shape
  (flow gathered downhill, scaled 0 to 100%). It is not the weather's wetness. Valleys and stream
  lines are wet, ridges dry. (user)
- **Distance from water:** a distance field from every lake's wet points and every river's path
  and width, in metres, worked out for the whole terrain. (user)
- **Mask slot for #48:** a condition `Mask { name, from, to }` read through a `MaskSource` trait
  (`fn value(&self, name, x, z) -> Option<f32>`). This round the app passes an empty source, so
  the mask condition is hidden in the UI. #48 registers its masks by name and the condition
  appears. (user)
- **Repeatable placement:** objects use jittered slots of the rule's spacing with the same hash as
  plants (docs/FOLIAGE.md 3), seeded by biome, rule and slot, so the same ground always gives the
  same result, and a chunk's result does not depend on other chunks. (user)
- **Remembering what rules made:** the biome store keeps, per chunk, the plant coverage and paint
  weights it last wrote and the ids of objects it placed. On a re-run: (user)
  - a cell or point still holding the value the rules wrote is updated;
  - a cell or point changed by hand since is left alone;
  - an object the rules placed and you have not moved or deleted is replaced; one you moved or
    resized becomes yours and is no longer touched.
- **Apply:** Preview shows see-through blue ghosts of objects and plants and a tint for paint, with
  counts ("Adds 4,210 plants and 120 rocks, repaints 18% of the ground. You can undo this."), then
  Apply or Cancel. One undo step ("Applied 3 biomes"). (user)
- **Keeping it right after sculpting:** "Keep biomes up to date" (on by default once biomes have
  been applied). When a sculpt, paint, erosion, lake or river change ends (not each brush frame),
  the chunks it touched are re-run, plus chunks whose wetness or distance from water changed.
  The update joins the same undo step as the change, so one Ctrl+Z undoes both. With it off, the
  Inspector shows "12 chunks changed since the last apply" and an "Update" button (with preview).
  (user)
- **Where it lives in the app:** a new "Biomes" tool in Paint and Scatter mode (key 7). Inspector:
  top row has the biome picker, Preview, Apply and Keep up to date; sections Start (presets), Parts
  (the rule list), Shape (where this biome grows), More. The tool options strip shows the count
  waiting to update. Follows docs/UI-RULES.md. (user)
- **Saving:** a new scene section `biomes`: `biomes/biomes.json` (biomes and rules) and
  `biomes/made.bin` (the per-chunk record). Objects are saved by Library key, not index. (user)
- **Presets:** built-in Meadow valley, Pine mountain, Lake shore and Dry rocks; "Save as preset"
  writes `biomes/<name>.json` in the app's folder, like materials and textures. A preset that
  names a Library object you do not have says so in Notices and skips that rule. (user)
- **Shared code touched, kept to small additive edits:** one field in `history::Snapshot` and
  `Changed`, one `Section` in `project/sections.rs`, one `Tool` variant and its mode entry, a row in
  `help/keys.rs`, words in `help/glossary.rs`, a guide in `guide.rs`, a hook where terrain, paint
  and water changes end, CHANGELOG.md. Nothing in crates/tf_graph, graph_view.rs or Play mode.
  (user)
- **Done tests (headless):** conditions and soft edges; biome order and border blend; same ground
  gives the same output; re-running an unchanged chunk changes nothing; hand-painted cells,
  hand-placed and hand-moved objects survive a re-run; a sculpt re-runs only touched chunks (plus
  water and wetness changes); wetness is higher in a valley than on a ridge; distance from water
  is 0 in a lake and grows away from it; apply plus undo restores everything exactly; save and open
  brings biomes and the record back (`every_part_of_a_scene_comes_back`); presets load and report
  missing objects. (user)
- **Docs:** new docs/BIOMES.md; docs/TERRAIN.md and docs/FOLIAGE.md get a short pointer;
  docs/DESIGN.md code layout lists tf_biome; Glossary: biome, rule, wetness, distance from water.
  (user)
- **Touched chunks:** add one small public read-only accessor `TerrainPatch::chunks()` in
  tf_terrain and use it. (Manager's call)
- **Writing plants and paint:** plant cells only through the public `FoliageMap::swap(FoliageDiff)`;
  paint through the public `point_weights` and `blend_point_toward`. (Manager's call)
- **Saved types:** tf_biome keeps its own serde types (plant kind by id string, size as min and
  max, objects by Library key string; the app maps keys to indexes). No serde is added to shared
  crates. (Manager's call)
- **Glossary:** add exactly the four new words, and the same words to the Unity companion's
  TfGlossary.cs, which a test checks; the 65-word limit stays. (Manager's call)

## 6 Left to the builder
- Exact type and function names.
- Wetness method details (D8 flow or similar) and its scaling.
- Whether the distance field is exact or a fast two-pass estimate (must be within half a metre).

## 7 Builder check
Owner's answers (user):
1. Biomes are chosen by their conditions in list order. A painted map can come later through the
   mask slot.
2. The update after sculpting joins the sculpt's undo step.
3. Wetness means "where rain water gathers" from the ground shape.

From research (docs/research/2026-12-19-biome-rules.md):
4. How does the biome code learn which chunks a stroke touched? `TerrainPatch.chunks` is private.
   Answer in section 5. Minor (Manager's call).
5. How are plant cells written from outside tf_foliage? Answer in section 5. Minor (Manager's call).
6. Glossary limit is 65 and there are 61 words. Answer in section 5. Minor (Manager's call).
7. Shared types (PlantKind, SizeSettings) have no serde. Answer in section 5. Minor (Manager's
   call).
8. There is no way to add to the last undo step: the biome update fills the same `Snapshot`
   before its one `push` at each stroke-end point. Answered.
