//! The rows of the In the scene list that groups add: the group buttons,
//! each group's row, the things inside, and dragging rows between them.

use super::app::{member_of, thing_of};
use super::{Click, Member, Target, describe};
use crate::app::EditorApp;
use crate::help::Note;
use crate::things::Thing;
use eframe::egui::{self, RichText};
use std::collections::BTreeSet;

/// What is being dragged in the list.
#[derive(Clone, Debug)]
pub struct RowsDrag(pub Vec<Member>);

/// Where one row of the list is on screen, for dropping onto it.
#[derive(Clone, Copy, Debug)]
pub struct RowSpot {
    pub rect: egui::Rect,
    pub member: Member,
    /// The group the row is in; None for a top group or a thing in no group.
    pub parent: Option<u64>,
}

/// Where a drop at height `y` lands, and how to show it. The strip, when
/// shown, takes things out of their groups.
pub fn drop_target(
    groups: &super::Groups,
    spots: &[RowSpot],
    strip: Option<egui::Rect>,
    at: egui::Pos2,
) -> Option<(Target, egui::Rect, bool)> {
    if let Some(s) = strip
        && s.contains(at)
    {
        return Some((Target::Loose, s, false));
    }
    let spot = spots
        .iter()
        .find(|s| s.rect.y_range().contains(at.y) && at.x >= s.rect.left() - 40.0)?;
    let place_of = |parent: Option<u64>, m: Member| -> usize {
        match parent {
            Some(p) => groups
                .get(p)
                .and_then(|g| g.members.iter().position(|x| *x == m))
                .unwrap_or(usize::MAX),
            None => match m {
                Member::Group(g) => groups
                    .top
                    .iter()
                    .position(|x| *x == g)
                    .unwrap_or(usize::MAX),
                _ => usize::MAX,
            },
        }
    };
    let r = spot.rect;
    let f = (at.y - r.top()) / r.height().max(1.0);
    match (spot.member, spot.parent) {
        // A thing in no group: dropping on it takes things out of groups.
        (m, None) if !m.is_group() => Some((Target::Loose, r, false)),
        (Member::Group(g), _) if (0.25..=0.75).contains(&f) => Some((Target::Into(g), r, false)),
        (m, parent) => {
            let i = place_of(parent, m);
            let (index, y) = if f < 0.5 {
                (i, r.top())
            } else {
                (i.saturating_add(1), r.bottom())
            };
            let line = egui::Rect::from_x_y_ranges(r.x_range(), y..=y);
            Some((Target::At { parent, index }, line, true))
        }
    }
}

/// The eye at the start of a row: open while shown, shut with a line
/// through it while hidden. `words` name it for screen readers.
pub fn eye(ui: &mut egui::Ui, open: bool, words: &str) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(20.0, 24.0), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let v = ui.visuals();
    let colour = if r.hovered() {
        v.strong_text_color()
    } else if open {
        v.text_color()
    } else {
        v.weak_text_color()
    };
    let stroke = egui::Stroke::new(1.4, colour);
    let c = rect.center();
    let (w, h) = (7.0_f32, 4.5_f32);
    let lid = |sign: f32| -> Vec<egui::Pos2> {
        (0..=12)
            .map(|i| {
                let x = -w + 2.0 * w * i as f32 / 12.0;
                let y = sign * h * (1.0 - (x / w).powi(2));
                c + egui::vec2(x, y)
            })
            .collect()
    };
    let painter = ui.painter();
    painter.add(egui::Shape::line(lid(-1.0), stroke));
    painter.add(egui::Shape::line(lid(1.0), stroke));
    if open {
        painter.circle_filled(c, 2.2, colour);
    } else {
        painter.line_segment(
            [c + egui::vec2(-6.0, 5.0), c + egui::vec2(6.0, -5.0)],
            stroke,
        );
    }
    r
}

impl EditorApp {
    /// The top of the In the scene list: the two group buttons, then the
    /// Groups and what they hold. Each row's place goes into `spots`.
    pub fn group_list(&mut self, ui: &mut egui::Ui, how: Click, spots: &mut Vec<RowSpot>) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button("Group the picked things")
                .note("Puts the picked models, objects and sounds in a new group, so they fold into one row and can be picked together. Nothing moves. Ctrl+G")
                .clicked()
            {
                self.group_picked();
            }
            if ui
                .small_button("New empty group")
                .note("Makes a group with nothing in it yet. Drag rows onto it to fill it.")
                .clicked()
            {
                self.new_empty_group();
            }
        });
        let ex = self.existing_things();
        let rows = self
            .groups()
            .rows(&self.models.groups_view.shut, &|m| ex.has(m));
        if rows.is_empty() {
            return;
        }
        let picked: BTreeSet<Member> = self
            .picked_things()
            .into_iter()
            .filter_map(member_of)
            .collect();
        ui.add_space(4.0);
        ui.label(RichText::new("Groups").small().strong());
        for (m, depth, parent) in rows {
            let resp = ui.horizontal(|ui| {
                ui.add_space(depth as f32 * 16.0);
                match m {
                    Member::Group(g) => {
                        let inside = self.groups().things_in(g, &|m| ex.has(m));
                        let all_picked =
                            !inside.is_empty() && inside.iter().all(|x| picked.contains(x));
                        self.group_row(ui, g, &inside, all_picked, how);
                    }
                    _ => {
                        if let Some(t) = thing_of(m) {
                            self.thing_row(ui, t, how);
                        }
                    }
                }
            });
            spots.push(RowSpot {
                rect: resp.response.rect,
                member: m,
                parent,
            });
        }
    }

    /// While rows are dragged: the strip that takes things out of groups.
    pub fn group_drop_strip(&self, ui: &mut egui::Ui) -> Option<egui::Rect> {
        if !egui::DragAndDrop::has_payload_of_type::<RowsDrag>(ui.ctx()) {
            return None;
        }
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::hover());
        let accent = ui.visuals().selection.bg_fill;
        ui.painter().rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0, accent),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.left_center() + egui::vec2(10.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "Drop here to take it out of its group",
            egui::FontId::proportional(12.5),
            accent,
        );
        Some(rect)
    }

    /// One group's row: open or shut, Shown or Hidden, its name, what it holds.
    fn group_row(
        &mut self,
        ui: &mut egui::Ui,
        g: u64,
        inside: &[Member],
        picked: bool,
        how: Click,
    ) {
        let Some(grp) = self.groups().get(g).cloned() else {
            return;
        };
        let shut = self.models.groups_view.shut.contains(&g);
        // The arrow: painted, with words in its hover note.
        let (rect, arrow) = ui.allocate_exact_size(egui::vec2(14.0, 24.0), egui::Sense::click());
        let colour = ui.visuals().text_color();
        let c = rect.center();
        let points = if shut {
            vec![
                c + egui::vec2(-3.0, -5.0),
                c + egui::vec2(4.0, 0.0),
                c + egui::vec2(-3.0, 5.0),
            ]
        } else {
            vec![
                c + egui::vec2(-5.0, -3.0),
                c + egui::vec2(5.0, -3.0),
                c + egui::vec2(0.0, 4.0),
            ]
        };
        ui.painter().add(egui::Shape::convex_polygon(
            points,
            colour,
            egui::Stroke::NONE,
        ));
        if arrow
            .note(if shut {
                "Open this group to list what it holds."
            } else {
                "Shut this group so it takes one row. What it holds stays as it is."
            })
            .clicked()
        {
            let view = &mut self.models.groups_view;
            if shut {
                view.shut.remove(&g);
            } else {
                view.shut.insert(g);
            }
        }
        let words = format!("{} {}", if grp.shown { "Hide" } else { "Show" }, grp.name);
        if eye(ui, grp.shown, &words)
            .note(if grp.shown {
                "Hide everything in this group in the 3D view while you work. It still plays and still goes out in exports. Things hidden on their own stay hidden when the group is shown again."
            } else {
                "Show this group in the 3D view again. Things hidden on their own stay hidden."
            })
            .clicked()
        {
            self.set_group_shown(g, !grp.shown);
        }
        if grp.prefab.is_some() {
            let (rect, r) = ui.allocate_exact_size(egui::vec2(16.0, 18.0), egui::Sense::hover());
            crate::prefab_drawer::prefab_mark(
                ui.painter(),
                rect.center(),
                6.0,
                crate::prefab_drawer::PREFAB_BLUE,
            );
            // An orange dot: changed here, so it no longer follows its prefab.
            if self.copy_link(g) == Some(crate::prefab_links::Link::Changed) {
                ui.painter().circle_filled(
                    rect.right_top() + egui::vec2(-2.0, 4.0),
                    3.0,
                    ui.visuals().warn_fg_color,
                );
                let _ = r.note("Changed here: it keeps its change until you Apply, Revert or Unlink it (right-click or the Inspector).");
            }
        } else {
            crate::hierarchy::kind_icon(ui, crate::hierarchy::Show::All, true, false);
        }
        // A group hidden itself or inside a hidden group reads greyed out.
        let drawn = self.groups().shows(Member::Group(g)) && grp.shown;
        let count = describe(inside);
        // The name fills the row, leaving room for the count (12.5 px text).
        let count_width = count.chars().count() as f32 * 6.5 + 12.0;
        let width = (ui.available_width() - count_width).max(80.0);
        if let Some((id, text)) = self.models.groups_view.renaming.clone()
            && id == g
        {
            let mut text = text;
            let edit = ui.add_sized(
                [width, 22.0],
                egui::TextEdit::singleline(&mut text).hint_text("Group name"),
            );
            edit.request_focus();
            let (enter, escape) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            if escape {
                self.models.groups_view.renaming = None;
            } else if enter || edit.lost_focus() {
                self.models.groups_view.renaming = None;
                self.rename_group(g, &text);
            } else {
                self.models.groups_view.renaming = Some((g, text));
            }
        } else {
            let mut name = RichText::new(&grp.name).strong();
            // A prefab's copy reads blue, as in Unity (not on the blue of a pick).
            if grp.prefab.is_some() && !picked {
                name = name.color(crate::prefab_drawer::PREFAB_BLUE);
            }
            if !drawn {
                name = name.color(ui.visuals().weak_text_color());
            }
            let row = egui::Button::selectable(picked, name)
                .min_size(egui::vec2(width, 24.0))
                .sense(egui::Sense::click_and_drag());
            let r = ui.add(row).note(
                "Click to pick everything in this group, so the handles move, turn and resize it as one. Ctrl+click adds it to what is picked, or takes it out. Shift+click picks every row from the last one you clicked to this one. Double-click to rename. Drag it onto another group to put it inside.",
            );
            r.context_menu(|ui| self.group_menu(ui, g));
            r.dnd_set_drag_payload(RowsDrag(vec![Member::Group(g)]));
            if r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            if r.double_clicked() {
                self.models.groups_view.renaming = Some((g, grp.name.clone()));
            } else if r.clicked() {
                self.pick_row(Member::Group(g), how);
            }
        }
        ui.label(RichText::new(count).small().weak());
    }

    /// One thing's row (a model, a placed object or a placed sound), in a
    /// group or under its kind. Click to pick; drag onto a group.
    pub fn thing_row(&mut self, ui: &mut egui::Ui, t: Thing, how: Click) -> egui::Response {
        // The search box and kind filters hide rows that don't match.
        if !crate::hierarchy::row_passes(
            ui.ctx(),
            &self.thing_name(t),
            crate::hierarchy::kind_of(t),
        ) {
            return ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
        }
        let row_size = egui::vec2(ui.available_width(), 24.0);
        let picked_things = self.picked_things();
        let picked = picked_things.contains(&t);
        let open = self.own_eye_open(t);
        let words = format!(
            "{} {}",
            if open { "Hide" } else { "Show" },
            self.thing_name(t)
        );
        let note = match (open, t) {
            (true, Thing::Sound(_)) => {
                "Hide this sound's mark in the 3D view while you work. It still plays."
            }
            (true, _) => {
                "Hide this in the 3D view while you work, so it is out of the way and can't be clicked. It still plays and still goes out in exports. H hides everything picked; Alt+H shows everything again."
            }
            (false, _) => "Show this in the 3D view again.",
        };
        if eye(ui, open, &words).note(note).clicked() {
            self.set_thing_shown(t, !open);
        }
        crate::hierarchy::kind_icon(ui, crate::hierarchy::kind_of(t), false, false);
        // Rename from the right-click menu: the row becomes a text box.
        if let Thing::Model(id) = t
            && let Some((rid, text)) = self.models.groups_view.renaming_model.clone()
            && rid == id
        {
            let mut text = text;
            let edit = ui.add_sized(
                [ui.available_width(), 22.0],
                egui::TextEdit::singleline(&mut text).hint_text("Model name"),
            );
            edit.request_focus();
            let (enter, escape) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            if escape {
                self.models.groups_view.renaming_model = None;
            } else if enter || edit.lost_focus() {
                self.models.groups_view.renaming_model = None;
                self.rename_model(id, &text);
            } else {
                self.models.groups_view.renaming_model = Some((id, text));
            }
            return edit;
        }
        let name = match t {
            Thing::Sound(_) => format!("Sound: {}", self.thing_name(t)),
            _ => self.thing_name(t),
        };
        let mut text = if matches!(t, Thing::Model(id) if self.models.doc.active == Some(id)) {
            RichText::new(name).strong()
        } else {
            RichText::new(name)
        };
        // Hidden on its own or by its group: greyed out.
        if !self.thing_shown(t) {
            text = text.color(ui.visuals().weak_text_color());
        }
        let row = egui::Button::selectable(picked, text)
            .min_size(egui::vec2(ui.available_width().min(row_size.x), 24.0))
            .sense(egui::Sense::click_and_drag());
        let r = ui
            .add(row)
            .note("Click to pick. Ctrl+click adds it to what is picked, or takes it out. Shift+click picks every row from the last one you clicked to this one. Double-click to show it in the view. Right-click for everything you can do with it. Drag onto a group's row to put it in that group.");
        self.scroll_if_followed(ui, t, &r);
        r.context_menu(|ui| self.thing_menu(ui, t));
        // Dragging a picked row takes every picked row with it.
        let payload: Vec<Member> = if picked {
            picked_things.into_iter().filter_map(member_of).collect()
        } else {
            member_of(t).into_iter().collect()
        };
        r.dnd_set_drag_payload(RowsDrag(payload));
        if r.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if r.double_clicked() {
            self.frame_thing(t);
        } else if r.clicked() {
            match member_of(t) {
                Some(m) => self.pick_row(m, how),
                None => self.pick_thing(Some(t), how != Click::Only, false),
            }
        }
        r
    }

    /// While rows are dragged over the list, show where they would land;
    /// on release, move them there.
    pub fn drop_group_rows(&mut self, ui: &egui::Ui, spots: &[RowSpot], strip: Option<egui::Rect>) {
        if !egui::DragAndDrop::has_payload_of_type::<RowsDrag>(ui.ctx()) {
            return;
        }
        let Some(pointer) = ui.ctx().pointer_latest_pos() else {
            return;
        };
        let Some((target, rect, line)) = drop_target(self.groups(), spots, strip, pointer) else {
            return;
        };
        let accent = ui.visuals().selection.bg_fill;
        if line {
            ui.painter()
                .hline(rect.x_range(), rect.top(), egui::Stroke::new(2.0, accent));
        } else {
            ui.painter().rect_stroke(
                rect.expand(1.0),
                4.0,
                egui::Stroke::new(2.0, accent),
                egui::StrokeKind::Outside,
            );
        }
        if ui.input(|i| i.pointer.any_released())
            && let Some(drag) = egui::DragAndDrop::take_payload::<RowsDrag>(ui.ctx())
        {
            let items: Vec<Member> = drag.0.clone();
            // Dropping a thing that is in no group onto the loose list does nothing.
            if target == Target::Loose && items.iter().all(|m| !self.groups().is_grouped(*m)) {
                return;
            }
            self.move_group_rows(&items, target);
        }
    }
}
