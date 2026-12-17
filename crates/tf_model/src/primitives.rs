//! Ready-made starting shapes, each with a tidy UV map.
//!
//! All shapes are centred on the origin, sit in metres, and face outwards.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::mesh::{Edge, Face, Mesh};

/// The shapes the "Add shape" list offers, with their settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Primitive {
    Plane {
        size: f32,
    },
    Cube {
        size: f32,
    },
    Grid {
        size: f32,
        cuts_x: u32,
        cuts_z: u32,
    },
    Circle {
        radius: f32,
        points: u32,
        filled: bool,
    },
    Cylinder {
        radius: f32,
        height: f32,
        sides: u32,
    },
    Cone {
        radius: f32,
        top_radius: f32,
        height: f32,
        sides: u32,
    },
    UvSphere {
        radius: f32,
        segments: u32,
        rings: u32,
    },
    IcoSphere {
        radius: f32,
        subdivisions: u32,
    },
    Torus {
        radius: f32,
        tube_radius: f32,
        segments: u32,
        tube_segments: u32,
    },
}

impl Primitive {
    /// The presets shown first in the "Add shape" list.
    pub fn presets() -> Vec<(&'static str, Primitive)> {
        vec![
            ("Cube", Primitive::Cube { size: 1.0 }),
            ("Plane", Primitive::Plane { size: 1.0 }),
            (
                "Cylinder",
                Primitive::Cylinder {
                    radius: 0.5,
                    height: 1.0,
                    sides: 12,
                },
            ),
            (
                "Ball (rings)",
                Primitive::UvSphere {
                    radius: 0.5,
                    segments: 16,
                    rings: 8,
                },
            ),
            (
                "Ball (even triangles)",
                Primitive::IcoSphere {
                    radius: 0.5,
                    subdivisions: 1,
                },
            ),
            (
                "Cone",
                Primitive::Cone {
                    radius: 0.5,
                    top_radius: 0.0,
                    height: 1.0,
                    sides: 12,
                },
            ),
            (
                "Ring (torus)",
                Primitive::Torus {
                    radius: 0.5,
                    tube_radius: 0.15,
                    segments: 16,
                    tube_segments: 8,
                },
            ),
            (
                "Circle",
                Primitive::Circle {
                    radius: 0.5,
                    points: 12,
                    filled: true,
                },
            ),
            (
                "Grid",
                Primitive::Grid {
                    size: 2.0,
                    cuts_x: 4,
                    cuts_z: 4,
                },
            ),
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            Primitive::Plane { .. } => "Plane",
            Primitive::Cube { .. } => "Cube",
            Primitive::Grid { .. } => "Grid",
            Primitive::Circle { .. } => "Circle",
            Primitive::Cylinder { .. } => "Cylinder",
            Primitive::Cone { .. } => "Cone",
            Primitive::UvSphere { .. } => "Ball (rings)",
            Primitive::IcoSphere { .. } => "Ball (even triangles)",
            Primitive::Torus { .. } => "Ring (torus)",
        }
    }

    pub fn build(&self) -> Mesh {
        match *self {
            Primitive::Plane { size } => grid(size, 1, 1),
            Primitive::Cube { size } => cube(size),
            Primitive::Grid {
                size,
                cuts_x,
                cuts_z,
            } => grid(size, cuts_x.max(1), cuts_z.max(1)),
            Primitive::Circle {
                radius,
                points,
                filled,
            } => circle(radius, points.max(3), filled),
            Primitive::Cylinder {
                radius,
                height,
                sides,
            } => cone(radius, radius, height, sides.max(3)),
            Primitive::Cone {
                radius,
                top_radius,
                height,
                sides,
            } => cone(radius, top_radius, height, sides.max(3)),
            Primitive::UvSphere {
                radius,
                segments,
                rings,
            } => uv_sphere(radius, segments.max(3), rings.max(2)),
            Primitive::IcoSphere {
                radius,
                subdivisions,
            } => ico_sphere(radius, subdivisions.min(5)),
            Primitive::Torus {
                radius,
                tube_radius,
                segments,
                tube_segments,
            } => torus(radius, tube_radius, segments.max(3), tube_segments.max(3)),
        }
    }
}

fn face_uv(verts: Vec<u32>, uvs: Vec<Vec2>) -> Face {
    let mut f = Face::new(verts);
    f.uvs = uvs;
    f
}

/// A cube with each side its own UV island laid out as a cross.
pub fn cube(size: f32) -> Mesh {
    let h = size * 0.5;
    let mut m = Mesh::new();
    for z in [-h, h] {
        for y in [-h, h] {
            for x in [-h, h] {
                m.add_vertex(Vec3::new(x, y, z));
            }
        }
    }
    // index = x + 2y + 4z
    let sides: [([u32; 4], Vec2); 6] = [
        ([4, 5, 7, 6], Vec2::new(1.0, 1.0)), // +Z front
        ([1, 0, 2, 3], Vec2::new(3.0, 1.0)), // -Z back
        ([5, 1, 3, 7], Vec2::new(2.0, 1.0)), // +X right
        ([0, 4, 6, 2], Vec2::new(0.0, 1.0)), // -X left
        ([6, 7, 3, 2], Vec2::new(1.0, 2.0)), // +Y top
        ([0, 1, 5, 4], Vec2::new(1.0, 0.0)), // -Y bottom
    ];
    let corner = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    for (verts, cell) in sides {
        let uvs = corner.iter().map(|c| (cell + *c) * 0.25).collect();
        m.add_face(face_uv(verts.to_vec(), uvs));
    }
    // Cut the cross open along the edges that are not shared in the layout.
    for e in [(0, 1), (2, 3), (0, 2), (4, 0), (6, 2), (5, 1), (7, 3)] {
        m.seams.insert(Edge::new(e.0, e.1));
    }
    m
}

/// A flat square grid on the ground (XZ), facing up.
pub fn grid(size: f32, cuts_x: u32, cuts_z: u32) -> Mesh {
    let mut m = Mesh::new();
    let h = size * 0.5;
    for j in 0..=cuts_z {
        for i in 0..=cuts_x {
            let u = i as f32 / cuts_x as f32;
            let v = j as f32 / cuts_z as f32;
            m.add_vertex(Vec3::new(-h + u * size, 0.0, h - v * size));
        }
    }
    let w = cuts_x + 1;
    for j in 0..cuts_z {
        for i in 0..cuts_x {
            let a = j * w + i;
            let uv = |i: u32, j: u32| Vec2::new(i as f32 / cuts_x as f32, j as f32 / cuts_z as f32);
            m.add_face(face_uv(
                vec![a, a + 1, a + w + 1, a + w],
                vec![uv(i, j), uv(i + 1, j), uv(i + 1, j + 1), uv(i, j + 1)],
            ));
        }
    }
    m
}

/// A flat circle on the ground, facing up. Not filled means only the ring
/// of edges.
pub fn circle(radius: f32, points: u32, filled: bool) -> Mesh {
    let mut m = Mesh::new();
    for i in 0..points {
        let a = i as f32 / points as f32 * TAU;
        m.add_vertex(Vec3::new(a.cos() * radius, 0.0, -a.sin() * radius));
    }
    if filled {
        let verts: Vec<u32> = (0..points).collect();
        let uvs = (0..points)
            .map(|i| {
                let a = i as f32 / points as f32 * TAU;
                Vec2::new(0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5)
            })
            .collect();
        m.add_face(face_uv(verts, uvs));
    } else {
        for i in 0..points {
            m.loose_edges.insert(Edge::new(i, (i + 1) % points));
        }
    }
    m
}

/// A cone or cylinder standing on the ground plane, centred at half height.
/// `top_radius` 0 makes a point.
pub fn cone(radius: f32, top_radius: f32, height: f32, sides: u32) -> Mesh {
    let mut m = Mesh::new();
    let h = height * 0.5;
    let ring = |m: &mut Mesh, r: f32, y: f32| -> Vec<u32> {
        (0..sides)
            .map(|i| {
                let a = i as f32 / sides as f32 * TAU;
                m.add_vertex(Vec3::new(a.cos() * r, y, -a.sin() * r))
            })
            .collect()
    };
    let bottom = ring(&mut m, radius, -h);
    let pointed = top_radius <= 1e-6;
    let top = if pointed {
        vec![m.add_vertex(Vec3::new(0.0, h, 0.0))]
    } else {
        ring(&mut m, top_radius, h)
    };
    // Sides: u along the ring, v up. Lower half of the UV square.
    for i in 0..sides as usize {
        let j = (i + 1) % sides as usize;
        let u0 = i as f32 / sides as f32;
        let u1 = (i + 1) as f32 / sides as f32;
        if pointed {
            m.add_face(face_uv(
                vec![bottom[i], bottom[j], top[0]],
                vec![
                    Vec2::new(u0, 0.0),
                    Vec2::new(u1, 0.0),
                    Vec2::new((u0 + u1) * 0.5, 0.5),
                ],
            ));
        } else {
            m.add_face(face_uv(
                vec![bottom[i], bottom[j], top[j], top[i]],
                vec![
                    Vec2::new(u0, 0.0),
                    Vec2::new(u1, 0.0),
                    Vec2::new(u1, 0.5),
                    Vec2::new(u0, 0.5),
                ],
            ));
        }
        m.seams.insert(Edge::new(bottom[i], bottom[j]));
        if !pointed {
            m.seams.insert(Edge::new(top[i], top[j]));
        }
    }
    m.seams.insert(Edge::new(bottom[0], top[0]));
    let cap_uv = |i: usize, centre: Vec2| {
        let a = i as f32 / sides as f32 * TAU;
        centre + Vec2::new(a.cos(), a.sin()) * 0.24
    };
    // Bottom cap faces down: walk the ring backwards.
    let verts: Vec<u32> = bottom.iter().rev().copied().collect();
    let uvs = (0..sides as usize)
        .rev()
        .map(|i| cap_uv(i, Vec2::new(0.25, 0.75)))
        .collect();
    m.add_face(face_uv(verts, uvs));
    if !pointed {
        let uvs = (0..sides as usize)
            .map(|i| cap_uv(i, Vec2::new(0.75, 0.75)))
            .collect();
        m.add_face(face_uv(top.clone(), uvs));
    }
    for f in &mut m.faces[..sides as usize] {
        f.smooth = true;
    }
    m
}

/// A ball made of rings and segments, like a globe.
pub fn uv_sphere(radius: f32, segments: u32, rings: u32) -> Mesh {
    let mut m = Mesh::new();
    let top = m.add_vertex(Vec3::new(0.0, radius, 0.0));
    let mut rows = Vec::new();
    for r in 1..rings {
        let phi = r as f32 / rings as f32 * PI;
        let row: Vec<u32> = (0..segments)
            .map(|s| {
                let th = s as f32 / segments as f32 * TAU;
                m.add_vertex(
                    Vec3::new(phi.sin() * th.cos(), phi.cos(), -phi.sin() * th.sin()) * radius,
                )
            })
            .collect();
        rows.push(row);
    }
    let bottom = m.add_vertex(Vec3::new(0.0, -radius, 0.0));
    let seg = segments as usize;
    let uv =
        |s: usize, r: u32| Vec2::new(s as f32 / segments as f32, 1.0 - r as f32 / rings as f32);
    for s in 0..seg {
        let t = (s + 1) % seg;
        m.add_face(face_uv(
            vec![top, rows[0][s], rows[0][t]],
            vec![
                Vec2::new((s as f32 + 0.5) / segments as f32, 1.0),
                uv(s, 1),
                uv(s + 1, 1),
            ],
        ));
    }
    for r in 0..rows.len() - 1 {
        for s in 0..seg {
            let t = (s + 1) % seg;
            let rr = r as u32 + 1;
            m.add_face(face_uv(
                vec![rows[r][s], rows[r + 1][s], rows[r + 1][t], rows[r][t]],
                vec![uv(s, rr), uv(s, rr + 1), uv(s + 1, rr + 1), uv(s + 1, rr)],
            ));
        }
    }
    let last = rows.len() - 1;
    for s in 0..seg {
        let t = (s + 1) % seg;
        m.add_face(face_uv(
            vec![rows[last][s], bottom, rows[last][t]],
            vec![
                uv(s, rings - 1),
                Vec2::new((s as f32 + 0.5) / segments as f32, 0.0),
                uv(s + 1, rings - 1),
            ],
        ));
    }
    // Seam down one side so the map can lie flat.
    let mut prev = top;
    for row in &rows {
        m.seams.insert(Edge::new(prev, row[0]));
        prev = row[0];
    }
    m.seams.insert(Edge::new(prev, bottom));
    for f in &mut m.faces {
        f.smooth = true;
    }
    m
}

/// A ball made of even triangles.
pub fn ico_sphere(radius: f32, subdivisions: u32) -> Mesh {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut pos: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut tris: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..subdivisions {
        let mut mid = std::collections::HashMap::new();
        let mut midpoint = |a: u32, b: u32, pos: &mut Vec<Vec3>| -> u32 {
            *mid.entry(Edge::new(a, b)).or_insert_with(|| {
                pos.push(((pos[a as usize] + pos[b as usize]) * 0.5).normalize());
                (pos.len() - 1) as u32
            })
        };
        let mut next = Vec::with_capacity(tris.len() * 4);
        for [a, b, c] in tris {
            let ab = midpoint(a, b, &mut pos);
            let bc = midpoint(b, c, &mut pos);
            let ca = midpoint(c, a, &mut pos);
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        tris = next;
    }
    let mut m = Mesh::new();
    m.positions = pos.iter().map(|p| *p * radius).collect();
    for t in tris {
        let mut f = Face::new(t.to_vec());
        f.smooth = true;
        m.add_face(f);
    }
    crate::uv::smart_project(&mut m, None, 66.0, 0.02);
    m
}

/// A ring shape (doughnut) lying flat on the ground.
pub fn torus(radius: f32, tube_radius: f32, segments: u32, tube_segments: u32) -> Mesh {
    let mut m = Mesh::new();
    let (seg, tseg) = (segments as usize, tube_segments as usize);
    for i in 0..seg {
        let a = i as f32 / segments as f32 * TAU;
        let dir = Vec3::new(a.cos(), 0.0, -a.sin());
        for j in 0..tseg {
            let b = j as f32 / tube_segments as f32 * TAU;
            m.add_vertex(dir * (radius + tube_radius * b.cos()) + Vec3::Y * tube_radius * b.sin());
        }
    }
    let id = |i: usize, j: usize| ((i % seg) * tseg + (j % tseg)) as u32;
    let uv =
        |i: usize, j: usize| Vec2::new(i as f32 / segments as f32, j as f32 / tube_segments as f32);
    for i in 0..seg {
        for j in 0..tseg {
            let mut f = face_uv(
                vec![id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)],
                vec![uv(i, j), uv(i + 1, j), uv(i + 1, j + 1), uv(i, j + 1)],
            );
            f.smooth = true;
            m.add_face(f);
        }
    }
    for i in 0..seg {
        m.seams.insert(Edge::new(id(i, 0), id(i + 1, 0)));
    }
    for j in 0..tseg {
        m.seams.insert(Edge::new(id(0, j), id(0, j + 1)));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check;

    #[test]
    fn every_closed_primitive_is_watertight_and_faces_out() {
        for (name, p) in Primitive::presets() {
            let m = p.build();
            let report = check::check_mesh(&m);
            let closed = !matches!(
                p,
                Primitive::Plane { .. } | Primitive::Grid { .. } | Primitive::Circle { .. }
            );
            if closed {
                assert!(
                    report.is_empty(),
                    "{name}: {:?}",
                    report.iter().map(|f| &f.message).collect::<Vec<_>>()
                );
                assert!(check::signed_volume(&m) > 0.0, "{name} is inside out");
            }
            for f in &m.faces {
                assert_eq!(f.verts.len(), f.uvs.len(), "{name}");
            }
        }
    }

    #[test]
    fn plane_faces_up() {
        let m = grid(1.0, 1, 1);
        assert!(m.face_normal(0).y > 0.99);
        let c = circle(1.0, 8, true);
        assert!(c.face_normal(0).y > 0.99);
    }
}
