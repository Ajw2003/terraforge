//! The terrain cut into square pieces ("chunks") of up to 64 x 64 cells, so
//! the editor can send, cull and simplify each piece on its own. Big
//! terrains (2049 and 4097 points a side) need this; small ones look exactly
//! as they did with one mesh. See `docs/systems/terrain-chunks.md`.

use crate::mesh::{TerrainMesh, TerrainVertex, grid_uv};
use crate::{Heightmap, PaintLayers};
use tf_core::glam::Vec3;

/// Cells along each side of a chunk.
pub const CHUNK_CELLS: usize = 64;
/// Detail steps a chunk may use: every 1st, 2nd, 4th, 8th or 16th point.
pub const LOD_STEPS: [usize; 5] = [1, 2, 4, 8, 16];
/// Level of detail and skirts only when the width or depth is above this.
pub const LOD_ABOVE_POINTS: usize = 1025;
/// Largest on-screen size of one detail step, in pixels.
pub const LOD_MAX_PIXELS: f32 = 3.0;
/// To get coarser, the coarser step must fit in `LOD_MAX_PIXELS` times this,
/// so a chunk does not flip detail every frame at the boundary.
pub const LOD_COARSEN_FACTOR: f32 = 0.8;

/// A grid rectangle `(x0, z0, x1, z1)`, inclusive.
type Rect = (usize, usize, usize, usize);

/// How a terrain of a given size is cut into chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkGrid {
    width: usize,
    depth: usize,
    cols: usize,
    rows: usize,
}

/// Which edges of a chunk are shared with another chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InnerEdges {
    pub low_x: bool,
    pub high_x: bool,
    pub low_z: bool,
    pub high_z: bool,
}

impl ChunkGrid {
    /// Chunks for a terrain of `width` x `depth` points.
    pub fn new(width: usize, depth: usize) -> Self {
        assert!(
            width >= 2 && depth >= 2,
            "a chunk grid needs at least 2x2 points"
        );
        Self {
            width,
            depth,
            cols: (width - 1).div_ceil(CHUNK_CELLS),
            rows: (depth - 1).div_ceil(CHUNK_CELLS),
        }
    }

    /// Chunks for a heightmap's size.
    pub fn for_heightmap(hm: &Heightmap) -> Self {
        Self::new(hm.width(), hm.depth())
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn depth(&self) -> usize {
        self.depth
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Number of chunks.
    pub fn count(&self) -> usize {
        self.cols * self.rows
    }

    /// Chunk index of column `cx`, row `cz` (row by row, +X first).
    pub fn index(&self, cx: usize, cz: usize) -> usize {
        cz * self.cols + cx
    }

    /// Column and row of chunk `i`.
    pub fn coords(&self, i: usize) -> (usize, usize) {
        (i % self.cols, i / self.cols)
    }

    /// Grid points chunk `i` draws. Neighbours share their edge points.
    pub fn points(&self, i: usize) -> Rect {
        let (cx, cz) = self.coords(i);
        let (x0, z0) = (cx * CHUNK_CELLS, cz * CHUNK_CELLS);
        (
            x0,
            z0,
            (x0 + CHUNK_CELLS).min(self.width - 1),
            (z0 + CHUNK_CELLS).min(self.depth - 1),
        )
    }

    /// Grid points that belong to chunk `i` alone, so every point belongs
    /// to exactly one chunk.
    pub fn owned(&self, i: usize) -> Rect {
        let (cx, cz) = self.coords(i);
        let (x0, z0) = (cx * CHUNK_CELLS, cz * CHUNK_CELLS);
        let x1 = if cx + 1 == self.cols {
            self.width - 1
        } else {
            x0 + CHUNK_CELLS - 1
        };
        let z1 = if cz + 1 == self.rows {
            self.depth - 1
        } else {
            z0 + CHUNK_CELLS - 1
        };
        (x0, z0, x1, z1)
    }

    /// True when far chunks may be drawn with fewer points (and get skirts).
    pub fn uses_lod(&self) -> bool {
        self.width > LOD_ABOVE_POINTS || self.depth > LOD_ABOVE_POINTS
    }

    /// Which edges of chunk `i` are shared with a neighbour.
    pub fn inner_edges(&self, i: usize) -> InnerEdges {
        let (x0, z0, x1, z1) = self.points(i);
        InnerEdges {
            low_x: x0 > 0,
            high_x: x1 < self.width - 1,
            low_z: z0 > 0,
            high_z: z1 < self.depth - 1,
        }
    }

    /// Chunks whose mesh changes when the points in `rect` change: the
    /// rectangle grown by one point (a height change tilts its neighbours'
    /// normals), clamped to the grid. Ascending.
    pub fn chunks_touching(&self, (x0, z0, x1, z1): Rect) -> Vec<usize> {
        if x0 > x1 || z0 > z1 || x0 >= self.width || z0 >= self.depth {
            return Vec::new();
        }
        let x0 = x0.saturating_sub(1);
        let z0 = z0.saturating_sub(1);
        let x1 = (x1 + 1).min(self.width - 1);
        let z1 = (z1 + 1).min(self.depth - 1);
        // A point on a shared edge belongs to both chunks beside it.
        let col_range = |a: usize, b: usize, n: usize| {
            let first = a.saturating_sub(1) / CHUNK_CELLS;
            let first = if a == 0 { 0 } else { first };
            let last = (b / CHUNK_CELLS).min(n - 1);
            (first, last)
        };
        let (cx0, cx1) = col_range(x0, x1, self.cols);
        let (cz0, cz1) = col_range(z0, z1, self.rows);
        let mut out = Vec::new();
        for cz in cz0..=cz1 {
            for cx in cx0..=cx1 {
                let i = self.index(cx, cz);
                let (px0, pz0, px1, pz1) = self.points(i);
                if px0 <= x1 && x0 <= px1 && pz0 <= z1 && z0 <= pz1 {
                    out.push(i);
                }
            }
        }
        out
    }

    fn check(&self, hm: &Heightmap) {
        assert!(
            Self::for_heightmap(hm) == *self,
            "chunk grid and heightmap differ in size"
        );
    }
}

/// The smallest axis-aligned box holding a chunk, skirts included.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChunkBounds {
    pub min: Vec3,
    pub max: Vec3,
}

/// Lowest and highest finite height in a rectangle (0, 0 if none is finite).
fn height_range(hm: &Heightmap, (x0, z0, x1, z1): Rect) -> (f32, f32) {
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for z in z0..=z1 {
        for x in x0..=x1 {
            let h = hm.get(x, z);
            lo = lo.min(h);
            hi = hi.max(h);
        }
    }
    if lo > hi { (0.0, 0.0) } else { (lo, hi) }
}

/// How far a chunk's skirts hang below its edge: its height range plus one cell.
pub fn skirt_depth(hm: &Heightmap, grid: &ChunkGrid, i: usize) -> f32 {
    grid.check(hm);
    let (lo, hi) = height_range(hm, grid.points(i));
    (hi - lo) + hm.spacing()
}

/// The box around chunk `i`, skirts included.
pub fn chunk_bounds(hm: &Heightmap, grid: &ChunkGrid, i: usize) -> ChunkBounds {
    grid.check(hm);
    let rect = grid.points(i);
    let (x0, z0, x1, z1) = rect;
    let s = hm.spacing();
    let (lo, hi) = height_range(hm, rect);
    let skirt = if grid.uses_lod() { (hi - lo) + s } else { 0.0 };
    ChunkBounds {
        min: Vec3::new(x0 as f32 * s, lo - skirt, z0 as f32 * s),
        max: Vec3::new(x1 as f32 * s, hi, z1 as f32 * s),
    }
}

/// Columns (or rows) a chunk uses at `step`: every `step`-th from `a`, then `b`.
fn samples(a: usize, b: usize, step: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (a..b).step_by(step).collect();
    v.push(b);
    v
}

/// (vertex count, index count) of [`build_chunk_mesh`]'s result, without
/// building it.
pub fn chunk_mesh_size(grid: &ChunkGrid, chunk: usize, step: usize) -> (usize, usize) {
    let (x0, z0, x1, z1) = grid.points(chunk);
    let nx = (x1 - x0).div_ceil(step) + 1;
    let nz = (z1 - z0).div_ceil(step) + 1;
    let mut verts = nx * nz;
    let mut idx = (nx - 1) * (nz - 1) * 6;
    if grid.uses_lod() {
        let e = grid.inner_edges(chunk);
        for (inner, n) in [(e.low_z, nx), (e.high_z, nx), (e.low_x, nz), (e.high_x, nz)] {
            if inner {
                verts += n;
                idx += (n - 1) * 12;
            }
        }
    }
    (verts, idx)
}

/// The mesh of one chunk at a detail step. Heights, normals (from the whole
/// heightmap, so lighting matches across chunk edges), paint colours and
/// whole-terrain grid UVs are the same as [`crate::build_mesh`] gives at the
/// same points. On grids that use level of detail, inner edges get skirts.
/// `tint(x, z)` true sets the highlight (alpha 1) on that point.
pub fn build_chunk_mesh(
    hm: &Heightmap,
    paint: &PaintLayers,
    grid: &ChunkGrid,
    chunk: usize,
    step: usize,
    tint: Option<&dyn Fn(usize, usize) -> bool>,
) -> TerrainMesh {
    assert!(paint.fits(hm), "paint layers and heightmap differ in size");
    grid.check(hm);
    assert!(chunk < grid.count(), "chunk {chunk} is past the grid");
    assert!(
        LOD_STEPS.contains(&step),
        "detail step {step} is not allowed"
    );

    let (x0, z0, x1, z1) = grid.points(chunk);
    let xs = samples(x0, x1, step);
    let zs = samples(z0, z1, step);
    let (nx, nz) = (xs.len(), zs.len());
    let (w, d, s) = (hm.width(), hm.depth(), hm.spacing());
    let (vcount, icount) = chunk_mesh_size(grid, chunk, step);

    let mut vertices = Vec::with_capacity(vcount);
    for &z in &zs {
        for &x in &xs {
            let [r, g, b] = paint.color(x, z);
            let a = if tint.is_some_and(|f| f(x, z)) {
                1.0
            } else {
                0.0
            };
            vertices.push(TerrainVertex {
                position: [x as f32 * s, hm.get(x, z), z as f32 * s],
                normal: hm.normal(x, z).to_array(),
                color: [r, g, b, a],
                uv: grid_uv(x, z, w, d),
            });
        }
    }

    let mut indices = Vec::with_capacity(icount);
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let a = (j * nx + i) as u32;
            let b = a + 1;
            let c = a + nx as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    if grid.uses_lod() {
        let edges = grid.inner_edges(chunk);
        let drop = skirt_depth(hm, grid, chunk);
        let row = |j: usize| (0..nx).map(move |i| j * nx + i).collect::<Vec<_>>();
        let col = |i: usize| (0..nz).map(move |j| j * nx + i).collect::<Vec<_>>();
        let sides = [
            (edges.low_z, row(0)),
            (edges.high_z, row(nz - 1)),
            (edges.low_x, col(0)),
            (edges.high_x, col(nx - 1)),
        ];
        for (inner, top) in sides {
            if !inner {
                continue;
            }
            let base = vertices.len();
            for &t in &top {
                let mut v = vertices[t];
                v.position[1] -= drop;
                vertices.push(v);
            }
            for k in 0..top.len() - 1 {
                let (t0, t1) = (top[k] as u32, top[k + 1] as u32);
                let (b0, b1) = ((base + k) as u32, (base + k + 1) as u32);
                // Both windings, so the skirt shows from either side.
                indices.extend_from_slice(&[t0, b0, t1, t1, b0, b1]);
                indices.extend_from_slice(&[t0, t1, b0, t1, b1, b0]);
            }
        }
    }

    TerrainMesh { vertices, indices }
}

/// The camera a chunk's detail is chosen for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodView {
    /// Camera position, world units.
    pub camera_pos: Vec3,
    /// Vertical field of view, radians.
    pub fov_y: f32,
    /// Height of the picture being drawn, pixels. 0 = not known.
    pub picture_height: u32,
}

/// The detail step for a chunk: the coarsest step whose cells still look
/// [`LOD_MAX_PIXELS`] or smaller from the camera. Getting finer is
/// immediate; getting coarser than `previous` waits until the coarser step
/// fits in `LOD_MAX_PIXELS * LOD_COARSEN_FACTOR`. Always 1 on grids that
/// don't use level of detail, or when the view can't be measured.
pub fn choose_step(
    grid: &ChunkGrid,
    bounds: &ChunkBounds,
    spacing: f32,
    view: &LodView,
    previous: Option<usize>,
) -> usize {
    if !grid.uses_lod() {
        return 1;
    }
    let fov = view.fov_y;
    if view.picture_height == 0
        || !fov.is_finite()
        || fov <= 0.0
        || fov >= std::f32::consts::PI
        || !spacing.is_finite()
        || spacing <= 0.0
    {
        return 1;
    }
    let nearest = view.camera_pos.clamp(bounds.min, bounds.max);
    let d = view.camera_pos.distance(nearest);
    if !d.is_finite() || d == 0.0 {
        return 1;
    }
    let pixel = 2.0 * d * (fov * 0.5).tan() / view.picture_height as f32;
    let ideal = |limit: f32| {
        LOD_STEPS
            .iter()
            .copied()
            .filter(|&s| s as f32 * spacing / pixel <= limit)
            .max()
            .unwrap_or(1)
    };
    let fine = ideal(LOD_MAX_PIXELS);
    match previous {
        Some(prev) if fine > prev => prev.max(ideal(LOD_MAX_PIXELS * LOD_COARSEN_FACTOR)),
        _ => fine,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PaintBrush, build_mesh};
    use tf_core::glam::Vec2;

    fn hilly(w: usize, d: usize) -> (Heightmap, PaintLayers) {
        let mut hm = Heightmap::flat(w, d, 1.0);
        crate::add_hills(&mut hm, 2, 25.0);
        let mut paint = PaintLayers::for_heightmap(&hm);
        let brush = PaintBrush {
            layer: 2,
            radius: 15.0,
            ..Default::default()
        };
        paint.paint(&brush, Vec2::new(70.0, 60.0), 1.0, 1.0);
        (hm, paint)
    }

    #[test]
    fn grid_counts_and_edge_chunks() {
        let g = ChunkGrid::new(4097, 4097);
        assert_eq!((g.cols(), g.rows(), g.count()), (64, 64, 4096));
        assert_eq!(ChunkGrid::new(129, 129).count(), 4);
        let g = ChunkGrid::new(1090, 1030);
        assert_eq!((g.cols(), g.rows()), (18, 17));
        let last_col = g.index(17, 0);
        assert_eq!(g.points(last_col), (1088, 0, 1089, 64));
        let last_row = g.index(0, 16);
        assert_eq!(g.points(last_row), (0, 1024, 64, 1029));
        assert_eq!(ChunkGrid::new(2, 2).count(), 1);
        assert_eq!(ChunkGrid::new(65, 65).count(), 1);
        assert_eq!(ChunkGrid::new(66, 66).count(), 4);
        assert_eq!(g.coords(g.index(5, 7)), (5, 7));
    }

    #[test]
    fn owned_points_cover_the_grid_once() {
        let g = ChunkGrid::new(200, 131);
        let mut seen = vec![0u8; 200 * 131];
        for i in 0..g.count() {
            let (x0, z0, x1, z1) = g.owned(i);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    seen[z * 200 + x] += 1;
                }
            }
        }
        assert!(seen.iter().all(|&n| n == 1));
    }

    #[test]
    fn chunks_touching_adds_one_point_border() {
        let g = ChunkGrid::new(4097, 4097);
        let four: Vec<usize> = vec![
            g.index(15, 15),
            g.index(16, 15),
            g.index(15, 16),
            g.index(16, 16),
        ];
        assert_eq!(g.chunks_touching((1004, 1004, 1044, 1044)), four);
        assert_eq!(
            g.chunks_touching((980, 980, 1020, 1020)),
            vec![g.index(15, 15)]
        );
        assert_eq!(g.chunks_touching((63, 0, 63, 0)), vec![0, 1]);
        assert!(g.chunks_touching((5, 5, 4, 4)).is_empty());
        // The whole grid.
        assert_eq!(g.chunks_touching((0, 0, 4096, 4096)).len(), 4096);
        // Odd sizes: the last column is one cell wide, so its corner's
        // one-point border reaches the chunk beside it.
        let g = ChunkGrid::new(1090, 1030);
        assert_eq!(
            g.chunks_touching((1089, 1029, 1089, 1029)),
            vec![g.index(16, 16), g.index(17, 16)]
        );
    }

    /// Global grid index of a chunk vertex, for comparing with `build_mesh`.
    fn global(hm: &Heightmap, v: &TerrainVertex) -> u32 {
        let s = hm.spacing();
        let x = (v.position[0] / s).round() as usize;
        let z = (v.position[2] / s).round() as usize;
        (z * hm.width() + x) as u32
    }

    #[test]
    fn chunk_meshes_match_build_mesh() {
        let (hm, paint) = hilly(300, 200);
        let whole = build_mesh(&hm, &paint);
        let grid = ChunkGrid::for_heightmap(&hm);
        let mut tris: Vec<[u32; 3]> = Vec::new();
        for c in 0..grid.count() {
            let m = build_chunk_mesh(&hm, &paint, &grid, c, 1, None);
            for v in &m.vertices {
                assert_eq!(*v, whole.vertices[global(&hm, v) as usize]);
            }
            for t in m.indices.chunks(3) {
                tris.push([t[0], t[1], t[2]].map(|i| global(&hm, &m.vertices[i as usize])));
            }
        }
        let mut expected: Vec<[u32; 3]> = whole
            .indices
            .chunks(3)
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        tris.sort();
        expected.sort();
        assert_eq!(tris, expected);
    }

    #[test]
    fn neighbouring_chunks_share_edge_vertices() {
        for (w, d) in [(300, 200), (1090, 1030)] {
            let mut hm = Heightmap::flat(w, d, 1.0);
            crate::add_hills(&mut hm, 3, 25.0);
            let paint = PaintLayers::for_heightmap(&hm);
            let grid = ChunkGrid::for_heightmap(&hm);
            // Only check a band of chunks to keep the test quick.
            let mut at = std::collections::HashMap::new();
            for cz in 0..grid.rows().min(3) {
                for cx in 0..grid.cols() {
                    let c = grid.index(cx, cz);
                    let (nx, nz) = {
                        let (x0, z0, x1, z1) = grid.points(c);
                        (x1 - x0 + 1, z1 - z0 + 1)
                    };
                    let m = build_chunk_mesh(&hm, &paint, &grid, c, 1, None);
                    for v in &m.vertices[..nx * nz] {
                        let key = global(&hm, v);
                        if let Some(prev) = at.insert(key, *v) {
                            assert_eq!(prev, *v, "edge vertex differs at {key}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn skirts_hang_under_inner_edges_only() {
        let mut hm = Heightmap::flat(1090, 1030, 1.0);
        crate::add_hills(&mut hm, 4, 30.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let grid = ChunkGrid::for_heightmap(&hm);
        for (cx, cz) in [(0, 0), (5, 5), (17, 5), (17, 16)] {
            let c = grid.index(cx, cz);
            let (x0, z0, x1, z1) = grid.points(c);
            let drop = skirt_depth(&hm, &grid, c);
            for step in [1, 4] {
                let m = build_chunk_mesh(&hm, &paint, &grid, c, step, None);
                let nx = samples(x0, x1, step).len();
                let nz = samples(z0, z1, step).len();
                let e = grid.inner_edges(c);
                let expect = [(e.low_z, nx), (e.high_z, nx), (e.low_x, nz), (e.high_x, nz)]
                    .iter()
                    .filter(|p| p.0)
                    .map(|p| p.1)
                    .sum::<usize>();
                assert_eq!(m.vertices.len() - nx * nz, expect);
                let surface = &m.vertices[..nx * nz];
                for v in &m.vertices[nx * nz..] {
                    let top = surface
                        .iter()
                        .find(|t| t.position[0] == v.position[0] && t.position[2] == v.position[2])
                        .expect("skirt vertex has an edge vertex above it");
                    assert_eq!(v.position[1], top.position[1] - drop);
                    assert_eq!((v.normal, v.color, v.uv), (top.normal, top.color, top.uv));
                    let (x, z) = (v.position[0] as usize, v.position[2] as usize);
                    let on_inner = (e.low_x && x == x0)
                        || (e.high_x && x == x1)
                        || (e.low_z && z == z0)
                        || (e.high_z && z == z1);
                    assert!(on_inner, "skirt on an outer edge at ({x}, {z})");
                }
            }
        }
        let (hm, paint) = hilly(300, 200);
        let grid = ChunkGrid::for_heightmap(&hm);
        for c in 0..grid.count() {
            let (x0, z0, x1, z1) = grid.points(c);
            let m = build_chunk_mesh(&hm, &paint, &grid, c, 1, None);
            assert_eq!(m.vertices.len(), (x1 - x0 + 1) * (z1 - z0 + 1));
        }
    }

    #[test]
    fn mesh_size_matches_built_meshes() {
        let mut hm = Heightmap::flat(1090, 1030, 1.0);
        crate::add_hills(&mut hm, 5, 30.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let grid = ChunkGrid::for_heightmap(&hm);
        for (cx, cz) in [(0, 0), (5, 5), (17, 5), (17, 16)] {
            let c = grid.index(cx, cz);
            for step in LOD_STEPS {
                let m = build_chunk_mesh(&hm, &paint, &grid, c, step, None);
                assert_eq!(
                    chunk_mesh_size(&grid, c, step),
                    (m.vertices.len(), m.indices.len())
                );
                assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
                let (x0, z0, x1, z1) = grid.points(c);
                let nx = samples(x0, x1, step).len();
                let nz = samples(z0, z1, step).len();
                let surface = nx * nz;
                let surface_tris = (nx - 1) * (nz - 1) * 2;
                for t in m.indices.chunks(3).take(surface_tris) {
                    assert!(t.iter().all(|&i| (i as usize) < surface));
                    let p = |i: u32| Vec3::from(m.vertices[i as usize].position);
                    let n = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
                    assert!(n.y > 0.0, "a surface triangle faces down");
                }
            }
        }
    }

    #[test]
    fn full_detail_4097_chunk_buffers_fit_wgpu_limit() {
        let grid = ChunkGrid::new(4097, 4097);
        let limit = 256 * 1024 * 1024;
        let (mut vmax, mut imax) = (0, 0);
        for c in 0..grid.count() {
            let (v, i) = chunk_mesh_size(&grid, c, 1);
            vmax = vmax.max(v * std::mem::size_of::<TerrainVertex>());
            imax = imax.max(i * 4);
        }
        assert!(vmax <= limit && imax <= limit);
        assert_eq!((vmax, imax), (215_280, 110_592));
    }

    fn view(height: u32, fov_deg: f32) -> LodView {
        LodView {
            camera_pos: Vec3::new(0.0, 0.0, 32.0),
            fov_y: fov_deg.to_radians(),
            picture_height: height,
        }
    }

    fn boxed(d: f32) -> ChunkBounds {
        ChunkBounds {
            min: Vec3::new(d, 0.0, 0.0),
            max: Vec3::new(d + 64.0, 10.0, 64.0),
        }
    }

    #[test]
    fn small_terrains_choose_full_detail_at_any_distance() {
        for n in [129, 513, 1025] {
            let g = ChunkGrid::new(n, n);
            for d in [0.0, 1_000.0, 1_000_000.0] {
                assert_eq!(choose_step(&g, &boxed(d), 1.0, &view(1080, 60.0), None), 1);
            }
        }
        assert!(ChunkGrid::new(1026, 1025).uses_lod());
        assert!(!ChunkGrid::new(1025, 1025).uses_lod());
    }

    #[test]
    fn lod_follows_the_three_pixel_rule() {
        let g = ChunkGrid::new(4097, 4097);
        let v = view(1080, 60.0);
        for (d, want) in [
            (0.0, 1),
            (600.0, 1),
            (650.0, 2),
            (1300.0, 4),
            (2600.0, 8),
            (5200.0, 16),
            (1e6, 16),
        ] {
            assert_eq!(choose_step(&g, &boxed(d), 1.0, &v, None), want, "at {d}");
        }
        assert_eq!(
            choose_step(&g, &boxed(650.0), 1.0, &view(2160, 60.0), None),
            1
        );
        assert_eq!(
            choose_step(&g, &boxed(650.0), 1.0, &view(1080, 30.0), None),
            1
        );
        assert_eq!(
            choose_step(&g, &boxed(5200.0), 1.0, &view(0, 60.0), None),
            1
        );
    }

    #[test]
    fn lod_hysteresis_coarsens_late_and_refines_at_once() {
        let g = ChunkGrid::new(4097, 4097);
        let v = view(1080, 60.0);
        let step = |d: f32, prev: usize| choose_step(&g, &boxed(d), 1.0, &v, Some(prev));
        assert_eq!(step(650.0, 1), 1);
        assert_eq!(step(800.0, 1), 2);
        assert_eq!(step(650.0, 2), 2);
        assert_eq!(step(620.0, 2), 1);
        assert_eq!(step(650.0, 4), 2);
        assert_eq!(step(1300.0, 2), 2);
        assert_eq!(step(1600.0, 2), 4);
    }

    #[test]
    fn bounds_cover_heights_and_skirts() {
        let (hm, paint) = hilly(300, 200);
        let grid = ChunkGrid::for_heightmap(&hm);
        let mut big = Heightmap::flat(1090, 1030, 1.0);
        crate::add_hills(&mut big, 6, 30.0);
        let big_paint = PaintLayers::for_heightmap(&big);
        let big_grid = ChunkGrid::for_heightmap(&big);
        let cases: Vec<(&Heightmap, &PaintLayers, ChunkGrid, usize)> = (0..grid.count())
            .map(|c| (&hm, &paint, grid, c))
            .chain(std::iter::once((
                &big,
                &big_paint,
                big_grid,
                big_grid.index(5, 5),
            )))
            .collect();
        for (h, p, g, c) in cases {
            let b = chunk_bounds(h, &g, c);
            for step in LOD_STEPS {
                for v in build_chunk_mesh(h, p, &g, c, step, None).vertices {
                    let q = Vec3::from(v.position);
                    assert!(q.cmpge(b.min).all() && q.cmple(b.max).all());
                }
            }
        }
    }

    #[test]
    fn coarse_steps_keep_chunk_corners() {
        let hm = Heightmap::flat(1090, 1030, 1.0);
        let paint = PaintLayers::for_heightmap(&hm);
        let grid = ChunkGrid::for_heightmap(&hm);
        let c = grid.index(17, 5);
        let (x0, z0, x1, z1) = grid.points(c);
        assert_eq!(samples(x0, x1, 16).len(), 2);
        for step in LOD_STEPS {
            let m = build_chunk_mesh(&hm, &paint, &grid, c, step, None);
            for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
                assert!(
                    m.vertices
                        .iter()
                        .any(|v| v.position[0] == x as f32 && v.position[2] == z as f32),
                    "corner ({x}, {z}) missing at step {step}"
                );
            }
        }
    }

    #[test]
    fn tint_sets_alpha() {
        let (hm, paint) = hilly(30, 20);
        let grid = ChunkGrid::for_heightmap(&hm);
        let f = |x: usize, _z: usize| x == 5;
        let m = build_chunk_mesh(&hm, &paint, &grid, 0, 1, Some(&f));
        for v in &m.vertices {
            let want = if v.position[0] == 5.0 { 1.0 } else { 0.0 };
            assert_eq!(v.color[3], want);
        }
    }
}
