//! The Select tool: drag a box to select things and ground, then copy and
//! paste them. Every select, copy and paste is one step in the undo list.
//!
//! Other tools make their things selectable by implementing
//! `tf_select::SceneItems` and adding themselves to `item_sources` and
//! `item_sources_mut` below (see docs/SELECTION.md).

use crate::app::{EditorApp, Tool};
use crate::help::Note;
use crate::history::Snapshot;
use crate::layout::Mode;
use crate::ui_kit::{self, Kind, Sections};
use eframe::egui::{self, PointerButton, Pos2, RichText, Stroke};
use tf_core::glam::{Vec2, Vec3};
use tf_select::{
    Clipboard, Combine, ItemId, ItemKind, PasteHeights, PasteOptions, SceneItems, ScreenBox,
    Segment, Selection,
};
use tf_terrain::{Heightmap, PaintLayers, TerrainPatch};

/// The grid points a paste of `g` with its middle at `at` may change: the
/// smallest rectangle around the copy's points that fall inside the terrain.
fn paste_rect(
    g: &tf_select::GroundCopy,
    terrain: &Heightmap,
    at: Vec2,
) -> Option<crate::terrain_tools::Area> {
    let s = terrain.spacing();
    let (w, d) = (terrain.width() as i64, terrain.depth() as i64);
    let mut rect: Option<(i64, i64, i64, i64)> = None;
    for p in g.points_at(s, at) {
        let (x, z) = ((p.x / s).round() as i64, (p.y / s).round() as i64);
        if x < 0 || z < 0 || x >= w || z >= d {
            continue;
        }
        rect = Some(match rect {
            None => (x, z, x, z),
            Some((x0, z0, x1, z1)) => (x0.min(x), z0.min(z), x1.max(x), z1.max(z)),
        });
    }
    rect.map(|(x0, z0, x1, z1)| (x0 as usize, z0 as usize, x1 as usize, z1 as usize))
}

/// Clicks closer than this (share of the view's width) to a thing select it.
const CLICK_RADIUS: f32 = 0.012;

/// What a drag picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PickWhat {
    #[default]
    ThingsAndGround,
    ThingsOnly,
    GroundOnly,
}

impl PickWhat {
    pub const ALL: [PickWhat; 3] = [Self::ThingsAndGround, Self::ThingsOnly, Self::GroundOnly];

    pub fn label(self) -> &'static str {
        match self {
            Self::ThingsAndGround => "Things and ground",
            Self::ThingsOnly => "Things only",
            Self::GroundOnly => "Ground only",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::ThingsAndGround => {
                "The box picks objects and the ground under it, so a hill copies with its trees."
            }
            Self::ThingsOnly => "The box picks objects and leaves the ground out.",
            Self::GroundOnly => "The box picks the ground and leaves objects out.",
        }
    }

    fn things(self) -> bool {
        self != Self::GroundOnly
    }

    fn ground(self) -> bool {
        self != Self::ThingsOnly
    }
}

/// The Select tool's own state.
#[derive(Default)]
pub struct SelectTool {
    pub pick: PickWhat,
    pub paste_options: PasteOptions,
    /// True while a paste follows the mouse, waiting for a click.
    pub pasting: bool,
    /// Where the box drag started, in screen points.
    drag_from: Option<Pos2>,
}

impl EditorApp {
    /// Every system with selectable things. Add yours here.
    fn item_sources(&self) -> Vec<&dyn SceneItems> {
        vec![&self.scatter.placements]
    }

    /// The same as `item_sources`, for pasting. Add yours here too.
    fn item_sources_mut<R>(
        &mut self,
        f: impl FnOnce(&mut Heightmap, &mut PaintLayers, &mut [&mut dyn SceneItems]) -> R,
    ) -> R {
        let Self {
            terrain,
            paint,
            scatter,
            ..
        } = self;
        f(terrain, paint, &mut [&mut scatter.placements])
    }

    /// One undo snapshot of everything a paste can change. Systems with
    /// pasteable things add their own part here.
    /// `at` is where the copy's middle goes; only the chunks the pasted
    /// ground covers are kept.
    fn snapshot_for_paste(&self, clip: &Clipboard, at: Vec2) -> Snapshot {
        let mut before = Snapshot::selection(self.selection.clone());
        if let Some(g) = &clip.ground {
            let mut patch = TerrainPatch::new(&self.terrain, &self.paint);
            if let Some(rect) = paste_rect(g, &self.terrain, at) {
                patch.capture_heights(&self.terrain, rect);
                patch.capture_paint(&self.paint, rect);
            }
            before.terrain = Some(patch);
        }
        if !clip.items.is_empty() {
            before.objects = Some(self.scatter.placements.clone());
        }
        before
    }

    fn item_positions(&self) -> Vec<(ItemId, Vec3)> {
        self.item_sources()
            .into_iter()
            .flat_map(|src| {
                let kind = src.kind();
                src.positions(&self.terrain)
                    .into_iter()
                    .map(move |(id, p)| (ItemId { kind, id }, p))
            })
            .map(|(item, p)| (item, self.timeline_moved(item).unwrap_or(p)))
            .collect()
    }

    /// Where the Timeline shows an object right now, if it moves it.
    fn timeline_moved(&self, item: ItemId) -> Option<Vec3> {
        if item.kind != ItemKind::Object {
            return None;
        }
        let m = self
            .scatter
            .timeline_moves
            .iter()
            .find(|m| m.id == item.id)?;
        Some(Vec3::new(m.x, self.terrain.sample(m.x, m.z) - m.sink, m.z))
    }

    /// Change the selection as one undo step. Does nothing if it is the same.
    pub fn set_selection(&mut self, new: Selection, label: String) {
        if new == self.selection {
            self.message = format!(
                "The selection did not change: {}.",
                self.selection.describe()
            );
            return;
        }
        let old = std::mem::replace(&mut self.selection, new);
        self.history.push(label.clone(), Snapshot::selection(old));
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    pub fn select_nothing(&mut self) {
        if !self.selection.is_empty() {
            self.set_selection(Selection::default(), "Selected nothing".into());
        }
    }

    pub fn copy_selection(&mut self, ctx: &egui::Context) {
        let clip = Clipboard::copy(
            &self.selection,
            &self.terrain,
            Some(&self.paint),
            &self.item_sources(),
        );
        let Some(clip) = clip else {
            self.message = "Nothing is selected, so nothing was copied. Drag a box with the Select tool first.".into();
            return;
        };
        let what = clip.describe();
        let old = self.clipboard.replace(clip);
        self.history
            .push(format!("Copied {what}"), Snapshot::clipboard(old));
        self.message = format!("Copied {what}. Ctrl+V pastes it.");
        // Text on the system clipboard, so Ctrl+V reaches the editor.
        ctx.copy_text(format!("TerraForge: {what}"));
    }

    pub fn start_paste(&mut self) {
        if self.preview.is_some() {
            self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            return;
        }
        match self.clipboard.as_ref().map(|c| c.describe()) {
            None => {
                self.message =
                    "Nothing has been copied yet. Select something and press Ctrl+C first.".into()
            }
            Some(what) => {
                // Paste lives with the Select tool in Scene mode.
                self.set_mode(Mode::Scene);
                self.tool = Tool::Select;
                self.select.pasting = true;
                self.message = format!(
                    "Pasting {what}. Click on the ground to place it. Esc cancels. You can undo this."
                );
            }
        }
    }

    pub fn cancel_paste(&mut self) {
        if self.select.pasting {
            self.select.pasting = false;
            self.message = "Stopped pasting. Nothing changed.".into();
        }
    }

    pub(crate) fn place_paste(&mut self, at: Vec2) {
        let Some(clip) = self.clipboard.clone() else {
            return;
        };
        let before = self.snapshot_for_paste(&clip, at);
        let rect = clip
            .ground
            .as_ref()
            .and_then(|g| paste_rect(g, &self.terrain, at));
        let opts = self.select.paste_options;
        let result = self.item_sources_mut(|terrain, paint, sources| {
            clip.paste(at, terrain, Some(paint), sources, opts)
        });
        let what = clip.describe();
        self.selection = result.selection;
        let mut before = before;
        if clip.ground.is_some() {
            self.biomes_follow(&mut before);
        }
        self.history.push(format!("Pasted {what}"), before);
        if clip.ground.is_some() {
            if let Some(rect) = rect {
                self.terrain_view.mark_area(rect, true);
            }
            // Plants stand on the ground, so they follow the pasted heights.
            self.foliage_cache.mark_all();
        }
        if clip.ground.is_some() || !clip.items.is_empty() {
            // Objects stand on the ground, so pasted ground moves them too.
            self.scatter.objects_dirty = true;
        }
        self.select.pasting = false;
        self.message = format!("Pasted {what}. It is selected now. Ctrl+Z undoes it.");
        if result.ground_points_outside > 0 {
            self.message
                .push_str(" Part of the ground was past the edge of the terrain and was left out.");
        }
    }

    /// Mouse input for the Select tool and for placing a paste.
    pub fn select_input(&mut self, ui: &egui::Ui, response: &egui::Response, aspect: f32) {
        // While a terrain preview waits for Apply or Cancel, the ground it
        // shows is not real yet, so nothing is selected or pasted.
        if self.preview.is_some() {
            if self.tool == Tool::Select && response.clicked_by(PointerButton::Primary) {
                self.message = "Apply or cancel the preview first (Enter or Esc).".into();
            }
            return;
        }
        if self.select.pasting {
            if response.clicked_by(PointerButton::Primary) {
                match self.hover_hit {
                    Some(hit) => self.place_paste(Vec2::new(hit.x, hit.z)),
                    None => {
                        self.message = "Point at the ground to choose where the paste goes.".into()
                    }
                }
            }
            return;
        }
        if self.tool != Tool::Select {
            return;
        }
        let rect = response.rect;
        let uv = |p: Pos2| {
            Vec2::new(
                (p.x - rect.min.x) / rect.width(),
                (p.y - rect.min.y) / rect.height(),
            )
        };
        let how = ui.input(|i| {
            if i.modifiers.shift {
                Combine::Add
            } else if i.modifiers.command {
                Combine::Remove
            } else {
                Combine::Replace
            }
        });
        let screen_box = |a: Vec2, b: Vec2| {
            ScreenBox::new(
                self.camera.view_projection(aspect),
                self.camera.position,
                a,
                b,
            )
        };

        if response.drag_started_by(PointerButton::Primary) {
            self.select.drag_from = ui.input(|i| i.pointer.press_origin());
        }
        if response.drag_stopped_by(PointerButton::Primary)
            && let (Some(from), Some(to)) = (
                self.select.drag_from.take(),
                response.interact_pointer_pos(),
            )
        {
            let sb = screen_box(uv(from), uv(to));
            let positions = self.item_positions();
            let mut pick = Selection::default();
            if self.select.pick.things() {
                for kind in tf_select::ItemKind::ALL {
                    let found = sb.pick_items(&self.terrain, &of_kind(&positions, kind));
                    pick.items
                        .extend(found.into_iter().map(|id| ItemId { kind, id }));
                }
            }
            if self.select.pick.ground() {
                pick.ground = sb.pick_ground(&self.terrain);
            }
            self.apply_pick(pick, how);
        } else if response.clicked_by(PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
        {
            // A click without dragging: the thing under the mouse, or nothing.
            let sb = screen_box(Vec2::ZERO, Vec2::ONE);
            let mut pick = Selection::default();
            if self.select.pick.things() {
                let positions = self.item_positions();
                for kind in tf_select::ItemKind::ALL {
                    let near = sb.nearest_item(
                        &self.terrain,
                        &of_kind(&positions, kind),
                        uv(at),
                        CLICK_RADIUS,
                        aspect,
                    );
                    if let Some(id) = near {
                        pick.items.insert(ItemId { kind, id });
                    }
                }
            }
            if pick.is_empty() && how != Combine::Replace {
                return; // Shift or Ctrl click on empty ground changes nothing.
            }
            self.apply_pick(pick, how);
        }
    }

    fn apply_pick(&mut self, pick: Selection, how: Combine) {
        let what = pick.describe();
        let label = match how {
            Combine::Replace if pick.is_empty() => "Selected nothing".to_string(),
            Combine::Replace => format!("Selected {what}"),
            Combine::Add => format!("Added {what} to the selection"),
            Combine::Remove => format!("Took {what} out of the selection"),
        };
        let mut new = self.selection.clone();
        new.combine(pick, how);
        self.set_selection(new, label);
    }

    /// Draws the box being dragged, the selection, and the paste preview
    /// over the 3D view.
    pub fn draw_selection(&self, ui: &egui::Ui, rect: egui::Rect, aspect: f32) {
        let painter = ui.painter_at(rect);
        let accent = ui.visuals().hyperlink_color;
        let screen = ScreenBox::new(
            self.camera.view_projection(aspect),
            self.camera.position,
            Vec2::ZERO,
            Vec2::ONE,
        );
        let to_screen = |p: Vec3| {
            screen
                .project(p)
                .map(|uv| rect.min + egui::vec2(uv.x * rect.width(), uv.y * rect.height()))
        };
        let on_ground = |p: Vec2| Vec3::new(p.x, self.terrain.sample(p.x, p.y) + 0.15, p.y);
        let draw_lines = |segs: &[Segment], colour: egui::Color32| {
            for [a, b] in segs {
                if let (Some(a), Some(b)) = (to_screen(on_ground(*a)), to_screen(on_ground(*b))) {
                    painter.line_segment([a, b], Stroke::new(2.0, colour));
                }
            }
        };
        // A light tint over ground points, one square of `cell` metres each.
        // Big areas are tinted in coarser squares so drawing stays quick.
        let draw_tint = |centres: Vec<Vec2>, cell: f32, colour: egui::Color32| {
            let step = ((centres.len() as f32 / 8000.0).sqrt().ceil() as i64).max(1);
            let h = cell * 0.5 * step as f32;
            let mut mesh = egui::Mesh::default();
            for c in centres {
                let g = (c / cell).round();
                if (g.x as i64).rem_euclid(step) != 0 || (g.y as i64).rem_euclid(step) != 0 {
                    continue;
                }
                let corners = [(-h, -h), (h, -h), (h, h), (-h, h)]
                    .map(|(dx, dz)| to_screen(on_ground(c + Vec2::new(dx, dz))));
                if let [Some(a), Some(b), Some(c), Some(d)] = corners {
                    let i = mesh.vertices.len() as u32;
                    for p in [a, b, c, d] {
                        mesh.colored_vertex(p, colour);
                    }
                    mesh.add_triangle(i, i + 1, i + 2);
                    mesh.add_triangle(i, i + 2, i + 3);
                }
            }
            painter.add(mesh);
        };

        // What is selected: a tint and a line round the ground, a ring round
        // each thing.
        if let Some(area) = &self.selection.ground {
            let s = area.spacing;
            let centres = area
                .points()
                .map(|(x, z)| Vec2::new(x as f32, z as f32) * s)
                .collect();
            draw_tint(centres, s, accent.gamma_multiply(0.2));
            draw_lines(&area.outline(), accent);
        }
        if !self.selection.items.is_empty() {
            for (id, p) in self.item_positions() {
                if self.selection.items.contains(&id)
                    && let Some(s) = to_screen(p)
                {
                    painter.circle_stroke(s, 8.0, Stroke::new(2.0, accent));
                }
            }
        }

        // The box being dragged.
        if let (Some(from), Some(to)) = (
            self.select.drag_from,
            ui.input(|i| i.pointer.interact_pos()),
        ) {
            let r = egui::Rect::from_two_pos(from, to);
            painter.rect_filled(r, 0.0, accent.gamma_multiply(0.12));
            painter.rect_stroke(r, 0.0, Stroke::new(1.5, accent), egui::StrokeKind::Inside);
        }

        // Paste preview, in the same warning colour as "Pasting now": a tint
        // and outline on the ground and a ring for each thing where it would land.
        if self.select.pasting
            && let (Some(clip), Some(hit)) = (&self.clipboard, self.hover_hit)
        {
            let ghost = ui.visuals().warn_fg_color;
            let at = Vec2::new(hit.x, hit.z);
            let ts = self.terrain.spacing();
            if let Some(g) = &clip.ground {
                draw_tint(g.points_at(ts, at), ts, ghost.gamma_multiply(0.2));
                draw_lines(&g.outline_at(ts, at), ghost);
            }
            for (_, p) in clip.item_positions_at(at) {
                if let Some(s) = to_screen(on_ground(p)) {
                    painter.circle_stroke(s, 6.0, Stroke::new(2.0, ghost));
                }
            }
        }
    }

    /// The Select tool's part of the tools panel.
    pub fn selection_panel(&mut self, ui: &mut egui::Ui) {
        // What you need right now: what is picked, and what you can do with it.
        ui_kit::heading(ui, Kind::Start, "Selection");
        let selected = if self.selection.is_empty() {
            "Nothing selected.".to_string()
        } else {
            format!("Selected: {}.", self.selection.describe())
        };
        ui.label(selected);
        ui.label(
            RichText::new("Drag a box over the 3D view. Shift adds to the selection, Ctrl takes away. Click empty ground to select nothing.")
                .italics(),
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let has_sel = !self.selection.is_empty();
            if ui
                .add_enabled(has_sel, egui::Button::new("Copy")).disabled_note("Select something first.")
                .note("Copy: takes a copy of what is selected. Key: Ctrl+C")
                .clicked()
            {
                self.copy_selection(ui.ctx());
            }
            if ui
                .add_enabled(self.clipboard.is_some() && !self.select.pasting, egui::Button::new("Paste")).disabled_note("Copy something first (Ctrl+C), or finish placing the copy you are pasting.")
                .note("Paste: shows the copy under the mouse; click the ground to place it. Key: Ctrl+V")
                .clicked()
            {
                self.start_paste();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Select nothing")).disabled_note("Nothing is selected.")
                .note("Select nothing: clears the selection. You can undo this. Key: Esc")
                .clicked()
            {
                self.select_nothing();
            }
        });
        match &self.clipboard {
            Some(clip) => ui.label(format!("Copied: {}.", clip.describe())),
            None => ui.label(RichText::new("Copied: nothing yet.").weak()),
        };
        if self.select.pasting {
            ui.label(
                RichText::new(
                    "Pasting now. Click on the ground to place it. Esc cancels. You can undo this.",
                )
                .color(ui.visuals().warn_fg_color),
            );
            if ui
                .button("Stop pasting")
                .note("Stop pasting: nothing changes. Key: Esc")
                .clicked()
            {
                self.cancel_paste();
            }
        }
        ui.add_space(6.0);

        let sections = Sections::new("selection");
        let summary = self.select.pick.label().to_string();
        sections.show(ui, "pick", Kind::Parts, "What a box picks", summary, |ui| {
            ui.label(RichText::new("You only get what you can see inside the box.").weak());
            for p in PickWhat::ALL {
                ui.radio_value(&mut self.select.pick, p, p.label())
                    .note(p.help());
            }
        });
        if self.clipboard.as_ref().is_some_and(|c| c.ground.is_some()) {
            let o = &self.select.paste_options;
            let summary = format!("{}, soft edge {:.0} m", o.heights.label(), o.soft_edge_m);
            sections.show(ui, "paste", Kind::Shape, "Pasted ground", summary, |ui| {
                ui.label("Pasted ground height")
                    .note("How high the pasted ground sits where you put it.");
                for h in PasteHeights::ALL {
                    ui.radio_value(&mut self.select.paste_options.heights, h, h.label())
                        .note(h.help());
                }
                ui.label("Soft edge (m)");
                ui.add(egui::Slider::new(&mut self.select.paste_options.soft_edge_m, 0.0..=20.0))
                    .note("Soft edge: how many metres in from the edge the pasted ground fades into the ground that was there. 0 = a hard edge.");
            });
        }
    }

    /// Status bar hint for the Select tool.
    pub fn select_hint(&self) -> &'static str {
        if self.select.pasting {
            "Left click: place the copy   Esc: stop pasting   Right mouse + W A S D: fly"
        } else {
            "Left drag: select   Shift: add   Ctrl: take away   Ctrl+C: copy   Ctrl+V: paste   Esc: select nothing"
        }
    }

    /// Ctrl+C, Ctrl+V and Esc. Ctrl+C and Ctrl+V arrive as copy and paste
    /// events rather than key presses.
    pub fn select_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return; // typing in a text field: copy and paste are for the text
        }
        let (copy, paste, esc) = ctx.input(|i| {
            let copy = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            let paste = i.events.iter().any(|e| {
                matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_))
                    || matches!(e, egui::Event::Key { key: egui::Key::V, pressed: true, modifiers, .. } if modifiers.command)
            });
            (copy, paste, i.key_pressed(egui::Key::Escape))
        });
        if copy {
            self.copy_selection(ctx);
        }
        if paste {
            self.start_paste();
        }
        // Esc first cancels a terrain preview or half-built ramp (see
        // handle_shortcuts); only then does it reach selecting.
        if esc
            && self.preview.is_none()
            && self.ramp_start.is_none()
            && self.chars.preview.is_none()
        {
            if self.select.pasting {
                self.cancel_paste();
            } else if self.mode == Mode::Animate {
                // Animate picks the character and objects as Model mode does (P14).
                if matches!(
                    self.tool,
                    Tool::Select | Tool::Move | Tool::Turn | Tool::Resize
                ) {
                    self.animate_pick_nothing();
                }
            } else if self.tool == Tool::Select {
                self.select_nothing();
            }
        }
    }
}

/// Positions of one kind of thing, keyed by its own id.
fn of_kind(positions: &[(ItemId, Vec3)], kind: tf_select::ItemKind) -> Vec<(u64, Vec3)> {
    positions
        .iter()
        .filter(|(i, _)| i.kind == kind)
        .map(|(i, p)| (i.id, *p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain_view::tests::{editor, set_terrain};

    #[test]
    fn paste_undo_stores_only_touched_chunks() {
        let mut a = editor("paste_bytes");
        set_terrain(&mut a, Heightmap::flat(2049, 2049, 1.0));
        // A bump: the edge of the copied area stays at 0.
        for z in 102..108 {
            for x in 102..108 {
                a.terrain.set(x, z, 5.0);
            }
        }
        a.selection = Selection {
            ground: Some(tf_select::GroundArea::rect(100, 100, 10, 10, 1.0)),
            ..Default::default()
        };
        a.clipboard = Clipboard::copy(&a.selection, &a.terrain, Some(&a.paint), &a.item_sources());
        assert!(a.clipboard.is_some());
        let (h0, p0) = (a.terrain.clone(), a.paint.clone());
        let before = a.history.terrain_bytes();
        a.place_paste(Vec2::new(1000.0, 1000.0));
        assert!(a.terrain != h0, "the paste changed the ground");
        assert_eq!(a.history.terrain_bytes() - before, 49_152);
        a.undo();
        assert!(a.terrain == h0, "undo gives the ground back");
        assert!(a.paint == p0, "undo gives the paint back");
    }
}
