//! Draws a game screen with egui's painter, for the Menus and HUD canvas
//! and over the game while playing. `tf_ui` says where everything goes, in
//! game pixels; [`To`] turns game pixels into points on this window.

use eframe::egui::{self, Color32, FontId, Painter, Pos2, Stroke, StrokeKind, pos2, vec2};
use tf_ui::model::{ElementId, Kind, Look};
use tf_ui::text::Fitted;
use tf_ui::{Laid, Measure, Rgba, Screen, TextStyle};

/// Game pixels to points: `origin` is where game pixel (0, 0) goes, and
/// `k` is points per game pixel.
#[derive(Clone, Copy, Debug)]
pub struct To {
    pub origin: Pos2,
    pub k: f32,
}

impl To {
    pub fn pos(&self, p: [f32; 2]) -> Pos2 {
        self.origin + vec2(p[0], p[1]) * self.k
    }

    pub fn rect(&self, r: tf_ui::Rect) -> egui::Rect {
        egui::Rect::from_min_size(self.pos([r.x, r.y]), vec2(r.w, r.h) * self.k)
    }

    /// Points on the window back to game pixels.
    pub fn back(&self, p: Pos2) -> [f32; 2] {
        let d = (p - self.origin) / self.k.max(1e-6);
        [d.x, d.y]
    }
}

/// Measures text with egui's fonts, in game pixels.
pub struct EguiMeasure<'a> {
    pub ctx: &'a egui::Context,
    pub k: f32,
}

impl Measure for EguiMeasure<'_> {
    fn text(&self, text: &str, px: f32, wrap: Option<f32>) -> [f32; 2] {
        let k = self.k.max(1e-4);
        let size = (px * k).max(1.0);
        let galley = self.ctx.fonts_mut(|f| {
            f.layout(
                text.to_owned(),
                FontId::proportional(size),
                Color32::WHITE,
                wrap.map_or(f32::INFINITY, |w| w * k),
            )
        });
        let s = galley.size();
        // Fonts below a point or so stop shrinking; scale back what is asked.
        let fix = (px * k) / size;
        [s.x / k * fix, s.y / k * fix]
    }
}

pub fn colour(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// The state that changes how buttons look.
#[derive(Clone, Copy, Debug, Default)]
pub struct States {
    pub hover: Option<ElementId>,
    pub held: Option<ElementId>,
    pub focus: Option<ElementId>,
    /// The element picked in the editor: outlined.
    pub picked: Option<ElementId>,
    /// In the editor: faint outlines on elements with no fill, so they can
    /// be found.
    pub editing: bool,
}

fn corner(look: &Look, scale: f32, k: f32) -> egui::CornerRadius {
    egui::CornerRadius::from((look.corner * scale * k).clamp(0.0, 255.0))
}

fn draw_look(p: &Painter, r: egui::Rect, look: &Look, fill: Rgba, scale: f32, k: f32) {
    let cr = corner(look, scale, k);
    if fill[3] > 0 {
        p.rect_filled(r, cr, colour(fill));
    }
    if look.border > 0.0 && look.border_colour[3] > 0 {
        p.rect_stroke(
            r,
            cr,
            Stroke::new(look.border * scale * k, colour(look.border_colour)),
            StrokeKind::Inside,
        );
    }
}

/// Text in a box, with its style. `rect` is in points.
pub fn draw_text(
    p: &Painter,
    rect: egui::Rect,
    fitted: &Fitted,
    style: &TextStyle,
    k: f32,
    tint: f32,
) {
    let size = (fitted.px * k).max(1.0);
    let mut job = egui::text::LayoutJob::simple(
        fitted.text.clone(),
        FontId::proportional(size),
        colour(style.colour).gamma_multiply(tint),
        if fitted.wrap {
            rect.width()
        } else {
            f32::INFINITY
        },
    );
    job.halign = match style.align[0] {
        tf_ui::Align::Start => egui::Align::LEFT,
        tf_ui::Align::Centre => egui::Align::Center,
        tf_ui::Align::End => egui::Align::RIGHT,
    };
    let galley = p.layout_job(job.clone());
    let x = match style.align[0] {
        tf_ui::Align::Start => rect.left(),
        tf_ui::Align::Centre => rect.center().x,
        tf_ui::Align::End => rect.right(),
    };
    let y = rect.top() + (rect.height() - galley.size().y) * style.align[1].frac();
    let at = pos2(x, y);
    let dark = Color32::from_black_alpha(220);
    if style.shadow {
        let d = (size / 14.0).max(1.0);
        p.galley_with_override_text_color(
            at + vec2(d, d * 1.3),
            galley.clone(),
            Color32::from_black_alpha(150),
        );
    }
    if style.outline {
        let d = (size / 16.0).clamp(0.75, 4.0);
        for (dx, dy) in [
            (-1.0, 0.0),
            (1.0, 0.0),
            (0.0, -1.0),
            (0.0, 1.0),
            (-0.7, -0.7),
            (0.7, -0.7),
            (-0.7, 0.7),
            (0.7, 0.7),
        ] {
            p.galley_with_override_text_color(at + vec2(dx * d, dy * d), galley.clone(), dark);
        }
    }
    p.galley(at, galley, colour(style.colour));
}

/// Draws one laid-out screen. `values` answers fill-ins, bars, sliders and
/// toggles.
pub fn draw_screen(
    p: &Painter,
    screen: &Screen,
    laid: &Laid,
    to: To,
    values: &dyn Fn(&str) -> Option<f32>,
    st: States,
    m: &dyn Measure,
) {
    let scale = laid.scale;
    let k = to.k;
    if screen.dim_behind {
        p.rect_filled(to.rect(laid.view), 0.0, Color32::from_black_alpha(130));
    }
    let accent = Color32::from_rgb(0x6F, 0xA8, 0xDC);
    for item in &laid.items {
        let Some(e) = screen.find(item.id) else {
            continue;
        };
        let r = to.rect(item.rect);
        let text_in = |text: &str, style: &TextStyle, rect: egui::Rect, tint: f32| {
            let shown = tf_ui::text::fill(text, values);
            let w = rect.width() / k.max(1e-6);
            let h = rect.height() / k.max(1e-6);
            let f = tf_ui::text::fit(&shown, style, w, h, scale, m);
            draw_text(p, rect, &f, style, k, tint);
        };
        match &e.kind {
            Kind::Panel(look) => draw_look(p, r, look, look.fill, scale, k),
            Kind::Group(g) => draw_look(p, r, &g.look, g.look.fill, scale, k),
            Kind::Text(t) => text_in(&t.text, &t.style, r, 1.0),
            Kind::Button(b) => {
                let by = if st.held == Some(e.id) && st.hover == Some(e.id) {
                    -0.2
                } else if st.hover == Some(e.id) || st.focus == Some(e.id) {
                    0.15
                } else {
                    0.0
                };
                draw_look(
                    p,
                    r,
                    &b.look,
                    tf_ui::godot::shade(b.look.fill, by),
                    scale,
                    k,
                );
                if st.focus == Some(e.id) {
                    p.rect_stroke(
                        r.expand(3.0 * scale * k),
                        corner(&b.look, scale, k),
                        Stroke::new((3.0 * scale * k).max(1.5), accent),
                        StrokeKind::Outside,
                    );
                }
                let pad = (12.0 * scale * k).min(r.width() * 0.2);
                text_in(&b.text, &b.style, r.shrink2(vec2(pad, 0.0)), 1.0);
            }
            Kind::Bar(b) => {
                draw_look(p, r, &b.back, b.back.fill, scale, k);
                let v = values(&b.value).unwrap_or(0.0);
                let frac = if b.max.abs() > 1e-6 {
                    (v / b.max).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if frac > 0.0 {
                    let fill = egui::Rect::from_min_size(r.min, vec2(r.width() * frac, r.height()));
                    p.rect_filled(fill, corner(&b.back, scale, k), colour(b.fill));
                }
            }
            Kind::Slider(s) => {
                let v = values(&s.value).unwrap_or(s.start);
                let span = s.max - s.min;
                let frac = if span.abs() > 1e-6 {
                    ((v - s.min) / span).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let track_h = (r.height() * 0.25).max(2.0);
                let track = egui::Rect::from_center_size(r.center(), vec2(r.width(), track_h));
                p.rect_filled(track, track_h * 0.5, Color32::from_black_alpha(170));
                let done =
                    egui::Rect::from_min_size(track.min, vec2(track.width() * frac, track_h));
                p.rect_filled(done, track_h * 0.5, colour(s.fill));
                let knob = pos2(track.left() + track.width() * frac, r.center().y);
                let rad = (r.height() * 0.38).max(3.0);
                let ring = if st.focus == Some(e.id) || st.hover == Some(e.id) {
                    accent
                } else {
                    Color32::from_gray(230)
                };
                p.circle_filled(knob, rad, ring);
                p.circle_filled(knob, rad * 0.6, colour(s.fill));
            }
            Kind::Toggle(t) => {
                let on = values(&t.value).unwrap_or(f32::from(u8::from(t.start_on))) > 0.5;
                let side = r.height().min(r.width()) * 0.7;
                let bx = egui::Rect::from_min_size(
                    pos2(r.left(), r.center().y - side * 0.5),
                    vec2(side, side),
                );
                p.rect_filled(bx, side * 0.2, Color32::from_black_alpha(170));
                let edge = if st.focus == Some(e.id) || st.hover == Some(e.id) {
                    accent
                } else {
                    Color32::from_gray(220)
                };
                p.rect_stroke(
                    bx,
                    side * 0.2,
                    Stroke::new((side * 0.08).max(1.0), edge),
                    StrokeKind::Inside,
                );
                if on {
                    let a = bx.left_center() + vec2(side * 0.22, 0.0);
                    let b = bx.center_bottom() + vec2(-side * 0.05, -side * 0.25);
                    let c = bx.right_top() + vec2(-side * 0.2, side * 0.22);
                    let tick =
                        Stroke::new((side * 0.14).max(1.5), Color32::from_rgb(140, 220, 160));
                    p.line_segment([a, b], tick);
                    p.line_segment([b, c], tick);
                }
                let text = egui::Rect::from_min_max(pos2(bx.right() + side * 0.4, r.top()), r.max);
                text_in(&t.text, &t.style, text, 1.0);
            }
        }
        if st.editing && e.kind.look().is_none_or(|l| l.fill[3] == 0) {
            p.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, Color32::from_white_alpha(40)),
                StrokeKind::Inside,
            );
        }
        if st.picked == Some(e.id) {
            p.rect_stroke(r, 0.0, Stroke::new(2.0, accent), StrokeKind::Outside);
        }
    }
}
