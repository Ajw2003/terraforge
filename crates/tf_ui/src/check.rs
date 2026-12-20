//! Checks a UI for things players trip over: text too small to read, low
//! contrast, buttons too small to hit or that do nothing, elements off the
//! edge on some screens, and fill-ins naming values nothing sets.

use std::collections::BTreeMap;

use crate::layout::{Measure, lay_out};
use crate::model::{Action, Element, ElementId, Kind, UiDoc, walk};
use crate::scale::PREVIEWS;
use crate::{Rect, Rgba, UI_SCALE};

/// Smallest readable text, in pixels on a 1080-high screen.
pub const SMALLEST_TEXT: f32 = 18.0;
/// Smallest button side, in pixels on a 1080-high screen.
pub const SMALLEST_BUTTON: f32 = 44.0;
/// Text this big (on a 1080p screen) counts as large for contrast.
pub const LARGE_TEXT: f32 = 24.0;

/// One thing to fix.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub screen: usize,
    pub element: Option<ElementId>,
    pub message: String,
    /// What sort of problem it is, so the editor can walk you to the fix.
    pub kind: IssueKind,
}

/// What sort of problem an [`Issue`] is. The words for the player are in
/// [`Issue::message`]; this says where the fix is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssueKind {
    /// No screen is shown when play starts.
    NothingAtStart,
    /// Text over the game with no outline, shadow or panel behind it.
    NoBacking,
    /// Text that doesn't stand out enough from what is behind it.
    LowContrast,
    /// A fill-in such as {Score}, or a bar, names a variable nothing sets.
    NoVariable { name: String, bar: bool },
    /// A bar, slider or toggle names no value.
    NoValue,
    /// A button with no action and nothing listening for it.
    DoesNothing,
    /// Two buttons on one screen have the same name.
    SameName,
    /// A Show screen action names no screen.
    NoScreenNamed,
    /// A Show or Hide screen action names a screen that doesn't exist.
    MissingScreen { name: String },
    /// Text too small on one preview screen (an index into [`PREVIEWS`]).
    SmallText { preview: usize },
    /// A button or other control too small to hit on one preview screen.
    SmallButton { preview: usize },
    /// Goes off the edge on one preview screen.
    OffEdge { preview: usize },
}

impl IssueKind {
    /// A few words saying what is wrong, for the list's first line.
    pub fn title(&self, name: &str) -> String {
        match self {
            Self::NothingAtStart => "No screen shows when play starts".into(),
            Self::NoBacking => format!("{name} may be hard to read over the game"),
            Self::LowContrast => format!("{name} is hard to read"),
            Self::NoVariable { name: v, .. } => format!("{v} has no variable yet"),
            Self::NoValue => format!("{name} names no value"),
            Self::DoesNothing => format!("{name} does nothing yet"),
            Self::SameName => format!("Two buttons are called {name}"),
            Self::NoScreenNamed => format!("{name} opens no screen"),
            Self::MissingScreen { name: s } => format!("{name} opens {s}, which doesn't exist"),
            Self::SmallText { preview } => {
                format!("{name} is too small on a {}", PREVIEWS[*preview].name)
            }
            Self::SmallButton { preview } => {
                format!("{name} is hard to hit on a {}", PREVIEWS[*preview].name)
            }
            Self::OffEdge { preview } => {
                format!("{name} goes off the edge on a {}", PREVIEWS[*preview].name)
            }
        }
    }

    /// The preview screen the problem shows on, if it only shows on one.
    pub fn preview(&self) -> Option<usize> {
        match self {
            Self::SmallText { preview }
            | Self::SmallButton { preview }
            | Self::OffEdge { preview } => Some(*preview),
            _ => None,
        }
    }
}

/// How much brighter one colour is than another, from 1 (the same) to 21
/// (black on white), as the web's accessibility rules (WCAG) measure it.
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn luminance(c: Rgba) -> f32 {
    let ch = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.039_28 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2])
}

/// `top` laid over `under` (which is taken as solid).
pub fn over(top: Rgba, under: Rgba) -> Rgba {
    let a = top[3] as f32 / 255.0;
    let mix = |i: usize| (top[i] as f32 * a + under[i] as f32 * (1.0 - a)).round() as u8;
    [mix(0), mix(1), mix(2), 255]
}

/// The contrast a text style needs at this size (pixels on a 1080p screen).
pub fn needed_contrast(size: f32) -> f32 {
    if size >= LARGE_TEXT { 3.0 } else { 4.5 }
}

/// Checks the whole UI. `has_value` says whether a variable or value of
/// that name exists; `listened` whether a graph or script listens for a
/// button of that name.
pub fn check(
    doc: &UiDoc,
    has_value: &dyn Fn(&str) -> bool,
    listened: &dyn Fn(&str) -> bool,
    m: &dyn Measure,
) -> Vec<Issue> {
    let mut out = Vec::new();
    if !doc.screens.is_empty() && !doc.screens.iter().any(|s| s.shown_at_start) {
        out.push(Issue {
            screen: 0,
            element: None,
            message:
                "No screen is shown when play starts. Tick Shown at start on your HUD or main menu."
                    .into(),
            kind: IssueKind::NothingAtStart,
        });
    }
    for (si, s) in doc.screens.iter().enumerate() {
        // Two buttons of one name on different screens (Quit on the main
        // menu and on Pause) mean the same thing; on one screen they can't
        // be told apart.
        let mut buttons: BTreeMap<String, usize> = BTreeMap::new();
        for e in walk(&s.elements) {
            if matches!(e.kind, Kind::Button(_)) {
                *buttons.entry(e.name.trim().to_lowercase()).or_default() += 1;
            }
        }
        let mut issue = |element: &Element, kind: IssueKind, message: String| {
            out.push(Issue {
                screen: si,
                element: Some(element.id),
                message,
                kind,
            })
        };
        // Things that don't depend on the screen size.
        let mut with_bg = Vec::new();
        backgrounds(&s.elements, None, &mut with_bg);
        for (e, bg) in &with_bg {
            let name = e.name.trim();
            if let Some((text, style)) = e.kind.text() {
                let bg = match e.kind {
                    Kind::Button(ref b) if b.look.fill[3] >= 128 => Some(b.look.fill),
                    _ => *bg,
                };
                match bg {
                    None if !style.outline && !style.shadow && !text.trim().is_empty() => issue(
                        e,
                        IssueKind::NoBacking,
                        format!(
                            "{name} is over the game with no outline, shadow or panel behind it. The game's colours change, so it may be hard to read. Turn on Outline."
                        ),
                    ),
                    Some(bg) => {
                        let back = over(bg, [0, 0, 0, 255]);
                        let ratio = contrast(over(style.colour, back), back);
                        let need = needed_contrast(style.size);
                        if ratio + 1e-3 < need {
                            issue(
                                e,
                                IssueKind::LowContrast,
                                format!(
                                    "{name} has a contrast of {ratio:.1} to 1 with what is behind it. Text this size needs at least {need} to 1. Make the text lighter or the panel darker."
                                ),
                            );
                        }
                    }
                    None => {}
                }
                for n in crate::text::names(text) {
                    if !n.eq_ignore_ascii_case(UI_SCALE) && !has_value(&n) {
                        issue(
                            e,
                            IssueKind::NoVariable {
                                name: n.clone(),
                                bar: false,
                            },
                            format!(
                                "No variable is called {n} yet, so {name} shows 0 there. Set it with a Set variable box, or check the spelling."
                            ),
                        );
                    }
                }
            }
            if let Some(v) = e.kind.value() {
                let v = v.trim();
                if v.is_empty() {
                    issue(
                        e,
                        IssueKind::NoValue,
                        format!("{name} names no value. Type the variable it shows or sets."),
                    );
                } else if !v.eq_ignore_ascii_case(UI_SCALE)
                    && !has_value(v)
                    && matches!(e.kind, Kind::Bar(_))
                {
                    issue(
                        e,
                        IssueKind::NoVariable {
                            name: v.to_owned(),
                            bar: true,
                        },
                        format!(
                            "No variable is called {v} yet, so the bar {name} stays empty. Set it with a Set variable box."
                        ),
                    );
                }
            }
            if let Kind::Button(b) = &e.kind {
                if b.actions.is_empty() && !listened(name) {
                    issue(
                        e,
                        IssueKind::DoesNothing,
                        format!(
                            "{name} does nothing yet. Add an action under When pressed, or a When a button is pressed box named {name}."
                        ),
                    );
                }
                if buttons.get(&name.to_lowercase()).copied().unwrap_or(0) > 1 {
                    issue(
                        e,
                        IssueKind::SameName,
                        format!(
                            "More than one button on this screen is called {name}, so the Logic graph can't tell them apart. Rename one."
                        ),
                    );
                }
                for a in &b.actions {
                    if let Action::ShowScreen { screen, .. } | Action::HideScreen { screen, .. } = a
                    {
                        let blank = screen.trim().is_empty();
                        if blank && matches!(a, Action::ShowScreen { .. }) {
                            issue(
                                e,
                                IssueKind::NoScreenNamed,
                                format!("{name}: Show screen names no screen yet."),
                            );
                        } else if !blank && doc.screen_index(screen).is_none() {
                            issue(
                                e,
                                IssueKind::MissingScreen {
                                    name: screen.trim().to_owned(),
                                },
                                format!("{name}: there is no screen called {}.", screen.trim()),
                            );
                        }
                    }
                }
            }
        }
        // Things that change with the screen size: one issue per element.
        let mut small_text = BTreeMap::new();
        let mut small_button = BTreeMap::new();
        let mut off = BTreeMap::new();
        for (pi, p) in PREVIEWS.iter().enumerate() {
            let view = doc.scaling.safe(Rect::new(0.0, 0.0, p.size[0], p.size[1]));
            let full = Rect::new(0.0, 0.0, p.size[0], p.size[1]);
            let scale = doc.scaling.scale(p.size, 1.0);
            let per_1080 = p.size[0].min(p.size[1]) / 1080.0;
            let laid = lay_out(s, view, scale, m);
            for e in walk(&s.elements) {
                let Some(r) = laid.rect(e.id) else { continue };
                if let Some((text, style)) = e.kind.text()
                    && !text.trim().is_empty()
                {
                    let shown = crate::text::fill(text, &|_| Some(0.0));
                    let f = crate::text::fit(&shown, style, r.w, r.h, scale, m);
                    let as_1080 = f.px / per_1080;
                    if as_1080 + 0.05 < SMALLEST_TEXT {
                        small_text.entry(e.id).or_insert((e, pi, as_1080));
                    }
                }
                if e.kind.interactive() {
                    let side = r.w.min(r.h) / per_1080;
                    if side + 0.05 < SMALLEST_BUTTON {
                        small_button.entry(e.id).or_insert((e, pi, side));
                    }
                }
                let edge = 1.0;
                if r.x < full.x - edge
                    || r.y < full.y - edge
                    || r.right() > full.right() + edge
                    || r.bottom() > full.bottom() + edge
                {
                    off.entry(e.id).or_insert((e, pi));
                }
            }
        }
        for (_, (e, pi, px)) in small_text {
            let screen = PREVIEWS[pi].name;
            issue(
                e,
                IssueKind::SmallText { preview: pi },
                format!(
                    "{} has text of {px:.0} px on a {screen} (as on a 1080p screen). Under {SMALLEST_TEXT} px is hard to read. Make it bigger, or raise Smallest under Shrink to fit.",
                    e.name.trim()
                ),
            );
        }
        for (_, (e, pi, side)) in small_button {
            let screen = PREVIEWS[pi].name;
            issue(
                e,
                IssueKind::SmallButton { preview: pi },
                format!(
                    "{} is {side:.0} px across on a {screen} (as on a 1080p screen), too small to hit easily. Make it at least {SMALLEST_BUTTON} px.",
                    e.name.trim()
                ),
            );
        }
        for (_, (e, pi)) in off {
            let screen = PREVIEWS[pi].name;
            issue(
                e,
                IssueKind::OffEdge { preview: pi },
                format!(
                    "{} goes off the edge on a {screen}. Pick another Sticks to point or make it smaller.",
                    e.name.trim()
                ),
            );
        }
    }
    out
}

/// Every element with the solid colour behind it, if any.
fn backgrounds<'a>(
    list: &'a [Element],
    bg: Option<Rgba>,
    out: &mut Vec<(&'a Element, Option<Rgba>)>,
) {
    for e in list {
        out.push((e, bg));
        let mine = e.kind.look().filter(|l| l.fill[3] >= 128).map(|l| l.fill);
        let inner = match (mine, bg) {
            (Some(top), Some(under)) => Some(over(top, over(under, [0, 0, 0, 255]))),
            (Some(top), None) => Some(top),
            (None, b) => b,
        };
        backgrounds(&e.children, inner, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Estimate;
    use crate::model::{ButtonEl, Look, Place, Screen, TextEl, TextStyle};

    fn doc(elements: Vec<Element>) -> UiDoc {
        let mut d = UiDoc::default();
        d.add_screen(Screen {
            name: "HUD".into(),
            shown_at_start: true,
            elements,
            ..Screen::default()
        });
        d
    }

    fn msgs(d: &UiDoc) -> Vec<String> {
        check(d, &|_| true, &|_| false, &Estimate)
            .into_iter()
            .map(|i| i.message)
            .collect()
    }

    #[test]
    fn contrast_maths_matches_wcag() {
        assert!((contrast([0, 0, 0, 255], [255, 255, 255, 255]) - 21.0).abs() < 0.01);
        assert!((contrast([118, 118, 118, 255], [255, 255, 255, 255]) - 4.54).abs() < 0.02);
        assert_eq!(
            over([255, 255, 255, 0], [10, 20, 30, 255]),
            [10, 20, 30, 255]
        );
    }

    #[test]
    fn text_over_the_game_wants_an_outline() {
        let t = Element::new(
            "Score",
            Kind::Text(TextEl::default()),
            Place::at([0.0, 0.0], [40.0, 40.0], [300.0, 60.0]),
        );
        assert!(
            msgs(&doc(vec![t.clone()]))
                .iter()
                .any(|m| m.contains("Outline"))
        );
        let mut lit = t;
        if let Kind::Text(x) = &mut lit.kind {
            x.style.outline = true;
        }
        assert!(msgs(&doc(vec![lit])).is_empty());
    }

    #[test]
    fn low_contrast_on_a_panel() {
        let grey = Element::new(
            "Label",
            Kind::Text(TextEl {
                text: "Hi".into(),
                style: TextStyle {
                    colour: [90, 90, 90, 255],
                    ..TextStyle::default()
                },
            }),
            Place::fill_parent(10.0),
        );
        let panel = Element::new(
            "Box",
            Kind::Panel(Look {
                fill: [60, 60, 60, 255],
                ..Look::default()
            }),
            Place::at([0.5, 0.5], [0.0, 0.0], [400.0, 200.0]),
        )
        .with(vec![grey]);
        assert!(
            msgs(&doc(vec![panel]))
                .iter()
                .any(|m| m.contains("contrast"))
        );
    }

    #[test]
    fn small_text_small_buttons_and_off_the_edge() {
        let tiny = Element::new(
            "Tiny",
            Kind::Text(TextEl {
                text: "small".into(),
                style: TextStyle {
                    size: 12.0,
                    outline: true,
                    ..TextStyle::default()
                },
            }),
            Place::at([0.5, 0.5], [0.0, 0.0], [400.0, 100.0]),
        );
        let button = Element::new(
            "Go",
            Kind::Button(ButtonEl {
                actions: vec![Action::StopPlay],
                ..ButtonEl::default()
            }),
            Place::at([0.0, 0.0], [-100.0, 10.0], [30.0, 30.0]),
        );
        let m = msgs(&doc(vec![tiny, button]));
        assert!(m.iter().any(|m| m.starts_with("Tiny has text")), "{m:?}");
        assert!(m.iter().any(|m| m.contains("too small to hit")), "{m:?}");
        assert!(m.iter().any(|m| m.contains("off the edge")), "{m:?}");
    }

    #[test]
    fn buttons_that_do_nothing_or_share_a_name() {
        let b = || {
            Element::new(
                "Play",
                Kind::Button(ButtonEl::default()),
                Place::at([0.5, 0.5], [0.0, 0.0], [360.0, 72.0]),
            )
        };
        let mut two = b();
        two.place = Place::at([0.5, 0.5], [0.0, 100.0], [360.0, 72.0]);
        let d = doc(vec![b(), two]);
        let m = msgs(&d);
        assert!(m.iter().any(|m| m.contains("does nothing yet")));
        assert!(m.iter().any(|m| m.contains("More than one button")));
        // A Logic box listening for it is enough.
        let heard = check(&doc(vec![b()]), &|_| true, &|n| n == "Play", &Estimate);
        assert!(heard.is_empty(), "{heard:?}");
    }

    #[test]
    fn values_and_screens_that_dont_exist() {
        let score = Element::new(
            "Score",
            Kind::Text(TextEl {
                text: "Score {Score} size {UiScale}".into(),
                style: TextStyle {
                    outline: true,
                    ..TextStyle::default()
                },
            }),
            Place::at([0.0, 0.0], [40.0, 40.0], [400.0, 60.0]),
        );
        let go = Element::new(
            "Open",
            Kind::Button(ButtonEl {
                actions: vec![Action::ShowScreen {
                    screen: "Shop".into(),
                    screen_id: 0,
                }],
                ..ButtonEl::default()
            }),
            Place::at([0.5, 0.5], [0.0, 0.0], [360.0, 72.0]),
        );
        let m: Vec<String> = check(&doc(vec![score, go]), &|_| false, &|_| false, &Estimate)
            .into_iter()
            .map(|i| i.message)
            .collect();
        assert!(m.iter().any(|m| m.contains("No variable is called Score")));
        assert!(!m.iter().any(|m| m.contains("UiScale")));
        assert!(m.iter().any(|m| m.contains("no screen called Shop")));
    }

    #[test]
    fn a_ui_with_nothing_shown_at_start_is_flagged() {
        let mut d = doc(vec![]);
        d.screens[0].shown_at_start = false;
        assert!(msgs(&d)[0].starts_with("No screen is shown"));
        assert!(msgs(&UiDoc::default()).is_empty());
    }
}
