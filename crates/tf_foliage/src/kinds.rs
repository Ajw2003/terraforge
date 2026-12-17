use crate::mesh::{FoliageVertex, Lcg, MeshBuilder};
use std::f32::consts::{PI, TAU};
use tf_core::glam::Vec3;

pub const KIND_COUNT: usize = 7;

/// The built-in plants. Low poly, coloured per vertex, no textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PlantKind {
    ShortGrass,
    TallGrass,
    Wildflowers,
    Fern,
    Bush,
    PineTree,
    LeafyTree,
}

impl PlantKind {
    pub const ALL: [Self; KIND_COUNT] = [
        Self::ShortGrass,
        Self::TallGrass,
        Self::Wildflowers,
        Self::Fern,
        Self::Bush,
        Self::PineTree,
        Self::LeafyTree,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Name shown in the editor.
    pub fn label(self) -> &'static str {
        match self {
            Self::ShortGrass => "Short grass",
            Self::TallGrass => "Tall grass",
            Self::Wildflowers => "Wildflowers",
            Self::Fern => "Ferns",
            Self::Bush => "Bushes",
            Self::PineTree => "Pine trees",
            Self::LeafyTree => "Leafy trees",
        }
    }

    /// One sentence for the hover card.
    pub fn help(self) -> &'static str {
        match self {
            Self::ShortGrass => "Tufts of short grass, about 30 cm tall. Bends easily in the wind.",
            Self::TallGrass => {
                "Tufts of long, pale grass, about 80 cm tall. Bends a lot in the wind."
            }
            Self::Wildflowers => {
                "Small yellow, white and purple flowers on thin stems, about 40 cm tall."
            }
            Self::Fern => "Low ferns with arching leaves, about 40 cm tall.",
            Self::Bush => "Round bushes about 1 m tall. Move a little in strong wind.",
            Self::PineTree => "Pine trees, 4 to 7 m tall. Sway slowly at the top.",
            Self::LeafyTree => {
                "Leafy trees with round crowns, 4 to 7 m tall. Sway slowly at the top."
            }
        }
    }

    /// Short name used in files, for example in the Unity export.
    pub fn id(self) -> &'static str {
        match self {
            Self::ShortGrass => "short_grass",
            Self::TallGrass => "tall_grass",
            Self::Wildflowers => "wildflowers",
            Self::Fern => "fern",
            Self::Bush => "bush",
            Self::PineTree => "pine_tree",
            Self::LeafyTree => "leafy_tree",
        }
    }

    /// Width of the square each plant gets a spot in, in metres. Divides 32.
    pub fn slot(self) -> f32 {
        match self {
            Self::Bush => 2.0,
            Self::PineTree | Self::LeafyTree => 4.0,
            _ => 1.0,
        }
    }

    /// Plants per slot at full coverage (100 %).
    pub fn per_slot(self) -> f32 {
        match self {
            Self::ShortGrass => 3.0,
            Self::TallGrass => 2.0,
            Self::Wildflowers => 1.0,
            Self::Fern => 0.6,
            Self::Bush => 0.5,
            Self::PineTree | Self::LeafyTree => 1.0,
        }
    }

    /// How far a plant may sit from its slot's centre, as a share of the slot.
    /// Below 1 keeps trees from touching.
    pub fn jitter(self) -> f32 {
        match self {
            Self::PineTree | Self::LeafyTree => 0.6,
            Self::Bush => 0.8,
            _ => 1.0,
        }
    }

    /// Smallest and largest size, as a multiple of the mesh.
    pub fn size_range(self) -> (f32, f32) {
        match self {
            Self::PineTree | Self::LeafyTree => (0.75, 1.25),
            Self::Bush => (0.7, 1.3),
            _ => (0.75, 1.3),
        }
    }

    /// Wind speed in m/s at which the top leans half as far as it ever can.
    /// Low = bends easily.
    pub fn stiffness(self) -> f32 {
        match self {
            Self::ShortGrass => 6.0,
            Self::TallGrass => 4.0,
            Self::Wildflowers => 5.0,
            Self::Fern => 8.0,
            Self::Bush => 14.0,
            Self::PineTree => 30.0,
            Self::LeafyTree => 22.0,
        }
    }

    /// Small plants shrink away beyond this distance in metres, so far
    /// grass costs nothing to draw. 0 = always drawn.
    pub fn fade_distance(self) -> f32 {
        match self {
            Self::ShortGrass | Self::Wildflowers => 110.0,
            Self::TallGrass | Self::Fern => 150.0,
            Self::Bush => 350.0,
            Self::PineTree | Self::LeafyTree => 0.0,
        }
    }

    /// Steepest ground this kind is painted on by default, in degrees.
    pub fn default_max_slope(self) -> f32 {
        match self {
            Self::PineTree | Self::LeafyTree => 32.0,
            Self::Bush => 38.0,
            _ => 45.0,
        }
    }

    /// The mesh: root at (0, 0, 0), Y up, metres.
    pub fn mesh(self) -> Vec<FoliageVertex> {
        let mut b = MeshBuilder::default();
        match self {
            Self::ShortGrass => grass(
                &mut b,
                1,
                6,
                (0.24, 0.40),
                0.035,
                0.09,
                SHORT_BASE,
                SHORT_TIP,
            ),
            Self::TallGrass => grass(&mut b, 2, 8, (0.6, 1.0), 0.03, 0.22, TALL_BASE, TALL_TIP),
            Self::Wildflowers => wildflowers(&mut b),
            Self::Fern => fern(&mut b),
            Self::Bush => bush(&mut b),
            Self::PineTree => pine(&mut b),
            Self::LeafyTree => leafy_tree(&mut b),
        }
        b.finish()
    }
}

// Linear RGB colours, muted so painted scenes stay calm.
const SHORT_BASE: Vec3 = Vec3::new(0.10, 0.20, 0.07);
const SHORT_TIP: Vec3 = Vec3::new(0.30, 0.46, 0.16);
const TALL_BASE: Vec3 = Vec3::new(0.16, 0.22, 0.08);
const TALL_TIP: Vec3 = Vec3::new(0.52, 0.50, 0.24);
const STEM: Vec3 = Vec3::new(0.16, 0.30, 0.10);
const FERN_BASE: Vec3 = Vec3::new(0.10, 0.24, 0.08);
const FERN_TIP: Vec3 = Vec3::new(0.24, 0.42, 0.13);
const BARK: Vec3 = Vec3::new(0.24, 0.16, 0.10);
const NEEDLES: Vec3 = Vec3::new(0.07, 0.19, 0.11);
const LEAVES: Vec3 = Vec3::new(0.19, 0.34, 0.11);
const BUSH: Vec3 = Vec3::new(0.14, 0.28, 0.10);

/// One grass blade: a tapered strip with a point, leaning outward.
#[allow(clippy::too_many_arguments)]
fn blade(
    b: &mut MeshBuilder,
    root: Vec3,
    angle: f32,
    height: f32,
    width: f32,
    lean: f32,
    base: Vec3,
    tip: Vec3,
) {
    let out = Vec3::new(angle.cos(), 0.0, angle.sin());
    let side = Vec3::new(-out.z, 0.0, out.x) * width * 0.5;
    let mid_y = height * 0.55;
    let mid = root + out * lean * 0.35 + Vec3::Y * mid_y;
    let top = root + out * lean + Vec3::Y * height;
    let mid_col = base.lerp(tip, 0.55);
    b.quad(
        root - side,
        root + side,
        mid + side * 0.6,
        mid - side * 0.6,
        [base, base, mid_col, mid_col],
    );
    b.tri3(
        mid - side * 0.6,
        mid + side * 0.6,
        top,
        [mid_col, mid_col, tip],
    );
}

#[allow(clippy::too_many_arguments)]
fn grass(
    b: &mut MeshBuilder,
    seed: u32,
    blades: usize,
    height: (f32, f32),
    width: f32,
    lean: f32,
    base: Vec3,
    tip: Vec3,
) {
    let mut r = Lcg::new(seed);
    for i in 0..blades {
        let angle = i as f32 / blades as f32 * TAU + r.range(-0.4, 0.4);
        let dist = r.range(0.02, 0.10);
        let root = Vec3::new(angle.cos() * dist, 0.0, angle.sin() * dist);
        let h = r.range(height.0, height.1);
        let t = r.range(0.85, 1.1);
        blade(
            b,
            root,
            angle,
            h,
            width,
            lean * r.range(0.6, 1.2),
            base * t,
            tip * t,
        );
    }
}

fn wildflowers(b: &mut MeshBuilder) {
    let mut r = Lcg::new(3);
    let heads = [
        Vec3::new(0.80, 0.62, 0.10), // yellow
        Vec3::new(0.82, 0.82, 0.76), // white
        Vec3::new(0.38, 0.24, 0.58), // purple
    ];
    for (i, head) in heads.into_iter().enumerate() {
        let angle = i as f32 / 3.0 * TAU + r.range(-0.3, 0.3);
        let root = Vec3::new(angle.cos(), 0.0, angle.sin()) * r.range(0.04, 0.12);
        let h = r.range(0.32, 0.46);
        let lean = r.range(0.02, 0.06);
        blade(b, root, angle, h, 0.012, lean, STEM, STEM);
        // A flat star of four petals at the top, tilted a little to the light.
        let top = root + Vec3::new(angle.cos(), 0.0, angle.sin()) * lean + Vec3::Y * h;
        let rad = 0.045;
        for k in 0..4 {
            let a0 = k as f32 * TAU / 4.0;
            let a1 = a0 + TAU / 8.0;
            let p0 = top + Vec3::new(a0.cos() * rad, 0.012, a0.sin() * rad);
            let p1 = top + Vec3::new(a1.cos() * rad * 0.45, 0.02, a1.sin() * rad * 0.45);
            let p2 = top
                + Vec3::new(
                    (a0 - TAU / 8.0).cos() * rad * 0.45,
                    0.02,
                    (a0 - TAU / 8.0).sin() * rad * 0.45,
                );
            b.tri_out(top, p0, p1, top - Vec3::Y, head);
            b.tri_out(top, p2, p0, top - Vec3::Y, head);
        }
    }
    // Two leaves at the base.
    blade(b, Vec3::ZERO, 0.6, 0.18, 0.03, 0.08, STEM, STEM * 1.3);
    blade(b, Vec3::ZERO, 3.5, 0.15, 0.03, 0.07, STEM, STEM * 1.3);
}

fn fern(b: &mut MeshBuilder) {
    let mut r = Lcg::new(4);
    let fronds = 7;
    for i in 0..fronds {
        let angle = i as f32 / fronds as f32 * TAU + r.range(-0.25, 0.25);
        let out = Vec3::new(angle.cos(), 0.0, angle.sin());
        let side = Vec3::new(-out.z, 0.0, out.x);
        let len = r.range(0.45, 0.65);
        let rise = r.range(0.32, 0.42);
        let point = |t: f32| out * (t * len) + Vec3::Y * (rise * (1.6 * t - 1.0 * t * t) / 0.64);
        let width = |t: f32| 0.10 * (1.0 - t) * (0.3 + t).min(1.0) + 0.005;
        let steps = 4;
        for s in 0..steps {
            let (t0, t1) = (s as f32 / steps as f32, (s + 1) as f32 / steps as f32);
            let (a, c) = (point(t0), point(t1));
            let (w0, w1) = (width(t0), width(t1));
            let (c0, c1) = (FERN_BASE.lerp(FERN_TIP, t0), FERN_BASE.lerp(FERN_TIP, t1));
            // Wound so the normal points up.
            b.quad(
                a - side * w0,
                a + side * w0,
                c + side * w1,
                c - side * w1,
                [c0, c0, c1, c1],
            );
        }
    }
}

const ICO_FACES: [[usize; 3]; 20] = [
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

/// A lumpy low-poly ball (20 faces), shaded slightly per face.
fn blob(b: &mut MeshBuilder, r: &mut Lcg, centre: Vec3, radius: Vec3, color: Vec3) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let base = [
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
    ];
    let pts: Vec<Vec3> = base
        .iter()
        .map(|&(x, y, z)| centre + Vec3::new(x, y, z).normalize() * radius * r.range(0.88, 1.08))
        .collect();
    for f in ICO_FACES {
        let shade = r.range(0.85, 1.12);
        b.tri_out(pts[f[0]], pts[f[1]], pts[f[2]], centre, color * shade);
    }
}

/// A six-sided cone (or a six-sided prism when `top_radius` > 0), with a floor.
fn cone(
    b: &mut MeshBuilder,
    y0: f32,
    y1: f32,
    radius: f32,
    top_radius: f32,
    twist: f32,
    color: Vec3,
) {
    let sides = 6;
    let ring = |y: f32, rad: f32, k: usize| {
        let a = k as f32 / sides as f32 * TAU + twist;
        Vec3::new(a.cos() * rad, y, a.sin() * rad)
    };
    let inside = Vec3::new(0.0, (y0 + y1) * 0.5, 0.0);
    let floor = Vec3::new(0.0, y0, 0.0);
    for k in 0..sides {
        let (a, bb) = (ring(y0, radius, k), ring(y0, radius, k + 1));
        if top_radius > 0.0 {
            let (c, d) = (ring(y1, top_radius, k + 1), ring(y1, top_radius, k));
            b.tri_out(a, bb, c, inside, color);
            b.tri_out(a, c, d, inside, color);
        } else {
            b.tri_out(a, bb, Vec3::new(0.0, y1, 0.0), inside, color);
            b.tri_out(a, bb, floor, Vec3::new(0.0, y1, 0.0), color * 0.7);
        }
    }
}

fn bush(b: &mut MeshBuilder) {
    let mut r = Lcg::new(5);
    blob(
        b,
        &mut r,
        Vec3::new(0.0, 0.40, 0.0),
        Vec3::new(0.55, 0.45, 0.55),
        BUSH,
    );
    blob(
        b,
        &mut r,
        Vec3::new(0.32, 0.28, 0.18),
        Vec3::new(0.38, 0.34, 0.38),
        BUSH * 1.1,
    );
    blob(
        b,
        &mut r,
        Vec3::new(-0.28, 0.30, -0.22),
        Vec3::new(0.40, 0.36, 0.40),
        BUSH * 0.95,
    );
}

fn pine(b: &mut MeshBuilder) {
    cone(b, -0.1, 1.2, 0.15, 0.11, 0.0, BARK);
    cone(b, 0.8, 2.9, 1.45, 0.0, 0.0, NEEDLES);
    cone(b, 2.0, 4.2, 1.1, 0.0, PI / 6.0, NEEDLES * 1.08);
    cone(b, 3.2, 5.6, 0.75, 0.0, 0.0, NEEDLES * 1.16);
}

fn leafy_tree(b: &mut MeshBuilder) {
    let mut r = Lcg::new(7);
    cone(b, -0.1, 2.9, 0.2, 0.13, 0.0, BARK);
    blob(
        b,
        &mut r,
        Vec3::new(0.0, 3.9, 0.0),
        Vec3::splat(1.7),
        LEAVES,
    );
    blob(
        b,
        &mut r,
        Vec3::new(0.95, 3.4, 0.45),
        Vec3::splat(1.2),
        LEAVES * 1.08,
    );
    blob(
        b,
        &mut r,
        Vec3::new(-0.8, 3.5, -0.6),
        Vec3::splat(1.25),
        LEAVES * 0.94,
    );
    blob(
        b,
        &mut r,
        Vec3::new(0.1, 4.9, 0.25),
        Vec3::splat(1.15),
        LEAVES * 1.12,
    );
}

/// How thickly each kind is painted, 0 to 1 per kind.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Mix {
    pub coverage: [f32; KIND_COUNT],
}

impl Mix {
    pub fn get(&self, kind: PlantKind) -> f32 {
        self.coverage[kind.index()]
    }

    pub fn with(mut self, kind: PlantKind, amount: f32) -> Self {
        self.coverage[kind.index()] = amount.clamp(0.0, 1.0);
        self
    }

    /// Kinds with some coverage.
    pub fn kinds(&self) -> impl Iterator<Item = (PlantKind, f32)> + '_ {
        PlantKind::ALL
            .into_iter()
            .map(|k| (k, self.get(k)))
            .filter(|(_, a)| *a > 0.0)
    }

    pub fn is_empty(&self) -> bool {
        self.kinds().next().is_none()
    }
}

/// Ready-made mixes, shown first in the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixPreset {
    Meadow,
    LongGrass,
    ForestFloor,
    Bushes,
    PineForest,
    LeafyWoodland,
}

impl MixPreset {
    pub const ALL: [Self; 6] = [
        Self::Meadow,
        Self::LongGrass,
        Self::ForestFloor,
        Self::Bushes,
        Self::PineForest,
        Self::LeafyWoodland,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Meadow => "Meadow",
            Self::LongGrass => "Long grass",
            Self::ForestFloor => "Forest floor",
            Self::Bushes => "Bushes",
            Self::PineForest => "Pine forest",
            Self::LeafyWoodland => "Leafy woodland",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Meadow => "Thick short grass with some wildflowers.",
            Self::LongGrass => "Tall grass with short grass between it.",
            Self::ForestFloor => "Ferns and patchy short grass, for under trees.",
            Self::Bushes => "Scattered bushes with some short grass.",
            Self::PineForest => "Pine trees with ferns under them.",
            Self::LeafyWoodland => "Leafy trees, some bushes and short grass.",
        }
    }

    pub fn mix(self) -> Mix {
        use PlantKind::*;
        let m = Mix::default();
        match self {
            Self::Meadow => m.with(ShortGrass, 1.0).with(Wildflowers, 0.3),
            Self::LongGrass => m.with(TallGrass, 1.0).with(ShortGrass, 0.4),
            Self::ForestFloor => m.with(Fern, 0.7).with(ShortGrass, 0.45),
            Self::Bushes => m.with(Bush, 0.6).with(ShortGrass, 0.4),
            Self::PineForest => m.with(PineTree, 0.55).with(Fern, 0.3),
            Self::LeafyWoodland => m
                .with(LeafyTree, 0.5)
                .with(Bush, 0.25)
                .with(ShortGrass, 0.4),
        }
    }

    /// The preset that gives exactly this mix, if any.
    pub fn matching(mix: &Mix) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.mix() == *mix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meshes_are_low_poly_and_stand_on_the_ground() {
        for kind in PlantKind::ALL {
            let mesh = kind.mesh();
            let tris = mesh.len() / 3;
            assert!(mesh.len() % 3 == 0 && tris > 0, "{kind:?}");
            assert!(tris <= 400, "{kind:?} has {tris} triangles");
            let top = mesh.iter().map(|v| v.position[1]).fold(0.0, f32::max);
            let bottom = mesh.iter().map(|v| v.position[1]).fold(f32::MAX, f32::min);
            assert!(bottom > -0.2 && bottom < 0.5, "{kind:?} bottom {bottom}");
            assert!(top > 0.15, "{kind:?} top {top}");
            for v in &mesh {
                let n = Vec3::from(v.normal);
                assert!((n.length() - 1.0).abs() < 1e-3, "{kind:?} normal {n:?}");
                assert!((0.0..=1.0).contains(&v.bend));
            }
        }
    }

    #[test]
    fn tips_bend_and_roots_do_not() {
        for kind in PlantKind::ALL {
            let mesh = kind.mesh();
            let max_bend = mesh.iter().map(|v| v.bend).fold(0.0, f32::max);
            assert!((max_bend - 1.0).abs() < 1e-5);
            let lowest = mesh
                .iter()
                .min_by(|a, b| a.position[1].total_cmp(&b.position[1]))
                .unwrap();
            assert!(lowest.bend < 0.05, "{kind:?}");
        }
    }

    #[test]
    fn closed_shapes_face_outward() {
        // The top of a tree crown should face up.
        let mesh = PlantKind::LeafyTree.mesh();
        let top = mesh
            .iter()
            .max_by(|a, b| a.position[1].total_cmp(&b.position[1]))
            .unwrap();
        assert!(top.normal[1] > 0.0);
    }

    #[test]
    fn slots_divide_tiles() {
        for kind in PlantKind::ALL {
            let n = crate::TILE / kind.slot();
            assert_eq!(n, n.round(), "{kind:?}");
        }
    }

    #[test]
    fn presets_are_found_again() {
        for p in MixPreset::ALL {
            assert_eq!(MixPreset::matching(&p.mix()), Some(p));
            assert!(!p.mix().is_empty());
        }
        assert_eq!(MixPreset::matching(&Mix::default()), None);
    }
}
