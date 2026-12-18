# Decisions log

Choices made while writing specs, newest first. Entries marked
"Documentation agent proposal - needs the user's approval" are not approved
yet.

## 2026-12-18: terrain chunks (docs/systems/terrain-chunks.md)

Each entry below is a **Documentation agent proposal - needs the user's
approval**. The design (docs/design/2026-12-18-terrain-chunks-design.md)
left these open or did not mention them.

1. **No CPU copy of chunk meshes.** Chunk meshes are built when they must be
   sent and then dropped; the GPU holds the only copy. Why: a full-detail
   copy of every chunk at 4097 would take about 830 MB of memory. A 65 x 65
   chunk builds quickly. (Spec 3.1, 3.2.)
2. **One vertex buffer and one index buffer per chunk, `u32` indices.** The
   design left shared index buffers open. Per-chunk buffers are simpler
   because edge chunks differ in size and skirts differ by chunk. Same-size
   re-sends reuse the buffers. (Spec 2.3.)
3. **Skirts drawn from both sides** (two windings per strip). Why: the gap a
   skirt must hide can be seen from either chunk's side, and the terrain
   pipeline culls back faces (`crates/tf_render/src/lib.rs:544`). (Spec 1.4.)
4. **Hysteresis on.** A chunk gets finer at once, and coarser only when the
   coarser step fits in 2.4 pixels (3 x 0.8). This never breaks the 3-pixel
   rule. (Spec 1.5.)
5. **`FrameSettings` gains `fov_y` and `picture_height`.** `picture_height`
   0 means "not known", which gives full detail. Each drawing path (editor
   view, movie frame, render-art picture) sets it right before sending
   chunks. (Spec 2.1, 3.7.)
6. **Hidden dirty chunks are dropped from the GPU**, not rebuilt, and are
   built again when seen. Why: no chunk is ever left on the GPU with old
   heights, so culling boxes always match. (Spec 3.1.)
7. **Ground material cover is re-sent only when paint changes**, not on
   sculpt frames. Cover depends only on paint
   (`apps/terraforge/src/material_uses.rs:233-237`). (Spec 3.7.)
8. **The Erode brush's changed area includes the reach of its drops**
   (kernel reach plus 2 cells). Used to mark chunks and store undo. Today
   the view refreshes only the circle, which can miss Erode's outer
   changes. (Spec 1.6.)
9. **`update_terrain_vertices` is kept** for single-mesh users, writing into
   chunk 0 and recomputing its box. It now takes `&mut self`. (Spec 2.3.)
10. **Undo patches store each chunk's own points only** (no shared edge
    points), so a stroke that reaches a neighbour chunk later still undoes
    exactly. (Spec 1.8.)
11. **History terrain cap counts undo and redo entries, and always keeps the
    newest step.** `Changed` gains `terrain_area`, so undoing a patch
    re-sends only its chunks. (Spec 3.8.)
12. **Ground material layers are drawn layer by layer over all visible
    chunks**, not chunk by chunk. Same picture, fewer pipeline switches.
    (Spec 2.4.)
13. **Stroke work moves into `stroke_frame`**, a method with no window
    input, so stroke and undo tests run headless. (Spec 3.4.)
14. **The LOD distance uses the chunk box with skirts included.** This only
    ever makes a chunk count as nearer, so it gets the same or more detail.
    (Spec 1.3, 1.5.)
15. **No cap on chunk rebuilds per frame.** A cap would show the wrong
    detail for a few frames; listed as a known gap instead. (Spec, Known
    gaps 4.)
