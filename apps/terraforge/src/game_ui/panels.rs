//! Menus and HUD panels: screens, their elements and the Add list in the
//! Library region, and the picked element's or screen's settings in the
//! Inspector, with the Checks.

use eframe::egui::{self, RichText};
use tf_ui::model::{self, Action, Axis, Element, Kind, Look, Overflow, Preset};
use tf_ui::{Align, Arrange, Estimate, Fit, PREVIEWS, Rect, TextStyle, lay_out};

use super::{ADD_GROUPS, add_note};
use crate::app::EditorApp;
use crate::guide::{Spot, Spotted};
use crate::help::Note;
use crate::pick_list::{Choice, Picked, Picker};
use crate::ui_kit::{self, Kind as Sec};

impl EditorApp {
    pub fn game_ui_library(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let g = &mut self.game_ui;
            ui_kit::list_header(ui, Sec::Parts, "Screens", Some(g.doc.screens.len()), |_| {});
            let mut open = None;
            for (i, s) in g.doc.screens.iter().enumerate() {
                let mut text = s.name.clone();
                if s.shown_at_start {
                    text.push_str("  · at start");
                }
                if s.pauses_game {
                    text.push_str("  · pauses");
                }
                let row = ui
                    .add(egui::Button::selectable(g.screen == i, text).wrap())
                    .note("Opens this screen on the canvas. At start: shown when play starts. Pauses: the game waits while it is up.");
                let row = if i == 0 { row.spot(Spot::Named("game_ui.screen_row")) } else { row };
                if row.clicked()
                {
                    open = Some(i);
                }
            }
            if let Some(i) = open {
                g.screen = i;
                g.picked = None;
            }
            if g.doc.screens.is_empty() {
                ui.label(RichText::new("No screens yet.").weak());
            }
            ui.menu_button("Add a ready-made screen", |ui| {
                for name in tf_ui::ready::NAMES {
                    if ui.button(name).note(tf_ui::ready::about(name)).clicked() {
                        g.add_ready(name);
                        ui.close();
                    }
                }
            })
            .response
            .note("Main menu, Pause, Settings and HUD, ready to change. Each one passes the Checks as it comes.");
            if ui
                .button("Add a blank screen")
                .note("An empty screen to build from the Add list below.")
                .clicked()
            {
                g.add_blank();
            }

            if g.current().is_none() {
                return;
            }
            ui.add_space(8.0);
            ui_kit::list_header(ui, Sec::Shape, "On this screen", None, |_| {});
            let mut pick = None;
            let mut act = None;
            let target = self
                .guide
                .as_ref()
                .and_then(|r| r.fix.as_ref())
                .and_then(|f| f.element);
            let tools = ElementTools {
                put_inside: g.can_put_inside(),
                take_out: g.can_take_out(),
            };
            if let Some(s) = g.current() {
                for e in &s.elements {
                    tree_row(ui, e, 0, g.picked, target, tools, &mut pick, &mut act);
                }
                if s.elements.is_empty() {
                    ui.label(RichText::new("Nothing on it yet. Add something below.").weak());
                }
            }
            if let Some(id) = pick {
                g.picked = Some(id);
            }
            match act {
                Some(Act::Flip) => {
                    if let Some(id) = g.picked
                        && let Some(s) = g.current_mut()
                        && let Some(e) = s.find_mut(id)
                    {
                        e.shown = !e.shown;
                        let word = if e.shown { "Showed" } else { "Hid" };
                        let name = e.name.clone();
                        g.label(format!("{word} {name}"));
                    }
                }
                Some(Act::Up) => g.move_picked(-1),
                Some(Act::Down) => g.move_picked(1),
                Some(Act::PutInside) => {
                    if !g.put_inside() {
                        self.message = "Put inside needs a panel, Row, Column or Grid just above it in the list.".into();
                    }
                }
                Some(Act::TakeOut) => {
                    g.take_out();
                }
                Some(Act::Duplicate) => g.duplicate_picked(),
                Some(Act::Delete) => g.delete_picked(),
                None => {}
            }

            ui.add_space(8.0);
            ui_kit::list_header(ui, Sec::Start, "Add", None, |_| {});
            let g = &mut self.game_ui;
            egui::Grid::new("game_ui_add").spacing([6.0, 6.0]).show(ui, |ui| {
                for (word, kinds) in ADD_GROUPS {
                    ui.label(RichText::new(word).weak());
                    for kind in kinds {
                        if ui
                            .add(egui::Button::new(kind).min_size(egui::vec2(72.0, 0.0)))
                            .note(add_note(kind))
                            .clicked()
                        {
                            g.add(kind);
                        }
                    }
                    ui.end_row();
                }
            });
            ui.label(
                RichText::new("New things go inside the picked panel or group, or next to the picked element.")
                    .weak()
                    .small(),
            );
        });
    }

    pub fn game_ui_inspector(&mut self, ui: &mut egui::Ui) {
        if self.game_ui.current().is_none() {
            ui_kit::heading(ui, Sec::Start, "Menus and HUD");
            ui.label("Start with a ready-made screen from the list on the left: Main menu, Pause, Settings or HUD.");
            if ui
                .button("Start the guide: Make a main menu and a HUD")
                .note("Step by step, in the Guide panel.")
                .clicked()
            {
                self.start_guide(&crate::guide::GAME_UI);
            }
            self.screen_size_section(ui);
            return;
        }
        match self.game_ui.picked_element().cloned() {
            Some(e) => self.element_inspector(ui, e),
            None => self.screen_inspector(ui),
        }
        self.checks_section(ui);
    }

    fn screen_inspector(&mut self, ui: &mut egui::Ui) {
        let g = &mut self.game_ui;
        let i = g.screen;
        let mut s = g.doc.screens[i].clone();
        ui_kit::editing_header(ui, Sec::Parts, "Screen", &s.name, "");
        ui_kit::commit_text(ui, ("game_ui_screen_name", i), &mut s.name, f32::INFINITY)
            .0
            .note("The screen's name. Show screen boxes and buttons find it by this name.");
        ui.checkbox(&mut s.shown_at_start, "Shown at start")
            .note("Up when play starts, as a main menu or a HUD is.")
            .spot(Spot::Named("game_ui.shown_at_start"));
        ui.checkbox(&mut s.pauses_game, "Pauses the game")
            .note("The game waits while it is up, and the arrow keys and Enter move between its buttons. It draws on top of screens that don't pause.");
        ui.checkbox(&mut s.dim_behind, "Darkens the game behind it")
            .note("For menus over the game, such as Pause.");
        ui.label(
            RichText::new("Click an element on the canvas or in the list to change it.").weak(),
        );
        if s != g.doc.screens[i] {
            let name = s.name.clone();
            g.doc.screens[i] = s;
            g.label(format!("Changed the {name} screen"));
        }
        if ui
            .button("Delete this screen")
            .note("Removes the screen and everything on it. You can undo this.")
            .clicked()
        {
            g.delete_screen(i);
            return;
        }
        self.screen_size_section(ui);
    }

    fn screen_size_section(&mut self, ui: &mut egui::Ui) {
        let g = &mut self.game_ui;
        let mut sc = g.doc.scaling;
        let summary = match sc.fit {
            Fit::GrowWithScreen { .. } => format!(
                "Grows with the screen, made at {} × {}",
                sc.reference[0] as u32, sc.reference[1] as u32
            ),
            Fit::SameSize => "Same size everywhere".to_string(),
        };
        ui_kit::Sections::new("game_ui_size").show(ui, "size", Sec::World, "Screen size, for the whole game", summary, |ui| {
            ui.label(RichText::new("How every screen fits screens of other sizes. Look at it on other screens with the picker above the canvas.").weak());
            let mut grow = matches!(sc.fit, Fit::GrowWithScreen { .. });
            ui.horizontal(|ui| {
                ui.radio_value(&mut grow, true, "Grows with the screen")
                    .note("Everything gets bigger on big screens and smaller on small ones, so it looks the same everywhere. Best for most games.");
                ui.radio_value(&mut grow, false, "Same size everywhere")
                    .note("The same number of pixels on every screen: small on a 4K screen, big on a laptop.");
            });
            if grow {
                let mut follow = match sc.fit {
                    Fit::GrowWithScreen { follow } => follow,
                    Fit::SameSize => 0.5,
                };
                ui.horizontal(|ui| {
                    ui.label("Follow width");
                    ui.add(egui::Slider::new(&mut follow, 0.0..=1.0).show_value(false))
                        .note("Left: sizes follow the screen's width, so nothing is cut off on narrow screens. Right: they follow its height. The middle mixes both, and suits most games.");
                    ui.label("Follow height");
                });
                sc.fit = Fit::GrowWithScreen { follow };
            } else {
                sc.fit = Fit::SameSize;
            }
            ui.horizontal(|ui| {
                ui.label("Made at");
                ui.add(egui::DragValue::new(&mut sc.reference[0]).range(320.0..=7680.0).suffix(" px"));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut sc.reference[1]).range(240.0..=4320.0).suffix(" px"))
            })
            .inner
            .note("The reference size: the screen size the numbers in Where it sits are for. 1920 × 1080 suits most games.");
            ui.add(egui::Slider::new(&mut sc.safe_margin, 0.0..=10.0).suffix(" %").text("Keep clear at the edges"))
                .note("Space left at every edge, as a share of the short side, for TVs and phones with rounded corners.");
        });
        if sc != g.doc.scaling {
            g.doc.scaling = sc;
            g.label("Changed the screen size settings");
        }
    }

    fn element_inspector(&mut self, ui: &mut egui::Ui, before: Element) {
        let mut e = before.clone();
        let screen = self
            .game_ui
            .doc
            .screens
            .get(self.game_ui.screen)
            .map(|s| s.name.clone())
            .unwrap_or_default();
        ui_kit::editing_header(
            ui,
            Sec::Parts,
            e.kind.word(),
            &e.name,
            &format!("on the screen {screen}"),
        );
        ui_kit::commit_text(ui, ("game_ui_element_name", e.id), &mut e.name, f32::INFINITY)
            .0
            .note(if matches!(e.kind, Kind::Button(_)) {
                "The button's name. A When a button is pressed box with this name, or WhenButtonPressed in C#, hears it."
            } else {
                "The element's name, for the list on the left."
            })
            .spot(Spot::Named("game_ui.element_name"));
        // Where it is on the screen being looked at, for presets.
        let g = &self.game_ui;
        let preview = PREVIEWS[g.preview.min(PREVIEWS.len() - 1)];
        let view = g
            .doc
            .scaling
            .safe(Rect::new(0.0, 0.0, preview.size[0], preview.size[1]));
        let scale = g.doc.scaling.scale(preview.size, 1.0);
        let laid = lay_out(&g.doc.screens[g.screen], view, scale, &Estimate);
        let item = laid.item(e.id).copied();
        let parent_word = g.doc.screens[g.screen]
            .parent_of(e.id)
            .map(|p| p.kind.word().to_lowercase());
        let sections = ui_kit::Sections::new("game_ui_element").first_open("where");

        if let Some((text, style)) = e.kind.text_mut() {
            let summary = format!(
                "{} px, {}",
                style.size.round(),
                style.overflow.word().to_lowercase()
            );
            sections.show(ui, "words", Sec::Look, "What it says", summary, |ui| {
                ui.add(
                    egui::TextEdit::multiline(text)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                )
                .note("Type {Score} to show the variable Score while playing. {{ shows a brace.");
                text_style(ui, style);
            });
        }

        let where_summary = match item {
            Some(it) if it.in_group => {
                format!("Placed by its {}", parent_word.clone().unwrap_or_default())
            }
            _ => Preset::of(&e.place).map_or("Custom".to_string(), |p| {
                format!("Sticks to {}", p.word().to_lowercase())
            }),
        };
        sections.show(
            ui,
            "where",
            Sec::Shape,
            "Where it sits",
            where_summary,
            |ui| match item {
                Some(it) if it.in_group => {
                    ui.label(format!(
                        "Its {} places it. Up and Down in the list change its place.",
                        parent_word.clone().unwrap_or_default()
                    ));
                    ui.checkbox(&mut e.fill[0], "Fill the space across")
                        .note("Takes the room left over across, shared with others that fill.");
                    ui.checkbox(&mut e.fill[1], "Fill the space down")
                        .note("Takes the room left over down, shared with others that fill.");
                    for (a, word) in [(0, "Width"), (1, "Height")] {
                        if let Axis::Stick { size, .. } = e.place.axis_mut(a) {
                            ui.horizontal(|ui| {
                                ui.label(word);
                                ui.add(
                                    egui::DragValue::new(size).range(0.0..=8000.0).suffix(" px"),
                                )
                                .spot(Spot::Named(if a == 0 {
                                    "game_ui.size"
                                } else {
                                    "game_ui.height"
                                }));
                            });
                        }
                    }
                }
                _ => {
                    if let Some(it) = item {
                        let parent = laid.parent_rect(e.id);
                        if let Some(p) = where_picture(ui, &e.place) {
                            e.place = p.apply(it.rect, parent, scale);
                        }
                    }
                    for a in 0..2 {
                        axis_numbers(ui, a, e.place.axis_mut(a));
                    }
                }
            },
        );

        let variables = super::screen_variables(&self.logic.behaviours, &self.game_ui.doc);
        let mut kind = e.kind.clone();
        match &mut kind {
            Kind::Panel(look) => {
                sections.show(ui, "look", Sec::Look, "Look", look_summary(look), |ui| {
                    look_editor(ui, look)
                });
            }
            Kind::Button(b) => {
                let summary = match b.actions.len() {
                    0 => "Nothing yet".to_string(),
                    1 => b.actions[0].sentence(),
                    n => format!("{n} actions"),
                };
                let lists = Lists {
                    screens: self
                        .game_ui
                        .doc
                        .screens
                        .iter()
                        .map(|s| (s.id, s.name.clone()))
                        .collect(),
                    messages: self.message_names(),
                    variables: variables.clone(),
                };
                sections.show(ui, "pressed", Sec::Links, "When pressed", summary, |ui| {
                    actions_editor(ui, &mut b.actions, &lists, e.name.trim());
                });
                sections.show(ui, "look", Sec::Look, "Look", look_summary(&b.look), |ui| {
                    look_editor(ui, &mut b.look);
                    ui.label(
                        RichText::new("Hover and press colours are worked out from this colour.")
                            .weak(),
                    );
                });
            }
            Kind::Bar(b) => {
                sections.show(
                    ui,
                    "value",
                    Sec::Amount,
                    "Value",
                    format!("{} of {}", b.value, b.max),
                    |ui| {
                        value_name(ui, &mut b.value, &variables);
                        ui.horizontal(|ui| {
                            ui.label("Full at");
                            ui.add(egui::DragValue::new(&mut b.max).speed(1.0));
                        })
                        .response
                        .note("The value that fills the bar, such as 100 for health.");
                    },
                );
                sections.show(ui, "look", Sec::Look, "Look", look_summary(&b.back), |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Fill colour");
                        ui.color_edit_button_srgba_unmultiplied(&mut b.fill);
                    });
                    look_editor(ui, &mut b.back);
                });
            }
            Kind::Slider(s) => {
                sections.show(
                    ui,
                    "value",
                    Sec::Amount,
                    "Value",
                    format!("{} from {} to {}", s.value, s.min, s.max),
                    |ui| {
                        value_name(ui, &mut s.value, &variables);
                        ui.horizontal(|ui| {
                            ui.label("From");
                            ui.add(egui::DragValue::new(&mut s.min).speed(0.05));
                            ui.label("to");
                            ui.add(egui::DragValue::new(&mut s.max).speed(0.05));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Steps of");
                            ui.add(
                                egui::DragValue::new(&mut s.step)
                                    .speed(0.01)
                                    .range(0.0..=1000.0),
                            );
                            ui.label("Starts at");
                            ui.add(egui::DragValue::new(&mut s.start).speed(0.05));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Colour");
                            ui.color_edit_button_srgba_unmultiplied(&mut s.fill);
                        });
                    },
                );
            }
            Kind::Toggle(t) => {
                sections.show(
                    ui,
                    "value",
                    Sec::Amount,
                    "Value",
                    format!("{} (1 on, 0 off)", t.value),
                    |ui| {
                        value_name(ui, &mut t.value, &variables);
                        ui.checkbox(&mut t.start_on, "On at start");
                    },
                );
            }
            Kind::Group(gr) => {
                let summary = format!("{}, {} px apart", gr.arrange.word(), gr.gap);
                sections.show(ui, "arrange", Sec::Parts, "How it lines things up", summary, |ui| {
                    ui.horizontal(|ui| {
                        let mut pick = match gr.arrange {
                            Arrange::Row => 0,
                            Arrange::Column => 1,
                            Arrange::Grid { .. } => 2,
                        };
                        ui.radio_value(&mut pick, 0, "Row").note("Side by side.");
                        ui.radio_value(&mut pick, 1, "Column").note("One under the other.");
                        ui.radio_value(&mut pick, 2, "Grid").note("Rows and columns.");
                        gr.arrange = match (pick, gr.arrange) {
                            (0, _) => Arrange::Row,
                            (1, _) => Arrange::Column,
                            (_, Arrange::Grid { columns }) => Arrange::Grid { columns },
                            _ => Arrange::Grid { columns: 3 },
                        };
                    });
                    if let Arrange::Grid { columns } = &mut gr.arrange {
                        ui.add(egui::Slider::new(columns, 1..=12).text("columns"));
                    }
                    ui.add(egui::Slider::new(&mut gr.gap, 0.0..=120.0).suffix(" px").text("Space between"));
                    ui.add(egui::Slider::new(&mut gr.padding, 0.0..=120.0).suffix(" px").text("Space inside the edge"));
                    align_row(ui, "Across", 0, &mut gr.align[0]);
                    align_row(ui, "Down", 1, &mut gr.align[1]);
                    ui.checkbox(&mut gr.fit_contents, "Fit its contents")
                        .note("The group takes the size of what is in it, so it grows when you add a button.");
                });
                sections.show(
                    ui,
                    "look",
                    Sec::Look,
                    "Look",
                    look_summary(&gr.look),
                    |ui| look_editor(ui, &mut gr.look),
                );
            }
            Kind::Text(_) => {}
        }
        e.kind = kind;

        if e != before {
            let g = &mut self.game_ui;
            let name = e.name.clone();
            if let Some(slot) = g.picked_mut() {
                *slot = e;
            }
            g.label(format!("Changed {name}"));
        }
    }

    /// Things to check, as a section like the others: a short title for each
    /// check, why it matters, and Show me how.
    fn checks_section(&mut self, ui: &mut egui::Ui) {
        let issues = self.game_ui_issues();
        let g = &self.game_ui;
        let here: Vec<_> = issues
            .iter()
            .filter(|i| i.screen == g.screen || i.element.is_none())
            .cloned()
            .collect();
        let others = issues.len() - here.len();
        let name_of = |i: &tf_ui::Issue| {
            i.element
                .and_then(|id| g.doc.screens.get(i.screen).and_then(|s| s.find(id)))
                .map(|e| e.name.trim().to_owned())
                .unwrap_or_default()
        };
        let titles: Vec<String> = here.iter().map(|i| i.kind.title(&name_of(i))).collect();
        ui.add_space(6.0);
        let sections = ui_kit::Sections::new("game_ui_element");
        if issues.is_empty() {
            sections.show(ui, "checks", Sec::Play, "Checks: all clear", "Readable everywhere, and every button does something", |ui| {
                ui.label(RichText::new("Text is big enough and clear on every preview screen, and every button does something.").weak());
            });
            return;
        }
        let summary = match titles.as_slice() {
            [] => format!("{others} on other screens"),
            [one] => one.clone(),
            [a, b] => format!("{a}; {b}"),
            [a, rest @ ..] => format!("{a}, and {} more", rest.len()),
        };
        let mut start = None;
        sections.show(ui, "checks", Sec::Look, &format!("Things to check: {}", issues.len()), summary, |ui| {
            for (i, (issue, title)) in here.iter().zip(&titles).take(8).enumerate() {
                if i > 0 {
                    ui.add_space(4.0);
                }
                ui.label(RichText::new(title).strong());
                ui.label(RichText::new(&issue.message).weak().small());
                if ui
                    .button("Show me how")
                    .note("Starts a short walk in the Guide panel: it takes you to each place in turn and outlines what to press. It doesn't do the fix for you.")
                    .clicked()
                {
                    start = Some(issue.clone());
                }
            }
            if others > 0 {
                ui.label(RichText::new(format!("{others} more on other screens.")).weak());
            }
        });
        if let Some(issue) = start {
            self.show_me_how(ui.ctx(), &issue);
        }
    }
}

/// What can be done to the picked element, for its row of actions.
#[derive(Clone, Copy)]
struct ElementTools {
    put_inside: bool,
    take_out: bool,
}

/// An action on the picked element.
#[derive(Clone, Copy)]
enum Act {
    Flip,
    Up,
    Down,
    PutInside,
    TakeOut,
    Duplicate,
    Delete,
}

/// One element's row in On this screen, and its children. The picked one
/// gets its actions right under it, tied to it by a line.
#[allow(clippy::too_many_arguments)]
fn tree_row(
    ui: &mut egui::Ui,
    e: &Element,
    depth: usize,
    picked: Option<model::ElementId>,
    target: Option<model::ElementId>,
    tools: ElementTools,
    pick: &mut Option<model::ElementId>,
    act: &mut Option<Act>,
) {
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 14.0);
        let mut text = RichText::new(format!("{}: {}", e.kind.word(), e.name.trim()));
        if !e.shown {
            text = text.weak();
        }
        let row = ui
            .add(egui::Button::selectable(picked == Some(e.id), text))
            .note("Picks it, to change it in the Inspector.");
        let row = if target == Some(e.id) {
            row.spot(Spot::Named("game_ui.target_row"))
        } else {
            row
        };
        if row.clicked() {
            *pick = Some(e.id);
        }
        if !e.shown {
            ui.label(RichText::new("hidden").weak().small()).note(
                "Hidden in the game and on the canvas. Pick it and press Show to bring it back.",
            );
        }
    });
    if picked == Some(e.id) {
        // Its actions, indented under it with a line tying them to it, so
        // it's clear what Delete removes.
        let inner = ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 14.0 + 10.0);
            ui.horizontal_wrapped(|ui| {
                let hide = if e.shown { "Hide" } else { "Show" };
                let buttons: [(&str, &str, Act, bool); 7] = [
                    (
                        hide,
                        "Hides it in the game and on the canvas, without deleting it.",
                        Act::Flip,
                        true,
                    ),
                    (
                        "Up",
                        "Earlier in the list: drawn below the others, and first in a group.",
                        Act::Up,
                        true,
                    ),
                    (
                        "Down",
                        "Later in the list: drawn on top, and later in a group.",
                        Act::Down,
                        true,
                    ),
                    (
                        "Put inside",
                        "Moves it into the panel, Row, Column or Grid just above it in the list.",
                        Act::PutInside,
                        tools.put_inside,
                    ),
                    (
                        "Take out",
                        "Moves it out of the panel or group it is in.",
                        Act::TakeOut,
                        tools.take_out,
                    ),
                    (
                        "Duplicate",
                        "A copy just below it. Key: Ctrl+D.",
                        Act::Duplicate,
                        true,
                    ),
                    (
                        "Delete",
                        "Removes it, with what is inside it. You can undo this. Key: Delete.",
                        Act::Delete,
                        true,
                    ),
                ];
                for (word, note, a, shown) in buttons {
                    if shown && ui.small_button(word).note(note).clicked() {
                        *act = Some(a);
                    }
                }
            })
            .response
            .rect
        });
        let r = inner.inner;
        let x = r.left() - 6.0;
        ui.painter().vline(
            x,
            r.top()..=r.bottom(),
            egui::Stroke::new(2.0, ui.visuals().selection.bg_fill),
        );
    }
    for c in &e.children {
        tree_row(ui, c, depth + 1, picked, target, tools, pick, act);
    }
}

/// Where it sits, asked once: a small picture of the screen with nine
/// squares to stick to, and Stretch across and Stretch down. Together they
/// reach all 16 presets. Returns the preset picked this frame, if any.
fn where_picture(ui: &mut egui::Ui, place: &tf_ui::Place) -> Option<Preset> {
    let now = Preset::of(place);
    let axes = now.map(Preset::axes);
    // What each axis does now: Some(at) sticks there, None stretches.
    let [x, y] = axes.unwrap_or([Some(0.5), Some(0.5)]);
    let mut out = None;
    ui.horizontal(|ui| {
        let size = egui::vec2(132.0, 80.0);
        let (frame, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
        resp.note("A small picture of the screen. Click a square to stick it there.")
            .spot(Spot::Named("game_ui.where_picture"));
        let v = ui.visuals().clone();
        let painter = ui.painter_at(frame);
        painter.rect_filled(frame, 4.0, v.extreme_bg_color);
        painter.rect_stroke(
            frame,
            4.0,
            v.widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        for row in 0..3 {
            for col in 0..3 {
                let at = [col as f32 * 0.5, row as f32 * 0.5];
                let cell = egui::Rect::from_center_size(
                    frame.min + egui::vec2(22.0 + col as f32 * 44.0, 14.0 + row as f32 * 26.0),
                    egui::vec2(28.0, 18.0),
                );
                let p = preset_for([
                    if x.is_none() { None } else { Some(at[0]) },
                    if y.is_none() { None } else { Some(at[1]) },
                ]);
                let word = preset_for([Some(at[0]), Some(at[1])]).word();
                let on =
                    axes.is_some() && x.is_none_or(|v| v == at[0]) && y.is_none_or(|v| v == at[1]);
                let r = ui
                    .interact(
                        cell,
                        ui.scope_id().with(("where_square", row, col)),
                        egui::Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, word));
                let r = r.note(format!(
                    "Sticks to the {}: it keeps that distance from there on every screen.",
                    word.to_lowercase()
                ));
                if on {
                    painter.rect_filled(cell, 3.0, v.selection.bg_fill);
                } else {
                    let stroke = if r.hovered() {
                        v.widgets.hovered.bg_stroke
                    } else {
                        v.widgets.noninteractive.bg_stroke
                    };
                    painter.rect_stroke(cell, 3.0, stroke, egui::StrokeKind::Inside);
                }
                if r.clicked() {
                    out = Some(p);
                }
            }
        }
        ui.vertical(|ui| {
            ui.label(RichText::new("Sticks to").weak().small());
            ui.label(RichText::new(now.map_or("Custom", Preset::word)).strong());
            ui.label(
                RichText::new("Click a square to move it there.")
                    .weak()
                    .small(),
            );
        });
    });
    let mut across = x.is_none();
    let mut down = y.is_none();
    ui.checkbox(&mut across, "Stretch across")
        .note("Stretches from one side to the other, keeping a gap at each end.");
    ui.checkbox(&mut down, "Stretch down")
        .note("Stretches from top to bottom, keeping a gap at each end.");
    if across != x.is_none() || down != y.is_none() {
        out = Some(preset_for([
            if across { None } else { Some(x.unwrap_or(0.5)) },
            if down { None } else { Some(y.unwrap_or(0.5)) },
        ]));
    }
    out
}

/// The preset whose axes are these.
fn preset_for(axes: [Option<f32>; 2]) -> Preset {
    Preset::ALL
        .into_iter()
        .find(|p| p.axes() == axes)
        .unwrap_or(Preset::Middle)
}

/// The numbers of one axis (0 across, 1 down), named for what they measure.
fn axis_numbers(ui: &mut egui::Ui, a: usize, axis: &mut Axis) {
    match axis {
        Axis::Stick { at, pos, size, .. } => {
            let from = match (a, *at) {
                (0, v) if v <= 0.0 => "From the left",
                (0, v) if v >= 1.0 => "From the right",
                (0, _) => "From the centre",
                (_, v) if v <= 0.0 => "From the top",
                (_, v) if v >= 1.0 => "From the bottom",
                _ => "From the middle",
            };
            ui.horizontal(|ui| {
                ui.label(from);
                ui.add(egui::DragValue::new(pos).speed(1.0).suffix(" px"))
                    .note("Pixels from that point, at the reference size. Minus goes left or up.");
                ui.label(if a == 0 { "Width" } else { "Height" });
                ui.add(
                    egui::DragValue::new(size)
                        .speed(1.0)
                        .range(0.0..=8000.0)
                        .suffix(" px"),
                )
                .spot(Spot::Named(if a == 0 {
                    "game_ui.size"
                } else {
                    "game_ui.height"
                }));
            });
        }
        Axis::Stretch {
            start_gap, end_gap, ..
        } => {
            ui.horizontal(|ui| {
                ui.label(if a == 0 {
                    "Gap on the left"
                } else {
                    "Gap at the top"
                });
                ui.add(egui::DragValue::new(start_gap).speed(1.0).suffix(" px"));
                ui.label(if a == 0 {
                    "on the right"
                } else {
                    "at the bottom"
                });
                ui.add(egui::DragValue::new(end_gap).speed(1.0).suffix(" px"));
            });
        }
    }
}

fn align_row(ui: &mut egui::Ui, label: &str, axis: usize, a: &mut Align) {
    ui.horizontal(|ui| {
        ui.label(label);
        for v in Align::ALL {
            ui.selectable_value(a, v, v.word(axis));
        }
    });
}

fn text_style(ui: &mut egui::Ui, style: &mut TextStyle) {
    ui.horizontal(|ui| {
        ui.label("Size");
        ui.add(
            egui::DragValue::new(&mut style.size)
                .range(6.0..=400.0)
                .suffix(" px"),
        )
        .note("At the reference size. It grows and shrinks with the screen.")
        .spot(Spot::Named("game_ui.text_size"));
        ui.label("Colour");
        ui.color_edit_button_srgba_unmultiplied(&mut style.colour)
            .spot(Spot::Named("game_ui.text_colour"));
    });
    align_row(ui, "Across", 0, &mut style.align[0]);
    align_row(ui, "Down", 1, &mut style.align[1]);
    ui.horizontal(|ui| {
        ui.label("When text is too long");
        let mut pick = match style.overflow {
            Overflow::Wrap => 0,
            Overflow::Shrink { .. } => 1,
            Overflow::CutOff => 2,
        };
        ui.radio_value(&mut pick, 0, "Wrap")
            .note("Goes on to the next line.");
        ui.radio_value(&mut pick, 1, "Shrink to fit")
            .note("Gets smaller to fit its box, but never below the smallest size.");
        ui.radio_value(&mut pick, 2, "Cut off")
            .note("Stays on one line and ends with three dots.");
        style.overflow = match (pick, style.overflow) {
            (0, _) => Overflow::Wrap,
            (2, _) => Overflow::CutOff,
            (_, Overflow::Shrink { smallest }) => Overflow::Shrink { smallest },
            _ => Overflow::Shrink { smallest: 18.0 },
        };
    });
    if let Overflow::Shrink { smallest } = &mut style.overflow {
        ui.horizontal(|ui| {
            ui.label("Smallest");
            ui.add(
                egui::DragValue::new(smallest)
                    .range(6.0..=200.0)
                    .suffix(" px"),
            )
            .note("It never shrinks below this. 18 px is about the smallest easy to read.");
        });
    }
    ui.horizontal(|ui| {
        ui.checkbox(&mut style.outline, "Outline")
            .note("A dark edge around each letter, so it reads over any part of the game.")
            .spot(Spot::Named("game_ui.outline"));
        ui.checkbox(&mut style.shadow, "Shadow")
            .note("A soft dark copy just below it.");
    });
}

fn look_summary(l: &Look) -> String {
    format!("{}, corners {} px", tf_ui::hex(l.fill), l.corner)
}

fn look_editor(ui: &mut egui::Ui, l: &mut Look) {
    ui.horizontal(|ui| {
        ui.label("Colour");
        ui.color_edit_button_srgba_unmultiplied(&mut l.fill).note(
            "The fill. Lower the see-through slider in the picker to let the game show through.",
        );
        ui.label("Rounded corners");
        ui.add(
            egui::DragValue::new(&mut l.corner)
                .range(0.0..=200.0)
                .suffix(" px"),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Edge line");
        ui.add(
            egui::DragValue::new(&mut l.border)
                .range(0.0..=40.0)
                .suffix(" px"),
        );
        ui.color_edit_button_srgba_unmultiplied(&mut l.border_colour);
    });
}

/// What a button's actions can pick from.
struct Lists {
    screens: Vec<(tf_ui::ScreenId, String)>,
    messages: Vec<String>,
    variables: Vec<String>,
}

fn variable_picker(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    v: &mut String,
    variables: &[String],
    spot: Option<Spot>,
) -> bool {
    let choices: Vec<Choice> = variables.iter().map(Choice::new).collect();
    let picker = Picker {
        what: "variable",
        note: "Variable\nThe variable it shows or sets: a public field of the game's rules, or Vars[\"...\"] in C#. UiScale is the player's Menu and text size.",
        new: Some("Another name..."),
        must_exist: false,
        empty: "",
        spot,
    };
    // Names match ignoring case, spaces and punctuation, as screens find
    // fields: "high score" is the field highScore.
    let at = choices
        .iter()
        .position(|c| tf_logic::names::key(&c.value) == tf_logic::names::key(v));
    match picker.show(ui, salt, v, at, &choices) {
        Some(Picked::At(i)) => *v = choices[i].value.clone(),
        Some(Picked::New(name)) => *v = name,
        None => return false,
    }
    true
}

fn value_name(ui: &mut egui::Ui, v: &mut String, variables: &[String]) {
    ui.horizontal(|ui| {
        ui.label("Variable");
        variable_picker(
            ui,
            "game_ui_value_name",
            v,
            variables,
            Some(Spot::Named("game_ui.value_name")),
        );
    });
}

fn actions_editor(ui: &mut egui::Ui, actions: &mut Vec<Action>, lists: &Lists, button: &str) {
    ui.label(
        RichText::new(format!(
            "It also starts When a button is pressed boxes named {button}, and WhenButtonPressed(\"{button}\") in C#."
        ))
        .weak(),
    );
    let mut remove = None;
    for (i, a) in actions.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let mut k = a.kind_index();
            egui::ComboBox::from_id_salt(("game_ui_action", i))
                .selected_text(Action::KINDS[k])
                .show_ui(ui, |ui| {
                    for (j, word) in Action::KINDS.iter().enumerate() {
                        ui.selectable_value(&mut k, j, *word);
                    }
                });
            if k != a.kind_index() {
                *a = Action::of_kind(k);
            }
            let blank = matches!(a, Action::HideScreen { .. });
            match a {
                Action::ShowScreen { screen, screen_id } | Action::HideScreen { screen, screen_id } => {
                    let shown = if screen.trim().is_empty() && blank {
                        "This screen".to_string()
                    } else if screen.trim().is_empty() {
                        "Pick a screen".to_string()
                    } else {
                        screen.clone()
                    };
                    let missing = !(screen.trim().is_empty() && blank)
                        && !lists.screens.iter().any(|(id, s)| {
                            (*screen_id != 0 && id == screen_id)
                                || s.trim().eq_ignore_ascii_case(screen.trim())
                        });
                    let shown = if missing && !screen.trim().is_empty() {
                        RichText::new(format!("{shown} (not found)")).color(ui.visuals().warn_fg_color)
                    } else {
                        RichText::new(shown)
                    };
                    let combo = egui::ComboBox::from_id_salt(("game_ui_action_screen", i))
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            if blank
                                && ui
                                    .selectable_label(screen.trim().is_empty(), "This screen")
                                    .clicked()
                            {
                                screen.clear();
                                *screen_id = 0;
                            }
                            for (id, s) in &lists.screens {
                                if ui.selectable_label(*screen_id == *id, s).clicked() {
                                    *screen = s.clone();
                                    *screen_id = *id;
                                }
                            }
                        })
                        .response
                        .note("Screen\nWhich of your screens. It follows the screen when you rename it.");
                    if missing {
                        combo.spot(Spot::Named("game_ui.action_screen"));
                    }
                }
                Action::SendMessage { message } => {
                    let choices: Vec<Choice> = lists.messages.iter().map(Choice::new).collect();
                    let picker = Picker {
                        what: "message",
                        note: "Message\nWhen a message arrives boxes with this message start on the next step.",
                        new: Some("New message..."),
                        must_exist: false,
                        empty: "",
                        spot: None,
                    };
                    let at = crate::pick_list::find(&choices, message);
                    match picker.show(ui, ("game_ui_action_message", i), message, at, &choices) {
                        Some(Picked::At(j)) => *message = choices[j].value.clone(),
                        Some(Picked::New(name)) => *message = name,
                        None => {}
                    }
                }
                Action::SetValue { value, to } => {
                    variable_picker(ui, ("game_ui_action_value", i), value, &lists.variables, None);
                    ui.label("to");
                    ui.add(egui::DragValue::new(to).speed(0.1));
                }
                Action::StopPlay => {}
            }
            if ui.small_button("Remove").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        actions.remove(i);
    }
    if ui
        .button("Add an action")
        .note("Something this button does by itself, with no Logic graph needed.")
        .spot(Spot::Named("game_ui.add_action"))
        .clicked()
    {
        actions.push(Action::HideScreen {
            screen: String::new(),
            screen_id: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nine squares with Stretch across and Stretch down reach every
    /// preset, each one once.
    #[test]
    fn the_picture_and_two_stretch_boxes_reach_all_16_places() {
        let ends = [None, Some(0.0), Some(0.5), Some(1.0)];
        let mut seen = Vec::new();
        for x in ends {
            for y in ends {
                let p = preset_for([x, y]);
                assert_eq!(p.axes(), [x, y]);
                seen.push(p);
            }
        }
        for p in Preset::ALL {
            assert_eq!(seen.iter().filter(|s| **s == p).count(), 1, "{}", p.word());
        }
    }

    #[test]
    fn add_has_nine_kinds_in_three_groups_each_with_a_note() {
        let mut kinds: Vec<&str> = ADD_GROUPS
            .iter()
            .flat_map(|(_, k)| k.iter().copied())
            .collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), 9);
        for k in kinds {
            assert!(!add_note(k).is_empty(), "{k}");
        }
    }
}
