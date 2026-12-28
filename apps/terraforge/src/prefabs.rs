//! Prefabs: anything in a scene saved to reuse, down to the Logic that
//! drives it. A prefab holds models (shape, modifiers, materials, painting,
//! physics and rules), placed Library objects (with the rules and physics
//! every copy of that object has), placed sounds (with their sound files),
//! the groups they sit in, or the player (its settings, rules and body).
//!
//! Prefabs live in the `prefabs/` folder beside `models/` and `materials/`,
//! one `.tfprefab` file each (the scene file's container), so every scene
//! on this computer sees the same drawer. A scene with copies carries its
//! prefabs too (the `prefabs` scene section), so it still opens elsewhere.
//!
//! A copy is a group that remembers its prefab (`Group::prefab`). Where it
//! stands is its own. Design: docs/design/2026-12-28-player-hierarchy-prefabs-design.md.

use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::player::PlayerDoc;
use crate::project::SceneFile;
use crate::scene_groups::Member;
use crate::things::Thing;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tf_core::glam::Vec3;
use tf_logic::Behaviour;
use tf_paint::PaintUndo;

/// A thing in a prefab, or a group of them, by its place in the prefab's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    Part(usize),
    Group(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrefabGroup {
    pub name: String,
    pub members: Vec<Slot>,
}

/// A model with everything the scene keeps for it. Its place is from the
/// prefab's middle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelPart {
    pub model: tf_model::Model,
    #[serde(default)]
    pub physics: Option<tf_physics::Settings>,
    #[serde(default)]
    pub logic: Option<Vec<Behaviour>>,
    /// Kept as files beside prefab.json (`paint/<part>/...`).
    #[serde(skip)]
    pub painting: Option<tf_paint::Project>,
}

/// A placed Library object, by its Library key. Its rules and physics are
/// every copy of that object's, so they go in too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectPart {
    pub key: String,
    pub name: String,
    /// From the prefab's middle, along the ground.
    pub offset: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub sink: f32,
    pub follow_slope: f32,
    #[serde(default)]
    pub physics: Option<tf_physics::Settings>,
    #[serde(default)]
    pub logic: Option<Vec<Behaviour>>,
}

/// A placed sound. Its position is from the prefab's middle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundPart {
    pub source: tf_sound::SoundSource,
    /// The sound file, kept beside prefab.json (`sound/<part>`).
    #[serde(skip)]
    pub bytes: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Part {
    Model(Box<ModelPart>),
    Object(ObjectPart),
    Sound(SoundPart),
}

/// The player: every value it plays with and its rules, and its body (the
/// character, kept as `character.json` beside prefab.json).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerPart {
    pub doc: PlayerDoc,
    pub rules: Vec<Behaviour>,
    #[serde(skip)]
    pub character: Option<tf_anim::Character>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefab {
    /// Stays the same for the prefab's life; copies remember it.
    pub id: u64,
    pub name: String,
    /// A folder in the drawer ("Pickups"); empty for none.
    pub folder: String,
    pub parts: Vec<Part>,
    /// Groups inside a copy.
    pub groups: Vec<PrefabGroup>,
    /// What a copy's own group holds, in list order.
    pub top: Vec<Slot>,
    pub player: Option<PlayerPart>,
}

impl Prefab {
    /// "2 models, 1 sound", for the drawer.
    pub fn describe(&self) -> String {
        if self.player.is_some() {
            return "The player".into();
        }
        let count = |f: fn(&Part) -> bool| self.parts.iter().filter(|p| f(p)).count();
        let mut out = Vec::new();
        for (n, word) in [
            (count(|p| matches!(p, Part::Model(_))), "model"),
            (count(|p| matches!(p, Part::Object(_))), "object"),
            (count(|p| matches!(p, Part::Sound(_))), "sound"),
        ] {
            if n > 0 {
                out.push(crate::modeling::plural(n, word));
            }
        }
        out.join(", ")
    }

    /// The prefab as a file: prefab.json, and paintings, sound files and the
    /// player's body beside it.
    pub fn to_file(&self) -> Result<SceneFile, String> {
        let mut f = SceneFile::default();
        let json = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        f.put("prefab.json", json);
        for (i, part) in self.parts.iter().enumerate() {
            match part {
                Part::Model(m) => {
                    if let Some(p) = &m.painting {
                        for (name, bytes) in tf_paint::save::to_files(p)? {
                            f.put(format!("paint/{i}/{name}"), bytes);
                        }
                    }
                }
                Part::Sound(s) => {
                    if let Some(b) = &s.bytes {
                        f.put(format!("sound/{i}"), b.clone());
                    }
                }
                Part::Object(_) => {}
            }
        }
        if let Some(c) = self.player.as_ref().and_then(|p| p.character.as_ref()) {
            f.put(
                "character.json",
                serde_json::to_vec(c).map_err(|e| e.to_string())?,
            );
        }
        Ok(f)
    }

    pub fn from_file(f: &SceneFile) -> Result<Self, String> {
        let mut p: Prefab = serde_json::from_slice(f.get("prefab.json").ok_or("no prefab.json")?)
            .map_err(|e| format!("prefab.json: {e}"))?;
        for (i, part) in p.parts.iter_mut().enumerate() {
            match part {
                Part::Model(m) => {
                    let start = format!("paint/{i}/");
                    if f.entries.keys().any(|k| k.starts_with(&start)) {
                        m.painting = Some(tf_paint::save::from_files(|n| {
                            f.get(&format!("{start}{n}")).map(<[u8]>::to_vec)
                        })?);
                    }
                }
                Part::Sound(s) => s.bytes = f.get(&format!("sound/{i}")).map(<[u8]>::to_vec),
                Part::Object(_) => {}
            }
        }
        if let Some(pl) = &mut p.player
            && let Some(bytes) = f.get("character.json")
        {
            pl.character = Some(serde_json::from_slice(bytes).map_err(|e| e.to_string())?);
        }
        Ok(p)
    }
}

/// The prefab drawer: every prefab in the prefabs folder.
#[derive(Default)]
pub struct PrefabsState {
    pub dir: PathBuf,
    pub list: Vec<Prefab>,
    /// The drawer shows prefabs instead of the Library.
    pub open: bool,
    pub search: String,
    /// The folder the drawer shows; None for all.
    pub folder: Option<String>,
    /// Goes up whenever a prefab is saved or removed (for `links`).
    pub revision: u64,
    /// Which copies follow their prefab (prefab_links.rs).
    pub links: std::cell::RefCell<crate::prefab_links::LinkCache>,
}

/// A file name for a prefab's name: letters, digits, spaces, - and _.
pub fn file_stem(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let s = s.trim().to_owned();
    if s.is_empty() { "Prefab".into() } else { s }
}

/// A new prefab id: the time, so two computers rarely pick the same one.
fn new_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    // Never the same twice in this run, even within one tick.
    LAST.fetch_max(now, Ordering::Relaxed);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

impl PrefabsState {
    /// Read every prefab in `dir`. Files that can't be read are left alone.
    pub fn load(dir: PathBuf) -> Self {
        let mut list: Vec<Prefab> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "tfprefab"))
            .filter_map(|p| Prefab::from_file(&SceneFile::read(&p).ok()?).ok())
            .collect();
        list.sort_by_key(|p| p.name.to_lowercase());
        Self {
            dir,
            list,
            ..Default::default()
        }
    }

    pub fn get(&self, id: u64) -> Option<&Prefab> {
        self.list.iter().find(|p| p.id == id)
    }

    fn path_of(&self, p: &Prefab) -> PathBuf {
        self.dir.join(format!("{}.tfprefab", file_stem(&p.name)))
    }

    /// A name no other prefab has: "Coin", "Coin 2"...
    pub fn free_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "Prefab" } else { base };
        let taken = |n: &str| self.list.iter().any(|p| file_stem(&p.name) == file_stem(n));
        if !taken(base) {
            return base.to_owned();
        }
        (2..)
            .map(|i| format!("{base} {i}"))
            .find(|n| !taken(n))
            .unwrap()
    }

    /// Write `p` to the folder and put it in the drawer (in place of the
    /// one with its id).
    pub fn keep(&mut self, p: Prefab) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        if let Some(old) = self.get(p.id).cloned()
            && file_stem(&old.name) != file_stem(&p.name)
        {
            let _ = std::fs::remove_file(self.path_of(&old));
        }
        let path = self.path_of(&p);
        p.to_file()?.write(&path)?;
        self.list.retain(|x| x.id != p.id);
        self.list.push(p);
        self.list.sort_by_key(|p| p.name.to_lowercase());
        self.revision += 1;
        Ok(path)
    }

    /// Take a prefab out of the drawer. Its file moves to `prefabs/deleted`,
    /// so it is never lost.
    pub fn remove(&mut self, id: u64) -> Option<Prefab> {
        let i = self.list.iter().position(|p| p.id == id)?;
        let p = self.list.remove(i);
        self.revision += 1;
        let from = self.path_of(&p);
        let bin = self.dir.join("deleted");
        if std::fs::create_dir_all(&bin).is_ok() {
            let _ = std::fs::rename(&from, bin.join(from.file_name().unwrap_or_default()));
        }
        Some(p)
    }

    /// The drawer's folders, sorted.
    pub fn folders(&self) -> Vec<String> {
        let mut f: Vec<String> = self
            .list
            .iter()
            .map(|p| p.folder.clone())
            .filter(|f| !f.is_empty())
            .collect();
        f.sort();
        f.dedup();
        f
    }
}

/// Where a copy goes: one undo step holding every part it changes.
pub(crate) fn snapshot_for_place(a: &EditorApp) -> Snapshot {
    Snapshot {
        models: Some(Box::new(a.models.doc.clone())),
        objects: Some(a.scatter.placements.clone()),
        sound: Some(Box::new(a.sound.doc.clone())),
        physics: Some(a.physics.by_key.clone()),
        logic: Some((
            a.logic.behaviours.clone(),
            a.logic.controls.clone(),
            a.logic.layers.clone(),
        )),
        painting: Some(PaintUndo::Whole(Box::new(a.texpaint.doc.clone()))),
        player: Some(a.play.player),
        characters: Some(Box::new(a.chars.doc.clone())),
        ..Default::default()
    }
}

impl EditorApp {
    /// Where a thing stands, for a prefab's middle.
    fn part_spot(&self, t: Thing) -> Option<Vec3> {
        self.thing_place(t).map(|p| p.position)
    }

    /// A prefab made from the scene: group `g` and all it holds, with its
    /// groups inside, or (with None) the picked things. The player alone
    /// when it is what is picked.
    pub fn prefab_from_scene(&self, g: Option<u64>) -> Result<Prefab, String> {
        self.prefab_and_middle(g).map(|(p, _)| p)
    }

    /// The prefab from the scene, and the spot its middle stands at.
    pub fn prefab_and_middle(&self, g: Option<u64>) -> Result<(Prefab, Vec3), String> {
        if g.is_none() && self.active_thing() == Some(Thing::Character) {
            let rules = self
                .logic
                .behaviours
                .get(tf_logic::PLAYER)
                .cloned()
                .unwrap_or_default();
            let p = Prefab {
                id: new_id(),
                name: "Player".into(),
                folder: "Players".into(),
                player: Some(PlayerPart {
                    doc: self.play.player,
                    rules,
                    character: self.chars.doc.character.as_deref().cloned(),
                }),
                ..Default::default()
            };
            return Ok((p, self.character_home().position));
        }
        let mut p = Prefab {
            id: new_id(),
            ..Default::default()
        };
        let mut things: Vec<Thing> = Vec::new();
        let ex = self.existing_things();
        let has = |m: Member| ex.has(m);
        // Slots from a group's members, adding its things and groups.
        fn walk(
            app: &EditorApp,
            members: &[Member],
            has: &dyn Fn(Member) -> bool,
            p: &mut Prefab,
            things: &mut Vec<Thing>,
        ) -> Vec<Slot> {
            let mut out = Vec::new();
            for &m in members {
                match m {
                    Member::Group(inner) => {
                        let Some(grp) = app.groups().get(inner) else {
                            continue;
                        };
                        let members = grp.members.clone();
                        let name = grp.name.clone();
                        let slots = walk(app, &members, has, p, things);
                        p.groups.push(PrefabGroup {
                            name,
                            members: slots,
                        });
                        out.push(Slot::Group(p.groups.len() - 1));
                    }
                    m if has(m) => {
                        if let Some(t) = crate::scene_groups::thing_of(m) {
                            things.push(t);
                            out.push(Slot::Part(things.len() - 1));
                        }
                    }
                    _ => {}
                }
            }
            out
        }
        match g {
            Some(g) => {
                let grp = self.groups().get(g).ok_or("That group is gone.")?;
                p.name = grp.name.clone();
                let members = grp.members.clone();
                p.top = walk(self, &members, &has, &mut p, &mut things);
            }
            None => {
                let members: Vec<Member> = self
                    .picked_things()
                    .into_iter()
                    .filter_map(crate::scene_groups::member_of)
                    .collect();
                p.top = walk(self, &members, &has, &mut p, &mut things);
                p.name = things
                    .first()
                    .map_or_else(|| "Prefab".into(), |t| self.thing_name(*t));
            }
        }
        if things.is_empty() {
            return Err("Pick a model, object, sound or group to save as a prefab.".into());
        }
        // The middle: the mean place along the ground, at the lowest height.
        let spots: Vec<Vec3> = things.iter().filter_map(|t| self.part_spot(*t)).collect();
        let n = spots.len().max(1) as f32;
        let mid = Vec3::new(
            spots.iter().map(|s| s.x).sum::<f32>() / n,
            spots.iter().map(|s| s.y).fold(f32::MAX, f32::min),
            spots.iter().map(|s| s.z).sum::<f32>() / n,
        );
        for t in things {
            p.parts
                .push(self.part_of(t, mid).ok_or("A part of it is gone.")?);
        }
        Ok((p, mid))
    }

    /// One thing as a prefab part, placed from `mid`.
    fn part_of(&self, t: Thing, mid: Vec3) -> Option<Part> {
        Some(match t {
            Thing::Model(id) => {
                let mut model = self.models.doc.list.get(id)?.clone();
                model.transform.translation -= mid;
                let e = self.model_extras(id);
                Part::Model(Box::new(ModelPart {
                    model,
                    physics: e.physics,
                    logic: e.logic,
                    painting: e.painting,
                }))
            }
            Thing::Object(id) => {
                let i = self.scatter.placements.get(id)?;
                let asset = self.scatter.library.get(tf_assets::AssetId(i.object))?;
                let at = i.position(&self.terrain);
                Part::Object(ObjectPart {
                    key: asset.key.clone(),
                    name: asset.name.clone(),
                    offset: at - mid,
                    yaw: i.yaw,
                    scale: i.scale,
                    sink: i.sink,
                    follow_slope: i.follow_slope,
                    physics: self.physics.by_key.get(&asset.key).copied(),
                    logic: self
                        .logic
                        .behaviours
                        .get(&asset.key)
                        .filter(|r| !r.is_empty())
                        .cloned(),
                })
            }
            Thing::Sound(id) => {
                let mut source = self.sound.doc.source(id)?.clone();
                source.position -= mid;
                let bytes = self.sound.store.bytes(&source.sound).map(<[u8]>::to_vec);
                Part::Sound(SoundPart { source, bytes })
            }
            Thing::Character | Thing::Bone(_) => return None,
        })
    }

    /// Save what is picked (or group `g`) as a prefab in the drawer.
    pub fn save_as_prefab(&mut self, g: Option<u64>) {
        let mut p = match self.prefab_from_scene(g) {
            Ok(p) => p,
            Err(why) => {
                self.message = why;
                return;
            }
        };
        p.name = self.prefabs.free_name(&p.name);
        let name = p.name.clone();
        let id = p.id;
        match self.prefabs.keep(p) {
            Ok(path) => {
                // The group it came from is now its first copy.
                if let Some(g) = g
                    && let Some(grp) = self.models.doc.groups.get_mut(g)
                {
                    grp.prefab = Some(id);
                    self.models.committed = self.models.doc.clone();
                }
                self.prefabs.open = true;
                self.message = format!(
                    "Saved {name} as a prefab in {}. Drag it from the Prefabs tab into any scene.",
                    path.display()
                );
            }
            Err(e) => self.message = format!("Couldn't save the prefab: {e}."),
        }
    }

    /// Place a copy of prefab `id` standing at `at`, as one History line.
    /// Returns the copy's group (None for the player, which has none).
    pub fn place_prefab(&mut self, id: u64, at: Vec3) -> Option<u64> {
        let name = self.prefabs.get(id)?.name.clone();
        self.flush_logic_edits();
        self.flush_model_edits();
        let before = snapshot_for_place(self);
        let label = format!("Placed {name}");
        let player = self.prefabs.get(id)?.player.is_some();
        let (copy, missing) = self.put_prefab(id, at)?;
        self.history.push(label.clone(), before);
        self.message = if player {
            format!("{label}: the player now plays with its values. Ctrl+Z undoes it.")
        } else if missing.is_empty() {
            format!("{label}. Ctrl+Z undoes it.")
        } else {
            format!(
                "{label}, without {}: this computer's Library doesn't have it. Ctrl+Z undoes it.",
                missing.join(", ")
            )
        };
        copy
    }

    /// Put a copy of prefab `id` at `at`, with no History line: its group
    /// (None for the player) and the Library objects this computer lacks.
    pub(crate) fn put_prefab(&mut self, id: u64, at: Vec3) -> Option<(Option<u64>, Vec<String>)> {
        let p = self.prefabs.get(id)?.clone();
        if let Some(pl) = &p.player {
            self.play.player = pl.doc;
            self.logic
                .behaviours
                .insert(tf_logic::PLAYER.to_owned(), pl.rules.clone());
            self.logic.committed = self.logic.behaviours.clone();
            let mut doc = self.chars.doc.clone();
            if let Some(c) = &pl.character {
                doc.character = Some(std::sync::Arc::new(c.clone()));
            }
            let home = self.character_home();
            doc.place = Some(crate::characters::CharacterPlace {
                position: at,
                turn: home.turn,
                size: home.size,
            });
            self.restore_characters(doc);
            return Some((None, Vec::new()));
        }
        let mut made: Vec<Option<Member>> = Vec::new();
        let mut missing = Vec::new();
        for part in &p.parts {
            match part {
                Part::Model(m) => {
                    let mut model = m.model.clone();
                    model.name = tf_model::clipboard::unique_name(
                        &model.name,
                        &self.models.doc.list.names(),
                    );
                    model.transform.translation += at;
                    let new = self.models.doc.list.add(model);
                    self.put_model_extras(
                        new,
                        crate::modeling::ModelExtras {
                            physics: m.physics,
                            logic: m.logic.clone(),
                            painting: m.painting.clone(),
                        },
                    );
                    made.push(Some(Member::Model(new)));
                }
                Part::Object(o) => {
                    let Some(asset) = self.scatter.library.by_key(&o.key) else {
                        missing.push(o.name.clone());
                        made.push(None);
                        continue;
                    };
                    let object = asset.id.0;
                    // Every copy of a Library object shares these; keep any the scene has.
                    if let Some(ph) = o.physics {
                        self.physics.by_key.entry(o.key.clone()).or_insert(ph);
                    }
                    if let Some(rules) = &o.logic {
                        self.logic
                            .behaviours
                            .entry(o.key.clone())
                            .or_insert_with(|| rules.clone());
                    }
                    let ids = self.scatter.placements.extend([tf_scatter::Instance {
                        id: 0,
                        object,
                        x: at.x + o.offset.x,
                        z: at.z + o.offset.z,
                        sink: o.sink,
                        yaw: o.yaw,
                        follow_slope: o.follow_slope,
                        scale: o.scale,
                    }]);
                    made.push(Some(Member::Object(ids[0])));
                }
                Part::Sound(s) => {
                    let mut source = s.source.clone();
                    source.position += at;
                    if let Some(b) = &s.bytes
                        && !self.sound.store.contains(&source.sound)
                    {
                        source.sound = self.sound.store.insert(&source.sound, b.clone());
                    }
                    made.push(Some(Member::Sound(self.sound.doc.add(source))));
                }
            }
        }
        self.logic.committed = self.logic.behaviours.clone();
        self.sound.committed = self.sound.doc.clone();
        self.scatter.objects_dirty = true;
        // Groups inside first, then the copy's own group around them.
        let groups = &mut self.models.doc.groups;
        let mut made_groups: Vec<Option<u64>> = vec![None; p.groups.len()];
        fn member(s: Slot, made: &[Option<Member>], groups: &[Option<u64>]) -> Option<Member> {
            match s {
                Slot::Part(i) => made.get(i).copied().flatten(),
                Slot::Group(i) => groups.get(i).copied().flatten().map(Member::Group),
            }
        }
        // A group's members come before it in the list, so one pass makes them.
        for (i, g) in p.groups.iter().enumerate() {
            let members: Vec<Member> = g
                .members
                .iter()
                .filter_map(|s| member(*s, &made, &made_groups))
                .collect();
            if let Ok(new) = groups.make(&members, &g.name) {
                made_groups[i] = Some(new);
            }
        }
        let top: Vec<Member> = p
            .top
            .iter()
            .filter_map(|s| member(*s, &made, &made_groups))
            .collect();
        let name = groups.unique_name(&p.name);
        let copy = groups.make(&top, &name).ok();
        if let Some(c) = copy
            && let Some(grp) = groups.get_mut(c)
        {
            grp.prefab = Some(p.id);
        }
        self.models.doc.picked_group = copy;
        self.models.committed = self.models.doc.clone();
        self.models.touch();
        Some((copy, missing))
    }

    /// The groups in the scene that are copies of prefab `id`.
    pub fn copies_of(&self, id: u64) -> Vec<u64> {
        self.models
            .doc
            .groups
            .groups
            .iter()
            .filter(|g| g.prefab == Some(id))
            .map(|g| g.id)
            .collect()
    }

    /// The prefab group `g` is a copy of, if it still is in the drawer.
    pub fn prefab_of_group(&self, g: u64) -> Option<&Prefab> {
        self.prefabs.get(self.groups().get(g)?.prefab?)
    }

    /// Where the middle of the view meets the ground.
    pub fn view_middle_on_ground(&self) -> Vec3 {
        let ray = self
            .camera
            .screen_ray(tf_core::glam::Vec2::splat(0.5), 16.0 / 9.0);
        self.terrain
            .raycast(&ray, self.camera.far)
            .unwrap_or_else(|| self.character_offset())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{LayoutState, Mode};
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_model::Primitive;

    fn editor_in(dir: &std::path::Path) -> EditorApp {
        let mut a = EditorApp::start(
            dir.to_path_buf(),
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        );
        a.set_mode(Mode::Model);
        a.terrain = tf_terrain::Heightmap::flat(129, 129, 1.0);
        a.paint = tf_terrain::PaintLayers::for_heightmap(&a.terrain);
        a
    }

    fn dir(name: &str) -> std::path::PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "tf_prefabs_{name}_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A coin group: a model with physics and a rule with a public value,
    /// a pine tree with rules on every pine tree, and a sound; the coin and
    /// the sound in a group of their own inside.
    fn coin(a: &mut EditorApp) -> u64 {
        a.add_shape("Coin", Primitive::presets()[0].1);
        let coin = a.models.doc.active.unwrap();
        a.models
            .doc
            .list
            .get_mut(coin)
            .unwrap()
            .transform
            .translation = Vec3::new(40.0, 1.0, 40.0);
        let key = crate::physics_ui::model_key(coin);
        let mut rules = Behaviour::new("Coin rules");
        let mut f = tf_logic::Field::new("points", tf_logic::PinKind::Number);
        f.public = true;
        f.start = tf_logic::Value::Number(5.0);
        rules.fields.push(f);
        a.logic.behaviours.insert(key.clone(), vec![rules]);
        a.physics.by_key.insert(
            key,
            tf_physics::Settings {
                trigger_zone: true,
                ..Default::default()
            },
        );
        let pine = a.scatter.library.by_key("builtin:pine_tree").unwrap().id.0;
        let tree = a.scatter.placements.extend([tf_scatter::Instance {
            id: 0,
            object: pine,
            x: 44.0,
            z: 40.0,
            sink: 0.0,
            yaw: 0.5,
            follow_slope: 0.0,
            scale: 1.2,
        }])[0];
        a.logic
            .behaviours
            .insert("builtin:pine_tree".into(), vec![Behaviour::new("Sway")]);
        a.sound.store.insert("chime", vec![1, 2, 3, 4]);
        let chime = a.sound.doc.add(tf_sound::SoundSource {
            id: 0,
            name: "Chime".into(),
            sound: "chime".into(),
            position: Vec3::new(40.0, 2.0, 40.0),
            volume: 0.5,
            falloff: Default::default(),
            looping: false,
        });
        a.logic.committed = a.logic.behaviours.clone();
        a.sound.committed = a.sound.doc.clone();
        a.pick_thing(Some(Thing::Model(coin)), false, false);
        a.pick_thing(Some(Thing::Sound(chime)), true, false);
        a.group_picked();
        let inner = a.models.doc.picked_group.unwrap();
        a.rename_group(inner, "Shiny bits");
        a.pick_group(inner, false);
        a.pick_thing(Some(Thing::Object(tree)), true, false);
        a.group_picked();
        let g = a.models.doc.picked_group.unwrap();
        a.rename_group(g, "Coin spot");
        g
    }

    #[test]
    fn a_group_saves_as_a_prefab_down_to_its_logic_and_a_copy_has_it_all() {
        let d = dir("save");
        let mut a = editor_in(&d);
        let g = coin(&mut a);
        a.save_as_prefab(Some(g));
        assert_eq!(a.prefabs.list.len(), 1, "{}", a.message);
        let p = a.prefabs.list[0].clone();
        assert_eq!(p.name, "Coin spot");
        assert_eq!(
            a.groups().get(g).unwrap().prefab,
            Some(p.id),
            "the group is its first copy"
        );
        assert!(d.join("prefabs/Coin spot.tfprefab").exists());
        assert_eq!(p.parts.len(), 3);
        assert_eq!(p.groups.len(), 1);
        assert_eq!(p.groups[0].name, "Shiny bits");

        // A fresh editor in the same folder sees it in the drawer.
        let mut b = editor_in(&d);
        assert_eq!(b.prefabs.list, vec![p.clone()], "read back the same");
        b.scatter.placements = Default::default();
        let at = Vec3::new(80.0, 0.0, 90.0);
        let copy = b.place_prefab(p.id, at).expect("a copy");
        assert_eq!(
            b.copy_link(copy),
            Some(crate::prefab_links::Link::Follows),
            "a fresh copy with an object, a sound and rules follows its prefab"
        );
        let grp = b.groups().get(copy).unwrap().clone();
        assert_eq!(grp.prefab, Some(p.id));
        assert_eq!(grp.name, "Coin spot");
        // The coin: same shape, moved with the copy, its rules and physics too.
        let m = b
            .models
            .doc
            .list
            .models
            .iter()
            .find(|m| m.name == "Coin")
            .unwrap();
        // The middle was the mean of 40, 44 and 40 along x.
        let want = at.x + 40.0 - 124.0 / 3.0;
        assert!(
            (m.transform.translation.x - want).abs() < 1e-3,
            "{}",
            m.transform.translation
        );
        let tree = b.scatter.placements.iter().next().unwrap();
        assert!(
            (tree.x - m.transform.translation.x - 4.0).abs() < 1e-3,
            "the tree stays 4 m off"
        );
        assert_eq!((tree.yaw, tree.scale), (0.5, 1.2));
        let key = crate::physics_ui::model_key(m.id);
        let rules = &b.logic.behaviours[&key];
        assert_eq!(rules[0].name, "Coin rules");
        assert_eq!(rules[0].fields[0].start, tf_logic::Value::Number(5.0));
        assert!(b.physics.by_key[&key].trigger_zone);
        // The tree's rules come with it, as every pine tree's.
        assert_eq!(b.scatter.placements.iter().count(), 1);
        assert_eq!(b.logic.behaviours["builtin:pine_tree"][0].name, "Sway");
        // The sound, with its file.
        let s = &b.sound.doc.sources[0];
        assert_eq!(s.name, "Chime");
        assert_eq!(
            b.sound.store.bytes(&s.sound),
            Some([1u8, 2, 3, 4].as_slice())
        );
        // The group inside.
        let inner = grp.members.iter().find_map(|m| match m {
            Member::Group(i) => b.groups().get(*i),
            _ => None,
        });
        assert_eq!(inner.map(|g| g.name.as_str()), Some("Shiny bits"));
        // One undo takes the whole copy away.
        b.undo();
        assert!(b.models.doc.list.models.is_empty());
        assert!(b.sound.doc.sources.is_empty());
        assert_eq!(b.scatter.placements.iter().count(), 0);
        assert!(!b.logic.behaviours.contains_key(&key));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_player_saves_as_a_prefab_and_placing_it_sets_the_player() {
        let d = dir("player");
        let mut a = editor_in(&d);
        a.play.player.settings.walker.jump_height = 3.0;
        a.play.player.kind = tf_play::PlayerKind::ThirdPerson;
        a.pick_thing(Some(Thing::Character), false, false);
        a.save_as_prefab(None);
        let id = a.prefabs.list[0].id;
        assert_eq!(a.prefabs.list[0].folder, "Players");
        let mut b = editor_in(&d);
        assert_eq!(b.play.player.settings.walker.jump_height, 1.2);
        let at = Vec3::new(10.0, 0.0, 12.0);
        assert_eq!(b.place_prefab(id, at), None);
        assert_eq!(b.play.player.settings.walker.jump_height, 3.0);
        assert_eq!(b.play.player.kind, tf_play::PlayerKind::ThirdPerson);
        assert_eq!(b.character_home().position, at);
        b.undo();
        assert_eq!(b.play.player.settings.walker.jump_height, 1.2);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_scene_carries_its_prefabs_to_another_computer() {
        let (da, db) = (dir("carry_a"), dir("carry_b"));
        let mut a = editor_in(&da);
        let g = coin(&mut a);
        a.save_as_prefab(Some(g));
        let file = a.scene_file(None).unwrap();
        let mut b = editor_in(&db);
        assert!(b.prefabs.list.is_empty());
        let problems = b.load_scene_file(&file);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(b.prefabs.list.len(), 1, "the drawer gets it");
        assert!(db.join("prefabs/Coin spot.tfprefab").exists());
        let copy = b.copies_of(b.prefabs.list[0].id);
        assert_eq!(copy.len(), 1, "and the copy still knows it");
        for d in [da, db] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn deleting_a_prefab_keeps_its_file_and_its_copies() {
        let d = dir("delete");
        let mut a = editor_in(&d);
        let g = coin(&mut a);
        a.save_as_prefab(Some(g));
        let id = a.prefabs.list[0].id;
        a.delete_prefab(id);
        assert!(a.prefabs.list.is_empty());
        assert!(d.join("prefabs/deleted/Coin spot.tfprefab").exists());
        assert_eq!(a.groups().get(g).unwrap().prefab, None);
        assert!(a.groups().get(g).is_some());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_name_is_never_taken_twice() {
        let d = dir("names");
        let mut a = editor_in(&d);
        let g = coin(&mut a);
        a.save_as_prefab(Some(g));
        a.pick_group(g, false);
        a.save_as_prefab(Some(g));
        let names: Vec<&str> = a.prefabs.list.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Coin spot", "Coin spot 2"]);
        assert_eq!(file_stem("A/b: c?"), "A_b_ c_");
        let _ = std::fs::remove_dir_all(d);
    }
}
