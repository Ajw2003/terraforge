//! Skeleton templates and automatic joint placement.
//!
//! Rigging works in two steps so the user always sees what will happen:
//! [`fit_markers`] guesses where each joint is and returns [`Markers`]
//! (the editor shows them as dots the user can drag), then
//! [`build_skeleton`] turns the markers into a [`Skeleton`].

use crate::mesh::Mesh;
use crate::skeleton::{Bone, Side, Skeleton};
use crate::transform::Transform;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// What kind of body the model has. Picks the skeleton template.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyType {
    /// People and anything that stands on two legs with two arms.
    TwoLegs,
    /// Dogs, horses, cats, lizards: four legs, a head and maybe a tail.
    FourLegs,
    /// Snakes, tails, tentacles, ropes, plants: a row of bones end to end.
    Chain,
    /// Something stiff that moves as one piece, like a box or a sword.
    OnePiece,
    /// Any creature: joints the user adds, removes and joins by hand.
    Custom,
}

impl BodyType {
    pub const ALL: [BodyType; 5] = [
        Self::TwoLegs,
        Self::FourLegs,
        Self::Chain,
        Self::OnePiece,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TwoLegs => "Two legs (person)",
            Self::FourLegs => "Four legs (animal)",
            Self::Chain => "Bendy chain (snake, tail, plant)",
            Self::OnePiece => "One piece (stiff object)",
            Self::Custom => "Custom (any creature, start from one bone)",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::TwoLegs => {
                "A person-shaped skeleton with spine, head, arms and legs. Best when the model stands up with its arms out to the sides."
            }
            Self::FourLegs => {
                "An animal skeleton with four legs, a neck and head, and a tail if the model has one. The model should face forward."
            }
            Self::Chain => {
                "A row of bones from one end of the model to the other, so it can bend and wiggle."
            }
            Self::OnePiece => "One bone, so the whole model moves and turns as one stiff piece.",
            Self::Custom => {
                "Starts with one bone in the middle. Add joints with the Add joints tool (key 4) for any shape: many heads, wings, tails or legs. Any other body type can be changed the same way after you place it."
            }
        }
    }
}

/// Where a template bone ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipFrom {
    /// At the start of this child bone.
    Child(usize),
    /// At its own end marker (for bones at the end of a limb).
    Own,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TemplateBone {
    pub name: String,
    pub label: String,
    pub parent: Option<usize>,
    pub side: Side,
    pub tip: TipFrom,
    pub unity: Option<String>,
    /// Added by the user, not part of the body type's own layout.
    #[serde(default)]
    pub added: bool,
    /// Where it starts. Branches added by hand start at a dot of their parent
    /// (three necks from the end of one chest), so their start is not a dot
    /// of its own.
    #[serde(default)]
    pub start: Start,
}

/// Where a bone starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Start {
    /// At its own dot.
    #[default]
    Own,
    /// At its parent's start.
    ParentStart,
    /// At its parent's end.
    ParentEnd,
}

/// One joint dot the user can move: the start of a bone, or the end of a bone
/// that has nothing after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MarkerId {
    pub bone: usize,
    pub tip: bool,
}

/// The skeleton plan before it is made: which bones, and where each joint is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Markers {
    pub body: BodyType,
    pub bones: Vec<TemplateBone>,
    /// Start of each bone, in model space.
    pub heads: Vec<Vec3>,
    /// End of each bone. Only used for bones with [`TipFrom::Own`].
    pub tips: Vec<Vec3>,
    /// The left-right middle of the model, for mirroring.
    pub center_x: f32,
}

impl Markers {
    /// Every dot that can be moved, with its plain name.
    pub fn handles(&self) -> Vec<(MarkerId, Vec3, String)> {
        let mut out = Vec::new();
        for (i, b) in self.bones.iter().enumerate() {
            if b.start == Start::Own {
                out.push((
                    MarkerId {
                        bone: i,
                        tip: false,
                    },
                    self.heads[i],
                    format!("{} (start)", b.label),
                ));
            }
            if b.tip == TipFrom::Own {
                out.push((
                    MarkerId { bone: i, tip: true },
                    self.tips[i],
                    format!("{} (end)", b.label),
                ));
            }
        }
        out
    }

    pub fn get(&self, id: MarkerId) -> Vec3 {
        if id.tip {
            self.tips[id.bone]
        } else {
            self.heads[id.bone]
        }
    }

    /// End point of each bone, wherever it comes from.
    pub fn tip_of(&self, bone: usize) -> Vec3 {
        match self.bones[bone].tip {
            TipFrom::Child(c) => self.heads[c],
            TipFrom::Own => self.tips[bone],
        }
    }

    /// Move one dot. With `mirror`, the matching dot on the other side moves
    /// too, and middle dots stay on the middle line.
    pub fn set(&mut self, id: MarkerId, pos: Vec3, mirror: bool) {
        let mut pos = pos;
        if mirror && self.bones[id.bone].side == Side::Middle {
            pos.x = self.center_x;
        }
        self.write(id, pos);
        if mirror && let Some(other) = self.mirror_bone(id.bone) {
            let flipped = Vec3::new(2.0 * self.center_x - pos.x, pos.y, pos.z);
            self.write(
                MarkerId {
                    bone: other,
                    tip: id.tip,
                },
                flipped,
            );
        }
    }

    fn write(&mut self, id: MarkerId, pos: Vec3) {
        if id.tip {
            self.tips[id.bone] = pos;
        } else {
            self.heads[id.bone] = pos;
        }
        self.sync_starts();
    }

    pub fn mirror_bone(&self, bone: usize) -> Option<usize> {
        let name = &self.bones[bone].name;
        let other = if let Some(rest) = name.strip_prefix("Left") {
            format!("Right{rest}")
        } else {
            format!("Left{}", name.strip_prefix("Right")?)
        };
        self.bones.iter().position(|b| b.name == other)
    }

    /// Reverse a chain so the other end becomes the root.
    pub fn swap_chain_ends(&mut self) {
        if self.body != BodyType::Chain || self.bones.is_empty() {
            return;
        }
        let mut points: Vec<Vec3> = self.heads.clone();
        points.push(self.tips[self.bones.len() - 1]);
        points.reverse();
        let n = self.bones.len();
        self.heads = points[..n].to_vec();
        self.tips = vec![Vec3::ZERO; n];
        self.tips[n - 1] = points[n];
    }
}

/// Settings for the skeleton guess.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitOptions {
    /// Bones in a chain, 2 to 32.
    pub chain_bones: usize,
}

impl Default for FitOptions {
    fn default() -> Self {
        Self { chain_bones: 8 }
    }
}

/// Guess the joints for `body` from the shape of `mesh`.
pub fn fit_markers(mesh: &Mesh, body: BodyType, options: FitOptions) -> Markers {
    let shape = Shape::new(mesh);
    match body {
        BodyType::TwoLegs => fit_two_legs(&shape),
        BodyType::FourLegs => fit_four_legs(&shape),
        BodyType::Chain => fit_chain(&shape, options.chain_bones.clamp(2, 32)),
        BodyType::OnePiece => fit_one_piece(&shape),
        BodyType::Custom => fit_custom(&shape),
    }
}

/// Turn markers into a skeleton. Bones start with no turn, so every bone's
/// axes match the model's: X left, Y up, Z forward.
pub fn build_skeleton(markers: &Markers) -> Skeleton {
    let bones = markers
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let head = markers.heads[i];
            let parent_head = b.parent.map_or(Vec3::ZERO, |p| markers.heads[p]);
            Bone {
                name: b.name.clone(),
                label: b.label.clone(),
                parent: b.parent,
                rest: Transform::from_translation(head - parent_head),
                tip: markers.tip_of(i) - head,
                side: b.side,
                deform: true,
                unity: b.unity.clone(),
            }
        })
        .collect();
    Skeleton { bones }
}

// ---------- Templates ----------

struct TemplateBuilder(Vec<TemplateBone>);

impl TemplateBuilder {
    fn add(
        &mut self,
        name: &str,
        label: &str,
        parent: Option<usize>,
        side: Side,
        unity: Option<&str>,
    ) -> usize {
        self.0.push(TemplateBone {
            name: name.into(),
            label: label.into(),
            parent,
            side,
            tip: TipFrom::Own,
            unity: unity.map(String::from),
            added: false,
            start: Start::Own,
        });
        self.0.len() - 1
    }

    /// Make `bone` end where `child` starts.
    fn link(&mut self, bone: usize, child: usize) {
        self.0[bone].tip = TipFrom::Child(child);
    }
}

fn sides() -> [(Side, &'static str, &'static str, f32); 2] {
    [
        (Side::Left, "Left", "Left", 1.0),
        (Side::Right, "Right", "Right", -1.0),
    ]
}

// ---------- Shape measuring ----------

struct Shape {
    pts: Vec<Vec3>,
    min: Vec3,
    max: Vec3,
    size: Vec3,
    center: Vec3,
}

impl Shape {
    fn new(mesh: &Mesh) -> Self {
        let (min, max) = mesh.bounds();
        let (min, max) = if min.is_finite() && max.is_finite() {
            (min, max)
        } else {
            (Vec3::ZERO, Vec3::ONE)
        };
        let size = (max - min).max(Vec3::splat(1e-4));
        Self {
            pts: mesh.surface_samples(20_000),
            min,
            max,
            size,
            center: (min + max) * 0.5,
        }
    }

    fn mean(&self, keep: impl Fn(&Vec3) -> bool) -> Option<Vec3> {
        let (sum, n) = self
            .pts
            .iter()
            .filter(|p| keep(p))
            .fold((Vec3::ZERO, 0usize), |(s, n), p| (s + *p, n + 1));
        (n > 0).then(|| sum / n as f32)
    }

    fn extreme(&self, keep: impl Fn(&Vec3) -> bool, score: impl Fn(&Vec3) -> f32) -> Option<Vec3> {
        self.pts
            .iter()
            .filter(|p| keep(p))
            .max_by(|a, b| score(a).total_cmp(&score(b)))
            .copied()
    }
}

fn fit_two_legs(s: &Shape) -> Markers {
    let mut t = TemplateBuilder(Vec::new());
    let hips = t.add("Hips", "Hips", None, Side::Middle, Some("Hips"));
    let spine = t.add(
        "Spine",
        "Lower back",
        Some(hips),
        Side::Middle,
        Some("Spine"),
    );
    let chest = t.add("Chest", "Chest", Some(spine), Side::Middle, Some("Chest"));
    let neck = t.add("Neck", "Neck", Some(chest), Side::Middle, Some("Neck"));
    let head = t.add("Head", "Head", Some(neck), Side::Middle, Some("Head"));
    t.link(hips, spine);
    t.link(spine, chest);
    t.link(chest, neck);
    t.link(neck, head);
    let mut limbs = Vec::new();
    for (side, word, unity, _) in sides() {
        let sh = t.add(
            &format!("{word}Shoulder"),
            &format!("{word} shoulder"),
            Some(chest),
            side,
            Some(&format!("{unity}Shoulder")),
        );
        let ua = t.add(
            &format!("{word}UpperArm"),
            &format!("{word} upper arm"),
            Some(sh),
            side,
            Some(&format!("{unity}UpperArm")),
        );
        let la = t.add(
            &format!("{word}LowerArm"),
            &format!("{word} forearm"),
            Some(ua),
            side,
            Some(&format!("{unity}LowerArm")),
        );
        let hand = t.add(
            &format!("{word}Hand"),
            &format!("{word} hand"),
            Some(la),
            side,
            Some(&format!("{unity}Hand")),
        );
        t.link(sh, ua);
        t.link(ua, la);
        t.link(la, hand);
        limbs.push((sh, ua, la, hand));
    }
    let mut legs = Vec::new();
    for (side, word, unity, _) in sides() {
        let ul = t.add(
            &format!("{word}UpperLeg"),
            &format!("{word} thigh"),
            Some(hips),
            side,
            Some(&format!("{unity}UpperLeg")),
        );
        let ll = t.add(
            &format!("{word}LowerLeg"),
            &format!("{word} shin"),
            Some(ul),
            side,
            Some(&format!("{unity}LowerLeg")),
        );
        let foot = t.add(
            &format!("{word}Foot"),
            &format!("{word} foot"),
            Some(ll),
            side,
            Some(&format!("{unity}Foot")),
        );
        let toes = t.add(
            &format!("{word}Toes"),
            &format!("{word} toes"),
            Some(foot),
            side,
            Some(&format!("{unity}Toes")),
        );
        t.link(ul, ll);
        t.link(ll, foot);
        t.link(foot, toes);
        legs.push((ul, ll, foot, toes));
    }

    let n = t.0.len();
    let mut heads = vec![Vec3::ZERO; n];
    let mut tips = vec![Vec3::ZERO; n];
    let h = s.size.y;
    let y0 = s.min.y;
    let cx = s.center.x;
    let at = |f: f32| y0 + f * h;

    // Crotch: the top of the gap between the legs, found by slicing upward.
    let gap = (0.025 * h).max(0.012 * s.size.x);
    let bins = 64;
    let mut crotch = None;
    let mut seen_split = false;
    for b in 0..bins {
        let lo = at(0.65 * b as f32 / bins as f32);
        let hi = at(0.65 * (b + 1) as f32 / bins as f32);
        let slice: Vec<&Vec3> = s.pts.iter().filter(|p| p.y >= lo && p.y < hi).collect();
        if slice.is_empty() {
            continue;
        }
        let middle = slice.iter().any(|p| (p.x - cx).abs() < gap);
        let left = slice.iter().any(|p| p.x > cx + gap);
        let right = slice.iter().any(|p| p.x < cx - gap);
        let split = !middle && left && right;
        if split {
            seen_split = true;
            crotch = Some(hi);
        } else if seen_split {
            break;
        } else if lo > at(0.25) {
            break; // no gap near the feet: a robe or one-piece leg shape
        }
    }
    let crotch = crotch.filter(|c| *c > at(0.25)).unwrap_or(at(0.47));

    let torso_z = |y: f32| {
        s.mean(|p| (p.y - y).abs() < 0.04 * h && (p.x - cx).abs() < 0.12 * h)
            .map_or(s.center.z, |m| m.z)
    };
    let neck_y = at(0.86);
    let hip_p = Vec3::new(cx, crotch + 0.04 * h, torso_z(crotch + 0.06 * h));
    let neck_p = Vec3::new(cx, neck_y, torso_z(neck_y));
    heads[hips] = hip_p;
    heads[spine] = hip_p.lerp(neck_p, 0.28);
    heads[chest] = hip_p.lerp(neck_p, 0.62);
    heads[neck] = neck_p;
    let head_z = torso_z(at(0.93));
    heads[head] = Vec3::new(cx, at(0.9), head_z);
    tips[head] = Vec3::new(cx, s.max.y, head_z);

    // Body width at the belly, to find where the arms start.
    let belly_y = crotch.max(at(0.45)) + 0.12 * h;
    let shoulder_y = at(0.815);
    let shoulder_z = torso_z(shoulder_y);
    for (k, (_, _, _, sign)) in sides().into_iter().enumerate() {
        let (sh, ua, la, hand) = limbs[k];
        let belly_half = s
            .extreme(
                |p| (p.y - belly_y).abs() < 0.03 * h && (p.x - cx) * sign > 0.0,
                |p| (p.x - cx) * sign,
            )
            .map_or(0.1 * h, |p| (p.x - cx).abs());
        let torso_half = (belly_half * 1.1).clamp(0.07 * h, 0.15 * h);
        let shoulder = Vec3::new(cx + sign * torso_half, shoulder_y, shoulder_z);
        heads[sh] = Vec3::new(cx + sign * 0.035 * h, shoulder_y - 0.01 * h, shoulder_z);
        heads[ua] = shoulder;
        let reach = s.extreme(
            |p| p.y > crotch + 0.1 * h && (p.x - cx) * sign > 0.0,
            |p| (p.x - cx) * sign,
        );
        match reach.filter(|p| (p.x - cx) * sign > torso_half + 0.15 * h) {
            Some(far) => {
                // Arms held out: aim the arm at the far tip of the hand.
                let hand_z = s
                    .mean(|p| p.distance(far) < 0.06 * h)
                    .map_or(far.z, |m| m.z);
                let tip = Vec3::new(far.x, far.y, hand_z);
                let along = tip - shoulder;
                let wrist =
                    tip - along.normalize_or(Vec3::X) * (0.09 * h).min(along.length() * 0.3);
                heads[hand] = wrist;
                heads[la] = shoulder.lerp(wrist, 0.5) - Vec3::Z * 0.01 * h;
                tips[hand] = tip;
            }
            None => {
                // Arms hanging down.
                heads[la] = shoulder + Vec3::new(sign * 0.02 * h, -0.18 * h, -0.01 * h);
                heads[hand] = shoulder + Vec3::new(sign * 0.03 * h, -0.34 * h, 0.0);
                tips[hand] = shoulder + Vec3::new(sign * 0.03 * h, -0.42 * h, 0.0);
            }
        }
    }

    // Legs: the middle of each leg low down, then straight up to the hip.
    let forward = {
        let ahead = s.max.z - s.center.z;
        let behind = s.center.z - s.min.z;
        let feet_ahead = s
            .extreme(|p| p.y < at(0.05), |p| p.z)
            .map_or(0.0, |p| p.z - s.center.z);
        let feet_behind = s
            .extreme(|p| p.y < at(0.05), |p| -p.z)
            .map_or(0.0, |p| s.center.z - p.z);
        if feet_ahead + ahead * 0.1 >= feet_behind + behind * 0.1 {
            1.0
        } else {
            -1.0
        }
    };
    for (k, (_, _, _, sign)) in sides().into_iter().enumerate() {
        let (ul, ll, foot, toes) = legs[k];
        let on_side = |p: &Vec3| (p.x - cx) * sign > 0.005 * h;
        let shin = s
            .mean(|p| on_side(p) && p.y > at(0.1) && p.y < at(0.25))
            .unwrap_or(Vec3::new(cx + sign * 0.06 * h, at(0.2), s.center.z));
        let ankle = s
            .mean(|p| on_side(p) && p.y > at(0.05) && p.y < at(0.11))
            .unwrap_or(shin);
        let hip = Vec3::new(shin.x, crotch + 0.02 * h, hip_p.z);
        let ankle = Vec3::new(ankle.x, at(0.045), ankle.z);
        heads[ul] = hip;
        heads[ll] = hip.lerp(ankle, 0.5) + Vec3::new(0.0, 0.01 * h, 0.012 * h * forward);
        heads[foot] = ankle;
        let toe_tip = s
            .extreme(|p| on_side(p) && p.y < at(0.05), |p| p.z * forward)
            .map_or(ankle + Vec3::Z * forward * 0.1 * h, |p| {
                Vec3::new(ankle.x, y0, p.z)
            });
        let ball = ankle.lerp(toe_tip, 0.65);
        heads[toes] = Vec3::new(ball.x, at(0.015), ball.z);
        tips[toes] = Vec3::new(toe_tip.x, at(0.01), toe_tip.z);
    }

    Markers {
        body: BodyType::TwoLegs,
        bones: t.0,
        heads,
        tips,
        center_x: cx,
    }
}

fn fit_four_legs(s: &Shape) -> Markers {
    let h = s.size.y;
    let len = s.size.z;
    let y0 = s.min.y;
    let (cx, cz) = (s.center.x, s.center.z);

    // Belly: the lowest point of the middle of the body.
    let middle = |p: &Vec3| (p.z - cz).abs() < 0.1 * len && (p.x - cx).abs() < 0.3 * s.size.x;
    let belly = s
        .extreme(middle, |p| -p.y)
        .map_or(y0 + 0.45 * h, |p| p.y)
        .clamp(y0 + 0.15 * h, y0 + 0.8 * h);
    let back = s
        .extreme(middle, |p| p.y)
        .map_or(s.max.y, |p| p.y)
        .max(belly);
    let spine_y = belly + (back - belly) * 0.55;

    // Leg centres: the four groups of points under the belly.
    let leg = |front: bool, left: bool| {
        s.mean(|p| {
            p.y < belly - 0.02 * h
                && p.y > y0 + 0.1 * h
                && (p.z > cz) == front
                && (p.x > cx) == left
        })
        .unwrap_or(Vec3::new(
            cx + if left { 0.25 } else { -0.25 } * s.size.x,
            y0,
            cz + if front { 0.3 } else { -0.3 } * len,
        ))
    };
    let front_z = (leg(true, true).z + leg(true, false).z) * 0.5;
    let back_z = (leg(false, true).z + leg(false, false).z) * 0.5;
    let body_y_at = |z: f32| {
        s.mean(|p| (p.z - z).abs() < 0.04 * len && p.y > belly)
            .map_or(spine_y, |m| m.y)
    };

    let mut t = TemplateBuilder(Vec::new());
    let hips = t.add("Hips", "Hips", None, Side::Middle, Some("Hips"));
    let spine = t.add("Spine", "Back", Some(hips), Side::Middle, Some("Spine"));
    let chest = t.add("Chest", "Chest", Some(spine), Side::Middle, Some("Chest"));
    let neck = t.add("Neck", "Neck", Some(chest), Side::Middle, Some("Neck"));
    let head = t.add("Head", "Head", Some(neck), Side::Middle, Some("Head"));
    t.link(hips, spine);
    t.link(spine, chest);
    t.link(chest, neck);
    t.link(neck, head);

    let mut heads = Vec::new();
    let mut tips = Vec::new();
    let put = |heads: &mut Vec<Vec3>, i: usize, p: Vec3| {
        if heads.len() <= i {
            heads.resize(i + 1, Vec3::ZERO);
        }
        heads[i] = p;
    };
    let hip_p = Vec3::new(cx, spine_y, back_z);
    let chest_p = Vec3::new(cx, spine_y, front_z);
    put(&mut heads, hips, hip_p);
    put(&mut heads, spine, hip_p.lerp(chest_p, 0.5));
    put(&mut heads, chest, chest_p);
    let nose = s
        .extreme(|p| p.y > belly - 0.1 * h, |p| p.z)
        .unwrap_or(Vec3::new(cx, back, s.max.z));
    let head_z = front_z + (nose.z - front_z) * 0.65;
    let neck_z = front_z + (nose.z - front_z) * 0.3;
    let head_p = Vec3::new(cx, body_y_at(head_z), head_z);
    put(&mut heads, neck, Vec3::new(cx, body_y_at(neck_z), neck_z));
    put(&mut heads, head, head_p);
    put(
        &mut tips,
        head,
        Vec3::new(cx, nose.y.max(head_p.y - 0.1 * h), nose.z),
    );

    for front in [true, false] {
        for (side, word, _, sign) in sides() {
            let end = if front { "Front" } else { "Back" };
            let parent = if front { chest } else { hips };
            let upper = t.add(
                &format!("{word}{end}UpperLeg"),
                &format!("{word} {} upper leg", end.to_lowercase()),
                Some(parent),
                side,
                None,
            );
            let lower = t.add(
                &format!("{word}{end}LowerLeg"),
                &format!("{word} {} lower leg", end.to_lowercase()),
                Some(upper),
                side,
                None,
            );
            let foot = t.add(
                &format!("{word}{end}Foot"),
                &format!("{word} {} foot", end.to_lowercase()),
                Some(lower),
                side,
                None,
            );
            t.link(upper, lower);
            t.link(lower, foot);
            let c = leg(front, sign > 0.0);
            let top = Vec3::new(c.x, belly + (spine_y - belly) * 0.3, c.z);
            let ankle = Vec3::new(c.x, y0 + 0.08 * h, c.z);
            let bend = if front { -0.02 } else { 0.02 } * h;
            put(&mut heads, upper, top);
            put(&mut heads, lower, top.lerp(ankle, 0.5) + Vec3::Z * bend);
            put(&mut heads, foot, ankle);
            put(&mut tips, foot, Vec3::new(c.x, y0, c.z + 0.05 * len));
        }
    }

    // A tail, if something sticks out behind the back legs.
    let rear = s.extreme(|p| p.y > y0 + 0.1 * h, |p| -p.z);
    let tail_start_z = back_z - 0.08 * len;
    if let Some(end) = rear.filter(|p| p.z < tail_start_z - 0.05 * len) {
        let start = Vec3::new(cx, body_y_at(tail_start_z), tail_start_z);
        let mut parent = hips;
        let count = 3;
        for k in 0..count {
            let i = t.add(
                &format!("Tail{}", k + 1),
                &format!("Tail {}", k + 1),
                Some(parent),
                Side::Middle,
                None,
            );
            if k > 0 {
                t.link(parent, i);
            }
            let f = k as f32 / count as f32;
            let z = start.z + (end.z - start.z) * f;
            let y = s
                .mean(|p| (p.z - z).abs() < 0.03 * len && (p.x - cx).abs() < 0.2 * s.size.x)
                .map_or(start.y + (end.y - start.y) * f, |m| m.y);
            put(&mut heads, i, Vec3::new(cx, y, z));
            if k == count - 1 {
                put(&mut tips, i, Vec3::new(cx, end.y, end.z));
            }
            parent = i;
        }
    }

    let n = t.0.len();
    heads.resize(n, Vec3::ZERO);
    tips.resize(n, Vec3::ZERO);
    Markers {
        body: BodyType::FourLegs,
        bones: t.0,
        heads,
        tips,
        center_x: cx,
    }
}

fn fit_chain(s: &Shape, count: usize) -> Markers {
    // Run along the longest side. Upright chains start at the bottom,
    // lying ones at the front (+Z) or left (+X), so the head leads.
    let axis = if s.size.y >= s.size.x && s.size.y >= s.size.z {
        1
    } else if s.size.z >= s.size.x {
        2
    } else {
        0
    };
    let lo = s.min[axis];
    let hi = s.max[axis];
    let start_low = axis == 1;
    let slab = (hi - lo) / count as f32 * 0.5;
    let point_at = |f: f32| {
        let along = if start_low {
            lo + (hi - lo) * f
        } else {
            hi - (hi - lo) * f
        };
        let mut p = s
            .mean(|q| (q[axis] - along).abs() < slab.max(1e-4))
            .unwrap_or(s.center);
        p[axis] = along;
        p
    };
    let mut t = TemplateBuilder(Vec::new());
    let mut heads = Vec::new();
    let mut parent = None;
    for k in 0..count {
        let i = t.add(
            &format!("Segment{}", k + 1),
            &format!("Segment {}", k + 1),
            parent,
            Side::Middle,
            None,
        );
        if let Some(p) = parent {
            t.link(p, i);
        }
        heads.push(point_at(k as f32 / count as f32));
        parent = Some(i);
    }
    let mut tips = vec![Vec3::ZERO; count];
    tips[count - 1] = point_at(1.0);
    Markers {
        body: BodyType::Chain,
        bones: t.0,
        heads,
        tips,
        center_x: s.center.x,
    }
}

fn fit_one_piece(s: &Shape) -> Markers {
    let mut t = TemplateBuilder(Vec::new());
    t.add("Root", "Whole object", None, Side::Middle, None);
    let base = Vec3::new(s.center.x, s.min.y, s.center.z);
    Markers {
        body: BodyType::OnePiece,
        bones: t.0,
        heads: vec![base],
        tips: vec![Vec3::new(s.center.x, s.max.y, s.center.z)],
        center_x: s.center.x,
    }
}

/// One bone up the middle of the model, to grow a custom layout from.
fn fit_custom(s: &Shape) -> Markers {
    let mut t = TemplateBuilder(Vec::new());
    t.add("Body", "Body", None, Side::Middle, None);
    let head = s.center;
    Markers {
        body: BodyType::Custom,
        bones: t.0,
        heads: vec![head],
        tips: vec![head + Vec3::Y * (0.25 * s.size.y)],
        center_x: s.center.x,
    }
}

/// Distance from `p` to the line piece from `a` to `b`.
pub fn distance_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-12 {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}
