//! A node graph canvas: boxes joined by lines. The material editor uses it,
//! and the texture maker can use it the same way: give it a `Graph` from
//! `tf_graph` and a [`GraphLook`] that names the nodes and pins.
//!
//! Controls, all shown in hover cards and the bottom bar:
//! - drag a node's title to move it (and every other selected node)
//! - click a node to pick it; Shift+click adds to the picked nodes
//! - drag from an output dot (right side) to an input dot (left side) to link
//! - drag a linked input dot away to unlink it, or onto another input to move it
//! - drag empty space to move the view; mouse wheel to zoom
//! - Delete removes the picked nodes

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use std::collections::BTreeSet;
use tf_graph::{Graph, InPin, NodeId, NodeKind, OutPin};

/// Sizes in graph units (one unit is one screen point at 100% zoom).
pub const NODE_WIDTH: f32 = 184.0;
pub const HEADER: f32 = 30.0;
pub const PREVIEW: f32 = 72.0;
pub const ROW: f32 = 24.0;
const PIN_RADIUS: f32 = 6.0;
const MIN_ZOOM: f32 = 0.3;
const MAX_ZOOM: f32 = 2.0;

/// How one pin looks and what its hover card says.
pub struct PinLook {
    pub name: String,
    /// One sentence on what the pin is for.
    pub help: String,
    /// The kind of value, in words ("Number", "Colour or direction").
    pub kind_word: String,
    pub colour: Color32,
}

/// What the canvas needs to know about the nodes it draws.
pub trait GraphLook<K: NodeKind> {
    fn title(&self, id: NodeId, kind: &K) -> String;
    fn help(&self, id: NodeId, kind: &K) -> String;
    fn input(&self, id: NodeId, kind: &K, pin: usize) -> PinLook;
    fn output(&self, id: NodeId, kind: &K, pin: usize) -> PinLook;
    /// The small picture on the node, if any.
    fn preview(&self, id: NodeId) -> Option<egui::TextureId>;
    /// A short word under the title, such as "Unity setting".
    fn badge(&self, _id: NodeId, _kind: &K) -> Option<String> {
        None
    }
}

/// Size of a node in graph units. Use this for `tf_graph::auto_arrange`.
pub fn node_size<K: NodeKind>(kind: &K) -> [f32; 2] {
    let rows = kind.input_count().max(kind.output_count()) as f32;
    [NODE_WIDTH, HEADER + PREVIEW + 8.0 + rows * ROW + 6.0]
}

fn input_offset(i: usize) -> Vec2 {
    vec2(0.0, HEADER + PREVIEW + 8.0 + ROW * (i as f32 + 0.5))
}

fn output_offset(i: usize) -> Vec2 {
    vec2(NODE_WIDTH, HEADER + PREVIEW + 8.0 + ROW * (i as f32 + 0.5))
}

/// Something the canvas did that the editor should know about.
#[derive(Debug, Clone, PartialEq)]
pub enum GraphEvent {
    /// The graph changed. The text names the change for the History list.
    Changed(String),
    /// A message for the bottom bar.
    Message(String),
}

#[derive(Clone, Copy)]
struct LinkDrag {
    from: OutPin,
}

/// Where the view is and what is picked. Keep one per graph being edited.
pub struct GraphView {
    pub pan: Vec2,
    pub zoom: f32,
    pub selected: BTreeSet<NodeId>,
    link: Option<LinkDrag>,
    moved: bool,
    fit_pending: bool,
    last_rect: Rect,
}

impl Default for GraphView {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            selected: BTreeSet::new(),
            link: None,
            moved: false,
            fit_pending: true,
            last_rect: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
        }
    }
}

impl GraphView {
    /// Show every node on the next frame.
    pub fn fit_next_frame(&mut self) {
        self.fit_pending = true;
    }

    /// The middle of the visible canvas, in graph units: where new nodes go.
    pub fn centre(&self) -> [f32; 2] {
        let c = (self.last_rect.center() - self.last_rect.min - self.pan) / self.zoom;
        [c.x, c.y]
    }

    /// Move the view the least amount so a node at `pos` of `size` shows.
    pub fn show_area(&mut self, pos: [f32; 2], size: [f32; 2]) {
        let view = self.last_rect.shrink(20.0);
        let r = Rect::from_min_size(
            self.last_rect.min + self.pan + vec2(pos[0], pos[1]) * self.zoom,
            vec2(size[0], size[1]) * self.zoom,
        );
        if r.bottom() > view.bottom() {
            self.pan.y -= r.bottom() - view.bottom();
        }
        if r.top() < view.top() {
            self.pan.y += view.top() - r.top();
        }
        if r.right() > view.right() {
            self.pan.x -= r.right() - view.right();
        }
        if r.left() < view.left() {
            self.pan.x += view.left() - r.left();
        }
    }

    fn fit<K: NodeKind>(&mut self, rect: Rect, graph: &Graph<K>) {
        let mut bounds = Rect::NOTHING;
        for n in graph.nodes() {
            let s = node_size(&n.kind);
            bounds = bounds.union(Rect::from_min_size(
                pos2(n.pos[0], n.pos[1]),
                vec2(s[0], s[1]),
            ));
        }
        if !bounds.is_positive() {
            self.zoom = 1.0;
            self.pan = rect.size() * 0.5;
            return;
        }
        let margin = 40.0;
        let zx = (rect.width() - margin * 2.0) / bounds.width();
        let zy = (rect.height() - margin * 2.0) / bounds.height();
        self.zoom = zx.min(zy).clamp(MIN_ZOOM, 1.0);
        self.pan = rect.size() * 0.5 - bounds.center().to_vec2() * self.zoom;
    }

    /// Draw the graph and handle the mouse. Fills the space it is given.
    pub fn show<K: NodeKind>(
        &mut self,
        ui: &mut egui::Ui,
        graph: &mut Graph<K>,
        look: &dyn GraphLook<K>,
    ) -> Vec<GraphEvent> {
        let mut events = Vec::new();
        let rect = ui.available_rect_before_wrap();
        self.last_rect = rect;
        if self.fit_pending {
            self.fit(rect, graph);
            self.fit_pending = false;
        }
        let canvas = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let visuals = ui.visuals().clone();
        let text_colour = visuals.text_color();
        let weak_text = visuals.weak_text_color();
        let accent = visuals.selection.bg_fill;
        let border = visuals.widgets.noninteractive.bg_stroke.color;

        // Zoom around the mouse.
        if canvas.hovered() {
            let (scroll, pointer) = ui.input(|i| (i.smooth_scroll_delta.y, i.pointer.hover_pos()));
            if scroll != 0.0
                && let Some(p) = pointer
            {
                let old = self.zoom;
                self.zoom = (self.zoom * (scroll * 0.002).exp()).clamp(MIN_ZOOM, MAX_ZOOM);
                let g = (p - rect.min - self.pan) / old;
                self.pan = p - rect.min - g * self.zoom;
            }
        }
        if canvas.dragged() {
            self.pan += canvas.drag_delta();
        }
        if canvas.clicked() {
            self.selected.clear();
        }

        let zoom = self.zoom;
        let origin = rect.min + self.pan;
        let to_screen = |p: [f32; 2]| origin + vec2(p[0], p[1]) * zoom;

        // Calm dotted background so moving the view can be seen.
        painter.rect_filled(rect, 0.0, visuals.extreme_bg_color);
        let step = 32.0 * zoom;
        if step > 10.0 {
            let start = origin - ((origin - rect.min) / step).floor() * step;
            let mut y = start.y;
            while y < rect.max.y {
                let mut x = start.x;
                while x < rect.max.x {
                    painter.circle_filled(pos2(x, y), 1.0, border);
                    x += step;
                }
                y += step;
            }
        }

        // Links are drawn first (under the nodes), once node moves are known.
        let links_layer = painter.add(egui::Shape::Noop);

        let font = FontId::proportional(14.0 * zoom);
        let small = FontId::proportional(12.5 * zoom);
        let shift = ui.input(|i| i.modifiers.shift);
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let released = ui.input(|i| i.pointer.any_released());
        let ids: Vec<NodeId> = graph.nodes().iter().map(|n| n.id).collect();
        let mut move_by = Vec2::ZERO;
        let mut start_link: Option<LinkDrag> = None;
        let mut unlink: Option<(InPin, String)> = None;

        for &id in &ids {
            let node = graph.node(id).expect("listed above");
            let size = node_size(&node.kind);
            let r = Rect::from_min_size(to_screen(node.pos), vec2(size[0], size[1]) * zoom);
            if !r.intersects(rect.expand(40.0)) {
                continue;
            }
            let selected = self.selected.contains(&id);
            let title = look.title(id, &node.kind);
            let help = look.help(id, &node.kind);

            // Body: a click picks the node.
            let body = ui.interact(r, ui.scope_id().with(("node", id)), Sense::click());
            let header_rect = Rect::from_min_size(r.min, vec2(r.width(), HEADER * zoom));
            let header = ui
                .interact(
                    header_rect,
                    ui.scope_id().with(("node_header", id)),
                    Sense::click_and_drag(),
                )
                .on_hover_text(format!("{title}\n{help}\nDrag the title to move it."));
            if body.clicked() || header.clicked() || header.drag_started() {
                if shift {
                    if !self.selected.remove(&id) || header.drag_started() {
                        self.selected.insert(id);
                    }
                } else if !(selected && header.drag_started()) {
                    self.selected.clear();
                    self.selected.insert(id);
                }
            }
            if header.dragged() {
                move_by += header.drag_delta() / zoom;
            }

            // Frame.
            let corner = 6.0 * zoom;
            painter.rect_filled(r, corner, visuals.faint_bg_color);
            painter.rect_filled(
                header_rect,
                egui::CornerRadius {
                    nw: corner as u8,
                    ne: corner as u8,
                    sw: 0,
                    se: 0,
                },
                visuals.panel_fill,
            );
            let stroke = if self.selected.contains(&id) {
                Stroke::new(2.0, accent)
            } else {
                Stroke::new(1.0, border)
            };
            painter.rect_stroke(r, corner, stroke, egui::StrokeKind::Inside);
            painter.text(
                header_rect.left_center() + vec2(8.0 * zoom, 0.0),
                Align2::LEFT_CENTER,
                &title,
                font.clone(),
                text_colour,
            );
            if let Some(badge) = look.badge(id, &node.kind) {
                painter.text(
                    header_rect.right_center() - vec2(8.0 * zoom, 0.0),
                    Align2::RIGHT_CENTER,
                    badge,
                    small.clone(),
                    accent,
                );
            }

            // Picture.
            let pic = Rect::from_center_size(
                pos2(
                    r.center().x,
                    r.min.y + (HEADER + 4.0 + PREVIEW * 0.5) * zoom,
                ),
                Vec2::splat(PREVIEW * zoom),
            );
            match look.preview(id) {
                Some(tex) => {
                    painter.image(
                        tex,
                        pic,
                        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None => {
                    painter.rect_stroke(
                        pic,
                        2.0,
                        Stroke::new(1.0, border),
                        egui::StrokeKind::Inside,
                    );
                }
            }

            // Pins.
            for i in 0..node.kind.input_count() {
                let p = to_screen(node.pos) + input_offset(i) * zoom;
                let pin = look.input(id, &node.kind, i);
                let linked = graph.source(InPin { node: id, pin: i }).is_some();
                draw_pin(&painter, p, pin.colour, linked, zoom);
                painter.text(
                    p + vec2(12.0 * zoom, 0.0),
                    Align2::LEFT_CENTER,
                    &pin.name,
                    small.clone(),
                    text_colour,
                );
                let hit = Rect::from_center_size(
                    p,
                    Vec2::splat((PIN_RADIUS * 2.0 + 8.0) * zoom.max(0.8)),
                );
                let resp = ui
                    .interact(hit, ui.scope_id().with(("in", id, i)), Sense::drag())
                    .on_hover_text(format!(
                        "{} ({})\n{}\n{}",
                        pin.name,
                        pin.kind_word,
                        pin.help,
                        if linked {
                            "Drag the dot away to unlink it."
                        } else {
                            "Drag a line here from an output dot to link it."
                        }
                    ));
                if resp.drag_started()
                    && let Some(src) = graph.source(InPin { node: id, pin: i })
                {
                    unlink = Some((InPin { node: id, pin: i }, pin.name.clone()));
                    start_link = Some(LinkDrag { from: src });
                }
            }
            for i in 0..node.kind.output_count() {
                let p = to_screen(node.pos) + output_offset(i) * zoom;
                let pin = look.output(id, &node.kind, i);
                let linked = graph
                    .links()
                    .iter()
                    .any(|l| l.from == OutPin { node: id, pin: i });
                draw_pin(&painter, p, pin.colour, linked, zoom);
                painter.text(
                    p - vec2(12.0 * zoom, 0.0),
                    Align2::RIGHT_CENTER,
                    &pin.name,
                    small.clone(),
                    text_colour,
                );
                let hit = Rect::from_center_size(
                    p,
                    Vec2::splat((PIN_RADIUS * 2.0 + 8.0) * zoom.max(0.8)),
                );
                let resp = ui
                    .interact(hit, ui.scope_id().with(("out", id, i)), Sense::drag())
                    .on_hover_text(format!(
                        "{} ({})\n{}\nDrag from this dot to an input dot to link them.",
                        pin.name, pin.kind_word, pin.help
                    ));
                if resp.drag_started() {
                    start_link = Some(LinkDrag {
                        from: OutPin { node: id, pin: i },
                    });
                }
            }
        }

        if let Some((pin, name)) = unlink {
            graph.disconnect(pin);
            events.push(GraphEvent::Changed(format!("Unlinked {name}")));
        }

        // Move picked nodes.
        if move_by != Vec2::ZERO {
            for id in self.selected.clone() {
                if let Some(n) = graph.node_mut(id) {
                    n.pos[0] += move_by.x;
                    n.pos[1] += move_by.y;
                }
            }
            self.moved = true;
        }
        if self.moved && released {
            self.moved = false;
            let what = if self.selected.len() == 1 {
                "node"
            } else {
                "nodes"
            };
            events.push(GraphEvent::Changed(format!("Moved {what}")));
        }

        if let Some(l) = start_link {
            self.link = Some(l);
        }

        // Finish a link drag: drop on an input dot to link.
        if let Some(drag) = self.link
            && released
        {
            self.link = None;
            if let Some(p) = pointer
                && let Some(target) = input_under(graph, p, &to_screen, zoom)
            {
                let name = look
                    .input(
                        target.node,
                        &graph.node(target.node).expect("found").kind,
                        target.pin,
                    )
                    .name;
                match graph.connect(drag.from, target) {
                    Ok(()) => events.push(GraphEvent::Changed(format!("Linked {name}"))),
                    Err(e) => events.push(GraphEvent::Message(e.message().to_string())),
                }
            }
        }

        // Lines.
        let mut shapes = Vec::new();
        for link in graph.links() {
            let (Some(a), Some(b)) = (graph.node(link.from.node), graph.node(link.to.node)) else {
                continue;
            };
            let from = to_screen(a.pos) + output_offset(link.from.pin) * zoom;
            let to = to_screen(b.pos) + input_offset(link.to.pin) * zoom;
            let colour = look.output(a.id, &a.kind, link.from.pin).colour;
            shapes.push(curve(from, to, colour, zoom));
        }
        if let Some(drag) = self.link
            && let Some(p) = pointer
            && let Some(a) = graph.node(drag.from.node)
        {
            let from = to_screen(a.pos) + output_offset(drag.from.pin) * zoom;
            shapes.push(curve(from, p, accent, zoom));
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        painter.set(links_layer, egui::Shape::Vec(shapes));

        // Delete picked nodes.
        let delete = !ui.ctx().egui_wants_keyboard_input()
            && (canvas.hovered() || ui.rect_contains_pointer(rect))
            && ui
                .input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace));
        if delete && !self.selected.is_empty() {
            let mut removed = 0;
            let mut kept = Vec::new();
            for id in self.selected.clone() {
                let title = graph
                    .node(id)
                    .map(|n| look.title(id, &n.kind))
                    .unwrap_or_default();
                if graph.remove(id).is_some() {
                    removed += 1;
                    self.selected.remove(&id);
                } else {
                    kept.push(title);
                }
            }
            if removed > 0 {
                let what = if removed == 1 {
                    "node".to_string()
                } else {
                    format!("{removed} nodes")
                };
                events.push(GraphEvent::Changed(format!("Removed {what}")));
            }
            for k in kept {
                events.push(GraphEvent::Message(format!(
                    "{k} cannot be removed. Every material needs one."
                )));
            }
        }

        let _ = weak_text;
        events
    }
}

fn draw_pin(painter: &egui::Painter, p: Pos2, colour: Color32, linked: bool, zoom: f32) {
    let r = PIN_RADIUS * zoom.max(0.6);
    // Filled when linked, hollow when not: shape as well as colour.
    if linked {
        painter.circle_filled(p, r, colour);
    } else {
        painter.circle_stroke(p, r - 1.0, Stroke::new(2.0, colour));
    }
}

fn curve(from: Pos2, to: Pos2, colour: Color32, zoom: f32) -> egui::Shape {
    let bend = ((to.x - from.x).abs() * 0.5).max(40.0 * zoom);
    egui::epaint::CubicBezierShape::from_points_stroke(
        [from, from + vec2(bend, 0.0), to - vec2(bend, 0.0), to],
        false,
        Color32::TRANSPARENT,
        Stroke::new(2.5 * zoom.max(0.6), colour),
    )
    .into()
}

fn input_under<K: NodeKind>(
    graph: &Graph<K>,
    p: Pos2,
    to_screen: &dyn Fn([f32; 2]) -> Pos2,
    zoom: f32,
) -> Option<InPin> {
    let reach = (PIN_RADIUS + 10.0) * zoom.max(0.8);
    let mut best: Option<(f32, InPin)> = None;
    for n in graph.nodes() {
        for i in 0..n.kind.input_count() {
            let d = (to_screen(n.pos) + input_offset(i) * zoom).distance(p);
            if d < reach && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, InPin { node: n.id, pin: i }));
            }
        }
    }
    best.map(|(_, pin)| pin)
}
