//! Picking several rows of the In the scene list (Ctrl+click for one more,
//! Shift+click for a run of rows) and hiding things with their eye.

use super::app::{member_of, thing_of};
use super::{Click, Member};
use crate::app::EditorApp;
use crate::things::{Thing, clear_picks, set_picked};

impl EditorApp {
    /// Every row of the In the scene list that can be picked, top to bottom,
    /// as the list draws them: the Groups (what shut groups hold left out),
    /// then the models, placed objects and sounds in no group.
    pub fn list_order(&self) -> Vec<Member> {
        let ex = self.existing_things();
        let groups = self.groups();
        let mut out: Vec<Member> = groups
            .rows(&self.models.groups_view.shut, &|m| ex.has(m))
            .into_iter()
            .map(|(m, _, _)| m)
            .collect();
        let loose = |m: Member| !groups.is_grouped(m);
        out.extend(
            self.models
                .doc
                .list
                .models
                .iter()
                .map(|m| Member::Model(m.id))
                .filter(|m| loose(*m)),
        );
        out.extend(
            self.scatter
                .placements
                .iter()
                .map(|i| Member::Object(i.id))
                .filter(|m| loose(*m)),
        );
        out.extend(
            self.sound
                .doc
                .sources
                .iter()
                .map(|s| Member::Sound(s.id))
                .filter(|m| loose(*m)),
        );
        out
    }

    /// A click on a row of the list (a thing or a group), with the keys held.
    pub fn pick_row(&mut self, m: Member, how: Click) {
        match (how, m) {
            (Click::Range, _) => return self.pick_range(m),
            (Click::Only, Member::Group(g)) => self.pick_group(g, false),
            (Click::Toggle, Member::Group(g)) => self.toggle_group(g),
            (Click::Only, _) => self.pick_thing(thing_of(m), false, false),
            (Click::Toggle, _) => {
                if let Some(t) = thing_of(m) {
                    self.toggle_thing(t);
                }
            }
        }
        self.models.groups_view.anchor = Some(m);
    }

    /// Ctrl+click on a group's row: add what it holds to what is picked, or
    /// take it all out when it is all picked already.
    fn toggle_group(&mut self, g: u64) {
        let ex = self.existing_things();
        let inside = self.groups().things_in(g, &|m| ex.has(m));
        let picked: Vec<Member> = self
            .picked_things()
            .into_iter()
            .filter_map(member_of)
            .collect();
        let all = !inside.is_empty() && inside.iter().all(|m| picked.contains(m));
        if !all {
            return self.pick_group(g, true);
        }
        let label = format!(
            "Took the group {} out of what is picked",
            self.group_name(g)
        );
        self.things_pick_step(Some(&label), |doc, items| {
            for t in inside.iter().filter_map(|m| thing_of(*m)) {
                set_picked(doc, items, t, false);
                if doc.active_thing == Some(t) {
                    doc.active_thing = None;
                }
            }
            if doc.picked_group == Some(g) {
                doc.picked_group = None;
            }
        });
    }

    /// Shift+click on row `to`: just the rows from the last one clicked down
    /// (or up) to this one are picked. A group's row in the run brings what
    /// it holds. With no row clicked before, `to` is added to what is picked.
    fn pick_range(&mut self, to: Member) {
        let order = self.list_order();
        let at = |m: Member| order.iter().position(|x| *x == m);
        let anchor = self.models.groups_view.anchor;
        let (Some(a), Some(b)) = (anchor.and_then(at), at(to)) else {
            match to {
                Member::Group(g) => self.pick_group(g, true),
                _ => self.pick_thing(thing_of(to), true, false),
            }
            self.models.groups_view.anchor = Some(to);
            return;
        };
        let ex = self.existing_things();
        let mut things: Vec<Thing> = Vec::new();
        for m in &order[a.min(b)..=a.max(b)] {
            let inside = match *m {
                Member::Group(g) => self.groups().things_in(g, &|m| ex.has(m)),
                m => vec![m],
            };
            for t in inside.into_iter().filter_map(thing_of) {
                if !things.contains(&t) {
                    things.push(t);
                }
            }
        }
        // The row clicked is the one the Inspector shows.
        let active = thing_of(to).or_else(|| things.first().copied());
        self.things_pick_step(None, |doc, items| {
            clear_picks(doc, items);
            for t in &things {
                set_picked(doc, items, *t, true);
            }
            if let Some(Thing::Model(id)) = active {
                doc.active = Some(id);
            }
            doc.active_thing = active;
            if let Member::Group(g) = to {
                doc.picked_group = Some(g);
            }
        });
    }

    // ---- Hiding -------------------------------------------------------------

    /// Is `t` shown by its own eye? (Its group may still hide it.)
    pub fn own_eye_open(&self, t: Thing) -> bool {
        match t {
            Thing::Model(id) => self.models.doc.list.get(id).is_none_or(|m| m.visible),
            _ => member_of(t).is_none_or(|m| !self.groups().hidden.contains(&m)),
        }
    }

    /// Is `t` drawn in the 3D view: its own eye open and every group around
    /// it shown?
    pub fn thing_shown(&self, t: Thing) -> bool {
        self.own_eye_open(t) && member_of(t).is_none_or(|m| self.groups().shows(m))
    }

    /// The eye on a thing's row: hide or show it in the 3D view, as one
    /// History line.
    pub fn set_thing_shown(&mut self, t: Thing, shown: bool) {
        let verb = if shown { "Showed" } else { "Hid" };
        let label = format!("{verb} {}", self.thing_name(t));
        self.set_shown(&label, &[t], shown);
    }

    /// H: hide everything picked.
    pub fn hide_picked(&mut self) {
        let things: Vec<Thing> = self
            .picked_things()
            .into_iter()
            .filter(|t| member_of(*t).is_some() && self.own_eye_open(*t))
            .collect();
        if things.is_empty() {
            self.message = "Pick what to hide first. Hidden things keep their eye shut in the In the scene list.".into();
            return;
        }
        let label = format!("Hid {}", self.describe_things(&things));
        self.set_shown(&label, &things, false);
    }

    /// Alt+H: show every hidden thing and group again.
    pub fn show_everything(&mut self) {
        let groups = self.groups();
        let any = self.models.doc.list.models.iter().any(|m| !m.visible)
            || !groups.hidden.is_empty()
            || groups.groups.iter().any(|g| !g.shown);
        if !any {
            self.message = "Nothing is hidden.".into();
            return;
        }
        self.model_step("Showed everything hidden", |doc| {
            doc.groups.hidden.clear();
            for g in &mut doc.groups.groups {
                g.shown = true;
            }
            for m in &mut doc.list.models {
                m.visible = true;
            }
            Ok(())
        });
    }

    fn set_shown(&mut self, label: &str, things: &[Thing], shown: bool) {
        let things = things.to_vec();
        self.model_step(label, move |doc| {
            for t in things {
                match t {
                    Thing::Model(id) => {
                        if let Some(m) = doc.list.get_mut(id) {
                            m.visible = shown;
                        }
                    }
                    _ => {
                        if let Some(m) = member_of(t) {
                            doc.groups.set_hidden(m, !shown)?;
                        }
                    }
                }
            }
            Ok(())
        });
    }
}
