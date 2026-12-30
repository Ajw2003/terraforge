//! The Phones section of the Inspector, in Logic mode and while playing:
//! start Drop Motion, the join QR codes, each phone's live values as bars,
//! and pretend phones moved with sliders. The phones themselves are in
//! `tf_motion`; the boxes that use them are on the Logic graph's Phones
//! shelf. docs/MOTION.md.

use std::sync::{Arc, Mutex};

use eframe::egui::{self, Color32, RichText};
use tf_motion::{
    DropMotionLink, JoinDetails, LinkState, PretendMove, PretendPose, SEAT_COLOURS, SEATS,
    SharedPhones,
};

use crate::app::EditorApp;
use crate::help::Note;
use crate::ui_kit;

/// The phones, shared with the running game, and the link to Drop Motion.
pub struct PhonesState {
    pub hub: SharedPhones,
    link: Option<DropMotionLink>,
    /// What a phone needs to join, asked of Drop Motion now and then.
    join: Arc<Mutex<Option<JoinDetails>>>,
    asked_at: f64,
}

impl Default for PhonesState {
    fn default() -> Self {
        Self {
            hub: tf_motion::shared(),
            link: None,
            join: Arc::default(),
            asked_at: f64::NEG_INFINITY,
        }
    }
}

impl PhonesState {
    fn state(&self) -> LinkState {
        self.link
            .as_ref()
            .map_or(LinkState::Stopped, DropMotionLink::state)
    }
}

const ASK_EVERY_SECONDS: f64 = 2.0;
const BAR_HEIGHT: f32 = 12.0;

impl EditorApp {
    /// The Phones section. While not playing it also reads the phones each
    /// frame, so the bars move before Play is pressed.
    pub fn phones_section(&mut self, ui: &mut egui::Ui) {
        self.phones_body(ui);
    }

    fn phones_body(&mut self, ui: &mut egui::Ui) {
        let now = ui.input(|i| i.time);
        if !self.playing()
            && let Ok(mut p) = self.play.phones.hub.lock()
        {
            p.step(now as f32, ui.input(|i| i.stable_dt).min(0.1));
        }

        // Drop Motion: start, stop, where it is.
        let state = self.play.phones.state();
        let (tone, word) = match &state {
            LinkState::Stopped => (ui_kit::Tone::Off, "Off"),
            LinkState::Starting => (ui_kit::Tone::Busy, "Starting"),
            LinkState::Connected => (ui_kit::Tone::Good, "On"),
            LinkState::Problem(_) => (ui_kit::Tone::Problem, "Needs a look"),
        };
        ui.horizontal(|ui| {
            ui_kit::heading(ui, ui_kit::Kind::Links, "Phones");
            ui_kit::status(ui, tone, word);
        });
        ui_kit::does(
            ui,
            "Join phones with Drop Motion, then use their tilt and touch in your rules.",
        );
        ui.label(state.words());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if self.play.phones.link.is_none() {
                if ui
                    .add(egui::Button::new(RichText::new("Start phones").strong()).fill(ui.visuals().selection.bg_fill.gamma_multiply(0.35)))
                    .note("Starts Drop Motion, which makes this computer's Wi-Fi hotspot and the page phones open, so up to 8 phones join by QR code. Windows only for now.")
                    .clicked()
                {
                    let folder = self.settings.drop_motion_folder.clone();
                    self.play.phones.link = Some(DropMotionLink::start(
                        self.play.phones.hub.clone(),
                        folder.as_deref(),
                    ));
                }
            } else if ui
                .button("Stop phones")
                .note("Lets the phones go, and stops Drop Motion if Terra Forge started it.")
                .clicked()
            {
                self.play.phones.link = None;
                if let Ok(mut j) = self.play.phones.join.lock() {
                    *j = None;
                }
            }
            if ui
                .button("Drop Motion folder")
                .note("The folder Drop Motion is installed in. Terra Forge starts Drop Motion from it when it isn't running yet.")
                .clicked()
                && let Some(dir) = crate::file_dialog::FileDialog::new()
                    .set_title("The folder Drop Motion is installed in")
                    .pick_folder()
            {
                self.settings.drop_motion_folder = Some(dir);
            }
        });
        if let Some(f) = &self.settings.drop_motion_folder {
            ui.label(RichText::new(f.display().to_string()).weak().small());
        }

        if state == LinkState::Connected {
            self.ask_join_details(now);
            self.join_codes(ui);
        }

        // Each phone.
        let (step, names, pretend): (_, Vec<String>, Vec<bool>) = {
            let Ok(p) = self.play.phones.hub.lock() else {
                return;
            };
            (
                p.last_step().clone(),
                (0..SEATS).map(|s| p.name(s)).collect(),
                (0..SEATS).map(|s| p.is_pretend(s)).collect(),
            )
        };
        let joined = (0..SEATS).filter(|s| step.readings[*s].joined).count();
        let free = (0..SEATS).find(|s| !step.readings[*s].joined);
        ui.add_space(10.0);
        let mut pretend_now = false;
        ui_kit::list_header(
            ui,
            ui_kit::Kind::Parts,
            "Joined phones",
            Some(joined),
            |ui| {
                if free.is_some() {
                    pretend_now = ui
                    .add(egui::Button::new((ui_kit::Glyph::Plus.atom(12.0), "Add a pretend phone")))
                    .note("Add a pretend phone\nA phone moved with sliders, for making and checking rules with no phone in your hand. It works everywhere, also without Drop Motion.")
                    .clicked();
                }
            },
        );
        for seat in 0..SEATS {
            let r = step.readings[seat];
            if !r.joined {
                continue;
            }
            ui.add_space(4.0);
            self.phone_rows(ui, seat, &names[seat], pretend[seat], &r);
        }
        if joined > 0 {
            ui.ctx().request_repaint();
        } else {
            ui.label(
                RichText::new(
                    "No phones yet. Start phones, or add a pretend phone to try rules without one.",
                )
                .weak(),
            );
        }
        if let Some(seat) = free
            && pretend_now
            && let Ok(mut p) = self.play.phones.hub.lock()
        {
            p.pretend_join(seat);
        }
    }

    fn ask_join_details(&mut self, now: f64) {
        if now - self.play.phones.asked_at < ASK_EVERY_SECONDS {
            return;
        }
        self.play.phones.asked_at = now;
        let into = self.play.phones.join.clone();
        // A short local request, off the drawing thread.
        std::thread::spawn(move || {
            let got = tf_motion::runtime::join_details();
            if let Ok(mut j) = into.lock() {
                *j = got;
            }
        });
    }

    fn join_codes(&self, ui: &mut egui::Ui) {
        let Some(join) = self.play.phones.join.lock().ok().and_then(|j| j.clone()) else {
            return;
        };
        ui.horizontal_top(|ui| {
            if !join.wifi_name.is_empty() {
                ui.vertical(|ui| {
                    ui.label(RichText::new("1. Join the Wi-Fi").strong());
                    qr(ui, &join.wifi_qr_text());
                    ui.label(format!("Name: {}", join.wifi_name));
                    ui.label(format!("Password: {}", join.wifi_password));
                });
            }
            if !join.page.is_empty() {
                ui.vertical(|ui| {
                    let n = if join.wifi_name.is_empty() { "" } else { "2. " };
                    ui.label(RichText::new(format!("{n}Open the controller")).strong());
                    qr(ui, &join.page);
                });
            }
        });
    }

    fn phone_rows(
        &mut self,
        ui: &mut egui::Ui,
        seat: usize,
        name: &str,
        pretend: bool,
        r: &tf_motion::Reading,
    ) {
        let [cr, cg, cb] = SEAT_COLOURS[seat];
        let colour = Color32::from_rgb(cr, cg, cb);
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 6.0, colour);
            ui.label(RichText::new(format!("{}: {name}", seat + 1)).strong());
            let buzz = self
                .play
                .phones
                .hub
                .lock()
                .map_or(0.0, |p| p.buzz_left(seat));
            if buzz > 0.0 {
                ui.label(RichText::new("Buzz").strong().color(colour));
            }
            if ui
                .small_button("Recentre")
                .note("Makes the way this phone is held now straight ahead. Select on the phone does the same.")
                .clicked()
                && let Ok(mut p) = self.play.phones.hub.lock()
            {
                p.recentre(seat);
            }
        });
        bar(ui, "Left-right", r.tilt.x, colour);
        bar(ui, "Away-toward", -r.tilt.y, colour);
        bar(ui, "Twist", r.twist, colour);
        bar(ui, "Turn", r.turn, colour);
        bar(ui, "Swing speed", r.swing_speed * 2.0 - 1.0, colour);
        // Wrapped, so words like Swinging go under the pointer rather
        // than widen the whole right column.
        ui.horizontal_wrapped(|ui| {
            ui.label("Pointer");
            pointer(ui, r.pointer, colour);
            let mut what = Vec::new();
            if r.swinging {
                what.push("Swinging");
            }
            if r.shaking {
                what.push("Shaking");
            }
            for (i, b) in tf_motion::BUTTONS.iter().enumerate() {
                if r.buttons & (1 << i) != 0 {
                    what.push(b);
                }
            }
            ui.label(what.join(", "));
        });
        if pretend {
            self.pretend_controls(ui, seat);
        }
    }

    fn pretend_controls(&mut self, ui: &mut egui::Ui, seat: usize) {
        let Ok(mut p) = self.play.phones.hub.lock() else {
            return;
        };
        let Some(mut pose) = p.pretend_pose(seat) else {
            return;
        };
        let before = pose;
        // The slider fits the column, with room for its value ("-45 degrees")
        // and its words ("Turn right"), so
        // it never widens the column and squeezes the canvas.
        ui.spacing_mut().slider_width = (ui.available_width() - 200.0).max(60.0);
        let slider = |ui: &mut egui::Ui, v: &mut f32, text: &str, note: &str| {
            ui.add(
                egui::Slider::new(v, -45.0..=45.0)
                    .text(text)
                    .suffix(" degrees"),
            )
            .note(note.to_owned());
        };
        slider(
            ui,
            &mut pose.lean_right,
            "Lean right",
            "Leans the pretend phone right (or left, below 0). Held upright, this is also a key twist.",
        );
        slider(
            ui,
            &mut pose.tip_away,
            "Tip away",
            "Tips the pretend phone away from you (or toward you, below 0).",
        );
        slider(
            ui,
            &mut pose.turn_right,
            "Turn right",
            "Turns the pretend phone right (or left, below 0), like turning your head. It moves the pointer across.",
        );
        if pose != before {
            p.set_pretend_pose(seat, pose);
        }
        ui.horizontal_wrapped(|ui| {
            for (label, m, note) in [
                ("Swing", PretendMove::Swing, "One hard flick."),
                ("Shake", PretendMove::Shake, "Three quick jolts."),
                (
                    "Throw",
                    PretendMove::Throw,
                    "Holds A, swings and lets go, aimed where the phone is turned.",
                ),
            ] {
                if ui.button(label).note(note).clicked() {
                    p.pretend_move(seat, m);
                }
            }
            let a = 1;
            let held = p.last_step().readings[seat].held(a);
            if ui
                .selectable_label(held, "Hold A")
                .note("Holds the pretend phone's A button down until pressed again.")
                .clicked()
            {
                p.pretend_button(seat, a, !held);
            }
            if ui
                .button("Straight")
                .note("Puts the sliders back to the middle.")
                .clicked()
            {
                p.set_pretend_pose(seat, PretendPose::default());
            }
            if ui
                .button("Remove")
                .note("This pretend phone leaves.")
                .clicked()
            {
                p.pretend_leave(seat);
            }
        });
    }
}

/// A bar from -1 (left) to 1 (right), filled from the middle.
fn bar(ui: &mut egui::Ui, label: &str, value: f32, colour: Color32) {
    ui.horizontal(|ui| {
        ui.add_sized([86.0, BAR_HEIGHT], egui::Label::new(label));
        // Room for the value after it ("+0.80" and the gap before it), so
        // the row fits: a bar a little too wide made the column grow every
        // frame and squeezed the canvas.
        let width = (ui.available_width() - 64.0).max(40.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, BAR_HEIGHT), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
        let mid = rect.center().x;
        let end = mid + value.clamp(-1.0, 1.0) * rect.width() * 0.5;
        let fill = egui::Rect::from_x_y_ranges(mid.min(end)..=mid.max(end), rect.y_range());
        p.rect_filled(fill, 3.0, colour);
        p.line_segment(
            [egui::pos2(mid, rect.top()), egui::pos2(mid, rect.bottom())],
            ui.visuals().widgets.noninteractive.fg_stroke,
        );
        ui.label(format!("{value:+.2}"));
    });
}

/// Where the phone points, as a dot in a small screen.
fn pointer(ui: &mut egui::Ui, at: tf_core::glam::Vec2, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 40.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    let dot = egui::pos2(
        rect.left() + at.x.clamp(0.0, 1.0) * rect.width(),
        rect.bottom() - at.y.clamp(0.0, 1.0) * rect.height(),
    );
    p.circle_filled(dot, 4.0, colour);
}

/// A QR code a phone camera can read, drawn black on white.
fn qr(ui: &mut egui::Ui, text: &str) {
    let Ok(code) = qrcode::QrCode::new(text.as_bytes()) else {
        ui.label(text);
        return;
    };
    let n = code.width();
    let quiet = 4;
    let cells = n + quiet * 2;
    let side = 150.0;
    let cell = side / cells as f32;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, Color32::WHITE);
    for (i, c) in code.to_colors().iter().enumerate() {
        if *c == qrcode::Color::Dark {
            let (x, y) = (i % n + quiet, i / n + quiet);
            let min = rect.min + egui::vec2(x as f32 * cell, y as f32 * cell);
            p.rect_filled(
                egui::Rect::from_min_size(min, egui::vec2(cell, cell)),
                0.0,
                Color32::BLACK,
            );
        }
    }
}
