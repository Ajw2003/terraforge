use crate::Ray;
use glam::{Mat4, Vec2, Vec3};

/// Unreal-style editor camera: hold the right mouse button to look around and
/// move with WASD/QE; the middle mouse button pans; the wheel moves forward.
#[derive(Clone, Debug)]
pub struct FlyCamera {
    pub position: Vec3,
    /// Turn left/right, in radians. 0 looks down -Z.
    pub yaw: f32,
    /// Look up/down, in radians. Clamped so the view never flips.
    pub pitch: f32,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
    /// Units per second when flying.
    pub speed: f32,
}

impl Default for FlyCamera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 60.0, 120.0),
            yaw: 0.0,
            pitch: -0.45,
            fov_y: 60f32.to_radians(),
            near: 0.1,
            far: 5000.0,
            speed: 40.0,
        }
    }
}

const PITCH_LIMIT: f32 = 1.55;

impl FlyCamera {
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(-sy * cp, sp, -cy * cp)
    }

    pub fn right(&self) -> Vec3 {
        self.forward().cross(Vec3::Y).normalize()
    }

    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward())
    }

    /// Turn the camera. `delta` is in radians (x = yaw, y = pitch).
    pub fn look(&mut self, delta: Vec2) {
        self.yaw -= delta.x;
        self.pitch = (self.pitch - delta.y).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Move relative to where the camera faces. `input` is
    /// (right, up, forward), each usually -1, 0 or 1.
    pub fn fly(&mut self, input: Vec3, dt: f32) {
        let step = self.right() * input.x + Vec3::Y * input.y + self.forward() * input.z;
        self.position += step * self.speed * dt;
    }

    /// Slide sideways and up/down, in world units.
    pub fn pan(&mut self, delta: Vec2) {
        self.position += self.right() * delta.x + self.up() * delta.y;
    }

    /// Move along the view direction, in world units.
    pub fn dolly(&mut self, amount: f32) {
        self.position += self.forward() * amount;
    }

    /// Place the camera so a box from `min` to `max` fills the view.
    pub fn frame(&mut self, min: Vec3, max: Vec3) {
        let center = (min + max) * 0.5;
        let radius = (max - min).length() * 0.5;
        let dist = radius / (self.fov_y * 0.5).tan();
        self.position = center - self.forward() * dist;
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_to_rh(self.position, self.forward(), Vec3::Y)
    }

    /// Projection with depth in 0..1, as wgpu expects.
    pub fn projection(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov_y, aspect.max(1e-4), self.near, self.far)
    }

    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        self.projection(aspect) * self.view()
    }

    /// Ray from the camera through a point on screen.
    /// `uv` is 0..1 with (0, 0) at the top left.
    pub fn screen_ray(&self, uv: Vec2, aspect: f32) -> Ray {
        let ndc = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
        let inv = self.view_projection(aspect).inverse();
        let far = inv.project_point3(ndc.extend(1.0));
        Ray::new(self.position, far - self.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_yaw_looks_down_negative_z() {
        let cam = FlyCamera {
            pitch: 0.0,
            ..Default::default()
        };
        assert!(cam.forward().abs_diff_eq(Vec3::NEG_Z, 1e-6));
        assert!(cam.right().abs_diff_eq(Vec3::X, 1e-6));
    }

    #[test]
    fn center_of_screen_ray_matches_forward() {
        let cam = FlyCamera::default();
        let ray = cam.screen_ray(Vec2::splat(0.5), 16.0 / 9.0);
        assert!(ray.dir.abs_diff_eq(cam.forward(), 1e-4), "{:?}", ray.dir);
        assert!(ray.origin.abs_diff_eq(cam.position, 1e-6));
    }

    #[test]
    fn left_edge_ray_points_left() {
        let cam = FlyCamera {
            pitch: 0.0,
            ..Default::default()
        };
        let ray = cam.screen_ray(Vec2::new(0.0, 0.5), 1.0);
        assert!(ray.dir.x < -0.1);
    }

    #[test]
    fn pitch_is_clamped() {
        let mut cam = FlyCamera::default();
        cam.look(Vec2::new(0.0, -100.0));
        assert!(cam.pitch <= PITCH_LIMIT);
        cam.look(Vec2::new(0.0, 100.0));
        assert!(cam.pitch >= -PITCH_LIMIT);
    }

    #[test]
    fn frame_keeps_box_in_front() {
        let mut cam = FlyCamera::default();
        cam.frame(Vec3::splat(-10.0), Vec3::splat(10.0));
        let to_center = (Vec3::ZERO - cam.position).normalize();
        assert!(to_center.dot(cam.forward()) > 0.999);
    }

    #[test]
    fn fly_moves_forward() {
        let mut cam = FlyCamera {
            pitch: 0.0,
            speed: 10.0,
            ..Default::default()
        };
        let start = cam.position;
        cam.fly(Vec3::Z, 1.0);
        assert!((cam.position - (start + Vec3::NEG_Z * 10.0)).length() < 1e-4);
    }
}
