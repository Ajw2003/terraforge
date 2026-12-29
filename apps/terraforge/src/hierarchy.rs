//! What In the scene adds to make it a hierarchy where anything is easy to
//! find: one search box and kind filters in Scene and Model mode, an icon
//! on each row, a right-click menu with every action for a thing, a
//! double-click to frame it, and the list following a pick made in the 3D
//! view. The rows themselves are in modeling/panels.rs and
//! scene_groups/list.rs. Design: docs/design/2026-12-28-player-hierarchy-prefabs-design.md.

use crate::app::{EditorApp, SceneItem};
use crate::help::Note;
use crate::layout::Mode;
use crate::scene_groups;
use crate::things::Thing;
use crate::ui_kit;
use eframe::egui::{self, Pos2, Stroke, vec2};
use tf_core::glam::Vec3;

/// Which kinds of row In the scene shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Show {
    #[default]
    All,
    Player,
    Models,
    Objects,
    Sounds,
    World,
}

impl Show {
    pub const ALL: [Show; 6] = [
        Self::All,
        Self::Player,
        Self::Models,
        Self::Objects,
        Self::Sounds,
        Self::World,
    ];

    fn word(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Player => "Player",
            Self::Models => "Models",
            Self::Objects => "Objects",
            Self::Sounds => "Sounds",
            Self::World => "World",
        }
    }

    /// Whether a row of this kind shows.
    pub fn shows(self, kind: Show) -> bool {
        self == Show::All || self == kind
    }
}

/// The kind a thing's row is.
pub fn kind_of(t: Thing) -> Show {
    match t {
        Thing::Model(_) => Show::Models,
        Thing::Object(_) => Show::Objects,
        Thing::Sound(_) => Show::Sounds,
        Thing::Character | Thing::Bone(_) => Show::Player,
    }
}

fn show_id() -> egui::Id {
    egui::Id::unique("scene_list_show")
}

/// The kind filter picked above the list.
pub fn shown_kind(ctx: &egui::Context) -> Show {
    ctx.data(|d| d.get_temp(show_id())).unwrap_or_default()
}

pub fn set_shown_kind(ctx: &egui::Context, s: Show) {
    ctx.data_mut(|d| d.insert_temp(show_id(), s));
}

/// Whether a row with this name and kind passes the search box and the
/// kind filter.
pub fn row_passes(ctx: &egui::Context, name: &str, kind: Show) -> bool {
    let search = scene_groups::scene_search(ctx);
    let search = search.trim().to_lowercase();
    shown_kind(ctx).shows(kind) && (search.is_empty() || name.to_lowercase().contains(&search))
}

fn follow_id() -> egui::Id {
    egui::Id::unique("scene_list_follow")
}

/// Paint a small picture of a row's kind: a box for a model, a tree for an
/// object, a speaker for a sound, a person for the player, a globe for the
/// world, waves for water, a folder for a group.
pub fn kind_icon(ui: &mut egui::Ui, kind: Show, group: bool, water: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    // The shared section colours (ui_kit.rs), so a colour means the same
    // here as everywhere: Shape for models, Parts for objects and groups,
    // World for sounds, water and the world, Motion for the player.
    let dark = ui.visuals().dark_mode;
    let kit = |k: ui_kit::Kind| k.colour(dark);
    let s = |col| Stroke::new(1.6, col);
    if group {
        let col = kit(ui_kit::Kind::Parts);
        p.add(egui::Shape::closed_line(
            vec![
                c + vec2(-6.0, -4.0),
                c + vec2(-1.0, -4.0),
                c + vec2(1.0, -2.0),
                c + vec2(6.0, -2.0),
                c + vec2(6.0, 5.0),
                c + vec2(-6.0, 5.0),
            ],
            s(col),
        ));
        return;
    }
    if water {
        let col = kit(ui_kit::Kind::World);
        for dy in [-2.0, 3.0] {
            let pts: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let x = -6.0 + i as f32 * 1.5;
                    c + vec2(x, dy + (x * 0.9).sin() * 1.5)
                })
                .collect();
            p.add(egui::Shape::line(pts, s(col)));
        }
        return;
    }
    match kind {
        Show::Player => {
            let col = kit(ui_kit::Kind::Motion);
            p.circle_filled(c + vec2(0.0, -4.0), 3.0, col);
            p.rect_filled(
                egui::Rect::from_center_size(c + vec2(0.0, 3.5), vec2(8.0, 7.0)),
                3.0,
                col,
            );
        }
        Show::Models => {
            let col = kit(ui_kit::Kind::Shape);
            p.rect_stroke(
                egui::Rect::from_center_size(c, vec2(11.0, 11.0)),
                2.0,
                s(col),
                egui::StrokeKind::Inside,
            );
        }
        Show::Objects => {
            let col = kit(ui_kit::Kind::Parts);
            p.add(egui::Shape::convex_polygon(
                vec![c + vec2(0.0, -6.0), c + vec2(5.5, 3.0), c + vec2(-5.5, 3.0)],
                col,
                Stroke::NONE,
            ));
            p.line_segment([c + vec2(0.0, 3.0), c + vec2(0.0, 6.0)], s(col));
        }
        Show::Sounds => {
            let col = kit(ui_kit::Kind::World);
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + vec2(-6.0, -2.0),
                    c + vec2(-2.0, -2.0),
                    c + vec2(3.0, -6.0),
                    c + vec2(3.0, 6.0),
                    c + vec2(-2.0, 2.0),
                    c + vec2(-6.0, 2.0),
                ],
                col,
                Stroke::NONE,
            ));
        }
        Show::World | Show::All => {
            let col = kit(ui_kit::Kind::World);
            p.circle_stroke(c, 6.0, s(col));
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], s(col));
        }
    }
}

impl EditorApp {
    /// The search box and kind filters above In the scene.
    pub fn hierarchy_filters(&mut self, ui: &mut egui::Ui) {
        let mut search = scene_groups::scene_search(ui.ctx());
        let r = ui
            .add(
                egui::TextEdit::singleline(&mut search)
                    .hint_text("Search the scene")
                    .desired_width(ui.available_width()),
            )
            .note(
                "Search the scene\nShows only rows whose name has what you type. Esc empties it.",
            );
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            search.clear();
        }
        scene_groups::set_scene_search(ui.ctx(), &search);
        let mut show = shown_kind(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for s in Show::ALL {
                if ui
                    .add(egui::Button::selectable(show == s, s.word()).small())
                    .note(match s {
                        Show::All => "Show every row.".to_owned(),
                        _ => format!("Show only {} rows.", s.word().to_lowercase()),
                    })
                    .clicked()
                {
                    show = s;
                }
            }
        });
        set_shown_kind(ui.ctx(), show);
    }

    /// Model mode: the world's rows, which open Scene mode with that part
    /// picked, as its settings are there.
    pub fn world_rows(&mut self, ui: &mut egui::Ui) {
        let mut rows: Vec<(SceneItem, String)> = SceneItem::ALL
            .iter()
            .map(|i| (*i, i.label().to_owned()))
            .collect();
        rows.extend(
            self.water
                .doc
                .bodies
                .iter()
                .map(|b| (SceneItem::Water(b.id), b.name.clone())),
        );
        rows.retain(|(_, n)| row_passes(ui.ctx(), n, Show::World));
        if rows.is_empty() {
            return;
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("World").small().strong());
        for (item, name) in rows {
            let clicked = ui
                .horizontal(|ui| {
                    kind_icon(ui, Show::World, false, matches!(item, SceneItem::Water(_)));
                    ui.add(
                        egui::Button::selectable(false, name)
                            .min_size(vec2(ui.available_width(), 24.0)),
                    )
                    .note(format!("{}\nOpens Scene mode with it picked.", item.help()))
                    .clicked()
                })
                .inner;
            if clicked {
                self.set_mode(Mode::Scene);
                self.pick_thing(None, false, false);
                self.selected = item;
            }
        }
    }

    /// The list follows a pick made anywhere: when the thing the Inspector
    /// shows changes, its groups open and its row scrolls into view.
    /// Call once a frame, before the rows.
    pub fn follow_pick(&mut self, ui: &egui::Ui) {
        let active = self.active_thing();
        let before: Option<Option<Thing>> = ui.ctx().data(|d| d.get_temp(follow_id()));
        if before == Some(active) {
            return;
        }
        ui.ctx().data_mut(|d| d.insert_temp(follow_id(), active));
        let Some(m) = active.and_then(scene_groups::member_of) else {
            return;
        };
        for g in self.groups().chain(m) {
            self.models.groups_view.shut.remove(&g);
        }
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::unique("scene_list_scroll"), active));
    }

    /// Scroll `r` into view if it is the row a pick asked for.
    pub fn scroll_if_followed(&self, ui: &egui::Ui, t: Thing, r: &egui::Response) {
        let id = egui::Id::unique("scene_list_scroll");
        let want: Option<Option<Thing>> = ui.ctx().data(|d| d.get_temp(id));
        if want == Some(Some(t)) {
            r.scroll_to_me(None);
            ui.ctx().data_mut(|d| d.remove::<Option<Thing>>(id));
        }
    }

    /// Move the camera to show one thing, picking it alone.
    pub fn frame_thing(&mut self, t: Thing) {
        match t {
            Thing::Character | Thing::Bone(_) => {
                self.pick_thing(Some(Thing::Character), false, false);
                self.frame_player();
            }
            Thing::Model(_) => {
                self.pick_thing(Some(t), false, false);
                self.frame_models();
            }
            Thing::Object(_) | Thing::Sound(_) => {
                self.pick_thing(Some(t), false, false);
                let Some(p) = self.thing_place(t) else {
                    return;
                };
                let r = Vec3::splat(1.5) * p.size.max_element().max(1.0);
                self.camera.frame(p.position - r, p.position + r);
                self.message = format!("Moved the camera to show {}.", self.thing_name(t));
            }
        }
    }

    /// Give model `id` a new name, as one History line.
    pub fn rename_model(&mut self, id: u64, name: &str) {
        let name = name.trim().to_owned();
        let Some(old) = self.models.doc.list.get(id).map(|m| m.name.clone()) else {
            return;
        };
        if name.is_empty() || name == old {
            return;
        }
        self.model_step(&format!("Renamed {old} to {name}"), |doc| {
            if let Some(m) = doc.list.get_mut(id) {
                m.name = name.clone();
            }
            Ok(())
        });
    }

    /// Remove one thing from the scene, as one History line.
    pub fn delete_thing(&mut self, t: Thing) {
        match t {
            Thing::Model(_) => {
                self.pick_thing(Some(t), false, false);
                self.delete_models();
            }
            Thing::Sound(id) => self.remove_placed_sound(id),
            Thing::Object(id) => {
                let name = self.thing_name(t);
                if self.picked_things().contains(&t) {
                    self.pick_nothing();
                }
                let before = self.scatter.placements.clone();
                self.scatter.placements.retain_mut(|i| i.id != id);
                if self.scatter.placements != before {
                    let label = format!("Deleted {name}");
                    self.history
                        .push(label.clone(), crate::history::Snapshot::objects(before));
                    self.scatter.objects_dirty = true;
                    self.message = format!("{label}. Ctrl+Z brings it back.");
                }
            }
            Thing::Character | Thing::Bone(_) => {}
        }
    }

    /// The Logic owner of a thing: its rules live under this key.
    pub fn logic_owner_of(&self, t: Thing) -> Option<String> {
        match t {
            Thing::Model(id) => Some(crate::physics_ui::model_key(id)),
            Thing::Object(id) => {
                let i = self.scatter.placements.get(id)?;
                Some(
                    self.scatter
                        .library
                        .get(tf_assets::AssetId(i.object))?
                        .key
                        .clone(),
                )
            }
            Thing::Character | Thing::Bone(_) => Some(tf_logic::PLAYER.to_owned()),
            Thing::Sound(_) => None,
        }
    }

    /// Show the rules on `owner` in Logic mode.
    pub fn open_logic_of(&mut self, owner: &str) {
        self.set_mode(Mode::Logic);
        self.logic.owner = Some(owner.to_owned());
        self.logic.open = 0;
        self.logic.view = crate::graph_view::GraphView::default();
    }

    /// The right-click menu on a thing's row.
    pub fn thing_menu(&mut self, ui: &mut egui::Ui, t: Thing) {
        let item = |ui: &mut egui::Ui, words: &str, key: &str, note: &str| {
            let b = egui::Button::new(words);
            let b = if key.is_empty() {
                b
            } else {
                b.shortcut_text(key)
            };
            ui.add(b).note(note).clicked()
        };
        if matches!(t, Thing::Model(_)) && item(ui, "Rename", "F2", "Type a new name in the row.") {
            if let Thing::Model(id) = t
                && let Some(m) = self.models.doc.list.get(id)
            {
                self.models.groups_view.renaming_model = Some((id, m.name.clone()));
            }
            ui.close();
        }
        if matches!(t, Thing::Model(_))
            && item(
                ui,
                "Duplicate",
                "Shift+D",
                "Copies it in the same place, with its physics, rules and painting.",
            )
        {
            self.pick_thing(Some(t), false, false);
            self.duplicate_models();
            ui.close();
        }
        if !matches!(t, Thing::Character | Thing::Bone(_))
            && item(
                ui,
                "Delete",
                "Del",
                "Removes it from the scene. Ctrl+Z brings it back.",
            )
        {
            self.delete_thing(t);
            ui.close();
        }
        if item(
            ui,
            "Frame in the view",
            "F",
            "Moves the camera to show it. Double-clicking the row does this too.",
        ) {
            self.frame_thing(t);
            ui.close();
        }
        if scene_groups::member_of(t).is_some() {
            ui.separator();
            if item(
                ui,
                "Group",
                "Ctrl+G",
                "Puts it, with whatever else is picked, in a new group.",
            ) {
                if !self.picked_things().contains(&t) {
                    self.pick_thing(Some(t), false, false);
                }
                self.group_picked();
                ui.close();
            }
        }
        if let Some(owner) = self.logic_owner_of(t) {
            ui.separator();
            if item(ui, "Open its Logic", "", "Shows its rules in Logic mode.") {
                self.open_logic_of(&owner);
                ui.close();
            }
        }
        ui.separator();
        if item(
            ui,
            "Save as prefab",
            "",
            "Saves it (with whatever else is picked) to the Prefabs tab, down to its Logic, to reuse in any scene.",
        ) {
            if !self.picked_things().contains(&t) {
                self.pick_thing(Some(t), false, false);
            }
            self.save_as_prefab(None);
            ui.close();
        }
    }

    /// The right-click menu on a group's row.
    pub fn group_menu(&mut self, ui: &mut egui::Ui, g: u64) {
        let item = |ui: &mut egui::Ui, words: &str, note: &str| {
            ui.add(egui::Button::new(words)).note(note).clicked()
        };
        if item(ui, "Rename", "Type a new name in the row.") {
            let name = self.group_name(g);
            self.models.groups_view.renaming = Some((g, name));
            ui.close();
        }
        if item(ui, "Duplicate", "Copies the group and everything in it.") {
            self.duplicate_group(g);
            ui.close();
        }
        if item(
            ui,
            "Delete",
            "Removes the group and everything in it. Ctrl+Z brings it back.",
        ) {
            self.delete_group(g);
            ui.close();
        }
        if self.copy_link(g).is_some() {
            ui.separator();
            self.copy_buttons(ui, g);
            ui.separator();
        } else if item(
            ui,
            "Save as prefab",
            "Saves the group and everything in it to the Prefabs tab, down to its Logic. This group becomes its first copy.",
        ) {
            self.save_as_prefab(Some(g));
            ui.close();
        }
        if item(
            ui,
            "Frame in the view",
            "Moves the camera to show everything in it.",
        ) {
            self.pick_group(g, false);
            let places: Vec<Vec3> = self
                .picked_things()
                .into_iter()
                .filter_map(|t| self.thing_place(t))
                .map(|p| p.position)
                .collect();
            if let Some((lo, hi)) = crate::modeling::bounds_of(places.into_iter()) {
                let pad = (hi - lo).max(Vec3::splat(2.0)) * 0.3;
                self.camera.frame(lo - pad, hi + pad);
            }
            ui.close();
        }
    }
}
