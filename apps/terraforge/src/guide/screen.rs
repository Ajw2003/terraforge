//! A step's picture as the whole Terra Forge window: the menu row, the mode
//! row, the Tool shelf with the mode's real tools, the left column, the 3D
//! view, the Inspector, the Guide column and the status bar, at the sizes
//! the real layout uses. Each thing the step does gets a gold ring and a
//! number at its real place, and a close-up of the control in the 3D view
//! with a dashed line to that place, so the picture reads at any size.
//!
//! Drawn from the step's own list (guide/pictures.rs), never from saved
//! picture files: when a mode, tool or menu item is renamed or moved the
//! picture changes with it, and guide/tests.rs checks the menu lists here
//! against the real menus.

use super::pictures::{Area, Do, Ink, ROW, draw_do};
use crate::app::Tool;
use crate::layout::Mode;
use crate::ui_kit::Glyph;
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2,
};

/// The real layout's sizes, in points (layout.rs).
const TOP_BAR: f32 = 40.0;
const MODE_ROW: f32 = 40.0;
const STATUS: f32 = 34.0;
const SHELF: f32 = 150.0;
const LEFT: f32 = 260.0;
const RIGHT: f32 = 320.0;
const GUIDE: f32 = super::panel::COLUMN_WIDTH;
const TOOL_OPTIONS: f32 = 40.0;
const HELP_SLOT: f32 = 330.0;
const TIMELINE: f32 = 190.0;
/// The window the picture is drawn from, when the real one is unknown.
pub const WINDOW: Vec2 = Vec2::new(1920.0, 1080.0);

/// The menus a guide step opens, with the items every mode shows, in the
/// order layout.rs builds them. guide/tests.rs checks each is there.
pub const MENUS: &[(&str, &[&str])] = &[
    (
        "File",
        &[
            "New scene  (Ctrl+N)",
            "Open scene...  (Ctrl+O)",
            "Save scene  (Ctrl+S)",
            "Save scene as...  (Ctrl+Shift+S)",
            "Open an autosave...",
            "Build your game...",
            "Open a model...",
        ],
    ),
    ("Edit", &["Undo   Ctrl+Z", "Redo   Ctrl+Y"]),
    (
        "View",
        &[
            "Focus mode   F11",
            "Show whole terrain   F",
            "Grid lines",
            "Physics shapes",
            "Where you left off",
        ],
    ),
    (
        "Window",
        &[
            "Tool shelf",
            "Lists and Library",
            "Timeline",
            "History",
            "Phones",
            "Guides",
            "Glossary   F1",
            "Keyboard shortcuts   Ctrl+/",
            "Performance   Ctrl+Shift+P",
        ],
    ),
    ("Layout", &["Save my layout"]),
    (
        "Help",
        &[
            "What do you want to make?",
            "Guides",
            "What the section colours mean",
            "Glossary   F1",
            "Keyboard shortcuts   Ctrl+/",
            "Performance   Ctrl+Shift+P",
            "What's new",
            "Check for updates",
        ],
    ),
];

/// The tabs of the right column a step can press.
const TABS: [&str; 3] = ["Inspector", "History", "Phones"];

/// What the step is drawn in: the mode, its picked tool, and the window.
pub struct Scene<'a> {
    pub mode: Mode,
    pub tool: Option<Tool>,
    pub areas: &'a [Area],
    pub does: &'a [Do],
    /// Mode tabs use their short names, as a narrow window shows them.
    pub short_modes: bool,
    /// The step's words, which say where each thing is (`said_area`).
    pub words: &'a str,
}

/// Where each part of the window is drawn.
struct Parts {
    top: Rect,
    modes: Rect,
    status: Rect,
    shelf: Option<Rect>,
    left: Option<Rect>,
    help: Option<Rect>,
    view: Rect,
    options: Rect,
    timeline: Option<Rect>,
    inspector: Rect,
    guide: Rect,
}

/// A painter for one picture: `k` turns real points into picture points.
struct Pen<'a> {
    p: &'a egui::Painter,
    k: f32,
    ink: &'a Ink,
}

impl Pen<'_> {
    fn font(&self, size: f32) -> Option<FontId> {
        let s = size * self.k;
        // Words too small to read are drawn as grey bars instead.
        (s >= 5.5).then(|| FontId::proportional(s))
    }

    /// Words, or a grey bar where they would be too small.
    fn words(&self, at: Pos2, text: &str, size: f32, colour: Color32) -> f32 {
        match self.font(size) {
            Some(f) => {
                let g = self.p.layout_no_wrap(text.to_owned(), f, colour);
                let w = g.size().x;
                self.p.galley(at - vec2(0.0, g.size().y / 2.0), g, colour);
                w
            }
            None => {
                let w = text.chars().count() as f32 * size * 0.52 * self.k;
                self.p.rect_filled(
                    Rect::from_min_size(
                        at - vec2(0.0, size * self.k * 0.25),
                        vec2(w, size * self.k * 0.5),
                    ),
                    1.0,
                    self.ink.faint.gamma_multiply(0.6),
                );
                w
            }
        }
    }

    fn text_w(&self, text: &str, size: f32) -> f32 {
        match self.font(size) {
            Some(f) => {
                self.p
                    .layout_no_wrap(text.to_owned(), f, Color32::WHITE)
                    .size()
                    .x
            }
            None => text.chars().count() as f32 * size * 0.52 * self.k,
        }
    }

    fn fill(&self, r: Rect, colour: Color32) {
        self.p.rect_filled(r, 0.0, colour);
    }

    fn button(&self, r: Rect, text: &str, picked: bool, glyph: Option<Glyph>) {
        let ink = self.ink;
        let (fill, fg) = if picked {
            (ink.blue, ink.on_blue)
        } else {
            (ink.button, ink.text)
        };
        self.p.rect_filled(r, 3.0 * self.k, fill);
        let mut x = r.left() + 8.0 * self.k;
        if let Some(g) = glyph {
            let s = 16.0 * self.k;
            g.paint(
                self.p,
                Rect::from_center_size(pos2(x + s / 2.0, r.center().y), Vec2::splat(s)),
                fg,
            );
            x += s + 6.0 * self.k;
        }
        let clip = Pen {
            p: &self.p.with_clip_rect(r),
            k: self.k,
            ink,
        };
        clip.words(pos2(x, r.center().y), text, 13.0, fg);
    }

    fn bar(&self, r: Rect) {
        self.p.rect_filled(r, 3.0 * self.k, self.ink.bar);
    }
}

/// Lay out the window inside `r`, as the real layout does.
fn parts(r: Rect, k: f32, scene: &Scene) -> Parts {
    let has = |a: Area| scene.areas.contains(&a);
    let panels = scene.mode.panels();
    let top = Rect::from_min_size(r.min, vec2(r.width(), TOP_BAR * k));
    let modes = Rect::from_min_size(top.left_bottom(), vec2(r.width(), MODE_ROW * k));
    let status = Rect::from_min_max(pos2(r.left(), r.bottom() - STATUS * k), r.max);
    let body = Rect::from_min_max(modes.left_bottom(), status.right_top());
    let guide = Rect::from_min_max(pos2(body.right() - GUIDE * k, body.top()), body.max);
    let inspector = Rect::from_min_max(
        pos2(guide.left() - RIGHT * k, body.top()),
        pos2(guide.left(), body.bottom()),
    );
    let mut x = body.left();
    let shelf = (scene.mode.tools().len() > 1 || has(Area::Tools)).then(|| {
        let s = Rect::from_min_max(pos2(x, body.top()), pos2(x + SHELF * k, body.bottom()));
        x = s.right();
        s
    });
    let wants_help = has(Area::Right) || panels.guide;
    let (left, help) = if panels.left_column() || has(Area::Library) || wants_help {
        let col = Rect::from_min_max(pos2(x, body.top()), pos2(x + LEFT * k, body.bottom()));
        x = col.right();
        if wants_help {
            let split = (col.bottom() - HELP_SLOT * k).max(col.top() + col.height() * 0.35);
            (
                Some(Rect::from_min_max(col.min, pos2(col.right(), split))),
                Some(Rect::from_min_max(pos2(col.left(), split), col.max)),
            )
        } else {
            (Some(col), None)
        }
    } else {
        (None, None)
    };
    let centre = Rect::from_min_max(pos2(x, body.top()), pos2(inspector.left(), body.bottom()));
    let timeline = (scene.mode == Mode::Animate || has(Area::Bottom)).then(|| {
        Rect::from_min_max(
            pos2(centre.left(), centre.bottom() - TIMELINE * k),
            centre.max,
        )
    });
    let view_bottom = timeline.map_or(centre.bottom(), |t| t.top());
    let options = Rect::from_min_size(centre.min, vec2(centre.width(), TOOL_OPTIONS * k));
    let view = Rect::from_min_max(options.left_bottom(), pos2(centre.right(), view_bottom));
    Parts {
        top,
        modes,
        status,
        shelf,
        left,
        help,
        view,
        options,
        timeline,
        inspector,
        guide,
    }
}

/// The left column's title, as each mode names its list.
fn list_title(mode: Mode) -> &'static str {
    match mode {
        Mode::Model => "In the scene",
        Mode::Logic => "Logic list",
        Mode::GameUi => "Screens",
        Mode::Sound => "Sounds",
        Mode::Materials => "Materials",
        Mode::PaintScatter => "Library",
        _ => "Scene list",
    }
}

/// The region of the window a thing to do is drawn at.
fn region(d: Do, areas: &[Area], words: &str, shown: &dyn Fn(&str) -> String) -> Area {
    let is_mode = |n: &str| {
        Mode::ALL
            .iter()
            .any(|m| n == m.label() || n == m.short_label() || shown(m.label()) == n)
    };
    match d {
        // The Timeline has a Play of its own.
        Do::Press("Play") if areas.contains(&Area::Bottom) && !areas.contains(&Area::TopBar) => {
            Area::Bottom
        }
        Do::Press(n) if is_mode(n) || n == "Play" || n == "Stop" => Area::TopBar,
        // Apply keeps a preview; it sits in the bar at the top of the 3D view.
        Do::Press("Apply") if areas.contains(&Area::View) => Area::View,
        Do::Menu(m, _) if MENUS.iter().any(|(name, _)| *name == m) => Area::TopBar,
        Do::Tool(_) => Area::Tools,
        Do::Press(n) if TABS.contains(&n) && areas.contains(&Area::Inspector) => Area::Inspector,
        Do::Keys(_)
        | Do::Stroke
        | Do::Click
        | Do::Points
        | Do::DragBox
        | Do::Gizmo
        | Do::Wire(..)
        | Do::Menu(..) => Area::View,
        // Where the step's words put it ("in the Inspector's Mode list").
        _ if said_area(d, words).is_some_and(|a| areas.contains(&a)) => {
            said_area(d, words).unwrap_or(Area::Inspector)
        }
        _ => areas
            .iter()
            .copied()
            .find(|a| !matches!(a, Area::TopBar | Area::Tools | Area::View))
            .or_else(|| areas.contains(&Area::View).then_some(Area::View))
            .or_else(|| areas.first().copied())
            .unwrap_or(Area::Inspector),
    }
}

/// The part of the window the step's words name in the sentence that
/// names this thing: the place word nearest to the thing's name.
pub fn said_area(d: Do, words: &str) -> Option<Area> {
    const PLACES: [(&str, Area); 14] = [
        ("Inspector", Area::Inspector),
        ("Tool shelf", Area::Tools),
        ("on the left", Area::Library),
        ("left column", Area::Library),
        ("Logic list", Area::Library),
        ("Scene list", Area::Library),
        ("In the scene", Area::Library),
        ("Screens", Area::Library),
        ("Library", Area::Library),
        ("top bar", Area::TopBar),
        ("row of modes", Area::TopBar),
        ("Timeline", Area::Bottom),
        ("3D view", Area::View),
        ("canvas", Area::View),
    ];
    let names = d.names();
    // The value picked comes before the list's name: "Pick Gold in Material".
    let name = match d {
        Do::Choose(_, v) => v,
        _ => *names.first()?,
    };
    let sentence = words.split(". ").find(|s| s.contains(name)).or_else(|| {
        names
            .iter()
            .find_map(|n| words.split(". ").find(|s| s.contains(n)))
    })?;
    let at = sentence.find(name).unwrap_or(0);
    let inside = at..at + name.len();
    PLACES
        .iter()
        .flat_map(|(w, a)| sentence.match_indices(w).map(move |(i, _)| (i, *a)))
        // "Save to Library" names a button, not the Library.
        .filter(|(i, _)| !inside.contains(i))
        .map(|(i, a)| ((i as i64 - at as i64).abs(), a))
        .min_by_key(|(dist, _)| *dist)
        .map(|(_, a)| a)
}

/// Things drawn straight into the 3D view, with no ring of their own.
fn in_view(d: Do) -> bool {
    matches!(
        d,
        Do::Stroke | Do::Click | Do::Points | Do::DragBox | Do::Gizmo | Do::Wire(..)
    )
}

/// The line under the picture for thing `d`, in words.
pub fn line(d: Do, areas: &[Area], words: &str, shown: &dyn Fn(&str) -> String) -> String {
    let at = match region(d, areas, words, shown) {
        // A name typed into the save window, which opens over everything.
        Area::TopBar if matches!(d, Do::Type(..)) => "",
        Area::TopBar if matches!(d, Do::Choose(..)) => "",
        Area::TopBar => " in the top bar",
        Area::Tools => " in the Tool shelf",
        Area::Library => " in the left column",
        Area::Right => " at the foot of the left column",
        Area::Inspector => " in the Inspector",
        Area::Bottom => " in the Timeline",
        // A box on a canvas, as "Click the title of the Add force box on the canvas".
        Area::View if words.contains("on the canvas") => " on the canvas",
        Area::View if matches!(d, Do::Press(_)) => " at the top of the 3D view",
        Area::View => "",
    };
    match d {
        Do::Press(n) if TABS.contains(&n) => {
            format!("Press the {} tab, at the top of the right column", shown(n))
        }
        Do::Press(n) => format!("Press {}{at}", shown(n)),
        Do::Menu(m, i) => format!("Press {m}, then {}", shown(i)),
        Do::Tool(n) => format!("Pick {}{at}", shown(n)),
        Do::Tick(n) => format!("Tick {}{at}", shown(n)),
        Do::Type(l, t) => format!("Type {t} in {}{at}", shown(l)),
        Do::Open(n) => format!("Open {}{at}", shown(n)),
        Do::Choose(l, v) => format!("Pick {} in {}{at}", shown(v), shown(l)),
        Do::Slider(n) => format!("Drag {}{at}", shown(n)),
        Do::Colour(n) => format!("Pick a colour in {}{at}", shown(n)),
        Do::Keys(k) => format!("Press {k}"),
        Do::Look(n) => format!("Look for {}{at}", shown(n)),
        Do::Code(n) => format!("Change {n}"),
        Do::Stroke => "Hold the left mouse button over the ground and drag".into(),
        Do::Click => "Click the place in the 3D view".into(),
        Do::Points => "Click points one after another in the 3D view".into(),
        Do::DragBox => "Drag a box over the ground".into(),
        Do::Gizmo => "Drag an arrow of the handle".into(),
        Do::Wire(a, b, c, e) => format!("Drag from {b} on {a} to {e} on {c}"),
    }
}

/// Draw the window for `scene` across `r`.
pub fn draw(p: &egui::Painter, r: Rect, scene: &Scene, ink: &Ink, shown: &dyn Fn(&str) -> String) {
    let k = r.width() / WINDOW.x;
    let pen = Pen { p, k, ink };
    let parts = parts(r, k, scene);
    p.rect(
        r,
        4.0,
        ink.window,
        Stroke::new(1.0, ink.line),
        StrokeKind::Inside,
    );

    // The menu row: File to Help, Play and the camera list, Undo to Settings.
    pen.fill(parts.top, ink.bar_row);
    let mut menus: Vec<(&str, Rect)> = Vec::new();
    let mut x = parts.top.left() + 8.0 * k;
    let mid = parts.top.center().y;
    for (name, _) in MENUS {
        let w = pen.text_w(name, 13.0) + 16.0 * k;
        let mr = Rect::from_center_size(pos2(x + w / 2.0, mid), vec2(w, 26.0 * k));
        pen.words(pos2(x + 8.0 * k, mid), name, 13.0, ink.text);
        menus.push((name, mr));
        x += w;
    }
    x += 18.0 * k;
    let play = Rect::from_min_size(pos2(x, mid - 13.0 * k), vec2(56.0 * k, 26.0 * k));
    pen.button(play, "Play", false, None);
    let camera = Rect::from_min_size(
        pos2(play.right() + 6.0 * k, play.top()),
        vec2(120.0 * k, 26.0 * k),
    );
    pen.button(camera, "First-person", false, None);
    let mut rx = parts.top.right() - 8.0 * k;
    let mut extra_top = Vec::new();
    for word in ["Settings", "Not saved", "Redo", "Undo"] {
        let w = pen.text_w(word, 13.0) + 16.0 * k;
        rx -= w;
        let colour = if word == "Redo" { ink.faint } else { ink.text };
        pen.words(pos2(rx + 8.0 * k, mid), word, 13.0, colour);
        extra_top.push(Rect::from_min_size(
            pos2(rx, mid - 13.0 * k),
            vec2(w, 26.0 * k),
        ));
    }

    // The mode row, the open mode in blue.
    pen.fill(parts.modes, ink.bar_row);
    let mut tabs: Vec<(Mode, Rect)> = Vec::new();
    let mut x = parts.modes.left() + 8.0 * k;
    for m in Mode::ALL {
        let word = if scene.short_modes {
            m.short_label()
        } else {
            m.label()
        };
        let w = 16.0 * k + 6.0 * k + pen.text_w(word, 13.0) + 18.0 * k;
        let tr = Rect::from_min_size(
            pos2(x, parts.modes.center().y - 14.0 * k),
            vec2(w, 28.0 * k),
        );
        pen.button(tr, word, m == scene.mode, Some(Glyph::of_mode(m)));
        tabs.push((m, tr));
        x += w + 4.0 * k;
    }

    // The Tool shelf, with this mode's tools.
    let mut tool_rects: Vec<(Tool, Rect)> = Vec::new();
    if let Some(s) = parts.shelf {
        pen.fill(s, ink.panel);
        pen.words(
            pos2(s.left() + 8.0 * k, s.top() + 16.0 * k),
            "Tools",
            14.0,
            ink.text,
        );
        let mut y = s.top() + 32.0 * k;
        for &t in scene.mode.tools() {
            let tr = Rect::from_min_size(
                pos2(s.left() + 6.0 * k, y),
                vec2(s.width() - 12.0 * k, 34.0 * k),
            );
            pen.button(
                tr,
                t.label(),
                scene.tool == Some(t),
                Some(Glyph::of_tool(t)),
            );
            tool_rects.push((t, tr));
            y += 38.0 * k;
        }
    }

    // The left column: its list, and the help panel at its foot.
    let rows = |col: Rect, title: &str, n: usize| -> Vec<Rect> {
        pen.fill(col, ink.panel);
        p.line_segment(
            [col.right_top(), col.right_bottom()],
            Stroke::new(1.0, ink.line),
        );
        pen.words(
            pos2(col.left() + 10.0 * k, col.top() + 18.0 * k),
            title,
            14.0,
            ink.text,
        );
        (0..n)
            .map(|i| {
                Rect::from_min_size(
                    pos2(
                        col.left() + 8.0 * k,
                        col.top() + 34.0 * k + i as f32 * 32.0 * k,
                    ),
                    vec2(col.width() - 16.0 * k, 26.0 * k),
                )
            })
            .filter(|b| b.bottom() < col.bottom() - 4.0 * k)
            .collect()
    };
    let left_rows = parts
        .left
        .map(|c| rows(c, list_title(scene.mode), 12))
        .unwrap_or_default();
    let help_rows = parts.help.map(|c| rows(c, "Guide", 6)).unwrap_or_default();
    if let Some(t) = parts.timeline {
        pen.fill(t, ink.panel);
        p.line_segment([t.left_top(), t.right_top()], Stroke::new(1.0, ink.line));
    }
    let timeline_rows: Vec<Rect> = parts
        .timeline
        .map(|t| {
            (0..4)
                .map(|i| {
                    Rect::from_min_size(
                        pos2(t.left() + 8.0 * k, t.top() + 12.0 * k + i as f32 * 40.0 * k),
                        vec2(t.width() * 0.6, 30.0 * k),
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    // The middle: tool options over the 3D view (or a mode's canvas).
    pen.fill(parts.options, ink.panel);
    let canvas = matches!(scene.mode, Mode::Logic | Mode::Materials | Mode::GameUi);
    if canvas {
        pen.fill(parts.view, ink.window);
    } else {
        let sky = Rect::from_min_max(
            parts.view.min,
            pos2(parts.view.right(), parts.view.center().y),
        );
        pen.fill(sky, ink.sky);
        pen.fill(
            Rect::from_min_max(sky.left_bottom(), parts.view.max),
            ink.ground,
        );
    }
    if let Some(t) = scene.tool {
        pen.words(
            pos2(parts.options.left() + 10.0 * k, parts.options.center().y),
            t.label(),
            13.0,
            ink.faint,
        );
    }

    // The Inspector: its tabs, then rows.
    pen.fill(parts.inspector, ink.panel);
    p.line_segment(
        [parts.inspector.left_top(), parts.inspector.left_bottom()],
        Stroke::new(1.0, ink.line),
    );
    let pressed_tabs: Vec<&str> = scene
        .does
        .iter()
        .filter_map(|d| match d {
            Do::Press(n) if TABS.contains(n) => Some(*n),
            Do::Menu("Window", n) if TABS.contains(n) => Some(*n),
            _ => None,
        })
        .collect();
    let mut tab_rects: Vec<(&str, Rect)> = Vec::new();
    let ix = parts.inspector.left() + 8.0 * k;
    let mut iy = parts.inspector.top() + 8.0 * k;
    if pressed_tabs.is_empty() {
        pen.words(
            pos2(ix + 2.0 * k, iy + 12.0 * k),
            "Inspector",
            14.0,
            ink.text,
        );
    } else {
        let mut tx = ix;
        let open = pressed_tabs
            .iter()
            .find(|t| **t != "Inspector")
            .copied()
            .unwrap_or("Inspector");
        for t in TABS {
            if t != "Inspector" && !pressed_tabs.contains(&t) {
                continue;
            }
            let glyph = match t {
                "History" => Glyph::History,
                "Phones" => Glyph::Phone,
                _ => Glyph::Inspector,
            };
            let w = 16.0 * k + 6.0 * k + pen.text_w(t, 13.0) + 18.0 * k;
            let tr = Rect::from_min_size(pos2(tx, iy), vec2(w, 26.0 * k));
            pen.button(tr, t, t == open, Some(glyph));
            tab_rects.push((t, tr));
            tx += w + 4.0 * k;
        }
    }
    iy += 36.0 * k;
    let inspector_rows: Vec<Rect> = (0..14)
        .map(|i| {
            Rect::from_min_size(
                pos2(ix, iy + i as f32 * 34.0 * k),
                vec2(parts.inspector.width() - 16.0 * k, 26.0 * k),
            )
        })
        .filter(|b| b.bottom() < parts.inspector.bottom() - 4.0 * k)
        .collect();

    // The Guide column, as it sits beside the Inspector.
    pen.fill(parts.guide, ink.guide);
    pen.fill(
        Rect::from_min_size(
            parts.guide.min,
            vec2((3.0 * k).max(1.5), parts.guide.height()),
        ),
        ink.blue,
    );
    pen.words(
        pos2(parts.guide.left() + 14.0 * k, parts.guide.top() + 18.0 * k),
        "GUIDE",
        13.0,
        ink.blue,
    );
    let gx = parts.guide.left() + 16.0 * k;
    let gw = parts.guide.width() - 30.0 * k;
    for (i, (y, w)) in [(56.0, 0.7), (92.0, 0.9), (150.0, 1.0), (186.0, 1.0)]
        .iter()
        .enumerate()
    {
        let colour = if i == 0 {
            ink.text.gamma_multiply(0.5)
        } else {
            ink.bar
        };
        p.rect_filled(
            Rect::from_min_size(pos2(gx, parts.guide.top() + y * k), vec2(gw * w, 14.0 * k)),
            3.0 * k,
            colour,
        );
    }
    let card = Rect::from_min_size(pos2(gx, parts.guide.top() + 230.0 * k), vec2(gw, 420.0 * k));
    p.rect_stroke(
        card,
        6.0 * k,
        Stroke::new(1.0, ink.blue),
        StrokeKind::Inside,
    );
    p.rect_filled(
        Rect::from_min_size(
            pos2(gx + 70.0 * k, parts.guide.bottom() - 52.0 * k),
            vec2(130.0 * k, 38.0 * k),
        ),
        4.0 * k,
        ink.blue,
    );

    // The status bar.
    pen.fill(parts.status, ink.bar_row);
    pen.words(
        pos2(parts.status.left() + 10.0 * k, parts.status.center().y),
        "Ready.",
        12.0,
        ink.faint,
    );

    // Grey rows where a panel holds things the step doesn't use, so the eye
    // goes to the gold.
    for b in left_rows
        .iter()
        .chain(&help_rows)
        .chain(&inspector_rows)
        .chain(&timeline_rows)
    {
        pen.bar(*b);
    }

    // Each thing to do: a ring at its place, and its close-up in the view.
    let next = |list: &[Rect], used: &mut usize| -> Option<Rect> {
        // Every other row, so rings never touch.
        let r = list
            .get(*used * 2 + 1)
            .or(list.get(*used))
            .or(list.last())
            .copied();
        *used += 1;
        r
    };
    let (mut in_left, mut in_help, mut in_insp, mut in_time, mut in_opts) = (0, 0, 0, 0, 0);
    // A ring with its number, or with none (a menu's name, opened first).
    let mut rings: Vec<(Option<usize>, Rect)> = Vec::new();
    for (n, d) in scene.does.iter().enumerate() {
        let place = match (region(*d, scene.areas, scene.words, shown), *d) {
            (_, d) if in_view(d) => None,
            (_, Do::Keys(_)) => None,
            (Area::TopBar, Do::Menu(m, item)) => {
                let Some((_, head)) = menus.iter().find(|(name, _)| *name == m) else {
                    continue;
                };
                rings.push((None, *head));
                Some(dropdown(&pen, *head, m, item, shown))
            }
            (Area::TopBar, Do::Press(name)) => tabs
                .iter()
                .find(|(m, _)| {
                    name == m.label() || name == m.short_label() || shown(m.label()) == name
                })
                .map(|(_, r)| *r)
                .or(Some(play)),
            // The list next to Play: how you play.
            (Area::TopBar, Do::Choose(..)) => Some(camera),
            (Area::TopBar, Do::Look(_)) => Some(extra_top[1]),
            // Typed into a window that opens over everything: no place to ring.
            (Area::TopBar, _) => None,
            (Area::Tools, Do::Tool(name)) => tool_rects
                .iter()
                .find(|(t, _)| t.label() == name)
                .map(|(_, r)| *r)
                .or_else(|| tool_rects.last().map(|(_, r)| *r)),
            (Area::Inspector, Do::Press(name)) if TABS.contains(&name) => {
                tab_rects.iter().find(|(t, _)| *t == name).map(|(_, r)| *r)
            }
            (Area::Inspector, _) => next(&inspector_rows, &mut in_insp),
            (Area::Library, _) => next(&left_rows, &mut in_left),
            (Area::Right, _) => next(&help_rows, &mut in_help),
            (Area::Bottom, _) => next(&timeline_rows, &mut in_time),
            (Area::View, _) | (Area::Tools, _) => {
                let w = 150.0 * k;
                let at = parts.options.right() - 10.0 * k - w * (in_opts + 1) as f32;
                in_opts += 1;
                Some(Rect::from_min_size(
                    pos2(at, parts.options.top() + 7.0 * k),
                    vec2(w - 6.0 * k, 26.0 * k),
                ))
            }
        };
        if let Some(r) = place {
            if !matches!(d, Do::Press(n) if TABS.contains(n))
                && !matches!(
                    region(*d, scene.areas, scene.words, shown),
                    Area::TopBar | Area::Tools
                )
            {
                // A control drawn where none was, so the ring has something in it.
                pen.button(
                    r,
                    &shown(d.names().first().copied().unwrap_or("")),
                    false,
                    None,
                );
            }
            rings.push((Some(n), r));
        }
    }

    // The close-ups: each beside its ring, on the side of the view nearest
    // it and level with it, so its dashed line is short.
    let pad = 8.0;
    let v = parts.view.shrink2(vec2(pad, pad));
    let badge_r = 9.0;
    let ring_of = |n: usize| rings.iter().find(|(m, _)| *m == Some(n)).map(|(_, r)| *r);
    let mut placed: Vec<(usize, Rect, bool)> = Vec::new();
    for (n, d) in scene.does.iter().enumerate() {
        if in_view(*d) {
            continue;
        }
        let h = d.rows() * ROW + 6.0;
        let longest = d
            .names()
            .iter()
            .map(|t| {
                p.layout_no_wrap(shown(t), FontId::proportional(13.0), ink.text)
                    .size()
                    .x
            })
            .fold(0.0, f32::max);
        let wants = match d {
            Do::Type(..) | Do::Slider(_) | Do::Choose(..) | Do::Keys(_) | Do::Code(_) => {
                longest + 140.0
            }
            _ => longest + 70.0,
        };
        let w = wants.clamp(110.0, 300.0).min(v.width());
        let (right, y) = match ring_of(n) {
            Some(r) => (r.center().x > v.center().x, r.center().y - h / 2.0),
            None => (false, v.top()),
        };
        let x = if right { v.right() - w } else { v.left() };
        placed.push((
            n,
            Rect::from_min_size(
                pos2(x, y.clamp(v.top(), (v.bottom() - h).max(v.top()))),
                vec2(w, h),
            ),
            right,
        ));
    }
    // Push apart close-ups on the same side that would overlap.
    placed.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    for i in 1..placed.len() {
        for j in 0..i {
            let (a, b) = (placed[j].1, placed[i].1);
            if a.intersects(b) {
                placed[i].1 = b.translate(vec2(0.0, a.bottom() + 6.0 - b.top()));
            }
        }
    }
    let mut tags: Vec<(usize, Rect)> = Vec::new();
    let mut lowest = v.top();
    for (n, box_, _) in &placed {
        let d = scene.does[*n];
        p.rect(
            *box_,
            5.0,
            ink.callout,
            Stroke::new(1.0, ink.gold.gamma_multiply(0.5)),
            StrokeKind::Inside,
        );
        let inner = Rect::from_min_max(
            pos2(box_.left() + badge_r * 2.0 + 10.0, box_.top() + 1.0),
            box_.max - vec2(6.0, 0.0),
        );
        draw_do(&p.with_clip_rect(*box_), inner, d, ink, shown);
        badge(
            p,
            pos2(box_.left() + badge_r + 5.0, box_.top() + 14.0),
            n + 1,
            ink,
            badge_r,
        );
        tags.push((*n, *box_));
        lowest = lowest.max(box_.bottom() + 6.0);
    }
    // Moving the mouse or a handle in the view: the middle of what is left.
    let gestures: Vec<(usize, Do)> = scene
        .does
        .iter()
        .enumerate()
        .filter(|(_, d)| in_view(**d))
        .map(|(n, d)| (n, *d))
        .collect();
    if !gestures.is_empty() {
        let top = lowest
            .min(v.bottom() - 2.0 * ROW * gestures.len() as f32)
            .max(v.top());
        let each = (v.bottom() - top) / gestures.len() as f32;
        for (i, (n, d)) in gestures.iter().enumerate() {
            let w = (v.width() - badge_r * 2.0 - 10.0).min(320.0);
            let gr = Rect::from_min_size(
                pos2(v.center().x - w / 2.0 + badge_r, top + i as f32 * each),
                vec2(w, each.min(d.rows() * ROW + 24.0)),
            );
            draw_do(&p.with_clip_rect(parts.view), gr, *d, ink, shown);
            badge(
                p,
                pos2(gr.left() - badge_r - 4.0, gr.top() + 12.0),
                n + 1,
                ink,
                badge_r,
            );
        }
    }

    // Rings over the window, with a dashed line from each close-up.
    for (n, r) in &rings {
        let ring = r.expand(2.0);
        p.rect_stroke(ring, 4.0, Stroke::new(2.0, ink.gold), StrokeKind::Outside);
        let Some(n) = n else { continue };
        if let Some((_, tag)) = tags.iter().find(|(m, _)| m == n) {
            let target = ring.center();
            let from = if target.x < tag.left() {
                tag.left_center()
            } else if target.x > tag.right() {
                tag.right_center()
            } else if target.y < tag.top() {
                tag.center_top()
            } else {
                tag.center_bottom()
            };
            let to = closest_edge(ring, from);
            p.extend(Shape::dashed_line(
                &[from, to],
                Stroke::new(1.5, ink.gold),
                5.0,
                4.0,
            ));
        }
        badge(p, ring.left_top(), n + 1, ink, 7.0);
    }
}

/// The point on `r`'s edge nearest `from`.
fn closest_edge(r: Rect, from: Pos2) -> Pos2 {
    pos2(
        from.x.clamp(r.left(), r.right()),
        from.y.clamp(r.top(), r.bottom()),
    )
}

/// A number in a gold circle.
fn badge(p: &egui::Painter, at: Pos2, n: usize, ink: &Ink, r: f32) {
    p.circle_filled(at, r, ink.gold);
    p.text(
        at,
        Align2::CENTER_CENTER,
        n.to_string(),
        FontId::proportional(r * 1.3),
        ink.on_blue,
    );
}

/// The menu `m` drawn open under its name, with `item` in it. Returns the
/// item's row.
fn dropdown(pen: &Pen, head: Rect, m: &str, item: &str, shown: &dyn Fn(&str) -> String) -> Rect {
    let k = pen.k;
    let items: Vec<&str> = MENUS
        .iter()
        .find(|(name, _)| *name == m)
        .map(|(_, items)| items.to_vec())
        .unwrap_or_default();
    let at = items.iter().position(|i| i.starts_with(item));
    let mut list: Vec<String> = items.iter().map(|s| s.to_string()).collect();
    if at.is_none() {
        // A mode's own File item comes after the ones every mode has.
        list.push(String::new());
        list.push(shown(item));
    }
    let target = at.unwrap_or(list.len() - 1);
    let width = list
        .iter()
        .map(|s| pen.text_w(s, 13.0))
        .fold(160.0 * k, f32::max)
        + 28.0 * k;
    let row = 26.0 * k;
    let box_ = Rect::from_min_size(
        head.left_bottom() + vec2(0.0, 2.0 * k),
        vec2(width, row * list.len() as f32 + 8.0 * k),
    );
    pen.p.rect(
        box_,
        4.0 * k,
        pen.ink.menu,
        Stroke::new(1.0, pen.ink.line),
        StrokeKind::Inside,
    );
    let mut hit = box_;
    for (i, s) in list.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(box_.left() + 4.0 * k, box_.top() + 4.0 * k + i as f32 * row),
            vec2(width - 8.0 * k, row),
        );
        if s.is_empty() {
            pen.p.line_segment(
                [r.left_center(), r.right_center()],
                Stroke::new(1.0, pen.ink.line),
            );
            continue;
        }
        pen.words(
            pos2(r.left() + 10.0 * k, r.center().y),
            s,
            13.0,
            pen.ink.text,
        );
        if i == target {
            hit = r;
        }
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every menu item a picture draws is in layout.rs, in the same order,
    /// so a renamed or moved item shows up here.
    #[test]
    fn menus_match_the_real_menus() {
        let source = include_str!("../layout.rs");
        for (menu, items) in MENUS {
            let start = source
                .find(&format!("\"{menu}\""))
                .unwrap_or_else(|| panic!("no {menu} menu in layout.rs"));
            let mut from = start;
            for item in *items {
                let at = source[from..]
                    .find(&format!("\"{item}\""))
                    .unwrap_or_else(|| {
                        panic!("{menu} > {item} isn't after the item before it in layout.rs")
                    });
                from += at;
            }
        }
    }

    #[test]
    fn a_menu_step_rings_the_menu_and_its_item() {
        let areas = [Area::TopBar];
        assert_eq!(
            region(Do::Menu("File", "Save scene"), &areas, "", &|t| t.into()),
            Area::TopBar
        );
        assert_eq!(
            line(Do::Menu("File", "Save scene"), &areas, "", &|t| t.into()),
            "Press File, then Save scene"
        );
        // A menu that isn't Terra Forge's (Unity's) is a close-up only.
        assert_eq!(
            region(Do::Menu("TerraForge", "Open"), &areas, "", &|t| t.into()),
            Area::View
        );
    }

    #[test]
    fn tabs_and_modes_go_to_their_place() {
        let s = |t: &str| t.to_string();
        let areas = [Area::TopBar, Area::Inspector];
        assert_eq!(
            region(Do::Press("Inspector"), &areas, "", &s),
            Area::Inspector
        );
        assert_eq!(region(Do::Press("Terrain"), &areas, "", &s), Area::TopBar);
        assert_eq!(region(Do::Press("Paint"), &areas, "", &s), Area::TopBar);
        assert_eq!(region(Do::Press("Apply"), &areas, "", &s), Area::Inspector);
        let both = [Area::Inspector, Area::View];
        assert_eq!(
            line(Do::Press("Apply"), &both, "", &s),
            "Press Apply at the top of the 3D view"
        );
        assert_eq!(
            line(Do::Press("Inspector"), &areas, "", &s),
            "Press the Inspector tab, at the top of the right column"
        );
    }
}
