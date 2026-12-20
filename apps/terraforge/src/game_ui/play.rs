//! The game's screens while playing: shown over the 3D view, under the
//! play strip. Button presses reach the Logic graph and C#, Show screen and
//! Hide screen from the rules reach the screens, and a screen that pauses
//! the game holds it until it is hidden.

use eframe::egui;
use tf_ui::{Input, Laid, Nav, lay_out};

use super::draw::{self, EguiMeasure, States, To};
use crate::app::EditorApp;

/// The play strip's height in points; the game's screen starts below it.
const STRIP: f32 = 40.0;

/// The part of the 3D view that is the game's screen: under the play
/// strip, or all of it in a built game, which has no strip.
pub fn game_rect(view: egui::Rect, strip: bool) -> egui::Rect {
    let top = if strip { STRIP } else { 0.0 };
    egui::Rect::from_min_max(view.min + egui::vec2(0.0, top), view.max)
}

fn lay(
    doc: &tf_ui::UiDoc,
    order: Vec<usize>,
    view: tf_ui::Rect,
    scale: f32,
    m: &dyn tf_ui::Measure,
) -> Vec<(usize, Laid)> {
    order
        .into_iter()
        .map(|i| (i, lay_out(&doc.screens[i], view, scale, m)))
        .collect()
}

/// What the screens did this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayUi {
    /// A screen that pauses the game is up: the game waits.
    pub pauses: bool,
    /// A screen has something to press: the mouse stays free.
    pub wants_mouse: bool,
    /// A Stop play button was pressed.
    pub stop: bool,
    /// The mouse was used on a screen this frame, so its click doesn't
    /// also lock the mouse for looking.
    pub used_mouse: bool,
}

impl EditorApp {
    /// Runs the screens for one frame, before the game's step.
    pub fn game_ui_play_input(&mut self, ui: &egui::Ui, response: &egui::Response) -> PlayUi {
        let doc = &self.game_ui.doc;
        let Some(s) = &mut self.play.session else {
            return PlayUi::default();
        };
        if doc.screens.is_empty() {
            return PlayUi::default();
        }
        for c in s.game.take_screen_changes() {
            let (name, found) = match &c {
                tf_logic::ScreenChange::Show(n) => (n.clone(), s.ui.show(doc, n)),
                tf_logic::ScreenChange::Hide(n) => {
                    let known = doc.screen_index(n).is_some();
                    s.ui.hide(doc, n);
                    (n.clone(), known)
                }
            };
            if !found {
                self.notices.push(format!(
                    "A Show screen or Hide screen named {name}, but no screen has that name."
                ));
            }
        }
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let r = game_rect(response.rect, self.game.is_none());
        let to = To {
            origin: r.min,
            k: 1.0 / ppp,
        };
        let size = [r.width() * ppp, r.height() * ppp];
        let view = doc
            .scaling
            .safe(tf_ui::Rect::new(0.0, 0.0, size[0], size[1]));
        let measure = EguiMeasure { ctx: &ctx, k: to.k };
        let game = &s.game;
        let values = |n: &str| game.ui_value(n);
        let scale = doc.scaling.scale(size, s.ui.ui_scale(&values));
        let laid = lay(doc, s.ui.order(doc), view, scale, &measure);
        let pausing = s.ui.pauses_game(doc);
        let input = if s.mouse_held {
            Input::default()
        } else {
            ui.input(|i| {
                let inside = i.pointer.hover_pos().filter(|p| r.contains(*p));
                Input {
                    pointer: inside.map(|p| to.back(p)),
                    down: i.pointer.primary_down(),
                    went_down: i.pointer.primary_pressed() && inside.is_some(),
                    went_up: i.pointer.primary_released(),
                    nav: if pausing {
                        Nav {
                            up: i.key_pressed(egui::Key::ArrowUp),
                            down: i.key_pressed(egui::Key::ArrowDown),
                            left: i.key_pressed(egui::Key::ArrowLeft),
                            right: i.key_pressed(egui::Key::ArrowRight),
                            press: i.key_pressed(egui::Key::Enter)
                                || i.key_pressed(egui::Key::Space),
                        }
                    } else {
                        Nav::default()
                    },
                }
            })
        };
        let out = s.ui.frame(doc, &laid, &input, &values);
        let used_mouse = !out.pressed.is_empty()
            || !out.set.is_empty()
            || out.changed
            || s.ui.held().is_some()
            || (input.went_up && s.ui.hovered().is_some());
        s.game.press_buttons(&out.pressed);
        for (n, v) in &out.set {
            s.game.set_ui_value(n, *v);
        }
        for m in &out.messages {
            s.game.send_message(m);
        }
        // Lay out again for drawing: a press may have shown or hidden screens,
        // or changed the menu size.
        let game = &s.game;
        let values = |n: &str| game.ui_value(n);
        let scale = doc.scaling.scale(size, s.ui.ui_scale(&values));
        s.ui_laid = lay(doc, s.ui.order(doc), view, scale, &measure);
        let wants_mouse = s.ui.wants_mouse(doc);
        if wants_mouse && s.ui.hovered().is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        PlayUi {
            pauses: s.ui.pauses_game(doc),
            wants_mouse,
            stop: out.stop,
            used_mouse,
        }
    }

    /// Draws the shown screens over the game.
    pub fn game_ui_play_draw(&self, ui: &egui::Ui, view: egui::Rect) {
        let Some(s) = &self.play.session else { return };
        if s.ui_laid.is_empty() {
            return;
        }
        let doc = &self.game_ui.doc;
        let r = game_rect(view, self.game.is_none());
        let ctx = ui.ctx().clone();
        let to = To {
            origin: r.min,
            k: 1.0 / ctx.pixels_per_point(),
        };
        let measure = EguiMeasure { ctx: &ctx, k: to.k };
        let painter = ui.painter_at(r);
        let values = |n: &str| s.game.ui_value(n).or(s.ui.value(n));
        let st = States {
            hover: s.ui.hovered(),
            held: s.ui.held(),
            focus: s.ui.focused(),
            ..States::default()
        };
        for (i, laid) in &s.ui_laid {
            if let Some(screen) = doc.screens.get(*i) {
                draw::draw_screen(&painter, screen, laid, to, &values, st, &measure);
            }
        }
    }
}
