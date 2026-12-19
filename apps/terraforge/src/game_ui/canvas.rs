//! The Menus and HUD canvas in the Viewport region: the open screen at the
//! size of the preview screen, where elements are picked, moved and resized,
//! and Try it, where buttons work. Also the tool options strip and keys.

use eframe::egui::{
    self, Color32, Key, Modifiers, RichText, Sense, Stroke, StrokeKind, pos2, vec2,
};
use tf_ui::model::{Axis, Kind};
use tf_ui::{Input, Laid, Nav, PREVIEWS, UiRun, lay_out};

use super::draw::{self, EguiMeasure, States, To};
use super::{Drag, SNAP};
use crate::app::EditorApp;
use crate::help::Note;

/// Size of the resize handle, in points.
const HANDLE: f32 = 12.0;

impl EditorApp {
    pub fn game_ui_tool_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.label("Look at it on");
            let g = &mut self.game_ui;
            let current = PREVIEWS[g.preview.min(PREVIEWS.len() - 1)];
            egui::ComboBox::from_id_salt("game_ui_preview")
                .selected_text(current.label())
                .show_ui(ui, |ui| {
                    for (i, p) in PREVIEWS.iter().enumerate() {
                        ui.selectable_value(&mut g.preview, i, p.label());
                    }
                })
                .response
                .note("Shows the screen as it looks on this kind of screen. Changes nothing in the game.");
            let scale = g.doc.scaling.scale(current.size, 1.0);
            ui.label(RichText::new(format!("Sizes × {scale:.2} here")).weak())
                .note("How much bigger or smaller everything is on this screen than at the reference size, from Screen size in the Inspector.");
            ui.separator();
            let trying = g.trying.is_some();
            if ui
                .add(egui::Button::selectable(trying, "Try it"))
                .note("Buttons, sliders and toggles work on the canvas, and what they do is written here. Game rules don't run until you press Play.")
                .clicked()
            {
                if trying {
                    g.trying = None;
                    g.said.clear();
                } else {
                    let mut run = UiRun::new(&g.doc);
                    if let Some(name) = g.current().map(|s| s.name.clone()) {
                        run.show(&g.doc, &name);
                    }
                    g.trying = Some(run);
                    g.said.clear();
                    g.drag = None;
                }
            }
            ui.checkbox(&mut g.snap, "Snap to 8 px")
                .note("Moving and resizing go in steps of 8 pixels. Hold Ctrl while dragging to place it freely.");
            if let Some(last) = g.said.last() {
                ui.separator();
                ui.label(RichText::new(last).strong());
            }
        });
    }

    pub fn game_ui_canvas(&mut self, ui: &mut egui::Ui) {
        let full = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(full, Sense::click_and_drag());
        let painter = ui.painter_at(full);
        painter.rect_filled(full, 0.0, ui.visuals().extreme_bg_color);
        if self.game_ui.current().is_none() {
            painter.text(
                full.center(),
                egui::Align2::CENTER_CENTER,
                "Add a ready-made screen on the left (Main menu or HUD are good starts), or a blank one.",
                egui::FontId::proportional(15.0),
                ui.visuals().weak_text_color(),
            );
            return;
        }
        let preview = PREVIEWS[self.game_ui.preview.min(PREVIEWS.len() - 1)];
        let [w, h] = preview.size;
        let k = ((full.width() - 40.0) / w)
            .min((full.height() - 40.0) / h)
            .max(0.01);
        let frame = egui::Rect::from_center_size(full.center(), vec2(w * k, h * k));
        // A calm stand-in for the game behind the screen.
        painter.rect_filled(frame, 4.0, Color32::from_rgb(52, 64, 78));
        let horizon = egui::Rect::from_min_max(pos2(frame.left(), frame.center().y), frame.max);
        painter.rect_filled(horizon, 4.0, Color32::from_rgb(58, 74, 62));
        let to = To {
            origin: frame.min,
            k,
        };
        let ctx = ui.ctx().clone();
        let measure = EguiMeasure { ctx: &ctx, k };
        let p = painter.with_clip_rect(frame);
        let doc_view = tf_ui::Rect::new(0.0, 0.0, w, h);
        let safe = self.game_ui.doc.scaling.safe(doc_view);
        if self.game_ui.doc.scaling.safe_margin > 0.0 {
            p.rect_stroke(
                to.rect(safe),
                0.0,
                Stroke::new(1.0, Color32::from_white_alpha(50)),
                StrokeKind::Inside,
            );
        }

        if let Some(mut run) = self.game_ui.trying.take() {
            self.try_it_frame(ui, &response, &p, to, safe, &mut run, &measure);
            self.game_ui.trying = Some(run);
            return;
        }

        let g = &self.game_ui;
        let scale = g.doc.scaling.scale([w, h], 1.0);
        let screen = &g.doc.screens[g.screen];
        let laid = lay_out(screen, safe, scale, &measure);
        let bars: std::collections::BTreeMap<String, f32> = tf_ui::model::walk(&screen.elements)
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Bar(b) => Some((b.value.trim().to_lowercase(), b.max * 0.7)),
                _ => None,
            })
            .collect();
        let sample = |n: &str| bars.get(&n.trim().to_lowercase()).copied();
        draw::draw_screen(
            &p,
            screen,
            &laid,
            to,
            &sample,
            States {
                picked: g.picked,
                editing: true,
                ..States::default()
            },
            &measure,
        );
        self.canvas_marks(&p, &laid, to);
        self.canvas_input(ui, &response, &laid, to);
    }

    /// Anchor marks and the resize handle for the picked element.
    fn canvas_marks(&self, p: &egui::Painter, laid: &Laid, to: To) {
        let g = &self.game_ui;
        let (Some(id), Some(e)) = (g.picked, g.picked_element()) else {
            return;
        };
        let Some(item) = laid.item(id) else { return };
        let parent = laid.parent_rect(id);
        let accent = Color32::from_rgb(0xE0, 0xB9, 0x6A);
        if !item.in_group {
            let ends = |a: usize| -> Vec<f32> {
                let (s, l) = parent.axis(a);
                match *e.place.axis(a) {
                    Axis::Stick { at, .. } => vec![s + at * l],
                    Axis::Stretch { from, to, .. } => vec![s + from * l, s + to * l],
                }
            };
            for x in ends(0) {
                for y in ends(1) {
                    let c = to.pos([x, y]);
                    let d = 6.0;
                    let pts = vec![
                        c + vec2(0.0, -d),
                        c + vec2(d, 0.0),
                        c + vec2(0.0, d),
                        c + vec2(-d, 0.0),
                    ];
                    p.add(egui::Shape::convex_polygon(
                        pts,
                        accent,
                        Stroke::new(1.0, Color32::BLACK),
                    ));
                }
            }
        }
        let r = to.rect(item.rect);
        let handle = egui::Rect::from_center_size(r.max, vec2(HANDLE, HANDLE));
        p.rect_filled(handle, 2.0, Color32::from_rgb(0x6F, 0xA8, 0xDC));
        p.rect_stroke(
            handle,
            2.0,
            Stroke::new(1.0, Color32::BLACK),
            StrokeKind::Inside,
        );
    }

    fn canvas_input(&mut self, ui: &egui::Ui, response: &egui::Response, laid: &Laid, to: To) {
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        let ctrl = ui.input(|i| i.modifiers.command);
        if (response.drag_started_by(egui::PointerButton::Primary) || response.clicked())
            && let Some(pt) = response.interact_pointer_pos()
        {
            {
                let g = &mut self.game_ui;
                let at = to.back(pt);
                // The resize handle of the picked element comes first.
                let on_handle = g.picked.and_then(|id| laid.item(id)).is_some_and(|it| {
                    egui::Rect::from_center_size(to.rect(it.rect).max, vec2(HANDLE, HANDLE))
                        .contains(pt)
                });
                let hit = if on_handle {
                    g.picked
                } else {
                    laid.items
                        .iter()
                        .rev()
                        .find(|it| it.rect.contains(at))
                        .map(|it| it.id)
                };
                g.picked = hit;
                if response.drag_started_by(egui::PointerButton::Primary)
                    && let Some(id) = hit
                    && let Some(it) = laid.item(id)
                {
                    if it.in_group && !on_handle {
                        self.message = "A Row, Column or Grid places this. Use Up and Down in the list to change its place, or drag its corner to resize it.".into();
                    } else {
                        g.drag = Some(Drag {
                            id,
                            resize: on_handle,
                            from: at,
                            start: it.rect,
                        });
                    }
                }
            }
        }
        if let (Some(d), Some(pt)) = (self.game_ui.drag, pointer)
            && response.dragged_by(egui::PointerButton::Primary)
        {
            let now = to.back(pt);
            let (dx, dy) = (now[0] - d.from[0], now[1] - d.from[1]);
            let parent = laid.parent_rect(d.id);
            let scale = laid.scale;
            let in_group = laid.item(d.id).is_some_and(|i| i.in_group);
            let step = if self.game_ui.snap && !ctrl {
                SNAP * scale
            } else {
                0.0
            };
            let snap = |v: f32, origin: f32| {
                if step > 0.0 {
                    origin + ((v - origin) / step).round() * step
                } else {
                    v
                }
            };
            let mut r = d.start;
            if d.resize {
                r.w = (snap(d.start.right() + dx, parent.x) - r.x).max(4.0 * scale);
                r.h = (snap(d.start.bottom() + dy, parent.y) - r.y).max(4.0 * scale);
            } else {
                r.x = snap(d.start.x + dx, parent.x);
                r.y = snap(d.start.y + dy, parent.y);
            }
            let g = &mut self.game_ui;
            if let Some(e) = g.picked_mut() {
                for a in 0..2 {
                    let axis = e.place.axis_mut(a);
                    if in_group {
                        if let Axis::Stick { size, .. } = axis {
                            *size = (r.axis(a).1 / scale.max(1e-4) * 10.0).round() / 10.0;
                        }
                    } else {
                        *axis = axis.land_on(r.axis(a), parent.axis(a), scale);
                    }
                }
                let name = e.name.clone();
                g.label(if d.resize {
                    format!("Resized {name}")
                } else {
                    format!("Moved {name}")
                });
            }
        }
        if response.drag_stopped() {
            self.game_ui.drag = None;
        }
        if response.hovered()
            && let Some(pt) = response.hover_pos()
        {
            let at = to.back(pt);
            let g = &self.game_ui;
            let over_handle = g.picked.and_then(|id| laid.item(id)).is_some_and(|it| {
                egui::Rect::from_center_size(to.rect(it.rect).max, vec2(HANDLE, HANDLE))
                    .contains(pt)
            });
            if over_handle {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            } else if laid.items.iter().any(|it| it.rect.contains(at)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
    }

    /// Try it: the shown screens work as in the game, without game rules.
    #[allow(clippy::too_many_arguments)]
    fn try_it_frame(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        p: &egui::Painter,
        to: To,
        safe: tf_ui::Rect,
        run: &mut UiRun,
        measure: &EguiMeasure,
    ) {
        let g = &mut self.game_ui;
        let preview = PREVIEWS[g.preview.min(PREVIEWS.len() - 1)];
        let own = |_: &str| None;
        let scale = g.doc.scaling.scale(preview.size, run.ui_scale(&own));
        let laid: Vec<(usize, Laid)> = run
            .order(&g.doc)
            .into_iter()
            .map(|i| (i, lay_out(&g.doc.screens[i], safe, scale, measure)))
            .collect();
        let input = ui.input(|i| Input {
            pointer: i
                .pointer
                .hover_pos()
                .filter(|_| response.hovered())
                .map(|pt| to.back(pt)),
            down: i.pointer.primary_down() && response.hovered(),
            went_down: i.pointer.primary_pressed() && response.hovered(),
            went_up: i.pointer.primary_released() && response.hovered(),
            nav: Nav {
                up: i.key_pressed(Key::ArrowUp),
                down: i.key_pressed(Key::ArrowDown),
                left: i.key_pressed(Key::ArrowLeft),
                right: i.key_pressed(Key::ArrowRight),
                press: i.key_pressed(Key::Enter) || i.key_pressed(Key::Space),
            },
        });
        let out = run.frame(&g.doc, &laid, &input, &own);
        for line in out.said {
            g.said.push(line);
        }
        for m in out.messages {
            g.said.push(format!("Sent the message {m}"));
        }
        if out.stop {
            g.said.push("Play would stop here.".into());
        }
        if g.said.len() > 40 {
            let cut = g.said.len() - 40;
            g.said.drain(..cut);
        }
        let values = |n: &str| run.value(n);
        let st = States {
            hover: run.hovered(),
            held: run.held(),
            focus: run.focused(),
            ..States::default()
        };
        // Lay out again: a press may have shown or hidden screens.
        for i in run.order(&g.doc) {
            let l = lay_out(&g.doc.screens[i], safe, scale, measure);
            draw::draw_screen(p, &g.doc.screens[i], &l, to, &values, st, measure);
        }
        if run.order(&g.doc).is_empty() {
            p.text(
                to.rect(safe).center(),
                egui::Align2::CENTER_CENTER,
                "Every screen is hidden now. Turn Try it off and on to start again.",
                egui::FontId::proportional(15.0),
                Color32::from_gray(200),
            );
        }
        if run.hovered().is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    /// Keys in Menus and HUD mode: Delete, Ctrl+D, and arrows to nudge.
    pub fn game_ui_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() || self.game_ui.trying.is_some() {
            return;
        }
        let (del, dup, nudge) = ctx.input_mut(|i| {
            let del = i.consume_key(Modifiers::NONE, Key::Delete)
                || i.consume_key(Modifiers::NONE, Key::Backspace);
            let dup = i.consume_key(Modifiers::COMMAND, Key::D);
            let big = if i.modifiers.shift { 10.0 } else { 1.0 };
            let mut n = [0.0f32; 2];
            for (key, d) in [
                (Key::ArrowLeft, [-1.0, 0.0]),
                (Key::ArrowRight, [1.0, 0.0]),
                (Key::ArrowUp, [0.0, -1.0]),
                (Key::ArrowDown, [0.0, 1.0]),
            ] {
                if i.consume_key(Modifiers::NONE, key) || i.consume_key(Modifiers::SHIFT, key) {
                    n[0] += d[0] * big;
                    n[1] += d[1] * big;
                }
            }
            (del, dup, n)
        });
        if del {
            self.game_ui.delete_picked();
        }
        if dup {
            self.game_ui.duplicate_picked();
        }
        if nudge != [0.0, 0.0] {
            let g = &mut self.game_ui;
            if let Some(e) = g.picked_mut() {
                for (a, d) in nudge.into_iter().enumerate() {
                    match e.place.axis_mut(a) {
                        Axis::Stick { pos, .. } => *pos += d,
                        Axis::Stretch {
                            start_gap, end_gap, ..
                        } => {
                            *start_gap += d;
                            *end_gap -= d;
                        }
                    }
                }
                let name = e.name.clone();
                g.label(format!("Moved {name}"));
            }
        }
    }
}
