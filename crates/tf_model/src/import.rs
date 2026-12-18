//! Bringing in shapes from other tools: plain triangles (as model files
//! give them) become an editable [`Mesh`] with shared points, so the edit
//! tools can follow edges from face to face.
//!
//! This crate does not read model files itself; the editor reads them and
//! passes plain slices here.

use crate::mesh::{Face, MaterialSlot, Mesh};
use glam::Vec3;
use std::collections::HashMap;

/// Points closer than this, in metres, become one point.
pub const MERGE_DISTANCE: f32 = 0.0001;

/// The slot colour used when the triangles carry no colours.
const DEFAULT_COLOUR: [f32; 4] = [0.8, 0.8, 0.8, 1.0];

/// Triangles to an editable mesh: points closer than [`MERGE_DISTANCE`]
/// merged, smooth shading, one material slot per distinct colour
/// ("Colour 1", "Colour 2", ... in first-seen order).
///
/// A face takes the colour of its first corner. Triangles left with fewer
/// than three different points after merging are dropped, and so are
/// triangles with an index out of range. With `colours` empty or shorter
/// than `positions`, every face uses one slot "Colour 1" in light grey.
pub fn from_triangles(positions: &[Vec3], colours: &[[f32; 3]], indices: &[u32]) -> Mesh {
    let mut mesh = Mesh::default();
    // Each input point to its kept point.
    let mut kept_of = Vec::with_capacity(positions.len());
    // Kept points by grid cell, so only nearby cells are searched.
    let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let cell = |p: Vec3| {
        let c = (p / MERGE_DISTANCE).floor();
        (c.x as i64, c.y as i64, c.z as i64)
    };
    for &p in positions {
        let (cx, cy, cz) = cell(p);
        let mut found = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(list) = grid.get(&(cx + dx, cy + dy, cz + dz)) else {
                        continue;
                    };
                    for &k in list {
                        if mesh.positions[k as usize].distance(p) < MERGE_DISTANCE {
                            found = Some(k);
                            break 'search;
                        }
                    }
                }
            }
        }
        let k = found.unwrap_or_else(|| {
            let k = mesh.add_vertex(p);
            grid.entry((cx, cy, cz)).or_default().push(k);
            k
        });
        kept_of.push(k);
    }

    let coloured = !colours.is_empty() && colours.len() >= positions.len();
    if !coloured {
        mesh.materials.push(MaterialSlot {
            name: "Colour 1".into(),
            color: DEFAULT_COLOUR,
            node_material: None,
        });
    }
    let mut slot_of: Vec<([f32; 3], u16)> = Vec::new();
    for t in indices.chunks_exact(3) {
        if t.iter().any(|&i| i as usize >= positions.len()) {
            continue;
        }
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| kept_of[i as usize]);
        if a == b || b == c || a == c {
            continue;
        }
        let material = if coloured {
            let colour = colours[t[0] as usize];
            match slot_of.iter().find(|(c, _)| *c == colour) {
                Some(&(_, slot)) => slot,
                None => {
                    let slot = mesh.materials.len() as u16;
                    mesh.materials.push(MaterialSlot {
                        name: format!("Colour {}", slot + 1),
                        color: [colour[0], colour[1], colour[2], 1.0],
                        node_material: None,
                    });
                    slot_of.push((colour, slot));
                    slot
                }
            }
        } else {
            0
        };
        let mut face = Face::new(vec![a, b, c]);
        face.smooth = true;
        face.material = material;
        mesh.add_face(face);
    }
    if mesh.materials.is_empty() {
        mesh.materials.push(MaterialSlot {
            name: "Colour 1".into(),
            color: DEFAULT_COLOUR,
            node_material: None,
        });
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{self, FindingKind};

    const RED: [f32; 3] = [1.0, 0.0, 0.0];
    const BLUE: [f32; 3] = [0.0, 0.0, 1.0];

    /// Corners of each triangle written out one by one, as files give them.
    fn separate(tris: &[[Vec3; 3]]) -> (Vec<Vec3>, Vec<u32>) {
        let positions: Vec<Vec3> = tris.iter().flatten().copied().collect();
        let indices = (0..positions.len() as u32).collect();
        (positions, indices)
    }

    #[test]
    fn two_triangles_share_their_edge() {
        let (a, b, c, d) = (Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0), Vec3::Y);
        let (p, i) = separate(&[[a, b, c], [a, c, d]]);
        let mesh = from_triangles(&p, &[], &i);
        assert_eq!(mesh.positions.len(), 4);
        assert_eq!(mesh.faces.len(), 2);
    }

    #[test]
    fn merge_distance() {
        let tri = |off: f32| {
            let (p, i) = separate(&[
                [Vec3::ZERO, Vec3::X, Vec3::Y],
                [Vec3::new(off, 0.0, 0.0), Vec3::Z, Vec3::X],
            ]);
            from_triangles(&p, &[], &i).positions.len()
        };
        // The first corners merge or stay apart; X is shared either way.
        assert_eq!(tri(0.00005), 4);
        assert_eq!(tri(0.0002), 5);
    }

    #[test]
    fn a_cube_comes_in_closed() {
        let cube = crate::primitives::cube(2.0);
        let mut tris = Vec::new();
        for f in 0..cube.faces.len() as u32 {
            let face = &cube.faces[f as usize];
            for t in cube.triangulate_face(f) {
                tris.push(t.map(|c| cube.positions[face.verts[c] as usize]));
            }
        }
        let (p, i) = separate(&tris);
        assert_eq!(p.len(), 36);
        let mesh = from_triangles(&p, &[], &i);
        assert_eq!(mesh.positions.len(), 8);
        assert_eq!(mesh.faces.len(), 12);
        let findings = check::check_mesh(&mesh);
        assert!(
            !findings.iter().any(|f| f.kind == FindingKind::DoublePoints),
            "{findings:?}"
        );
        assert_eq!(check::stats(&mesh).open_edges, 0, "no holes");
    }

    #[test]
    fn one_slot_per_colour() {
        let (p, i) = separate(&[
            [Vec3::ZERO, Vec3::X, Vec3::Y],
            [Vec3::Z, Vec3::X, Vec3::Y],
            [Vec3::ONE, Vec3::X, Vec3::Z],
        ]);
        let colours: Vec<[f32; 3]> = [RED, RED, BLUE].iter().flat_map(|c| [*c; 3]).collect();
        let mesh = from_triangles(&p, &colours, &i);
        assert_eq!(mesh.materials.len(), 2);
        assert_eq!(mesh.materials[0].name, "Colour 1");
        assert_eq!(mesh.materials[0].color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(mesh.materials[1].name, "Colour 2");
        assert_eq!(mesh.materials[1].color, [0.0, 0.0, 1.0, 1.0]);
        let slots: Vec<u16> = mesh.faces.iter().map(|f| f.material).collect();
        assert_eq!(slots, vec![0, 0, 1]);
    }

    #[test]
    fn faces_are_smooth() {
        let (p, i) = separate(&[[Vec3::ZERO, Vec3::X, Vec3::Y], [Vec3::Z, Vec3::X, Vec3::Y]]);
        let mesh = from_triangles(&p, &[], &i);
        assert!(mesh.faces.iter().all(|f| f.smooth));
    }

    #[test]
    fn collapsed_triangles_are_dropped() {
        let (p, i) = separate(&[
            [Vec3::ZERO, Vec3::X, Vec3::Y],
            [Vec3::ZERO, Vec3::new(0.00001, 0.0, 0.0), Vec3::Z],
        ]);
        let mesh = from_triangles(&p, &[], &i);
        assert_eq!(mesh.faces.len(), 1);
        assert_eq!(mesh.faces[0].verts.len(), 3);
    }

    #[test]
    fn no_colours_gives_one_slot() {
        let (p, i) = separate(&[[Vec3::ZERO, Vec3::X, Vec3::Y]]);
        let mesh = from_triangles(&p, &[], &i);
        assert_eq!(mesh.materials.len(), 1);
        assert_eq!(mesh.materials[0].name, "Colour 1");
        assert_eq!(mesh.materials[0].color, [0.8, 0.8, 0.8, 1.0]);
    }
}
