//! Groups joined to the editor: making, ungrouping, moving rows, picking a
//! group, hiding it, deleting and duplicating it. Each is one History line.

use super::{Groups, Member, Target, describe};
use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::things::{Thing, set_picked};
use std::collections::BTreeSet;

/// Said when a drop or a new group would go deeper than [`super::MAX_DEPTH`].
pub const GROUP_DEPTH_NOTE: &str =
    "Groups can go 8 deep at most, so the list stays readable. Take one out a level first.";

/// The member a picked thing is, if it can be in a group.
pub fn member_of(t: Thing) -> Option<Member> {
    match t {
        Thing::Model(id) => Some(Member::Model(id)),
        Thing::Object(id) => Some(Member::Object(id)),
        Thing::Sound(id) => Some(Member::Sound(id)),
        Thing::Character | Thing::Bone(_) => None,
    }
}

/// The thing a member is (None for a group).
pub fn thing_of(m: Member) -> Option<Thing> {
    match m {
        Member::Model(id) => Some(Thing::Model(id)),
        Member::Object(id) => Some(Thing::Object(id)),
        Member::Sound(id) => Some(Thing::Sound(id)),
        Member::Group(_) => None,
    }
}

/// The ids of the things in the scene now, to tell members that still
/// exist from ones that were deleted.
#[derive(Clone, Debug, Default)]
pub struct Existing {
    models: BTreeSet<u64>,
    objects: BTreeSet<u64>,
    sounds: BTreeSet<u64>,
}

impl Existing {
    pub fn has(&self, m: Member) -> bool {
        match m {
            Member::Model(id) => self.models.contains(&id),
            Member::Object(id) => self.objects.contains(&id),
            Member::Sound(id) => self.sounds.contains(&id),
            Member::Group(_) => true,
        }
    }
}

impl EditorApp {
    pub fn existing_things(&self) -> Existing {
        Existing {
            models: self.models.doc.list.models.iter().map(|m| m.id).collect(),
            objects: self.scatter.placements.iter().map(|i| i.id).collect(),
            sounds: self.sound.doc.sources.iter().map(|s| s.id).collect(),
        }
    }

    pub fn groups(&self) -> &Groups {
        &self.models.doc.groups
    }

    /// The group whose heading the Inspector shows: the picked group, while
    /// everything in it is still picked.
    pub fn picked_group(&self) -> Option<u64> {
        let g = self.models.doc.picked_group?;
        let ex = self.existing_things();
        let inside = self.groups().things_in(g, &|m| ex.has(m));
        let picked: BTreeSet<Member> = self
            .picked_things()
            .into_iter()
            .filter_map(member_of)
            .collect();
        let all = inside.iter().all(|m| picked.contains(m));
        (self.groups().get(g).is_some() && all).then_some(g)
    }

    /// The name of a group, for History lines.
    pub fn group_name(&self, g: u64) -> String {
        self.groups()
            .get(g)
            .map_or_else(|| "the group".into(), |grp| grp.name.clone())
    }

    /// One History line that changes the groups. Members that were deleted
    /// are cleared out first.
    pub fn groups_step(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Groups, &Existing) -> Result<(), String>,
    ) {
        let ex = self.existing_things();
        self.model_step(label, |doc| {
            doc.groups.prune(&|m| ex.has(m));
            f(&mut doc.groups, &ex)
        });
    }

    /// Ctrl+G: a group around the picked models, objects and sounds (and a
    /// picked group). The new group is picked.
    pub fn group_picked(&mut self) {
        let mut members: Vec<Member> = Vec::new();
        if let Some(g) = self.picked_group() {
            members.push(Member::Group(g));
        }
        // In the order the list shows them, not the order they were picked.
        let mut things: Vec<Member> = self
            .picked_things()
            .into_iter()
            .filter_map(member_of)
            .collect();
        let order = |m: &Member| -> (u8, usize) {
            match *m {
                Member::Model(id) => (
                    0,
                    self.models
                        .doc
                        .list
                        .models
                        .iter()
                        .position(|x| x.id == id)
                        .unwrap_or(0),
                ),
                Member::Object(id) => (
                    1,
                    self.scatter
                        .placements
                        .iter()
                        .position(|x| x.id == id)
                        .unwrap_or(0),
                ),
                Member::Sound(id) => (
                    2,
                    self.sound
                        .doc
                        .sources
                        .iter()
                        .position(|x| x.id == id)
                        .unwrap_or(0),
                ),
                Member::Group(_) => (3, 0),
            }
        };
        things.sort_by_key(order);
        members.extend(things);
        if members.is_empty() {
            self.message =
                "Pick the models, objects or sounds to group first. The character and the ground can't go in a group.".into();
            return;
        }
        let names: Vec<String> = members
            .iter()
            .filter_map(|m| match *m {
                Member::Group(g) => Some(self.group_name(g)),
                m => thing_of(m).map(|t| self.thing_name(t)),
            })
            .collect();
        let name = self.groups().name_for(&names);
        let label = format!("Grouped {} as {name}", describe_members(&members));
        let mut made = None;
        self.groups_step(&label, |groups, _| {
            made = Some(groups.make(&members, &name)?);
            Ok(())
        });
        if let Some(g) = made {
            self.models.doc.picked_group = Some(g);
            self.models.committed.picked_group = Some(g);
        }
    }

    /// A new group with nothing in it, at the end of the Groups list.
    pub fn new_empty_group(&mut self) {
        let name = self.groups().name_for(&[]);
        let mut made = None;
        self.groups_step(&format!("Made the empty group {name}"), |groups, _| {
            made = Some(groups.make(&[], &name)?);
            Ok(())
        });
        if let Some(g) = made {
            self.models.groups_view.renaming = Some((g, name));
        }
    }

    /// Ctrl+Shift+G: take away the picked group's folder, or the folder
    /// around the picked thing. Nothing moves.
    pub fn ungroup_picked(&mut self) {
        let g = self.picked_group().or_else(|| {
            let t = self.active_thing()?;
            self.groups().holder(member_of(t)?)
        });
        let Some(g) = g else {
            self.message = "Pick a group first: click its row in the In the scene list.".into();
            return;
        };
        self.ungroup(g);
    }

    pub fn ungroup(&mut self, g: u64) {
        let name = self.group_name(g);
        self.groups_step(&format!("Ungrouped {name}"), |groups, _| groups.ungroup(g));
        if self.models.doc.picked_group == Some(g) {
            self.models.doc.picked_group = None;
            self.models.committed.picked_group = None;
        }
    }

    pub fn rename_group(&mut self, g: u64, name: &str) {
        let old = self.group_name(g);
        if old == name.trim() {
            return;
        }
        self.groups_step(
            &format!("Renamed group {old} to {}", name.trim()),
            |groups, _| groups.rename(g, name),
        );
    }

    pub fn set_group_shown(&mut self, g: u64, shown: bool) {
        let name = self.group_name(g);
        let verb = if shown { "Showed" } else { "Hid" };
        self.groups_step(&format!("{verb} the group {name}"), |groups, _| {
            groups.set_shown(g, shown)
        });
    }

    /// Put dragged rows somewhere else in the list.
    pub fn move_group_rows(&mut self, items: &[Member], target: Target) {
        let what = describe_members(items);
        let label = match target {
            Target::Into(g) => format!("Put {what} in {}", self.group_name(g)),
            Target::At {
                parent: Some(g), ..
            } => format!("Moved {what} in {}", self.group_name(g)),
            Target::At { parent: None, .. } if items.iter().all(|m| m.is_group()) => {
                format!("Moved {what}")
            }
            _ => format!("Took {what} out of its group"),
        };
        self.groups_step(&label, |groups, _| groups.move_to(items, target));
    }

    /// Pick everything in group `g`. With `add`, keep what is picked.
    pub fn pick_group(&mut self, g: u64, add: bool) {
        let ex = self.existing_things();
        let inside = self.groups().things_in(g, &|m| ex.has(m));
        let name = self.group_name(g);
        let label = format!("Picked the group {name}");
        self.things_pick_step(Some(&label), |doc, items| {
            if !add {
                crate::things::clear_picks(doc, items);
            } else {
                doc.picked_bone = None;
                doc.picked_ground = false;
            }
            for m in &inside {
                if let Some(t) = thing_of(*m) {
                    set_picked(doc, items, t, true);
                }
            }
            if let Some(first) = inside.first().and_then(|m| thing_of(*m)) {
                if let Thing::Model(id) = first {
                    doc.active = Some(id);
                }
                doc.active_thing = Some(first);
            }
            doc.picked_group = Some(g);
        });
        if inside.is_empty() {
            self.message = format!("{name} holds nothing yet. Drag rows onto it to put them in.");
        }
    }

    /// Shift+click in the 3D view on a thing in a group: add its group to
    /// what is picked. Again on a thing whose group is already picked: the
    /// group around that one. Returns false when the thing is in no group.
    pub fn pick_group_of(&mut self, t: Thing) -> bool {
        let Some(m) = member_of(t) else {
            return false;
        };
        let chain = self.groups().chain(m);
        let Some(&nearest) = chain.first() else {
            return false;
        };
        let current = self.picked_group();
        let g = match current.and_then(|c| chain.iter().position(|&x| x == c)) {
            Some(i) => chain.get(i + 1).copied().unwrap_or(chain[i]),
            None => nearest,
        };
        self.pick_group(g, true);
        true
    }

    /// Delete group `g` and everything in it, as one History line.
    pub fn delete_group(&mut self, g: u64) {
        if self.models.pending.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        let ex = self.existing_things();
        let inside = self.groups().things_in(g, &|m| ex.has(m));
        let name = self.group_name(g);
        let label = if inside.is_empty() {
            format!("Deleted the group {name}")
        } else {
            format!("Deleted the group {name} and {}", describe(&inside))
        };
        let before = self.models.doc.clone();
        let objects: BTreeSet<u64> = inside
            .iter()
            .filter_map(|m| match m {
                Member::Object(id) => Some(*id),
                _ => None,
            })
            .collect();
        let sounds: Vec<u64> = inside
            .iter()
            .filter_map(|m| match m {
                Member::Sound(id) => Some(*id),
                _ => None,
            })
            .collect();
        let mut snapshot = Snapshot::models(before);
        if !objects.is_empty() {
            snapshot.objects = Some(self.scatter.placements.clone());
            self.scatter
                .placements
                .retain_mut(|i| !objects.contains(&i.id));
            self.scatter.objects_dirty = true;
            self.selection
                .items
                .retain(|i| !(i.kind == tf_select::ItemKind::Object && objects.contains(&i.id)));
        }
        if !sounds.is_empty() {
            snapshot.sound = Some(Box::new(self.sound.doc.clone()));
            for id in &sounds {
                self.sound.doc.remove(*id);
            }
            self.sound.committed = self.sound.doc.clone();
        }
        let doc = &mut self.models.doc;
        for m in &inside {
            if let Member::Model(id) = m {
                doc.list.remove(*id);
                doc.picked.remove(id);
            }
            if let Member::Sound(id) = m {
                doc.picked_sounds.remove(id);
            }
        }
        if doc.active.is_some_and(|a| doc.list.get(a).is_none()) {
            doc.active = None;
            doc.editing = false;
            doc.sel = tf_model::MeshSelection::default();
        }
        doc.active_thing = None;
        doc.picked_group = None;
        doc.groups.remove_deep(g);
        self.history.push(label.clone(), snapshot);
        self.models.committed = self.models.doc.clone();
        self.models.touch();
        self.message = format!("{label}. Ctrl+Z brings it back.");
    }

    /// Duplicate the models in group `g` into a new group just after it,
    /// as one History line. The copies are picked.
    pub fn duplicate_group(&mut self, g: u64) {
        let ex = self.existing_things();
        let models: Vec<u64> = self
            .groups()
            .things_in(g, &|m| ex.has(m))
            .into_iter()
            .filter_map(|m| match m {
                Member::Model(id) => Some(id),
                _ => None,
            })
            .collect();
        if models.is_empty() {
            self.message =
                "Duplicate copies the models in a group, and this one holds none.".into();
            return;
        }
        let state = self.history.state();
        let old_ids: BTreeSet<u64> = self.models.doc.list.models.iter().map(|m| m.id).collect();
        // Duplicate copies the picked models; pick only the group's.
        let before_pick = (self.models.doc.picked.clone(), self.models.doc.active);
        self.models.doc.picked = models.iter().copied().collect();
        self.models.doc.active = models.first().copied();
        self.duplicate_models();
        if self.history.state() == state {
            (self.models.doc.picked, self.models.doc.active) = before_pick;
            return;
        }
        // Fold the new group into the same History line as the copies: its
        // "before" already holds the models and groups as they were.
        let copies: Vec<Member> = self
            .models
            .doc
            .list
            .models
            .iter()
            .filter(|m| !old_ids.contains(&m.id))
            .map(|m| Member::Model(m.id))
            .collect();
        let base = self.group_name(g);
        let groups = &mut self.models.doc.groups;
        let name = groups.unique_name(&base);
        let parent = groups.holder(Member::Group(g));
        if let Ok(new) = groups.make(&copies, &name) {
            let place = match parent {
                Some(p) => groups
                    .get(p)
                    .and_then(|grp| grp.members.iter().position(|m| *m == Member::Group(g))),
                None => groups.top.iter().position(|x| *x == g),
            };
            let _ = groups.move_to(
                &[Member::Group(new)],
                Target::At {
                    parent,
                    index: place.map_or(usize::MAX, |i| i + 1),
                },
            );
            self.models.doc.picked_group = Some(new);
        }
        let label = format!("Duplicated {base} as {name}");
        self.history.relabel_last(&label);
        self.models.committed = self.models.doc.clone();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// Keep the 3D view's hidden objects in step with the groups.
    pub fn sync_group_hiding(&mut self) {
        let hidden = self.groups().hidden_ids(|m| match m {
            Member::Object(id) => Some(id),
            _ => None,
        });
        if hidden != self.scatter.hidden_by_groups {
            self.scatter.hidden_by_groups = hidden;
            self.scatter.objects_dirty = true;
        }
    }

    /// Save: groups with members that were deleted are cleared up, so the
    /// file holds only what is there.
    pub fn groups_for_saving(&self) -> Groups {
        let ex = self.existing_things();
        let mut g = self.groups().clone();
        g.prune(&|m| ex.has(m));
        g
    }
}

/// "3 models", "Balls and 2 objects".
fn describe_members(items: &[Member]) -> String {
    let groups = items.iter().filter(|m| m.is_group()).count();
    let things: Vec<Member> = items.iter().copied().filter(|m| !m.is_group()).collect();
    match (groups, things.is_empty()) {
        (0, _) => describe(&things),
        (n, true) => crate::modeling::plural(n, "group"),
        (n, false) => format!(
            "{} and {}",
            crate::modeling::plural(n, "group"),
            describe(&things)
        ),
    }
}

/// One parent node for an export: a group's name, its world position (the
/// middle of the exported things in it) and its own parent's place in the list.
pub type ExportParent = (String, tf_core::glam::Vec3, Option<usize>);

impl Groups {
    /// Parent nodes for exporting `things` (with their world positions, in
    /// the same order): each group that holds one of them, parents before
    /// the groups inside them, and for each thing the parent it sits under.
    pub fn export_tree(
        &self,
        things: &[(Member, tf_core::glam::Vec3)],
    ) -> (Vec<ExportParent>, Vec<Option<usize>>) {
        use tf_core::glam::Vec3;
        // Every group around an exported thing, outermost first.
        let mut used: Vec<u64> = Vec::new();
        for (m, _) in things {
            for g in self.chain(*m).into_iter().rev() {
                if !used.contains(&g) {
                    used.push(g);
                }
            }
        }
        used.sort_by_key(|g| self.depth(*g));
        let index = |g: u64| used.iter().position(|x| *x == g);
        let parents: Vec<ExportParent> = used
            .iter()
            .map(|&g| {
                let inside: Vec<Vec3> = things
                    .iter()
                    .filter(|(m, _)| self.chain(*m).contains(&g))
                    .map(|(_, p)| *p)
                    .collect();
                let middle = inside.iter().copied().sum::<Vec3>() / inside.len().max(1) as f32;
                let name = self.get(g).map_or_else(String::new, |grp| grp.name.clone());
                let above = self.holder(Member::Group(g)).and_then(index);
                (name, middle, above)
            })
            .collect();
        let of_thing = things
            .iter()
            .map(|(m, _)| self.holder(*m).and_then(index))
            .collect();
        (parents, of_thing)
    }
}
