# Design: terrain chunks
Date: 2026-12-18. Mode: standard. Size: full. Approved by the user on 2026-12-18 (typed "approve" in the main channel).

## 1 Intent
Split the terrain into square pieces ("chunks") so big terrains (2049 and 4097 points a side) are quick to sculpt, paint, undo and look at. It is the last unbuilt part of roadmap M1 (docs/DESIGN.md, section 7). Success: a 4097 x 4097 terrain opens, sculpts and paints smoothly, undo stays small, and small terrains look and behave exactly as before.

## 2 Goals, non-goals, anti-goals
Goals:
- The GPU holds one mesh per chunk. A brush stroke re-sends only the chunks it touched.
- Chunks the camera can't see are not drawn.
- Far-away chunks are drawn with fewer points (level of detail, "LOD").
- Undo for a stroke or paste keeps only the chunks it changed, not a whole copy of the terrain.
- New terrain sizes 2049 and 4097 in the size menu.

Non-goals (this round):
- Exporting a big terrain as several Unity terrains (tiles). Unity's own limit is 4097 points, so 4097 still exports as one.
- Loading chunks from disk as the camera moves (streaming). The whole terrain stays in memory.
- Any change to project files or export files.

Anti-goals (worse even if it works):
- Gaps or seams between chunks.
- Detail visibly popping in near the camera.
- Small terrains (129 to 1025) looking different or getting slower.
- Changing the ground lookup that scatter, foliage and water use (docs/TERRAIN.md, "Lookup for tools that place things on the ground").

## 3 Constraints
From docs/research/2026-12-18-terrain-chunks.md:
- Today the whole terrain is one mesh, one 48-byte vertex per point (crates/tf_terrain/src/mesh.rs:3-54).
- Every brush frame re-sends the whole vertex buffer (crates/tf_render/src/lib.rs:846-852, apps/terraforge/src/viewport.rs:76).
- One draw call for the terrain, and each ground material layer redraws all of it (lib.rs:1207-1214, materials.rs:411-424). No culling, no LOD.
- wgpu's default largest buffer is 256 MiB. A 4097 terrain needs 768 MiB of vertices, so it can't be drawn today.
- Undo copies the whole terrain per stroke: about 64 MiB per sculpt stroke and 128 MiB per paint stroke at 4097, up to 50 steps (history.rs:18, viewport.rs:312-335).
- Movie frames draw with the timeline camera; render-art stills with the editor camera (timeline/render.rs:360-371, render_art.rs:1148). Both give `view_proj` and `camera_pos`.
- The code rule: only apps/terraforge knows about windows and UI; tf_terrain has no GPU code (docs/DESIGN.md section 4).

## 4 Approaches
A. Chunks, level of detail, culling and chunk undo. Gains: every goal; 4097 works on ordinary graphics cards. Costs: the most code (tf_terrain, tf_render, the app, history).
B. Chunks and culling, no level of detail. Gains: simpler, nothing ever coarsens. Costs: looking across a 4097 terrain still draws about 33 million triangles, which is slow on most cards.
C. Keep one mesh, send only changed rows, and ask the card for its real buffer limit. Gains: smallest change. Costs: 4097 still fails on many cards, everything is still drawn every frame, undo stays huge.

Recommended: A, because it is the only one that makes 4097 usable, and the level of detail is set so near ground never changes. The user chose A.

## 5 Decided
- Approach A. (user)
- Chunk size: 64 x 64 cells (65 x 65 points). Neighbouring chunks share their edge points. Edge chunks of odd-sized imports are smaller. (Manager's call)
- Each chunk's mesh is built from the heightmap and paint, with normals from the whole heightmap, so lighting matches across edges. UVs stay whole-terrain grid UVs. (Manager's call)
- Level of detail only for terrains bigger than 1025 points a side. Terrains of 1025 or fewer always draw every point with no skirts, so they look exactly as before, pixel for pixel. Culling applies to every size, since it never changes the picture. (Manager's call)
- Level of detail: a chunk uses every 1st, 2nd, 4th, 8th or 16th point. It uses step s only when one step of s cells, seen from the camera at the nearest point of the chunk's box, covers at most 3 pixels of the picture being drawn. The pixel size comes from the picture's height in pixels and the camera's field of view, so a 4K still or a zoomed lens keeps more detail. With 1 m spacing on a 1080p view this keeps full detail out to about 670 m. (Manager's call)
- Gaps between chunks of different detail are hidden by "skirts": a strip hanging straight down from each inner edge, as deep as the chunk's height range plus one cell. The terrain's outer edges get no skirt. (Manager's call)
- Detail is chosen for whichever camera draws: the editor camera, each movie frame's camera, and render-art's camera. (Manager's call)
- Culling: the renderer skips chunks whose box is outside the camera's view, every frame. (Manager's call)
- Upload: only chunks that changed, or whose detail changed, are rebuilt and re-sent. (Manager's call)
- Ground material layers draw chunk by chunk with the same culling. (Manager's call)
- The preview tint (points a preview would change) keeps working on chunks. (Manager's call)
- Undo: sculpt, paint and paste strokes store only the chunks whose heights or paint changed. If the paint layers themselves changed (added, removed), the whole paint is stored as today. Whole-terrain actions (new terrain, import, erode whole terrain, auto paint) are unchanged. (Manager's call)
- Undo memory: on top of the 50-step limit, history drops its oldest steps once the terrain data it holds passes 1 GiB, so repeated whole-terrain actions at 4097 can't use up memory. (Manager's call)
- Size menu: 129, 257, 513, 1025, 2049, 4097. Import and project load must accept these sizes. (Manager's call)
- Public API: `build_mesh` and `update_vertices` keep their single-mesh behaviour for other crates, tests and examples. `Renderer::set_terrain` becomes "one chunk holding this whole mesh", for examples and small meshes. The app itself always uses chunks. (Manager's call)
- Done tests (headless, no graphics card needed): a 4097 terrain at full detail has no chunk buffer over 256 MiB; one brush frame marks only the chunks under the brush; a sculpt or paint stroke's undo stores only touched chunks (for example under 2 MiB for a 20 m brush stroke on 4097); undo and redo of a chunk stroke restore the exact heights and paint; chunk meshes match `build_mesh` heights, normals, colours and UVs at shared points; neighbouring chunks share identical edge vertices at full detail; a skirt sits under every inner edge and none on outer edges; a chunk outside the view is culled; small terrains choose full detail at any distance. Frame rate on a real graphics card can't be measured here and will be reported as not checked. (Manager's call)
- Docs: docs/TERRAIN.md gets a "Big terrains and chunks" section; docs/DESIGN.md roadmap M1 marks chunking built. (Manager's call)

## 6 Left to the builder
- Names of new types and functions.
- One index buffer per chunk or shared ones.
- Whether to add a small margin so a chunk doesn't flip detail every frame at the boundary.

Known gaps, not fixed this round: erode whole terrain and auto paint on 4097 run in one go and may pause the app for a few seconds; exporting tiles for Unity.

## 7 Builder check
1. Small terrains get LOD? Answered: no, only above 1025 points (section 5). Minor.
2. Anything else drawing the terrain (shadows, reflections, picking)? Answered from research: the main view pass is the only terrain draw (crates/tf_render/src/lib.rs:1207); picking uses the heightmap, not the mesh. Answered.
3. Numbers for "done"? Done tests listed in section 5; frame rate reported as not checked. Minor (Manager's call).
4. Fixed 0.003 or scaled by picture size and lens? Scaled by picture height and field of view (section 5). Minor (Manager's call).
5. Old single-mesh calls at 4097? `build_mesh` stays single-mesh; `set_terrain` becomes one chunk; the app uses chunks. Minor (Manager's call).
6. Whole-terrain actions and their undo at 4097? They must work; undo gets a 1 GiB cap; slow erosion is a known gap. Minor (Manager's call).
