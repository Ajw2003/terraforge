//! Box selection: which terrain points and things a box drawn on screen covers.

use crate::GroundArea;
use tf_core::glam::{Mat4, Vec2, Vec3, Vec4};
use tf_terrain::Heightmap;

/// A box drawn over the 3D view. Corners are 0..1 across the view, with
/// (0, 0) at the top left, the same as `FlyCamera::screen_ray`.
#[derive(Clone, Copy, Debug)]
pub struct ScreenBox {
    pub view_proj: Mat4,
    pub camera_pos: Vec3,
    pub min: Vec2,
    pub max: Vec2,
}

impl ScreenBox {
    pub fn new(view_proj: Mat4, camera_pos: Vec3, a: Vec2, b: Vec2) -> Self {
        Self {
            view_proj,
            camera_pos,
            min: a.min(b),
            max: a.max(b),
        }
    }

    /// Where a world point shows on screen (0..1), if it is in front of the camera.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        project(self.view_proj, p)
    }

    pub fn covers(&self, p: Vec3) -> bool {
        self.project(p)
            .is_some_and(|s| s.cmpge(self.min).all() && s.cmple(self.max).all())
    }

    /// Terrain points inside the box that the camera can see.
    pub fn pick_ground(&self, terrain: &Heightmap) -> Option<GroundArea> {
        let (_, top) = terrain.range();
        let s = terrain.spacing();
        let points = (0..terrain.depth()).flat_map(|z| (0..terrain.width()).map(move |x| (x, z)));
        let picked = points.filter(|&(x, z)| {
            let p = Vec3::new(x as f32 * s, terrain.get(x, z), z as f32 * s);
            self.covers(p) && visible_from(terrain, top, self.camera_pos, p)
        });
        GroundArea::from_points(picked.collect::<Vec<_>>(), s)
    }

    /// Ids of things inside the box that the camera can see.
    pub fn pick_items(&self, terrain: &Heightmap, positions: &[(u64, Vec3)]) -> Vec<u64> {
        let (_, top) = terrain.range();
        positions
            .iter()
            .filter(|(_, p)| self.covers(*p) && visible_from(terrain, top, self.camera_pos, *p))
            .map(|(id, _)| *id)
            .collect()
    }

    /// The visible thing nearest to `at` on screen, within `radius` (in the
    /// same 0..1 units, measured across the width). For a single click.
    pub fn nearest_item(
        &self,
        terrain: &Heightmap,
        positions: &[(u64, Vec3)],
        at: Vec2,
        radius: f32,
        aspect: f32,
    ) -> Option<u64> {
        let (_, top) = terrain.range();
        let scale = Vec2::new(1.0, 1.0 / aspect.max(1e-4));
        positions
            .iter()
            .filter_map(|(id, p)| {
                let d = ((self.project(*p)? - at) * scale).length();
                (d <= radius && visible_from(terrain, top, self.camera_pos, *p)).then_some((d, *id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }
}

/// Where a world point shows on screen (0..1, (0, 0) top left), if it is in
/// front of the camera.
pub fn project(view_proj: Mat4, p: Vec3) -> Option<Vec2> {
    let c: Vec4 = view_proj * p.extend(1.0);
    if c.w <= 1e-5 {
        return None;
    }
    let ndc = c.truncate() / c.w;
    Some(Vec2::new((ndc.x + 1.0) * 0.5, (1.0 - ndc.y) * 0.5))
}

/// Can the eye see point `p`, or is a hill in the way? `top` is the
/// terrain's highest height: past it nothing can block the view.
pub fn visible_from(terrain: &Heightmap, top: f32, eye: Vec3, p: Vec3) -> bool {
    let to_eye = eye - p;
    let dist = to_eye.length();
    if dist < 1e-4 {
        return true;
    }
    let dir = to_eye / dist;
    let step = terrain.spacing();
    // Start a little way along so the point's own ground does not hide it.
    let mut t = step;
    while t < dist {
        let q = p + dir * t;
        if q.y > top {
            return true;
        }
        if terrain.contains(q.x, q.z) && q.y < terrain.sample(q.x, q.z) - 0.05 {
            return false;
        }
        t += step;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::FlyCamera;

    /// Camera above the middle of a 101 x 101 m terrain, looking straight down.
    fn top_down() -> (FlyCamera, Heightmap) {
        let cam = FlyCamera {
            position: Vec3::new(50.0, 120.0, 50.0),
            pitch: -1.55,
            yaw: 0.0,
            ..Default::default()
        };
        (cam, Heightmap::flat(101, 101, 1.0))
    }

    fn full_box(cam: &FlyCamera, a: Vec2, b: Vec2) -> ScreenBox {
        ScreenBox::new(cam.view_projection(1.0), cam.position, a, b)
    }

    #[test]
    fn middle_of_screen_projects_to_middle() {
        let (cam, _) = top_down();
        let ahead = cam.position + cam.forward() * 100.0;
        let uv = project(cam.view_projection(1.0), ahead).unwrap();
        assert!(uv.distance(Vec2::splat(0.5)) < 1e-4, "{uv}");
    }

    #[test]
    fn behind_the_camera_is_never_covered() {
        let (cam, _) = top_down();
        let b = full_box(&cam, Vec2::ZERO, Vec2::ONE);
        assert!(!b.covers(Vec3::new(50.0, 500.0, 50.0)));
    }

    #[test]
    fn small_box_in_middle_picks_ground_around_middle() {
        let (cam, hm) = top_down();
        let b = full_box(&cam, Vec2::splat(0.45), Vec2::splat(0.55));
        let area = b.pick_ground(&hm).unwrap();
        assert!(area.contains(50, 50));
        assert!(!area.contains(0, 0));
        let size = area.size_m();
        assert!(size.x > 5.0 && size.x < 30.0, "{size}");
    }

    #[test]
    fn hill_hides_ground_behind_it() {
        let mut hm = Heightmap::flat(101, 101, 1.0);
        // A wall across the terrain at z = 50.
        for x in 0..101 {
            for z in 48..53 {
                hm.set(x, z, 30.0);
            }
        }
        let eye = Vec3::new(50.0, 10.0, 100.0);
        assert!(visible_from(&hm, 30.0, eye, Vec3::new(50.0, 0.0, 80.0)));
        assert!(!visible_from(&hm, 30.0, eye, Vec3::new(50.0, 0.0, 20.0)));
        // The near edge of the wall's top faces the eye.
        assert!(visible_from(&hm, 30.0, eye, Vec3::new(50.0, 30.0, 52.0)));
    }

    #[test]
    fn picks_items_inside_box_and_nearest_on_click() {
        let (cam, hm) = top_down();
        let items = [
            (1, Vec3::new(50.0, 0.0, 50.0)),
            (2, Vec3::new(5.0, 0.0, 5.0)),
        ];
        let b = full_box(&cam, Vec2::splat(0.4), Vec2::splat(0.6));
        assert_eq!(b.pick_items(&hm, &items), vec![1]);
        let click = b.nearest_item(&hm, &items, Vec2::splat(0.5), 0.02, 1.0);
        assert_eq!(click, Some(1));
        assert_eq!(
            b.nearest_item(&hm, &items, Vec2::splat(0.7), 0.02, 1.0),
            None
        );
    }
}
