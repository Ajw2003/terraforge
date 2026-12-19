//! Turning a model's points into the shape physics uses.

use crate::settings::{Settings, Shape};
use rapier3d::prelude::SharedShape;
use tf_core::glam::Vec3;

/// The shape physics uses, in the object's own space (before its size).
#[derive(Clone, Debug, PartialEq)]
pub enum Resolved {
    Box {
        center: Vec3,
        half: Vec3,
    },
    Ball {
        center: Vec3,
        radius: f32,
    },
    /// Upright: `half_height` is the straight part, not counting the caps.
    Capsule {
        center: Vec3,
        half_height: f32,
        radius: f32,
    },
    /// A shape wrapped tightly around the points, with no dents.
    Hull(Vec<Vec3>),
    /// The model's own triangles.
    Mesh {
        points: Vec<Vec3>,
        triangles: Vec<[u32; 3]>,
    },
}

/// Why no shape could be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeError {
    /// The model has no points.
    Empty,
    /// The points are all in one plane or line, so no wrapped shape fits.
    Flat,
}

impl ShapeError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => "the model has no shape",
            Self::Flat => "the model is completely flat",
        }
    }
}

/// How full a box must be for Automatic to pick a box.
const BOX_FILL: f32 = 0.7;
/// How tall against its width a thing must be for Automatic to pick a capsule.
const CAPSULE_TALL: f32 = 2.5;

pub(crate) fn to_r(v: Vec3) -> rapier3d::math::Vector {
    rapier3d::math::Vector::new(v.x, v.y, v.z)
}

fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), &p| (lo.min(p), hi.max(p)),
    )
}

fn hull_volume(points: &[Vec3]) -> Option<f32> {
    let pts: Vec<_> = points.iter().map(|&p| to_r(p)).collect();
    let shape = SharedShape::convex_hull(&pts)?;
    Some(shape.mass_properties(1.0).mass())
}

/// The shape for an object with these settings and this model.
/// `indices` are triangle corners (three per triangle), used by Exact.
pub fn resolve(
    settings: &Settings,
    points: &[Vec3],
    indices: &[u32],
) -> Result<Resolved, ShapeError> {
    if points.is_empty() {
        return Err(ShapeError::Empty);
    }
    let (lo, hi) = bounds(points);
    let center = (lo + hi) * 0.5;
    let half = ((hi - lo) * 0.5).max(Vec3::splat(0.005));
    let shape = settings.effective_shape();
    Ok(match shape {
        Shape::Box => Resolved::Box { center, half },
        Shape::Ball => Resolved::Ball {
            center,
            radius: half.max_element(),
        },
        Shape::Capsule => capsule(center, half),
        Shape::Exact => {
            let triangles: Vec<[u32; 3]> = indices
                .chunks_exact(3)
                .filter(|t| t.iter().all(|&i| (i as usize) < points.len()))
                .map(|t| [t[0], t[1], t[2]])
                .collect();
            if triangles.is_empty() {
                return Err(ShapeError::Flat);
            }
            Resolved::Mesh {
                points: points.to_vec(),
                triangles,
            }
        }
        Shape::Automatic => {
            let width = half.x.max(half.z);
            if half.y >= CAPSULE_TALL * width {
                capsule(center, half)
            } else {
                let box_volume = 8.0 * half.x * half.y * half.z;
                match hull_volume(points) {
                    Some(v) if v >= BOX_FILL * box_volume => Resolved::Box { center, half },
                    Some(_) => Resolved::Hull(points.to_vec()),
                    None => Resolved::Box { center, half },
                }
            }
        }
    })
}

fn capsule(center: Vec3, half: Vec3) -> Resolved {
    let radius = half.x.max(half.z);
    Resolved::Capsule {
        center,
        half_height: (half.y - radius).max(0.0),
        radius,
    }
}

impl Resolved {
    /// The Rapier shape, at `scale` times the object's size.
    pub(crate) fn shared(&self, scale: f32) -> Option<(Vec3, SharedShape)> {
        Some(match self {
            Self::Box { center, half } => {
                let h = *half * scale;
                (*center * scale, SharedShape::cuboid(h.x, h.y, h.z))
            }
            Self::Ball { center, radius } => (*center * scale, SharedShape::ball(radius * scale)),
            Self::Capsule {
                center,
                half_height,
                radius,
            } => (
                *center * scale,
                SharedShape::capsule_y(half_height * scale, radius * scale),
            ),
            Self::Hull(points) => {
                let pts: Vec<_> = points.iter().map(|&p| to_r(p * scale)).collect();
                (Vec3::ZERO, SharedShape::convex_hull(&pts)?)
            }
            Self::Mesh { points, triangles } => {
                let pts: Vec<_> = points.iter().map(|&p| to_r(p * scale)).collect();
                (
                    Vec3::ZERO,
                    SharedShape::trimesh(pts, triangles.clone()).ok()?,
                )
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Moves;

    fn cube() -> Vec<Vec3> {
        let mut p = Vec::new();
        for x in [-0.5, 0.5] {
            for y in [0.0, 1.0] {
                for z in [-0.5, 0.5] {
                    p.push(Vec3::new(x, y, z));
                }
            }
        }
        p
    }

    fn cylinder(radius: f32, height: f32) -> Vec<Vec3> {
        let mut p = Vec::new();
        for i in 0..16 {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            for y in [0.0, height] {
                p.push(Vec3::new(a.cos() * radius, y, a.sin() * radius));
            }
        }
        p
    }

    fn pyramid() -> Vec<Vec3> {
        vec![
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(-1.0, 0.0, 1.0),
            Vec3::new(0.0, 1.5, 0.0),
        ]
    }

    #[test]
    fn a_cube_becomes_a_box() {
        let r = resolve(&Settings::default(), &cube(), &[]).unwrap();
        assert_eq!(
            r,
            Resolved::Box {
                center: Vec3::new(0.0, 0.5, 0.0),
                half: Vec3::splat(0.5)
            }
        );
    }

    #[test]
    fn a_tall_thin_thing_becomes_a_capsule() {
        let r = resolve(&Settings::default(), &cylinder(0.2, 3.0), &[]).unwrap();
        match r {
            Resolved::Capsule {
                radius,
                half_height,
                ..
            } => {
                assert!((radius - 0.2).abs() < 1e-3);
                assert!((half_height - 1.3).abs() < 1e-3);
            }
            other => panic!("expected a capsule, got {other:?}"),
        }
    }

    #[test]
    fn a_pointed_thing_gets_a_wrapped_shape() {
        let r = resolve(&Settings::default(), &pyramid(), &[]).unwrap();
        assert!(matches!(r, Resolved::Hull(_)));
    }

    #[test]
    fn an_empty_model_has_no_shape() {
        assert_eq!(
            resolve(&Settings::default(), &[], &[]),
            Err(ShapeError::Empty)
        );
    }

    #[test]
    fn exact_uses_the_triangles_only_when_it_stays_still() {
        let still = Settings {
            shape: Shape::Exact,
            ..Settings::default()
        };
        let r = resolve(&still, &pyramid(), &[0, 1, 4, 1, 2, 4]).unwrap();
        assert!(matches!(r, Resolved::Mesh { ref triangles, .. } if triangles.len() == 2));
        let moving = Settings {
            moves: Moves::PushedByPhysics,
            ..still
        };
        assert!(matches!(
            resolve(&moving, &pyramid(), &[0, 1, 4]).unwrap(),
            Resolved::Hull(_)
        ));
    }

    #[test]
    fn every_shape_builds_a_rapier_shape() {
        for shape in Shape::ALL {
            let s = Settings {
                shape,
                ..Settings::default()
            };
            let r = resolve(&s, &cube(), &[0, 1, 2, 2, 1, 3]).unwrap();
            assert!(r.shared(2.0).is_some(), "{shape:?}");
        }
    }
}
