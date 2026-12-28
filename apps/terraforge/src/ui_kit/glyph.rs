//! Small painted pictures for the mode tabs, the Tool shelf and the panel
//! tabs, so each reads at a glance before its word is read. Painted, not
//! from an emoji font, and always shown with the word beside them
//! (docs/UI-RULES.md, rule 6). They take the colour of the text next to
//! them, so a picked tab's picture turns dark on the blue with its word.

use crate::app::Tool;
use crate::layout::Mode;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::f32::consts::{PI, TAU};

/// One picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    // Modes.
    Scene,
    Terrain,
    Model,
    Paint,
    Materials,
    Sky,
    Characters,
    Effects,
    Sound,
    Animate,
    Logic,
    Menus,
    // Tools.
    Eye,
    Pointer,
    Export,
    Camera,
    Raise,
    Lake,
    River,
    Ripple,
    Graph,
    Move,
    Turn,
    Resize,
    MoveTurnResize,
    Knife,
    Brush,
    Scatter,
    Erase,
    Sprout,
    Biomes,
    Target,
    AddJoint,
    Pose,
    // Buttons.
    Plus,
    // Panels.
    Inspector,
    History,
    Phone,
}

impl Glyph {
    pub fn of_mode(mode: Mode) -> Self {
        match mode {
            Mode::Scene => Self::Scene,
            Mode::Terrain => Self::Terrain,
            Mode::Model => Self::Model,
            Mode::PaintScatter => Self::Paint,
            Mode::Materials => Self::Materials,
            Mode::SkyWeather => Self::Sky,
            Mode::Characters => Self::Characters,
            Mode::Effects => Self::Effects,
            Mode::Sound => Self::Sound,
            Mode::Animate => Self::Animate,
            Mode::Logic => Self::Logic,
            Mode::GameUi => Self::Menus,
        }
    }

    pub fn of_tool(tool: Tool) -> Self {
        match tool {
            Tool::Look => Self::Eye,
            Tool::Select => Self::Pointer,
            Tool::Prepare => Self::Export,
            Tool::RenderImages => Self::Camera,
            Tool::Sculpt => Self::Raise,
            Tool::Lake => Self::Lake,
            Tool::River => Self::River,
            Tool::Ripple => Self::Ripple,
            Tool::TerrainGraph => Self::Graph,
            Tool::Move => Self::Move,
            Tool::Turn => Self::Turn,
            Tool::Resize => Self::Resize,
            Tool::Transform => Self::MoveTurnResize,
            Tool::Knife => Self::Knife,
            Tool::PaintTexture | Tool::Paint => Self::Brush,
            Tool::Scatter => Self::Scatter,
            Tool::Erase => Self::Erase,
            Tool::Plants => Self::Sprout,
            Tool::Biomes => Self::Biomes,
            Tool::Markers => Self::Target,
            Tool::AddJoints => Self::AddJoint,
            Tool::Pose => Self::Pose,
        }
    }

    /// The picture as a part of a button, `size` points square, in the
    /// colour of the button's text.
    pub fn atom<'a>(self, size: f32) -> egui::Atom<'a> {
        egui::Atom::paint(vec2(size, size), move |ui, args| {
            self.paint(ui.painter(), args.rect, args.fallback_text_color);
        })
    }

    /// Draws the picture inside `rect` (a square) in `colour`.
    pub fn paint(self, painter: &egui::Painter, rect: Rect, colour: Color32) {
        let c = rect.center();
        let r = rect.width() * 0.5;
        let line = Stroke::new((r * 0.16).max(1.3), colour);
        let at = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
        let seg = |a: Pos2, b: Pos2| {
            painter.line_segment([a, b], line);
        };
        let poly = |pts: &[(f32, f32)], closed: bool| {
            let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| at(x, y)).collect();
            if closed {
                painter.add(Shape::closed_line(pts, line));
            } else {
                painter.add(Shape::line(pts, line));
            }
        };
        let fill = |pts: &[(f32, f32)]| {
            let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| at(x, y)).collect();
            painter.add(Shape::convex_polygon(pts, colour, Stroke::NONE));
        };
        let ring = |x: f32, y: f32, rad: f32| {
            painter.circle_stroke(at(x, y), r * rad, line);
        };
        let dot = |x: f32, y: f32, rad: f32| {
            painter.circle_filled(at(x, y), r * rad, colour);
        };
        let arc = |x: f32, y: f32, rad: f32, from: f32, to: f32| {
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = from + (to - from) * i as f32 / 16.0;
                    at(x + a.cos() * rad, y + a.sin() * rad)
                })
                .collect();
            painter.add(Shape::line(pts, line));
        };
        let arrow_head = |tip: (f32, f32), dir: (f32, f32)| {
            let (dx, dy) = dir;
            let (px, py) = (-dy, dx);
            fill(&[
                tip,
                (tip.0 - dx * 0.45 + px * 0.3, tip.1 - dy * 0.45 + py * 0.3),
                (tip.0 - dx * 0.45 - px * 0.3, tip.1 - dy * 0.45 - py * 0.3),
            ]);
        };
        match self {
            Self::Scene => {
                // A picture frame with a hill and a sun: the whole scene.
                poly(&[(-0.9, -0.7), (0.9, -0.7), (0.9, 0.7), (-0.9, 0.7)], true);
                poly(
                    &[
                        (-0.9, 0.55),
                        (-0.3, -0.1),
                        (0.15, 0.35),
                        (0.45, 0.1),
                        (0.9, 0.5),
                    ],
                    false,
                );
                dot(0.45, -0.35, 0.16);
            }
            Self::Terrain => {
                poly(
                    &[
                        (-0.95, 0.7),
                        (-0.35, -0.5),
                        (0.05, 0.15),
                        (0.4, -0.25),
                        (0.95, 0.7),
                    ],
                    true,
                );
            }
            Self::Model | Self::Inspector => {
                if self == Self::Inspector {
                    // A sheet with lines: settings.
                    poly(&[(-0.7, -0.9), (0.7, -0.9), (0.7, 0.9), (-0.7, 0.9)], true);
                    for y in [-0.45, 0.0, 0.45] {
                        dot(-0.38, y, 0.12);
                        seg(at(-0.15, y), at(0.45, y));
                    }
                    return;
                }
                let hex: Vec<(f32, f32)> = (0..6)
                    .map(|i| {
                        let a = PI / 3.0 * i as f32 + PI / 6.0;
                        (a.cos() * 0.9, a.sin() * 0.9)
                    })
                    .collect();
                poly(&hex, true);
                seg(at(0.0, 0.0), at(0.0, 0.9));
                seg(at(0.0, 0.0), at(-0.78, -0.45));
                seg(at(0.0, 0.0), at(0.78, -0.45));
            }
            Self::Paint | Self::Brush => {
                // A brush: handle, then a filled tip.
                seg(at(0.85, -0.85), at(0.05, -0.05));
                fill(&[
                    (0.15, -0.25),
                    (0.25, 0.15),
                    (-0.35, 0.75),
                    (-0.85, 0.85),
                    (-0.75, 0.35),
                ]);
                if self == Self::Paint {
                    dot(0.55, 0.55, 0.13);
                    dot(0.85, 0.15, 0.1);
                }
            }
            Self::Materials => {
                ring(0.0, 0.0, 0.85);
                arc(0.0, 0.0, 0.5, PI * 1.05, PI * 1.45);
                dot(-0.2, -0.3, 0.12);
            }
            Self::Sky => {
                dot(-0.25, -0.2, 0.32);
                for i in 0..8 {
                    let a = TAU * i as f32 / 8.0;
                    seg(
                        at(-0.25 + a.cos() * 0.5, -0.2 + a.sin() * 0.5),
                        at(-0.25 + a.cos() * 0.68, -0.2 + a.sin() * 0.68),
                    );
                }
                // A cloud in front.
                for (x, y, s) in [(0.2, 0.5, 0.3), (0.55, 0.35, 0.35), (0.8, 0.55, 0.25)] {
                    dot(x, y, s);
                }
            }
            Self::Characters | Self::Pose => {
                ring(0.0, -0.62, 0.26);
                seg(at(0.0, -0.35), at(0.0, 0.3));
                if self == Self::Pose {
                    seg(at(0.0, -0.2), at(-0.6, -0.65));
                    seg(at(0.0, -0.2), at(0.6, 0.05));
                    seg(at(0.0, 0.3), at(-0.45, 0.9));
                    seg(at(0.0, 0.3), at(0.55, 0.75));
                } else {
                    seg(at(-0.6, -0.1), at(0.6, -0.1));
                    seg(at(0.0, 0.3), at(-0.4, 0.9));
                    seg(at(0.0, 0.3), at(0.4, 0.9));
                }
            }
            Self::Effects => {
                // A sparkle: a four-pointed star and a small one.
                fill(&[(0.0, -0.95), (0.18, -0.18), (0.0, 0.6), (-0.18, -0.18)]);
                fill(&[(-0.75, -0.2), (0.0, -0.05), (0.75, -0.2), (0.0, -0.35)]);
                dot(0.6, 0.6, 0.14);
            }
            Self::Sound => {
                fill(&[
                    (-0.85, -0.3),
                    (-0.45, -0.3),
                    (0.0, -0.75),
                    (0.0, 0.75),
                    (-0.45, 0.3),
                    (-0.85, 0.3),
                ]);
                arc(0.05, 0.0, 0.45, -0.8, 0.8);
                arc(0.05, 0.0, 0.8, -0.8, 0.8);
            }
            Self::Animate => {
                // A timeline with two keys.
                seg(at(-0.95, 0.35), at(0.95, 0.35));
                for x in [-0.45, 0.45] {
                    fill(&[(x, -0.25), (x + 0.3, 0.05), (x, 0.35), (x - 0.3, 0.05)]);
                }
                seg(at(0.0, -0.85), at(0.0, 0.85));
            }
            Self::Logic | Self::Graph => {
                // Two boxes and the wire between them.
                poly(
                    &[(-0.95, -0.8), (-0.25, -0.8), (-0.25, -0.15), (-0.95, -0.15)],
                    true,
                );
                poly(
                    &[(0.25, 0.15), (0.95, 0.15), (0.95, 0.8), (0.25, 0.8)],
                    true,
                );
                let wire: Vec<Pos2> = (0..=12)
                    .map(|i| {
                        let t = i as f32 / 12.0;
                        let x = -0.25 + 0.5 * t;
                        let y = -0.47 + 0.94 * (0.5 - 0.5 * (PI * t).cos());
                        at(x, y)
                    })
                    .collect();
                painter.add(Shape::line(wire, line));
            }
            Self::Menus => {
                poly(&[(-0.9, -0.8), (0.9, -0.8), (0.9, 0.8), (-0.9, 0.8)], true);
                seg(at(-0.9, -0.4), at(0.9, -0.4));
                for y in [0.0, 0.4] {
                    painter.rect_filled(
                        Rect::from_min_max(at(-0.45, y - 0.12), at(0.45, y + 0.12)),
                        1.0,
                        colour,
                    );
                }
            }
            Self::Eye => {
                arc(0.0, 0.75, 1.15, -PI * 0.78, -PI * 0.22);
                arc(0.0, -0.75, 1.15, PI * 0.22, PI * 0.78);
                dot(0.0, 0.0, 0.3);
            }
            Self::Pointer => {
                fill(&[(-0.6, -0.9), (0.55, 0.15), (0.0, 0.2), (-0.6, 0.6)]);
                seg(at(0.0, 0.15), at(0.35, 0.85));
            }
            Self::Export => {
                poly(
                    &[(-0.85, 0.0), (-0.85, 0.85), (0.85, 0.85), (0.85, 0.0)],
                    false,
                );
                seg(at(0.0, 0.45), at(0.0, -0.5));
                arrow_head((0.0, -0.9), (0.0, -1.0));
            }
            Self::Camera => {
                poly(
                    &[(-0.9, -0.45), (0.9, -0.45), (0.9, 0.7), (-0.9, 0.7)],
                    true,
                );
                poly(
                    &[(-0.35, -0.45), (-0.2, -0.75), (0.2, -0.75), (0.35, -0.45)],
                    false,
                );
                ring(0.0, 0.12, 0.33);
            }
            Self::Raise => {
                poly(&[(-0.95, 0.8), (-0.3, 0.1), (0.3, 0.1), (0.95, 0.8)], false);
                seg(at(0.0, 0.0), at(0.0, -0.55));
                arrow_head((0.0, -0.95), (0.0, -1.0));
            }
            Self::Lake => {
                let mut pts = vec![(0.0, -0.95)];
                for i in 0..=12 {
                    let a = (-25.0 + 230.0 * i as f32 / 12.0f32).to_radians();
                    pts.push((0.62 * a.cos(), 0.28 + 0.62 * a.sin()));
                }
                fill(&pts);
            }
            Self::River => {
                for y in [-0.4, 0.3] {
                    let pts: Vec<Pos2> = (0..=16)
                        .map(|i| {
                            let t = i as f32 / 16.0;
                            at(-0.95 + 1.9 * t, y + 0.25 * (t * TAU).sin())
                        })
                        .collect();
                    painter.add(Shape::line(pts, line));
                }
            }
            Self::Ripple => {
                dot(0.0, 0.0, 0.14);
                ring(0.0, 0.0, 0.48);
                ring(0.0, 0.0, 0.88);
            }
            Self::Move => {
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    seg(at(0.0, 0.0), at(dx * 0.55, dy * 0.55));
                    arrow_head((dx * 0.95, dy * 0.95), (dx, dy));
                }
            }
            Self::Turn => {
                arc(0.0, 0.0, 0.72, -PI * 0.15, PI * 1.45);
                arrow_head(
                    (
                        0.72 * (-0.15 * PI).cos() + 0.05,
                        0.72 * (-0.15 * PI).sin() - 0.25,
                    ),
                    (0.2, -1.0),
                );
            }
            Self::Resize => {
                poly(&[(-0.9, -0.1), (-0.9, 0.9), (0.1, 0.9), (0.1, -0.1)], true);
                seg(at(-0.15, 0.15), at(0.6, -0.6));
                arrow_head((0.92, -0.92), (0.707, -0.707));
            }
            Self::MoveTurnResize => {
                arc(0.0, 0.0, 0.85, 0.0, TAU);
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    seg(at(0.0, 0.0), at(dx * 0.3, dy * 0.3));
                    arrow_head((dx * 0.6, dy * 0.6), (dx, dy));
                }
            }
            Self::Knife => {
                fill(&[(-0.9, 0.9), (0.55, -0.55), (0.8, -0.3), (-0.55, 0.9)]);
                seg(at(0.55, -0.55), at(0.9, -0.9));
            }
            Self::Scatter => {
                for (x, y, s) in [
                    (-0.6, -0.5, 0.18),
                    (0.2, -0.7, 0.14),
                    (0.65, -0.1, 0.2),
                    (-0.15, 0.1, 0.16),
                    (-0.7, 0.65, 0.14),
                    (0.4, 0.65, 0.18),
                ] {
                    dot(x, y, s);
                }
            }
            Self::Erase => {
                ring(0.0, 0.0, 0.85);
                seg(at(-0.4, -0.4), at(0.4, 0.4));
                seg(at(-0.4, 0.4), at(0.4, -0.4));
            }
            Self::Sprout => {
                seg(at(0.0, 0.95), at(0.0, -0.15));
                fill(&[(0.0, -0.15), (-0.45, -0.7), (-0.9, -0.45), (-0.45, -0.1)]);
                fill(&[(0.0, 0.15), (0.5, -0.4), (0.9, -0.15), (0.45, 0.25)]);
            }
            Self::Biomes => {
                ring(0.0, 0.0, 0.88);
                poly(&[(-0.85, 0.15), (-0.2, 0.05), (0.1, -0.85)], false);
                poly(&[(-0.2, 0.05), (0.35, 0.8)], false);
            }
            Self::Target => {
                ring(0.0, 0.0, 0.7);
                dot(0.0, 0.0, 0.2);
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    seg(at(dx * 0.7, dy * 0.7), at(dx * 0.98, dy * 0.98));
                }
            }
            Self::AddJoint => {
                dot(-0.3, 0.3, 0.3);
                seg(at(-0.3, 0.3), at(-0.95, 0.95));
                seg(at(0.55, -0.9), at(0.55, -0.2));
                seg(at(0.2, -0.55), at(0.9, -0.55));
            }
            Self::History => {
                arc(0.0, 0.0, 0.8, -PI * 0.9, PI * 0.75);
                arrow_head((-0.95, -0.05), (-0.2, 1.0));
                seg(at(0.0, 0.0), at(0.0, -0.45));
                seg(at(0.0, 0.0), at(0.35, 0.2));
            }
            Self::Plus => {
                seg(at(0.0, -0.7), at(0.0, 0.7));
                seg(at(-0.7, 0.0), at(0.7, 0.0));
            }
            Self::Phone => {
                painter.rect_stroke(
                    Rect::from_min_max(at(-0.5, -0.95), at(0.5, 0.95)),
                    r * 0.18,
                    line,
                    egui::StrokeKind::Middle,
                );
                dot(0.0, 0.65, 0.1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_tool_and_tab_paints() {
        let mut all: Vec<Glyph> = Mode::ALL.into_iter().map(Glyph::of_mode).collect();
        for mode in Mode::ALL {
            all.extend(mode.tools().iter().map(|t| Glyph::of_tool(*t)));
        }
        all.extend([Glyph::Inspector, Glyph::History, Glyph::Phone]);
        // Twelve modes, twelve different pictures.
        let modes: std::collections::HashSet<_> = Mode::ALL.map(Glyph::of_mode).into();
        assert_eq!(modes.len(), Mode::ALL.len());
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            for g in &all {
                g.paint(
                    ui.painter(),
                    Rect::from_min_size(Pos2::ZERO, vec2(16.0, 16.0)),
                    Color32::WHITE,
                );
            }
        });
        out.textures_delta.clear();
        assert!(out.shapes.len() >= all.len());
    }
}
