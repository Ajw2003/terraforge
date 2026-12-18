# Research: large terrains split into chunks (roadmap M1)

Date: 2026-12-18. Repository: /home/claude/terraforge.

Note: the brief said branch `terrain-chunks`, but `git branch --show-current`
printed `main`, and `git branch -a` lists only `main` and `origin/main`. All
line numbers below are from the `main` working tree as found.

Roadmap source: `docs/DESIGN.md:164-169` lists "large terrains split into
chunks" under M1 as not yet built.

## Questions

1. How is the terrain mesh built and refreshed on the CPU today?
2. How does the renderer hold and draw it? Does `update_terrain_vertices` send
   the whole vertex buffer every time? Any frustum culling or level of detail
   for terrain?
3. Every place in `apps/terraforge/src` that builds, edits or uploads the app's
   terrain mesh.
4. Which terrain sizes can the user make, can an import be bigger, what is
   wgpu's default max buffer size, and what vertex buffer would 2049x2049 and
   4097x4097 need?
5. How does undo store terrain changes, and how many bytes per sculpt / paint
   stroke at 4097x4097?
6. Which other render paths draw the terrain with a different camera, and what
   camera do they pass?

## How I searched

- `grep -n` / `sed -n` / `cat -n` over the files named in the brief, plus
  `grep -rn "mesh_rebuild\|vertices_dirty\|set_terrain\|update_terrain_vertices\|build_mesh\|update_vertices"`
  over `apps/terraforge/src`, and `grep -rni "frustum\|cull\|lod"` over
  `crates/tf_render/src` (including `shaders/`) and `crates/tf_terrain/src`.
- `grep -n -A2 '^name = "wgpu"$' Cargo.lock`.
- `~/.cargo/registry` does not exist on this machine (`ls -la ~/.cargo` shows
  only `bin` and `env`; `find / -type d -name "wgpu-types-*"` found nothing), so
  the wgpu limits came from docs.rs (see Q4).
- Byte counts computed with `python3 -c` (numbers shown in Q4 and Q5).

## Findings

### 1. CPU mesh build and refresh (`crates/tf_terrain/src/mesh.rs`)

- `TerrainVertex` (`mesh.rs:3-17`): `position [f32;3]`, `normal [f32;3]`,
  `color [f32;4]` (rgb = paint colour, a = preview highlight, `mesh.rs:9-12`),
  `uv [f32;2]`. `#[repr(C)]`, `Pod`. Size is **48 bytes**, checked by the test
  `crates/tf_render/src/lib.rs:1652-1654`
  (`assert_eq!(std::mem::size_of::<TerrainVertex>(), 48)`).
- `TerrainMesh` (`mesh.rs:21-25`): one `Vec<TerrainVertex>` and one `Vec<u32>`
  of indices for the whole terrain.
- `build_mesh` (`mesh.rs:29-54`): one vertex per grid point, `w*d` vertices,
  row by row (index `z*w + x`, `mesh.rs:33-42`); two triangles per cell,
  `(w-1)*(d-1)*6` u32 indices (`mesh.rs:43-52`). Position is
  `[x*spacing, height, z*spacing]` (`mesh.rs:36`); uv is from the grid across
  the whole terrain, (0,0) to (1,1) (`grid_uv`, `mesh.rs:57-62`).
- `update_vertices` (`mesh.rs:66-69`): calls `update_vertices_in` over the
  whole grid. Indices are never touched.
- `update_vertices_in` (`mesh.rs:74-93`): refreshes height (`position[1]`),
  normal and colour for the inclusive rectangle plus a one-point border
  (`mesh.rs:81-84`), writing `vertices[z*w + x]` (`mesh.rs:87`). It resets
  colour alpha to 0 through `rgba()` (`mesh.rs:90`, `mesh.rs:95-97`), so it
  clears any preview highlight in that area.

### 2. Renderer (`crates/tf_render/src/lib.rs`, `materials.rs`)

- Held as a single `terrain: Option<GpuMesh>` on `ViewportRenderer`
  (`lib.rs:406`); one terrain pipeline (`lib.rs:387`), vertex stride
  `size_of::<TerrainVertex>()` with 4 attributes (`lib.rs:523-527`), back-face
  culling only (`lib.rs:544`).
- `set_terrain` (`lib.rs:826-844`): creates a new vertex buffer
  (`VERTEX | COPY_DST`) and a new index buffer (`INDEX`) with
  `create_buffer_init` from the whole mesh, every call.
- `update_terrain_vertices` (`lib.rs:846-852`):
  `queue.write_buffer(&mesh.vertices, 0, vertex_bytes(vertices))` with the
  slice it is given. The app always passes the whole `self.mesh.vertices`
  (`apps/terraforge/src/viewport.rs:76`), so **yes, the whole vertex buffer is
  sent every time** vertices are dirty, even when a brush changed only a small
  rectangle. There is no offset/range version.
- Draw (`lib.rs:1207-1214`, inside `draw_into`, `lib.rs:1142`): if
  `parts.terrain`, set terrain pipeline, bind the whole vertex and index
  buffers, `draw_indexed(0..mesh.index_count, 0, 0..1)` — one draw call for
  the whole terrain — then `self.materials.draw_ground(&mut pass,
  mesh.index_count)`.
- `draw_ground` (`materials.rs:409-424`): for each ground material layer,
  set its pipeline and bind groups 1 and 2 and draw the same full
  `0..index_count` again, relying on the terrain buffers still being bound
  (doc comment `materials.rs:409-410`). So each ground material layer redraws
  the whole terrain. Ground pipelines use back-face culling and `LessEqual`
  depth without writing depth (`materials.rs:588-595`).
- Related upload: each ground material layer has a cover texture of
  `width x depth`, one byte per grid point (`materials.rs:320-332`,
  `materials.rs:398-403`), sent from `apps/terraforge/src/material_uses.rs:254-260`.
- **Frustum culling / LOD for terrain: none found.** `grep -rni
  "frustum\|cull\|lod"` over `crates/tf_render/src` and its shaders matches
  only pipeline `cull_mode` lines (`lib.rs:544`, `lib.rs:645`, `lib.rs:696`,
  `materials.rs:588`, `painted.rs:126`, `water.rs:133`) — triangle back-face
  culling on the GPU, not object culling. No match in
  `crates/tf_terrain/src`. (The only "lod" code in the app is for library
  objects, `apps/terraforge/src/library_ui.rs:1179`.)

### 3. Where the app builds, edits or uploads the terrain mesh

Fields (`apps/terraforge/src/app.rs:203-210`): `terrain: Heightmap`,
`paint: PaintLayers`, `mesh: TerrainMesh`, `mesh_rebuild: bool` ("whole mesh
must be re-sent", `app.rs:207`), `vertices_dirty: bool` ("only vertex data
needs re-sending", `app.rs:209`).

Build (whole new CPU mesh + `mesh_rebuild = true`):
- Start-up: `app.rs:346` (`build_mesh`), `app.rs:349` (`mesh_rebuild: true`).
- `terrain_changed_shape` (`app.rs:407-414`): rebuilds from
  `shown_heights()/shown_paint()` (the preview if any). Called from:
  - `after_history_step` on undo/redo when heights or paint changed
    (`app.rs:535-538`);
  - `apply_preview` (`terrain_tools.rs:99`), which covers new flat/hilly
    terrain, heightmap import, erosion, ramp and other previewed tools;
  - layer colour change (`terrain_tools.rs:354`) and layer removal
    (`terrain_tools.rs:376`);
  - project load via `after_scene_replaced` →
    `after_history_step(Changed::all())` (`project/mod.rs:453`) plus an extra
    `self.mesh_rebuild = true` (`project/mod.rs:454`);
  - a test, `project/tests.rs:91`.
- `refresh_mesh_after_preview` (`terrain_tools.rs:108-139`): when the preview
  has no area or changes the vertex count, `build_mesh` + `mesh_rebuild`
  (`terrain_tools.rs:133-136`).

Edit in place (+ `vertices_dirty = true`):
- Sculpt and paint strokes: `viewport.rs:352-358`, `update_vertices_in` over
  the brush's `points_in_circle` area (`viewport.rs:340`) or the area returned
  by `paint.paint` (`viewport.rs:318`).
- Preview with an area and same size: `terrain_tools.rs:129-132`.
- Paste of ground: `select_tool.rs:213-215`, `update_vertices` over the
  **whole** terrain.
- `highlight_preview` (`terrain_tools.rs:142-160`): writes
  `self.mesh.vertices[z*w + x].color[3]` to 1.0 or 0.0 for each point in the
  preview area (whole grid if area is `None`, `terrain_tools.rs:150`) by
  comparing shown vs real heights/paint (`terrain_tools.rs:152-156`); skipped
  when the preview changes the terrain size (`terrain_tools.rs:145-147`).
  Called at the end of `refresh_mesh_after_preview` (`terrain_tools.rs:138`).
  It does not set `vertices_dirty` itself; the caller just did.

Upload (only place): `viewport.rs:71-77`. If `mesh_rebuild`,
`renderer.set_terrain(&rs.device, &self.mesh)` and clear `vertices_dirty`;
else if `vertices_dirty`, `renderer.update_terrain_vertices(&rs.queue,
&self.mesh.vertices)` (whole slice). `terrain_moved` (`viewport.rs:64`,
`viewport.rs:71`) is also passed to water and scatter uploads
(`viewport.rs:65`, `viewport.rs:84-85`).

Readers only (no write): `water_ui.rs:445` reads `shown_heights()`.

### 4. Sizes, import, wgpu limit, buffer sizes

- `TERRAIN_SIZES = [129, 257, 513, 1025]` (`app.rs:28`); offered in the "New
  terrain size" combo box (`terrain_tools.rs:487-494`), only at
  `Detail::Full` (`terrain_tools.rs:486`).
- **Import can be bigger.** `import_heightmap` (`crates/tf_terrain/src/import.rs:78-85`)
  reads RAW of any square side (`import.rs:92-96`) or PNG of any width x height
  (`import.rs:113-118`); `build` rejects only < 2x2 (`import.rs:145-147`);
  `Heightmap::from_heights` has no upper limit
  (`crates/tf_terrain/src/heightmap.rs:143`). The app shows it as a preview with
  no size check (`terrain_tools.rs:627-662`). A loaded project can also carry
  any saved size (`project/mod.rs:453`).
- wgpu version: `Cargo.lock:3592-3593` `wgpu 30.0.2`; `Cargo.lock:3759-3760`
  `wgpu-types 30.0.2`; requested as `wgpu = "30"` in
  `crates/tf_render/Cargo.toml:19`.
- Default limits: crate source not on disk (see "How I searched"). From
  docs.rs, `Limits::default()` calls `Self::defaults()`, which has
  `max_buffer_size: 256 << 20` (256 MiB) and
  `max_texture_dimension_2d: 8192`, and the downlevel variants inherit the
  same `max_buffer_size`. Checked on wgpu-types **31.0.1** (lines 374, 455,
  479) and **29.0.3** (line 392 by the fetch tool's own count); I could not
  open a 30.0.2 page, so the 30.0.2 value is inferred from the versions either
  side (both 256 MiB), not seen.
- How the app gets its device: `apps/terraforge/src/main.rs:36-43` uses
  eframe's default `NativeOptions` with `Renderer::Wgpu`; no custom limits
  anywhere (`grep -rn "Limits\|required_limits\|max_buffer_size"` over apps
  and crates: no match). eframe / egui-wgpu are 0.38.1 (`Cargo.lock:732-733`,
  `Cargo.lock:792-793`). egui-wgpu 0.38.0's default device descriptor requests
  `Limits::downlevel_webgl2_defaults()` on GL and `Limits::default()`
  otherwise, with `max_texture_dimension_2d: 8192` on top (docs.rs setup.rs
  lines 260-277). So the device gets the 256 MiB default, not the adapter's
  maximum. (0.38.0 page read; lock has 0.38.1 — patch difference not checked.)
- Buffer sizes at 48 bytes/vertex (computed, `python3`):

  | Grid | Vertices | Vertex buffer | Index buffer (u32) | vs 256 MiB |
  |---|---|---|---|---|
  | 1025 x 1025 | 1,050,625 | 50,430,000 B (48.1 MiB) | 24.0 MiB | fits |
  | 2049 x 2049 | 4,198,401 | 201,523,248 B (192.2 MiB) | 96.0 MiB | fits, 75% of limit |
  | 4097 x 4097 | 16,785,409 | 805,699,632 B (768.4 MiB) | 402,653,184 B (384 MiB) | **both over the limit** |

  At 4097 `set_terrain` would ask wgpu for buffers 3x and 1.5x over
  `max_buffer_size`. At 2049 every dirty frame re-sends 192 MiB
  (whole-buffer `write_buffer`, Q2).

### 5. Undo storage

- `Snapshot` keeps whole copies: `heights: Option<Heightmap>`,
  `paint: Option<PaintLayers>` (`apps/terraforge/src/history.rs:23-26`);
  constructors `Snapshot::heights` / `Snapshot::paint`
  (`history.rs:65-77`). Undo and redo swap the snapshot with the scene
  (`history.rs:236-237`, `history.rs:407-422`), so a redo entry is the same
  size. Up to `MAX_STEPS = 50` entries (`history.rs:18`, `history.rs:400-402`).
- Where strokes take their "before":
  - Paint stroke start: `viewport.rs:312-317`,
    `Snapshot::paint(self.paint.clone())`.
  - Sculpt stroke start: `viewport.rs:329-335`,
    `Snapshot::heights(self.terrain.clone())`.
  - Pushed on stroke end only if something changed: `viewport.rs:364-370`.
  - Paste: `snapshot_for_paste` (`select_tool.rs:94-104`) clones both heights
    and paint when ground is pasted (`select_tool.rs:96-99`); taken at
    `select_tool.rs:205`, pushed `select_tool.rs:212`.
  - Also whole clones: `apply_preview` (`terrain_tools.rs:86-91`), layer
    removal (`terrain_tools.rs:369-373`).
- Storage: `Heightmap.heights: Vec<f32>` (`heightmap.rs:7-12`);
  `PaintLayers.weights: Vec<Vec<u16>>`, one `u16` per point per layer
  (`crates/tf_terrain/src/layers.rs:76-82`, `layers.rs:89`). Default layers:
  4 (Grass, Dirt, Rock, Sand, `layers.rs:38-45`); max 8 (`layers.rs:12`).
- 4097 x 4097 = 16,785,409 points (computed):
  - One sculpt stroke: 16,785,409 x 4 = **67,141,636 B (about 64 MiB)**.
  - One paint stroke, 4 layers: 16,785,409 x 2 x 4 = **134,283,272 B (about
    128 MiB)** (plus a few bytes of layer names).
  - 50 steps: about 3.1 GiB (sculpt) or 6.3 GiB (paint).
  - A ground paste stores both: about 192 MiB.
  - The clone happens on the first frame of every stroke, however small.

### 6. Other render paths with a different camera

Both go through the same `ViewportRenderer` and the same single terrain
`GpuMesh`, via `render_offscreen` → `draw_into`
(`crates/tf_render/src/offscreen.rs:89-121`).

- Movie frames, `render_movie_frame` (`apps/terraforge/src/timeline/render.rs:326-372`):
  camera is the timeline's free camera or the editor camera
  (`render.rs:360-364`), replaced by the shot's camera pose if any
  (`render.rs:365-368`, `camera_from_pose` in `timeline/mod.rs:211-219`, which
  copies position, yaw, pitch, fov). `scene_frame(&cam, ..., overlays=false)`
  (`render.rs:370`) sets `view_proj: camera.view_projection(aspect)` and
  `camera_pos: camera.position` (`viewport.rs:517-519`).
  `renderer.render_image` (`render.rs:371`) draws `DrawParts::VIEW`, terrain
  included (`lib.rs:1112-1121`; `offscreen.rs:30-39`). The view-projection is
  `projection * view` with near 0.1 / far 5000 by default
  (`crates/tf_core/src/camera.rs:27-28`, `camera.rs:87-93`).
- Render art, `art_step` (`apps/terraforge/src/render_art.rs:1004-1090`):
  draws each prepared `FrameJob` with `renderer.render_offscreen(..., &f.frame,
  ..., f.parts, f.objects)` (`render_art.rs:1039-1046`). Frames that include
  terrain:
  - Still: `view_frame` + `DrawParts::SCENE` (`render_art.rs:1137-1151`).
  - Weather sheet: `view_frame` + `DrawParts::VIEW` minus previews
    (`render_art.rs:1393-1413`).
  - `view_frame` (`render_art.rs:1435-1450`): `view_proj:
    self.camera.view_projection(aspect)`, `camera_pos: self.camera.position`
    (the editor camera).
  - Icons, cards and clip sheets use `subject_frame` (`render_art.rs:1453-1464`,
    `view_proj: view.view_proj`, `camera_pos: view.eye` from a fitted
    camera) with `subject_parts` (`render_art.rs:1487-1493`), built on
    `DrawParts::NONE`, so **terrain is off** for those.
  - Base for all: `art_frame_base` (`render_art.rs:1467-1484`) starts with
    `view_proj: Mat4::IDENTITY`, `camera_pos: Vec3::ZERO`, overwritten by the
    two builders above.
- `FrameSettings` itself (`crates/tf_render/src/lib.rs:72-95`): camera data is
  only `view_proj: Mat4` and `camera_pos: Vec3`; converted to uniforms with an
  inverse view-proj at `lib.rs:104-106`. The editor view uses the same
  builder (`viewport.rs:487-495`) and `renderer.render`
  (`viewport.rs:152`, `lib.rs:1102-1107`).

## What I could not check, and why

- wgpu-types 30.0.2's own `limits.rs`: no local cargo registry on this machine,
  and no docs.rs page for 30.0.2 came up in search (I only open addresses that
  a search returned). The 256 MiB figure is inferred from 29.0.3 and 31.0.1.
- egui-wgpu 0.38.1 vs the 0.38.0 page I read: patch difference not checked.
- Whether a real GPU adapter would allow more than 256 MiB: the app never asks
  for adapter limits, so the default applies, but I did not run the app.
- I did not build or run anything; all figures are from reading code and
  arithmetic.

## Open questions

A. Undo for big terrains: (a) keep whole-terrain clones and cap terrain size;
   (b) store only the chunks / tiles a stroke touched, like the plant undo
   already does with `FoliageDiff` (`history.rs:38-39`) — **suggested**;
   (c) compress snapshots.

B. GPU layout: (a) one vertex/index buffer per chunk, each under 256 MiB, and
   upload only dirty chunks — **suggested**; (b) keep one buffer but add a
   ranged `write_buffer` for the dirty rows; (c) ask egui-wgpu for the
   adapter's limits instead of the defaults.

C. Index buffer: (a) one shared index buffer per chunk size, reused by every
   chunk with a base vertex — **suggested**; (b) one index buffer per chunk.

D. Ground material layers redraw the full index range per layer
   (`materials.rs:422`): (a) make `draw_ground` take a chunk's range so it
   follows chunking — **suggested**; (b) leave as is.

## Sources

- Files and lines as cited above, under /home/claude/terraforge.
- https://docs.rs/wgpu-types/latest/src/wgpu_types/limits.rs.html (page was
  wgpu-types 31.0.1)
- https://docs.rs/crate/wgpu-types/29.0.3/source/src/limits.rs
- https://docs.rs/egui-wgpu/latest/src/egui_wgpu/setup.rs.html (page was
  egui-wgpu 0.38.0)
