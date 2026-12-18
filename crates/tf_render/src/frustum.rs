//! Skipping things the camera can't see.

use tf_core::glam::{Mat4, Vec3, Vec4, Vec4Swizzles};

/// The six planes of a camera's view, for skipping boxes it can't see.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    /// The view of a camera with this view-projection matrix (wgpu's 0..1 depth).
    pub fn from_view_proj(m: Mat4) -> Self {
        let (r0, r1, r2, r3) = (m.row(0), m.row(1), m.row(2), m.row(3));
        Self {
            planes: [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2],
        }
    }

    /// False only when the box is wholly outside one plane. A box with a
    /// value that is not finite counts as seen.
    pub fn sees_box(&self, min: Vec3, max: Vec3) -> bool {
        if !min.is_finite() || !max.is_finite() {
            return true;
        }
        self.planes.iter().all(|p| {
            let n = p.xyz();
            let corner = Vec3::select(n.cmpge(Vec3::ZERO), max, min);
            n.dot(corner) + p.w >= 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::FlyCamera;

    fn frustum() -> Frustum {
        let cam = FlyCamera {
            position: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            ..Default::default()
        };
        Frustum::from_view_proj(cam.view_projection(1.0))
    }

    fn around(c: Vec3) -> (Vec3, Vec3) {
        (c - Vec3::ONE, c + Vec3::ONE)
    }

    #[test]
    fn box_in_front_is_seen() {
        let f = frustum();
        assert!(f.sees_box(Vec3::new(-1.0, -1.0, -51.0), Vec3::new(1.0, 1.0, -49.0)));
    }

    #[test]
    fn box_behind_or_aside_is_culled() {
        let f = frustum();
        let (a, b) = around(Vec3::new(0.0, 0.0, 50.0));
        assert!(!f.sees_box(a, b));
        let (a, b) = around(Vec3::new(-1000.0, 0.0, -50.0));
        assert!(!f.sees_box(a, b));
    }

    #[test]
    fn box_past_far_plane_is_culled() {
        let f = frustum();
        let (a, b) = around(Vec3::new(0.0, 0.0, -6000.0));
        assert!(!f.sees_box(a, b));
    }

    #[test]
    fn box_around_camera_is_seen() {
        let f = frustum();
        assert!(f.sees_box(Vec3::splat(-10.0), Vec3::splat(10.0)));
    }

    #[test]
    fn non_finite_box_is_seen() {
        let f = frustum();
        assert!(f.sees_box(Vec3::new(f32::NAN, 0.0, 50.0), Vec3::new(1.0, 1.0, 51.0)));
    }
}
