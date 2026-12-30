//! The shared look for Inspector panels: labelled, colour-coded sections
//! with an icon, where only one section is open at a time.
//!
//! Every panel follows the same pattern (docs/UI-RULES.md, "Sections"):
//! 1. What you need right now sits at the top, always open (for example
//!    Play and Moment in Effects mode). Keep it to one or two rows.
//! 2. Everything else is in [`Sections`]. Each section has a [`Kind`], which
//!    gives it its icon and colour, a plain title, and a short summary that
//!    shows while it is closed, so you can read the state without opening it.
//! 3. Opening a section closes the one that was open, so the panel never
//!    turns into one long scroll.
//!
//! Use the same [`Kind`] for the same sort of setting in every mode, so a
//! colour and an icon always mean the same thing.

mod glyph;
pub use glyph::Glyph;

use crate::help::Note;
use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, Vec2, pos2, vec2,
};

/// What sort of settings a section holds. Gives the icon and the colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Presets and quick starts.
    Start,
    /// Playing, time and the preview.
    Play,
    /// Lists of parts to pick from: emitters, layers, models, tracks.
    Parts,
    /// When and how many: rates, counts, timing.
    Amount,
    /// Where things are and their shape: brushes, emitter shapes, sizes in space.
    Shape,
    /// How things move: speed, forces, gravity, spin.
    Motion,
    /// How things look: colour, material, size over life, light.
    Look,
    /// The world around: water, wind, weather, the stage.
    World,
    /// Links between parts: one thing starting another.
    Links,
    /// Saving, opening and exporting.
    Files,
    /// Rarely needed settings.
    More,
}

impl Kind {
    pub const ALL: [Kind; 11] = [
        Self::Start,
        Self::Play,
        Self::Parts,
        Self::Amount,
        Self::Shape,
        Self::Motion,
        Self::Look,
        Self::World,
        Self::Links,
        Self::Files,
        Self::More,
    ];

    /// The word shown on hover, so the colour never stands alone.
    pub fn word(self) -> &'static str {
        match self {
            Self::Start => "Quick start",
            Self::Play => "Play and preview",
            Self::Parts => "Parts",
            Self::Amount => "When and how many",
            Self::Shape => "Place and shape",
            Self::Motion => "Movement",
            Self::Look => "Look",
            Self::World => "Surroundings",
            Self::Links => "Links",
            Self::Files => "Files",
            Self::More => "More settings",
        }
    }

    /// The section colour, picked to read on both light and dark panels.
    pub fn colour(self, dark: bool) -> Color32 {
        let (d, l) = match self {
            Self::Start => ([0x6F, 0xA8, 0xDC], [0x2F, 0x6F, 0xA8]),
            Self::Play => ([0x6C, 0xC3, 0xB5], [0x23, 0x7A, 0x6E]),
            Self::Parts => ([0xC9, 0xB4, 0x8C], [0x7A, 0x63, 0x3C]),
            Self::Amount => ([0x9C, 0xCB, 0x7A], [0x4C, 0x7A, 0x2C]),
            Self::Shape => ([0x93, 0xA8, 0xEA], [0x3D, 0x55, 0xA8]),
            Self::Motion => ([0xE3, 0x9B, 0x6B], [0xA6, 0x5A, 0x25]),
            Self::Look => ([0xC7, 0x9B, 0xE0], [0x7A, 0x3F, 0x9E]),
            Self::World => ([0x6F, 0xC9, 0xE3], [0x1F, 0x78, 0x94]),
            Self::Links => ([0xE0, 0x8F, 0xA8], [0xA3, 0x3A, 0x5C]),
            Self::Files => ([0xA9, 0xB0, 0xB8], [0x55, 0x5C, 0x64]),
            Self::More => ([0x8C, 0x94, 0x9C], [0x6A, 0x70, 0x78]),
        };
        let c = if dark { d } else { l };
        Color32::from_rgb(c[0], c[1], c[2])
    }

    /// Draws the icon inside `rect` (a square) in `colour`.
    pub fn paint_icon(self, painter: &egui::Painter, rect: Rect, colour: Color32) {
        let c = rect.center();
        let r = rect.width() * 0.5;
        let line = Stroke::new((r * 0.18).max(1.4), colour);
        let at = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
        match self {
            Self::Start => {
                // A five-pointed star.
                let points = (0..10)
                    .map(|i| {
                        let a =
                            std::f32::consts::PI * (i as f32 / 5.0) - std::f32::consts::FRAC_PI_2;
                        let len = if i % 2 == 0 { 0.95 } else { 0.42 };
                        at(a.cos() * len, a.sin() * len + 0.08)
                    })
                    .collect();
                painter.add(Shape::closed_line(points, line));
            }
            Self::Play => {
                painter.add(Shape::convex_polygon(
                    vec![at(-0.55, -0.75), at(0.8, 0.0), at(-0.55, 0.75)],
                    colour,
                    Stroke::NONE,
                ));
            }
            Self::Parts => {
                for y in [-0.6, 0.0, 0.6] {
                    painter.circle_filled(at(-0.7, y), r * 0.14, colour);
                    painter.line_segment([at(-0.35, y), at(0.85, y)], line);
                }
            }
            Self::Amount => {
                for (i, h) in [0.6, 1.1, 1.6].into_iter().enumerate() {
                    let x = -0.8 + i as f32 * 0.6;
                    painter.rect_filled(
                        Rect::from_min_max(at(x, 0.85 - h), at(x + 0.42, 0.85)),
                        CornerRadius::same(1),
                        colour,
                    );
                }
            }
            Self::Shape => {
                // A box seen from a corner.
                let hex: Vec<Pos2> = (0..6)
                    .map(|i| {
                        let a = std::f32::consts::PI / 3.0 * i as f32 + std::f32::consts::FRAC_PI_6;
                        at(a.cos() * 0.9, a.sin() * 0.9)
                    })
                    .collect();
                painter.add(Shape::closed_line(hex, line));
                let mid = at(0.0, 0.0);
                painter.line_segment([mid, at(0.0, 0.9)], line);
                painter.line_segment([mid, at(-0.78, -0.45)], line);
                painter.line_segment([mid, at(0.78, -0.45)], line);
            }
            Self::Motion => {
                // An arrow with two speed lines behind it.
                painter.line_segment([at(-0.2, -0.45), at(0.75, -0.45)], line);
                painter.line_segment([at(0.75, -0.45), at(0.4, -0.8)], line);
                painter.line_segment([at(0.75, -0.45), at(0.4, -0.1)], line);
                painter.line_segment([at(-0.85, 0.2), at(0.45, 0.2)], line);
                painter.line_segment([at(-0.55, 0.7), at(0.2, 0.7)], line);
            }
            Self::Look => {
                // A paint palette: a ring with three spots.
                painter.circle_stroke(c, r * 0.85, line);
                for (x, y) in [(-0.35, -0.3), (0.3, -0.35), (0.35, 0.3)] {
                    painter.circle_filled(at(x, y), r * 0.17, colour);
                }
            }
            Self::World => {
                // A water drop: a point at the top over a round bottom.
                let mut points = vec![at(0.0, -0.95)];
                for i in 0..=12 {
                    let a = (-25.0 + 230.0 * i as f32 / 12.0).to_radians();
                    points.push(at(0.6 * a.cos(), 0.28 + 0.6 * a.sin()));
                }
                painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
            }
            Self::Links => {
                painter.circle_stroke(at(-0.32, 0.0), r * 0.5, line);
                painter.circle_stroke(at(0.32, 0.0), r * 0.5, line);
            }
            Self::Files => {
                let points = vec![
                    at(-0.9, -0.6),
                    at(-0.3, -0.6),
                    at(-0.1, -0.35),
                    at(0.9, -0.35),
                    at(0.9, 0.75),
                    at(-0.9, 0.75),
                ];
                painter.add(Shape::closed_line(points, line));
            }
            Self::More => {
                for x in [-0.6, 0.0, 0.6] {
                    painter.circle_filled(at(x, 0.0), r * 0.17, colour);
                }
            }
        }
    }
}

/// A row of a panel that is always open: the icon and a plain title.
/// For the "what you need right now" part at the top of a panel.
pub fn heading(ui: &mut egui::Ui, kind: Kind, title: &str) {
    let colour = kind.colour(ui.visuals().dark_mode);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        kind.paint_icon(ui.painter(), rect, colour);
        ui.label(egui::RichText::new(title).strong().color(colour))
            .note(kind.word());
    });
}

/// The Inspector's header: what you are editing, in its colour, with where
/// it is underneath ("in Rules 1"). Unity's Inspector and Unreal's Details
/// panel both name the selection at the top, so a field is never edited by
/// mistake on the wrong thing.
pub fn editing_header(ui: &mut egui::Ui, kind: Kind, what: &str, name: &str, place: &str) {
    let colour = kind.colour(ui.visuals().dark_mode);
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(Stroke::new(1.0, colour))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                kind.paint_icon(ui.painter(), rect, colour);
                ui.label(
                    egui::RichText::new(format!("{what} \u{b7} {name}"))
                        .strong()
                        .color(colour),
                )
                .note(format!(
                    "{what}\nThe Inspector is showing this {}. Pick something else to change it.",
                    what.to_lowercase()
                ));
            });
            if !place.is_empty() {
                ui.label(egui::RichText::new(place).weak());
            }
        });
}

/// A one-line text box that changes `value` only when you press Enter or
/// click somewhere else; Esc puts back what was there. While you type, the
/// text lives in the box alone, so nothing is renamed letter by letter and
/// the box keeps the keyboard. Like Unity's delayed text fields. Gives the
/// box's response and whether `value` changed.
pub fn commit_text(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    value: &mut String,
    width: f32,
) -> (egui::Response, bool) {
    let id = ui.make_persistent_id(("commit_text", id_salt));
    let draft_id = id.with("draft");
    let mut draft = ui
        .data(|d| d.get_temp::<String>(draft_id))
        .unwrap_or_else(|| value.clone());
    let resp = ui.add(
        egui::TextEdit::singleline(&mut draft)
            .id(id)
            .desired_width(width),
    );
    // A press anywhere else ends the typing here, in that same frame. On
    // the release the click may change what the panel shows (pick another
    // field, say), and this box would not be drawn again to keep the name.
    let pressed_elsewhere =
        resp.has_focus() && ui.input(|i| i.pointer.any_pressed()) && !resp.contains_pointer();
    let mut changed = false;
    if resp.lost_focus() || pressed_elsewhere {
        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if !cancel && draft != *value {
            *value = draft;
            changed = true;
        }
        ui.data_mut(|d| d.remove::<String>(draft_id));
        if pressed_elsewhere {
            resp.surrender_focus();
        }
    } else if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(draft_id, draft));
    } else {
        ui.data_mut(|d| d.remove::<String>(draft_id));
    }
    (resp, changed)
}

/// A part of a panel: a folding section, or with `plain` just its
/// contents, for when the Inspector shows that one thing on its own.
pub fn part(
    ui: &mut egui::Ui,
    plain: bool,
    title: impl Into<egui::WidgetText>,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    default_open: bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    if plain {
        add(ui);
    } else {
        egui::CollapsingHeader::new(title)
            .id_salt(id_salt)
            .default_open(default_open)
            .show(ui, add);
    }
}

/// Every icon and colour with its word, for Help > Section colours.
pub fn legend(ui: &mut egui::Ui) {
    for kind in Kind::ALL {
        let colour = kind.colour(ui.visuals().dark_mode);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            kind.paint_icon(ui.painter(), rect, colour);
            ui.label(kind.word());
        });
    }
}

/// The title band over a list in the left column (Fields, Behaviours,
/// Models): the section colour down its left edge, the icon, the title,
/// how many there are, and the list's buttons (Add) at the right. A
/// slimmer cousin of a section header, so lists and sections read as one
/// family: the same colour means the same sort of thing.
pub fn list_header(
    ui: &mut egui::Ui,
    kind: Kind,
    title: &str,
    count: Option<usize>,
    buttons: impl FnOnce(&mut egui::Ui),
) {
    let colour = kind.colour(ui.visuals().dark_mode);
    let fill = ui.visuals().faint_bg_color;
    let r = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin {
            left: 10,
            right: 4,
            top: 3,
            bottom: 3,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                kind.paint_icon(ui.painter(), rect, colour);
                ui.label(egui::RichText::new(title).strong())
                    .note(format!("{title}\n{}", kind.word()));
                if let Some(n) = count {
                    ui.label(egui::RichText::new(n.to_string()).weak());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), buttons);
            });
        })
        .response
        .rect;
    ui.painter().rect_filled(
        Rect::from_min_size(r.min, vec2(3.0, r.height())),
        CornerRadius {
            nw: 5,
            sw: 5,
            ne: 0,
            se: 0,
        },
        colour,
    );
    ui.add_space(2.0);
}

/// A small chip with a coloured dot and a word: a field's type (float,
/// bool), a row's kind. The colour matches the graph's dots for that type.
pub fn tag(colour: Color32, word: &str) -> egui::Atom<'static> {
    let word = word.to_owned();
    egui::Atom::paint(
        vec2(8.0 + 7.5 * word.len() as f32, 14.0),
        move |ui, args| {
            let r = args.rect;
            ui.painter()
                .circle_filled(pos2(r.left() + 4.0, r.center().y), 3.5, colour);
            ui.painter().text(
                pos2(r.left() + 11.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                &word,
                egui::FontId::monospace(12.5),
                args.fallback_text_color.gamma_multiply(0.8),
            );
        },
    )
}

/// How something stands, for a [`status`] pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Off or not started: grey.
    Off,
    /// Starting or waiting: amber.
    Busy,
    /// Running and fine: green.
    Good,
    /// Something to fix: red.
    Problem,
}

impl Tone {
    pub fn colour(self, dark: bool) -> Color32 {
        let (d, l) = match self {
            Self::Off => ([0x8C, 0x94, 0x9C], [0x6A, 0x70, 0x78]),
            Self::Busy => ([0xE0, 0xB9, 0x6A], [0x9A, 0x6B, 0x10]),
            Self::Good => ([0x9C, 0xCB, 0x7A], [0x3E, 0x7A, 0x22]),
            Self::Problem => ([0xE0, 0x7A, 0x7A], [0xB0, 0x30, 0x30]),
        };
        let c = if dark { d } else { l };
        Color32::from_rgb(c[0], c[1], c[2])
    }
}

/// A coloured dot as a part of a button ("Not saved", "Notices: 2"), so
/// its state reads by colour too; the button's word still says it.
pub fn dot<'a>(tone: Tone, dark: bool) -> egui::Atom<'a> {
    let colour = tone.colour(dark);
    egui::Atom::paint(vec2(10.0, 10.0), move |ui, args| {
        ui.painter().circle_filled(args.rect.center(), 4.0, colour);
    })
}

/// A pill with a coloured dot and a word ("On", "Starting", "Off"), so a
/// state reads by colour at a glance and by its word for certain.
pub fn status(ui: &mut egui::Ui, tone: Tone, word: &str) -> egui::Response {
    let colour = tone.colour(ui.visuals().dark_mode);
    egui::Frame::new()
        .fill(colour.gamma_multiply(0.18))
        .stroke(Stroke::new(1.0, colour.gamma_multiply(0.7)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.spacing_mut().interact_size.y = 16.0;
                let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 4.0, colour);
                ui.label(egui::RichText::new(word).color(colour).strong());
            });
        })
        .response
}

/// A row of count tiles ("11 boxes", "1 field") in their section colours,
/// so what something holds reads before any list is opened.
pub fn counts(ui: &mut egui::Ui, tiles: &[(Kind, usize, &str)]) {
    let dark = ui.visuals().dark_mode;
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let w = ((ui.available_width() - gap * (tiles.len() as f32 - 1.0)) / tiles.len() as f32)
            .max(60.0);
        for (kind, n, word) in tiles {
            let colour = kind.colour(dark);
            egui::Frame::new()
                .fill(colour.gamma_multiply(0.12))
                .stroke(Stroke::new(1.0, colour.gamma_multiply(0.5)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(w - 18.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                            kind.paint_icon(ui.painter(), rect, colour);
                            ui.label(
                                egui::RichText::new(n.to_string())
                                    .size(19.0)
                                    .strong()
                                    .color(colour),
                            );
                        });
                        ui.label(egui::RichText::new(*word).weak());
                    });
                })
                .response
                .note(format!("{n} {word}\n{}", kind.word()));
        }
    });
}

/// The italic line under a tool's name that says what it does, as the
/// Terrain brush has ("Paints Grass under the circle.").
pub fn does(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).italics().weak());
}

/// A group of sections in one panel, of which one at a time is open.
pub struct Sections {
    id: egui::Id,
    first_open: Option<&'static str>,
}

const HEADER_HEIGHT: f32 = 46.0;

impl Sections {
    /// `id_salt` names the panel, so each panel keeps its own open section.
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self {
            id: egui::Id::unique(("ui_kit_sections", id_salt)),
            first_open: None,
        }
    }

    /// The section that is open before the user picks one.
    pub fn first_open(mut self, key: &'static str) -> Self {
        self.first_open = Some(key);
        self
    }

    /// The key of the open section, if any.
    pub fn open(&self, ctx: &egui::Context) -> Option<String> {
        let first = self.first_open.map(String::from);
        ctx.data_mut(|d| d.get_persisted_mut_or(self.id, first).clone())
    }

    /// Open this section now, as if it had been clicked (a guide taking
    /// you to a setting).
    pub fn open_now(&self, ctx: &egui::Context, key: &str) {
        self.set_open(ctx, Some(key.to_owned()));
    }

    fn set_open(&self, ctx: &egui::Context, key: Option<String>) {
        ctx.data_mut(|d| d.insert_persisted(self.id, key));
    }

    /// One section. `key` must be unique in this group and stay the same
    /// between frames. `summary` shows on the header while it is closed.
    pub fn show<R>(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        kind: Kind,
        title: &str,
        summary: impl Into<String>,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<R> {
        let open = self.open(ui.ctx()).as_deref() == Some(key);
        if header(ui, kind, title, &summary.into(), open).clicked() {
            self.set_open(ui.ctx(), (!open).then(|| key.to_owned()));
            ui.ctx().request_repaint();
        }
        if !open {
            return None;
        }
        let colour = kind.colour(ui.visuals().dark_mode);
        let inner = egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 14,
                right: 2,
                top: 4,
                bottom: 10,
            })
            .show(ui, add);
        let rect = inner.response.rect;
        ui.painter().vline(
            rect.left() + 4.0,
            rect.top()..=rect.bottom() - 4.0,
            Stroke::new(2.0, colour.gamma_multiply(0.55)),
        );
        Some(inner.inner)
    }
}

/// The clickable header: colour bar, icon, title, summary and an arrow.
fn header(ui: &mut egui::Ui, kind: Kind, title: &str, summary: &str, open: bool) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let colour = kind.colour(dark);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEADER_HEIGHT), Sense::click());
    let hover = if summary.is_empty() {
        format!("{title}\n{}", kind.word())
    } else {
        format!("{title}: {summary}\n{}", kind.word())
    };
    let response = response.note(hover);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::DisclosureTriangle, true, open, title)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let visuals = ui.visuals();
    let fill = if response.hovered() {
        visuals.widgets.hovered.weak_bg_fill
    } else if open {
        visuals.widgets.inactive.weak_bg_fill
    } else {
        visuals.faint_bg_color
    };
    let text = visuals.text_color();
    let weak = visuals.weak_text_color();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(6), fill);
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(4.0, rect.height())),
        CornerRadius {
            nw: 6,
            sw: 6,
            ne: 0,
            se: 0,
        },
        colour,
    );
    let icon = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(18.0));
    kind.paint_icon(&painter, icon, colour);

    // The arrow at the right: pointing right when closed, down when open.
    let a = pos2(rect.right() - 16.0, rect.center().y);
    let arrow = if open {
        vec![
            a + vec2(-5.0, -3.0),
            a + vec2(5.0, -3.0),
            a + vec2(0.0, 3.0),
        ]
    } else {
        vec![
            a + vec2(-3.0, -5.0),
            a + vec2(3.0, 0.0),
            a + vec2(-3.0, 5.0),
        ]
    };
    painter.add(Shape::convex_polygon(arrow, weak, Stroke::NONE));

    // Title on top, the summary under it, so neither gets cut short.
    let left = rect.left() + 40.0;
    let room = rect.right() - 30.0 - left;
    let line = |text: &str, size: f32, colour: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_owned(),
            egui::FontId::proportional(size),
            colour,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(10.0));
        painter.layout_job(job)
    };
    let title_galley = line(title, 15.0, text);
    if summary.is_empty() {
        let y = rect.center().y - title_galley.size().y * 0.5;
        painter.galley(pos2(left, y), title_galley, text);
    } else {
        let summary_galley = line(summary, 12.5, weak);
        let total = title_galley.size().y + summary_galley.size().y;
        let top = rect.center().y - total * 0.5;
        let below = top + title_galley.size().y;
        painter.galley(pos2(left, top), title_galley, text);
        painter.galley(pos2(left, below), summary_galley, weak);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_own_colour_and_word() {
        for dark in [true, false] {
            for (i, a) in Kind::ALL.iter().enumerate() {
                for b in &Kind::ALL[i + 1..] {
                    assert_ne!(a.word(), b.word());
                    if !matches!((a, b), (Kind::Files, Kind::More)) {
                        assert_ne!(a.colour(dark), b.colour(dark), "{a:?} and {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn opening_a_section_closes_the_other() {
        let ctx = egui::Context::default();
        let s = Sections::new("test").first_open("a");
        assert_eq!(s.open(&ctx).as_deref(), Some("a"));
        s.set_open(&ctx, Some("b".into()));
        assert_eq!(s.open(&ctx).as_deref(), Some("b"));
        s.set_open(&ctx, None);
        assert_eq!(s.open(&ctx), None);
    }
}

/// Give a number box a name of its own for screen readers and the guides,
/// such as "Size x", where the row shows only "x" beside it.
pub fn name_number(r: &egui::Response, name: &str, value: f64) {
    r.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name);
        info.value = Some(value);
        info
    });
}

/// Give a text box a name of its own for screen readers and the guides,
/// such as "Name", where the label beside it isn't joined to it.
pub fn name_text(r: &egui::Response, name: &str, value: &str) {
    r.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::TextInput, true, name);
        info.current_text_value = Some(value.to_owned());
        info
    });
}
