//! The bottom panel in Characters mode: the keys of the clip being edited,
//! one row per bone, or its curves. Keys for whole objects and cameras stay
//! in the Timeline in Animate mode.

use super::clip_edit::{FPS, KeyDrag, KeyDragWhat, SheetView};
use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::layout::Mode;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};
use tf_anim::keys::{self, Channel, KeySel, Part, SAME_TIME};
use tf_anim::{Clip, Interpolation, Skeleton, Track};

const NAMES_WIDTH: f32 = 180.0;
const RULER: f32 = 20.0;
const ROW: f32 = 22.0;
const RIGHT_MARGIN: f32 = 24.0;
/// How close, in screen points, a press must be to grab a key.
const GRAB: f32 = 7.0;

/// Axis colours, always shown with the axis named in words.
const AXIS: [Color32; 3] = [
    Color32::from_rgb(222, 110, 100),
    Color32::from_rgb(120, 190, 110),
    Color32::from_rgb(110, 150, 230),
];

/// One curve as drawn: its channel, the line and the key dots.
type CurveLine = (Channel, Vec<(f32, f32)>, Vec<keys::CurveKey>);

/// Seconds to x across the key lanes.
#[derive(Clone, Copy)]
struct Lanes {
    left: f32,
    right: f32,
    length: f32,
}

impl Lanes {
    fn x(&self, t: f32) -> f32 {
        self.left + (t / self.length.max(1e-3)).clamp(0.0, 1.0) * (self.right - self.left)
    }
    fn time(&self, x: f32) -> f32 {
        ((x - self.left) / (self.right - self.left).max(1.0)).clamp(0.0, 1.0) * self.length
    }
}

/// The shape of the key at `time` on a track (its turn key, else position).
fn shape_at(track: &Track, time: f32) -> Interpolation {
    let own = track.interpolation;
    let near = |t: f32| (t - time).abs() < SAME_TIME;
    track
        .rotation
        .iter()
        .find(|k| near(k.time))
        .map(|k| k.shape.unwrap_or(own))
        .or_else(|| {
            track
                .translation
                .iter()
                .find(|k| near(k.time))
                .map(|k| k.shape.unwrap_or(own))
        })
        .unwrap_or(own)
}

/// A key mark: diamond for most shapes, square for "hold then jump".
fn key_mark(painter: &egui::Painter, at: Pos2, shape: Interpolation, fill: Color32, edge: Color32) {
    let r = 5.0;
    if shape == Interpolation::Step {
        painter.rect(
            Rect::from_center_size(at, Vec2::splat(r * 1.6)),
            CornerRadius::ZERO,
            fill,
            Stroke::new(1.0, edge),
            StrokeKind::Middle,
        );
    } else {
        painter.add(Shape::convex_polygon(
            vec![
                at + Vec2::new(0.0, -r),
                at + Vec2::new(r, 0.0),
                at + Vec2::new(0.0, r),
                at + Vec2::new(-r, 0.0),
            ],
            fill,
            Stroke::new(1.0, edge),
        ));
    }
}

/// " m", "°" or " x" after a number.
fn unit_text(part: Part) -> String {
    match part.unit() {
        "°" => "°".to_string(),
        u => format!(" {u}"),
    }
}

/// A rounded step for value lines: 1, 2 or 5 times a power of ten.
fn nice_step(span: f32, lines: f32) -> f32 {
    let raw = (span / lines.max(1.0)).max(1e-6);
    let p = 10f32.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * p)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * p)
}

impl EditorApp {
    /// The Timeline header in Characters mode.
    pub fn clip_sheet_header(&mut self, ui: &mut egui::Ui) {
        let Some(clip) = self.edit_clip().cloned() else {
            let text = match &self.chars.preview {
                Some(super::Preview::Clip { .. }) => {
                    "A clip preview is showing. Keep it or cancel it in the Inspector to edit keys."
                }
                _ => {
                    "Pick a clip on the Play and edit clips step to see its keys here. Keys for whole objects and cameras are in Animate mode."
                }
            };
            ui.label(RichText::new(text).weak());
            if ui
                .button("Go to Animate mode")
                .on_hover_text("Shows the Animate tools. Nothing changes in the scene.")
                .clicked()
            {
                self.set_mode(Mode::Animate);
            }
            return;
        };
        ui.separator();
        ui.label(RichText::new(&clip.name).strong());
        let label = if self.chars.playing { "Pause" } else { "Play" };
        if ui
            .add(egui::Button::new(RichText::new(label).strong()).min_size(Vec2::new(64.0, 0.0)))
            .on_hover_text("Plays the clip on the character. Key: Space.")
            .clicked()
        {
            self.toggle_playing();
        }
        if ui
            .button("Previous frame")
            .on_hover_text("Moves the play head back one frame. Key: Left arrow or comma.")
            .clicked()
        {
            self.chars.playing = false;
            self.chars.time = keys::snap((self.key_time() - 1.0 / FPS).max(0.0), FPS);
        }
        if ui
            .button("Next frame")
            .on_hover_text("Moves the play head on one frame. Key: Right arrow or full stop.")
            .clicked()
        {
            self.chars.playing = false;
            self.chars.time = keys::snap((self.key_time() + 1.0 / FPS).min(clip.length), FPS);
        }
        let last = (clip.length * FPS).round() as u32;
        let frame = (self.chars.time * FPS).round() as u32;
        let fw = last.to_string().len();
        ui.label(
            RichText::new(format!(
                "{:.2} s of {:.2} s · frame {frame:>fw$} of {last}",
                self.chars.time, clip.length
            ))
            .monospace(),
        );
        ui.separator();
        let a = &mut self.chars.anim;
        ui.selectable_value(&mut a.view, SheetView::Keys, "Keys")
            .on_hover_text("One row of keys for each bone. Drag keys to move them in time.");
        ui.selectable_value(&mut a.view, SheetView::Curves, "Curves")
            .on_hover_text("The picked bone's turns or position over time. Drag a dot up or down to change a key.");
        let n = a.picked.len();
        if n > 0 {
            let s = if n == 1 { "" } else { "s" };
            ui.label(RichText::new(format!("{n} key{s} picked")).weak());
        }
    }

    /// The body of the bottom panel in Characters mode.
    pub fn anim_clip_sheet(&mut self, ui: &mut egui::Ui) {
        let (Some(clip), Some(skel)) = (
            self.edit_clip().cloned(),
            self.chars.doc.skeleton().cloned(),
        ) else {
            return;
        };
        match self.chars.anim.view {
            SheetView::Keys => {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.keys_view(ui, &clip, &skel));
            }
            SheetView::Curves => self.curves_view(ui, &clip, &skel),
        }
    }

    fn seek_clip(&mut self, t: f32) {
        self.chars.time = keys::snap(t, FPS);
        self.chars.playing = false;
    }

    /// The seconds ruler. Click or drag it to move the play head.
    fn clip_ruler(&mut self, ui: &egui::Ui, painter: &egui::Painter, top: f32, lanes: Lanes) {
        let weak = ui.visuals().weak_text_color();
        let ruler = Rect::from_min_max(
            Pos2::new(lanes.left, top),
            Pos2::new(lanes.right, top + RULER),
        );
        let r = ui
            .interact(
                ruler,
                ui.scope_id().with("clip_ruler"),
                Sense::click_and_drag(),
            )
            .on_hover_text("Click or drag to move the play head. It snaps to whole frames.");
        if (r.clicked() || r.dragged())
            && let Some(p) = r.interact_pointer_pos()
        {
            self.seek_clip(lanes.time(p.x));
        }
        // A tick every frame when there is room, numbers every 0.5 s or 1 s.
        let per_second = (lanes.right - lanes.left) / lanes.length.max(1e-3);
        let label_every = if per_second >= 120.0 {
            0.25
        } else if per_second >= 60.0 {
            0.5
        } else {
            1.0
        };
        let frames = (lanes.length * FPS).round() as u32;
        let tick_every = if per_second / FPS >= 6.0 { 1 } else { 5 };
        for f in (0..=frames).step_by(tick_every) {
            let t = f as f32 / FPS;
            let x = lanes.x(t);
            let whole = (t / label_every - (t / label_every).round()).abs() < 1e-3;
            let h = if whole { 8.0 } else { 4.0 };
            painter.line_segment(
                [
                    Pos2::new(x, ruler.bottom() - h),
                    Pos2::new(x, ruler.bottom()),
                ],
                Stroke::new(1.0, weak),
            );
            if whole {
                painter.text(
                    Pos2::new(x + 2.0, ruler.top() + 1.0),
                    Align2::LEFT_TOP,
                    format!("{t}"),
                    FontId::proportional(11.0),
                    weak,
                );
            }
        }
    }

    fn play_head(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        lanes: Lanes,
        top: f32,
        bottom: f32,
    ) {
        let accent = ui.visuals().selection.bg_fill;
        let x = lanes.x(self.chars.time);
        painter.line_segment(
            [Pos2::new(x, top), Pos2::new(x, bottom)],
            Stroke::new(2.0, accent),
        );
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(x - 6.0, top),
                Pos2::new(x + 6.0, top),
                Pos2::new(x, top + 8.0),
            ],
            accent,
            Stroke::NONE,
        ));
    }

    // ---- Keys -------------------------------------------------------------------

    fn keys_view(&mut self, ui: &mut egui::Ui, clip: &Clip, skel: &Skeleton) {
        let layer = self.key_layer();
        // Rows in skeleton order, plus the picked bone so it can be keyed.
        let mut rows: Vec<(usize, Vec<f32>)> = keys::rows(clip, layer)
            .into_iter()
            .filter_map(|(bone, times)| Some((skel.find(&bone)?, times)))
            .collect();
        if let Some(b) = self.chars.selected_bone
            && b < skel.len()
            && !rows.iter().any(|(i, _)| *i == b)
        {
            rows.push((b, Vec::new()));
        }
        rows.sort_by_key(|(i, _)| *i);
        let mut all: Vec<f32> = rows.iter().flat_map(|(_, t)| t.iter().copied()).collect();
        all.sort_by(f32::total_cmp);
        all.dedup_by(|a, b| (*a - *b).abs() < SAME_TIME);

        let width = ui.available_width();
        let height = RULER + ROW * (rows.len() + 1) as f32 + 4.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let lanes = Lanes {
            left: rect.left() + NAMES_WIDTH + 8.0,
            right: rect.right() - RIGHT_MARGIN,
            length: clip.length.max(1.0 / FPS),
        };
        let painter = ui.painter_at(rect);
        let visuals = ui.visuals().clone();
        let text = visuals.text_color();
        let weak = visuals.weak_text_color();
        let accent = visuals.selection.bg_fill;
        let strong = visuals.strong_text_color();
        let lane_fill = visuals.extreme_bg_color;
        self.clip_ruler(ui, &painter, rect.top(), lanes);

        let top = rect.top() + RULER;
        let row_y = |r: usize| top + ROW * r as f32;
        // Names: click to pick the bone.
        for r in 0..=rows.len() {
            let y = row_y(r);
            let name_rect =
                Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(NAMES_WIDTH, ROW));
            let (label, bone) = match r {
                0 => ("All keys".to_string(), None),
                _ => (skel.bones[rows[r - 1].0].label.clone(), Some(rows[r - 1].0)),
            };
            let picked = bone.is_some() && bone == self.chars.selected_bone;
            if picked {
                painter.rect_filled(
                    name_rect.shrink(1.0),
                    CornerRadius::same(3),
                    visuals.selection.bg_fill.gamma_multiply(0.35),
                );
            }
            painter.text(
                name_rect.left_center() + Vec2::new(6.0, 0.0),
                Align2::LEFT_CENTER,
                &label,
                FontId::proportional(13.0),
                if r == 0 { weak } else { text },
            );
            if let Some(b) = bone
                && ui
                    .interact(
                        name_rect,
                        ui.scope_id().with(("bone_name", b)),
                        Sense::click(),
                    )
                    .on_hover_text("Click to pick this bone.")
                    .clicked()
            {
                self.chars.selected_bone = Some(b);
            }
            let lane = Rect::from_min_max(
                Pos2::new(lanes.left, y + 2.0),
                Pos2::new(lanes.right, y + ROW - 2.0),
            );
            painter.rect_filled(lane, CornerRadius::same(3), lane_fill);
        }
        if rows.is_empty() {
            painter.text(
                Pos2::new(lanes.left + 8.0, row_y(0) + ROW * 0.5),
                Align2::LEFT_CENTER,
                "No keys yet. Pick Pose bones and drag a bone to key it at the play head.",
                FontId::proportional(12.0),
                weak,
            );
        }

        // What is under a point: the keys of a row at one time.
        let tracks = keys::tracks(clip, layer);
        let hit = |p: Pos2| -> Option<Vec<KeySel>> {
            if p.x < lanes.left - GRAB || p.y < top {
                return None;
            }
            let r = ((p.y - top) / ROW).floor() as usize;
            let times: &[f32] = match r {
                0 => &all,
                _ => &rows.get(r - 1)?.1,
            };
            let t = *times
                .iter()
                .filter(|t| (lanes.x(**t) - p.x).abs() <= GRAB)
                .min_by(|a, b| {
                    (lanes.x(**a) - p.x)
                        .abs()
                        .total_cmp(&(lanes.x(**b) - p.x).abs())
                })?;
            Some(match r {
                0 => rows
                    .iter()
                    .filter(|(_, ts)| ts.iter().any(|k| (k - t).abs() < SAME_TIME))
                    .map(|(b, _)| KeySel::new(&skel.bones[*b].name, t))
                    .collect(),
                _ => vec![KeySel::new(&skel.bones[rows[r - 1].0].name, t)],
            })
        };

        // Mouse on the lanes.
        let area = Rect::from_min_max(
            Pos2::new(lanes.left - GRAB, top),
            Pos2::new(rect.right(), rect.bottom()),
        );
        let resp = ui.interact(
            area,
            ui.scope_id().with("clip_keys"),
            Sense::click_and_drag(),
        );
        let shift = ui.input(|i| i.modifiers.shift);
        let origin = ui.input(|i| i.pointer.press_origin());
        if resp.drag_started()
            && let Some(o) = origin
        {
            match hit(o) {
                Some(keys_here) => {
                    let all_picked = keys_here.iter().all(|k| self.chars.anim.picked.contains(k));
                    if !all_picked {
                        if !shift {
                            self.chars.anim.picked.clear();
                        }
                        self.chars.anim.picked.extend(keys_here);
                    }
                    self.chars.anim.key_drag = Some(KeyDrag {
                        before: self.chars.doc.clone(),
                        clip: clip.clone(),
                        what: KeyDragWhat::Move {
                            keys: self.chars.anim.picked.clone(),
                            from: lanes.time(o.x),
                        },
                        moved: false,
                    });
                }
                None => self.chars.anim.box_from = Some((lanes.time(o.x), o.y)),
            }
        }
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.drag_keys(lanes.time(p.x), layer);
        }
        if resp.drag_stopped() {
            if let Some((t0, y0)) = self.chars.anim.box_from.take()
                && let Some(p) = resp.interact_pointer_pos()
            {
                let (ya, yb) = (y0.min(p.y), y0.max(p.y));
                let first = ((ya - top) / ROW).floor().max(0.0) as usize;
                let last = ((yb - top) / ROW).floor().max(0.0) as usize;
                let bones: Vec<String> = (first..=last)
                    .flat_map(|r| match r {
                        0 => rows
                            .iter()
                            .map(|(b, _)| skel.bones[*b].name.clone())
                            .collect::<Vec<_>>(),
                        _ => rows
                            .get(r - 1)
                            .map(|(b, _)| skel.bones[*b].name.clone())
                            .into_iter()
                            .collect(),
                    })
                    .collect();
                let found = keys::select_range(clip, layer, &bones, t0, lanes.time(p.x));
                if !shift {
                    self.chars.anim.picked.clear();
                }
                for k in found {
                    if !self.chars.anim.picked.contains(&k) {
                        self.chars.anim.picked.push(k);
                    }
                }
            }
            self.finish_key_drag();
        }
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            match hit(p) {
                Some(keys_here) => {
                    if shift {
                        for k in keys_here {
                            if let Some(n) = self.chars.anim.picked.iter().position(|x| *x == k) {
                                self.chars.anim.picked.remove(n);
                            } else {
                                self.chars.anim.picked.push(k);
                            }
                        }
                    } else {
                        self.chars.anim.picked = keys_here;
                    }
                }
                None => {
                    if !shift {
                        self.chars.anim.picked.clear();
                    }
                    self.seek_clip(lanes.time(p.x));
                }
            }
        }
        if resp.hovered() && !resp.dragged() {
            if let Some(p) = resp.hover_pos()
                && let Some(keys_here) = hit(p)
                && let Some(first) = keys_here.first()
            {
                let shape = tracks
                    .iter()
                    .find(|t| t.bone == first.bone)
                    .map_or(Interpolation::Linear, |t| shape_at(t, first.time));
                let what = if keys_here.len() == 1 {
                    skel.find(&first.bone)
                        .map_or(first.bone.clone(), |b| skel.bones[b].label.clone())
                } else {
                    format!("{} bones", keys_here.len())
                };
                resp.clone().on_hover_text(format!(
                    "{what} at {:.2} s, shape {}. Drag to move. Shift adds to the picked keys.",
                    first.time,
                    shape.label().to_lowercase()
                ));
            } else {
                resp.clone().on_hover_text(
                    "Click to move the play head. Drag across keys to pick them with a box.",
                );
            }
        }

        self.play_head(ui, &painter, lanes, rect.top(), rect.bottom());
        // Keys. Read the clip again: a drag above may have moved them.
        let shown = self.edit_clip().cloned().unwrap_or_else(|| clip.clone());
        let tracks = keys::tracks(&shown, layer);
        let picked = &self.chars.anim.picked;
        let is_picked = |bone: &str, t: f32| {
            picked
                .iter()
                .any(|k| k.bone == bone && (k.time - t).abs() < SAME_TIME)
        };
        let mut summary: Vec<(f32, bool)> = Vec::new();
        for (r, (b, _)) in rows.iter().enumerate() {
            let name = &skel.bones[*b].name;
            let Some(track) = tracks.iter().find(|t| &t.bone == name) else {
                continue;
            };
            let y = row_y(r + 1) + ROW * 0.5;
            for t in track.key_times() {
                let on = is_picked(name, t);
                key_mark(
                    &painter,
                    Pos2::new(lanes.x(t), y),
                    shape_at(track, t),
                    if on { accent } else { strong },
                    if on { strong } else { lane_fill },
                );
                match summary.iter_mut().find(|(s, _)| (s - t).abs() < SAME_TIME) {
                    Some(s) => s.1 |= on,
                    None => summary.push((t, on)),
                }
            }
        }
        for (t, on) in summary {
            key_mark(
                &painter,
                Pos2::new(lanes.x(t), row_y(0) + ROW * 0.5),
                Interpolation::Linear,
                if on { accent } else { weak },
                lane_fill,
            );
        }
        if let (Some((t0, y0)), Some(p)) = (self.chars.anim.box_from, resp.interact_pointer_pos()) {
            let r = Rect::from_two_pos(Pos2::new(lanes.x(t0), y0), p);
            painter.rect(
                r,
                CornerRadius::same(2),
                accent.gamma_multiply(0.15),
                Stroke::new(1.0, accent),
                StrokeKind::Middle,
            );
        }
    }

    /// Follow a key drag: rebuild the clip from the one at the press.
    fn drag_keys(&mut self, pointer_time: f32, layer: Option<usize>) {
        let Some(mut drag) = self.chars.anim.key_drag.take() else {
            return;
        };
        let mut clip = drag.clip.clone();
        if let KeyDragWhat::Move { keys: sel, from } = &drag.what {
            let dt = keys::snap(pointer_time - from, FPS);
            let moved = keys::move_keys(&mut clip, layer, sel, dt);
            drag.moved = dt.abs() > SAME_TIME;
            self.chars.anim.picked = if drag.moved { moved } else { sel.clone() };
        }
        if let Some(c) = self.edit_clip_mut() {
            *c = clip;
        }
        self.chars.anim.key_drag = Some(drag);
    }

    /// End a keys or curves drag: one History line.
    fn finish_key_drag(&mut self) {
        let Some(drag) = self.chars.anim.key_drag.take() else {
            return;
        };
        if !drag.moved {
            return;
        }
        let label = match &drag.what {
            KeyDragWhat::Move { keys, .. } => {
                format!("Moved {}", super::clip_edit::keys_word(keys.len()))
            }
            KeyDragWhat::Value { channel, .. } => {
                let bone = self
                    .chars
                    .doc
                    .skeleton()
                    .and_then(|s| s.find(&channel.bone).map(|b| s.bones[b].label.clone()))
                    .unwrap_or_else(|| channel.bone.clone());
                format!(
                    "Changed a key of {} ({})",
                    bone.to_lowercase(),
                    channel.label().to_lowercase()
                )
            }
        };
        self.history
            .push(label.clone(), Snapshot::characters(drag.before));
        self.chars.touched();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    // ---- Curves -----------------------------------------------------------------

    fn curves_view(&mut self, ui: &mut egui::Ui, clip: &Clip, skel: &Skeleton) {
        let layer = self.key_layer();
        let tracks = keys::tracks(clip, layer);
        // The bone: the picked one if it has keys, else the first keyed bone.
        let bone = self
            .chars
            .selected_bone
            .and_then(|b| skel.bones.get(b))
            .map(|b| b.name.clone())
            .filter(|n| tracks.iter().any(|t| &t.bone == n && !t.is_empty()))
            .or_else(|| {
                tracks
                    .iter()
                    .find(|t| !t.is_empty())
                    .map(|t| t.bone.clone())
            });
        let Some(bone) = bone else {
            ui.label(
                RichText::new(
                    "No keys yet. Pick Pose bones and drag a bone to key it at the play head.",
                )
                .weak(),
            );
            return;
        };
        let track = tracks
            .iter()
            .find(|t| t.bone == bone)
            .cloned()
            .unwrap_or_default();
        let all_channels = keys::channels(&track);
        let parts: Vec<Part> = [Part::Turn, Part::Position, Part::Size]
            .into_iter()
            .filter(|p| all_channels.iter().any(|c| c.part == *p))
            .collect();
        if !parts.contains(&self.chars.anim.part) {
            self.chars.anim.part = parts.first().copied().unwrap_or(Part::Turn);
        }
        let part = self.chars.anim.part;
        let channels: Vec<Channel> = all_channels
            .into_iter()
            .filter(|c| c.part == part)
            .collect();
        if !self
            .chars
            .anim
            .curve
            .as_ref()
            .is_some_and(|c| channels.contains(c))
        {
            self.chars.anim.curve = None;
        }
        let label = skel
            .find(&bone)
            .map_or(bone.clone(), |b| skel.bones[b].label.clone());

        let rect = ui.available_rect_before_wrap();
        let rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.height().max(120.0)));
        ui.allocate_rect(rect, Sense::hover());
        let lanes = Lanes {
            left: rect.left() + NAMES_WIDTH + 8.0,
            right: rect.right() - RIGHT_MARGIN,
            length: clip.length.max(1.0 / FPS),
        };
        let painter = ui.painter_at(rect);
        let visuals = ui.visuals().clone();
        let weak = visuals.weak_text_color();
        let strong = visuals.strong_text_color();
        let lane_fill = visuals.extreme_bg_color;

        // Left column: the bone, what to show, and each curve by name.
        let side = Rect::from_min_max(rect.min, Pos2::new(lanes.left - 8.0, rect.bottom()));
        let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side.shrink(4.0)));
        side_ui.label(RichText::new(&label).strong());
        side_ui.horizontal(|ui| {
            for p in &parts {
                ui.selectable_value(&mut self.chars.anim.part, *p, p.label());
            }
        });
        side_ui.horizontal_wrapped(|ui| {
            ui.label("Lines:");
            for ch in &channels {
                let on = self.chars.anim.curve.as_ref() == Some(ch);
                let axis = ["X", "Y", "Z"][ch.axis.min(2)];
                // The picked line's letter is drawn plain on the highlight,
                // which the axis colour would be hard to read on.
                let text = if on {
                    RichText::new(axis).strong()
                } else {
                    RichText::new(axis).strong().color(AXIS[ch.axis.min(2)])
                };
                if ui
                    .selectable_label(on, text)
                    .on_hover_text(format!(
                        "{}. Pick it to drag only its keys; pick it again to show all three.",
                        ch.label()
                    ))
                    .clicked()
                {
                    self.chars.anim.curve = if on { None } else { Some(ch.clone()) };
                }
            }
        });
        self.clip_ruler(ui, &painter, rect.top(), lanes);
        let plot = Rect::from_min_max(
            Pos2::new(lanes.left, rect.top() + RULER + 4.0),
            Pos2::new(lanes.right, rect.bottom() - 6.0),
        );
        painter.rect_filled(plot, CornerRadius::same(3), lane_fill);

        // Value range over every shown line.
        let lines: Vec<CurveLine> = channels
            .iter()
            .map(|c| {
                (
                    c.clone(),
                    keys::curve_line(clip, layer, c, 0.0, lanes.length, 160),
                    keys::curve_keys(clip, layer, c),
                )
            })
            .collect();
        let values = lines
            .iter()
            .flat_map(|(_, l, k)| l.iter().map(|p| p.1).chain(k.iter().map(|k| k.value)));
        let (mut lo, mut hi) = values.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        if lo > hi {
            (lo, hi) = (0.0, 1.0);
        }
        let min_span = match part {
            Part::Turn => 10.0,
            Part::Position => 0.05,
            Part::Size => 0.1,
        };
        if hi - lo < min_span {
            let mid = (hi + lo) * 0.5;
            (lo, hi) = (mid - min_span * 0.5, mid + min_span * 0.5);
        }
        let pad = (hi - lo) * 0.1;
        let (lo, hi) = (lo - pad, hi + pad);
        let per_unit = plot.height() / (hi - lo);
        let y_of = |v: f32| plot.bottom() - (v - lo) * per_unit;

        // Value lines with their numbers and unit.
        let step = nice_step(hi - lo, (plot.height() / 28.0).max(2.0));
        let mut v = (lo / step).ceil() * step;
        while v <= hi {
            let y = y_of(v);
            painter.line_segment(
                [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                Stroke::new(1.0, weak.gamma_multiply(0.25)),
            );
            let shown = if v.abs() < step * 1e-3 { 0.0 } else { v };
            painter.text(
                Pos2::new(plot.left() - 4.0, y),
                Align2::RIGHT_CENTER,
                format!("{shown}{}", unit_text(part)),
                FontId::proportional(11.0),
                weak,
            );
            v += step;
        }

        // Lines, then key dots.
        let picked = self.chars.anim.curve.clone();
        for (ch, line, _) in &lines {
            let on = picked.as_ref().is_none_or(|p| p == ch);
            let colour = AXIS[ch.axis.min(2)];
            let points: Vec<Pos2> = line
                .iter()
                .map(|(t, v)| Pos2::new(lanes.x(*t), y_of(*v)))
                .collect();
            painter.add(Shape::line(
                points,
                Stroke::new(
                    if on { 2.0 } else { 1.0 },
                    if on {
                        colour
                    } else {
                        colour.gamma_multiply(0.35)
                    },
                ),
            ));
        }
        for (ch, _, ks) in &lines {
            let on = picked.as_ref().is_none_or(|p| p == ch);
            let colour = AXIS[ch.axis.min(2)];
            for k in ks {
                let at = Pos2::new(lanes.x(k.time), y_of(k.value));
                let fill = if on {
                    colour
                } else {
                    colour.gamma_multiply(0.35)
                };
                painter.circle(
                    at,
                    if on { 4.5 } else { 3.0 },
                    fill,
                    Stroke::new(1.0, strong.gamma_multiply(if on { 1.0 } else { 0.3 })),
                );
            }
        }

        // Drag a dot up or down. Any line's dot can be grabbed; it picks that line.
        let resp = ui.interact(
            plot,
            ui.scope_id().with("clip_curves"),
            Sense::click_and_drag(),
        );
        let nearest = |p: Pos2| -> Option<(Channel, f32, f32)> {
            lines
                .iter()
                .filter(|(c, _, _)| picked.as_ref().is_none_or(|p| p == c))
                .flat_map(|(c, _, ks)| ks.iter().map(move |k| (c, k)))
                .map(|(c, k)| (Pos2::new(lanes.x(k.time), y_of(k.value)).distance(p), c, k))
                .filter(|(d, _, _)| *d <= GRAB + 2.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, c, k)| (c.clone(), k.time, k.value))
        };
        let origin = ui.input(|i| i.pointer.press_origin());
        if resp.drag_started()
            && let Some(o) = origin
            && let Some((channel, time, value)) = nearest(o)
        {
            self.chars.anim.curve = Some(channel.clone());
            self.chars.anim.picked = vec![KeySel::new(&channel.bone, time)];
            self.chars.anim.key_drag = Some(KeyDrag {
                before: self.chars.doc.clone(),
                clip: clip.clone(),
                what: KeyDragWhat::Value {
                    channel,
                    time,
                    value,
                    per_unit,
                },
                moved: false,
            });
        }
        if resp.dragged()
            && let (Some(p), Some(o)) = (resp.interact_pointer_pos(), origin)
            && let Some(mut drag) = self.chars.anim.key_drag.take()
        {
            if let KeyDragWhat::Value {
                channel,
                time,
                value,
                per_unit,
            } = &drag.what
            {
                let mut c = drag.clip.clone();
                let new = value - (p.y - o.y) / per_unit;
                keys::set_curve_value(&mut c, layer, channel, *time, new);
                drag.moved = (p.y - o.y).abs() > 0.5;
                if let Some(clip) = self.edit_clip_mut() {
                    *clip = c;
                }
                resp.clone()
                    .on_hover_text(format!("{new:.2} {}", channel.part.unit()));
            }
            self.chars.anim.key_drag = Some(drag);
        }
        if resp.drag_stopped() {
            self.finish_key_drag();
        }
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            match nearest(p) {
                Some((channel, time, _)) => {
                    self.chars.anim.curve = Some(channel.clone());
                    self.chars.anim.picked = vec![KeySel::new(&channel.bone, time)];
                    self.seek_clip(time);
                }
                None => self.seek_clip(lanes.time(p.x)),
            }
        }
        if resp.hovered() && !resp.dragged() {
            let tip = match resp.hover_pos().and_then(nearest) {
                Some((c, t, v)) => format!(
                    "{} at {t:.2} s: {v:.2} {}. Drag up or down to change it.",
                    c.label(),
                    c.part.unit()
                ),
                None => format!(
                    "Click to move the play head. Height shows {} in {}.",
                    part.label().to_lowercase(),
                    part.unit()
                ),
            };
            resp.clone().on_hover_text(tip);
        }
        self.play_head(ui, &painter, lanes, rect.top(), plot.bottom());
    }
}
