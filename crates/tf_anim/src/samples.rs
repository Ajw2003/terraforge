//! Simple built-in models, so rigging can be tried without a file.

use crate::character::Character;
use crate::mesh::Mesh;
use glam::Vec3;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Person,
    Animal,
    Snake,
    Lantern,
}

impl Sample {
    pub const ALL: [Sample; 4] = [Self::Person, Self::Animal, Self::Snake, Self::Lantern];

    pub fn label(self) -> &'static str {
        match self {
            Self::Person => "Practice person",
            Self::Animal => "Practice dog",
            Self::Snake => "Practice snake",
            Self::Lantern => "Practice lantern",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Person => "A simple low-poly person, 1.8 m tall, standing with arms out.",
            Self::Animal => "A simple low-poly four-legged animal with a tail.",
            Self::Snake => "A simple low-poly snake lying on the ground.",
            Self::Lantern => "A stiff object, for trying the one-piece rig.",
        }
    }

    pub fn build(self) -> Character {
        let mesh = match self {
            Self::Person => person(),
            Self::Animal => animal(),
            Self::Snake => snake(),
            Self::Lantern => lantern(),
        };
        Character::from_mesh(self.label(), mesh)
    }
}

const SKIN: [f32; 3] = [0.80, 0.62, 0.50];
const SHIRT: [f32; 3] = [0.30, 0.42, 0.55];
const TROUSERS: [f32; 3] = [0.24, 0.25, 0.30];
const SHOES: [f32; 3] = [0.15, 0.13, 0.12];
const FUR: [f32; 3] = [0.62, 0.45, 0.28];
const SCALES: [f32; 3] = [0.35, 0.50, 0.30];
const METAL: [f32; 3] = [0.30, 0.30, 0.32];
const GLASS: [f32; 3] = [0.95, 0.85, 0.55];

fn person() -> Mesh {
    let mut m = Mesh::default();
    for s in [1.0f32, -1.0] {
        // Leg, foot, arm, hand.
        tube(
            &mut m,
            Vec3::new(0.1 * s, 0.95, 0.0),
            Vec3::new(0.1 * s, 0.08, 0.0),
            |t| 0.085 - 0.03 * t,
            8,
            TROUSERS,
        );
        tube(
            &mut m,
            Vec3::new(0.1 * s, 0.05, -0.05),
            Vec3::new(0.1 * s, 0.05, 0.2),
            |_| 0.05,
            4,
            SHOES,
        );
        tube(
            &mut m,
            Vec3::new(0.16 * s, 1.44, 0.0),
            Vec3::new(0.72 * s, 1.44, 0.0),
            |t| 0.055 - 0.015 * t,
            8,
            SHIRT,
        );
        tube(
            &mut m,
            Vec3::new(0.72 * s, 1.44, 0.0),
            Vec3::new(0.86 * s, 1.44, 0.0),
            |_| 0.04,
            3,
            SKIN,
        );
    }
    // Body from hips to neck, then the head.
    tube(
        &mut m,
        Vec3::new(0.0, 0.85, 0.0),
        Vec3::new(0.0, 1.5, 0.0),
        |t| 0.17 + 0.04 * t,
        8,
        SHIRT,
    );
    tube(
        &mut m,
        Vec3::new(0.0, 1.5, 0.0),
        Vec3::new(0.0, 1.58, 0.0),
        |_| 0.05,
        2,
        SKIN,
    );
    tube(
        &mut m,
        Vec3::new(0.0, 1.58, 0.0),
        Vec3::new(0.0, 1.8, 0.0),
        |t| 0.03 + 0.09 * (t * std::f32::consts::PI).sin(),
        6,
        SKIN,
    );
    m.tidy();
    m
}

fn animal() -> Mesh {
    let mut m = Mesh::default();
    tube(
        &mut m,
        Vec3::new(0.0, 0.55, -0.4),
        Vec3::new(0.0, 0.58, 0.35),
        |t| 0.13 + 0.03 * (t * std::f32::consts::PI).sin(),
        8,
        FUR,
    );
    tube(
        &mut m,
        Vec3::new(0.0, 0.6, 0.33),
        Vec3::new(0.0, 0.78, 0.48),
        |_| 0.07,
        3,
        FUR,
    );
    tube(
        &mut m,
        Vec3::new(0.0, 0.8, 0.45),
        Vec3::new(0.0, 0.74, 0.72),
        |t| 0.09 - 0.05 * t,
        4,
        FUR,
    );
    for (x, z) in [(0.09, 0.25), (-0.09, 0.25), (0.09, -0.32), (-0.09, -0.32)] {
        tube(
            &mut m,
            Vec3::new(x, 0.5, z),
            Vec3::new(x, 0.0, z + 0.02),
            |t| 0.045 - 0.015 * t,
            6,
            FUR,
        );
    }
    tube(
        &mut m,
        Vec3::new(0.0, 0.6, -0.42),
        Vec3::new(0.0, 0.75, -0.8),
        |t| 0.035 - 0.025 * t,
        6,
        FUR,
    );
    m.tidy();
    m
}

fn snake() -> Mesh {
    let mut m = Mesh::default();
    tube(
        &mut m,
        Vec3::new(0.0, 0.06, 1.0),
        Vec3::new(0.0, 0.06, -1.0),
        |t| 0.06 * (1.0 - t * 0.85),
        24,
        SCALES,
    );
    m.tidy();
    m
}

fn lantern() -> Mesh {
    let mut m = Mesh::default();
    tube(
        &mut m,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 0.05, 0.0),
        |_| 0.12,
        1,
        METAL,
    );
    tube(
        &mut m,
        Vec3::new(0.0, 0.05, 0.0),
        Vec3::new(0.0, 0.3, 0.0),
        |_| 0.09,
        2,
        GLASS,
    );
    tube(
        &mut m,
        Vec3::new(0.0, 0.3, 0.0),
        Vec3::new(0.0, 0.42, 0.0),
        |t| 0.12 * (1.0 - t),
        1,
        METAL,
    );
    m.tidy();
    m
}

/// A low-poly tube from `a` to `b` with caps, `rings` sections long.
/// `radius(t)` sets the width along it (t from 0 at `a` to 1 at `b`).
fn tube(
    m: &mut Mesh,
    a: Vec3,
    b: Vec3,
    radius: impl Fn(f32) -> f32,
    rings: usize,
    color: [f32; 3],
) {
    const SIDES: usize = 8;
    let axis = (b - a).normalize_or(Vec3::Y);
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let base = m.positions.len() as u32;
    let rings = rings.max(1);
    for r in 0..=rings {
        let t = r as f32 / rings as f32;
        let c = a.lerp(b, t);
        let rad = radius(t).max(0.002);
        for s in 0..SIDES {
            let ang = s as f32 / SIDES as f32 * TAU;
            m.positions.push(c + (u * ang.cos() + v * ang.sin()) * rad);
        }
    }
    let idx = |r: usize, s: usize| base + (r * SIDES + s % SIDES) as u32;
    for r in 0..rings {
        for s in 0..SIDES {
            let (p0, p1, p2, p3) = (idx(r, s), idx(r, s + 1), idx(r + 1, s + 1), idx(r + 1, s));
            m.indices.extend_from_slice(&[p0, p1, p2, p0, p2, p3]);
        }
    }
    // Caps: a centre point at each end.
    for (r, centre, flip) in [(0, a, true), (rings, b, false)] {
        let ci = m.positions.len() as u32;
        m.positions.push(centre);
        for s in 0..SIDES {
            let (p, q) = (idx(r, s), idx(r, s + 1));
            if flip {
                m.indices.extend_from_slice(&[ci, q, p]);
            } else {
                m.indices.extend_from_slice(&[ci, p, q]);
            }
        }
    }
    let added = m.positions.len() - m.colors.len();
    m.colors.extend(std::iter::repeat_n(color, added));
}
