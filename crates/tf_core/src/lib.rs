//! Shared building blocks: rays and the editor camera.
//!
//! Nothing here knows about windows or the GPU, so it is easy to test and
//! can be reused by any tool or exporter.

mod camera;
mod rng;

pub use camera::FlyCamera;
pub use glam;
pub use rng::Rng;

use glam::Vec3;

/// A line that starts at `origin` and goes on forever in `dir`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    /// Always unit length.
    pub dir: Vec3,
}

impl Ray {
    pub fn new(origin: Vec3, dir: Vec3) -> Self {
        Self {
            origin,
            dir: dir.normalize(),
        }
    }

    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }
}
