//! The outline on the next thing to press. While a guide step is current,
//! TerraForge draws a steady outline around the one control the step
//! needs, with a short tag in words beside it ("Next: Logic", "Type Score").
//!
//! How it works, once a frame:
//! 1. [`EditorApp::spot_begin`] works out what the step wants outlined and
//!    leaves it in egui's frame data.
//! 2. Controls that a guide can point at call [`Spotted::spot`] on their
//!    response (or [`found`] with a rect). The one that is wanted records
//!    where it is on screen, and is scrolled into view once per step.
//! 3. [`EditorApp::spot_paint`] draws the outline over the panels.
//!
//! The outline never moves, blinks or grows, so Reduce motion has nothing to
//! stop, and its tag means it never relies on colour alone. It can't be
//! clicked, so it never blocks what is under it.

use super::{RunningGuide, Sign};
use crate::app::{EditorApp, Tool};
use crate::layout::Mode;
use eframe::egui::{self, Color32, Rect, Stroke};

/// Something a guide step can point at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// A mode's tab in the top bar.
    ModeTab(Mode),
    /// A tool in the Tool shelf.
    Tool(Tool),
    /// A control that marks itself with this key, such as
    /// "logic.add_behaviour". Keys are listed in docs/GUIDES.md.
    Named(&'static str),
}

/// What a step outlines, and the words in its tag. `{name}` and the other
/// words of a walk are filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub spot: Spot,
    pub tag: &'static str,
}

/// The outline wanted this frame. Lives in egui's frame data so any code
/// that draws a control can look, without borrowing the app.
#[derive(Clone, Debug, Default)]
struct Wanted {
    spot: Option<Spot>,
    tag: String,
    /// Scroll it into view (once, when the step begins).
    scroll: bool,
    found: Option<Rect>,
}

fn id() -> egui::Id {
    egui::Id::unique("guide_spot")
}

/// What is wanted this frame, if anything.
pub fn wanted(ctx: &egui::Context) -> Option<Spot> {
    ctx.data(|d| {
        d.get_temp::<Option<Wanted>>(id())
            .flatten()
            .and_then(|w| w.spot)
    })
}

/// Whether this spot is the one wanted now. Code that keeps a list closed
/// can open it when what it holds is wanted.
pub fn wants(ctx: &egui::Context, spot: Spot) -> bool {
    wanted(ctx) == Some(spot)
}

/// Where `spot` is on screen this frame, if it is the one wanted. Hidden
/// (fully clipped) rects don't count.
pub fn found(ctx: &egui::Context, spot: Spot, rect: Rect) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    ctx.data_mut(|d| {
        if let Some(w) = d.get_temp_mut_or_default::<Option<Wanted>>(id()).as_mut()
            && w.spot == Some(spot)
            && w.found.is_none()
        {
            w.found = Some(rect);
        }
    });
}

/// Whether the wanted control is still to be scrolled into view this step,
/// without using that up (a closed list it is in opens then).
pub fn scroll_pending(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<Option<Wanted>>(id())
            .flatten()
            .is_some_and(|w| w.scroll)
    })
}

/// Whether the wanted control should be scrolled into view (or its list
/// opened) now. True once per step; later calls say false.
pub fn take_scroll(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let w = d.get_temp_mut_or_default::<Option<Wanted>>(id());
        match w.as_mut() {
            Some(w) if w.scroll => {
                w.scroll = false;
                true
            }
            _ => false,
        }
    })
}

/// Marks a control a guide can point at.
pub trait Spotted: Sized {
    fn spot(self, spot: Spot) -> Self;
}

impl Spotted for egui::Response {
    fn spot(self, spot: Spot) -> Self {
        if !wants(&self.ctx, spot) {
            return self;
        }
        if take_scroll(&self.ctx) {
            // Reduce motion jumps straight there instead of sliding.
            let style = self.ctx.global_style();
            let animation = if style.animation_time <= 0.0 {
                egui::style::ScrollAnimation::none()
            } else {
                style.scroll_animation
            };
            self.scroll_to_me_animation(Some(egui::Align::Center), animation);
        }
        found(&self.ctx, spot, self.interact_rect);
        self
    }
}

impl EditorApp {
    /// The spot the current step wants, with its tag, before any filling in.
    /// When the step's control is in another mode, the mode's tab comes
    /// first; when it needs a tool that isn't picked, the tool comes first.
    pub fn spot_now(&self) -> Option<(Spot, String)> {
        let running = self.guide.as_ref()?;
        let step = running.current()?;
        if self.playing() {
            return None;
        }
        let place = step.place.or(match step.sign {
            Sign::Mode(m) => super::at(m),
            Sign::Tool(t) => Mode::ALL
                .into_iter()
                .find(|m| m.tools().contains(&t))
                .and_then(|m| super::with(m, t)),
            _ => None,
        })?;
        let mode_word = |m: Mode| format!("Next: {}", m.label());
        // Take me back is in the Guide panel, which shows in every mode.
        if let Some(p) = place.point
            && p.spot == Spot::Named(super::fixes::TAKE_ME_BACK)
        {
            return Some((p.spot, running.fill(p.tag)));
        }
        if self.mode != place.mode {
            return Some((Spot::ModeTab(place.mode), mode_word(place.mode)));
        }
        if let Some(tool) = place.tool
            && self.tool != tool
            && place.mode.tools().contains(&tool)
        {
            return Some((Spot::Tool(tool), format!("Next: {}", tool.label())));
        }
        let point = place.point?;
        Some((point.spot, running.fill(point.tag)))
    }

    /// Once a frame, before the panels are drawn.
    pub fn spot_begin(&mut self, ctx: &egui::Context) {
        let now = if self.settings.outline_next {
            self.spot_now()
        } else {
            None
        };
        let step_key = self
            .guide
            .as_ref()
            .map(|g| format!("{}#{}#{:?}", g.id, g.step, now.as_ref().map(|n| n.0)));
        let new_step = step_key != self.spot_step;
        self.spot_step = step_key;
        let w = now.map(|(spot, tag)| Wanted {
            spot: Some(spot),
            tag,
            scroll: new_step,
            found: None,
        });
        // Keep a scroll that hasn't happened yet (its control wasn't drawn).
        let scroll_left = ctx.data(|d| {
            d.get_temp::<Option<Wanted>>(id())
                .flatten()
                .is_some_and(|o| o.scroll)
        });
        let w = w.map(|mut w| {
            w.scroll |= scroll_left && !new_step;
            w
        });
        ctx.data_mut(|d| d.insert_temp(id(), w));
    }

    /// Once a frame, after the panels: the outline and its tag.
    pub fn spot_paint(&mut self, ctx: &egui::Context) {
        let Some(w) = ctx.data(|d| d.get_temp::<Option<Wanted>>(id()).flatten()) else {
            self.spot_seen = None;
            return;
        };
        self.spot_seen = w.spot.zip(w.found);
        let Some(r) = w.found else { return };
        let accent = ctx.global_style().visuals.selection.bg_fill;
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("guide_spot_layer"),
        ));
        let ring = r.expand(4.0);
        painter.rect_stroke(
            ring,
            6.0,
            Stroke::new(3.0, accent),
            egui::StrokeKind::Outside,
        );
        if w.tag.is_empty() {
            return;
        }
        let font = egui::FontId::proportional(13.0);
        let galley = painter.layout_no_wrap(w.tag.clone(), font, ink_on(accent));
        let size = galley.size() + egui::vec2(16.0, 8.0);
        let screen = ctx.content_rect();
        // Below the control's right end (lists leave that part empty), or
        // above it when there's no room below; kept on screen.
        let mut at = egui::pos2(ring.right() - size.x, ring.bottom() + 5.0);
        if at.y + size.y > screen.bottom() {
            at.y = ring.top() - 5.0 - size.y;
        }
        at.x =
            at.x.min(screen.right() - size.x - 4.0)
                .max(screen.left() + 4.0);
        let tag = Rect::from_min_size(at, size);
        painter.rect_filled(tag, 5.0, accent);
        painter.galley(tag.min + egui::vec2(8.0, 4.0), galley, Color32::PLACEHOLDER);
    }
}

/// Dark text on the light accent, light text on a dark one.
fn ink_on(fill: Color32) -> Color32 {
    let [r, g, b, _] = fill.to_array();
    let light = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    if light > 140.0 {
        Color32::from_rgb(16, 21, 27)
    } else {
        Color32::WHITE
    }
}

impl RunningGuide {
    /// A guide's words with this walk's names filled in: `{name}` becomes
    /// Score, and so on. Guides that aren't walks have no names and come
    /// back as they are.
    pub fn fill(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (k, v) in &self.words {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        out
    }
}
