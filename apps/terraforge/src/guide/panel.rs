//! The Guide column at the right edge of the window: a running guide, the
//! grouped list of guides (Help > Guides) and "What do you want to make?".
//! It has the whole height and a blue edge, so there is one place to look,
//! and big words with a picture of the whole window on every step.

use super::paths::{self, PATHS};
use super::{ALL, Group, RunningGuide, Sign, Spotted, StepState};
use crate::app::EditorApp;
use crate::help::Note;
use crate::layout::Mode;
use crate::settings::GuidePacing;
use crate::ui_kit::Sections;
use eframe::egui::{self, Color32, RichText, Vec2};

/// The Guide column's width to start with; its edge drags from 380 to 800.
pub(crate) const COLUMN_WIDTH: f32 = 460.0;
/// The folded column: a strip that keeps the step number in view.
const STRIP_WIDTH: f32 = 56.0;
/// Word sizes in the column (Settings > Text and button size scales them).
const TITLE: f32 = 22.0;
const STEP_NAME: f32 = 20.0;
const STEP_WORDS: f32 = 17.0;
const LINE: f32 = 15.0;

/// The Guide column's blue, from the theme's dark or light.
fn guide_blue(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(98, 160, 225)
    } else {
        Color32::from_rgb(40, 110, 190)
    }
}

/// Guide words with each mode's name as the top bar shows it now, since a
/// narrow window shortens the long ones ("Paint and Scatter" to "Paint").
fn as_shown(ctx: &egui::Context, text: &str) -> String {
    let mut out = text.to_string();
    for mode in Mode::ALL {
        let shown = mode.shown_label(ctx);
        if shown != mode.label() {
            out = out.replace(mode.label(), shown);
        }
    }
    out
}

impl EditorApp {
    /// Whether the Guide column shows: a guide runs, or a list of guides is
    /// open.
    pub fn guide_column_wanted(&self) -> bool {
        self.guide.is_some() || self.guides.picker_open || self.guides.list_open
    }

    /// The Guide column at the right edge, or its folded strip, and the big
    /// picture when it's open. layout.rs calls this before the Inspector,
    /// so the column is the outermost on the right.
    pub fn guide_column(&mut self, ui: &mut egui::Ui) -> Option<egui::Rect> {
        if !self.guide_column_wanted() {
            self.guides.big_picture = false;
            return None;
        }
        let blue = guide_blue(ui);
        let tint = ui.visuals().panel_fill.lerp_to_gamma(blue, 0.08);
        let frame = egui::Frame::side_top_panel(ui.style()).fill(tint);
        let folded = self.guides.hidden
            && self.guide.is_some()
            && !self.guides.picker_open
            && !self.guides.list_open;
        let r = if folded {
            egui::Panel::right("guide_strip")
                .exact_size(STRIP_WIDTH)
                .frame(frame)
                .show(ui, |ui| self.guide_strip(ui))
        } else {
            egui::Panel::right("guide_column")
                .resizable(true)
                .default_size(COLUMN_WIDTH)
                .size_range(380.0..=800.0)
                .frame(frame.inner_margin(0))
                .show(ui, |ui| self.guide_column_inside(ui))
        };
        let rect = r.response.rect;
        // The blue edge, so the column reads as its own kind of panel.
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(4.0, rect.height())),
            0.0,
            blue,
        );
        self.big_picture(ui.ctx());
        Some(rect)
    }

    /// The folded column: Open guide, and the step it's on.
    fn guide_strip(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            if ui
                .add(egui::Button::new(
                    RichText::new("Open\nguide").strong().color(guide_blue(ui)),
                ))
                .note("Opens the Guide column again.")
                .clicked()
            {
                self.guides.hidden = false;
            }
            if let Some(running) = &self.guide
                && let Some(def) = running.def()
            {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "Step\n{}\nof {}",
                        running.step + 1,
                        def.steps.len()
                    ))
                    .strong(),
                );
            }
        });
    }

    /// Inside the column: its GUIDE bar, then the picker, the list or the
    /// running guide.
    fn guide_column_inside(&mut self, ui: &mut egui::Ui) {
        let blue = guide_blue(ui);
        let bar = ui.visuals().panel_fill.lerp_to_gamma(blue, 0.2);
        egui::Panel::top("guide_bar")
            .exact_size(34.0)
            .frame(egui::Frame::new().fill(bar).inner_margin(egui::Margin::symmetric(14, 0)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("GUIDE").strong().size(14.0).color(blue));
                    if self.guide.is_some() && !self.guides.picker_open && !self.guides.list_open {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button("Hide guide")
                                .note("Folds the Guide column to a thin strip on the right edge. Open guide brings it back. The guide keeps running.")
                                .clicked()
                            {
                                self.guides.hidden = true;
                            }
                        });
                    }
                });
            });
        let margin = egui::Margin {
            left: 16,
            right: 12,
            top: 10,
            bottom: 8,
        };
        if self.guides.picker_open || self.guides.list_open {
            egui::CentralPanel::no_frame().show(ui, |ui| {
                egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            if self.guides.picker_open {
                                self.guide_picker(ui);
                            } else {
                                self.guide_list(ui);
                            }
                        });
                });
            });
        } else {
            self.guide_panel(ui, margin);
        }
    }

    /// The help panel's Guide tab when the guide itself is in its column.
    pub fn guide_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Guide").strong());
        if self.guide_column_wanted() {
            ui.label(RichText::new("The guide is in its own column at the right edge.").weak());
        } else {
            ui.label(RichText::new("No guide running. Start one from Help > Guides.").weak());
        }
    }

    /// "What do you want to make?"
    fn guide_picker(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("What do you want to make?").heading());
        ui.label(RichText::new("Pick one. You can stop or switch any time.").weak());
        ui.add_space(4.0);
        // First: a finished game, because changing something that works is the quickest way in.
        let mut example = false;
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Look inside a finished game").strong());
            ui.label(
                RichText::new("Coin hunt: play it, then see how each part was made. Change anything; your own scenes are kept.")
                    .weak(),
            );
            example = ui
                .button("Open Coin hunt")
                .note("Opens Coin hunt as a new scene, with a short guide to how it works. Changes not saved yet go to the autosave first.")
                .clicked();
        });
        if example {
            self.open_example_game();
            return;
        }
        let mut start = None;
        for path in PATHS {
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(path.title).strong());
                    ui.label(RichText::new(format!("{} guides", path.guides.len())).weak());
                });
                ui.label(RichText::new(path.summary).weak());
                if ui
                    .button(format!("Start: {}", path.title))
                    .note(format!(
                        "Starts the first of {} short guides. When one is done, the next starts by itself.",
                        path.guides.len()
                    ))
                    .clicked()
                {
                    start = Some(path);
                }
            });
        }
        ui.horizontal(|ui| {
            if ui
                .button("Just look around for now")
                .note("Closes this. Help > What do you want to make? brings it back.")
                .clicked()
            {
                self.guides.picker_open = false;
            }
            if ui
                .button("See every guide")
                .note("Every guide, grouped by what you make.")
                .clicked()
            {
                self.guides.picker_open = false;
                self.guides.list_open = true;
            }
        });
        if let Some(path) = start {
            self.start_path(path);
        }
    }

    /// Help > Guides: every guide in closed sections, one open at a time.
    fn guide_list(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Guides").strong());
            if ui
                .button("Close")
                .note("Closes the list. Help > Guides opens it again.")
                .clicked()
            {
                self.guides.list_open = false;
            }
        });
        let sections = Sections::new("guide-list").first_open(Group::World.title());
        let mut start = None;
        for group in Group::ALL {
            let guides: Vec<_> = ALL.into_iter().filter(|g| g.group == group).collect();
            let summary = format!("{} guides", guides.len());
            if group == Group::Engines {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Terra Forge makes and plays your game itself. These guides send your work to Unity, Godot and other engines, if you use one too.",
                    )
                    .weak(),
                );
            }
            sections.show(
                ui,
                group.title(),
                group.kind(),
                group.title(),
                summary,
                |ui| {
                    for def in guides {
                        if ui
                            .button(def.title)
                            .note(format!("{} {} steps.", def.result, def.steps.len()))
                            .clicked()
                        {
                            start = Some(def);
                        }
                    }
                },
            );
        }
        if let Some(def) = start {
            self.start_guide(def);
        }
    }

    /// The running guide: what it makes, the step you're on in a card with
    /// its picture, all steps folded, and its buttons pinned at the foot.
    fn guide_panel(&mut self, ui: &mut egui::Ui, margin: egui::Margin) {
        let Some(running) = self.guide.clone() else {
            return;
        };
        let Some(def) = running.def() else {
            self.guide = None;
            return;
        };
        let blue = guide_blue(ui);
        let bar = ui.visuals().panel_fill.lerp_to_gamma(blue, 0.2);
        // The buttons stay put at the foot; the rest scrolls above them.
        egui::Panel::bottom("guide_buttons")
            .frame(
                egui::Frame::new()
                    .fill(bar)
                    .inner_margin(egui::Margin::symmetric(12, 10)),
            )
            .show(ui, |ui| self.guide_buttons(ui, &running));
        egui::CentralPanel::no_frame().show(ui, |ui| {
            egui::ScrollArea::vertical()
                // A new step starts at the top of the column.
                .id_salt(("guide_steps", def.id, running.step))
                .auto_shrink(false)
                .show(ui, |ui| {
                    egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.guide_running(ui, &running, def);
                    });
                });
        });
    }

    fn guide_running(
        &mut self,
        ui: &mut egui::Ui,
        running: &RunningGuide,
        def: &'static super::GuideDef,
    ) {
        let blue = guide_blue(ui);
        let ctx = ui.ctx().clone();
        let shown = |t: &str| as_shown(&ctx, &running.fill(t));
        if let Some(path) = running.path.as_deref().and_then(paths::find) {
            let at = path.guides.iter().position(|d| d.id == def.id).unwrap_or(0);
            ui.label(
                RichText::new(format!(
                    "{} · guide {} of {}",
                    path.title,
                    at + 1,
                    path.guides.len()
                ))
                .size(13.0)
                .weak(),
            );
        }
        if running.fix.is_some() {
            ui.label(RichText::new("Show me how").size(13.0).weak());
        }
        // A bar for each step: done and current in blue, so how far you are
        // and how much is left show at a glance.
        let n = def.steps.len();
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), egui::Sense::hover());
        let gap = 4.0;
        let w = ((rect.width() - gap * (n as f32 - 1.0)) / n as f32).clamp(4.0, 34.0);
        for i in 0..n {
            let r = egui::Rect::from_min_size(
                rect.min + egui::vec2(i as f32 * (w + gap), 1.0),
                egui::vec2(w, 8.0),
            );
            let colour = match running.state_of(i) {
                StepState::Current => blue,
                StepState::Done | StepState::Seen => blue.gamma_multiply(0.45),
                StepState::Next => ui.visuals().widgets.noninteractive.bg_stroke.color,
            };
            ui.painter().rect_filled(r, 4.0, colour);
        }
        ui.add_space(4.0);
        ui.label(RichText::new(shown(def.title)).size(TITLE).strong());
        ui.label(RichText::new(shown(def.result)).size(14.0).weak());
        ui.add_space(8.0);

        let i = running.step;
        if let Some(step) = def.steps.get(i) {
            egui::Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .stroke(egui::Stroke::new(1.0, blue))
                .corner_radius(8)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(format!("Step {} of {n}", i + 1)).size(14.0).strong().color(blue));
                    ui.label(RichText::new(shown(step.name)).size(STEP_NAME).strong());
                    // Where the step happens, always said, with a way there.
                    if let Some(place) = step.place.or(match step.sign {
                        Sign::Mode(m) => super::at(m),
                        _ => None,
                    }) {
                        let there = self.mode == place.mode
                            && place.tool.is_none_or(|t| self.tool == t);
                        let words = match place.tool {
                            Some(t) => format!("Where: {} mode, with {} picked", place.mode.label(), t.label()),
                            None => format!("Where: {} mode", place.mode.label()),
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(words).size(LINE).strong());
                            if there {
                                ui.label(RichText::new("You're there").size(LINE).weak());
                            } else if ui
                                .add_enabled(!self.playing(), egui::Button::new("Take me there").fill(blue.gamma_multiply(0.5)))
                                .disabled_note("Stop playing first (F5 or Esc).")
                                .note("Opens the mode and picks the tool this step needs. It doesn't do the step for you.")
                                .clicked()
                            {
                                self.show_me_where();
                            }
                        });
                    }
                    ui.add_space(2.0);
                    ui.label(RichText::new(shown(step.how)).size(STEP_WORDS));
                    ui.add_space(8.0);
                    let picture = super::pictures::show(ui, def, i, step, &shown)
                        .on_hover_cursor(egui::CursorIcon::ZoomIn)
                        .note("Press the picture to see it big over the 3D view. Esc or a press closes it.");
                    if picture.clicked() {
                        self.guides.big_picture = true;
                    }
                    ui.add_space(6.0);
                    numbered_lines(ui, &super::pictures::lines(def, i, step, &shown));
                    if let Some(why) = super::why::why(def.id).and_then(|w| w.get(i)) {
                        ui.add_space(6.0);
                        egui::Frame::new()
                            .fill(ui.visuals().panel_fill.lerp_to_gamma(blue, 0.12))
                            .corner_radius(6)
                            .inner_margin(10)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new("Why").size(14.0).strong().color(blue));
                                ui.label(RichText::new(*why).size(LINE));
                            });
                    }
                    ui.add_space(6.0);
                    let ticks = match step.sign.when().map(|w| shown(&w)) {
                        Some(when) if running.held => format!(
                            "Terra Forge ticks this when {when}. You went back, so press Next step when it's done."
                        ),
                        Some(when) => format!("Terra Forge ticks this when {when}."),
                        None => "Press Next step when it's done.".into(),
                    };
                    ui.label(RichText::new(ticks).italics().size(13.0).weak());
                });
        }

        ui.add_space(8.0);
        egui::CollapsingHeader::new(RichText::new(format!("All {n} steps")).size(LINE))
            .id_salt(("guide_all_steps", def.id))
            .show(ui, |ui| {
                for (j, step) in def.steps.iter().enumerate() {
                    let state = running.state_of(j);
                    if state == StepState::Next
                        && self.settings.guide_pacing == GuidePacing::OneAtATime
                    {
                        continue;
                    }
                    let text = format!("{}. {}   ({})", j + 1, shown(step.name), state.word());
                    let text = match state {
                        StepState::Seen | StepState::Done => RichText::new(text).weak(),
                        StepState::Current => RichText::new(text).strong().color(blue),
                        StepState::Next => RichText::new(text),
                    };
                    ui.label(text.size(LINE));
                }
                if self.settings.guide_pacing == GuidePacing::OneAtATime {
                    let left = n - running.step - 1;
                    if left > 0 {
                        ui.label(RichText::new(format!("{left} more after this.")).weak());
                    }
                }
            });

        if let Some(practice) = def.practice {
            ui.add_space(6.0);
            ui.separator();
            ui.label(RichText::new("Practice scene").strong().size(LINE));
            ui.label(RichText::new(practice.what).weak());
            if ui
                .button("Open the practice scene")
                .note("Starts a new scene made ready for this guide. Changes to the scene you have open go to its autosave first.")
                .clicked()
            {
                self.open_practice();
            }
        }
    }

    /// The step's picture over the 3D view, as big as the window allows.
    fn big_picture(&mut self, ctx: &egui::Context) {
        if !self.guides.big_picture {
            return;
        }
        let Some(running) = self.guide.clone() else {
            self.guides.big_picture = false;
            return;
        };
        let (Some(def), Some(step)) = (running.def(), running.current()) else {
            self.guides.big_picture = false;
            return;
        };
        let window = ctx.content_rect().size();
        let width = (window.x * 0.9).min((window.y * 0.8) * window.x / window.y.max(1.0));
        let shown = |t: &str| as_shown(ctx, &running.fill(t));
        let modal = egui::Modal::new(egui::Id::unique("guide_big_picture")).show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Step {}: {}", running.step + 1, shown(step.name)))
                    .size(STEP_NAME)
                    .strong(),
            );
            let picture =
                super::pictures::show_sized(ui, def, running.step, step, width, window, &shown);
            numbered_lines(ui, &super::pictures::lines(def, running.step, step, &shown));
            ui.label(RichText::new("Press the picture or Esc to close it.").weak());
            picture.clicked()
        });
        if modal.inner || modal.should_close() {
            self.guides.big_picture = false;
        }
    }

    /// Back, Next step (or Finish), Show me where and Stop guide, always in
    /// the same place at the foot of the column.
    fn guide_buttons(&mut self, ui: &mut egui::Ui, running: &RunningGuide) {
        let has_place = running
            .current()
            .is_some_and(|s| s.place.is_some() || matches!(s.sign, super::Sign::Mode(_)));
        let blue = guide_blue(ui);
        let tall = egui::vec2(0.0, 36.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    running.step > 0,
                    egui::Button::new(RichText::new("Back").size(LINE)).min_size(tall),
                )
                .disabled_note("This is the first step.")
                .note("Go to the step before. Nothing you made is changed.")
                .clicked()
            {
                self.guide_back();
            }
            // The Rigging steps beside it have their own Next step and Finish.
            let rigging = self.mode == crate::layout::Mode::Characters;
            let next_label = match (running.is_last_step(), rigging) {
                (true, false) => "Finish",
                (true, true) => "Finish guide",
                (false, false) => "Next step",
                (false, true) => "Next guide step",
            };
            let on_blue = if ui.visuals().dark_mode {
                Color32::from_rgb(24, 26, 30)
            } else {
                Color32::WHITE
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(next_label).size(17.0).strong().color(on_blue))
                        .fill(blue)
                        .min_size(egui::vec2(130.0, 40.0)),
                )
                .note("Go on when TerraForge can't see the step done, or to skip it.")
                .clicked()
            {
                self.guide_next();
            }
            if ui
                .add_enabled(
                    has_place,
                    egui::Button::new(RichText::new("Show me where").size(LINE)).min_size(tall),
                )
                .disabled_note("This step doesn't need a particular mode or tool.")
                .note("Goes to the mode and tool this step uses. It doesn't do the step for you.")
                .clicked()
            {
                self.show_me_where();
            }
            if running.fix.is_some()
                && ui
                    .add(egui::Button::new(RichText::new("Take me back").size(LINE)).min_size(tall))
                    .note("Back to Menus and HUD, on the same screen with the same element picked.")
                    .spot(super::Spot::Named(super::fixes::TAKE_ME_BACK))
                    .clicked()
            {
                self.take_me_back();
            }
            if ui
                .add(egui::Button::new(RichText::new("Stop guide").size(LINE)).min_size(tall))
                .note("Closes the guide. Nothing you made is changed.")
                .clicked()
            {
                self.guide_stop();
            }
        });
    }
}

/// What to do, one numbered line each, with the number in a gold circle as
/// on the picture's rings.
fn numbered_lines(ui: &mut egui::Ui, lines: &[String]) {
    let gold = if ui.visuals().dark_mode {
        Color32::from_rgb(232, 180, 76)
    } else {
        Color32::from_rgb(176, 118, 10)
    };
    for (n, line) in lines.iter().enumerate() {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 10.0, gold);
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                (n + 1).to_string(),
                egui::FontId::proportional(13.0),
                Color32::from_rgb(24, 26, 30),
            );
            ui.add(egui::Label::new(RichText::new(line).size(LINE)).wrap());
        });
    }
}
