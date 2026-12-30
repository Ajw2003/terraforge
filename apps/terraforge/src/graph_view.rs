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
//! - Ctrl+C, Ctrl+X, Ctrl+V and Ctrl+D copy, cut, paste and duplicate the
//!   picked nodes; Ctrl+Shift+C and Ctrl+Shift+V copy one node's settings
//!   onto others of the same sort; Ctrl+A picks every node. The same are on
//!   the right-click menus. The editor that owns the graph reads the keys
//!   ([`NodeAction::from_keys`]) and keeps what was copied, so nodes paste
//!   from one material or texture into another.

use crate::help::Note;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use std::collections::BTreeSet;
use tf_graph::{Clip, Graph, InPin, NodeId, NodeKind, OutPin};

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

/// How big a dot's grab area is: a little bigger than the dot, never so
/// small it is hard to hit, and never taller than one row, so zoomed out a
/// press on a dot takes that dot and not the one under it.
fn pin_hit_size(zoom: f32) -> f32 {
    ((PIN_RADIUS * 2.0 + 8.0) * zoom.max(0.8)).min(ROW * zoom)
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
    /// Something picked from a right-click menu. `at` is where the menu
    /// was opened, in graph units, so Paste lands there.
    Action { action: NodeAction, at: [f32; 2] },
    /// Add a node here: picked from the right-click menu of empty space,
    /// only when [`GraphView::offers_add`] is on. `at` is in graph units,
    /// `screen` is where the menu was, for the editor's search list.
    AddHere { at: [f32; 2], screen: Pos2 },
    /// A link dragged from an output and let go over empty space, only when
    /// [`GraphView::offers_add`] is on: the editor offers the nodes that
    /// can take it, as Unreal does when you drag off a pin.
    DroppedLink {
        from: OutPin,
        at: [f32; 2],
        screen: Pos2,
    },
}

/// Copy, paste and the other things done to picked nodes, by key or from a
/// right-click menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeAction {
    Copy,
    Cut,
    Paste,
    Duplicate,
    CopySettings,
    PasteSettings,
    PickAll,
    Delete,
}

impl NodeAction {
    /// The menu words and hover card.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Copy => (
                "Copy",
                "Copies the picked nodes and the links between them. Paste them here or in another one. Key: Ctrl+C",
            ),
            Self::Cut => (
                "Cut",
                "Copies the picked nodes, then takes them out of the graph. You can undo this. Key: Ctrl+X",
            ),
            Self::Paste => (
                "Paste",
                "Adds the copied nodes here, linked to each other as they were. You can undo this. Key: Ctrl+V",
            ),
            Self::Duplicate => (
                "Duplicate",
                "Adds a copy of the picked nodes next to them. You can undo this. Key: Ctrl+D",
            ),
            Self::CopySettings => (
                "Copy settings",
                "Copies this node's settings and values, to paste onto another node of the same sort. Key: Ctrl+Shift+C",
            ),
            Self::PasteSettings => (
                "Paste settings",
                "Gives the picked nodes of the same sort the copied settings and values. You can undo this. Key: Ctrl+Shift+V",
            ),
            Self::PickAll => (
                "Pick every node",
                "Picks every node in the graph. Key: Ctrl+A",
            ),
            Self::Delete => (
                "Delete",
                "Takes the picked nodes out of the graph. You can undo this. Key: Delete",
            ),
        }
    }

    /// The node actions pressed this frame: Ctrl+C, Ctrl+X, Ctrl+V,
    /// Ctrl+D, Ctrl+A, and with Shift, Copy settings and Paste settings.
    /// Only call this when nobody is typing in a text box.
    pub fn from_keys(i: &mut egui::InputState) -> Vec<Self> {
        use egui::{Event, Key, KeyboardShortcut, Modifiers};
        let mut out = Vec::new();
        let shift = i.modifiers.shift;
        let mut pasted = false;
        for e in &i.events {
            match e {
                Event::Copy => out.push(if shift {
                    Self::CopySettings
                } else {
                    Self::Copy
                }),
                Event::Cut => out.push(Self::Cut),
                // Ctrl+V comes as Paste when the system clipboard has text,
                // and as a plain key press when it has none.
                Event::Paste(_) => pasted = true,
                Event::Key {
                    key: Key::V,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => pasted = true,
                _ => {}
            }
        }
        if pasted {
            out.push(if shift {
                Self::PasteSettings
            } else {
                Self::Paste
            });
        }
        if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::D)) {
            out.push(Self::Duplicate);
        }
        if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::A)) {
            out.push(Self::PickAll);
        }
        out
    }
}

/// What the Materials or Textures page last copied: nodes, one node's
/// settings, or a whole material or texture (`D`).
#[derive(Clone, Debug, PartialEq)]
pub enum Copied<K, D> {
    Nodes(Clip<K>),
    Settings(K),
    Whole(D),
}

/// What a node action did.
#[derive(Debug, Default, PartialEq)]
pub struct Done {
    /// The History line, when the graph changed.
    pub label: Option<String>,
    /// For the bottom bar.
    pub message: String,
    /// Put this on the system clipboard, so Ctrl+V reaches TerraForge.
    pub clipboard_text: Option<String>,
}

impl Done {
    fn say(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }

    fn changed(label: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            message: message.into(),
            ..Self::default()
        }
    }
}

/// "1 node" or "3 nodes".
pub fn nodes_word(n: usize) -> String {
    if n == 1 {
        "1 node".into()
    } else {
        format!("{n} nodes")
    }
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
    /// Where the last right-click menu was opened, in graph units.
    menu_at: [f32; 2],
    /// Where on screen, for an Add search list opened from it.
    menu_screen: Pos2,
    /// The editor can add nodes from a search list: the right-click menu of
    /// empty space gets "Add a box here" and a link let go over empty space
    /// asks for one.
    pub offers_add: bool,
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
            menu_at: [0.0; 2],
            menu_screen: Pos2::ZERO,
            offers_add: false,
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

    /// A point on screen in graph units, as of the last frame.
    pub fn to_graph(&self, p: Pos2) -> [f32; 2] {
        let g = (p - self.last_rect.min - self.pan) / self.zoom;
        [g.x, g.y]
    }

    /// Where a node at `pos` of `size` is on screen, as of the last frame.
    pub fn screen_rect(&self, pos: [f32; 2], size: [f32; 2]) -> Rect {
        Rect::from_min_size(
            self.last_rect.min + self.pan + vec2(pos[0], pos[1]) * self.zoom,
            vec2(size[0], size[1]) * self.zoom,
        )
        .intersect(self.last_rect)
    }

    /// Where a node's pin is on screen, as of the last frame: an output pin
    /// on its right edge, an input pin on its left.
    #[cfg(test)]
    pub fn pin_screen(&self, pos: [f32; 2], output: bool, pin: usize) -> Pos2 {
        let off = if output {
            output_offset(pin)
        } else {
            input_offset(pin)
        };
        self.last_rect.min + self.pan + (vec2(pos[0], pos[1]) + off) * self.zoom
    }

    /// The canvas on screen, as of the last frame.
    #[cfg(test)]
    pub fn canvas_rect(&self) -> Rect {
        self.last_rect
    }

    /// How far the canvas is moved, in points.
    pub fn pan(&self) -> Vec2 {
        self.pan
    }

    /// How far the canvas is zoomed in: 1 is the boxes' own size.
    #[cfg(test)]
    pub fn zoom(&self) -> f32 {
        self.zoom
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

    /// Where a paste goes: under the mouse if it is over the graph, or else
    /// the middle of the view.
    pub fn paste_spot(&self, pointer: Option<Pos2>) -> [f32; 2] {
        match pointer.filter(|p| self.last_rect.contains(*p)) {
            Some(p) => {
                let g = (p - self.last_rect.min - self.pan) / self.zoom;
                [g.x, g.y]
            }
            None => self.centre(),
        }
    }

    /// Do `action` to the picked nodes of `graph`, with `copied` as the
    /// clipboard. `at` is where a paste lands (see [`Self::paste_spot`]).
    /// Returns None when the action is not about nodes: Copy with no node
    /// picked, or Paste when a whole material or texture was copied. The
    /// editor then copies or pastes the whole thing instead.
    pub fn act<K, D>(
        &mut self,
        graph: &mut Graph<K>,
        copied: &mut Option<Copied<K, D>>,
        action: NodeAction,
        at: [f32; 2],
        title: &dyn Fn(&K) -> String,
    ) -> Option<Done>
    where
        K: NodeKind + Clone + PartialEq,
    {
        self.selected.retain(|id| graph.node(*id).is_some());
        let done = match action {
            NodeAction::Copy | NodeAction::Cut => {
                if self.selected.is_empty() {
                    return (action == NodeAction::Cut)
                        .then(|| Done::say("Pick the nodes to cut first."));
                }
                let Some(clip) = graph.copy(&self.selected) else {
                    return Some(Done::say(
                        "The output node cannot be copied or cut. Every graph has one.",
                    ));
                };
                let what = nodes_word(clip.len());
                *copied = Some(Copied::Nodes(clip));
                let mut done = if action == NodeAction::Cut {
                    let (removed, _) = self.delete_picked(graph, title);
                    Done::changed(
                        format!("Cut {}", nodes_word(removed)),
                        format!(
                            "Cut {what}. Ctrl+V pastes them here or in another one. Ctrl+Z puts them back."
                        ),
                    )
                } else {
                    Done::say(format!(
                        "Copied {what}. Ctrl+V pastes them here or in another one."
                    ))
                };
                done.clipboard_text = Some(format!("TerraForge: {what}"));
                done
            }
            NodeAction::Paste => match copied {
                None => {
                    Done::say("Nothing has been copied yet. Pick nodes and press Ctrl+C first.")
                }
                Some(Copied::Whole(_)) => return None,
                Some(Copied::Settings(kind)) => {
                    let kind = kind.clone();
                    self.paste_settings(graph, &kind, title)
                }
                Some(Copied::Nodes(clip)) => {
                    let tl = clip.top_left();
                    let ids = graph.paste(clip, [at[0] - tl[0], at[1] - tl[1]]);
                    let what = nodes_word(ids.len());
                    self.selected = ids.into_iter().collect();
                    Done::changed(
                        format!("Pasted {what}"),
                        format!("Pasted {what}. Ctrl+Z takes them out again."),
                    )
                }
            },
            NodeAction::Duplicate => {
                let Some(clip) = graph.copy(&self.selected) else {
                    return Some(Done::say(if self.selected.is_empty() {
                        "Pick the nodes to duplicate first."
                    } else {
                        "The output node cannot be duplicated. Every graph has one."
                    }));
                };
                let ids = graph.paste(&clip, [40.0, 40.0]);
                let what = nodes_word(ids.len());
                self.selected = ids.into_iter().collect();
                Done::changed(
                    format!("Duplicated {what}"),
                    format!("Duplicated {what}. Ctrl+Z takes the copies out again."),
                )
            }
            NodeAction::CopySettings => {
                let mut picked = self.selected.iter();
                match (picked.next(), picked.next()) {
                    (Some(id), None) => {
                        let node = graph.node(*id).expect("kept above");
                        let name = title(&node.kind);
                        *copied = Some(Copied::Settings(node.kind.clone()));
                        Done {
                            clipboard_text: Some(format!("TerraForge: {name} settings")),
                            ..Done::say(format!(
                                "Copied the settings of {name}. Pick another {name} node and press Ctrl+Shift+V."
                            ))
                        }
                    }
                    (None, _) => Done::say("Pick a node to copy its settings first."),
                    (Some(_), Some(_)) => Done::say("Pick only one node to copy its settings."),
                }
            }
            NodeAction::PasteSettings => match copied {
                Some(Copied::Settings(kind)) => {
                    let kind = kind.clone();
                    self.paste_settings(graph, &kind, title)
                }
                Some(Copied::Nodes(clip)) if clip.len() == 1 => {
                    let kind = clip.nodes[0].kind.clone();
                    self.paste_settings(graph, &kind, title)
                }
                _ => Done::say("Copy one node's settings first: pick it and press Ctrl+Shift+C."),
            },
            NodeAction::PickAll => {
                self.selected = graph.nodes().iter().map(|n| n.id).collect();
                Done::say(format!("Picked {}.", nodes_word(self.selected.len())))
            }
            NodeAction::Delete => {
                if self.selected.is_empty() {
                    return Some(Done::say("Pick the nodes to delete first."));
                }
                let (removed, kept) = self.delete_picked(graph, title);
                let mut done = Done::default();
                if removed > 0 {
                    done.label = Some(format!("Removed {}", nodes_word(removed)));
                    done.message =
                        format!("Removed {}. Ctrl+Z puts them back.", nodes_word(removed));
                }
                if let Some(k) = kept.first() {
                    done.message = format!("{k} cannot be removed. Every graph needs one.");
                }
                done
            }
        };
        Some(done)
    }

    /// Give the picked nodes of the same sort as `kind` its settings.
    fn paste_settings<K>(
        &mut self,
        graph: &mut Graph<K>,
        kind: &K,
        title: &dyn Fn(&K) -> String,
    ) -> Done
    where
        K: NodeKind + Clone + PartialEq,
    {
        let name = title(kind);
        if self.selected.is_empty() {
            return Done::say(format!(
                "Pick the {name} nodes to give these settings, then paste."
            ));
        }
        let mut changed = 0;
        let mut other_sort = 0;
        for id in self.selected.clone() {
            let Some(node) = graph.node(id) else { continue };
            if !node.kind.takes_settings_of(kind) {
                other_sort += 1;
            } else if graph.paste_settings(id, kind) {
                changed += 1;
            }
        }
        let skipped = if other_sort > 0 {
            format!(" {} of another sort kept theirs.", nodes_word(other_sort))
        } else {
            String::new()
        };
        if changed == 0 {
            return Done::say(if other_sort > 0 {
                format!("Settings of {name} only fit {name} nodes.{skipped}")
            } else {
                format!("The picked nodes already have these {name} settings.")
            });
        }
        Done::changed(
            format!("Pasted {name} settings onto {}", nodes_word(changed)),
            format!(
                "Pasted {name} settings onto {}.{skipped}",
                nodes_word(changed)
            ),
        )
    }

    /// Remove the picked nodes that may be removed. Returns how many went
    /// and the names of those that stayed.
    fn delete_picked<K: NodeKind>(
        &mut self,
        graph: &mut Graph<K>,
        title: &dyn Fn(&K) -> String,
    ) -> (usize, Vec<String>) {
        let mut removed = 0;
        let mut kept = Vec::new();
        for id in self.selected.clone() {
            let name = graph.node(id).map(|n| title(&n.kind)).unwrap_or_default();
            if graph.remove(id).is_some() {
                removed += 1;
                self.selected.remove(&id);
            } else {
                kept.push(name);
            }
        }
        (removed, kept)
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
        if canvas.secondary_clicked()
            && let Some(p) = canvas.interact_pointer_pos()
        {
            let g = (p - rect.min - self.pan) / self.zoom;
            self.menu_at = [g.x, g.y];
            self.menu_screen = p;
        }
        let at = self.menu_at;
        let (offers_add, screen) = (self.offers_add, self.menu_screen);
        canvas.context_menu(|ui| {
            if offers_add {
                if ui
                    .button("Add a box here...")
                    .note("Add a box here\nOpens a search of every box, to add one where you right-clicked. Key: Space over the canvas.")
                    .clicked()
                {
                    events.push(GraphEvent::AddHere { at, screen });
                    ui.close();
                }
                ui.separator();
            }
            node_menu(ui, false, at, &mut events);
        });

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
                .note(format!("{title}\n{help}\nDrag the title to move it."));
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
            // Right-click: pick the node if it is not picked, then the menu.
            if (body.secondary_clicked() || header.secondary_clicked()) && !selected {
                self.selected.clear();
                self.selected.insert(id);
            }
            if (body.secondary_clicked() || header.secondary_clicked())
                && let Some(p) = pointer
            {
                let g = (p - origin) / zoom;
                self.menu_at = [g.x, g.y];
            }
            let at = self.menu_at;
            body.context_menu(|ui| node_menu(ui, true, at, &mut events));
            header.context_menu(|ui| node_menu(ui, true, at, &mut events));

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
            // The badge takes the room the title leaves, shortened with "…"
            // so the two never run into each other ("Find by name" beside
            // "Things and turning").
            let title_width = painter
                .layout_no_wrap(title.clone(), font.clone(), text_colour)
                .size()
                .x;
            let room = header_rect.width() - title_width - 24.0 * zoom;
            if let Some(badge) = look
                .badge(id, &node.kind)
                .and_then(|b| fit_text(&painter, b, &small, room))
            {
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
                let hit = Rect::from_center_size(p, Vec2::splat(pin_hit_size(zoom)));
                let resp = ui
                    .interact(hit, ui.scope_id().with(("in", id, i)), Sense::drag())
                    .note(format!(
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
                let hit = Rect::from_center_size(p, Vec2::splat(pin_hit_size(zoom)));
                let resp = ui
                    .interact(hit, ui.scope_id().with(("out", id, i)), Sense::drag())
                    .note(format!(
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
            } else if self.offers_add
                && let Some(p) = pointer
                && rect.contains(p)
                && !graph.nodes().iter().any(|n| {
                    let size = node_size(&n.kind);
                    Rect::from_min_size(to_screen(n.pos), vec2(size[0], size[1]) * zoom).contains(p)
                })
            {
                let g = (p - rect.min - self.pan) / self.zoom;
                events.push(GraphEvent::DroppedLink {
                    from: drag.from,
                    at: [g.x, g.y],
                    screen: p,
                });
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
                    "{k} cannot be removed. Every graph needs one."
                )));
            }
        }

        let _ = weak_text;
        events
    }
}

/// The right-click menu of a node (`on_node`) or of empty graph space.
fn node_menu(ui: &mut egui::Ui, on_node: bool, at: [f32; 2], events: &mut Vec<GraphEvent>) {
    let list: &[NodeAction] = if on_node {
        &[
            NodeAction::Copy,
            NodeAction::Cut,
            NodeAction::Paste,
            NodeAction::Duplicate,
            NodeAction::CopySettings,
            NodeAction::PasteSettings,
            NodeAction::Delete,
        ]
    } else {
        &[NodeAction::Paste, NodeAction::PickAll]
    };
    for &action in list {
        let (words, help) = action.words();
        if ui.button(words).note(help).clicked() {
            events.push(GraphEvent::Action { action, at });
            ui.close();
        }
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

/// `text` if it fits in `room` points, or its start with "…" that fits;
/// None when not even a few letters fit.
fn fit_text(
    painter: &egui::Painter,
    text: String,
    font: &egui::FontId,
    room: f32,
) -> Option<String> {
    let width = |t: &str| {
        painter
            .layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::WHITE)
            .size()
            .x
    };
    if width(&text) <= room {
        return Some(text);
    }
    let chars: Vec<char> = text.chars().collect();
    (3..chars.len()).rev().find_map(|n| {
        let short: String = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
        (width(&short) <= room).then_some(short)
    })
}
