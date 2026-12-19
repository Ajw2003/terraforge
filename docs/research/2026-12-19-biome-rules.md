# Research: code facts and integration points for the biome rules design
Date: 2026-12-19. Repo: /home/claude/terraforge, branch `biome-rules`. Design read first:
docs/design/2026-12-19-biome-rules-design.md (all paths below are relative to the repo).

## Question
"For building that design exactly, what are the existing code facts and integration points?"
Limited to: (1) workspace and Rng/hash helpers, (2) tf_foliage, (3) tf_scatter, (4) tf_terrain,
(5) tf_water, (6) apps/terraforge wiring.

## How I searched
Read-only: `cat -n`, `sed -n`, `grep -n` over Cargo.toml, crates/{tf_core,tf_foliage,tf_scatter,
tf_terrain,tf_water,tf_assets,tf_render}/src and apps/terraforge/src. No builds, no edits.
`grep -ri biome` (excluding docs/design) found no existing biome code.

## 1. Workspace and helpers
- Members are a glob: `members = ["crates/*", "apps/*"]` (Cargo.toml:3). A new folder crates/tf_biome
  is a member with no edit there.
- `[workspace.dependencies]` starts Cargo.toml:11; each crate is one line
  `tf_x = { path = "crates/tf_x" }` (e.g. tf_foliage Cargo.toml:28, tf_water :29, last tf_export :33).
  Add `tf_biome = { path = "crates/tf_biome" }` there, and `tf_biome.workspace = true` in
  apps/terraforge/Cargo.toml (pattern at lines 9-30). Shared deps available: serde with derive
  (Cargo.toml:37), serde_json "1" (:38), glam 0.30 (via `tf_core::glam`, crates/tf_core/src/lib.rs:10).
- Crate manifest pattern: `version/edition/rust-version.workspace = true`, deps as
  `tf_core.workspace = true` (crates/tf_scatter/Cargo.toml). Edition 2024, rust 1.95 (Cargo.toml:7-9).
- Hot crates get `[profile.dev.package.<name>] opt-level = 2` (Cargo.toml:45 tf_foliage); the
  `"*"` profile already gives every dependency opt-level 2 (Cargo.toml:41-42).
- Rng: there is no tf_scatter Rng; tf_scatter uses `tf_core::Rng` (crates/tf_scatter/src/brush.rs:2).
  `tf_core::Rng` is SplitMix64 (crates/tf_core/src/rng.rs:6): `new(u64)` :9, `next_u64` :13,
  `next_f32` 0..1 :22, `range(lo,hi)` :27, `normal()` :32. Re-exported crates/tf_core/src/lib.rs:11.
- Hash: `tf_foliage::plant_hash(a: i64, b: i64, c: u32, d: u32) -> f32` in 0..1
  (crates/tf_foliage/src/instances.rs:47), documented in docs/FOLIAGE.md section 3 for the Unity
  port, test values at instances.rs:303. Exported crates/tf_foliage/src/lib.rs:24.
  Plants use it as `plant_hash(sx, sz, kind, 1000)` for the count roll and `i*8+n` for per-plant
  values (instances.rs:82, :88).

## 2. tf_foliage
- `FoliageMap` (crates/tf_foliage/src/map.rs:17): `width`, `depth`, `layers: Vec<Vec<u8>>` one grid
  per kind in `PlantKind::ALL` order, index `z*width+x`. Derives Serialize/Deserialize/PartialEq
  (:16). Cell size `CELL = 1.0` m, cell (x,z) covers world x..x+1 (:7-9).
- API: `dims()` :26; `ensure_covers(size: Vec2) -> bool` :31 (only grows); `get(kind, x: i64, z: i64)
  -> u8`, 0 outside :58; **`set` is private** :65; `at(kind, world)` :72; `is_empty` :77;
  `layer(kind) -> &[u8]` :83; `from_layers(w, d, layers) -> Option<Self>` :90;
  `swap(diff: FoliageDiff) -> FoliageDiff` :106 (writes each cell's value, returns the old values;
  public, so the only outside way to write arbitrary cells and get an undo record).
- `CellValue { kind: u8, x: u32, z: u32, value: u8 }` :122; `FoliageDiff { cells: Vec<CellValue> }`
  :132, `bounds() -> Option<(Vec2, Vec2)>` world rect :138.
- Stroke recording: `StrokeRecord` (:154) keeps first-seen old value per (kind,x,z) via private
  `note` (:163); `paint()` (:250) calls `record.note` then `map.set` per cell (:285-286);
  `plant_change(&map) -> i64` :168; `into_diff(map) -> FoliageDiff` drops unchanged cells :180.
- `Dab` brush frame :195, `slope_degrees(ground, world)` (foliage's own, central difference) :241.
- Rebuild: `FoliageCache` (crates/tf_foliage/src/instances.rs:117) holds plants per 32 m tile
  (`TILE` :11). `mark_all` :136, `mark_rect(lo, hi)` world rect :141, `needs_rebuild` :151,
  `rebuild(&map, &ground) -> bool` :156 (only dirty tiles), `counts()` :204, `total()` :214,
  `gather()` :219. Placement per slot: `slot_plants` :68, `slot_cell` :61.
  App calls `foliage_cache.rebuild` + `renderer.set_plants` each frame (apps/terraforge/src/viewport.rs:123-126).
- Brush preview: `tf_foliage::Preview { plants, ranges, change }` (instances.rs:237),
  `preview(&map, &ground, &dab)` :243.
- `PlantKind` (crates/tf_foliage/src/kinds.rs:9): ShortGrass, TallGrass, Wildflowers, Fern, Bush,
  PineTree, LeafyTree; `KIND_COUNT = 7` :5; `ALL` :20; `index()` :30; `label()` :35;
  `id()` file names "short_grass".."leafy_tree" :67; `slot()` 1/2/4 m :80; `per_slot()` :89.
  PlantKind has no serde derive (kinds.rs:8 derives Clone, Copy, Debug, PartialEq, Eq, Hash,
  PartialOrd, Ord), so a saved rule would store `id()` strings or its own enum.

## 3. tf_scatter
- `Instance` (crates/tf_scatter/src/placements.rs:10): `id: u64` (0 = preview, set by extend),
  `object: u32` (Library index), `x, z, sink, yaw, follow_slope, scale`; Copy + PartialEq + serde (:9).
  `placement(&ground)` :47, `transform` :40.
- `Placements` (:65): private `items` and `next_id`. `len` :72, `as_slice` :80, `iter` :84,
  `extend(iter) -> Vec<u64>` assigns new ids in order :89, `get(id)` :102, `get_mut(id)` :107,
  `next_id()` :112, `keep_ids_from(id)` :146, `retain_mut(f)` keeps ids :153,
  `remove_within` :182, `indices_within` :170, `nearby` :159, `counts(items)` :202.
  No remove-by-id: use `retain_mut`.
- Pools: `PoolEntry { object: u32, chance: f32 }` (crates/tf_scatter/src/choice.rs:41),
  `Pool { name: String, entries }` :52, `choices() -> Vec<(u32,f32)>` :89,
  `weighted_pick(choices, &mut Rng)` :96. App keeps them in `Scatter.pools: Vec<Pool>` with
  `active_pool: usize` (apps/terraforge/src/scatter.rs:62-63); pools have no id, only index/name.
- Object references: in memory `object: u32` is `tf_assets::AssetId.0`, valid for one run only
  (crates/tf_assets/src/library.rs:5-8). The stable name is `Asset.key`
  ("builtin:pine_tree" or "file:<path>") (library.rs:42-43); lookup `Library::by_key(&str)` :199,
  `get(AssetId)` :195. The Library lives in the app (`Scatter.library`, scatter.rs:55);
  tf_scatter does not depend on tf_assets (crates/tf_scatter/Cargo.toml), so key-to-index mapping
  stays in the app. Saving maps ids to a key list and indexes into it
  (apps/terraforge/src/project/sections.rs:425-480); loading maps back, drops missing ones and
  pushes a Notice (:482-524); `find_or_bring_back` re-imports model files (:528-549).
  Built-in starter pool by key: scatter.rs:997-1009.
- `ScatterBrush` fields (density per 100 m2, spacing m, size, random_turn, follow_slope,
  max_slope, sink) crates/tf_scatter/src/brush.rs:11-27; `plan(...)` :64 (seeded, repeatable).
  `SizeSettings` (crates/tf_scatter/src/size.rs:43) and `SizeMode` (:5) have no serde
  derive; `SizeSettings::sample(&mut Rng)` :82.
- `Ground` trait (crates/tf_scatter/src/ground.rs:5): `height_at`, `contains`, default `normal_at`;
  impl for `Heightmap` :21 (normal uses one grid spacing :30-36); `FlatGround` for tests :42.

## 4. tf_terrain
- `PaintLayers` (crates/tf_terrain/src/layers.rs:183): `weights[layer][z*width+x]` u16 summing to
  u16::MAX. `FULL` is a **private** const = u16::MAX as f32 (:15); `fix_sum(i)` is **private**
  (:744; tops up/down the biggest layer). Public: `width`/`depth` :211/:215, `layers()` :219,
  `fits(&hm)` :228, `layer_weights(layer)` :300, `weight(layer,x,z)` 0..1 :372,
  `sample(layer, wx, wz, spacing)` bilinear :378, `strongest_at` :391,
  `point_weights(x,z) -> Vec<u16>` :422, `blend_point_toward(x, z, target: &[u16], amount) -> bool`
  (asserts one weight per layer, calls fix_sum) :430, `copy_rect`/`paste_rect` :764/:781,
  `color(x,z)` :406. `MAX_LAYERS = 8` :12.
- `PaintLimits { slope: Option<(f32,f32)>, height: Option<(f32,f32)> }` :103; `factor(hm,x,z)` soft
  edge 2 degrees / 2% of height range (min 0.05 m) via private `band` + smoothstep (:112-133).
- `Heightmap` (crates/tf_terrain/src/heightmap.rs:7): `width()`/`depth()` points :30/:34,
  `spacing()` :38, `heights()` :42, `size()` world (w-1, d-1)*spacing :53, `get(x,z)` :57,
  `set` :61, `range() -> (lo, hi)` :66, `sample(wx,wz)` bilinear clamped :74, `normal(x,z)` grid :87,
  `contains` :101, `sample_normal(wx,wz)` :157, `slope_degrees(wx,wz)` :167, `nearest_point` :176,
  `points_in_circle` :189, `copy_rect`/`paste_rect` :213/:224.
- `ChunkGrid` (crates/tf_terrain/src/chunks.rs:27), `CHUNK_CELLS = 64` :11: `new(w,d)` :45,
  `for_heightmap` :59, `cols`/`rows`/`count` :71/:75/:80, `index(cx,cz)` :85, `coords(i)` :90,
  `points(i)` shared edges :95, `owned(i)` each point in one chunk :108,
  `chunks_touching(rect) -> Vec<usize>` (rect grown by one point, ascending) :143.
- `TerrainPatch` (crates/tf_terrain/src/patch.rs:16): `chunks: BTreeMap<usize, PatchChunk>` is
  **private**; no public list of chunk indices. Public: `new(&hm,&paint)` :32,
  `capture_heights(&hm, rect)` :62, `capture_paint(&paint, rect)` :74 (both store owned points of
  chunks overlapping rect, first time only), `is_empty` :90, `chunk_count` :95, `holds_heights` :100,
  `holds_paint` :105, `bytes` :110, `area() -> Option<Rect>` bounding rect of held chunks :123,
  `swap(self, &mut hm, &mut paint) -> TerrainPatch` :133. So "chunks touched" is reachable today
  only as `area()` -> `ChunkGrid::chunks_touching`, or by adding a small pub accessor.
- Exports: crates/tf_terrain/src/lib.rs:21-39 (ChunkGrid, CHUNK_CELLS, PaintLayers, PaintLimits,
  TerrainPatch, Heightmap...). tf_terrain has no serde dependency (crates/tf_terrain/Cargo.toml).

## 5. tf_water
- `WaterDoc { pub bodies: Vec<WaterBody>, next_id }` serde + `#[serde(default)]`
  (crates/tf_water/src/body.rs:36-41); `add` :45, `get`/`get_mut` :79/:83, `remove` :88,
  `keep_ids_from` :75. `WaterBody { id, name, shape: WaterShape, look }` :14;
  `WaterShape::{Lake(Lake), River(River)}` :7.
- `Lake { level: f32, seed: Vec2 }` (crates/tf_water/src/lake.rs:11). `flood_lake(&hm, &lake) ->
  Result<LakeShape, LakeError>` :69 (4-neighbour flood below level). `LakeShape { width, depth,
  wet: Vec<bool> per heightmap point z*width+x, points, area, max_depth, spills, bounds }` :21-37,
  `is_wet(x,z)` :40.
- `River { points: Vec<RiverPoint>, depth }` (crates/tf_water/src/river.rs:31);
  `RiverPoint { position: Vec2, width: f32, surface: f32 }` :20. `path(step) -> Vec<PathSample>`
  smooth Catmull-Rom line with interpolated `width` per sample :119; `PathSample { position, dir,
  width, surface, distance }` :39 (type not re-exported: lib.rs:38 exports only River, RiverPoint;
  fields still usable through the returned Vec). `carve(&mut hm)` :156 computes point-to-segment
  distance inline (:181-187) but exposes nothing.
- No distance-from-water or wetness field exists anywhere in tf_water (grep of pub fns: only
  `LakeShape::is_wet`). Matches design section 3.

## 6. apps/terraforge
### Tools
- `enum Tool` apps/terraforge/src/app.rs:36-74; `label()` :77, `help()` :102, `key()` :149-160.
  Key "7" is used only by `PaintTexture` (app.rs:158), in Model mode; Num7 is already read
  (app.rs:996) and routed by `Mode::tool_for_key` (app.rs:1001, layout.rs:137).
- `Mode::tools()` apps/terraforge/src/layout.rs:94; PaintScatter list `[Look, Paint, Scatter, Erase,
  Plants]` :115-121.
- Tool options strip text per tool: `fn tool_options` layout.rs:800 (Scatter :824, Plants :830).
  Inspector dispatch `fn inspector` layout.rs:980; PaintScatter arm :1006-1010
  (`Scatter|Erase => scatter_options`, `Plants => plants_section`, else `paint_panel`).
  Status bar `fn status_bar` :1055 (scatter preview line :1069).
- Tests that must keep passing: layout.rs:1304 `number_keys_keep_their_tools`;
  help/keys.rs:337 every tool key listed, :364 number keys name only tools the mode has, :380 no key twice.
- Plants Inspector code: apps/terraforge/src/plants_ui.rs; `plants_panel` :136 uses
  `ui_kit::heading(ui, Kind::Start, ...)` then `Sections::new("plants")` and `sections.show(...)`
  :197-242; `EditorApp::plants_section` :254. Scatter Inspector: `scatter_options` scatter.rs:323.
### Previews
- Object ghosts: `scatter::Preview::{None, Place(Vec<Instance>), Erase(Vec<usize>)}` scatter.rs:37;
  tints `PLACE_TINT` blue [0.16,0.39,0.72,0.5] :24, `ERASE_TINT` :25. `Scatter::upload` (:285) turns
  `s.preview` into batches via `batch(items, ground, tint)` (:971) and calls
  `renderer.set_ghosts(device, queue, &batches)` every frame (:309-317), so it overwrites any other
  ghost set. Called from viewport.rs:86-87 with the shown ground.
- Plant ghosts: `app.plant_preview: Option<tf_foliage::Preview>` + `plant_preview_dirty`
  (app.rs:283-287); set in `plants_input` (viewport.rs:464-498); uploaded with
  `renderer.set_plant_preview(device, queue, Option<(&[FoliageInstance], &KindRanges)>)`
  (viewport.rs:127-133; crates/tf_render/src/lib.rs:1185). Drawn with `plant_ghost_pipeline` when
  `parts.previews` (tf_render lib.rs:1350-1358). `set_ghosts` at tf_render lib.rs:1062.
- Paint tint: terrain `Preview { label, summary, heights, paint: Option<PaintLayers>, area,
  from_ramp }` (terrain_tools.rs:22-36); `preview_tint` (terrain_tools.rs:1590) tints points whose
  shown paint colour differs; used by terrain_view.rs:177. `set_preview` :59, `cancel_preview` :82,
  `apply_preview` :91-112 (one Snapshot with heights/paint/water, `history.push(&p.label, before)`
  :106, then `terrain_changed_shape()` :107). While `app.preview` is Some, sculpt, scatter and
  plant brushes are blocked (viewport.rs:281, scatter.rs:722, viewport.rs:478).
### Where changes end and push history
- Sculpt/paint stroke: frames in `stroke_frame` (viewport.rs:310; paint captures
  `patch.capture_paint` :336, sculpt `patch.capture_heights` :366, foliage tiles marked :382-389).
  Ends in `finish_stroke` (viewport.rs:395-403): `history.push(stroke.label,
  Snapshot::terrain_patch(stroke.patch))` :400-401. Called from `sculpt_input` when not painting
  (viewport.rs:275, :288). `Stroke { patch, flatten_to, label, changed }` app.rs:205.
- Plant stroke: `end_plant_stroke` app.rs:671-688, `Snapshot::plants(diff)` :687.
- Scatter stroke: `finish_scatter_stroke` scatter.rs:796-832, `Snapshot::objects(stroke.before)`
  :812/:830.
- Erosion, new terrain, import, ramp, lake add, river add (+ dug bed): all go through
  `set_preview` then `apply_preview` (erosion terrain_tools.rs:1025-1042; lake water_ui.rs:126-163;
  river water_ui.rs:166-209; `take_water_preview` water_ui.rs:213).
- Water Inspector edits (lake level etc.): `commit_water_change` water_ui.rs:501-513,
  `Snapshot::water(before)` :511. Remove: `remove_water` :515-525.
- Ground paste: `place_paste` select_tool.rs:232-247 (`history.push(format!("Pasted {what}"), before)`).
- Layer add/move/copy/colour: terrain_tools.rs:584, :619-621, :661, :691 (whole `Snapshot::paint`).
### history.rs
- `MAX_STEPS = 50` :18, `MAX_TERRAIN_BYTES = 1 << 30` :20.
- `Snapshot` (apps/terraforge/src/history.rs:26-71): one `Option` field per part (heights, paint,
  terrain: TerrainPatch, objects: Placements, pools, characters, character_view, weather, look,
  plants: FoliageDiff, materials, library, textures, material_uses, selection, clipboard, effect,
  timeline, water, models, painting). Constructors `Snapshot::paint` :82, `terrain_patch` :90,
  `objects` :107, `pools` :114, `plants` :135, `water` :212.
  Several parts in one step = build `Snapshot { a: Some, b: Some, ..Default::default() }`
  (apply_preview terrain_tools.rs:94-99; test history.rs:713-743).
- Adding a field touches: struct :26, `parts()` -> Changed :236-265, `swap_into` :268-325,
  `SceneParts` :329-352 (filled in app.rs:520-542), `Changed` :356-394, `Changed::all()` :398-424,
  `after_history_step` app.rs:582-646, and the test `Scene::parts` history.rs:606.
- `History::push(label, before)` :457 (clears redo, trims); `undo(SceneParts) -> Option<(String,
  Changed)>` :481; `redo` :490; `state` :501; `can_undo` :505; `recent()` :514. There is no
  "amend the last step" API, so "update joins the sculpt's undo step" means filling extra fields
  in the same Snapshot before the one `push` (e.g. in `finish_stroke`).
- Undo refresh: `history_step` app.rs:511-569; `after_history_step` app.rs:582 (terrain area ->
  `terrain_changed_in` :573 marks chunks + foliage rect; else `terrain_changed_shape` :431;
  objects -> `scatter.objects_dirty`; water/heights -> `water.after_history_step()` :637-640).
### Project files
- `Section { key, what, save, load, reset }` project/sections.rs:14-29; `SECTIONS` :34-153, load in
  list order after every reset (:22-23); objects section is at :56-62, so a `biomes` section that
  maps Library keys must come after it. `Out::put/json` :166/:170, `In::get/need/json/starting_with`
  :184/:189/:193/:198. Byte helpers `read_f32s`/`read_u16s` :209/:219 (private to sections.rs).
  Walkthrough: docs/PROJECT-FILES.md:68-101 (serde + `#[serde(default)]`, add to tests).
- project/tests.rs: `change_everything` :50-158, `check_everything` :161-237,
  `every_part_of_a_scene_comes_back` :240-276 (also asserts `b.notices.is_empty()` :252 and that
  re-saving gives byte-identical entries for every key except `objects/` and `scene/info.json`
  :261-272, so `biomes/made.bin` and `biomes/biomes.json` must save deterministically).
  `a_part_that_cannot_be_read_starts_fresh_and_the_rest_opens` :279.
### Help, guide, notices, folders, UI kit
- keys.rs row: `k("6", "Paint plants tool", Only(&[PaintScatter]))` help/keys.rs:250, in block
  `// ---- Paint and Scatter ----` :246-260; `Shortcut { keys, action, modes }` :35; the test needs
  the action to contain `tool.label()` (:350).
- Glossary entry: `t("Word", "One sentence ending with a period.", &["lower case spelling"])`
  help/glossary.rs:20, list `GLOSSARY` :29, alphabetical. Test `the_list_is_sorted_and_complete`
  requires 40..=65 entries (:448); there are 61 now (60 multi-line `t(` + 1 one-line at :130), so 4
  new words reach exactly 65. Test `the_unity_glossary_has_every_word` (:518-528) requires each word
  also as `T("Word", ` in unity/com.terraforge.companion/Editor/UI/TfGlossary.cs (format at its line 31).
- Guide: `GuideDef { id, title, result, steps: &[Step { name, how }] }` guide.rs:7-19 (example
  NEW_TERRAIN :21-43); `pub const ALL: [&GuideDef; 3]` :110 (array length must change);
  Help menu iterates it at layout.rs:671.
- Notices: plain `pub notices: Vec<String>` (app.rs:257), push with `app.notices.push(String)`
  (e.g. sections.rs:515, app.rs:635); window `notices_window` layout.rs:1092; status bar button
  layout.rs:1078-1085.
- User folders: `work_dir = std::env::current_dir()` (app.rs:318), passed to `EditorApp::start`
  (app.rs:348); materials/textures load from `work_dir.join("materials")` / `.join("textures")`
  (app.rs:404-405), also kept as `app.project.work_dir` (project/mod.rs:51, app.rs:425). Models use
  `Scatter::models_dir()` = current_dir/models (scatter.rs:107) but project load uses
  `project.work_dir.join(MODELS_DIR)` (sections.rs:539-543). Presets at `work_dir.join("biomes")`
  follow the materials pattern; `MaterialEntry::new_in(folder, name)` (materials.rs:48) is the
  file-name example.
- ui_kit: `Kind::{Start, Play, Parts, Amount, Shape, Motion, Look, World, Links, Files, More}`
  (ui_kit.rs:23-46); `heading(ui, kind, title)` :205; `Sections::new(id_salt)` :237,
  `.first_open(key)` :245, `.open(ctx)` :251, `.show(ui, key, kind, title, summary, |ui| ..) ->
  Option<R>` :262 (one open at a time).

## Could not check
- Did not build or run tests (brief is read-only facts). Line numbers are as of this read.
- docs/UI-RULES.md and docs/DESIGN.md section 4 not read (outside the six points asked).

## Open questions (for the Manager)
A. How should the biome code learn which chunks a stroke touched, given `TerrainPatch.chunks` is
   private?
   (a) add a small `pub fn chunks(&self) -> impl Iterator<Item = usize>` to TerrainPatch (suggested:
   exact and tiny); (b) use `area()` + `ChunkGrid::chunks_touching` (over-counts on diagonal strokes).
B. How to write plant cells from outside tf_foliage, given `FoliageMap::set` is private?
   (a) use the public `FoliageMap::swap(FoliageDiff)`, which also returns the undo diff (suggested);
   (b) make `set` public.
C. Glossary is capped at 65 by a test and has 61; adding 4 hits the cap exactly.
   (a) add exactly the 4 design words (suggested); (b) also raise the cap.
