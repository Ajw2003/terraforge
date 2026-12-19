//! The Timeline panel at the bottom: play controls, the ruler, camera
//! cuts and one row per track.

use super::{LookThrough, Picked, secs};
use crate::app::EditorApp;
use crate::help::Note;
use crate::layout::Mode;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, Sense, Shape,
    Stroke, StrokeKind, Vec2,
};
use tf_timeline::{Sequence, TrackKind};

const NAMES_WIDTH: f32 = 180.0;
/// Room for the ruler, camera cuts and four tracks; more scroll.
const TRACKS_HEIGHT: f32 = 150.0;
/// Room after the last second, so its number is not cut off.
const RIGHT_MARGIN: f32 = 24.0;
const RULER: f32 = 22.0;
const ROW: f32 = 26.0;

/// Maps seconds to x across the track lanes.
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
    fn per_second(&self) -> f32 {
        (self.right - self.left) / self.length.max(1e-3)
    }
}

/// Shot colours, each always shown with the camera's name.
const SHOT_FILLS: [Color32; 4] = [
    Color32::from_rgb(52, 84, 112),
    Color32::from_rgb(84, 74, 112),
    Color32::from_rgb(56, 100, 84),
    Color32::from_rgb(110, 86, 56),
];

impl EditorApp {
    pub fn timeline_panel(&mut self, ui: &mut egui::Ui, small: &mut bool) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Timeline").strong());
            if self.mode == Mode::Animate {
                self.transport(ui);
            } else if self.mode == Mode::Characters {
                self.clip_sheet_header(ui);
            } else {
                let n = self.tl.seq.tracks.len();
                ui.label(
                    RichText::new(format!(
                        "{} with {n} track{}. It works in Animate mode.",
                        self.tl.seq.name,
                        if n == 1 { "" } else { "s" }
                    ))
                    .weak(),
                );
                if ui
                    .button("Go to Animate mode")
                    .note("Shows the Animate tools. Nothing changes in the scene.")
                    .clicked()
                {
                    self.set_mode(Mode::Animate);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (label, help) = if *small {
                    ("Make bigger", "Shows the Timeline tracks again.")
                } else {
                    (
                        "Make smaller",
                        "Shrinks the Timeline to one row. It stays in the same place.",
                    )
                };
                if ui.button(label).note(help).clicked() {
                    *small = !*small;
                }
            });
        });
        if *small {
            return;
        }
        // The same height in every mode, so the panels never move.
        ui.set_min_height(TRACKS_HEIGHT);
        if self.mode == Mode::Characters {
            self.anim_clip_sheet(ui);
            return;
        }
        if self.mode != Mode::Animate {
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| self.tracks_area(ui));
    }

    fn transport(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        if ui
            .button("Back to start")
            .note("Moves the play head to 0 s. Key: Home.")
            .clicked()
        {
            self.seek(0.0);
        }
        if ui
            .button("Previous frame")
            .note("One frame back. Key: Left arrow.")
            .clicked()
        {
            self.step_frames(-1);
        }
        let playing = self.tl.play.playing;
        let label = if playing { "Pause" } else { "Play" };
        let play = ui
            .add(egui::Button::new(RichText::new(label).strong()).min_size(Vec2::new(64.0, 0.0)))
            .note("Plays the shot from the play head. Key: Space.");
        if play.clicked() {
            self.toggle_play();
        }
        if ui
            .button("Next frame")
            .note("One frame on. Key: Right arrow.")
            .clicked()
        {
            self.step_frames(1);
        }
        ui.checkbox(&mut self.tl.play.looping, "Loop")
            .note("Starts again from 0 s at the end. Off: stops at the end.");
        let seq = &self.tl.seq;
        let frame = (self.tl.play.time * seq.fps as f32).round() as u32;
        ui.label(
            {
                // Fixed widths, so nothing after this moves while playing.
                let last = seq.frame_count().saturating_sub(1);
                let (tw, fw) = (secs(seq.length).len(), last.to_string().len());
                RichText::new(format!(
                    "{:>tw$} of {} · frame {frame:>fw$} of {last}",
                    secs(self.tl.play.time),
                    secs(seq.length),
                ))
            }
            .monospace(),
        );
        ui.separator();
        ui.label("Look through:");
        let look = self.tl.look;
        let free = self.tl.free_camera.is_some() && look == LookThrough::FreeView;
        if ui
            .selectable_label(look == LookThrough::FreeView && !free, "Free view")
            .note("The camera you fly with. Camera tracks show as markers in the 3D view.")
            .clicked()
        {
            self.set_look_through(LookThrough::FreeView);
            self.leave_shot_view();
        }
        if ui
            .selectable_label(look == LookThrough::ShotCamera, "Shot camera")
            .note("What the movie shows: the camera the camera cuts pick at the play head.")
            .clicked()
        {
            self.set_look_through(LookThrough::ShotCamera);
        }
    }

    fn tracks_area(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let rows = self.tl.seq.tracks.len() + 1; // + camera cuts
        let height = RULER + ROW * rows as f32 + 4.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let lanes = Lanes {
            left: rect.left() + NAMES_WIDTH,
            right: rect.right() - RIGHT_MARGIN,
            length: self.tl.seq.length,
        };
        let painter = ui.painter_at(rect);
        let visuals = ui.visuals().clone();
        let text = visuals.text_color();
        let weak = visuals.weak_text_color();
        let accent = visuals.selection.stroke.color;
        let lane_fill = visuals.extreme_bg_color;

        // Ruler: click or drag to move the play head.
        let ruler = Rect::from_min_max(
            Pos2::new(lanes.left, rect.top()),
            Pos2::new(lanes.right, rect.top() + RULER),
        );
        let r = ui
            .interact(ruler, ui.scope_id().with("ruler"), Sense::click_and_drag())
            .note("Click or drag here to move the play head. It snaps to whole frames.");
        if (r.clicked() || r.dragged())
            && let Some(p) = r.interact_pointer_pos()
        {
            self.seek(lanes.time(p.x));
        }
        painter.text(
            Pos2::new(rect.left() + 6.0, rect.top() + RULER * 0.5),
            Align2::LEFT_CENTER,
            "Seconds",
            FontId::proportional(12.0),
            weak,
        );
        let step = ruler_step(lanes.per_second());
        let mut t = 0.0;
        while t <= lanes.length + 1e-3 {
            let x = lanes.x(t);
            painter.line_segment(
                [
                    Pos2::new(x, ruler.bottom() - 6.0),
                    Pos2::new(x, ruler.bottom()),
                ],
                Stroke::new(1.0, weak),
            );
            painter.text(
                Pos2::new(x + 2.0, ruler.top() + 2.0),
                Align2::LEFT_TOP,
                format!("{t:.0}"),
                FontId::proportional(11.0),
                weak,
            );
            t += step;
        }

        // Camera cuts row.
        let mut y = rect.top() + RULER;
        self.cuts_row(ui, &painter, rect, y, lanes, text, lane_fill);
        y += ROW;

        // One row per track.
        let ids: Vec<u32> = self.tl.seq.tracks.iter().map(|t| t.id).collect();
        for id in ids {
            self.track_row(ui, &painter, rect, y, lanes, id, lane_fill, accent);
            y += ROW;
        }

        // Play head across every row.
        let x = lanes.x(self.tl.play.time);
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, y)],
            Stroke::new(2.0, accent),
        );
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(x - 6.0, rect.top()),
                Pos2::new(x + 6.0, rect.top()),
                Pos2::new(x, rect.top() + 8.0),
            ],
            accent,
            Stroke::NONE,
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn cuts_row(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        rect: Rect,
        y: f32,
        lanes: Lanes,
        text: Color32,
        lane_fill: Color32,
    ) {
        let name_rect = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(NAMES_WIDTH, ROW));
        painter.text(
            name_rect.left_center() + Vec2::new(6.0, 0.0),
            Align2::LEFT_CENTER,
            "Camera cuts",
            FontId::proportional(13.0),
            text,
        );
        let lane = Rect::from_min_max(
            Pos2::new(lanes.left, y + 2.0),
            Pos2::new(lanes.right, y + ROW - 2.0),
        );
        painter.rect_filled(lane, CornerRadius::same(3), lane_fill);
        let seq = &self.tl.seq;
        if seq.camera_count() == 0 {
            painter.text(
                lane.left_center() + Vec2::new(8.0, 0.0),
                Align2::LEFT_CENTER,
                "No cameras yet. Add a camera track in the Inspector.",
                FontId::proportional(12.0),
                ui.visuals().weak_text_color(),
            );
            return;
        }
        let camera_index: Vec<u32> = seq.cameras().map(|t| t.id).collect();
        for (cam, start, end) in seq.shots() {
            let r = Rect::from_min_max(
                Pos2::new(lanes.x(start), lane.top()),
                Pos2::new(lanes.x(end), lane.bottom()),
            )
            .shrink2(Vec2::new(1.0, 0.0));
            let i = camera_index.iter().position(|c| *c == cam).unwrap_or(0);
            painter.rect_filled(r, CornerRadius::same(3), SHOT_FILLS[i % SHOT_FILLS.len()]);
            let name = seq.track(cam).map(|t| t.name.as_str()).unwrap_or("Camera");
            painter.with_clip_rect(r).text(
                r.left_center() + Vec2::new(6.0, 0.0),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(12.0),
                Color32::WHITE,
            );
        }
        // Cut markers: pick, drag to move.
        let n = self.tl.seq.cuts.len();
        for i in 0..n {
            let cut = self.tl.seq.cuts[i];
            let x = lanes.x(cut.time);
            let hit = Rect::from_center_size(Pos2::new(x, lane.center().y), Vec2::new(12.0, ROW));
            let id = ui.scope_id().with(("cut", i));
            let name = self
                .tl
                .seq
                .track(cut.camera)
                .map(|t| t.name.clone())
                .unwrap_or_default();
            let r = ui.interact(hit, id, Sense::click_and_drag()).note(format!(
                "Cut to {name} at {}. Drag to move it. Delete removes it.",
                secs(cut.time)
            ));
            let picked = self.tl.picked == Some(Picked::Cut(i));
            let colour = if picked {
                Color32::WHITE
            } else {
                Color32::from_gray(210)
            };
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(x, lane.top()),
                    Pos2::new(x + 5.0, lane.center().y),
                    Pos2::new(x, lane.bottom()),
                    Pos2::new(x - 5.0, lane.center().y),
                ],
                colour,
                Stroke::new(if picked { 2.0 } else { 1.0 }, Color32::BLACK),
            ));
            if r.clicked() || r.drag_started() {
                self.tl.picked = Some(Picked::Cut(i));
            }
            if r.drag_started() {
                self.timeline_drag(&r, &format!("Moved the cut to {name}"));
            }
            if r.dragged()
                && i > 0
                && let Some(p) = r.interact_pointer_pos()
            {
                let t = self.tl.seq.snap(lanes.time(p.x));
                if (t - cut.time).abs() > 1e-4 {
                    if let Some(d) = &mut self.tl.edit {
                        d.moved = true;
                    }
                    let seq = &mut self.tl.seq;
                    let cam = seq.cuts.remove(i).camera;
                    seq.set_cut(t, cam);
                    let j = seq
                        .cuts
                        .iter()
                        .position(|c| (c.time - t).abs() < 1e-4)
                        .unwrap_or(i);
                    self.tl.picked = Some(Picked::Cut(j));
                    return; // indices changed; draw again next frame
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn track_row(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        rect: Rect,
        y: f32,
        lanes: Lanes,
        id: u32,
        lane_fill: Color32,
        accent: Color32,
    ) {
        let Some(track) = self.tl.seq.track(id) else {
            return;
        };
        let name = track.name.clone();
        let picked_track = self.tl.picked.and_then(Picked::track) == Some(id);

        // Name: click to pick the track.
        let name_rect =
            Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(NAMES_WIDTH - 6.0, ROW));
        let label = if picked_track {
            RichText::new(format!("{name} (picked)")).strong()
        } else {
            RichText::new(&name)
        };
        let r = ui
            .put(
                name_rect,
                egui::Button::selectable(picked_track, label).truncate(),
            )
            .note(track_help(&track.kind));
        if r.clicked() {
            self.tl.picked = Some(Picked::Track(id));
        }

        let lane = Rect::from_min_max(
            Pos2::new(lanes.left, y + 2.0),
            Pos2::new(lanes.right, y + ROW - 2.0),
        );
        painter.rect_filled(lane, CornerRadius::same(3), lane_fill);
        if picked_track {
            painter.rect_stroke(
                lane,
                CornerRadius::same(3),
                Stroke::new(1.0, accent),
                StrokeKind::Inside,
            );
        }
        // Empty lane: click picks the track and moves the play head there.
        let lr = ui.interact(lane, ui.scope_id().with(("lane", id)), Sense::click());
        if lr.clicked()
            && let Some(p) = lr.interact_pointer_pos()
        {
            self.tl.picked = Some(Picked::Track(id));
            self.seek(lanes.time(p.x));
        }

        let Some(track) = self.tl.seq.track(id) else {
            return;
        };
        match &track.kind {
            TrackKind::Clips { strips, .. } => {
                let strips = strips.clone();
                for (i, s) in strips.iter().enumerate() {
                    let r = Rect::from_min_max(
                        Pos2::new(lanes.x(s.start), lane.top() + 1.0),
                        Pos2::new(
                            lanes.x(s.end()).max(lanes.x(s.start) + 4.0),
                            lane.bottom() - 1.0,
                        ),
                    );
                    let picked = self.tl.picked
                        == Some(Picked::Item {
                            track: id,
                            index: i,
                        });
                    let fill = Color32::from_rgb(64, 96, 70);
                    painter.rect_filled(r, CornerRadius::same(3), fill);
                    // Fades as slopes at the strip's ends.
                    let fade = |secs: f32| secs * lanes.per_second();
                    let fi = fade(s.blend_in.min(s.length));
                    let fo = fade(s.blend_out.min(s.length));
                    let dim = Color32::from_black_alpha(90);
                    if fi > 1.0 {
                        painter.add(Shape::convex_polygon(
                            vec![
                                r.left_top(),
                                Pos2::new(r.left() + fi, r.top()),
                                r.left_bottom(),
                            ],
                            dim,
                            Stroke::NONE,
                        ));
                    }
                    if fo > 1.0 {
                        painter.add(Shape::convex_polygon(
                            vec![
                                Pos2::new(r.right() - fo, r.top()),
                                r.right_top(),
                                r.right_bottom(),
                            ],
                            dim,
                            Stroke::NONE,
                        ));
                    }
                    if picked {
                        painter.rect_stroke(
                            r,
                            CornerRadius::same(3),
                            Stroke::new(2.0, Color32::WHITE),
                            StrokeKind::Inside,
                        );
                    }
                    let mut caption = s.clip.clone();
                    if s.looping {
                        caption.push_str(" (loops)");
                    }
                    painter.with_clip_rect(r.intersect(lane)).text(
                        r.left_center() + Vec2::new(6.0, 0.0),
                        Align2::LEFT_CENTER,
                        caption,
                        FontId::proportional(12.0),
                        Color32::WHITE,
                    );
                    let resp = ui
                        .interact(
                            r,
                            ui.scope_id().with(("strip", id, i)),
                            Sense::click_and_drag(),
                        )
                        .note(format!(
                            "{} from {} to {}. Drag to move it. Delete removes it.",
                            s.clip,
                            secs(s.start),
                            secs(s.end())
                        ));
                    if self.item_input(
                        &resp,
                        lanes,
                        id,
                        i,
                        s.start,
                        &format!("Moved the {} strip", s.clip),
                    ) {
                        return;
                    }
                }
            }
            TrackKind::Sound { strips } => {
                let strips = strips.clone();
                for (i, s) in strips.iter().enumerate() {
                    let r = Rect::from_min_max(
                        Pos2::new(lanes.x(s.start), lane.top() + 1.0),
                        Pos2::new(
                            lanes.x(s.end()).max(lanes.x(s.start) + 4.0),
                            lane.bottom() - 1.0,
                        ),
                    );
                    let picked = self.tl.picked
                        == Some(Picked::Item {
                            track: id,
                            index: i,
                        });
                    painter.rect_filled(r, CornerRadius::same(3), Color32::from_rgb(60, 82, 110));
                    // A still outline of how loud the sound is, so strips
                    // can be lined up by eye. It never moves.
                    if let Some(outline) = self.sound.outline(&s.sound) {
                        let shown = r.intersect(lane);
                        let mut x = shown.left().max(r.left());
                        while x < shown.right() {
                            let t = lanes.time(x);
                            if let Some(at) = s.sound_time(
                                t,
                                outline.len() as f32 / crate::sound::OUTLINE_PER_SECOND,
                            ) {
                                let k = ((at * crate::sound::OUTLINE_PER_SECOND) as usize)
                                    .min(outline.len().saturating_sub(1));
                                let h = outline.get(k).copied().unwrap_or(0.0)
                                    * s.volume
                                    * s.fade_gain(t)
                                    * (r.height() * 0.45);
                                painter.line_segment(
                                    [
                                        Pos2::new(x, r.center().y - h),
                                        Pos2::new(x, r.center().y + h),
                                    ],
                                    Stroke::new(1.0, Color32::from_rgb(150, 190, 235)),
                                );
                            }
                            x += 2.0;
                        }
                    }
                    if picked {
                        painter.rect_stroke(
                            r,
                            CornerRadius::same(3),
                            Stroke::new(2.0, Color32::WHITE),
                            StrokeKind::Inside,
                        );
                    }
                    let mut caption = s.sound.clone();
                    if s.looping {
                        caption.push_str(" (loops)");
                    }
                    painter.with_clip_rect(r.intersect(lane)).text(
                        r.left_center() + Vec2::new(6.0, 0.0),
                        Align2::LEFT_CENTER,
                        caption,
                        FontId::proportional(12.0),
                        Color32::WHITE,
                    );
                    let resp = ui
                        .interact(
                            r,
                            ui.scope_id().with(("sound_strip", id, i)),
                            Sense::click_and_drag(),
                        )
                        .note(format!(
                            "The sound {} from {} to {}. Drag to move it. Delete removes it.",
                            s.sound,
                            secs(s.start),
                            secs(s.end())
                        ));
                    if self.item_input(
                        &resp,
                        lanes,
                        id,
                        i,
                        s.start,
                        &format!("Moved the sound {}", s.sound),
                    ) {
                        return;
                    }
                }
            }
            _ => {
                let times = track.key_times();
                let eases: Vec<_> = (0..times.len()).map(|i| track.ease_of(i)).collect();
                for (i, &t) in times.iter().enumerate() {
                    let c = Pos2::new(lanes.x(t), lane.center().y);
                    let picked = self.tl.picked
                        == Some(Picked::Item {
                            track: id,
                            index: i,
                        });
                    let size = if picked { 7.0 } else { 5.5 };
                    painter.add(Shape::convex_polygon(
                        vec![
                            c + Vec2::new(0.0, -size),
                            c + Vec2::new(size, 0.0),
                            c + Vec2::new(0.0, size),
                            c + Vec2::new(-size, 0.0),
                        ],
                        if picked {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(230, 196, 90)
                        },
                        Stroke::new(if picked { 2.0 } else { 1.0 }, Color32::BLACK),
                    ));
                    let hit = Rect::from_center_size(c, Vec2::splat(16.0));
                    let ease = eases[i].map(|e| e.label()).unwrap_or("");
                    let resp = ui
                        .interact(
                            hit,
                            ui.scope_id().with(("key", id, i)),
                            Sense::click_and_drag(),
                        )
                        .note(format!(
                            "Key at {}, {ease}. Drag to move it. Delete removes it.",
                            secs(t)
                        ));
                    if self.item_input(&resp, lanes, id, i, t, &format!("Moved a key on {name}")) {
                        return;
                    }
                }
            }
        }
    }

    /// Pick and drag a key or strip. Returns true when the items moved
    /// (their indices may have changed, so stop drawing this row).
    fn item_input(
        &mut self,
        r: &egui::Response,
        lanes: Lanes,
        track: u32,
        index: usize,
        time: f32,
        label: &str,
    ) -> bool {
        if r.clicked() || r.drag_started() {
            self.tl.picked = Some(Picked::Item { track, index });
            if r.clicked() {
                self.seek(time);
            }
        }
        let grab_id = r.id.with("grab");
        if r.drag_started() {
            self.timeline_drag(r, label);
            if let Some(p) = r.interact_pointer_pos() {
                let offset = lanes.time(p.x) - time;
                r.ctx.data_mut(|d| d.insert_temp(grab_id, offset));
            }
        }
        if !r.dragged() {
            return false;
        }
        let Some(p) = r.interact_pointer_pos() else {
            return false;
        };
        let offset: f32 = r.ctx.data(|d| d.get_temp(grab_id)).unwrap_or(0.0);
        let seq: &mut Sequence = &mut self.tl.seq;
        let t = seq.snap(lanes.time(p.x) - offset);
        if (t - time).abs() < 1e-4 {
            return false;
        }
        if let Some(d) = &mut self.tl.edit {
            d.moved = true;
        }
        let new_index = seq.track_mut(track).and_then(|tr| tr.move_item(index, t));
        if let Some(i) = new_index {
            self.tl.picked = Some(Picked::Item { track, index: i });
            // The drag's id follows the item to its new index.
            if i != index {
                r.ctx.stop_dragging();
            }
        }
        true
    }
}

fn ruler_step(px_per_second: f32) -> f32 {
    [1.0, 2.0, 5.0, 10.0, 30.0, 60.0]
        .into_iter()
        .find(|s| s * px_per_second >= 40.0)
        .unwrap_or(120.0)
}

fn track_help(kind: &TrackKind) -> &'static str {
    match kind {
        TrackKind::Camera { .. } => {
            "A camera. Its keys say where it is and where it looks. Pick it to key it or cut to it."
        }
        TrackKind::Place { .. } => "Where the character stands, turns and how big it is.",
        TrackKind::Clips { .. } => {
            "Animation clips the character plays. Strips that overlap fade into each other."
        }
        TrackKind::Scene { .. } => "Time of day, clouds, fog, rain, snow and wind over time.",
        TrackKind::Pose { .. } => {
            "Pose: the character's bone turns, keyed when you turn a bone in Animate mode."
        }
        TrackKind::Sound { .. } => {
            "Sounds placed in time: music, voices and sound effects. They play with the Timeline and go into movies."
        }
    }
}
