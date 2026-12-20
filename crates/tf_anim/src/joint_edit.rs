//! Changing a joint layout by hand: adding joints, branching, removing,
//! re-joining, renaming and setting sides. Works on any body type's layout,
//! so a monster can start from Two legs and grow two more necks.
//!
//! A dot is either the start of a bone or the end of a bone with nothing after
//! it (see [`Markers::handles`]). Adding after an end dot turns that dot into
//! the start of a new bone. Adding after a dot that already has a bone after it
//! makes a branch: a new bone that starts at the same dot ([`Start`]), so one
//! chest can have three necks. A branch is joined to the bone that ends at that
//! dot, so turning one neck never turns the others.

use crate::mesh::Mesh;
use crate::rig::{BodyType, MarkerId, Markers, Start, TemplateBone, TipFrom};
use crate::skeleton::Side;
use glam::Vec3;

/// A joint closer to the middle than this share of the model's width is a
/// middle joint; further out it is a left or right joint.
pub const MIDDLE_BAND: f32 = 0.02;

/// Why a joint can't be removed or re-joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// The first joint, where the skeleton starts, has more than one chain after it.
    FirstJoint,
    /// Joints branch from the start of this bone, so its end can't go alone.
    HasBranches,
    /// The joint would end up joined to itself or to a joint after it.
    Loop,
    /// Not a joint that can be picked.
    NotADot,
}

impl EditError {
    pub fn message(self) -> &'static str {
        match self {
            Self::FirstJoint => {
                "This is the first joint, where the skeleton starts. It can only be removed when one chain of joints follows it."
            }
            Self::HasBranches => {
                "Other joints branch from the start of this bone. Remove those first, or move this dot instead."
            }
            Self::Loop => "A joint can't be joined to itself or to a joint that comes after it.",
            Self::NotADot => "That joint can't be picked.",
        }
    }
}

impl Markers {
    /// Keep every branch starting at its parent's dot.
    pub fn sync_starts(&mut self) {
        for _ in 0..=self.bones.len() {
            let mut changed = false;
            for i in 0..self.bones.len() {
                let Some(p) = self.bones[i].parent else {
                    continue;
                };
                let at = match self.bones[i].start {
                    Start::Own => continue,
                    Start::ParentStart => self.heads[p],
                    Start::ParentEnd => self.tip_of(p),
                };
                if self.heads[i] != at {
                    self.heads[i] = at;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Left, middle or right, for a point `x` across a model `width` wide.
    pub fn side_at(&self, x: f32, width: f32) -> Side {
        let d = x - self.center_x;
        if d.abs() <= MIDDLE_BAND * width.max(1e-6) {
            Side::Middle
        } else if d > 0.0 {
            Side::Left
        } else {
            Side::Right
        }
    }

    /// The same dot, named the way it is now: an end dot whose bone has
    /// since grown a bone after it is the start of that bone.
    pub fn resolve(&self, id: MarkerId) -> MarkerId {
        match (id.tip, self.bones.get(id.bone).map(|b| b.tip)) {
            (true, Some(TipFrom::Child(c))) => MarkerId {
                bone: c,
                tip: false,
            },
            _ => id,
        }
    }

    /// Bones whose parent is `bone`.
    pub fn children(&self, bone: usize) -> Vec<usize> {
        (0..self.bones.len())
            .filter(|&i| self.bones[i].parent == Some(bone))
            .collect()
    }

    /// `bone` and every bone after it.
    pub fn descendants(&self, bone: usize) -> Vec<usize> {
        let mut out = vec![bone];
        let mut k = 0;
        while k < out.len() {
            out.extend(self.children(out[k]));
            k += 1;
        }
        out
    }

    fn taken(&self, name: &str, except: Option<usize>) -> bool {
        self.bones
            .iter()
            .enumerate()
            .any(|(i, b)| Some(i) != except && (b.name == name || b.label == name))
    }

    /// `want`, or `want` with a number after it if that name is taken.
    pub fn unique_name(&self, want: &str, except: Option<usize>) -> String {
        let want = want.trim();
        let want = if want.is_empty() { "Joint" } else { want };
        if !self.taken(want, except) {
            return want.to_string();
        }
        (2..)
            .map(|n| format!("{want} {n}"))
            .find(|n| !self.taken(n, except))
            .unwrap_or_default()
    }

    /// The name for a joint added after `from_bone` on `side`. Carrying a
    /// chain on (`extends`, same side) counts up: "Left neck 3" after
    /// "Left neck 2". A new branch starts at "Joint 1", "Left joint 1" and so on.
    pub fn next_name(&self, from_bone: usize, side: Side, extends: bool) -> String {
        let label = &self.bones[from_bone].label;
        let base = strip_side(label);
        let (stem, number) = split_number(base);
        let with_side = |stem: &str, n: usize| {
            let stem = if stem.is_empty() { "joint" } else { stem };
            match side {
                Side::Left => format!("Left {} {n}", lower_first(stem)),
                Side::Right => format!("Right {} {n}", lower_first(stem)),
                Side::Middle => format!("{} {n}", upper_first(stem)),
            }
        };
        let (stem, start) = match number {
            Some(n) if extends && self.bones[from_bone].side == side => (stem, n + 1),
            _ => ("joint", 1),
        };
        (start..)
            .map(|n| with_side(stem, n))
            .find(|n| !self.taken(n, None))
            .unwrap_or_default()
    }

    /// Add a joint at `pos`, joined after the dot `from`. The model is
    /// `width` wide, for telling left from right. With `mirror`, a joint off
    /// the middle gets a twin on the other side, and a middle joint stays on
    /// the middle line. Returns the new dot, which is the end of a new bone.
    pub fn add_after(&mut self, from: MarkerId, pos: Vec3, width: f32, mirror: bool) -> MarkerId {
        let from = self.resolve(from);
        let side = self.side_at(pos.x, width);
        let pos = if mirror && side == Side::Middle {
            Vec3::new(self.center_x, pos.y, pos.z)
        } else {
            pos
        };
        let twin_from = (mirror && side != Side::Middle).then(|| MarkerId {
            bone: self.mirror_bone(from.bone).unwrap_or(from.bone),
            tip: from.tip,
        });
        let name = self.next_name(from.bone, side, from.tip);
        let new = self.grow(from, pos, side, name.clone());
        if let Some(tf) = twin_from {
            let twin_name = self.unique_name(&swap_side(&name), None);
            let flipped = Vec3::new(2.0 * self.center_x - pos.x, pos.y, pos.z);
            let tf = self.resolve(tf);
            self.grow(tf, flipped, opposite(side), twin_name);
        }
        new
    }

    fn grow(&mut self, from: MarkerId, pos: Vec3, side: Side, name: String) -> MarkerId {
        let from = self.resolve(from);
        let b = from.bone;
        let n = self.bones.len();
        // Who the new bone hangs from, and where it starts.
        let (parent, start, head) = if from.tip {
            (b, Start::Own, self.tips[b])
        } else {
            match self.bones[b].parent {
                Some(p) if self.bones[p].tip == TipFrom::Child(b) => {
                    (p, Start::ParentEnd, self.heads[b])
                }
                _ => (b, Start::ParentStart, self.heads[b]),
            }
        };
        self.bones.push(TemplateBone {
            name: name.clone(),
            label: name,
            parent: Some(parent),
            side,
            tip: TipFrom::Own,
            unity: None,
            added: true,
            start,
        });
        self.heads.push(head);
        self.tips.push(pos);
        if from.tip {
            self.bones[b].tip = TipFrom::Child(n);
        }
        MarkerId { bone: n, tip: true }
    }

    /// Remove the dot `id`. The joints after it join to the one before it.
    /// With `mirror`, the matching dot on the other side goes too.
    pub fn remove(&mut self, id: MarkerId, mirror: bool) -> Result<(), EditError> {
        let id = self.resolve(id);
        let twin = mirror
            .then(|| self.mirror_bone(id.bone))
            .flatten()
            .map(|b| (self.bones[b].name.clone(), id.tip));
        self.remove_one(id)?;
        if let Some((name, tip)) = twin
            && let Some(b) = self.bones.iter().position(|x| x.name == name)
        {
            // The twin may not be removable on its own; the first one still went.
            let _ = self.remove_one(MarkerId { bone: b, tip });
        }
        Ok(())
    }

    fn remove_one(&mut self, id: MarkerId) -> Result<(), EditError> {
        let id = self.resolve(id);
        let b = id.bone;
        if b >= self.bones.len() || (!id.tip && self.bones[b].start != Start::Own) {
            return Err(EditError::NotADot);
        }
        if id.tip && self.bones[b].tip != TipFrom::Own {
            return Err(EditError::NotADot);
        }
        let Some(p) = self.bones[b].parent else {
            return self.remove_first(id);
        };
        let kids = self.children(b);
        if id.tip {
            // The end of bone b goes, and so does the bone. Its start stays as
            // the end of the bone before it.
            if !kids.is_empty() {
                return Err(EditError::HasBranches);
            }
            if self.bones[p].tip == TipFrom::Child(b) {
                self.bones[p].tip = TipFrom::Own;
                self.tips[p] = self.heads[b];
            }
        } else {
            // The start of bone b goes. The bone before it now reaches where
            // b reached, and joints after b join to the bone before it.
            let ended_here = self.bones[p].tip == TipFrom::Child(b);
            if ended_here {
                match self.bones[b].tip {
                    TipFrom::Child(c) => self.bones[p].tip = TipFrom::Child(c),
                    TipFrom::Own => {
                        self.bones[p].tip = TipFrom::Own;
                        self.tips[p] = self.tips[b];
                    }
                }
                // Branches at the removed dot now start at the dot before it.
                for s in self.children(p) {
                    if self.bones[s].start == Start::ParentEnd {
                        self.bones[s].start = Start::ParentStart;
                    }
                }
            }
            for c in kids {
                self.bones[c].parent = Some(p);
                match self.bones[c].start {
                    // At the removed dot: start at the dot before it.
                    Start::ParentStart => {}
                    // At b's end, which is now p's end when b carried on from p.
                    Start::ParentEnd if ended_here => {}
                    Start::ParentEnd => self.bones[c].start = Start::Own,
                    Start::Own => {}
                }
            }
        }
        self.remove_bone(b);
        self.sync_starts();
        Ok(())
    }

    fn remove_first(&mut self, id: MarkerId) -> Result<(), EditError> {
        let b = id.bone;
        match (id.tip, self.bones[b].tip) {
            (false, TipFrom::Child(c)) if self.children(b) == vec![c] => {
                self.bones[c].parent = None;
                self.bones[c].start = Start::Own;
                self.remove_bone(b);
                self.sync_starts();
                Ok(())
            }
            _ => Err(EditError::FirstJoint),
        }
    }

    fn remove_bone(&mut self, b: usize) {
        if !self.bones[b].added {
            self.body = BodyType::Custom;
        }
        self.bones.remove(b);
        self.heads.remove(b);
        self.tips.remove(b);
        let shift = |i: usize| if i > b { i - 1 } else { i };
        for bone in &mut self.bones {
            bone.parent = bone.parent.map(shift);
            if let TipFrom::Child(c) = bone.tip {
                bone.tip = TipFrom::Child(shift(c));
            }
        }
    }

    /// Bones that bone `bone` can be joined to: all but itself and the bones after it.
    pub fn join_choices(&self, bone: usize) -> Vec<usize> {
        let after = self.descendants(bone);
        (0..self.bones.len())
            .filter(|i| !after.contains(i))
            .collect()
    }

    /// Join bone `bone` to bone `to`, keeping where it starts.
    pub fn rejoin(&mut self, bone: usize, to: usize) -> Result<(), EditError> {
        if bone >= self.bones.len() || to >= self.bones.len() {
            return Err(EditError::NotADot);
        }
        let Some(old) = self.bones[bone].parent else {
            return Err(EditError::FirstJoint);
        };
        if self.descendants(bone).contains(&to) {
            return Err(EditError::Loop);
        }
        if old == to {
            return Ok(());
        }
        if self.bones[old].tip == TipFrom::Child(bone) {
            self.bones[old].tip = TipFrom::Own;
            self.tips[old] = self.heads[bone];
        }
        let b = &mut self.bones[bone];
        b.parent = Some(to);
        b.start = Start::Own;
        if !b.added {
            self.body = BodyType::Custom;
        }
        Ok(())
    }

    /// Give bone `bone` a new name. Returns the name it got, which has a
    /// number added if the name was taken.
    pub fn rename(&mut self, bone: usize, name: &str) -> String {
        let name = self.unique_name(name, Some(bone));
        let b = &mut self.bones[bone];
        if b.label != name {
            b.label = name.clone();
            b.name = name.clone();
            if !b.added {
                self.body = BodyType::Custom;
            }
        }
        name
    }

    /// Set which side of the body bone `bone` is on.
    pub fn set_side(&mut self, bone: usize, side: Side) {
        self.bones[bone].side = side;
    }

    /// The dot that bone `bone` is joined to and starts near, for drawing a
    /// thin line to a bone that doesn't start where another bone ends.
    pub fn joined_from(&self, bone: usize) -> Option<Vec3> {
        let b = &self.bones[bone];
        let p = b.parent?;
        if b.start != Start::Own || self.bones[p].tip == TipFrom::Child(bone) {
            return None;
        }
        let head = self.heads[bone];
        let (a, z) = (self.heads[p], self.tip_of(p));
        Some(if a.distance(head) <= z.distance(head) {
            a
        } else {
            z
        })
    }
}

/// Where a click lands inside the model: half way between where the line
/// from `origin` along `dir` goes into the mesh and where it first comes out,
/// which is the middle of a neck, leg or wing. None if it misses.
pub fn inside_point(mesh: &Mesh, origin: Vec3, dir: Vec3) -> Option<Vec3> {
    let mut hits: Vec<f32> = mesh
        .triangles()
        .filter_map(|[a, b, c]| {
            ray_triangle(
                origin,
                dir,
                mesh.positions[a],
                mesh.positions[b],
                mesh.positions[c],
            )
        })
        .collect();
    hits.sort_by(f32::total_cmp);
    hits.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    match hits.as_slice() {
        [] => None,
        [t] => Some(origin + dir * *t),
        [t0, t1, ..] => Some(origin + dir * (0.5 * (t0 + t1))),
    }
}

fn ray_triangle(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 0.0).then_some(t)
}

fn strip_side(label: &str) -> &str {
    label
        .strip_prefix("Left ")
        .or_else(|| label.strip_prefix("Right "))
        .unwrap_or(label)
}

/// "neck 2" -> ("neck", Some(2)); "Chest" -> ("Chest", None).
fn split_number(s: &str) -> (&str, Option<usize>) {
    match s.rsplit_once(' ') {
        Some((stem, n)) if n.parse::<usize>().is_ok() => (stem, n.parse().ok()),
        _ => (s, None),
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// "Left neck 3" <-> "Right neck 3".
pub fn swap_side(name: &str) -> String {
    if let Some(rest) = name.strip_prefix("Left") {
        format!("Right{rest}")
    } else if let Some(rest) = name.strip_prefix("Right") {
        format!("Left{rest}")
    } else {
        name.to_string()
    }
}

fn opposite(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
        Side::Middle => Side::Middle,
    }
}

#[cfg(test)]
mod tests;
