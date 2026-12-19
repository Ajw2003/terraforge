//! Modifiers: changes that are worked out fresh every time, on top of the
//! shape you edit, so they can be switched off, reordered or changed at any
//! time. "Apply" bakes one into the shape.

use std::collections::BTreeSet;

use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::mesh::{Edge, Face, Mesh};
use crate::{csg, decimate, ops, subdiv};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoolOp {
    /// Keep both shapes as one (add).
    Join,
    /// Cut the other shape out of this one (subtract).
    Cut,
    /// Keep only where the two shapes overlap.
    Overlap,
}

impl BoolOp {
    pub fn label(self) -> &'static str {
        match self {
            BoolOp::Join => "Join (add)",
            BoolOp::Cut => "Cut away (subtract)",
            BoolOp::Overlap => "Keep overlap",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum DecimateMode {
    /// Keep this share of the triangles (0.1 = a tenth).
    Collapse { ratio: f32 },
    /// Join neighbouring faces that are flatter than this angle (degrees).
    Planar { angle: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Modifier {
    /// Copy the shape to the other side of the model's centre.
    Mirror {
        x: bool,
        y: bool,
        z: bool,
        merge: bool,
        merge_distance: f32,
        clip: bool,
        flip_u: bool,
    },
    /// Repeat the shape in a row.
    Array {
        count: u32,
        relative_offset: Vec3,
        constant_offset: Vec3,
        merge: bool,
        merge_distance: f32,
    },
    /// Round or cut off edges sharper than an angle.
    Bevel {
        width: f32,
        segments: u32,
        angle_limit: f32,
    },
    /// Make the shape smoother by cutting every face into four.
    Subdivision { levels: u32, smooth: bool },
    /// Give a flat or thin surface thickness.
    Solidify {
        thickness: f32,
        offset: f32,
        even: bool,
        rim: bool,
    },
    /// Join, cut or overlap with another model.
    Boolean {
        operation: BoolOp,
        object: Option<u64>,
    },
    /// Use fewer faces.
    Decimate { mode: DecimateMode },
}

impl Modifier {
    pub fn default_mirror() -> Self {
        Modifier::Mirror {
            x: true,
            y: false,
            z: false,
            merge: true,
            merge_distance: 0.001,
            clip: true,
            flip_u: false,
        }
    }
    pub fn default_array() -> Self {
        Modifier::Array {
            count: 3,
            relative_offset: Vec3::X,
            constant_offset: Vec3::ZERO,
            merge: false,
            merge_distance: 0.001,
        }
    }
    pub fn default_bevel() -> Self {
        Modifier::Bevel {
            width: 0.05,
            segments: 1,
            angle_limit: 30.0,
        }
    }
    pub fn default_subdivision() -> Self {
        Modifier::Subdivision {
            levels: 1,
            smooth: true,
        }
    }
    pub fn default_solidify() -> Self {
        Modifier::Solidify {
            thickness: 0.05,
            offset: -1.0,
            even: true,
            rim: true,
        }
    }
    pub fn default_boolean() -> Self {
        Modifier::Boolean {
            operation: BoolOp::Cut,
            object: None,
        }
    }
    pub fn default_decimate() -> Self {
        Modifier::Decimate {
            mode: DecimateMode::Collapse { ratio: 0.5 },
        }
    }

    /// The "Add modifier" list, in the order shown.
    pub fn all_defaults() -> Vec<Modifier> {
        vec![
            Self::default_mirror(),
            Self::default_array(),
            Self::default_bevel(),
            Self::default_subdivision(),
            Self::default_solidify(),
            Self::default_boolean(),
            Self::default_decimate(),
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Modifier::Mirror { .. } => "Mirror",
            Modifier::Array { .. } => "Repeat in a row (Array)",
            Modifier::Bevel { .. } => "Round edges (Bevel)",
            Modifier::Subdivision { .. } => "Smooth by subdividing",
            Modifier::Solidify { .. } => "Add thickness (Solidify)",
            Modifier::Boolean { .. } => "Join or cut with another model (Boolean)",
            Modifier::Decimate { .. } => "Use fewer faces (Decimate)",
        }
    }

    /// One sentence for the hover card.
    pub fn help(&self) -> &'static str {
        match self {
            Modifier::Mirror { .. } => {
                "Copies the shape to the other side of the model's centre, so you only build one half."
            }
            Modifier::Array { .. } => {
                "Repeats the shape several times in a row, like planks or fence posts."
            }
            Modifier::Bevel { .. } => {
                "Cuts or rounds every edge sharper than the angle, so edges catch the light."
            }
            Modifier::Subdivision { .. } => {
                "Cuts every face into four and rounds the shape. Each level has four times the faces."
            }
            Modifier::Solidify { .. } => {
                "Gives a flat or thin surface a thickness, like a cloth sail or a leaf."
            }
            Modifier::Boolean { .. } => {
                "Joins this model with another, cuts the other out of it, or keeps only where they overlap."
            }
            Modifier::Decimate { .. } => {
                "Lowers the number of faces while keeping the overall shape."
            }
        }
    }
}

/// A modifier in a model's list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModifierSlot {
    pub modifier: Modifier,
    /// Switched off modifiers are kept but do nothing.
    pub enabled: bool,
}

impl ModifierSlot {
    pub fn new(modifier: Modifier) -> Self {
        Self {
            modifier,
            enabled: true,
        }
    }
}

/// The most faces a modifier may leave the shape with. Each Subdivision level
/// has four times the faces, so a few stacked (or applied and added again)
/// would otherwise make a shape of millions of faces that takes minutes to
/// work out. A modifier that would pass this is held back: the shape goes on
/// without it. Subdivision stops at the last level that fits, and Array at the
/// last copy that fits.
pub const FACE_LIMIT: usize = 200_000;

/// Boolean compares every face of one shape with the other, so it is held
/// back sooner: when the two shapes have more faces than this together.
pub const BOOLEAN_FACE_LIMIT: usize = 20_000;

/// The shape after every switched-on modifier, top to bottom. `this_world`
/// is the model's own place; `others` returns another model's evaluated
/// shape and place (for Boolean).
pub fn evaluate(
    base: &Mesh,
    stack: &[ModifierSlot],
    this_world: Mat4,
    others: &dyn Fn(u64) -> Option<(Mesh, Mat4)>,
) -> Mesh {
    evaluate_noting(base, stack, this_world, others).0
}

/// [`evaluate`], also saying for each modifier in the list whether it was
/// held back or cut short because the shape would have had too many faces
/// ([`FACE_LIMIT`]).
pub fn evaluate_noting(
    base: &Mesh,
    stack: &[ModifierSlot],
    this_world: Mat4,
    others: &dyn Fn(u64) -> Option<(Mesh, Mat4)>,
) -> (Mesh, Vec<bool>) {
    let mut m = base.clone();
    let mut held = vec![false; stack.len()];
    for (i, slot) in stack.iter().enumerate().filter(|(_, s)| s.enabled) {
        let (next, cut) = apply_limited(&m, &slot.modifier, this_world, others);
        m = next;
        held[i] = cut;
    }
    (m, held)
}

/// The result of one modifier.
pub fn apply_one(
    mesh: &Mesh,
    modifier: &Modifier,
    this_world: Mat4,
    others: &dyn Fn(u64) -> Option<(Mesh, Mat4)>,
) -> Mesh {
    apply_limited(mesh, modifier, this_world, others).0
}

/// The result of one modifier, and whether it was held back or cut short to
/// stay within [`FACE_LIMIT`].
pub fn apply_limited(
    mesh: &Mesh,
    modifier: &Modifier,
    this_world: Mat4,
    others: &dyn Fn(u64) -> Option<(Mesh, Mat4)>,
) -> (Mesh, bool) {
    let faces = mesh.faces.len();
    let held = || (mesh.clone(), true);
    match *modifier {
        Modifier::Mirror { x, y, z, .. }
            if faces << (x as u32 + y as u32 + z as u32) > FACE_LIMIT =>
        {
            held()
        }
        Modifier::Array { count, .. }
            if faces.saturating_mul(count.clamp(1, 1000) as usize) > FACE_LIMIT =>
        {
            let fits = (FACE_LIMIT / faces.max(1)).max(1) as u32;
            let Modifier::Array {
                relative_offset,
                constant_offset,
                merge,
                merge_distance,
                ..
            } = *modifier
            else {
                unreachable!()
            };
            let m = array(
                mesh,
                fits,
                relative_offset,
                constant_offset,
                merge,
                merge_distance,
            );
            (m, true)
        }
        Modifier::Bevel {
            width,
            segments,
            angle_limit,
        } => match bevel_by_angle_limited(mesh, width, segments, angle_limit) {
            Some(m) => (m, false),
            None => held(),
        },
        Modifier::Subdivision { levels, smooth } => {
            let mut m = mesh.clone();
            let mut cut = false;
            for _ in 0..levels.min(4) {
                // Each face of n corners becomes n four-sided faces.
                let next: usize = m.faces.iter().map(|f| f.len()).sum();
                if next > FACE_LIMIT {
                    cut = true;
                    break;
                }
                m = subdiv::subdivide(&m, smooth);
            }
            (m, cut)
        }
        Modifier::Solidify { .. } if faces * 2 > FACE_LIMIT => held(),
        Modifier::Boolean { object, .. } if faces > BOOLEAN_FACE_LIMIT && object.is_some() => {
            held()
        }
        Modifier::Boolean { operation, object } => {
            let Some((other, other_world)) = object.and_then(others) else {
                return (mesh.clone(), false);
            };
            if faces + other.faces.len() > BOOLEAN_FACE_LIMIT {
                return held();
            }
            let mut other = other;
            other.transform(this_world.inverse() * other_world);
            (csg::boolean(mesh, &other, operation), false)
        }
        _ => (apply_unlimited(mesh, modifier), false),
    }
}

/// Mirror, Array, Solidify and Decimate, once [`apply_limited`] has checked
/// the size.
fn apply_unlimited(mesh: &Mesh, modifier: &Modifier) -> Mesh {
    match *modifier {
        Modifier::Mirror {
            x,
            y,
            z,
            merge,
            merge_distance,
            clip,
            flip_u,
        } => mirror(mesh, [x, y, z], merge, merge_distance, clip, flip_u),
        Modifier::Array {
            count,
            relative_offset,
            constant_offset,
            merge,
            merge_distance,
        } => array(
            mesh,
            count,
            relative_offset,
            constant_offset,
            merge,
            merge_distance,
        ),
        Modifier::Solidify {
            thickness,
            offset,
            even,
            rim,
        } => solidify(mesh, thickness, offset, even, rim),
        Modifier::Decimate { mode } => match mode {
            DecimateMode::Collapse { ratio } => decimate::collapse(mesh, ratio),
            DecimateMode::Planar { angle } => decimate::planar(mesh, angle),
        },
        // Bevel, Subdivision and Boolean are worked out in apply_limited.
        Modifier::Bevel { .. } | Modifier::Subdivision { .. } | Modifier::Boolean { .. } => {
            mesh.clone()
        }
    }
}

/// Bake the first `count` switched-on modifiers into the model's shape and
/// take them off the list. Switched-off ones among them are dropped too.
pub fn apply_first(
    mesh: &mut Mesh,
    stack: &mut Vec<ModifierSlot>,
    count: usize,
    this_world: Mat4,
    others: &dyn Fn(u64) -> Option<(Mesh, Mat4)>,
) {
    let count = count.min(stack.len());
    let baked: Vec<ModifierSlot> = stack.drain(..count).collect();
    *mesh = evaluate(mesh, &baked, this_world, others);
}

/// Mirror across the chosen axes through the model's centre.
pub fn mirror(
    mesh: &Mesh,
    axes: [bool; 3],
    merge: bool,
    merge_distance: f32,
    clip: bool,
    flip_u: bool,
) -> Mesh {
    let mut m = mesh.clone();
    for (axis, on) in axes.into_iter().enumerate() {
        if !on {
            continue;
        }
        if clip {
            for p in &mut m.positions {
                if p[axis].abs() <= merge_distance {
                    p[axis] = 0.0;
                }
            }
        }
        let mut copy = m.clone();
        let mut s = Vec3::ONE;
        s[axis] = -1.0;
        copy.transform(Mat4::from_scale(s));
        if flip_u {
            for f in &mut copy.faces {
                for uv in &mut f.uvs {
                    uv.x = 1.0 - uv.x;
                }
            }
        }
        let n = m.positions.len() as u32;
        m.append(&copy);
        if merge {
            let mut map: Vec<u32> = (0..m.positions.len() as u32).collect();
            for i in 0..n {
                if m.positions[i as usize][axis].abs() <= merge_distance {
                    map[(i + n) as usize] = i;
                }
            }
            ops::apply_vertex_merge(&mut m, &map);
        }
    }
    m
}

/// Repeat the shape `count` times. Each copy moves by the model's size times
/// `relative_offset`, plus `constant_offset` metres.
pub fn array(
    mesh: &Mesh,
    count: u32,
    relative: Vec3,
    constant: Vec3,
    merge: bool,
    merge_distance: f32,
) -> Mesh {
    let size = mesh.bounds().map(|(lo, hi)| hi - lo).unwrap_or(Vec3::ZERO);
    let step = relative * size + constant;
    let mut out = mesh.clone();
    for k in 1..count.clamp(1, 1000) {
        let mut c = mesh.clone();
        c.transform(Mat4::from_translation(step * k as f32));
        out.append(&c);
    }
    if merge {
        ops::merge_by_distance(&mut out, None, merge_distance);
    }
    out
}

/// Bevel every edge whose faces meet at more than `angle_limit` degrees.
pub fn bevel_by_angle(mesh: &Mesh, width: f32, segments: u32, angle_limit: f32) -> Mesh {
    let ef = mesh.edge_faces();
    let edges: BTreeSet<Edge> = ef
        .keys()
        .copied()
        .filter(|e| mesh.edge_angle(*e, &ef).is_some_and(|a| a > angle_limit))
        .collect();
    let mut m = mesh.clone();
    if !edges.is_empty() {
        let _ = ops::bevel(&mut m, &edges, width, segments);
    }
    m
}

/// [`bevel_by_angle`], or `None` when the result could pass [`FACE_LIMIT`]:
/// each bevelled edge adds a strip of `segments` faces, and each corner a
/// fan.
fn bevel_by_angle_limited(
    mesh: &Mesh,
    width: f32,
    segments: u32,
    angle_limit: f32,
) -> Option<Mesh> {
    let ef = mesh.edge_faces();
    let edges: BTreeSet<Edge> = ef
        .keys()
        .copied()
        .filter(|e| mesh.edge_angle(*e, &ef).is_some_and(|a| a > angle_limit))
        .collect();
    let segs = segments.max(1) as usize;
    let estimate = mesh.faces.len() + edges.len().saturating_mul(segs * 2);
    if estimate > FACE_LIMIT {
        return None;
    }
    let mut m = mesh.clone();
    if !edges.is_empty() {
        let _ = ops::bevel(&mut m, &edges, width, segments);
    }
    Some(m)
}

/// Give the surface thickness. `offset` -1 grows inwards (behind the faces),
/// 1 outwards, 0 both ways.
pub fn solidify(mesh: &Mesh, thickness: f32, offset: f32, even: bool, rim: bool) -> Mesh {
    let normals = mesh.vertex_normals();
    let n = mesh.positions.len() as u32;
    let mut scale = vec![1.0f32; n as usize];
    if even {
        let mut sum = vec![0.0f32; n as usize];
        let mut cnt = vec![0u32; n as usize];
        for fi in 0..mesh.faces.len() as u32 {
            let fnrm = mesh.face_normal(fi);
            for &v in &mesh.faces[fi as usize].verts {
                sum[v as usize] += fnrm.dot(normals[v as usize]).max(0.2);
                cnt[v as usize] += 1;
            }
        }
        for v in 0..n as usize {
            if cnt[v] > 0 {
                scale[v] = (cnt[v] as f32 / sum[v]).min(3.0);
            }
        }
    }
    let out_k = thickness * (offset + 1.0) * 0.5;
    let in_k = thickness * (offset - 1.0) * 0.5;
    let mut m = mesh.clone();
    m.positions = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| *p + normals[i] * out_k * scale[i])
        .collect();
    m.positions.extend(
        mesh.positions
            .iter()
            .enumerate()
            .map(|(i, p)| *p + normals[i] * in_k * scale[i]),
    );
    for f in &mesh.faces {
        let mut inner = f.clone();
        for v in &mut inner.verts {
            *v += n;
        }
        inner.flip();
        m.faces.push(inner);
    }
    if rim {
        let ef = mesh.edge_faces();
        for f in &mesh.faces {
            for (i, (a, b)) in f.directed_edges().enumerate() {
                if ef[&Edge::new(a, b)].len() == 1 {
                    let mut q = Face::like(f, vec![b, a, a + n, b + n]);
                    let (ua, ub) = (f.uvs[i], f.uvs[(i + 1) % f.len()]);
                    q.uvs = vec![ub, ua, ua + Vec2::new(0.0, 0.02), ub + Vec2::new(0.0, 0.02)];
                    m.faces.push(q);
                }
            }
        }
    }
    let shift = |set: &BTreeSet<Edge>| -> Vec<Edge> {
        set.iter().map(|e| Edge(e.0 + n, e.1 + n)).collect()
    };
    let s = shift(&m.seams);
    m.seams.extend(s);
    let h = shift(&m.sharp);
    m.sharp.extend(h);
    m
}

/// Undo helper for the editor: how many faces each modifier adds, for the
/// Inspector's "faces after" line.
pub fn face_counts(
    base: &Mesh,
    stack: &[ModifierSlot],
    this_world: Mat4,
    others: &dyn Fn(u64) -> Option<(Mesh, Mat4)>,
) -> Vec<usize> {
    let mut m = base.clone();
    let mut out = Vec::new();
    for slot in stack {
        if slot.enabled {
            m = apply_one(&m, &slot.modifier, this_world, others);
        }
        out.push(m.faces.len());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{check_mesh, signed_volume};
    use crate::primitives::{cube, grid};

    fn none(_: u64) -> Option<(Mesh, Mat4)> {
        None
    }

    #[test]
    fn mirror_half_cube_joins_into_a_closed_box() {
        // A cube cut in half at x = 0, open on the cut side.
        let mut m = cube(1.0);
        m.transform(Mat4::from_translation(Vec3::new(0.5, 0.0, 0.0)));
        let left = (0..6).find(|&f| m.face_normal(f).x < -0.9).unwrap();
        m.remove_faces(&[left].into_iter().collect());
        m.cleanup();
        let out = mirror(&m, [true, false, false], true, 0.001, true, false);
        assert_eq!(out.positions.len(), 12);
        assert!(check_mesh(&out).is_empty(), "{:?}", check_mesh(&out));
        assert!((signed_volume(&out) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn array_repeats() {
        let out = array(&cube(1.0), 3, Vec3::X, Vec3::ZERO, true, 0.001);
        let (lo, hi) = out.bounds().unwrap();
        assert!((hi.x - lo.x - 3.0).abs() < 1e-5);
        // Touching sides merged: 8 + 4 + 4 points.
        assert_eq!(out.positions.len(), 16);
    }

    #[test]
    fn solidify_a_plane_makes_a_closed_slab() {
        let out = solidify(&grid(1.0, 2, 2), 0.1, -1.0, true, true);
        assert!(check_mesh(&out).is_empty(), "{:?}", check_mesh(&out));
        assert!(
            (signed_volume(&out) - 0.1).abs() < 1e-4,
            "{}",
            signed_volume(&out)
        );
    }

    #[test]
    fn stack_runs_in_order_and_skips_switched_off() {
        let base = cube(1.0);
        let mut stack = vec![
            ModifierSlot::new(Modifier::default_bevel()),
            ModifierSlot::new(Modifier::Subdivision {
                levels: 1,
                smooth: true,
            }),
        ];
        let a = evaluate(&base, &stack, Mat4::IDENTITY, &none);
        assert!(check_mesh(&a).is_empty());
        stack[0].enabled = false;
        let b = evaluate(&base, &stack, Mat4::IDENTITY, &none);
        assert_eq!(b.faces.len(), 24);
        let mut mesh = base.clone();
        apply_first(&mut mesh, &mut stack, 2, Mat4::IDENTITY, &none);
        assert!(stack.is_empty());
        assert_eq!(mesh.faces.len(), 24);
    }

    #[test]
    fn boolean_cut_uses_the_other_model_in_world_space() {
        let base = cube(2.0);
        let this_world = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0));
        // The cutter sits at the top right corner of the cube in world space.
        let other = |_: u64| Some((cube(2.0), Mat4::from_translation(Vec3::new(11.0, 1.0, 1.0))));
        let out = apply_one(
            &base,
            &Modifier::Boolean {
                operation: BoolOp::Cut,
                object: Some(1),
            },
            this_world,
            &other,
        );
        let v = signed_volume(&out);
        assert!((v - 7.0).abs() < 1e-3, "{v}");
    }

    fn slot(m: Modifier) -> ModifierSlot {
        ModifierSlot::new(m)
    }

    #[test]
    fn subdivision_stops_at_the_face_limit() {
        // A sphere of 512 faces, four levels at a time, applied three times:
        // without the limit that would be 512 * 4^12 faces.
        let mut mesh = crate::primitives::uv_sphere(1.0, 32, 16);
        let mut flagged = false;
        for _ in 0..3 {
            let stack = vec![slot(Modifier::Subdivision {
                levels: 4,
                smooth: true,
            })];
            let (m, held) = evaluate_noting(&mesh, &stack, Mat4::IDENTITY, &none);
            assert!(m.faces.len() <= FACE_LIMIT, "{} faces", m.faces.len());
            flagged |= held[0];
            mesh = m;
        }
        assert!(flagged, "the limit was never reached");
    }

    #[test]
    fn array_makes_the_copies_that_fit() {
        let mut big = grid(1.0, 100, 100); // 10,000 faces
        big.faces.truncate(10_000);
        let stack = vec![slot(Modifier::Array {
            count: 1000,
            relative_offset: Vec3::X,
            constant_offset: Vec3::ZERO,
            merge: false,
            merge_distance: 0.001,
        })];
        let (m, held) = evaluate_noting(&big, &stack, Mat4::IDENTITY, &none);
        assert_eq!(m.faces.len(), FACE_LIMIT / 10_000 * 10_000);
        assert!(held[0]);
    }

    #[test]
    fn a_huge_stack_stays_within_the_limit() {
        // The app tester's slow run: Subdivision stacked and applied, then
        // Solidify, Mirror on every axis and Bevel on top.
        let base = crate::primitives::uv_sphere(1.0, 32, 16);
        let stack = vec![
            slot(Modifier::Subdivision {
                levels: 4,
                smooth: true,
            }),
            slot(Modifier::Subdivision {
                levels: 4,
                smooth: true,
            }),
            slot(Modifier::default_solidify()),
            slot(Modifier::Mirror {
                x: true,
                y: true,
                z: true,
                merge: true,
                merge_distance: 0.001,
                clip: false,
                flip_u: false,
            }),
            slot(Modifier::Bevel {
                width: 0.02,
                segments: 4,
                angle_limit: 0.0,
            }),
        ];
        let (m, held) = evaluate_noting(&base, &stack, Mat4::IDENTITY, &none);
        assert!(m.faces.len() <= FACE_LIMIT);
        assert_eq!(held, vec![false, true, true, true, true]);
        // Switched-off modifiers are never marked.
        let mut off = stack.clone();
        off[1].enabled = false;
        let (_, held) = evaluate_noting(&base, &off, Mat4::IDENTITY, &none);
        assert!(!held[1]);
    }

    #[test]
    fn boolean_is_held_back_on_big_shapes() {
        let mut big = grid(1.0, 200, 200);
        big.faces.truncate(BOOLEAN_FACE_LIMIT + 1);
        let other = |_: u64| Some((cube(1.0), Mat4::IDENTITY));
        let stack = vec![slot(Modifier::Boolean {
            operation: BoolOp::Cut,
            object: Some(7),
        })];
        let (m, held) = evaluate_noting(&big, &stack, Mat4::IDENTITY, &other);
        assert!(held[0]);
        assert_eq!(m.faces.len(), big.faces.len());
    }
}
