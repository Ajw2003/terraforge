//! The rows of the In the scene list that groups add: the group buttons,
//! each group's row, the things inside, and dragging rows between them.

use super::app::{member_of, thing_of};
use super::{Member, Target, describe};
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

impl EditorApp {
    /// The top of the In the scene list: the two group buttons, then the
    /// Groups and what they hold. Each row's place goes into `spots`.
    pub fn group_list(&mut self, ui: &mut egui::Ui, shift: bool, spots: &mut Vec<RowSpot>) {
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
                        self.group_row(ui, g, &inside, all_picked, shift);
                    }
                    _ => {
                        if let Some(t) = thing_of(m) {
                            self.thing_row(ui, t, shift);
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
        shift: bool,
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
        let eye = if grp.shown { "Shown" } else { "Hidden" };
        if ui
            .small_button(eye)
            .note("Show or hide everything in this group in the 3D view. Things hidden on their own stay hidden when the group is shown again.")
            .clicked()
        {
            self.set_group_shown(g, !grp.shown);
        }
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
            let row = egui::Button::selectable(picked, RichText::new(&grp.name).strong())
                .min_size(egui::vec2(width, 24.0))
                .sense(egui::Sense::click_and_drag());
            let r = ui.add(row).note(
                "Click to pick everything in this group, so the handles move, turn and resize it as one. Shift+click adds it to what is picked. Double-click to rename. Drag it onto another group to put it inside.",
            );
            r.dnd_set_drag_payload(RowsDrag(vec![Member::Group(g)]));
            if r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            if r.double_clicked() {
                self.models.groups_view.renaming = Some((g, grp.name.clone()));
            } else if r.clicked() {
                self.pick_group(g, shift);
            }
        }
        ui.label(RichText::new(count).small().weak());
    }

    /// One thing's row (a model, a placed object or a placed sound), in a
    /// group or under its kind. Click to pick; drag onto a group.
    pub fn thing_row(&mut self, ui: &mut egui::Ui, t: Thing, shift: bool) -> egui::Response {
        let row_size = egui::vec2(ui.available_width(), 24.0);
        let picked_things = self.picked_things();
        let picked = picked_things.contains(&t);
        if let Thing::Model(id) = t {
            let shown = self.models.doc.list.get(id).is_some_and(|m| m.visible);
            let eye = if shown { "Shown" } else { "Hidden" };
            if ui
                .small_button(eye)
                .note("Show or hide this model in the 3D view. Hidden models are not exported unless picked.")
                .clicked()
            {
                self.model_step(if shown { "Hid a model" } else { "Showed a model" }, |doc| {
                    if let Some(m) = doc.list.get_mut(id) {
                        m.visible = !shown;
                    }
                    Ok(())
                });
            }
        }
        let name = match t {
            Thing::Sound(_) => format!("Sound: {}", self.thing_name(t)),
            _ => self.thing_name(t),
        };
        let text = if matches!(t, Thing::Model(id) if self.models.doc.active == Some(id)) {
            RichText::new(name).strong()
        } else {
            RichText::new(name)
        };
        let row = egui::Button::selectable(picked, text)
            .min_size(egui::vec2(ui.available_width().min(row_size.x), 24.0))
            .sense(egui::Sense::click_and_drag());
        let r = ui
            .add(row)
            .note("Click to pick. Shift+click adds to what is picked. Drag onto a group's row to put it in that group.");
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
        if r.clicked() {
            self.pick_thing(Some(t), shift, false);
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
