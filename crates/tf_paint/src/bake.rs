//! What the painter knows about a model, worked out once from its shape
//! (Substance Painter calls this baking mesh maps).
//!
//! The model's UV layout is drawn into a square picture: every texel that
//! the layout covers learns which triangle it is on, where that point sits
//! on the model and which way the surface faces there. From that come the
//! helper maps smart masks use:
//!
//! - **ambient occlusion**: how much open sky a point sees (rays cast over
//!   the surface; 1 is fully open, 0 fully hidden);
//! - **convex**: closeness to a sharp outside edge, or a rounded bump;
//! - **concave**: closeness to a sharp inside edge or crease.
//!
//! A few texels around each UV island are filled with their neighbour's
//! data (padding), so filtering in the game never pulls in the background.

use glam::{Vec2, Vec3};
use tf_model::Mesh;

use crate::bvh::{Bvh, Hit};
use crate::layer::{SmartKind, SmartMask};
use crate::noise;

/// Texels of padding around each UV island.
pub const PADDING: usize = 4;

/// Coverage values.
pub const EMPTY: u8 = 0;
pub const SURFACE: u8 = 1;
pub const PADDED: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BakeSettings {
    /// Rays per point for ambient occlusion.
    pub occlusion_rays: u32,
    /// How far ambient occlusion looks, as a part of the model's size.
    pub occlusion_distance: f32,
    /// Width of worn edges and dirty creases, as a part of the model's size.
    pub edge_width: f32,
    /// Corners sharper than this many degrees count as edges.
    pub edge_angle: f32,
}

impl Default for BakeSettings {
    fn default() -> Self {
        Self {
            occlusion_rays: 24,
            occlusion_distance: 0.3,
            edge_width: 0.025,
            edge_angle: 25.0,
        }
    }
}

/// A grid of buckets over the model, holding texel numbers, to find the
/// texels near a point quickly.
#[derive(Clone, Debug, Default)]
pub struct Grid {
    origin: Vec3,
    cell: f32,
    dims: [i32; 3],
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    fn build(points: &[Vec3], ids: &[u32], lo: Vec3, hi: Vec3) -> Self {
        let ext = (hi - lo).max(Vec3::splat(1e-4));
        let cell = (ext.max_element() / 64.0).max(1e-4);
        let dims = [
            ((ext.x / cell) as i32 + 1).max(1),
            ((ext.y / cell) as i32 + 1).max(1),
            ((ext.z / cell) as i32 + 1).max(1),
        ];
        let mut g = Grid {
            origin: lo,
            cell,
            dims,
            starts: Vec::new(),
            items: Vec::new(),
        };
        let cells = (dims[0] * dims[1] * dims[2]) as usize;
        let mut counts = vec![0u32; cells + 1];
        let keys: Vec<usize> = ids.iter().map(|&i| g.key(points[i as usize])).collect();
        for &k in &keys {
            counts[k + 1] += 1;
        }
        for i in 1..counts.len() {
            counts[i] += counts[i - 1];
        }
        let mut fill = counts.clone();
        let mut items = vec![0u32; ids.len()];
        for (&id, &k) in ids.iter().zip(&keys) {
            items[fill[k] as usize] = id;
            fill[k] += 1;
        }
        g.starts = counts;
        g.items = items;
        g
    }

    fn cell_of(&self, p: Vec3) -> [i32; 3] {
        let c = (p - self.origin) / self.cell;
        [
            (c.x as i32).clamp(0, self.dims[0] - 1),
            (c.y as i32).clamp(0, self.dims[1] - 1),
            (c.z as i32).clamp(0, self.dims[2] - 1),
        ]
    }

    fn key(&self, p: Vec3) -> usize {
        let c = self.cell_of(p);
        ((c[2] * self.dims[1] + c[1]) * self.dims[0] + c[0]) as usize
    }

    /// Every texel in the buckets that touch the box from `lo` to `hi`.
    pub fn each_in_box(&self, lo: Vec3, hi: Vec3, mut f: impl FnMut(u32)) {
        if self.starts.is_empty() {
            return;
        }
        let a = self.cell_of(lo);
        let b = self.cell_of(hi);
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    let k = ((z * self.dims[1] + y) * self.dims[0] + x) as usize;
                    for &i in &self.items[self.starts[k] as usize..self.starts[k + 1] as usize] {
                        f(i);
                    }
                }
            }
        }
    }
}

/// One model's surface laid out in its UV picture, plus helper maps.
#[derive(Clone, Debug)]
pub struct MeshBake {
    pub size: usize,
    pub settings: BakeSettings,
    /// [`EMPTY`], [`SURFACE`] or [`PADDED`] for each texel.
    pub coverage: Vec<u8>,
    /// Object-space point on the model for each texel.
    pub position: Vec<Vec3>,
    /// Object-space surface direction for each texel.
    pub normal: Vec<Vec3>,
    /// Triangle number for each texel (`u32::MAX` if empty).
    pub tri: Vec<u32>,
    /// Ambient occlusion: 1 open sky, 0 fully hidden.
    pub occlusion: Vec<f32>,
    /// 0 to 1: near a sharp outside edge or a bump.
    pub convex: Vec<f32>,
    /// 0 to 1: near a sharp inside edge or a crease.
    pub concave: Vec<f32>,
    pub lo: Vec3,
    pub hi: Vec3,
    /// About how many metres one texel covers on the model.
    pub texel_metres: f32,
    /// Triangles in object space, for rays.
    pub bvh: Bvh,
    /// Corner normals of each triangle, for smooth hits.
    pub tri_normals: Vec<[Vec3; 3]>,
    /// Corner UVs of each triangle.
    pub tri_uvs: Vec<[Vec2; 3]>,
    pub grid: Grid,
    /// Texels on the surface (coverage not empty).
    pub texels: Vec<u32>,
}

fn edge(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

pub(crate) fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    if b <= a {
        return if x >= b { 1.0 } else { 0.0 };
    }
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn seg_dist(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    (a + ab * t - p).length()
}

/// The texel of (x, y)'s 2 x 2 block that holds the block's occlusion.
fn rep_of(coverage: &[u8], size: usize, x: usize, y: usize) -> usize {
    let (bx, by) = (x & !1, y & !1);
    [(bx, by), (bx + 1, by), (bx, by + 1), (bx + 1, by + 1)]
        .into_iter()
        .filter(|&(px, py)| px < size && py < size)
        .map(|(px, py)| py * size + px)
        .find(|&j| coverage[j] != EMPTY)
        .unwrap_or(y * size + x)
}

/// Run `f` for each row chunk on every core.
pub(crate) fn par_rows<T: Send>(
    rows: &mut [T],
    row_len: usize,
    f: impl Fn(usize, &mut [T]) + Sync,
) {
    if row_len == 0 || rows.is_empty() {
        return;
    }
    let n_rows = rows.len() / row_len;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, n_rows.max(1));
    let per = n_rows.div_ceil(threads) * row_len;
    std::thread::scope(|s| {
        for (c, chunk) in rows.chunks_mut(per).enumerate() {
            let f = &f;
            s.spawn(move || f(c * per / row_len, chunk));
        }
    });
}

impl MeshBake {
    /// Lay `mesh` (object space, modifiers applied) out at `size` x `size`
    /// texels and work out the helper maps.
    pub fn new(mesh: &Mesh, size: usize, settings: BakeSettings) -> Self {
        let size = size.max(1);
        let n = size * size;
        let corner_n = tf_model::export::corner_normals(mesh);
        let mut tris: Vec<[Vec3; 3]> = Vec::new();
        let mut tri_normals = Vec::new();
        let mut tri_uvs = Vec::new();
        let mut tri_verts = Vec::new();
        let mut tri_smooth = Vec::new();
        for (fi, f) in mesh.faces.iter().enumerate() {
            for t in mesh.triangulate_face(fi as u32) {
                tris.push(t.map(|c| mesh.positions[f.verts[c] as usize]));
                tri_normals.push(t.map(|c| corner_n[fi][c]));
                tri_uvs.push(t.map(|c| f.uvs[c]));
                tri_verts.push(t.map(|c| f.verts[c]));
                tri_smooth.push(f.smooth);
            }
        }
        let (lo, hi) = mesh.bounds().unwrap_or((Vec3::ZERO, Vec3::ONE));
        let diag = (hi - lo).length().max(1e-3);

        // Rounded bumps on smooth faces: how far neighbours fall below each
        // point's surface.
        let vnormals = mesh.vertex_normals();
        let neighbours = mesh.vertex_neighbours();
        let vcurv: Vec<f32> = (0..mesh.positions.len())
            .map(|v| {
                let p = mesh.positions[v];
                let nb = &neighbours[v];
                if nb.is_empty() {
                    return 0.0;
                }
                let s: f32 = nb
                    .iter()
                    .map(|&o| {
                        (mesh.positions[o as usize] - p)
                            .normalize_or_zero()
                            .dot(vnormals[v])
                    })
                    .sum();
                -s / nb.len() as f32
            })
            .collect();

        let mut coverage = vec![EMPTY; n];
        let mut position = vec![Vec3::ZERO; n];
        let mut normal = vec![Vec3::Y; n];
        let mut tri_of = vec![u32::MAX; n];
        let mut curv = vec![0.0f32; n];
        let mut area_3d = 0.0f32;
        for (ti, uv) in tri_uvs.iter().enumerate() {
            let p: [Vec2; 3] = uv.map(|t| Vec2::new(t.x * size as f32, (1.0 - t.y) * size as f32));
            let area = edge(p[2], p[0], p[1]);
            let tp = &tris[ti];
            area_3d += (tp[1] - tp[0]).cross(tp[2] - tp[0]).length() * 0.5;
            if area.abs() < 1e-9 {
                continue;
            }
            let min = p[0].min(p[1]).min(p[2]);
            let max = p[0].max(p[1]).max(p[2]);
            let x0 = (min.x.floor().max(0.0)) as usize;
            let y0 = (min.y.floor().max(0.0)) as usize;
            let x1 = (max.x.ceil() as usize).min(size);
            let y1 = (max.y.ceil() as usize).min(size);
            for y in y0..y1 {
                for x in x0..x1 {
                    let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = edge(c, p[1], p[2]) / area;
                    let w1 = edge(c, p[2], p[0]) / area;
                    let w2 = 1.0 - w0 - w1;
                    let eps = -1e-4;
                    if w0 < eps || w1 < eps || w2 < eps {
                        continue;
                    }
                    let i = y * size + x;
                    if coverage[i] != EMPTY {
                        continue;
                    }
                    coverage[i] = SURFACE;
                    tri_of[i] = ti as u32;
                    position[i] = tp[0] * w0 + tp[1] * w1 + tp[2] * w2;
                    let tn = &tri_normals[ti];
                    normal[i] = (tn[0] * w0 + tn[1] * w1 + tn[2] * w2).normalize_or(Vec3::Y);
                    if tri_smooth[ti] {
                        let tv = &tri_verts[ti];
                        curv[i] = vcurv[tv[0] as usize] * w0
                            + vcurv[tv[1] as usize] * w1
                            + vcurv[tv[2] as usize] * w2;
                    }
                }
            }
        }
        let surface_count = coverage.iter().filter(|&&c| c == SURFACE).count();
        let texel_metres = (area_3d / surface_count.max(1) as f32).sqrt().max(1e-5);

        // Padding around islands: copy the nearest surface texel's data.
        for _ in 0..PADDING {
            let snapshot = coverage.clone();
            for y in 0..size {
                for x in 0..size {
                    let i = y * size + x;
                    if snapshot[i] != EMPTY {
                        continue;
                    }
                    let mut from = None;
                    'n: for dy in [-1i64, 0, 1] {
                        for dx in [-1i64, 0, 1] {
                            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                            if nx < 0 || ny < 0 || nx >= size as i64 || ny >= size as i64 {
                                continue;
                            }
                            let j = ny as usize * size + nx as usize;
                            if snapshot[j] != EMPTY {
                                from = Some(j);
                                break 'n;
                            }
                        }
                    }
                    if let Some(j) = from {
                        coverage[i] = PADDED;
                        position[i] = position[j];
                        normal[i] = normal[j];
                        tri_of[i] = tri_of[j];
                        curv[i] = curv[j];
                    }
                }
            }
        }

        let texels: Vec<u32> = (0..n as u32)
            .filter(|&i| coverage[i as usize] != EMPTY)
            .collect();
        let grid = Grid::build(&position, &texels, lo, hi);
        let bvh = Bvh::new(tris);

        let mut bake = MeshBake {
            size,
            settings,
            coverage,
            position,
            normal,
            tri: tri_of,
            occlusion: vec![1.0; n],
            convex: curv.iter().map(|&k| (k * 3.0).clamp(0.0, 1.0)).collect(),
            concave: curv.iter().map(|&k| (-k * 3.0).clamp(0.0, 1.0)).collect(),
            lo,
            hi,
            texel_metres,
            bvh,
            tri_normals,
            tri_uvs,
            grid,
            texels,
        };
        bake.bake_edges(mesh, diag);
        bake.bake_occlusion(diag);
        bake
    }

    fn bake_edges(&mut self, mesh: &Mesh, diag: f32) {
        let width = (self.settings.edge_width * diag).max(self.texel_metres * 1.5);
        let threshold = self.settings.edge_angle.to_radians();
        let ef = mesh.edge_faces();
        for (e, fs) in &ef {
            let a = mesh.positions[e.0 as usize];
            let b = mesh.positions[e.1 as usize];
            let (convex, strength, faces_n): (bool, f32, Vec<Vec3>) = match fs.as_slice() {
                [f] => (true, 0.6, vec![mesh.face_normal(*f)]),
                [f, g] => {
                    let nf = mesh.face_normal(*f);
                    let ng = mesh.face_normal(*g);
                    let angle = nf.angle_between(ng);
                    if angle.is_nan() || angle <= threshold {
                        continue;
                    }
                    let mid = (a + b) * 0.5;
                    let convex = (mesh.face_center(*g) - mid).dot(nf) < 0.0;
                    let strength = (angle / std::f32::consts::FRAC_PI_2).clamp(0.35, 1.0);
                    (convex, strength, vec![nf, ng])
                }
                _ => continue,
            };
            let pad = Vec3::splat(width);
            let (lo, hi) = (a.min(b) - pad, a.max(b) + pad);
            let (position, normal) = (&self.position, &self.normal);
            let target = if convex {
                &mut self.convex
            } else {
                &mut self.concave
            };
            self.grid.each_in_box(lo, hi, |i| {
                let i = i as usize;
                if !faces_n.iter().any(|n| n.dot(normal[i]) > 0.2) {
                    return;
                }
                let d = seg_dist(position[i], a, b);
                if d < width {
                    let v = strength * (1.0 - smoothstep(0.0, width, d));
                    if v > target[i] {
                        target[i] = v;
                    }
                }
            });
        }
    }

    fn bake_occlusion(&mut self, diag: f32) {
        let rays = self.settings.occlusion_rays.max(1) as usize;
        let reach = self.settings.occlusion_distance * diag;
        let lift = diag * 1e-4 + self.texel_metres * 0.05;
        // Cosine-weighted directions around +Z (spiral), turned per point.
        let dirs: Vec<Vec3> = (0..rays)
            .map(|k| {
                let t = (k as f32 + 0.5) / rays as f32;
                let r = t.sqrt();
                let a = k as f32 * 2.399_963;
                Vec3::new(r * a.cos(), r * a.sin(), (1.0 - t).max(0.0).sqrt())
            })
            .collect();
        let size = self.size;
        let mut occ = vec![1.0f32; size * size];
        {
            let (coverage, position, normal, bvh) =
                (&self.coverage, &self.position, &self.normal, &self.bvh);
            // One sample per 2 x 2 block, shared by its texels.
            par_rows(&mut occ, size, |row0, chunk| {
                let rows = chunk.len() / size;
                for r in 0..rows {
                    let y = row0 + r;
                    for x in 0..size {
                        let i = y * size + x;
                        if coverage[i] == EMPTY {
                            continue;
                        }
                        if rep_of(coverage, size, x, y) != i {
                            continue;
                        }
                        let rep = i;
                        let n = normal[rep];
                        let (t, b) = tf_model::mesh::plane_basis(n);
                        let turn = (rep as f32 * 0.618_034).fract() * std::f32::consts::TAU;
                        let (s, c) = turn.sin_cos();
                        let o = position[rep] + n * lift;
                        let mut open = 0usize;
                        for d in &dirs {
                            let dx = d.x * c - d.y * s;
                            let dy = d.x * s + d.y * c;
                            let dir = (t * dx + b * dy + n * d.z).normalize_or(n);
                            if !bvh.any(o, dir, reach) {
                                open += 1;
                            }
                        }
                        chunk[r * size + x] = open as f32 / rays as f32;
                    }
                }
            });
        }
        for y in 0..size {
            for x in 0..size {
                let i = y * size + x;
                if self.coverage[i] != EMPTY {
                    let rep = rep_of(&self.coverage, size, x, y);
                    occ[i] = occ[rep];
                }
            }
        }
        self.occlusion = occ;
    }

    pub fn is_on_surface(&self, i: usize) -> bool {
        self.coverage[i] != EMPTY
    }

    /// The UV point of texel (x, y)'s centre.
    pub fn uv_of(&self, x: usize, y: usize) -> Vec2 {
        Vec2::new(
            (x as f32 + 0.5) / self.size as f32,
            1.0 - (y as f32 + 0.5) / self.size as f32,
        )
    }

    /// Surface direction at a ray hit, blended from the corners.
    pub fn hit_normal(&self, hit: &Hit) -> Vec3 {
        let n = &self.tri_normals[hit.tri as usize];
        (n[0] * (1.0 - hit.u - hit.v) + n[1] * hit.u + n[2] * hit.v).normalize_or(Vec3::Y)
    }

    /// The UV point at a ray hit.
    pub fn hit_uv(&self, hit: &Hit) -> Vec2 {
        let t = &self.tri_uvs[hit.tri as usize];
        t[0] * (1.0 - hit.u - hit.v) + t[1] * hit.u + t[2] * hit.v
    }

    /// The model's longest side, metres.
    pub fn model_size(&self) -> f32 {
        (self.hi - self.lo).max_element().max(1e-3)
    }

    /// A smart mask's value at texel `i`, 0 (hidden) to 1 (shown).
    pub fn smart_value(&self, i: usize, m: &SmartMask) -> f32 {
        let raw = match m.kind {
            SmartKind::WornEdges => self.convex[i],
            SmartKind::DirtInGaps => self.concave[i].max((1.0 - self.occlusion[i]) * 0.9),
            SmartKind::Shadowed => 1.0 - self.occlusion[i],
            SmartKind::FacingUp => self.normal[i].y.clamp(0.0, 1.0),
            SmartKind::FromTheBottom => {
                let h = self.hi.y - self.lo.y;
                1.0 - ((self.position[i].y - self.lo.y) / h.max(1e-4)).clamp(0.0, 1.0)
            }
        };
        let mut v = raw;
        if m.breakup > 0.0 {
            let p = self.position[i] / m.breakup_size.max(1e-3);
            v += (noise::fbm(p, m.seed) - 0.5) * 2.0 * m.breakup;
        }
        // Amount 0 hides everything, 1 shows everything.
        let soft = (m.softness.clamp(0.0, 1.0) * 0.5).max(0.01);
        let threshold = 1.0 + soft - m.amount.clamp(0.0, 1.0) * (1.0 + 2.0 * soft);
        smoothstep(threshold - soft, threshold + soft, v)
    }

    /// Texels within `radius` of `p` (object space), with their distance.
    pub fn each_near(&self, p: Vec3, radius: f32, mut f: impl FnMut(usize, f32)) {
        let r = Vec3::splat(radius);
        let r2 = radius * radius;
        self.grid.each_in_box(p - r, p + r, |i| {
            let d2 = self.position[i as usize].distance_squared(p);
            if d2 <= r2 {
                f(i as usize, d2.sqrt());
            }
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use tf_model::Primitive;

    /// A 1 m cube with a box UV layout.
    pub fn cube() -> Mesh {
        let mut m = Primitive::Cube { size: 1.0 }.build();
        tf_model::uv::smart_project(&mut m, None, 66.0, 0.02);
        m
    }

    #[test]
    fn a_cube_fills_its_uv_layout() {
        let bake = MeshBake::new(&cube(), 64, BakeSettings::default());
        let on = bake.coverage.iter().filter(|&&c| c == SURFACE).count();
        assert!(on > 64 * 64 / 3, "covered {on}");
        assert!(bake.coverage.contains(&PADDED));
        // Every surface texel sits on the cube's skin.
        for &i in &bake.texels {
            let p = bake.position[i as usize];
            assert!(
                p.abs().max_element() > 0.49 && p.abs().max_element() < 0.51,
                "{p}"
            );
        }
        assert!(bake.texel_metres > 0.0 && bake.texel_metres < 0.1);
    }

    #[test]
    fn cube_edges_are_convex_and_face_middles_are_not() {
        let bake = MeshBake::new(&cube(), 64, BakeSettings::default());
        let mut edge_max = 0.0f32;
        let mut middle_max = 0.0f32;
        for &i in &bake.texels {
            let i = i as usize;
            let p = bake.position[i].abs();
            let mut s = [p.x, p.y, p.z];
            s.sort_by(f32::total_cmp);
            // Second largest near 0.5 means near an edge.
            if s[1] > 0.46 {
                edge_max = edge_max.max(bake.convex[i]);
            }
            if s[1] < 0.2 {
                middle_max = middle_max.max(bake.convex[i]);
            }
            assert_eq!(bake.concave[i], 0.0);
        }
        assert!(edge_max > 0.6, "{edge_max}");
        assert_eq!(middle_max, 0.0);
    }

    #[test]
    fn inside_corners_are_occluded() {
        // A cube on a big floor: the floor next to the cube sees less sky.
        let mut m = Primitive::Cube { size: 1.0 }.build();
        let mut floor = Primitive::Plane { size: 4.0 }.build();
        floor.transform(glam::Mat4::from_translation(Vec3::new(0.0, -0.5, 0.0)));
        m.append(&floor);
        tf_model::uv::smart_project(&mut m, None, 66.0, 0.02);
        let bake = MeshBake::new(&m, 96, BakeSettings::default());
        let mut near = (0.0, 0);
        let mut far = (0.0, 0);
        for &i in &bake.texels {
            let i = i as usize;
            let p = bake.position[i];
            if (p.y + 0.5).abs() > 1e-3 || bake.normal[i].y < 0.9 {
                continue;
            }
            let d = p.x.abs().max(p.z.abs());
            if (0.5..0.6).contains(&d) {
                near.0 += bake.occlusion[i];
                near.1 += 1;
            } else if d > 1.6 {
                far.0 += bake.occlusion[i];
                far.1 += 1;
            }
        }
        let near = near.0 / near.1.max(1) as f32;
        let far = far.0 / far.1.max(1) as f32;
        assert!(near + 0.15 < far, "near {near} far {far}");
    }

    #[test]
    fn smart_masks_follow_the_shape() {
        let bake = MeshBake::new(&cube(), 48, BakeSettings::default());
        let mut m = SmartMask::new(SmartKind::FacingUp);
        m.breakup = 0.0;
        m.softness = 0.0;
        for &i in &bake.texels {
            let i = i as usize;
            let v = bake.smart_value(i, &m);
            if bake.normal[i].y > 0.9 && bake.coverage[i] == SURFACE {
                assert!(v > 0.99);
            }
            if bake.normal[i].y < -0.9 && bake.coverage[i] == SURFACE {
                assert!(v < 0.01);
            }
        }
        // Amount 0 hides everything, 1 shows everything.
        let mut none = SmartMask::new(SmartKind::WornEdges);
        none.amount = 0.0;
        none.breakup = 0.0;
        none.softness = 0.0;
        assert!(
            bake.texels
                .iter()
                .all(|&i| bake.smart_value(i as usize, &none) < 0.01)
        );
    }

    #[test]
    fn rays_hit_the_baked_cube() {
        let bake = MeshBake::new(&cube(), 32, BakeSettings::default());
        let hit = bake
            .bvh
            .closest(Vec3::new(0.1, 0.1, 5.0), -Vec3::Z, 100.0)
            .unwrap();
        assert!((hit.t - 4.5).abs() < 1e-4);
        assert!(bake.hit_normal(&hit).z > 0.99);
        let uv = bake.hit_uv(&hit);
        assert!((0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y));
    }
}
