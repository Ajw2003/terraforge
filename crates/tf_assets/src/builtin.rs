//! Objects that ship with the editor, made from simple shapes in code, so
//! there is something to paint with before any model is imported.

use crate::{Category, MeshBuilder, MeshData};
use tf_core::Rng;
use tf_core::glam::Vec3;

const BARK: Vec3 = Vec3::new(0.22, 0.13, 0.07);
const NEEDLES: Vec3 = Vec3::new(0.07, 0.20, 0.10);
const LEAVES: Vec3 = Vec3::new(0.16, 0.32, 0.08);
const BUSH: Vec3 = Vec3::new(0.12, 0.26, 0.09);
const GRASS: Vec3 = Vec3::new(0.25, 0.42, 0.10);
const STONE: Vec3 = Vec3::new(0.32, 0.31, 0.29);
const DARK_STONE: Vec3 = Vec3::new(0.24, 0.23, 0.22);
const CUT_WOOD: Vec3 = Vec3::new(0.55, 0.40, 0.22);
const PETAL_YELLOW: Vec3 = Vec3::new(0.80, 0.62, 0.12);
const PETAL_WHITE: Vec3 = Vec3::new(0.80, 0.80, 0.76);

/// A built-in object: a stable key (for saving), a name, its drawer section,
/// a one-sentence description and the mesh.
pub struct Builtin {
    pub key: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub description: &'static str,
    pub mesh: MeshData,
}

/// Every built-in object, in drawer order.
pub fn all() -> Vec<Builtin> {
    vec![
        Builtin {
            key: "pine_tree",
            name: "Pine tree",
            category: Category::Trees,
            description: "A tall evergreen, about 9 m high.",
            mesh: pine_tree(),
        },
        Builtin {
            key: "leafy_tree",
            name: "Leafy tree",
            category: Category::Trees,
            description: "A round-topped tree, about 7 m high.",
            mesh: leafy_tree(),
        },
        Builtin {
            key: "tree_stump",
            name: "Tree stump",
            category: Category::Trees,
            description: "A cut stump, about 0.6 m high.",
            mesh: stump(),
        },
        Builtin {
            key: "bush",
            name: "Bush",
            category: Category::Plants,
            description: "A low leafy bush, about 1.3 m high.",
            mesh: bush(),
        },
        Builtin {
            key: "grass_tuft",
            name: "Grass tuft",
            category: Category::Plants,
            description: "A clump of grass blades, about 0.5 m high.",
            mesh: grass_tuft(),
        },
        Builtin {
            key: "flowers",
            name: "Flowers",
            category: Category::Plants,
            description: "A few small yellow and white flowers, about 0.4 m high.",
            mesh: flowers(),
        },
        Builtin {
            key: "small_rock",
            name: "Small rock",
            category: Category::Rocks,
            description: "A rock about 0.6 m across.",
            mesh: small_rock(),
        },
        Builtin {
            key: "boulder",
            name: "Boulder",
            category: Category::Rocks,
            description: "A large rock about 3 m across.",
            mesh: boulder(),
        },
    ]
}

fn pine_tree() -> MeshData {
    let mut b = MeshBuilder::new();
    b.cylinder(Vec3::ZERO, 0.28, 0.2, 2.2, 6, BARK, BARK);
    let layers = [
        (1.6, 2.4, 3.6),
        (3.4, 1.9, 3.2),
        (5.2, 1.4, 2.8),
        (6.8, 0.9, 2.3),
    ];
    for (i, (y, r, h)) in layers.into_iter().enumerate() {
        let shade = 1.0 + i as f32 * 0.06;
        b.cone(Vec3::new(0.0, y, 0.0), r, h, 7, NEEDLES * shade);
    }
    b.finish()
}

fn leafy_tree() -> MeshData {
    let mut b = MeshBuilder::new();
    b.cylinder(Vec3::ZERO, 0.32, 0.22, 3.4, 6, BARK, BARK);
    b.blob(
        Vec3::new(0.0, 4.6, 0.0),
        Vec3::new(2.4, 2.0, 2.4),
        0.12,
        11,
        LEAVES,
    );
    b.blob(
        Vec3::new(1.2, 3.9, 0.6),
        Vec3::new(1.5, 1.3, 1.5),
        0.12,
        12,
        LEAVES * 0.92,
    );
    b.blob(
        Vec3::new(-1.0, 4.1, -0.8),
        Vec3::new(1.4, 1.2, 1.4),
        0.12,
        13,
        LEAVES * 1.06,
    );
    b.finish()
}

fn stump() -> MeshData {
    let mut b = MeshBuilder::new();
    b.cylinder(Vec3::ZERO, 0.55, 0.45, 0.6, 8, BARK, CUT_WOOD);
    b.finish()
}

fn bush() -> MeshData {
    let mut b = MeshBuilder::new();
    b.blob(
        Vec3::new(0.0, 0.7, 0.0),
        Vec3::new(1.0, 0.65, 1.0),
        0.15,
        21,
        BUSH,
    );
    b.blob(
        Vec3::new(0.6, 0.5, 0.3),
        Vec3::new(0.6, 0.5, 0.6),
        0.15,
        22,
        BUSH * 1.08,
    );
    b.blob(
        Vec3::new(-0.5, 0.45, -0.4),
        Vec3::new(0.6, 0.45, 0.6),
        0.15,
        23,
        BUSH * 0.94,
    );
    let mut mesh = b.finish();
    mesh.sit_on_ground();
    mesh
}

fn grass_tuft() -> MeshData {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(31);
    for i in 0..9 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU + rng.range(-0.3, 0.3);
        let r = rng.range(0.03, 0.15);
        let base = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 0.035;
        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * rng.range(0.05, 0.2);
        let tip = base + lean + Vec3::Y * rng.range(0.35, 0.55);
        b.two_sided(base - side, base + side, tip, GRASS * rng.range(0.85, 1.1));
    }
    b.finish()
}

fn flowers() -> MeshData {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(41);
    for i in 0..5 {
        let a = i as f32 / 5.0 * std::f32::consts::TAU + rng.range(-0.4, 0.4);
        let r = rng.range(0.05, 0.2);
        let base = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let height = rng.range(0.25, 0.4);
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 0.015;
        let top = base + Vec3::Y * height;
        b.two_sided(base - side, base + side, top, GRASS);
        let petal = if i % 2 == 0 {
            PETAL_YELLOW
        } else {
            PETAL_WHITE
        };
        b.blob(top, Vec3::new(0.05, 0.03, 0.05), 0.1, 50 + i, petal);
    }
    b.finish()
}

fn small_rock() -> MeshData {
    let mut b = MeshBuilder::new();
    b.blob(Vec3::ZERO, Vec3::new(0.32, 0.2, 0.26), 0.22, 61, STONE);
    let mut mesh = b.finish();
    sink(&mut mesh, 0.25);
    mesh
}

fn boulder() -> MeshData {
    let mut b = MeshBuilder::new();
    b.blob(Vec3::ZERO, Vec3::new(1.6, 1.1, 1.3), 0.2, 71, DARK_STONE);
    let mut mesh = b.finish();
    sink(&mut mesh, 0.2);
    mesh
}

/// Sit on the ground, then push a share of the height below it, so rocks
/// look bedded in instead of balanced on a point.
fn sink(mesh: &mut MeshData, share: f32) {
    mesh.sit_on_ground();
    let drop = mesh.height() * share;
    for v in &mut mesh.vertices {
        v.position[1] -= drop;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_has_triangles_and_a_unique_key() {
        let all = all();
        let mut keys: Vec<_> = all.iter().map(|b| b.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), all.len());
        for b in &all {
            assert!(b.mesh.triangle_count() > 0, "{}", b.name);
            assert!(
                b.mesh
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < b.mesh.vertices.len()),
                "{}",
                b.name
            );
        }
    }

    #[test]
    fn sizes_match_descriptions() {
        let height = |key: &str| {
            all()
                .into_iter()
                .find(|b| b.key == key)
                .unwrap()
                .mesh
                .height()
        };
        assert!((8.0..10.0).contains(&height("pine_tree")));
        assert!((6.0..8.0).contains(&height("leafy_tree")));
        assert!((0.3..0.7).contains(&height("grass_tuft")));
    }
}
