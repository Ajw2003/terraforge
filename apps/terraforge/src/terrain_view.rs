//! The terrain as the graphics card holds it: one mesh per chunk, sent
//! again only when that chunk changed or needs another detail step. See
//! `docs/systems/terrain-chunks.md`.

use crate::app::EditorApp;
use crate::terrain_tools::Area;
use tf_render::{FrameSettings, Frustum, ViewportRenderer};
use tf_terrain::{ChunkBounds, ChunkGrid, Heightmap, LodView, choose_step, chunk_bounds};

/// The terrain as the GPU holds it: which step each chunk was sent at,
/// which chunks must be built again, and their boxes.
pub struct TerrainView {
    grid: ChunkGrid,
    /// Step on the GPU; `None` = not on the GPU.
    built: Vec<Option<usize>>,
    dirty: Vec<bool>,
    /// Valid for chunks that are not dirty.
    bounds: Vec<ChunkBounds>,
    /// The renderer's chunk list must be re-made.
    reset: bool,
    /// Heights, paint or tint changed since `take_changes`.
    moved: bool,
    /// Paint changed since `take_changes`.
    paint_moved: bool,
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

impl TerrainView {
    /// A view of a terrain this size with nothing on the GPU yet.
    pub fn new(width: usize, depth: usize) -> Self {
        let grid = ChunkGrid::new(width, depth);
        let n = grid.count();
        Self {
            grid,
            built: vec![None; n],
            dirty: vec![true; n],
            bounds: vec![ChunkBounds::default(); n],
            reset: true,
            moved: true,
            paint_moved: true,
        }
    }

    pub fn grid(&self) -> ChunkGrid {
        self.grid
    }

    /// The stored box of chunk `i`.
    pub fn bounds(&self, i: usize) -> ChunkBounds {
        self.bounds[i]
    }

    /// Every chunk must be sent again; a new size starts a new chunk list.
    pub fn mark_all(&mut self, width: usize, depth: usize) {
        let grid = ChunkGrid::new(width, depth);
        if grid != self.grid {
            let n = grid.count();
            self.grid = grid;
            self.built = vec![None; n];
            self.bounds = vec![ChunkBounds::default(); n];
            self.reset = true;
        }
        self.dirty = vec![true; self.grid.count()];
        self.moved = true;
        self.paint_moved = true;
    }

    /// The points in `area` changed (`paint`: their paint did).
    pub fn mark_area(&mut self, area: Area, paint: bool) {
        for i in self.grid.chunks_touching(area) {
            self.dirty[i] = true;
        }
        self.moved = true;
        self.paint_moved |= paint;
    }

    /// (terrain moved, paint moved) since the last call; clears both.
    /// Only the editor view calls it.
    pub fn take_changes(&mut self) -> (bool, bool) {
        (
            std::mem::take(&mut self.moved),
            std::mem::take(&mut self.paint_moved),
        )
    }

    /// Chunks that must be built again, ascending.
    #[cfg(test)]
    pub fn dirty_chunks(&self) -> Vec<usize> {
        (0..self.dirty.len()).filter(|&i| self.dirty[i]).collect()
    }

    #[cfg(test)]
    pub fn mark_clean(&mut self) {
        self.dirty.fill(false);
    }

    /// What to send for a camera drawing `hm` with `frame`. Records the
    /// result as done.
    pub fn plan(&mut self, hm: &Heightmap, frame: &FrameSettings) -> SyncPlan {
        if ChunkGrid::for_heightmap(hm) != self.grid {
            self.mark_all(hm.width(), hm.depth());
        }
        debug_assert!(
            !self.grid.uses_lod() || frame.picture_height > 0,
            "big terrains need the picture height to choose detail"
        );
        let mut plan = SyncPlan::default();
        if self.reset {
            plan.reset = Some(self.grid.count());
            self.built.fill(None);
            self.reset = false;
        }
        let frustum = Frustum::from_view_proj(frame.view_proj);
        let view = LodView {
            camera_pos: frame.camera_pos,
            fov_y: frame.fov_y,
            picture_height: frame.picture_height,
        };
        for i in 0..self.grid.count() {
            let dirty = self.dirty[i];
            if dirty {
                self.bounds[i] = chunk_bounds(hm, &self.grid, i);
            }
            let b = self.bounds[i];
            if !frustum.sees_box(b.min, b.max) {
                // A hidden chunk is never left on the GPU with old heights,
                // so its stored box always matches its mesh.
                if dirty && self.built[i].is_some() {
                    plan.forget.push(i);
                    self.built[i] = None;
                }
                self.dirty[i] = false;
                continue;
            }
            let want = choose_step(&self.grid, &b, hm.spacing(), &view, self.built[i]);
            if dirty || self.built[i] != Some(want) {
                plan.build.push((i, want));
                self.built[i] = Some(want);
                self.dirty[i] = false;
            }
        }
        plan
    }
}

impl EditorApp {
    /// Send the terrain chunks a camera drawing `frame` needs: changed
    /// chunks, chunks it newly sees, and chunks whose detail changed.
    pub(crate) fn sync_terrain(
        &mut self,
        renderer: &mut ViewportRenderer,
        device: &tf_render::wgpu::Device,
        queue: &tf_render::wgpu::Queue,
        frame: &FrameSettings,
    ) {
        let (h, p) = crate::terrain_tools::shown(&self.terrain, &self.paint, &self.preview);
        let plan = self.terrain_view.plan(h, frame);
        if let Some(n) = plan.reset {
            renderer.reset_terrain_chunks(n);
        }
        for i in plan.forget {
            renderer.forget_terrain_chunk(i);
        }
        if plan.build.is_empty() {
            return;
        }
        let tint = crate::terrain_tools::preview_tint(&self.terrain, &self.paint, &self.preview);
        let grid = self.terrain_view.grid();
        for (i, step) in plan.build {
            let mesh = tf_terrain::build_chunk_mesh(h, p, &grid, i, step, tint.as_deref());
            renderer.upload_terrain_chunk(device, queue, i, &mesh, &self.terrain_view.bounds(i));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::Tool;
    use crate::layout::LayoutState;
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_core::FlyCamera;
    use tf_core::glam::{Vec2, Vec3};
    use tf_terrain::{BrushMode, PaintLayers};

    /// A fresh editor in a folder of its own.
    pub(crate) fn editor(name: &str) -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_chunks_{}_{}_{}",
            name,
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        EditorApp::start(
            dir,
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        )
    }

    /// Give the editor a new terrain, as opening or making one does.
    pub(crate) fn set_terrain(a: &mut EditorApp, hm: Heightmap) {
        a.paint = PaintLayers::for_heightmap(&hm);
        a.terrain = hm;
        a.terrain_changed_shape();
    }

    fn hilly(width: usize, depth: usize) -> Heightmap {
        let mut hm = Heightmap::flat(width, depth, 1.0);
        tf_terrain::add_hills(&mut hm, 2, 25.0);
        hm
    }

    fn frame(a: &EditorApp, cam: &FlyCamera, picture_height: u32) -> FrameSettings {
        FrameSettings {
            view_proj: cam.view_projection(16.0 / 9.0),
            camera_pos: cam.position,
            fov_y: cam.fov_y,
            picture_height,
            ..a.art_frame_base()
        }
    }

    fn camera(position: Vec3, yaw: f32, pitch: f32) -> FlyCamera {
        FlyCamera {
            position,
            yaw,
            pitch,
            ..Default::default()
        }
    }

    /// Chunks the camera sees, by their stored boxes.
    fn seen(tv: &TerrainView, f: &FrameSettings) -> Vec<usize> {
        let frustum = Frustum::from_view_proj(f.view_proj);
        (0..tv.grid().count())
            .filter(|&i| {
                let b = tv.bounds(i);
                frustum.sees_box(b.min, b.max)
            })
            .collect()
    }

    /// One Raise or paint stroke of 20 m from (1000, 1000) to (1100, 1000).
    fn long_stroke(a: &mut EditorApp) {
        for k in 0..=10 {
            let center = Vec2::new(1000.0 + 10.0 * k as f32, 1000.0);
            assert!(a.stroke_frame(center, 0.0, false, 0.1));
        }
        a.finish_stroke();
    }

    #[test]
    fn brush_frame_marks_only_chunks_under_brush() {
        let mut a = editor("brush_frame");
        set_terrain(&mut a, Heightmap::flat(4097, 4097, 1.0));
        a.terrain_view.mark_clean();
        a.tool = Tool::Sculpt;
        a.brush.mode = BrushMode::Raise;
        a.brush.radius = 20.0;
        assert!(a.stroke_frame(Vec2::new(1024.0, 1024.0), 0.0, false, 0.1));
        let g = a.terrain_view.grid();
        let mut want = vec![
            g.index(15, 15),
            g.index(16, 15),
            g.index(15, 16),
            g.index(16, 16),
        ];
        want.sort();
        assert_eq!(a.terrain_view.dirty_chunks(), want);
    }

    #[test]
    fn plan_builds_visible_chunks_only() {
        let a = editor("plan_visible");
        let hm = hilly(513, 513);
        let mut tv = TerrainView::new(513, 513);
        // In the middle, looking towards low z: about half is in view.
        let ahead = frame(&a, &camera(Vec3::new(256.0, 60.0, 256.0), 0.0, -0.2), 720);
        let first = tv.plan(&hm, &ahead);
        assert_eq!(first.reset, Some(64));
        assert!(first.forget.is_empty());
        let front = seen(&tv, &ahead);
        assert!(
            !front.is_empty() && front.len() < 64,
            "{} seen",
            front.len()
        );
        let want: Vec<_> = front.iter().map(|&i| (i, 1)).collect();
        assert_eq!(first.build, want);

        assert_eq!(tv.plan(&hm, &ahead), SyncPlan::default());

        // Change everything and turn round: the chunks now in view are
        // built again, the ones behind that were built are dropped.
        tv.mark_area((0, 0, 512, 512), false);
        let behind = frame(
            &a,
            &camera(Vec3::new(256.0, 60.0, 256.0), std::f32::consts::PI, -0.2),
            720,
        );
        let plan = tv.plan(&hm, &behind);
        let back = seen(&tv, &behind);
        assert_eq!(plan.reset, None);
        assert_eq!(plan.build, back.iter().map(|&i| (i, 1)).collect::<Vec<_>>());
        let dropped: Vec<_> = front
            .iter()
            .copied()
            .filter(|i| !back.contains(i))
            .collect();
        assert!(!dropped.is_empty());
        assert_eq!(plan.forget, dropped);
    }

    #[test]
    fn plan_changes_step_with_distance_on_big_terrains() {
        let a = editor("plan_distance");
        let hm = Heightmap::flat(2049, 2049, 1.0);
        let mut tv = TerrainView::new(2049, 2049);
        let g = tv.grid();
        let (near, far) = (g.index(0, 0), g.index(31, 31));
        let corner = |p: f32, yaw: f32| frame(&a, &camera(Vec3::new(p, 3.0, p), yaw, 0.0), 1080);
        let quarter = std::f32::consts::FRAC_PI_4;

        let plan = tv.plan(&hm, &corner(5.0, -3.0 * quarter));
        let step = |plan: &SyncPlan, i: usize| plan.build.iter().find(|b| b.0 == i).map(|b| b.1);
        assert_eq!(step(&plan, near), Some(1));
        assert!(
            step(&plan, far).is_some_and(|s| s > 1),
            "{:?}",
            step(&plan, far)
        );

        let plan = tv.plan(&hm, &corner(2043.0, quarter));
        assert_eq!(step(&plan, far), Some(1));
        assert!(
            step(&plan, near).is_some_and(|s| s > 1),
            "{:?}",
            step(&plan, near)
        );
    }

    #[test]
    fn small_terrain_plan_is_full_detail() {
        let a = editor("plan_small");
        let hm = hilly(1025, 1025);
        let mut tv = TerrainView::new(1025, 1025);
        let cams = [
            camera(Vec3::new(5.0, 3.0, 5.0), -0.75 * std::f32::consts::PI, 0.0),
            camera(Vec3::new(512.0, 2000.0, 512.0), 0.0, -1.5),
            camera(
                Vec3::new(-3000.0, 100.0, 512.0),
                std::f32::consts::FRAC_PI_2,
                0.0,
            ),
        ];
        let mut built = 0;
        for cam in &cams {
            let plan = tv.plan(&hm, &frame(&a, cam, 1080));
            assert!(plan.build.iter().all(|b| b.1 == 1), "{:?}", plan.build);
            built += plan.build.len();
        }
        assert!(built > 0);
    }

    #[test]
    fn new_size_resets_chunk_list() {
        let a = editor("plan_reset");
        let cam = camera(Vec3::new(64.0, 300.0, 400.0), 0.0, -0.6);
        let mut tv = TerrainView::new(129, 129);
        assert_eq!(
            tv.plan(&hilly(129, 129), &frame(&a, &cam, 720)).reset,
            Some(4)
        );
        tv.mark_all(257, 257);
        assert_eq!(tv.grid().count(), 16);
        assert_eq!(
            tv.plan(&hilly(257, 257), &frame(&a, &cam, 720)).reset,
            Some(16)
        );
        assert_eq!(tv.plan(&hilly(257, 257), &frame(&a, &cam, 720)).reset, None);
    }

    #[test]
    fn sculpt_stroke_undo_stores_only_touched_chunks() {
        let mut a = editor("sculpt_bytes");
        set_terrain(&mut a, Heightmap::flat(4097, 4097, 1.0));
        a.tool = Tool::Sculpt;
        a.brush.mode = BrushMode::Raise;
        a.brush.radius = 20.0;
        let before = a.history.terrain_bytes();
        long_stroke(&mut a);
        assert_eq!(a.history.terrain_bytes() - before, 49_152);
    }

    #[test]
    fn paint_stroke_undo_stores_only_touched_chunks() {
        let mut a = editor("paint_bytes");
        set_terrain(&mut a, Heightmap::flat(4097, 4097, 1.0));
        a.tool = Tool::Paint;
        a.paint_brush.layer = 2;
        a.paint_brush.radius = 20.0;
        let before = a.history.terrain_bytes();
        long_stroke(&mut a);
        assert_eq!(a.history.terrain_bytes() - before, 98_304);
    }

    #[test]
    fn stroke_undo_and_redo_restore_heights_and_paint() {
        let mut a = editor("stroke_undo");
        set_terrain(&mut a, hilly(300, 200));
        let (h0, p0) = (a.terrain.clone(), a.paint.clone());

        a.tool = Tool::Sculpt;
        a.brush.mode = BrushMode::Raise;
        a.brush.radius = 15.0;
        for k in 0..10 {
            a.stroke_frame(Vec2::new(50.0 + 4.0 * k as f32, 60.0), 0.0, false, 0.1);
        }
        a.finish_stroke();
        a.tool = Tool::Paint;
        a.paint_brush.layer = 2;
        a.paint_brush.radius = 15.0;
        for k in 0..10 {
            a.stroke_frame(Vec2::new(120.0 + 4.0 * k as f32, 130.0), 0.0, false, 0.1);
        }
        let paint_area = a.stroke.as_ref().unwrap().patch.area().unwrap();
        a.finish_stroke();
        let (h1, p1) = (a.terrain.clone(), a.paint.clone());
        assert!(h1 != h0 && p1 != p0, "both strokes changed the terrain");

        a.terrain_view.mark_clean();
        a.undo();
        assert_eq!(
            a.terrain_view.dirty_chunks(),
            a.terrain_view.grid().chunks_touching(paint_area)
        );
        a.undo();
        assert!(a.terrain == h0, "heights back");
        assert!(a.paint == p0, "paint back");
        a.redo();
        a.redo();
        assert!(a.terrain == h1, "heights again");
        assert!(a.paint == p1, "paint again");
    }
}
