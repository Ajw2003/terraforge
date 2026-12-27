//! The Guide tab at the foot of the left column: a running guide, the
//! grouped list of guides (Help > Guides) and "What do you want to make?".

use super::paths::{self, PATHS};
use super::{ALL, Group, RunningGuide, Spotted, StepState};
use crate::app::EditorApp;
use crate::help::Note;
use crate::layout::Mode;
use crate::settings::GuidePacing;
use crate::ui_kit::Sections;
use eframe::egui::{self, RichText};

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
    /// The Guide tab: the picker, the list or the running guide.
    pub fn guide_tab(&mut self, ui: &mut egui::Ui) {
        if self.guides.picker_open {
            self.guide_picker(ui);
        } else if self.guides.list_open {
            self.guide_list(ui);
        } else {
            self.guide_panel(ui);
        }
    }

    /// "What do you want to make?"
    fn guide_picker(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("What do you want to make?").heading());
        ui.label(RichText::new("Pick one. You can stop or switch any time.").weak());
        ui.add_space(4.0);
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

    /// The running guide.
    pub fn guide_panel(&mut self, ui: &mut egui::Ui) {
        let Some(running) = self.guide.clone() else {
            ui.label(RichText::new("Guide").strong());
            ui.label(RichText::new("No guide running. Start one from Help > Guides.").weak());
            return;
        };
        let Some(def) = running.def() else {
            self.guide = None;
            return;
        };
        if let Some(path) = running.path.as_deref().and_then(paths::find) {
            let at = path.guides.iter().position(|d| d.id == def.id).unwrap_or(0);
            ui.label(
                RichText::new(format!(
                    "{} · guide {} of {}",
                    path.title,
                    at + 1,
                    path.guides.len()
                ))
                .small(),
            );
        }
        if running.fix.is_some() {
            ui.label(RichText::new("Show me how").small());
        }
        ui.label(RichText::new(running.fill(def.title)).heading());
        ui.label(RichText::new(running.fill(def.result)).weak());
        ui.add_space(4.0);
        self.guide_buttons(ui, &running);
        ui.add_space(4.0);
        // The title and buttons stay put; the steps scroll under them, so
        // Next step and Take me back never scroll out of view.
        egui::ScrollArea::vertical()
            .id_salt(("guide_steps", def.id))
            .auto_shrink(false)
            .show(ui, |ui| {

            let accent = ui.visuals().selection.bg_fill;
            for (i, step) in def.steps.iter().enumerate() {
                let state = running.state_of(i);
                if state == StepState::Next && self.settings.guide_pacing == GuidePacing::OneAtATime {
                    continue;
                }
                let text = format!(
                    "{}. {}   ({})",
                    i + 1,
                    as_shown(ui.ctx(), &running.fill(step.name)),
                    state.word()
                );
                let text = match state {
                    StepState::Seen | StepState::Done => RichText::new(text).weak(),
                    StepState::Current => RichText::new(text).strong().color(accent),
                    StepState::Next => RichText::new(text),
                };
                let shown = ui.label(text);
                if state == StepState::Current {
                    let block = ui.indent(("guide_how", i), |ui| {
                        ui.label(as_shown(ui.ctx(), &running.fill(step.how)));
                        if let Some(why) = super::why::why(def.id).and_then(|w| w.get(i)) {
                            ui.label(RichText::new(format!("Why: {why}")).weak());
                        }
                        let ctx = ui.ctx().clone();
                        super::pictures::show(ui, def, i, step, &|t| as_shown(&ctx, t));
                        let ticks = match step
                            .sign
                            .when()
                            .map(|w| as_shown(ui.ctx(), &running.fill(&w)))
                        {
                            Some(when) if running.held => format!(
                                "TerraForge ticks this when {when}. You went back, so press Next step when it's done."
                            ),
                            Some(when) => format!("TerraForge ticks this when {when}."),
                            None => "Press Next step when it's done.".into(),
                        };
                        ui.label(RichText::new(ticks).italics().small());
                    });
                    // When a step becomes current, scroll the help slot just
                    // enough to show it with its picture, so neither is left
                    // below the visible part. An outline a guide asks for
                    // scrolls first.
                    let mark = format!("{}#{i}", def.id);
                    let key = egui::Id::unique("guide_step_scrolled");
                    if ui.data(|d| d.get_temp::<String>(key)).as_deref() != Some(mark.as_str())
                        && !super::spot::scroll_pending(ui.ctx())
                    {
                        shown.union(block.response).scroll_to_me(None);
                        ui.data_mut(|d| d.insert_temp(key, mark));
                    }
                }
            }
            if self.settings.guide_pacing == GuidePacing::OneAtATime {
                let left = def.steps.len() - running.step - 1;
                if left > 0 {
                    ui.label(RichText::new(format!("{left} more after this.")).weak());
                }
            }

            if let Some(practice) = def.practice {
                ui.add_space(6.0);
                ui.separator();
                ui.label(RichText::new("Practice scene").strong());
                ui.label(RichText::new(practice.what).weak());
                if ui
                    .button("Open the practice scene")
                    .note("Starts a new scene made ready for this guide. Changes to the scene you have open go to its autosave first.")
                    .clicked()
                {
                    self.open_practice();
                }
            }
            });
    }

    /// Back, Next step (or Finish), Show me where and Stop guide.
    fn guide_buttons(&mut self, ui: &mut egui::Ui, running: &RunningGuide) {
        let has_place = running
            .current()
            .is_some_and(|s| s.place.is_some() || matches!(s.sign, super::Sign::Mode(_)));
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(running.step > 0, egui::Button::new("Back"))
                .note("Go to the step before. Nothing you made is changed.")
                .clicked()
            {
                self.guide_back();
            }
            let next_label = if running.is_last_step() {
                "Finish"
            } else {
                "Next step"
            };
            if ui
                .button(next_label)
                .note("Go on when TerraForge can't see the step done, or to skip it.")
                .clicked()
            {
                self.guide_next();
            }
            if ui
                .add_enabled(has_place, egui::Button::new("Show me where"))
                .note("Goes to the mode and tool this step uses. It doesn't do the step for you.")
                .clicked()
            {
                self.show_me_where();
            }
            if running.fix.is_some()
                && ui
                    .button("Take me back")
                    .note("Back to Menus and HUD, on the same screen with the same element picked.")
                    .spot(super::Spot::Named(super::fixes::TAKE_ME_BACK))
                    .clicked()
            {
                self.take_me_back();
            }
            if ui
                .button("Stop guide")
                .note("Closes the guide. Nothing you made is changed.")
                .clicked()
            {
                self.guide_stop();
            }
        });
    }

    /// In Characters mode the Rigging steps take the Guide tab; a running
    /// guide keeps one line with its step above them.
    pub fn guide_line(&mut self, ui: &mut egui::Ui) {
        let Some(running) = self.guide.clone() else {
            return;
        };
        let (Some(def), Some(step)) = (running.def(), running.current()) else {
            return;
        };
        ui.label(
            RichText::new(format!(
                "Guide: {}, step {} of {}: {}",
                running.fill(def.title),
                running.step + 1,
                def.steps.len(),
                as_shown(ui.ctx(), &running.fill(step.name))
            ))
            .strong(),
        );
        ui.label(RichText::new(as_shown(ui.ctx(), &running.fill(step.how))).small());
        // The step's picture too: the Rigging steps share this slot, and
        // the words alone don't show where to look.
        let ctx = ui.ctx().clone();
        super::pictures::show(ui, def, running.step, step, &|t| as_shown(&ctx, t));
        ui.horizontal(|ui| {
            let next_label = if running.is_last_step() {
                "Finish guide"
            } else {
                "Next guide step"
            };
            if ui
                .button(next_label)
                .note("Go on in the guide when TerraForge can't see the step done.")
                .clicked()
            {
                self.guide_next();
            }
            if ui
                .button("Stop guide")
                .note("Closes the guide. Nothing you made is changed.")
                .clicked()
            {
                self.guide_stop();
            }
        });
        ui.separator();
    }
}
