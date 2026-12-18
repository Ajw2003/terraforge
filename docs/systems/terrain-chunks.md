# Terrain chunks

**In short:** the terrain is cut into square pieces of 64 x 64 cells
("chunks"). The graphics card holds one small mesh per chunk, so a brush
stroke re-sends only the chunks it touched, chunks the camera can't see are
skipped, and on terrains bigger than 1025 points a side, far chunks are drawn
with fewer points. Undo for a stroke or paste keeps only the chunks it
changed. Terrains of 2049 and 4097 points a side become possible. Terrains of
1025 points or fewer look exactly as before.

Status: built on the `terrain-chunks` branch (2026-12-18). Approved design:
`docs/design/2026-12-18-terrain-chunks-design.md`. Research:
`docs/research/2026-12-18-terrain-chunks.md`. Choices this spec had to make
are in `docs/decisions-log.md` (entries dated 2026-12-18, "Documentation
agent proposal"). Line numbers below are from the `terrain-chunks` branch as
read on 2026-12-18.

## Key words

- **Point:** one grid sample of the heightmap. A terrain "4097 a side" has
  4097 x 4097 points and 4096 x 4096 cells.
- **Cell:** the square between four neighbouring points.
- **Chunk:** a rectangle of up to 64 x 64 cells (65 x 65 points).
  Neighbouring chunks share their edge points.
- **Step (detail step):** a chunk mesh uses every 1st, 2nd, 4th, 8th or 16th
  point. Step 1 is full detail.
- **LOD (level of detail):** choosing a coarser step for chunks far from the
  camera.
- **Skirt:** a strip hanging straight down from a chunk's edge. It hides the
  thin gaps that appear where two chunks with different steps meet.
- **Inner edge:** a chunk edge shared with another chunk. **Outer edge:** an
  edge on the border of the whole terrain.
- **Culling:** not drawing a chunk whose box is outside the camera's view.
- **Chunk box (bounds):** the smallest axis-aligned box holding the chunk,
  skirts included.
- **Dirty chunk:** a chunk whose GPU mesh no longer matches the heights,
  paint or preview tint.
- **Patch:** an undo record holding the old heights and/or paint of some
  chunks only.
- **Owned points of a chunk:** the points that belong to that chunk alone, so
  every point belongs to exactly one chunk (used by patches).
- **MiB / GiB:** 1 MiB = 1,048,576 bytes; 1 GiB = 1,073,741,824 bytes.

## What it does and why

Today the whole terrain is one mesh of 48-byte vertices
(`crates/tf_terrain/src/mesh.rs:3-54`), every brush frame re-sends the whole
vertex buffer (`crates/tf_render/src/lib.rs:846-852`,
`apps/terraforge/src/viewport.rs:76`), the terrain is one draw call with no
culling or LOD (`lib.rs:1207-1214`), and each sculpt or paint stroke stores a
whole copy of the terrain for undo (`viewport.rs:312-335`,
`history.rs:23-26`). A 4097 terrain needs 768 MiB of vertices, three times
wgpu's default 256 MiB buffer limit (research, question 4), so it can't be
drawn at all.

With chunks:

1. Each chunk is its own GPU mesh, at most 215,280 bytes of vertices, so no
   buffer ever nears 256 MiB.
2. A brush frame marks only the chunks under the brush; only those are
   rebuilt and re-sent.
3. Every frame, chunks outside the view are not drawn (all sizes; this never
   changes the picture).
4. On terrains bigger than 1025 points a side, each chunk uses the coarsest
   step whose cells still look 3 pixels or smaller from the camera. Skirts
   under inner edges hide the gaps. Terrains of 1025 or fewer always use
   step 1 and no skirts.
5. Undo for sculpt, paint and paste stores only the chunks they changed.
   History also drops its oldest steps once it holds more than 1 GiB of
   terrain data.
6. The size menu offers 2049 and 4097.

Unchanged on purpose: the ground lookup other tools use
(`docs/TERRAIN.md`, "Lookup for tools that place things on the ground"),
project files, export files, `tf_terrain::build_mesh`,
`tf_terrain::update_vertices` and `update_vertices_in`.

## Spec

### 1. tf_terrain (no GPU code)

New files `crates/tf_terrain/src/chunks.rs` and
`crates/tf_terrain/src/patch.rs`. Add `mod chunks;` and `mod patch;` to
`crates/tf_terrain/src/lib.rs` and these re-exports next to the `mesh`
re-export (`lib.rs:26`):

```rust
pub use chunks::{
    CHUNK_CELLS, LOD_ABOVE_POINTS, LOD_COARSEN_FACTOR, LOD_MAX_PIXELS, LOD_STEPS, ChunkBounds,
    ChunkGrid, InnerEdges, LodView, build_chunk_mesh, choose_step, chunk_bounds, chunk_mesh_size,
    skirt_depth,
};
pub use patch::TerrainPatch;
```

All rectangles below are grid points `(x0, z0, x1, z1)`, inclusive, the
same form `Heightmap::points_in_circle` returns (`heightmap.rs:186-207`).

#### 1.1 Constants (`chunks.rs`)

| Name | Value | Meaning |
|---|---|---|
| `CHUNK_CELLS` | `64` (`usize`) | Cells per chunk side |
| `LOD_STEPS` | `[1, 2, 4, 8, 16]` (`[usize; 5]`) | Allowed steps |
| `LOD_ABOVE_POINTS` | `1025` (`usize`) | LOD and skirts only when width or depth is greater than this |
| `LOD_MAX_PIXELS` | `3.0` (`f32`) | Largest on-screen size of one step |
| `LOD_COARSEN_FACTOR` | `0.8` (`f32`) | Hysteresis: to get coarser, the coarser step must fit in `3.0 * 0.8 = 2.4` pixels |

#### 1.2 `ChunkGrid`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkGrid { width: usize, depth: usize, cols: usize, rows: usize }
```

| Function | Result |
|---|---|
| `ChunkGrid::new(width, depth) -> Self` | Panics with "a chunk grid needs at least 2x2 points" if either is below 2. `cols = (width - 1).div_ceil(64)`, `rows = (depth - 1).div_ceil(64)` |
| `ChunkGrid::for_heightmap(hm: &Heightmap) -> Self` | `new(hm.width(), hm.depth())` |
| `width()`, `depth()`, `cols()`, `rows()` | Fields |
| `count() -> usize` | `cols * rows` |
| `index(cx, cz) -> usize` | `cz * cols + cx` (row by row, +X first, like the heightmap) |
| `coords(i) -> (usize, usize)` | `(i % cols, i / cols)` |
| `points(i) -> (usize, usize, usize, usize)` | `x0 = cx * 64`, `x1 = min(x0 + 64, width - 1)`, same for z. Neighbours share edge points |
| `owned(i) -> (usize, usize, usize, usize)` | Same `x0, z0`; `x1 = width - 1` for the last column, else `x0 + 63`; same for z. Every point is owned by exactly one chunk |
| `uses_lod() -> bool` | `width > LOD_ABOVE_POINTS \|\| depth > LOD_ABOVE_POINTS` |
| `inner_edges(i) -> InnerEdges` | `pub struct InnerEdges { pub low_x: bool, pub high_x: bool, pub low_z: bool, pub high_z: bool }`; `low_x = x0 > 0`, `high_x = x1 < width - 1`, `low_z = z0 > 0`, `high_z = z1 < depth - 1` (using `points(i)`); derives `Clone, Copy, Debug, PartialEq, Eq` |
| `chunks_touching(rect) -> Vec<usize>` | Grow `rect` by one point on every side, clamp to the grid, return every chunk whose `points(i)` rectangle overlaps it, ascending. Empty if `rect` has `x0 > x1` or `z0 > z1`. The one-point border is there because a height change at a point changes the normals of its four neighbours (`heightmap.rs:87-99`), the same border `update_vertices_in` uses (`mesh.rs:81-84`) |

Examples: 4097 x 4097 gives 64 x 64 = 4096 chunks. 129 gives 2 x 2. 1090 x
1030 gives 18 x 17; its last column is points 1088..=1089 (one cell) and its
last row is points 1024..=1029 (five cells). A 2 x 2 or 65 x 65 terrain is one
chunk; 66 x 66 is 2 x 2 chunks.

#### 1.3 Bounds and skirt depth

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChunkBounds { pub min: Vec3, pub max: Vec3 }   // Vec3 = tf_core::glam::Vec3
```

- `skirt_depth(hm, grid, i) -> f32`: `(hi - lo) + hm.spacing()`, where `lo`
  and `hi` are the lowest and highest height over all points in
  `grid.points(i)`. Fold with `f32::min` / `f32::max` starting from
  `f32::MAX` / `f32::MIN` (NaN is skipped, as in `Heightmap::range`,
  `heightmap.rs:66-70`); if no height is finite (`lo > hi` after the fold),
  use `lo = hi = 0.0`.
- `chunk_bounds(hm, grid, i) -> ChunkBounds`: with `(x0, z0, x1, z1) =
  grid.points(i)`, `s = hm.spacing()`, `skirt = if grid.uses_lod() {
  skirt_depth(..) } else { 0.0 }`: `min = (x0*s, lo - skirt, z0*s)`,
  `max = (x1*s, hi, z1*s)`.
- Both panic with "chunk grid and heightmap differ in size" if
  `ChunkGrid::for_heightmap(hm) != *grid`.

#### 1.4 Chunk mesh

```rust
pub fn build_chunk_mesh(
    hm: &Heightmap,
    paint: &PaintLayers,
    grid: &ChunkGrid,
    chunk: usize,
    step: usize,
    tint: Option<&dyn Fn(usize, usize) -> bool>,
) -> TerrainMesh
```

Panics if `!paint.fits(hm)` ("paint layers and heightmap differ in size",
the message `build_mesh` uses, `mesh.rs:30`), if the grid does not match
`hm`, if `chunk >= grid.count()`, or if `step` is not in `LOD_STEPS`. Any
step is accepted on any grid (the LOD rule, not this function, keeps small
terrains at step 1). Indices start at 0 for each chunk.

Columns and rows used, with `(x0, z0, x1, z1) = grid.points(chunk)`:
`xs = (x0..x1).step_by(step)` followed by `x1`; `zs` the same along z. So
the chunk's corners are always included, and a chunk narrower than `step`
cells uses only its corners. `nx = xs.len()`, `nz = zs.len()`.

Surface vertex for `(i, j)`, `x = xs[i]`, `z = zs[j]`, stored at index
`j * nx + i`:

```rust
TerrainVertex {
    position: [x as f32 * s, hm.get(x, z), z as f32 * s],
    normal: hm.normal(x, z).to_array(),        // whole-heightmap normal
    color: [r, g, b, a],                        // [r, g, b] = paint.color(x, z)
    uv: grid_uv(x, z, hm.width(), hm.depth()),  // whole-terrain grid UV, mesh.rs:57-62
}
```

`a = 1.0` if `tint` is `Some(f)` and `f(x, z)` is true, else `0.0`. With
`tint = None` and step 1 every surface vertex equals the `build_mesh` vertex
at the same point, bit for bit (`mesh.rs:35-40`).

Surface indices, for `j in 0..nz-1`, `i in 0..nx-1`: `a = j*nx + i`,
`b = a + 1`, `c = a + nx`, `d = c + 1`; push `[a, c, b, b, c, d]`. This is
the `build_mesh` order (`mesh.rs:46-50`: point, below, right, right, below,
diagonal), so at step 1 the chunks' triangles together are exactly
`build_mesh`'s triangles, wound counter-clockwise seen from above.

Skirts, only when `grid.uses_lod()`, appended after the surface in this
order, each only if that edge is inner (`grid.inner_edges(chunk)`): low z
(`z = z0`, points along `xs`), high z (`z = z1`, along `xs`), low x
(`x = x0`, along `zs`), high x (`x = x1`, along `zs`). For an edge whose
surface vertex indices are `t[0..n]` in increasing x or z order:

1. Append `n` vertices `b[k]`: a copy of vertex `t[k]` with
   `position[1] -= skirt_depth(hm, grid, chunk)`. Normal, colour (tint
   included) and UV are copied unchanged.
2. For `k in 0..n-1` push both windings, so the skirt shows from either
   side: `[t[k], b[k], t[k+1], t[k+1], b[k], b[k+1]]` and
   `[t[k], t[k+1], b[k], t[k+1], b[k+1], b[k]]`.

Outer edges never get a skirt.

`chunk_mesh_size(grid, chunk, step) -> (usize, usize)` returns (vertex
count, index count) without building: vertices `nx*nz` plus `nx` for each
inner z edge and `nz` for each inner x edge (skirts only when
`grid.uses_lod()`); indices `(nx-1)*(nz-1)*6` plus `(nx-1)*12` per inner z
edge and `(nz-1)*12` per inner x edge. Largest chunk anywhere (an interior
chunk at step 1 on a LOD grid): 4485 vertices = 215,280 bytes and 27,648
indices = 110,592 bytes.

#### 1.5 LOD choice

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodView {
    /// Camera position, world units.
    pub camera_pos: Vec3,
    /// Vertical field of view, radians.
    pub fov_y: f32,
    /// Height of the picture being drawn, pixels. 0 = not known.
    pub picture_height: u32,
}

pub fn choose_step(
    grid: &ChunkGrid,
    bounds: &ChunkBounds,
    spacing: f32,
    view: &LodView,
    previous: Option<usize>,
) -> usize
```

Rule, in order:

1. If `!grid.uses_lod()`, return 1.
2. If `view.picture_height == 0`, or `view.fov_y` is not finite or not in
   `(0, π)`, or `spacing` is not finite or not above 0, return 1.
3. `d` = distance from `view.camera_pos` to the nearest point of the box
   (clamp the camera position into `[min, max]` per axis, then measure). If
   `d` is not finite, return 1. If `d == 0` (camera inside the box), return 1.
4. One pixel covers `p = 2 * d * tan(fov_y / 2) / picture_height` world
   units at distance `d`. Step `s` covers `pixels(s) = s * spacing / p`
   pixels.
5. `ideal(limit)` = the largest `s` in `LOD_STEPS` with
   `pixels(s) <= limit` (always at least 1).
6. With `fine = ideal(LOD_MAX_PIXELS)`: if `previous` is `None` or
   `fine <= previous`, return `fine`. Otherwise (it would get coarser)
   return `max(previous, ideal(LOD_MAX_PIXELS * LOD_COARSEN_FACTOR))`.

Step 6 never breaks the 3-pixel rule: getting finer is immediate; getting
coarser waits until the coarser step fits in 2.4 pixels. With 1 m spacing,
a 60° field of view and a 1080-pixel picture, step 2 is allowed from
623.5 m, 4 from 1247.1 m, 8 from 2494.2 m and 16 from 4988.3 m; with
hysteresis, a chunk at step 1 turns to step 2 only from 779.4 m. (The design
says "about 670 m"; see open question A in the Documentation agent's report.
This spec follows the rule as written.)

#### 1.6 `Brush::changed_area` (`brush.rs`)

```rust
/// Grid points one frame of this brush at world `center` may change:
/// the circle, and for Erode also how far its drops dig and soil slides.
pub fn changed_area(&self, hm: &Heightmap, center: Vec2) -> Option<(usize, usize, usize, usize)>
```

`None` if `self.radius <= 0.0`. Otherwise `hm.points_in_circle(center,
self.radius + reach)` with `reach = 0.0` for every mode except Erode, and
for Erode `reach = (k + 2.0) * hm.spacing()` where
`k = (self.erosion.clamped().channel_width / hm.spacing() * 0.5).max(0.5).ceil()`.
Why: Erode digs with a kernel of reach `k` cells around a drop
(`erosion.rs:359-372`, `dig` at `erosion.rs:439-451`), rounds the drop
position (half a cell), and crumbling moves soil one point past its area
(`erosion.rs:202-215`). Today the view refreshes only `points_in_circle`
for every mode (`viewport.rs:340`); Erode's outer changes could be missed.

#### 1.7 Rectangle copy helpers

- `Heightmap::copy_rect(&self, rect) -> Vec<f32>`: heights in `rect`, row by
  row (+X first). `Heightmap::paste_rect(&mut self, rect, data: &[f32])`:
  writes them back; panics if `data.len()` is not the rectangle's point
  count. (`heightmap.rs`.)
- `PaintLayers::copy_rect(&self, rect) -> Vec<Vec<u16>>`: one list per
  layer, row by row. `PaintLayers::paste_rect(&mut self, rect, data:
  &[Vec<u16>])`: writes them back; panics if the layer count or a list
  length differs. Weights are copied as stored, so sums stay at `u16::MAX`.
  (`layers.rs`; needed because `weights` is private, `layers.rs:81`.)

#### 1.8 `TerrainPatch` (`patch.rs`)

```rust
/// Heights and paint of some chunks as they were, for undo.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainPatch {
    grid: ChunkGrid,
    layer_count: usize,
    chunks: std::collections::BTreeMap<usize, PatchChunk>,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct PatchChunk { heights: Option<Vec<f32>>, paint: Option<Vec<Vec<u16>>> }
```

Values are stored over each chunk's `owned` rectangle, so no point is held
twice. (Holding shared edge points in two chunks captured at different
moments of a stroke would restore the wrong value on undo.)

| Function | Behaviour |
|---|---|
| `new(hm, paint) -> Self` | Empty; remembers `ChunkGrid::for_heightmap(hm)` and `paint.layers().len()`. Panics if `!paint.fits(hm)` |
| `capture_heights(&mut self, hm, rect)` | Clamp `rect` to the grid; for every chunk whose `owned` rectangle overlaps it and holds no heights yet, store `hm.copy_rect(owned)`. Call it **before** changing heights |
| `capture_paint(&mut self, paint, rect)` | Same for paint with `paint.copy_rect(owned)`. Panics with "terrain patch does not fit the terrain" if the layer count differs from `layer_count` |
| `is_empty() -> bool` | No chunk held |
| `chunk_count() -> usize` | Chunks held |
| `holds_heights()`, `holds_paint() -> bool` | Any chunk holds that part |
| `bytes() -> usize` | 4 per height plus 2 per paint weight held |
| `area() -> Option<(usize, usize, usize, usize)>` | Smallest rectangle around the held chunks' `owned` rectangles; `None` if empty |
| `swap(self, hm, paint) -> TerrainPatch` | For each held part: copy what is there now, paste the stored values, keep the copy. Returns a patch with the same chunks and parts holding the values that were replaced (redo is the same call on the result). Panics with "terrain patch does not fit the terrain" if the grid, `paint.fits(hm)` or (when paint is held) the layer count differ |

The layer count always fits: a patch is made by a stroke or paste, which
can't add or remove layers, and adding or removing a layer stores the whole
paint as today (`terrain_tools.rs:369-376`, `terrain_tools.rs:393-398`), so
history always restores the layer list before it reaches a patch.

#### 1.9 Kept as they are

`build_mesh`, `grid_uv`, `update_vertices`, `update_vertices_in`,
`TerrainMesh`, `TerrainVertex` (48 bytes) keep their code and behaviour.
The app stops calling `build_mesh` and the `update_*` functions; examples,
`tf_water` and tests still use them.

### 2. tf_render

#### 2.1 `FrameSettings` (`lib.rs:72-95`): two new fields

Add at the end of the struct:

```rust
    /// Vertical field of view of the drawing camera, radians. Used by the
    /// editor to choose terrain detail; the renderer does not read it.
    pub fov_y: f32,
    /// Height in pixels of the picture this frame is drawn into. 0 = not
    /// known (terrain detail then stays full). The renderer does not read it.
    pub picture_height: u32,
```

`FrameSettings` has `view_proj` and `camera_pos` but no field of view or
picture size today, so the LOD rule can't be worked out from it. Every
struct literal must set the two fields:

| Where | `fov_y` | `picture_height` |
|---|---|---|
| `apps/terraforge/src/viewport.rs:517` (`scene_frame`) | `camera.fov_y` | `0`; callers set it (section 3.7) |
| `apps/terraforge/src/render_art.rs:1469` (`art_frame_base`) | `60f32.to_radians()` | `0`; `art_step` sets it (section 3.7) |
| `apps/terraforge/src/render_art.rs:1437` (`view_frame`) | `self.camera.fov_y` (add the field before `..self.art_frame_base()`) | inherited `0` |
| `apps/terraforge/src/render_art.rs:1800` (test) | `1.0` | `64` |
| `crates/tf_render/examples/look_shots.rs:80` | `camera.fov_y` | `H` |
| `crates/tf_render/examples/plant_shots.rs:94` | `camera.fov_y` | `H` |
| `crates/tf_render/tests/offscreen.rs:19` | `30f32.to_radians()` | `0` |

`render_art.rs:1458` (`subject_frame`) inherits both from `art_frame_base`;
those frames never draw terrain (`render_art.rs:1487-1493`).

#### 2.2 `Frustum` (new file `crates/tf_render/src/frustum.rs`)

```rust
/// The six planes of a camera's view, for skipping boxes it can't see.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum { planes: [Vec4; 6] }

impl Frustum {
    pub fn from_view_proj(m: Mat4) -> Self;
    /// False only when the box is wholly outside one plane. A box with a
    /// value that is not finite counts as seen.
    pub fn sees_box(&self, min: Vec3, max: Vec3) -> bool;
}
```

Planes from the rows `r0..r3` of `m` (`m.row(i)`), for wgpu's 0..1 depth
(`camera.rs:86-89`): left `r3 + r0`, right `r3 - r0`, bottom `r3 + r1`,
top `r3 - r1`, near `r2`, far `r3 - r2`. A plane `(n, w)` keeps points with
`n·p + w >= 0`. For each plane take the box corner furthest along `n`
(`max.x` if `n.x >= 0` else `min.x`, same for y and z); if `n·corner + w <
0` the box is outside. No normalising is needed for this sign test. Add
`mod frustum;` and `pub use frustum::Frustum;` to `lib.rs`.

#### 2.3 Chunk storage and upload (`lib.rs`)

Replace `terrain: Option<GpuMesh>` (`lib.rs:406`) with
`terrain: Vec<Option<TerrainChunk>>` (initialised `Vec::new()` at
`lib.rs:791`) and add:

```rust
/// One terrain chunk on the GPU and the box used to cull it.
struct TerrainChunk { mesh: GpuMesh, bounds: tf_terrain::ChunkBounds }
```

| Method | Behaviour |
|---|---|
| `reset_terrain_chunks(&mut self, count: usize)` | Drop every chunk; the list becomes `count` empty slots |
| `upload_terrain_chunk(&mut self, device, queue, index: usize, mesh: &TerrainMesh, bounds: &ChunkBounds)` | Grows the list with empty slots if `index` is past the end. An empty `mesh.indices` empties the slot. If the slot holds a mesh with the same vertex and index counts, `queue.write_buffer` both buffers (no new allocation). Otherwise create a vertex buffer (`VERTEX \| COPY_DST`) and an index buffer (`INDEX \| COPY_DST`) with `create_buffer_init`. Stores `bounds` |
| `forget_terrain_chunk(&mut self, index: usize)` | Empties that slot (no-op past the end) |
| `set_terrain(&mut self, device, mesh: &TerrainMesh)` (`lib.rs:826-844`, same signature) | "One chunk holding this whole mesh": `reset_terrain_chunks(1)` then upload as chunk 0 with bounds = min and max of the vertex positions. Empty mesh: `reset_terrain_chunks(0)`. Its doc says it does not split and the mesh must stay under 256 MiB, so it is for examples and small meshes |
| `update_terrain_vertices(&self → &mut self, queue, vertices)` (`lib.rs:846-852`) | Kept for single-mesh users: writes into chunk 0 when its vertex count matches (else does nothing, with the existing `debug_assert`), and recomputes chunk 0's bounds from `vertices`. It needs `&mut self` now |

Indices stay `u32` (`IndexFormat::Uint32`), one index buffer per chunk.

#### 2.4 Drawing (`draw_into`, `lib.rs:1207-1214`)

Replace the terrain block with:

1. If `parts.terrain`: `let frustum = Frustum::from_view_proj(frame.view_proj);`
   collect the chunks with `Some` whose `frustum.sees_box(bounds.min,
   bounds.max)`, in list order.
2. If any: set `terrain_pipeline` once; for each visible chunk set its
   vertex buffer (slot 0) and index buffer and `draw_indexed(0..index_count,
   0, 0..1)`.
3. Then `self.materials.draw_ground(&mut pass, &ground)` with one entry per
   visible chunk.

Change `draw_ground` (`materials.rs:409-424`) to:

```rust
/// One chunk to draw a ground layer over.
pub(crate) struct GroundDraw<'a> { pub vertices: &'a wgpu::Buffer, pub indices: &'a wgpu::Buffer, pub index_count: u32 }

/// Draw the ground layers over the given chunks, right after the ground
/// itself: each layer over every chunk, layer by layer.
pub(crate) fn draw_ground<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, chunks: &[GroundDraw<'a>])
```

For each ground layer (same skips as today): set its pipeline and bind
groups 1 and 2, then for each chunk set the chunk's vertex and index buffers
and `draw_indexed(0..index_count, 0, 0..1)`. Layer by layer keeps the same
per-pixel blend order as today (ground layers test depth `LessEqual` without
writing it, `materials.rs:588-595`). Nothing else draws the terrain (design
section 7, check 2).

### 3. apps/terraforge

#### 3.1 New module `apps/terraforge/src/terrain_view.rs`

Add `mod terrain_view;` to `main.rs` (between `mod terrain_tools;` and
`mod texture_paint;`).

```rust
/// The terrain as the GPU holds it: which step each chunk was sent at,
/// which chunks must be built again, and their boxes.
pub struct TerrainView {
    grid: ChunkGrid,
    built: Vec<Option<usize>>,   // step on the GPU; None = not on the GPU
    dirty: Vec<bool>,
    bounds: Vec<ChunkBounds>,    // valid for chunks that are not dirty
    reset: bool,                 // the renderer's chunk list must be re-made
    moved: bool,                 // heights, paint or tint changed since take_changes
    paint_moved: bool,           // paint changed since take_changes
}

/// What one drawing camera needs sent.
#[derive(Debug, Default, PartialEq)]
pub struct SyncPlan {
    /// Re-make the renderer's chunk list with this many empty slots first.
    pub reset: Option<usize>,
    /// Chunks to drop from the GPU.
    pub forget: Vec<usize>,
    /// (chunk, step) to build and send.
    pub build: Vec<(usize, usize)>,
}
```

| Function | Behaviour |
|---|---|
| `new(width, depth) -> Self` | Grid for that size; every chunk dirty, none built, default bounds; `reset`, `moved`, `paint_moved` true |
| `grid() -> ChunkGrid` | The grid |
| `bounds(i) -> ChunkBounds` | Stored box |
| `mark_all(&mut self, width, depth)` | If the size differs from the grid: new grid, `built` all `None`, `bounds` default, `reset = true`. Every chunk dirty. `moved = paint_moved = true` |
| `mark_area(&mut self, rect, paint: bool)` | `grid.chunks_touching(rect)` become dirty; `moved = true`; `paint_moved \|= paint` |
| `take_changes(&mut self) -> (bool, bool)` | Returns `(moved, paint_moved)` and clears both. Only the editor view calls it |
| `dirty_chunks() -> Vec<usize>` | Dirty chunk indices, ascending |
| `#[cfg(test)] mark_clean(&mut self)` | Clears every dirty flag (tests only) |
| `plan(&mut self, hm: &Heightmap, frame: &FrameSettings) -> SyncPlan` | See below. Records the result as done |

`plan` steps:

1. If `ChunkGrid::for_heightmap(hm) != grid`, call `mark_all(hm.width(), hm.depth())`.
2. If `reset`: put `Some(grid.count())` in `SyncPlan.reset`, set every
   `built` to `None`, `reset = false`.
3. `frustum = Frustum::from_view_proj(frame.view_proj)`; `view = LodView {
   camera_pos: frame.camera_pos, fov_y: frame.fov_y, picture_height:
   frame.picture_height }`.
4. For each chunk `i`, ascending:
   - If dirty: `bounds[i] = chunk_bounds(hm, &grid, i)`.
   - If `!frustum.sees_box(bounds[i].min, bounds[i].max)`: if dirty and
     `built[i].is_some()`, push `i` to `forget` and set `built[i] = None`.
     Clear dirty. Next chunk. (A hidden chunk is never left on the GPU with
     old heights, so its stored box always matches its mesh.)
   - `want = choose_step(&grid, &bounds[i], hm.spacing(), &view, built[i])`.
   - If dirty or `built[i] != Some(want)`: push `(i, want)` to `build`,
     `built[i] = Some(want)`, clear dirty.
5. Return the plan.

`plan` does not touch `moved` or `paint_moved`. In debug builds it
`debug_assert!`s `frame.picture_height > 0` when `grid.uses_lod()`.

#### 3.2 `EditorApp` fields and start (`app.rs`)

- Remove `mesh`, `mesh_rebuild`, `vertices_dirty` (`app.rs:206-210`) and
  `TerrainMesh` from the import on `app.rs:24`.
- Add, in their place: `/// Which terrain chunks the GPU holds and which
  must be sent again.` `pub terrain_view: crate::terrain_view::TerrainView,`
- In `start` (`app.rs:342-350`): `terrain_view:
  TerrainView::new(terrain.width(), terrain.depth())`, worked out before
  `terrain` is moved into the struct.
- `TERRAIN_SIZES` (`app.rs:28`): `pub const TERRAIN_SIZES: [usize; 6] =
  [129, 257, 513, 1025, 2049, 4097];` The size combo
  (`terrain_tools.rs:487-494`) needs no other change.
- `terrain_changed_shape` (`app.rs:407-415`): replace the two mesh lines
  with `let (h, _) = crate::terrain_tools::shown(&self.terrain,
  &self.paint, &self.preview); self.terrain_view.mark_all(h.width(),
  h.depth());`. Plant lines unchanged.
- New `pub(crate) fn terrain_changed_in(&mut self, area: Area, paint:
  bool)`: `self.terrain_view.mark_area(area, paint)`, then mark plants like
  `refresh_mesh_after_preview` does (`terrain_tools.rs:120-125`): world
  rectangle from `area` times spacing, grown by one spacing, into
  `self.foliage_cache.mark_rect`.
- `after_history_step` (`app.rs:536-538`): if `changed.heights ||
  changed.paint`: `match changed.terrain_area { Some(a) =>
  self.terrain_changed_in(a, changed.paint), None =>
  self.terrain_changed_shape() }`.
- New `pub(crate) fn sync_terrain(&mut self, renderer: &mut
  ViewportRenderer, device: &wgpu::Device, queue: &wgpu::Queue, frame:
  &FrameSettings)`:

```rust
let (h, p) = crate::terrain_tools::shown(&self.terrain, &self.paint, &self.preview);
let plan = self.terrain_view.plan(h, frame);
if let Some(n) = plan.reset { renderer.reset_terrain_chunks(n); }
for i in plan.forget { renderer.forget_terrain_chunk(i); }
let tint = crate::terrain_tools::preview_tint(&self.terrain, &self.paint, &self.preview);
let grid = self.terrain_view.grid();
for (i, step) in plan.build {
    let mesh = tf_terrain::build_chunk_mesh(h, p, &grid, i, step, tint.as_deref());
    renderer.upload_terrain_chunk(device, queue, i, &mesh, &self.terrain_view.bounds(i));
}
```

#### 3.3 Every old mesh call site (research question 3) and its replacement

| Old (file:line) | New |
|---|---|
| `app.rs:346`, `app.rs:349-350` (start: `build_mesh`, `mesh_rebuild: true`, `vertices_dirty: false`) | `terrain_view: TerrainView::new(..)` (3.2) |
| `app.rs:407-414` `terrain_changed_shape` | `terrain_view.mark_all` (3.2). Its callers stay: `after_history_step` (now only for whole-terrain steps), `apply_preview` (`terrain_tools.rs:99`), layer colour (`terrain_tools.rs:354`), layer removal (`terrain_tools.rs:376`), project load, `project/tests.rs:91` |
| `project/mod.rs:454` `self.mesh_rebuild = true;` | Delete the line; `after_history_step(Changed::all())` on the line before already calls `terrain_changed_shape` |
| `terrain_tools.rs:108-139` `refresh_mesh_after_preview` | See 3.6 |
| `terrain_tools.rs:142-160` `highlight_preview` | Delete; the tint is built into chunk meshes through `preview_tint` (3.6) |
| `viewport.rs:352-358` (stroke `update_vertices_in`, `vertices_dirty`) | `self.terrain_view.mark_area(area, self.tool == Tool::Paint)` inside `stroke_frame` (3.4) |
| `select_tool.rs:213-215` (paste: whole `update_vertices`, `vertices_dirty`) | `mark_area(rect, true)` over the paste rectangle (3.5) |
| `viewport.rs:64`, `viewport.rs:71-77` (`terrain_moved`, `set_terrain`, `update_terrain_vertices`) | 3.7 |
| `water_ui.rs:445` (reads `shown_heights()`) | Unchanged |

After this, `grep -rn "mesh_rebuild\|vertices_dirty\|self\.mesh\b\|build_mesh\|update_vertices\|set_terrain\|update_terrain_vertices" apps/terraforge/src` finds nothing except `tf_water::build_mesh` (`water_ui.rs:455`).

#### 3.4 Sculpt and paint strokes (`viewport.rs`)

`Stroke` (`app.rs:192-197`): replace `pub before: crate::history::Snapshot`
with `pub patch: tf_terrain::TerrainPatch`.

Move the body of `sculpt_input` from `viewport.rs:302` to `viewport.rs:359`
into a new method, so tests can run strokes without a window:

```rust
/// One frame of a sculpt or paint stroke at world (x, z) `center`. `hit_y`
/// is the ground height there (Flatten's target on a stroke's first frame).
/// `shift` swaps Raise and Lower, or removes paint. True if the terrain changed.
pub(crate) fn stroke_frame(&mut self, center: Vec2, hit_y: f32, shift: bool, dt: f32) -> bool
```

`sculpt_input` keeps everything up to `let shift = ...` (`viewport.rs:300`),
then calls `self.stroke_frame(center, hit.y, shift, dt);` and
`ui.ctx().request_repaint();`. `finish_stroke` becomes `pub(crate)`.

Inside `stroke_frame`:

- Paint: brush and label as today (`viewport.rs:303-311`). New stroke:
  `Stroke { patch: TerrainPatch::new(&self.terrain, &self.paint),
  flatten_to: 0.0, label, changed: false }`. Then, before painting, if
  `self.terrain.points_in_circle(center, brush.radius)` is `Some(rect)` (the
  same rectangle `PaintLayers::paint` works on, `layers.rs:287-298`),
  `stroke.patch.capture_paint(&self.paint, rect)`. Then
  `self.paint.paint(..)` as today; its result is the area.
- Sculpt: brush with Shift swap as today (`viewport.rs:321-328`). New
  stroke: `Stroke { patch: TerrainPatch::new(..), flatten_to: hit_y, label,
  changed: false }`. `let reach = brush.changed_area(&self.terrain,
  center);` if `Some(rect)`, `stroke.patch.capture_heights(&self.terrain,
  rect)` **before** `brush.apply`. The area is `reach` when `apply` returns
  true, else `None`.
- If there is an area: `stroke.changed = true`; for Sculpt mark plants as
  today (`viewport.rs:347-351`); `self.terrain_view.mark_area(area,
  self.tool == Tool::Paint)`. Return whether there was an area.

`finish_stroke` (`viewport.rs:364-371`): push
`Snapshot::terrain_patch(stroke.patch)` instead of `stroke.before`.

#### 3.5 Paste (`select_tool.rs`)

- New free function in `select_tool.rs`: `fn paste_rect(g: &GroundCopy,
  terrain: &Heightmap, at: Vec2) -> Option<Area>`: take `g.points_at(
  terrain.spacing(), at)` (`tf_select/src/ground.rs:420-424`), turn each
  into grid indices `(p / spacing).round()` as `i64`, keep only those inside
  the terrain, and return the smallest rectangle around them (`None` if
  none are inside). These are exactly the points `GroundCopy::paste` and
  `paste_paint` may change (`ground.rs:428-522`; the paste uses the same
  `at`, `tf_select/src/clipboard.rs:131-137`).
- `snapshot_for_paste(&self, clip, at: Vec2)` (`select_tool.rs:94-104`):
  instead of cloning heights and paint, when `clip.ground` is `Some(g)`:
  `let mut patch = TerrainPatch::new(&self.terrain, &self.paint);` if
  `paste_rect(g, &self.terrain, at)` is `Some(rect)`, `capture_heights` and
  `capture_paint` over it; `before.terrain = Some(patch)`. Objects and
  selection as today.
- `place_paste` (`select_tool.rs:201-229`): pass `at` to
  `snapshot_for_paste`; work out the paste rectangle before pasting; after
  pasting, replace `select_tool.rs:214-215` with `if let Some(rect) = rect {
  self.terrain_view.mark_area(rect, true); }`. Keep
  `self.foliage_cache.mark_all()` and the rest unchanged.

#### 3.6 Previews and the preview tint (`terrain_tools.rs`)

- New `pub(crate) fn preview_tint<'a>(terrain: &'a Heightmap, paint: &'a
  PaintLayers, preview: &'a Option<Preview>) -> Option<Box<dyn Fn(usize,
  usize) -> bool + 'a>>`. `None` when there is no preview, when it holds
  neither heights nor paint, or when the shown heights differ in size from
  `terrain` (a whole new terrain gets no tint, as today,
  `terrain_tools.rs:145-147`). Otherwise, with `(h, p) = shown(..)`, the
  closure returns `(preview.heights.is_some() && (h.get(x, z) -
  terrain.get(x, z)).abs() > 0.01) || (preview.paint.is_some() &&
  p.color(x, z) != paint.color(x, z))`, the test `highlight_preview` uses
  today (`terrain_tools.rs:152-154`).
- `refresh_mesh_after_preview(&mut self, old_area: Option<Option<Area>>,
  old_had_paint: bool)`: area and plant marking as today
  (`terrain_tools.rs:109-127`). Then: `let same_size =
  self.terrain_view.grid() == ChunkGrid::for_heightmap(h);` and `match area
  { Some(a) if same_size => self.terrain_view.mark_area(a, old_had_paint ||
  new_has_paint), _ => self.terrain_view.mark_all(h.width(), h.depth()) }`,
  where `new_has_paint = self.preview.as_ref().is_some_and(|p|
  p.paint.is_some())`. Delete the `highlight_preview` call
  (`terrain_tools.rs:138`).
- `set_preview` (`terrain_tools.rs:60`): take `(p.area, p.paint.is_some())`
  from the replaced preview and pass both. `cancel_preview`
  (`terrain_tools.rs:75-78`): pass `Some(p.area)` and `p.paint.is_some()`.

#### 3.7 Drawing paths: LOD for whichever camera draws

Editor view (`viewport.rs:56-77`, `viewport.rs:131-132`):

1. Move `let ppp = ...; let (w, h) = ...;` (`viewport.rs:131-132`) up to
   just before `let frame_settings`.
2. `let mut frame_settings = self.frame_settings(aspect);
   frame_settings.picture_height = h.max(1);`
3. Replace `viewport.rs:63-67` with: `let (terrain_moved, paint_moved) =
   self.terrain_view.take_changes();` then `if let Some(mut r) =
   self.renderer.take() { self.upload_water(&mut r, &rs.device, &rs.queue,
   terrain_moved); self.sync_terrain(&mut r, &rs.device, &rs.queue,
   &frame_settings); self.renderer = Some(r); }`.
4. Delete `viewport.rs:71-77`. `scatter.upload` keeps `terrain_moved`
   (`viewport.rs:83-84`); `upload_ground` gets `paint_moved` instead of
   `terrain_moved` (`viewport.rs:111-117`), since ground material cover
   depends only on paint (`material_uses.rs:233-237`).

Movie frames (`timeline/render.rs:370-371`): `let mut settings =
self.scene_frame(..); settings.picture_height = h;
self.sync_terrain(renderer, device, queue, &settings);` then
`render_image` as today.

Render-art pictures (`render_art.rs:1037-1046`): `let mut frame = f.frame;
frame.picture_height = h * k;` if `f.parts.terrain`, call
`self.sync_terrain(renderer, device, queue, &frame);` then pass `&frame` to
`render_offscreen`. `(w, h)` is `shot.frame_size` and `k` is
`shot.smoothing`, the size actually drawn (`render_art.rs:1037-1043`).

After a movie frame or picture, the next editor frame's `sync_terrain`
re-sends the chunks whose step differs for the editor camera.

#### 3.8 History (`history.rs`)

- `Snapshot` gets `/// Heights and paint of only the chunks a stroke or
  paste changed. A snapshot holds this or whole heights and paint, never
  both.` `pub terrain: Option<TerrainPatch>`, and `pub fn
  terrain_patch(p: TerrainPatch) -> Self`.
- `parts()`: `heights = self.heights.is_some() || patch holds heights`;
  `paint = self.paint.is_some() || patch holds paint`; new field
  `terrain_area = if self.heights.is_none() && self.paint.is_none() {
  self.terrain.as_ref().and_then(TerrainPatch::area) } else { None }`.
- `swap_into`: `terrain: self.terrain.map(|t| t.swap(scene.heights,
  scene.paint))`, after the `heights` and `paint` lines.
- `Snapshot::terrain_bytes(&self) -> usize`: `heights.len() * 4` for whole
  heights + `width * depth * 2 * layer count` for whole paint +
  `TerrainPatch::bytes()`.
- `Changed` gets `/// Where a terrain step changed the ground, when it
  stored only some chunks. None: the whole terrain (or nothing).` `pub
  terrain_area: Option<(usize, usize, usize, usize)>`. `Changed::all()` sets
  `None`. `Changed` stays `Copy, Eq`.
- `const MAX_TERRAIN_BYTES: usize = 1 << 30;` `History` gets `terrain_cap:
  usize`; replace `#[derive(Default)]` (`history.rs:386`) with a hand-written
  `Default` that sets `terrain_cap: MAX_TERRAIN_BYTES` and the rest as now.
- `pub fn terrain_bytes(&self) -> usize`: sum of `terrain_bytes()` over undo
  and redo entries.
- `push` (`history.rs:397-404`): push, clear redo, apply `MAX_STEPS` as now,
  then `while self.undo.len() > 1 && self.terrain_bytes() >
  self.terrain_cap { self.floor = self.undo.remove(0).2; }`. The newest step
  is always kept, even if it alone is over the cap. Undo and redo only move
  entries between the lists, so the total can't grow there.

Unchanged: whole-terrain actions (new terrain, import, erode whole terrain,
auto paint, fill, layer add or remove) keep whole snapshots
(`terrain_tools.rs:86-91`, `369-374`, `393-398`).

#### 3.9 Sizes, import and project load

Import already takes any square RAW or any PNG size
(`tf_terrain/src/import.rs:88-105`, `113-118`, `138-155`), and project load
takes any saved size (`project/sections.rs:270-287`); neither has an upper
limit. No code change; tests in "How it is tested" prove 2049 and 4097.

## Limits

| What | Limit | Source |
|---|---|---|
| wgpu largest buffer | 256 MiB (default limits, used by egui-wgpu) | research, question 4 |
| Largest chunk vertex buffer | 215,280 bytes (4485 vertices) | 1.4 |
| Largest chunk index buffer | 110,592 bytes (27,648 indices) | 1.4 |
| Chunks at 4097 | 4096 (64 x 64) | 1.2 |
| Ground cover texture at 4097 | 4097 x 4097 bytes per layer, under the 8192 texture side limit | `materials.rs:352-358`, research question 4 |
| History | 50 steps (`history.rs:18`) and 1 GiB of terrain data | 3.8 |
| Whole-terrain undo step at 4097, 4 layers | 192 MiB (heights 64 MiB + paint 128 MiB), so about 5 fit under 1 GiB | research, question 5 |
| 20 m brush stroke along 100 m at 4097 | 48 KiB heights or 96 KiB paint | test P4 |

## Edge cases

1. Terrain of 65 points or fewer a side, or a 2 x 2 import: one chunk.
2. Odd sizes (for example a 1090 x 1030 import): the last column and row are
   smaller, down to one cell; their coarse steps keep the corners.
3. Long thin terrains (for example 4097 x 129): LOD is on, because one side
   is over 1025.
4. Camera inside a chunk's box, picture height 0, a field of view that is not
   in `(0, π)`, or a box that is not finite: step 1.
5. A box with a value that is not finite (broken heights): always drawn.
6. A preview that changes the terrain size: `mark_all`, a new chunk list,
   no tint.
7. Heightmap size differs from the `TerrainView` grid at `plan`: `plan`
   calls `mark_all` itself.
8. A chunk that becomes dirty while hidden: dropped from the GPU, rebuilt
   when it is seen.
9. A paste partly or wholly past the terrain edge: only inside points
   count; wholly outside gives no patch chunks and no chunk marking.
10. A stroke that changed nothing: nothing pushed (as today,
    `viewport.rs:364-370`).
11. One history step bigger than 1 GiB: kept as the only step.
12. `upload_terrain_chunk` with an index past the list: the list grows.
13. `set_terrain` with an empty mesh: no terrain drawn.
14. Brush at a corner or off the grid: rectangles are clamped; off the grid
    gives `None` and no marking.

## Done criteria

1. On a 4097 x 4097 grid at step 1, no chunk's vertex or index buffer is
   over 256 MiB (largest 215,280 and 110,592 bytes).
2. One brush frame of a 20 m Raise brush at (1024, 1024) on a 4097 terrain
   marks exactly chunks (15,15), (16,15), (15,16), (16,16) dirty and no
   others.
3. A 20 m brush stroke from (1000, 1000) to (1100, 1000) on a 4097 terrain
   adds 49,152 bytes of terrain data to history for sculpt and 98,304 for
   paint (under 2 MiB), with no whole heights or paint.
4. Undo then redo of sculpt (Raise and Erode), paint and paste strokes
   restores heights and paint exactly (`==`).
5. At step 1 with no tint, every chunk vertex equals the `build_mesh` vertex
   at the same point (position, normal, colour, UV), and the chunks'
   triangles together equal `build_mesh`'s.
6. Neighbouring chunks have identical vertices at their shared points at
   step 1.
7. On a terrain over 1025 a side, every inner edge has a skirt hanging
   `skirt_depth` straight down, drawn both ways, and no outer edge has one;
   on 1025 or fewer, no chunk has a skirt.
8. `Frustum::sees_box` is false for a box behind, beside or past the far
   plane of the camera, and true for a box in front or around the camera.
9. `choose_step` returns 1 for every terrain of 1025 or fewer at any
   distance, and follows the table in test C10 for 4097.
10. `TERRAIN_SIZES` is `[129, 257, 513, 1025, 2049, 4097]`; 2049 and 4097
    RAW files import; a 2049 scene saves and opens equal.
11. `history.terrain_bytes()` never stays over the cap after `push` while
    more than one step is held.
12. The repo builds with no `mesh_rebuild`, `vertices_dirty` or `mesh`
    field left (grep in 3.3), and all check commands pass.
13. With a graphics card: a 129 terrain drawn as chunks is pixel-identical
    to the same terrain drawn with `set_terrain(build_mesh(..))` (test R6;
    skipped without a card).
14. Frame rate on a real card: reported as "not checked".

## How it is tested

All tests are headless unless marked GPU. Existing tests keep passing
unchanged, except struct literals that gain the two `FrameSettings` fields.

Repo conventions checked: unit tests sit in a `#[cfg(test)] mod tests` at
the bottom of each file (for example `mesh.rs:99`, `history.rs:450`,
`terrain_tools.rs:1181`); GPU tests live in `crates/tf_render/tests/` and
return early with an `eprintln!` when there is no adapter
(`tests/offscreen.rs:11-16`, `40-43`); app tests build an editor with
`EditorApp::start(dir, Settings::default(), LeftOff::default(),
LayoutState::default(), None)` (`project/tests.rs:30-38`). Workspace crates
build without optimisation in tests (`Cargo.toml:39-40` only speeds up
dependencies), so no test builds every chunk mesh of a 2049 or 4097 terrain.

| # | File | Test name | Checks |
|---|---|---|---|
| C1 | `crates/tf_terrain/src/chunks.rs` | `grid_counts_and_edge_chunks` | The examples in 1.2 (4097, 129, 1090 x 1030, 2 x 2, 65, 66) |
| C2 | same | `owned_points_cover_the_grid_once` | 200 x 131: every point is in exactly one `owned` rectangle |
| C3 | same | `chunks_touching_adds_one_point_border` | 4097 grid: `(1004,1004,1044,1044)` gives the 4 chunks of criterion 2; `(980,980,1020,1020)` gives only chunk (15,15); `(63,0,63,0)` gives chunks 0 and 1; `(5,5,4,4)` gives none |
| C4 | same | `chunk_meshes_match_build_mesh` | 300 x 200, `add_hills(seed 2, 25.0)`, paint painted in one spot: criterion 5 for every chunk, comparing triangles as global `[u32; 3]` in order |
| C5 | same | `neighbouring_chunks_share_edge_vertices` | Criterion 6 on 300 x 200 and on 1090 x 1030 (surface vertices only) |
| C6 | same | `skirts_hang_under_inner_edges_only` | 1090 x 1030 with hills: chunks (0,0), (5,5), (17,5), (17,16) at steps 1 and 4: skirt vertex count equals the inner edge lengths; each skirt vertex is its edge vertex moved down by `skirt_depth`; no vertex below the surface on an outer edge. 300 x 200: every chunk has exactly `nx*nz` vertices |
| C7 | same | `mesh_size_matches_built_meshes` | The four chunks of C6 at all five steps: `chunk_mesh_size` equals the built counts; every index is in range; every surface triangle faces up |
| C8 | same | `full_detail_4097_chunk_buffers_fit_wgpu_limit` | Criterion 1 from `chunk_mesh_size` over all 4096 chunks (no meshes built); largest exactly 215,280 and 110,592 bytes |
| C9 | same | `small_terrains_choose_full_detail_at_any_distance` | Grids 129, 513, 1025 x 1025 at distances 0, 1,000 and 1,000,000: step 1. `ChunkGrid::new(1026, 1025).uses_lod()` is true |
| C10 | same | `lod_follows_the_three_pixel_rule` | 4097 grid, spacing 1, fov 60°, height 1080, camera (0, 0, 32), box from (d, 0, 0) to (d+64, 10, 64), no previous: d 0 → 1, 600 → 1, 650 → 2, 1300 → 4, 2600 → 8, 5200 → 16, 1e6 → 16. Height 2160 at 650 → 1. Fov 30° at 650 → 1. Height 0 at 5200 → 1 |
| C11 | same | `lod_hysteresis_coarsens_late_and_refines_at_once` | Same setup: previous 1 at 650 → 1; previous 1 at 800 → 2; previous 2 at 650 → 2; previous 2 at 620 → 1; previous 4 at 650 → 2; previous 2 at 1300 → 2; previous 2 at 1600 → 4 |
| C12 | same | `bounds_cover_heights_and_skirts` | Bounds hold every vertex of the chunk's mesh at every step, on 300 x 200 and 1090 x 1030 chunk (5,5) |
| C13 | same | `coarse_steps_keep_chunk_corners` | 1090 x 1030 chunk (17,5) (one cell wide) at step 16 has `nx == 2`; every step's mesh includes the four corner points |
| C14 | same | `tint_sets_alpha` | `tint = |x, _| x == 5`: alpha 1 exactly at x = 5, else 0 |
| P1 | `crates/tf_terrain/src/patch.rs` | `patch_captures_only_touched_chunks` | 4097 flat: `capture_heights((980,980,1020,1020))` holds 1 chunk, 16,384 bytes; capturing again adds nothing |
| P2 | same | `stroke_patch_undo_and_redo_restore_exactly` | 300 x 200 hilly, 4 layers: 30 frames of Raise then 30 of Erode (channel width 20) moving across chunk edges, each captured with `changed_area` before `apply`, and 30 paint frames captured before `paint`: `swap` gives back the original heights and paint (`==`); `swap` on the result gives the stroked ones |
| P3 | same | `patch_refuses_a_different_terrain` | `#[should_panic(expected = "terrain patch does not fit the terrain")]`: swap into a terrain of another size |
| P4 | same | `twenty_metre_stroke_on_4097_stays_small` | 4097 flat: 11 Raise frames, radius 20, x from 1000 to 1100 in steps of 10, z 1000: 3 chunks, 49,152 bytes. Same path painting: 98,304 bytes |
| B1 | `crates/tf_terrain/src/brush.rs` | `changed_area_holds_every_change` | 129 hilly, spacing 1 and 0.5, every mode but Ramp (Erode with channel width 20), 20 frames near (64, 64): every changed point is inside `changed_area` |
| H1 | `crates/tf_terrain/src/heightmap.rs` | `copy_and_paste_rect_round_trip` | Copy, change, paste restores; wrong length panics |
| L1 | `crates/tf_terrain/src/layers.rs` | `copy_and_paste_rect_round_trip` | Same for paint; sums stay full |
| I1 | `crates/tf_terrain/src/import.rs` | `big_square_raw_files_import` | All-zero RAW of 2049² and 4097² values import with that width and depth |
| R1 | `crates/tf_render/src/frustum.rs` | `box_in_front_is_seen` | `FlyCamera` with pitch 0 at (0, 0, 0), aspect 1: box (-1,-1,-51)..(1,1,-49) seen |
| R2 | same | `box_behind_or_aside_is_culled` | Boxes around (0, 0, 50) and (-1000, 0, -50) culled |
| R3 | same | `box_past_far_plane_is_culled` | Box around (0, 0, -6000) with far 5000 culled |
| R4 | same | `box_around_camera_is_seen` | Box (-10,-10,-10)..(10,10,10) seen |
| R5 | same | `non_finite_box_is_seen` | A NaN corner counts as seen |
| R6 | `crates/tf_render/tests/offscreen.rs` | `chunked_terrain_matches_single_mesh` (GPU) | 129 hilly: render with `set_terrain(build_mesh)` and again with `reset_terrain_chunks` plus every chunk at step 1; the RGBA images are equal |
| A1 | `apps/terraforge/src/terrain_view.rs` | `brush_frame_marks_only_chunks_under_brush` | Criterion 2 through `stroke_frame` (terrain set to 4097 flat, `terrain_changed_shape`, `mark_clean`) |
| A2 | same | `plan_builds_visible_chunks_only` | 513 hilly, camera seeing part of it: the first plan builds exactly the chunks `Frustum` sees, each at step 1; a second plan builds nothing; after `mark_area` the plan rebuilds only the visible dirty chunks and forgets only hidden dirty chunks that were built |
| A3 | same | `plan_changes_step_with_distance_on_big_terrains` | 2049 flat, camera low at a corner, picture height 1080: the nearest chunk is step 1, the far corner chunk is over 1; after moving the camera to the far corner, the plan rebuilds both |
| A4 | same | `small_terrain_plan_is_full_detail` | 1025: every built step is 1 from any camera |
| A5 | same | `new_size_resets_chunk_list` | `mark_all` with another size: next plan has `reset == Some(new count)` |
| A6 | same | `sculpt_stroke_undo_stores_only_touched_chunks` | Criterion 3, sculpt: `history.terrain_bytes() == 49_152` after `finish_stroke` |
| A7 | same | `paint_stroke_undo_stores_only_touched_chunks` | Criterion 3, paint: `98_304` |
| A8 | same | `stroke_undo_and_redo_restore_heights_and_paint` | 300 x 200 hilly in the editor: a sculpt stroke and a paint stroke; two undos give the originals, two redos the stroked ones; after an undo, dirty chunks are only `chunks_touching(area)` |
| A9 | `apps/terraforge/src/history.rs` | `history_drops_oldest_steps_past_terrain_cap` | `terrain_cap = 1000`, 10 x 10 heights snapshots (400 bytes): after 3 pushes 2 steps remain; one 2000-byte snapshot alone is kept; `state()` still changes and comes back as in `state_comes_back_when_undo_returns_to_it` |
| A10 | same | `patch_step_reports_its_area` | Undo of a patch snapshot: `heights` true and `terrain_area == patch.area()`; of a whole snapshot: `None` |
| A11 | `apps/terraforge/src/select_tool.rs` (new test module) | `paste_undo_stores_only_touched_chunks` | 2049 flat, copy a 10 x 10 raised area with `Clipboard::copy`, `place_paste` at (1000, 1000): `history.terrain_bytes() == 49_152`; undo restores the terrain exactly |
| A12 | `apps/terraforge/src/terrain_tools.rs` | `size_menu_offers_big_terrains` | `TERRAIN_SIZES == [129, 257, 513, 1025, 2049, 4097]` |
| A13 | same | `preview_tint_marks_only_changed_points` | A preview raising one point by 1 m: tint true there only; a preview raising by 0.005 m: false; a size-changing preview: `None` |
| A14 | `apps/terraforge/src/project/tests.rs` | `a_2049_terrain_saves_and_opens` | 2049 flat with one raised point: save, open, terrain and paint equal, `terrain_view.grid().count() == 1024` |

Check commands, run from `/home/claude/terraforge` in this order:

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The README lists only `cargo test --workspace` and `cargo clippy
--workspace` (`README.md:203-206`); this spec asks for the stricter set. If
clippy with `-D warnings` fails on code this change did not touch, list
those warnings in the report and leave that code alone.

## Known gaps

1. Frame rate on a real graphics card is not measured.
2. Erode whole terrain, auto paint, new hilly terrain, Unity export and
   saving a scene run in one go and may pause the app for seconds at 4097
   (design section 6 names the first two).
3. Movie render-out and render-art at 2049 and 4097 re-send near chunks
   whenever their camera differs from the editor's (the editor frame sends
   them back).
4. No cap on chunk rebuilds per frame; flying fast over 4097 may send many
   chunks in one frame.
5. The Smooth brush copies the whole heightmap every frame
   (`brush.rs:169`) and the Erode brush copies the heights twice every frame
   (`erosion.rs:148`, `erosion.rs:189`): about 64 MiB per copy at 4097.
   Not changed by this spec; see open question B.
6. Ground material cover is worked out over the whole terrain on every
   paint frame, even when no layer uses a material
   (`material_uses.rs:233-237`, `layers.rs:451-470`). Sculpting no longer
   triggers it (3.7). See open question C.
7. A paste still rebuilds every plant tile (`select_tool.rs:217`).
8. No limit on total GPU memory for chunks; a low camera in the middle of a
   4097 terrain at 1080p holds roughly 300 chunks at step 1 (about 100 MB).
9. Export of big terrains as several Unity terrains (tiles) and streaming
   chunks from disk are not part of this round (design section 2).

## Appendix A: exact text changes for `docs/TERRAIN.md`

The implementation agent applies these after the code is in.

A.1 In "How it fits together", replace the row

```
| `tf_terrain::build_mesh`, `TerrainVertex` | Terrain mesh: position, normal, colour and grid UVs (48 bytes, UV at shader location 3). UVs come from the grid only, so sculpting never stretches them. |
```

with

```
| `tf_terrain::build_mesh`, `TerrainVertex` | One mesh for a whole terrain: position, normal, colour and grid UVs (48 bytes, UV at shader location 3). UVs come from the grid only, so sculpting never stretches them. The editor draws chunks instead (see Big terrains and chunks); examples and tests still use this. |
| `tf_terrain::ChunkGrid`, `build_chunk_mesh`, `choose_step`, `TerrainPatch` | Chunks: the grid of 64 x 64 cell pieces, one mesh per chunk at a detail step, the detail rule, and undo records that hold only some chunks |
| `apps/terraforge/src/terrain_view.rs` | Which chunks the graphics card holds and which must be sent again |
```

A.2 In the same table, replace the row

```
| `apps/terraforge/src/history.rs` | Undo. Each step stores only the part that changed (heights, paint, or both). |
```

with

```
| `apps/terraforge/src/history.rs` | Undo. Each step stores only the part that changed (heights, paint, or both). Strokes and pastes store only the chunks they changed. History keeps at most 50 steps and at most 1 GiB of terrain data. |
```

A.3 In "Lookup for tools that place things on the ground", replace

```
Scatter, foliage and anything else that sits on the terrain should use these
and nothing deeper, so the terrain can later be split into chunks without
breaking them.
```

with

```
Scatter, foliage and anything else that sits on the terrain should use these
and nothing deeper. The terrain is drawn in chunks (see Big terrains and
chunks), but these lookups read the whole heightmap and paint, so chunks
never change what they return.
```

A.4 Insert this new section after "Lookup for tools that place things on
the ground" and before "Unity export folder":

```
## Big terrains and chunks

**In short:** the terrain is drawn in square pieces called chunks, so big
terrains (2049 and 4097 points a side) stay quick to sculpt, paint, undo and
look at. Terrains of 1025 points or fewer look exactly as before.

- **Chunk:** a piece of up to 64 x 64 cells (65 x 65 points). Neighbouring
  chunks share their edge points. On sizes that are not 64 x n + 1, the
  last row and column of chunks are smaller.
- **Detail step:** a chunk is drawn with every 1st, 2nd, 4th, 8th or 16th
  point.
- **Skirt:** a strip hanging straight down from a chunk's inner edge, so no
  gap shows where two chunks with different detail meet. The outer edges of
  the terrain have none.

What happens:

| Thing | Terrains of 1025 points or fewer | Bigger terrains (up to 4097) |
|---|---|---|
| Chunks the camera can't see | Not drawn | Not drawn |
| Detail | Every point, always | The coarsest step whose cells still look 3 pixels or smaller from the camera. With 1 m spacing, a 60° view and a 1080-pixel picture: every point out to about 620 m, then every 2nd, 4th, 8th and 16th point further out. A 4K picture or a narrow lens keeps more detail |
| Skirts | None | Under every inner edge, as deep as the chunk's height range plus one cell |
| Brush stroke | Re-sends only the chunks under the brush | Same |
| Undo of a stroke or paste | Stores only the chunks it changed | Same |

Detail is worked out for whichever camera draws: the 3D view, each movie
frame, and Render images. A chunk gets finer at once and gets coarser only
once the coarser step fits in 2.4 pixels, so it does not flicker at the
boundary.

History keeps at most 50 steps, and drops its oldest steps once it holds
more than 1 GiB of terrain data. A whole-terrain step on a 4097 terrain
with four layers holds about 192 MiB, so about five fit.

Sizes: New flat or hilly terrain offers 129, 257, 513, 1025, 2049 and 4097
points (Full panels). Heightmap import and scene files take any size. Unity
reads up to 4097, so 4097 still exports as one Unity terrain.

Not yet: Erode whole terrain, Auto paint, new hilly terrain, Unity export
and saving run in one go and can pause for a few seconds at 4097. The
Smooth and Erode brushes copy the whole heightmap every frame. Exporting a
big terrain as several Unity terrains, and loading chunks from disk, are not
built.
```

## Appendix B: exact text changes for `docs/DESIGN.md`

B.1 In section 7, replace (`DESIGN.md:164-169`)

```
- **M1 Terrain, finished:** more brushes (noise, erode, terrace, ramp,
  paint height), material painting with layers (grass, dirt, rock), heightmap
  import, large terrains split into chunks, save and load projects, autosave.
  Built so far: Erode and Ramp brushes, whole-terrain erosion, paint layers
  with auto paint by slope, heightmap import, layer export, previews. See
  docs/TERRAIN.md.
```

with

```
- **M1 Terrain, finished:** more brushes (noise, erode, terrace, ramp,
  paint height), material painting with layers (grass, dirt, rock), heightmap
  import, large terrains split into chunks, save and load projects, autosave.
  Built so far: Erode and Ramp brushes, whole-terrain erosion, paint layers
  with auto paint by slope, heightmap import, layer export, previews, and
  large terrains split into chunks (sizes up to 4097, culling, level of
  detail with skirts above 1025, undo that stores only changed chunks). See
  docs/TERRAIN.md.
```

B.2 In section 3, in the "Safe to try" row, replace

```
Every terrain change can be undone (50 steps).
```

with

```
Every terrain change can be undone (50 steps, up to 1 GiB of terrain data).
```
