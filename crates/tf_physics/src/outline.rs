//! Lines that show a physics shape, for the editor's Show shapes outline.

use crate::shape::{Resolved, to_r};
use std::collections::BTreeSet;
use tf_core::glam::Vec3;

/// The most lines drawn for one exact shape, so a big model stays quick.
pub const MAX_LINES: usize = 4000;
const RING: usize = 24;

fn ring(center: Vec3, radius: f32, a: Vec3, b: Vec3, out: &mut Vec<(Vec3, Vec3)>) {
    let at = |i: usize| {
        let t = i as f32 / RING as f32 * std::f32::consts::TAU;
        center + (a * t.cos() + b * t.sin()) * radius
    };
    for i in 0..RING {
        out.push((at(i), at(i + 1)));
    }
}

fn edges_of(points: &[Vec3], triangles: &[[u32; 3]], out: &mut Vec<(Vec3, Vec3)>) {
    let mut seen = BTreeSet::new();
    for t in triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let key = (a.min(b), a.max(b));
            if seen.insert(key) {
                let (Some(&p), Some(&q)) = (points.get(a as usize), points.get(b as usize)) else {
                    continue;
                };
                out.push((p, q));
                if out.len() >= MAX_LINES {
                    return;
                }
            }
        }
    }
}

/// Line pieces in the object's own space (before its size).
pub fn outline(shape: &Resolved) -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::new();
    match shape {
        Resolved::Box { center, half } => {
            let c = |x: f32, y: f32, z: f32| *center + *half * Vec3::new(x, y, z);
            for (a, b) in [
                ((-1., -1., -1.), (1., -1., -1.)),
                ((-1., 1., -1.), (1., 1., -1.)),
                ((-1., -1., 1.), (1., -1., 1.)),
                ((-1., 1., 1.), (1., 1., 1.)),
                ((-1., -1., -1.), (-1., 1., -1.)),
                ((1., -1., -1.), (1., 1., -1.)),
                ((-1., -1., 1.), (-1., 1., 1.)),
                ((1., -1., 1.), (1., 1., 1.)),
                ((-1., -1., -1.), (-1., -1., 1.)),
                ((1., -1., -1.), (1., -1., 1.)),
                ((-1., 1., -1.), (-1., 1., 1.)),
                ((1., 1., -1.), (1., 1., 1.)),
            ] {
                out.push((c(a.0, a.1, a.2), c(b.0, b.1, b.2)));
            }
        }
        Resolved::Ball { center, radius } => {
            ring(*center, *radius, Vec3::X, Vec3::Z, &mut out);
            ring(*center, *radius, Vec3::X, Vec3::Y, &mut out);
            ring(*center, *radius, Vec3::Z, Vec3::Y, &mut out);
        }
        Resolved::Capsule {
            center,
            half_height,
            radius,
        } => {
            let up = Vec3::Y * *half_height;
            ring(*center + up, *radius, Vec3::X, Vec3::Z, &mut out);
            ring(*center - up, *radius, Vec3::X, Vec3::Z, &mut out);
            ring(*center, *radius, Vec3::X, Vec3::Z, &mut out);
            for side in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                let s = side * *radius;
                out.push((*center + up + s, *center - up + s));
            }
        }
        Resolved::Hull(points) => {
            let pts: Vec<_> = points.iter().map(|&p| to_r(p)).collect();
            if let Ok((verts, tris)) = rapier3d::parry::transformation::try_convex_hull(&pts) {
                let v: Vec<Vec3> = verts.iter().map(|p| Vec3::new(p.x, p.y, p.z)).collect();
                edges_of(&v, &tris, &mut out);
            }
        }
        Resolved::Mesh { points, triangles } => edges_of(points, triangles, &mut out),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_has_twelve_edges_on_its_corners() {
        let half = Vec3::new(1.0, 2.0, 3.0);
        let lines = outline(&Resolved::Box {
            center: Vec3::ZERO,
            half,
        });
        assert_eq!(lines.len(), 12);
        for (a, b) in lines {
            for p in [a, b] {
                assert_eq!(p.abs(), half);
            }
        }
    }

    #[test]
    fn a_ball_is_three_rings_on_its_surface() {
        let lines = outline(&Resolved::Ball {
            center: Vec3::ONE,
            radius: 2.0,
        });
        assert_eq!(lines.len(), 3 * RING);
        assert!(
            lines
                .iter()
                .all(|(a, _)| ((*a - Vec3::ONE).length() - 2.0).abs() < 1e-4)
        );
    }

    #[test]
    fn a_capsule_is_three_rings_and_four_lines() {
        let lines = outline(&Resolved::Capsule {
            center: Vec3::ZERO,
            half_height: 1.0,
            radius: 0.5,
        });
        assert_eq!(lines.len(), 3 * RING + 4);
    }

    #[test]
    fn a_wrapped_shape_shows_each_edge_once() {
        let pyramid = vec![
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(-1.0, 0.0, 1.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let lines = outline(&Resolved::Hull(pyramid));
        // 4 base edges, 4 slanted, and maybe 1 base diagonal from triangles.
        assert!((8..=9).contains(&lines.len()), "{}", lines.len());
    }
}
