//! Linked copies (slice 5 of docs/design/2026-12-28-player-hierarchy-prefabs-design.md):
//! a copy of a prefab follows it until something in the copy is changed
//! here. A changed copy gets an orange dot, and three ways back: Apply (the
//! prefab takes the copy's change, and so does every copy that still
//! followed it), Revert (the copy is the prefab again) and Unlink (the copy
//! is a plain group). Where a copy stands is always its own.
//!
//! Prefabs also go out and come in as `.tfprefab` files: Export on a tile,
//! Import in the drawer, or a file dropped on the window.

use crate::app::EditorApp;
use crate::help::Note;
use crate::history::Snapshot;
use crate::prefabs::{Part, Prefab, snapshot_for_place};
use crate::project::SceneFile;
use crate::scene_groups::{Member, Target};
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tf_core::glam::Vec3;

/// How a copy stands next to its prefab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// The same as the prefab: it takes the prefab's changes.
    Follows,
    /// Changed here: it keeps its change until Apply, Revert or Unlink.
    Changed,
    /// Its prefab isn't in the drawer.
    Gone,
}

/// Each copy's Link, worked out again only when the scene or a prefab changes.
#[derive(Default)]
pub struct LinkCache {
    key: (u64, u64, u64),
    links: BTreeMap<u64, Link>,
}

/// To the millimetre, so the rounding from moving a copy isn't a change.
fn mm(v: Vec3) -> Vec3 {
    (v * 1000.0).round() / 1000.0
}

impl Prefab {
    /// What every copy of this prefab shares: not its name, ids, which
    /// computer's sound file names, or what the view hides.
    // shortcut: the middle's height is the lowest part's, so a copy whose lowest part is a Library object reads as changed when moved onto higher ground; compare models from their own lowest point if that matters.
    pub fn shape(&self) -> Prefab {
        let mut p = self.clone();
        p.id = 0;
        p.name.clear();
        p.folder.clear();
        for part in &mut p.parts {
            match part {
                Part::Model(m) => {
                    m.model.id = 0;
                    m.model.name.clear();
                    m.model.visible = true;
                    m.model.transform.translation = mm(m.model.transform.translation);
                }
                // An object's height follows the ground under it.
                Part::Object(o) => o.offset = mm(o.offset * Vec3::new(1.0, 0.0, 1.0)),
                Part::Sound(s) => {
                    s.source.id = 0;
                    s.source.sound.clear();
                    s.source.position = mm(s.source.position);
                }
            }
        }
        p
    }
}

impl EditorApp {
    /// How copy `g` stands next to its prefab; None when it's no copy.
    pub fn copy_link(&self, g: u64) -> Option<Link> {
        let id = self.groups().get(g)?.prefab?;
        let key = (
            self.history.state(),
            self.models.generation,
            self.prefabs.revision,
        );
        {
            let mut c = self.prefabs.links.borrow_mut();
            if c.key != key {
                c.links.clear();
                c.key = key;
            }
            if let Some(l) = c.links.get(&g) {
                return Some(*l);
            }
        }
        let link = match self.prefabs.get(id) {
            None => Link::Gone,
            Some(p) => match self.prefab_from_scene(Some(g)) {
                Ok(here) if here.shape() == p.shape() => Link::Follows,
                _ => Link::Changed,
            },
        };
        self.prefabs.links.borrow_mut().links.insert(g, link);
        Some(link)
    }

    /// Take copy `g` and all it holds out of the scene, with no History
    /// line. Returns where its row was and its name, for the copy that
    /// takes its place.
    fn clear_copy(&mut self, g: u64) -> (Target, String) {
        let ex = self.existing_things();
        let inside = self.groups().things_in(g, &|m| ex.has(m));
        let groups = self.groups();
        let parent = groups.holder(Member::Group(g));
        let index = match parent {
            Some(p) => groups
                .get(p)
                .and_then(|x| x.members.iter().position(|m| *m == Member::Group(g))),
            None => groups.top.iter().position(|x| *x == g),
        }
        .unwrap_or(usize::MAX);
        let name = self.group_name(g);
        let objects: BTreeSet<u64> = inside
            .iter()
            .filter_map(|m| match m {
                Member::Object(id) => Some(*id),
                _ => None,
            })
            .collect();
        if !objects.is_empty() {
            self.scatter
                .placements
                .retain_mut(|i| !objects.contains(&i.id));
            self.scatter.objects_dirty = true;
            self.selection
                .items
                .retain(|i| !(i.kind == tf_select::ItemKind::Object && objects.contains(&i.id)));
        }
        let doc = &mut self.models.doc;
        for m in &inside {
            match m {
                Member::Model(id) => {
                    doc.list.remove(*id);
                    doc.picked.remove(id);
                }
                Member::Sound(id) => {
                    self.sound.doc.remove(*id);
                    doc.picked_sounds.remove(id);
                }
                _ => {}
            }
        }
        if doc.active.is_some_and(|a| doc.list.get(a).is_none()) {
            doc.active = None;
            doc.editing = false;
            doc.sel = tf_model::MeshSelection::default();
        }
        doc.active_thing = None;
        doc.groups.remove_deep(g);
        (Target::At { parent, index }, name)
    }

    /// Put copy `g` back as its prefab, where it stands, with no History
    /// line. Returns the new copy's group.
    fn renew_copy(&mut self, g: u64, id: u64) -> Option<u64> {
        let at = self.prefab_and_middle(Some(g)).ok()?.1;
        let (place, name) = self.clear_copy(g);
        let (copy, _) = self.put_prefab(id, at)?;
        let copy = copy?;
        let groups = &mut self.models.doc.groups;
        let _ = groups.move_to(&[Member::Group(copy)], place);
        let _ = groups.rename(copy, &name);
        self.models.committed = self.models.doc.clone();
        self.sound.committed = self.sound.doc.clone();
        Some(copy)
    }

    /// Make copy `g` its prefab again, as one History line.
    pub fn revert_copy(&mut self, g: u64) {
        let Some(id) = self.groups().get(g).and_then(|x| x.prefab) else {
            return;
        };
        let Some(prefab) = self.prefabs.get(id).map(|p| p.name.clone()) else {
            self.message = "Its prefab isn't in the Prefabs tab any more.".into();
            return;
        };
        self.flush_logic_edits();
        self.flush_model_edits();
        let before = snapshot_for_place(self);
        let name = self.group_name(g);
        let copy = self.renew_copy(g, id);
        self.models.doc.picked_group = copy;
        self.models.touch();
        let label = format!("Reverted {name} to the prefab {prefab}");
        self.history.push(label.clone(), before);
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// The prefab takes copy `g`'s changes, and so does every other copy
    /// that still followed it. The scene's part is one History line.
    // shortcut: Ctrl+Z puts the scene back but not the prefab file; keep the old file in prefabs/deleted if people need that undone.
    pub fn apply_copy(&mut self, g: u64) {
        let Some(id) = self.groups().get(g).and_then(|x| x.prefab) else {
            return;
        };
        let Some(old) = self.prefabs.get(id).cloned() else {
            self.message = "Its prefab isn't in the Prefabs tab any more.".into();
            return;
        };
        self.flush_logic_edits();
        self.flush_model_edits();
        let mut new = match self.prefab_from_scene(Some(g)) {
            Ok(p) => p,
            Err(why) => {
                self.message = why;
                return;
            }
        };
        (new.id, new.name, new.folder) = (old.id, old.name.clone(), old.folder.clone());
        // Copies that followed the old prefab follow the new one.
        let followers: Vec<u64> = self
            .copies_of(id)
            .into_iter()
            .filter(|&c| c != g && self.copy_link(c) == Some(Link::Follows))
            .collect();
        let before = snapshot_for_place(self);
        if let Err(e) = self.prefabs.keep(new) {
            self.message = format!("Couldn't save the prefab: {e}.");
            return;
        }
        for c in &followers {
            self.renew_copy(*c, id);
        }
        self.models.touch();
        let label = format!("Applied {} to the prefab {}", self.group_name(g), old.name);
        self.history.push(label.clone(), before);
        self.message = match followers.len() {
            0 => format!("{label}."),
            n => format!(
                "{label} and {}.",
                crate::modeling::plural(n, "other copy that followed it")
            ),
        };
    }

    /// Copy `g` becomes a plain group that no longer follows its prefab.
    pub fn unlink_copy(&mut self, g: u64) {
        let before = self.models.doc.clone();
        let name = self.group_name(g);
        let Some(grp) = self.models.doc.groups.get_mut(g) else {
            return;
        };
        grp.prefab = None;
        self.models.committed = self.models.doc.clone();
        self.models.touch();
        let label = format!("Unlinked {name} from its prefab");
        self.history.push(label.clone(), Snapshot::models(before));
        self.message = format!("{label}. Ctrl+Z links it again.");
    }

    /// What copy `g` can do with its prefab: where it stands, then Apply,
    /// Revert and Unlink (the Inspector and the row's right-click menu).
    pub fn copy_buttons(&mut self, ui: &mut egui::Ui, g: u64) {
        let link = self.copy_link(g);
        ui.label(match link {
            Some(Link::Follows) => "Follows its prefab.",
            Some(Link::Changed) => "Changed here.",
            _ => "Its prefab is gone.",
        });
        let changed = link == Some(Link::Changed);
        if ui
            .add_enabled(changed, egui::Button::new("Apply to the prefab")).disabled_note("This copy matches its prefab, so there is nothing to apply.")
            .note("Apply to the prefab\nThe prefab takes this copy's changes, and so does every copy that still follows it. Copies changed on their own keep their change.")
            .clicked()
        {
            self.apply_copy(g);
            ui.close();
        }
        if ui
            .add_enabled(changed, egui::Button::new("Revert to the prefab")).disabled_note("This copy matches its prefab, so there is nothing to revert.")
            .note("Revert to the prefab\nThrows away this copy's changes. It stays where it stands. Ctrl+Z undoes it.")
            .clicked()
        {
            self.revert_copy(g);
            ui.close();
        }
        if ui
            .button("Unlink from the prefab")
            .note(
                "Unlink from the prefab\nMakes it a plain group that no longer follows the prefab.",
            )
            .clicked()
        {
            self.unlink_copy(g);
            ui.close();
        }
    }

    /// Write prefab `id` to `path`, to take to another computer.
    pub fn export_prefab(&mut self, id: u64, path: &Path) {
        let Some(p) = self.prefabs.get(id) else {
            return;
        };
        self.message = match p.to_file().and_then(|f| f.write(path)) {
            Ok(()) => format!("Exported {} to {}.", p.name, path.display()),
            Err(e) => format!("Couldn't export {}: {e}.", p.name),
        };
    }

    /// Bring a `.tfprefab` file into the drawer. A prefab already there
    /// (by its id) is updated; another with the same name gets a new name.
    pub fn import_prefab(&mut self, path: &Path) {
        let read = SceneFile::read(path).and_then(|f| Prefab::from_file(&f));
        let mut p = match read {
            Ok(p) => p,
            Err(e) => {
                self.message = format!("Couldn't read {}: {e}.", path.display());
                return;
            }
        };
        let had = self.prefabs.get(p.id).is_some();
        if !had {
            p.name = self.prefabs.free_name(&p.name);
        }
        let name = p.name.clone();
        self.message = match self.prefabs.keep(p) {
            Ok(_) if had => format!("Updated the prefab {name} from {}.", path.display()),
            Ok(_) => format!("Added the prefab {name} to the Prefabs tab."),
            Err(e) => format!("Couldn't add {name}: {e}."),
        };
        self.prefabs.open = true;
    }

    /// `.tfprefab` files dropped onto the window go into the drawer.
    pub fn handle_dropped_prefabs(&mut self, ctx: &egui::Context) {
        let paths: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("tfprefab"))
                })
                .collect()
        });
        for p in paths {
            self.import_prefab(&p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{LayoutState, Mode};
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use tf_model::Primitive;

    fn editor() -> (EditorApp, std::path::PathBuf) {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "tf_links_{}_{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut a = EditorApp::start(
            d.clone(),
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        );
        a.set_mode(Mode::Model);
        a.terrain = tf_terrain::Heightmap::flat(129, 129, 1.0);
        a.paint = tf_terrain::PaintLayers::for_heightmap(&a.terrain);
        a.prefabs = crate::prefabs::PrefabsState::load(d.join("prefabs"));
        (a, d)
    }

    /// A prefab of one cube in a group, and two copies of it.
    fn two_copies() -> (EditorApp, std::path::PathBuf, u64, u64, u64) {
        let (mut a, d) = editor();
        a.add_shape("Lamp", Primitive::presets()[0].1);
        let m = a.models.doc.active.unwrap();
        a.models.doc.list.get_mut(m).unwrap().transform.translation = Vec3::new(10.0, 1.0, 10.0);
        let g = a
            .models
            .doc
            .groups
            .make(&[Member::Model(m)], "Lamp")
            .unwrap();
        a.save_as_prefab(Some(g));
        let id = a.prefabs.list[0].id;
        let c = a.place_prefab(id, Vec3::new(40.0, 1.0, 40.0)).unwrap();
        (a, d, id, g, c)
    }

    fn cube_in(a: &EditorApp, g: u64) -> u64 {
        match a.groups().get(g).unwrap().members[0] {
            Member::Model(m) => m,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_copy_follows_until_it_is_changed_and_moving_it_is_no_change() {
        let (mut a, d, _, g, c) = two_copies();
        assert_eq!(a.copy_link(g), Some(Link::Follows));
        assert_eq!(a.copy_link(c), Some(Link::Follows));
        // Moving the whole copy is where it stands, not a change.
        let m = cube_in(&a, c);
        a.models.doc.list.get_mut(m).unwrap().transform.translation += Vec3::new(3.3, 0.0, -7.1);
        a.models.touch();
        assert_eq!(a.copy_link(c), Some(Link::Follows));
        // Resizing it is.
        a.models.doc.list.get_mut(m).unwrap().transform.scale = Vec3::splat(2.0);
        a.models.touch();
        assert_eq!(a.copy_link(c), Some(Link::Changed));
        assert_eq!(a.copy_link(g), Some(Link::Follows));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn apply_updates_the_prefab_and_the_copies_that_followed_it_then_undo() {
        let (mut a, d, id, g, c) = two_copies();
        let third = a.place_prefab(id, Vec3::new(70.0, 1.0, 20.0)).unwrap();
        // The third copy is changed on its own, so it keeps its change.
        let t = cube_in(&a, third);
        a.models.doc.list.get_mut(t).unwrap().transform.scale = Vec3::splat(0.5);
        a.models.touch();
        let m = cube_in(&a, g);
        a.models.doc.list.get_mut(m).unwrap().transform.scale = Vec3::splat(3.0);
        a.models.touch();
        a.apply_copy(g);
        assert_eq!(a.copy_link(g), Some(Link::Follows), "{}", a.message);
        let copies = a.copies_of(id);
        assert_eq!(copies.len(), 3);
        let followed: Vec<f32> = copies
            .iter()
            .map(|x| {
                a.models
                    .doc
                    .list
                    .get(cube_in(&a, *x))
                    .unwrap()
                    .transform
                    .scale
                    .x
            })
            .collect();
        assert!(followed.contains(&0.5), "the changed copy keeps its change");
        assert_eq!(followed.iter().filter(|s| **s == 3.0).count(), 2);
        let own = a.models.doc.list.get(cube_in(&a, g)).unwrap();
        assert_eq!(own.transform.scale.x, 3.0);
        // The renewed copy stands where the old one stood.
        let renewed = copies
            .iter()
            .copied()
            .find(|x| *x != g && *x != third)
            .unwrap();
        let at = a
            .models
            .doc
            .list
            .get(cube_in(&a, renewed))
            .unwrap()
            .transform
            .translation;
        assert!(
            (at.x - 40.0).abs() < 0.01 && (at.z - 40.0).abs() < 0.01,
            "{at}"
        );
        // The prefab file has the change.
        let back = crate::prefabs::PrefabsState::load(a.prefabs.dir.clone());
        match &back.get(id).unwrap().parts[0] {
            Part::Model(m) => assert_eq!(m.model.transform.scale.x, 3.0),
            p => panic!("{p:?}"),
        }
        a.undo();
        assert!(a.copies_of(id).contains(&c));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn revert_puts_the_prefab_back_where_the_copy_stands_and_unlink_lets_go() {
        let (mut a, d, id, _, c) = two_copies();
        let m = cube_in(&a, c);
        a.models.doc.list.get_mut(m).unwrap().transform.scale = Vec3::splat(5.0);
        a.models.touch();
        a.rename_group(c, "Hall lamp");
        let models = a.models.doc.list.models.len();
        a.revert_copy(c);
        let now = a.copies_of(id);
        let back = now
            .iter()
            .copied()
            .find(|x| a.group_name(*x) == "Hall lamp")
            .expect("the copy keeps its name");
        assert_eq!(a.copy_link(back), Some(Link::Follows));
        let cube = a.models.doc.list.get(cube_in(&a, back)).unwrap();
        assert_eq!(cube.transform.scale, Vec3::ONE);
        assert!((cube.transform.translation.x - 40.0).abs() < 0.01);
        assert_eq!(a.models.doc.list.models.len(), models);
        a.unlink_copy(back);
        assert_eq!(a.copy_link(back), None);
        a.undo();
        assert_eq!(a.copy_link(back), Some(Link::Follows));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn export_then_import_on_another_computer() {
        let (mut a, d, id, _, _) = two_copies();
        let file = d.join("Lamp out.tfprefab");
        a.export_prefab(id, &file);
        assert!(file.exists(), "{}", a.message);
        let (mut b, d2) = editor();
        b.import_prefab(&file);
        assert_eq!(b.prefabs.list.len(), 1, "{}", b.message);
        assert_eq!(b.prefabs.list[0].id, id);
        assert_eq!(
            b.prefabs.list[0].shape(),
            a.prefabs.get(id).unwrap().shape()
        );
        // Again: the same prefab is updated, not added twice.
        b.import_prefab(&file);
        assert_eq!(b.prefabs.list.len(), 1, "{}", b.message);
        let _ = std::fs::remove_dir_all(d);
        let _ = std::fs::remove_dir_all(d2);
    }
}
