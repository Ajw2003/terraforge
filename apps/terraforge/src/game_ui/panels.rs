//! Menus and HUD panels: screens, their elements and the Add list in the
//! Library region, and the picked element's or screen's settings in the
//! Inspector, with the Checks.

use eframe::egui::{self, RichText};
use tf_ui::model::{self, Action, Axis, Element, Kind, Look, Overflow, Preset};
use tf_ui::{Align, Arrange, Estimate, Fit, PREVIEWS, Rect, TextStyle, lay_out};

use super::{ADD, RuleNames, add_note};
use crate::app::EditorApp;
use crate::help::Note;
use crate::ui_kit::{self, Kind as Sec};

impl EditorApp {
    pub fn game_ui_library(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui_kit::heading(ui, Sec::Parts, "Screens");
            let g = &mut self.game_ui;
            let mut open = None;
            for (i, s) in g.doc.screens.iter().enumerate() {
                let mut text = s.name.clone();
                if s.shown_at_start {
                    text.push_str("  · at start");
                }
                if s.pauses_game {
                    text.push_str("  · pauses");
                }
                if ui
                    .add(egui::Button::selectable(g.screen == i, text).wrap())
                    .note("Opens this screen on the canvas. At start: shown when play starts. Pauses: the game waits while it is up.")
                    .clicked()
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
            ui_kit::heading(ui, Sec::Shape, "On this screen");
            let mut pick = None;
            let mut flip = None;
            if let Some(s) = g.current() {
                for e in &s.elements {
                    tree_row(ui, e, 0, g.picked, &mut pick, &mut flip);
                }
                if s.elements.is_empty() {
                    ui.label(RichText::new("Nothing on it yet. Add something below.").weak());
                }
            }
            if let Some(id) = pick {
                g.picked = Some(id);
            }
            if let Some(id) = flip
                && let Some(s) = g.current_mut()
                && let Some(e) = s.find_mut(id)
            {
                e.shown = !e.shown;
                let word = if e.shown { "Showed" } else { "Hid" };
                let name = e.name.clone();
                g.label(format!("{word} {name}"));
            }
            if g.picked.is_some() {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Up").note("Earlier in the list: drawn below the others, and first in a group.").clicked() {
                        g.move_picked(-1);
                    }
                    if ui.small_button("Down").note("Later in the list: drawn on top, and later in a group.").clicked() {
                        g.move_picked(1);
                    }
                    if ui.small_button("Put inside").note("Moves it into the panel, Row, Column or Grid just above it in the list.").clicked() && !g.put_inside() {
                        self.message = "Put inside needs a panel, Row, Column or Grid just above it in the list.".into();
                    }
                    if ui.small_button("Take out").note("Moves it out of the panel or group it is in.").clicked() {
                        g.take_out();
                    }
                    if ui.small_button("Duplicate").note("A copy just below it. Key: Ctrl+D.").clicked() {
                        g.duplicate_picked();
                    }
                    if ui.small_button("Delete").note("Removes it, with what is inside it. You can undo this. Key: Delete.").clicked() {
                        g.delete_picked();
                    }
                });
            }

            ui.add_space(8.0);
            ui_kit::heading(ui, Sec::Start, "Add");
            ui.horizontal_wrapped(|ui| {
                for kind in ADD {
                    if ui.button(kind).note(add_note(kind)).clicked() {
                        g.add(kind);
                    }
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
        ui_kit::heading(ui, Sec::Parts, "Screen");
        let mut s = g.doc.screens[i].clone();
        ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(f32::INFINITY))
            .note("The screen's name. Show screen boxes and buttons find it by this name.");
        ui.checkbox(&mut s.shown_at_start, "Shown at start")
            .note("Up when play starts, as a main menu or a HUD is.");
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
        ui_kit::heading(ui, Sec::Parts, e.kind.word());
        ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(f32::INFINITY))
            .note(if matches!(e.kind, Kind::Button(_)) {
                "The button's name. A When a button is pressed box with this name, or WhenButtonPressed in C#, hears it."
            } else {
                "The element's name, for the list on the left."
            });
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
        sections.show(ui, "where", Sec::Shape, "Where it sits", where_summary, |ui| {
            match item {
                Some(it) if it.in_group => {
                    ui.label(format!("Its {} places it. Up and Down in the list change its place.", parent_word.clone().unwrap_or_default()));
                    ui.checkbox(&mut e.fill[0], "Fill the space across")
                        .note("Takes the room left over across, shared with others that fill.");
                    ui.checkbox(&mut e.fill[1], "Fill the space down")
                        .note("Takes the room left over down, shared with others that fill.");
                    for (a, word) in [(0, "Width"), (1, "Height")] {
                        if let Axis::Stick { size, .. } = e.place.axis_mut(a) {
                            ui.horizontal(|ui| {
                                ui.label(word);
                                ui.add(egui::DragValue::new(size).range(0.0..=8000.0).suffix(" px"));
                            });
                        }
                    }
                }
                _ => {
                    ui.label(RichText::new("Pick where it sticks: it keeps that distance from that point on every screen.").weak());
                    // Three narrow columns, so the Inspector keeps its width.
                    let col = ((ui.available_width() - 8.0) / 3.0).max(40.0);
                    egui::Grid::new("game_ui_presets")
                        .spacing([4.0, 4.0])
                        .min_col_width(col)
                        .max_col_width(col)
                        .show(ui, |ui| {
                        for (n, p) in Preset::ALL.into_iter().enumerate() {
                            let on = Preset::of(&e.place) == Some(p);
                            if ui
                                .add(
                                    egui::Button::selectable(on, RichText::new(p.word()).small())
                                        .truncate(),
                                )
                                .note("Sticks to this point, or stretches along this edge. It stays where it is on the screen you're looking at.")
                                .clicked()
                                && let Some(it) = item
                            {
                                e.place = p.apply(it.rect, laid.parent_rect(e.id), scale);
                            }
                            if n % 3 == 2 && n < 9 || n == 11 || n == 14 {
                                ui.end_row();
                            }
                        }
                    });
                    for (a, word) in [(0, "Across"), (1, "Down")] {
                        axis_editor(ui, a, word, e.place.axis_mut(a));
                    }
                }
            }
        });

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
                let screens: Vec<String> = self
                    .game_ui
                    .doc
                    .screens
                    .iter()
                    .map(|s| s.name.clone())
                    .collect();
                sections.show(ui, "pressed", Sec::Links, "When pressed", summary, |ui| {
                    actions_editor(ui, &mut b.actions, &screens, e.name.trim());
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
                        value_name(ui, &mut b.value);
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
                        value_name(ui, &mut s.value);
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
                        value_name(ui, &mut t.value);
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

    fn checks_section(&mut self, ui: &mut egui::Ui) {
        let names = RuleNames::of(&self.logic.behaviours);
        let g = &self.game_ui;
        let issues = tf_ui::check(
            &g.doc,
            &|n| names.has_variable(n),
            &|b| names.listens(b),
            &Estimate,
        );
        let here: Vec<_> = issues
            .iter()
            .filter(|i| i.screen == g.screen || i.element.is_none())
            .collect();
        let others = issues.len() - here.len();
        ui.add_space(6.0);
        if issues.is_empty() {
            ui_kit::heading(ui, Sec::Play, "Checks: all clear");
            ui.label(RichText::new("Text is big enough and clear on every preview screen, and every button does something.").weak());
            return;
        }
        ui_kit::heading(ui, Sec::Look, &format!("Things to check: {}", issues.len()));
        let mut show = None;
        for i in here.iter().take(8) {
            ui.horizontal_wrapped(|ui| {
                ui.label(&i.message);
                if let Some(id) = i.element
                    && ui.small_button("Show me").note("Picks it.").clicked()
                {
                    show = Some(id);
                }
            });
        }
        if others > 0 {
            ui.label(RichText::new(format!("{others} more on other screens.")).weak());
        }
        if let Some(id) = show {
            self.game_ui.picked = Some(id);
        }
    }
}

fn tree_row(
    ui: &mut egui::Ui,
    e: &Element,
    depth: usize,
    picked: Option<model::ElementId>,
    pick: &mut Option<model::ElementId>,
    flip: &mut Option<model::ElementId>,
) {
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 14.0);
        let eye = if e.shown { "Shown" } else { "Hidden" };
        if ui
            .small_button(eye)
            .note("Hides it in the game and on the canvas, without deleting it.")
            .clicked()
        {
            *flip = Some(e.id);
        }
        let mut text = RichText::new(format!("{}: {}", e.kind.word(), e.name.trim()));
        if !e.shown {
            text = text.weak();
        }
        if ui
            .add(egui::Button::selectable(picked == Some(e.id), text))
            .note("Picks it, to change it in the Inspector.")
            .clicked()
        {
            *pick = Some(e.id);
        }
    });
    for c in &e.children {
        tree_row(ui, c, depth + 1, picked, pick, flip);
    }
}

fn axis_editor(ui: &mut egui::Ui, a: usize, word: &str, axis: &mut Axis) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(word).strong());
        let mut stretch = axis.is_stretch();
        let before = stretch;
        ui.radio_value(&mut stretch, false, "Sticks to")
            .note("Keeps its size, and stays the same distance from one point.");
        ui.radio_value(&mut stretch, true, "Stretches")
            .note("Stretches between two points, keeping a gap at each end.");
        if stretch != before {
            *axis = if stretch {
                Axis::stretch(0.0, 0.0)
            } else {
                Axis::stick(0.5, 0.0, 200.0)
            };
        }
    });
    let points = |a: usize| -> [&'static str; 3] {
        if a == 0 {
            ["Left", "Centre", "Right"]
        } else {
            ["Top", "Middle", "Bottom"]
        }
    };
    match axis {
        Axis::Stick {
            at,
            pivot,
            pos,
            size,
        } => {
            ui.horizontal(|ui| {
                for (word, v) in points(a).into_iter().zip([0.0, 0.5, 1.0]) {
                    if ui.selectable_label(*at == v && *pivot == v, word).clicked() {
                        *at = v;
                        *pivot = v;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(if a == 0 { "Moved across" } else { "Moved down" });
                ui.add(egui::DragValue::new(pos).speed(1.0).suffix(" px"))
                    .note("Pixels from that point, at the reference size. Minus goes left or up.");
                ui.label(if a == 0 { "Width" } else { "Height" });
                ui.add(
                    egui::DragValue::new(size)
                        .speed(1.0)
                        .range(0.0..=8000.0)
                        .suffix(" px"),
                );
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
        .note("At the reference size. It grows and shrinks with the screen.");
        ui.label("Colour");
        ui.color_edit_button_srgba_unmultiplied(&mut style.colour);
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
            .note("A dark edge around each letter, so it reads over any part of the game.");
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

fn value_name(ui: &mut egui::Ui, v: &mut String) {
    ui.horizontal(|ui| {
        ui.label("Variable");
        ui.text_edit_singleline(v)
            .note("The variable it shows or sets, as Set variable and Variable boxes name it, or Vars[\"...\"] in C#. UiScale is the player's Menu and text size.");
    });
}

fn actions_editor(ui: &mut egui::Ui, actions: &mut Vec<Action>, screens: &[String], button: &str) {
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
                Action::ShowScreen { screen } | Action::HideScreen { screen } => {
                    let shown = if screen.trim().is_empty() && blank {
                        "This screen".to_string()
                    } else if screen.trim().is_empty() {
                        "Pick a screen".to_string()
                    } else {
                        screen.clone()
                    };
                    egui::ComboBox::from_id_salt(("game_ui_action_screen", i))
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            if blank {
                                ui.selectable_value(screen, String::new(), "This screen");
                            }
                            for s in screens {
                                ui.selectable_value(screen, s.clone(), s);
                            }
                        });
                }
                Action::SendMessage { message } => {
                    ui.text_edit_singleline(message).note(
                        "When a message arrives boxes with this name start on the next step.",
                    );
                }
                Action::SetValue { value, to } => {
                    ui.add(
                        egui::TextEdit::singleline(value)
                            .desired_width(90.0)
                            .hint_text("variable"),
                    );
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
        .clicked()
    {
        actions.push(Action::HideScreen {
            screen: String::new(),
        });
    }
}
