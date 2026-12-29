//! Groups in Model mode's "In the scene" list: named folders that hold
//! models, placed objects, placed sounds and other groups.
//!
//! A group is only a folder. It never changes where anything is: each thing
//! keeps its own place in the world, so physics, Play, the Logic graph and
//! the Timeline see the same things as before. Clicking a group picks
//! everything in it, and the handles that already move several picked
//! things move it as one. Design: docs/design/2026-12-20-scene-groups-design.md.
//!
//! The groups live in [`crate::modeling::ModelDoc`], so every change is one
//! History line and undo brings membership back with the things. Which
//! groups are open or shut is kept beside it in [`GroupsView`], because
//! opening a folder changes nothing in the scene.
//!
//! This file holds the data and the work on it, with no UI; `list.rs` draws
//! the rows, and `app.rs` here joins them to the editor.

mod app;
#[cfg(test)]
mod clicks;
mod inspector;
mod list;
mod picking;
#[cfg(test)]
pub(crate) mod picture;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub use app::{GROUP_DEPTH_NOTE, member_of, thing_of};
pub use list::RowSpot;

/// How many groups deep groups can go, so the rows stay readable.
pub const MAX_DEPTH: usize = 8;

/// One thing a group holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Member {
    /// A Model-mode model, by id.
    Model(u64),
    /// A placed Library object, by id.
    Object(u64),
    /// A placed sound, by id.
    Sound(u64),
    /// A group inside this one, by id.
    Group(u64),
}

impl Member {
    pub fn is_group(self) -> bool {
        matches!(self, Member::Group(_))
    }
}

/// A named folder in the scene list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    /// Stays the same while the group exists; never given to another.
    pub id: u64,
    pub name: String,
    /// Hidden hides everything inside in the 3D view.
    pub shown: bool,
    /// What it holds, in list order.
    pub members: Vec<Member>,
    /// A copy of a prefab: that prefab's id (prefabs.rs).
    pub prefab: Option<u64>,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            shown: true,
            members: Vec::new(),
            prefab: None,
        }
    }
}

/// Where dragged rows land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// At the end of a group.
    Into(u64),
    /// In a group (None: the top of the Groups list) at a place in its list.
    At { parent: Option<u64>, index: usize },
    /// Out of every group.
    Loose,
}

/// Every group in the scene.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Groups {
    pub groups: Vec<Group>,
    /// Groups at the top of the list, in order. Things are never at the
    /// top: a thing in no group is listed under its kind (Models, Objects,
    /// Sounds) instead.
    pub top: Vec<u64>,
    /// Next id to hand out. Never goes back, also after undo.
    pub next_id: u64,
    /// Placed objects and sounds hidden with their own eye in the list. A
    /// model keeps its own Shown flag on the model instead.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden: BTreeSet<Member>,
}

/// Which groups are shut in the list. Saved with the scene, but not a
/// History line: opening a folder changes nothing in the scene.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupsView {
    pub shut: BTreeSet<u64>,
    /// A group's name being typed in its row, with the text so far.
    pub renaming: Option<(u64, String)>,
    /// A model's name being typed in its row (the right-click menu's Rename).
    pub renaming_model: Option<(u64, String)>,
    /// The row clicked last without Shift: where a Shift+click range starts.
    pub anchor: Option<Member>,
}

/// What a click on a row does, from the keys held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// A plain click: just this row.
    Only,
    /// Ctrl+click (Cmd on a Mac): add this row, or take it out if picked.
    Toggle,
    /// Shift+click: every row from the last one clicked to this one.
    Range,
}

impl Click {
    pub fn from_keys(m: eframe::egui::Modifiers) -> Self {
        if m.command {
            Click::Toggle
        } else if m.shift {
            Click::Range
        } else {
            Click::Only
        }
    }
}

impl Groups {
    /// No groups and nothing hidden on its own: nothing to save.
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.hidden.is_empty()
    }

    /// Any groups at all?
    pub fn has_groups(&self) -> bool {
        !self.groups.is_empty()
    }

    /// Hide or show one placed object or sound with its own eye. Models and
    /// groups have their own flags and are refused here.
    pub fn set_hidden(&mut self, m: Member, hidden: bool) -> Result<(), String> {
        if !matches!(m, Member::Object(_) | Member::Sound(_)) {
            return Err("Only placed objects and sounds are hidden this way.".into());
        }
        if hidden {
            self.hidden.insert(m);
        } else {
            self.hidden.remove(&m);
        }
        Ok(())
    }

    pub fn get(&self, id: u64) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    /// The group that holds `m` directly.
    pub fn holder(&self, m: Member) -> Option<u64> {
        self.groups
            .iter()
            .find(|g| g.members.contains(&m))
            .map(|g| g.id)
    }

    /// Is `m` in any group?
    pub fn is_grouped(&self, m: Member) -> bool {
        self.holder(m).is_some()
    }

    /// The groups around `m`, nearest first.
    pub fn chain(&self, m: Member) -> Vec<u64> {
        let mut out = Vec::new();
        let mut at = m;
        while let Some(g) = self.holder(at) {
            if out.contains(&g) {
                break; // A loop in a damaged file: stop.
            }
            out.push(g);
            at = Member::Group(g);
        }
        out
    }

    /// How deep a group sits: 1 for a group at the top.
    pub fn depth(&self, g: u64) -> usize {
        self.chain(Member::Group(g)).len() + 1
    }

    /// How many levels of groups `g` holds, itself included (1 when it
    /// holds no groups).
    pub fn height(&self, g: u64) -> usize {
        fn go(gs: &Groups, g: u64, seen: &mut Vec<u64>) -> usize {
            if seen.contains(&g) {
                return 0;
            }
            seen.push(g);
            let inner = gs
                .get(g)
                .map(|grp| {
                    grp.members
                        .iter()
                        .filter_map(|m| match m {
                            Member::Group(c) => Some(go(gs, *c, seen)),
                            _ => None,
                        })
                        .max()
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            inner + 1
        }
        go(self, g, &mut Vec::new())
    }

    /// Is `inner` the group `outer` or inside it, at any depth?
    pub fn is_within(&self, inner: u64, outer: u64) -> bool {
        inner == outer || self.chain(Member::Group(inner)).contains(&outer)
    }

    /// Every model, object and sound in `g`, groups inside included, in
    /// list order. Things that `exists` says are gone are left out.
    pub fn things_in(&self, g: u64, exists: &dyn Fn(Member) -> bool) -> Vec<Member> {
        let mut out = Vec::new();
        let mut seen = Vec::new();
        self.collect(g, exists, &mut out, &mut seen);
        out
    }

    fn collect(
        &self,
        g: u64,
        exists: &dyn Fn(Member) -> bool,
        out: &mut Vec<Member>,
        seen: &mut Vec<u64>,
    ) {
        if seen.contains(&g) {
            return;
        }
        seen.push(g);
        let Some(grp) = self.get(g) else {
            return;
        };
        for &m in &grp.members {
            match m {
                Member::Group(c) => self.collect(c, exists, out, seen),
                _ if exists(m) => out.push(m),
                _ => {}
            }
        }
    }

    /// Is `m` drawn: is it not hidden on its own, and is every group
    /// around it shown? (A model's own Shown flag is on the model.)
    pub fn shows(&self, m: Member) -> bool {
        !self.hidden.contains(&m)
            && self
                .chain(m)
                .iter()
                .all(|g| self.get(*g).is_none_or(|grp| grp.shown))
    }

    /// Things hidden on their own or in a hidden group, of one kind.
    pub fn hidden_ids(&self, kind: fn(Member) -> Option<u64>) -> BTreeSet<u64> {
        self.groups
            .iter()
            .flat_map(|g| g.members.iter().copied())
            .chain(self.hidden.iter().copied())
            .filter(|m| !self.shows(*m))
            .filter_map(kind)
            .collect()
    }

    /// Does `g` still hold anything, or was it made empty on purpose? A
    /// group whose things were all deleted is left out of the list.
    pub fn is_listed(&self, g: u64, exists: &dyn Fn(Member) -> bool) -> bool {
        let Some(grp) = self.get(g) else {
            return false;
        };
        grp.members.is_empty()
            || grp.members.iter().any(|&m| match m {
                Member::Group(c) => self.is_listed(c, exists),
                _ => exists(m),
            })
    }

    /// Take out members that no longer exist, and groups left empty by it.
    /// Groups that were already empty stay. Returns whether anything changed.
    pub fn prune(&mut self, exists: &dyn Fn(Member) -> bool) -> bool {
        let before = self.clone();
        let emptied: Vec<u64> = self
            .groups
            .iter()
            .filter(|g| !g.members.is_empty() && !self.is_listed(g.id, exists))
            .map(|g| g.id)
            .collect();
        for g in &emptied {
            self.remove_group_entry(*g);
        }
        self.hidden.retain(|m| exists(*m));
        let ids: BTreeSet<u64> = self.groups.iter().map(|g| g.id).collect();
        for g in &mut self.groups {
            g.members.retain(|&m| match m {
                Member::Group(c) => ids.contains(&c),
                _ => exists(m),
            });
        }
        self.top.retain(|g| ids.contains(g));
        // Groups that lost their place (a damaged file) go to the top.
        for g in &ids {
            if self.holder(Member::Group(*g)).is_none() && !self.top.contains(g) {
                self.top.push(*g);
            }
        }
        *self != before
    }

    /// Remove a group and every mention of it; what it held is dropped too
    /// (use [`Groups::ungroup`] to keep it).
    fn remove_group_entry(&mut self, g: u64) {
        self.groups.retain(|x| x.id != g);
        self.top.retain(|&x| x != g);
        for grp in &mut self.groups {
            grp.members.retain(|&m| m != Member::Group(g));
        }
    }

    /// A name no other group has: `base`, or `base 2`, `base 3`...
    pub fn unique_name(&self, base: &str) -> String {
        let taken = |n: &str| self.groups.iter().any(|g| g.name == n);
        if !taken(base) {
            return base.to_string();
        }
        (2..)
            .map(|i| format!("{base} {i}"))
            .find(|n| !taken(n))
            .unwrap_or_else(|| base.to_string())
    }

    /// A name for a group of things with these names: the words they all
    /// start with and "group" ("Ball (even triangles) group"), or "Group 1".
    pub fn name_for(&self, names: &[String]) -> String {
        if let Some(common) = shared_start(names) {
            return self.unique_name(&format!("{common} group"));
        }
        let taken = |n: &str| self.groups.iter().any(|g| g.name == n);
        (1..)
            .map(|i| format!("Group {i}"))
            .find(|n| !taken(n))
            .unwrap_or_else(|| "Group".into())
    }

    /// Take `m` out of wherever it is. Returns the group and place it was at.
    fn detach(&mut self, m: Member) -> Option<(Option<u64>, usize)> {
        if let Some(g) = self.holder(m) {
            let grp = self.get_mut(g)?;
            let i = grp.members.iter().position(|x| *x == m)?;
            grp.members.remove(i);
            return Some((Some(g), i));
        }
        if let Member::Group(g) = m
            && let Some(i) = self.top.iter().position(|&x| x == g)
        {
            self.top.remove(i);
            return Some((None, i));
        }
        None
    }

    /// Put `m` in `parent` (None: the top, groups only) at `index`.
    fn insert(&mut self, m: Member, parent: Option<u64>, index: usize) {
        match parent {
            Some(p) => {
                if let Some(grp) = self.get_mut(p) {
                    let i = index.min(grp.members.len());
                    grp.members.insert(i, m);
                }
            }
            None => {
                if let Member::Group(g) = m {
                    let i = index.min(self.top.len());
                    self.top.insert(i, g);
                }
            }
        }
    }

    /// Make a group named `name` around `members`, and return its id. The
    /// new group goes where the first member was when all of them were in
    /// the same group, otherwise at the top. Nothing moves in the world.
    pub fn make(&mut self, members: &[Member], name: &str) -> Result<u64, String> {
        let mut list: Vec<Member> = Vec::new();
        for &m in members {
            if !list.contains(&m) {
                list.push(m);
            }
        }
        // A picked group and things inside it: keep only the group.
        let groups: Vec<u64> = list
            .iter()
            .filter_map(|m| match m {
                Member::Group(g) => Some(*g),
                _ => None,
            })
            .collect();
        list.retain(|m| !self.chain(*m).iter().any(|outer| groups.contains(outer)));
        let holders: BTreeSet<Option<u64>> = list.iter().map(|m| self.holder(*m)).collect();
        let parent = match holders.len() {
            1 => holders.into_iter().next().flatten(),
            _ => None,
        };
        let height = list
            .iter()
            .filter_map(|m| match m {
                Member::Group(g) => Some(self.height(*g)),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let depth = parent.map_or(0, |p| self.depth(p));
        if depth + 1 + height > MAX_DEPTH {
            return Err(GROUP_DEPTH_NOTE.into());
        }
        // Where the group goes: where the earliest member in the list was.
        // Taking the members out leaves that place where it is.
        let place = match parent {
            Some(p) => self
                .get(p)
                .and_then(|g| g.members.iter().position(|x| list.contains(x))),
            None => self
                .top
                .iter()
                .position(|g| list.contains(&Member::Group(*g))),
        };
        for &m in &list {
            self.detach(m);
        }
        self.next_id += 1;
        let id = self.next_id;
        self.groups.push(Group {
            id,
            name: name.to_string(),
            shown: true,
            members: list,
            prefab: None,
        });
        self.insert(Member::Group(id), parent, place.unwrap_or(usize::MAX));
        Ok(id)
    }

    /// Take the folder away: what `g` held goes up one level, at its place.
    /// A thing in a group at the top becomes a thing in no group.
    pub fn ungroup(&mut self, g: u64) -> Result<(), String> {
        let Some(grp) = self.get(g).cloned() else {
            return Err("That group is gone.".into());
        };
        let Some((parent, index)) = self.detach(Member::Group(g)) else {
            return Err("That group is gone.".into());
        };
        self.groups.retain(|x| x.id != g);
        let mut at = index;
        for m in grp.members {
            match (parent, m) {
                (Some(p), _) => {
                    self.insert(m, Some(p), at);
                    at += 1;
                }
                (None, Member::Group(_)) => {
                    self.insert(m, None, at);
                    at += 1;
                }
                // A thing at the top is a thing in no group.
                (None, _) => {}
            }
        }
        Ok(())
    }

    /// Move rows to a new place. Things keep their place in the world.
    pub fn move_to(&mut self, items: &[Member], target: Target) -> Result<(), String> {
        let mut items: Vec<Member> = items
            .iter()
            .copied()
            .filter(|m| !m.is_group() || self.get(group_id(*m)).is_some())
            .collect();
        items.dedup();
        if items.is_empty() {
            return Err("Nothing to move.".into());
        }
        let (parent, mut index) = match target {
            Target::Into(g) => (Some(g), usize::MAX),
            Target::At { parent, index } => (parent, index),
            Target::Loose => (None, usize::MAX),
        };
        if let Some(p) = parent {
            if self.get(p).is_none() {
                return Err("That group is gone.".into());
            }
            for m in &items {
                if let Member::Group(g) = m
                    && self.is_within(p, *g)
                {
                    return Err("A group can't go inside itself.".into());
                }
            }
            let depth = self.depth(p);
            let height = items
                .iter()
                .filter_map(|m| match m {
                    Member::Group(g) => Some(self.height(*g)),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            if depth + height > MAX_DEPTH {
                return Err(GROUP_DEPTH_NOTE.into());
            }
        }
        // A row taken out from before the drop place moves it up by one.
        for &m in &items {
            if let Some((from_parent, i)) = self.detach(m)
                && from_parent == parent
                && i < index
                && index != usize::MAX
            {
                index -= 1;
            }
        }
        for m in items {
            match (parent, m) {
                (None, Member::Group(_)) => {
                    self.insert(m, None, index);
                    if index != usize::MAX {
                        index += 1;
                    }
                }
                // A thing dropped at the top, or taken out: in no group.
                (None, _) => {}
                (Some(p), _) => {
                    self.insert(m, Some(p), index);
                    if index != usize::MAX {
                        index += 1;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn rename(&mut self, g: u64, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A group needs a name.".into());
        }
        let grp = self.get_mut(g).ok_or("That group is gone.")?;
        grp.name = name.to_string();
        Ok(())
    }

    /// Show or hide a group (what is inside keeps its own Shown).
    pub fn set_shown(&mut self, g: u64, shown: bool) -> Result<(), String> {
        let grp = self.get_mut(g).ok_or("That group is gone.")?;
        grp.shown = shown;
        Ok(())
    }

    /// Remove a group and every group inside it. The things they held are
    /// deleted by the caller.
    pub fn remove_deep(&mut self, g: u64) {
        let inner: Vec<u64> = self
            .groups
            .iter()
            .map(|x| x.id)
            .filter(|&x| self.is_within(x, g))
            .collect();
        for x in inner {
            self.remove_group_entry(x);
        }
    }

    /// The order rows show in: each group at the top, then what it holds,
    /// with how deep each row is (0 for a top group). Shut groups' rows are
    /// left out. Things `exists` calls gone, and groups emptied by
    /// deleting, are left out too.
    pub fn rows(
        &self,
        shut: &BTreeSet<u64>,
        exists: &dyn Fn(Member) -> bool,
    ) -> Vec<(Member, usize, Option<u64>)> {
        let mut out = Vec::new();
        let mut seen = Vec::new();
        for &g in &self.top {
            self.rows_of(g, 0, None, shut, exists, &mut out, &mut seen);
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn rows_of(
        &self,
        g: u64,
        depth: usize,
        parent: Option<u64>,
        shut: &BTreeSet<u64>,
        exists: &dyn Fn(Member) -> bool,
        out: &mut Vec<(Member, usize, Option<u64>)>,
        seen: &mut Vec<u64>,
    ) {
        if seen.contains(&g) || !self.is_listed(g, exists) {
            return;
        }
        seen.push(g);
        out.push((Member::Group(g), depth, parent));
        if shut.contains(&g) {
            return;
        }
        let Some(grp) = self.get(g) else {
            return;
        };
        for &m in &grp.members {
            match m {
                Member::Group(c) => self.rows_of(c, depth + 1, Some(g), shut, exists, out, seen),
                _ if exists(m) => out.push((m, depth + 1, Some(g))),
                _ => {}
            }
        }
    }
}

fn group_id(m: Member) -> u64 {
    match m {
        Member::Group(g) => g,
        _ => 0,
    }
}

/// The whole words every name starts with, without a trailing number:
/// "Ball (even triangles) 3" and "Ball (even triangles) 4" share
/// "Ball (even triangles)". None when fewer than two names or no shared word.
pub fn shared_start(names: &[String]) -> Option<String> {
    if names.len() < 2 {
        return None;
    }
    let words: Vec<Vec<&str>> = names
        .iter()
        .map(|n| n.split_whitespace().collect())
        .collect();
    let mut shared: Vec<&str> = Vec::new();
    for (i, w) in words[0].iter().enumerate() {
        if words.iter().all(|ws| ws.get(i) == Some(w)) {
            shared.push(w);
        } else {
            break;
        }
    }
    while shared
        .last()
        .is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()))
    {
        shared.pop();
    }
    (!shared.is_empty()).then(|| shared.join(" "))
}

/// "14 models", "4 objects and 2 sounds", "empty".
pub fn describe(members: &[Member]) -> String {
    let count = |f: fn(&Member) -> bool| members.iter().filter(|m| f(m)).count();
    let mut parts = Vec::new();
    let models = count(|m| matches!(m, Member::Model(_)));
    let objects = count(|m| matches!(m, Member::Object(_)));
    let sounds = count(|m| matches!(m, Member::Sound(_)));
    if models > 0 {
        parts.push(crate::modeling::plural(models, "model"));
    }
    if objects > 0 {
        parts.push(crate::modeling::plural(objects, "object"));
    }
    if sounds > 0 {
        parts.push(crate::modeling::plural(sounds, "sound"));
    }
    match parts.split_last() {
        None => "empty".into(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// What is typed in Scene mode's "Search the scene" box. Kept in egui's
/// memory: it changes nothing in the scene.
pub fn scene_search(ctx: &eframe::egui::Context) -> String {
    ctx.data(|d| d.get_temp::<String>(search_id()))
        .unwrap_or_default()
}

/// Set what Scene mode's search box holds.
pub fn set_scene_search(ctx: &eframe::egui::Context, text: &str) {
    ctx.data_mut(|d| d.insert_temp(search_id(), text.to_owned()));
}

fn search_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("scene_search")
}
