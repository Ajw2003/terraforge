//! Adding boxes where you work on the canvas, as in Unreal's Blueprint
//! editor and Unity's graph editors: right-click empty space (or press
//! Space) for a search of every box, let a link go over empty space for the
//! boxes that can take it, or drop a field from the Logic list for Get or
//! Set. Also the Things to fix strip under the canvas.

use eframe::egui::{self, Pos2, RichText};
use tf_graph::{InPin, OutPin};
use tf_logic::{LogicNode, Op, PinKind, search};

use super::FieldDrag;
use super::box_list::box_note;
use crate::app::EditorApp;
use crate::help::Note;

/// The Add a box search open on the canvas.
#[derive(Clone, Debug)]
pub struct Adder {
    /// Where it shows, on screen.
    pub screen: Pos2,
    /// Where the box goes, in graph units.
    pub at: [f32; 2],
    /// A link let go here: the new box takes it.
    pub from: Option<OutPin>,
    /// A field dropped here: offer Get and Set.
    pub field: Option<FieldDrag>,
    pub search: String,
    /// True until the search box has had the keyboard once.
    pub fresh: bool,
    /// Frames it has been open. The click that opened it (on the
    /// right-click menu's item) is still in the input on its first frame,
    /// and must not count as a click elsewhere that closes it.
    pub age: u32,
}

impl Adder {
    pub fn new(screen: Pos2, at: [f32; 2]) -> Self {
        Self {
            screen,
            at,
            from: None,
            field: None,
            search: String::new(),
            fresh: true,
            age: 0,
        }
    }
}

/// Whether a value of kind `out` can go into an input of kind `input`.
fn fits(out: PinKind, input: PinKind) -> bool {
    if out == PinKind::Flow || input == PinKind::Flow {
        return out == input;
    }
    matches!(input, PinKind::Same | PinKind::Item) || out == PinKind::Same || out.fits(input)
}

/// The first input of `node` that takes `out`.
fn first_fit(node: &LogicNode, out: PinKind) -> Option<usize> {
    node.inputs().iter().position(|p| fits(out, p.kind))
}

impl EditorApp {
    /// The kind of value the output `from` gives.
    fn out_kind(&self, from: OutPin) -> Option<PinKind> {
        let b = self.logic.current()?;
        let n = b.graph.node(from.node)?;
        let k = n.kind.output(from.pin)?.kind;
        Some(if k == PinKind::Same {
            tf_logic::Typing::of(b).box_kind(from.node)
        } else {
            k
        })
    }

    /// Draw the Add a box search, if one is open.
    pub(super) fn logic_adder(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.logic.adder.clone() else {
            return;
        };
        let out = a.from.and_then(|f| self.out_kind(f));
        let mut chosen: Option<Op> = None;
        let mut close = false;
        let r = egui::Area::new(egui::Id::unique("logic_adder"))
            .order(egui::Order::Foreground)
            .fixed_pos(a.screen)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(260.0);
                    if let Some(f) = &a.field {
                        ui.label(RichText::new(&f.name).monospace().strong());
                        if ui
                            .button(format!("Get {}", f.name))
                            .note(format!("Get {0}\nAdds a Variable box that reads {0}.", f.name))
                            .clicked()
                        {
                            chosen = Some(Op::GetVariable);
                        }
                        if ui
                            .add_enabled(f.can_set, egui::Button::new(format!("Set {}", f.name)))
                            .note(format!("Set {0}\nAdds a Set variable box for {0}.", f.name))
                            .disabled_note(format!("{} is a constant, so it can't be set.", f.name))
                            .clicked()
                        {
                            chosen = Some(Op::SetVariable);
                        }
                        return;
                    }
                    ui.label(RichText::new(if out.is_some() {
                        "Add a box that takes this link"
                    } else {
                        "Add a box here"
                    })
                    .strong());
                    let s = ui
                        .add(
                            egui::TextEdit::singleline(&mut a.search)
                                .hint_text("Search boxes, C# words and uses")
                                .desired_width(f32::INFINITY),
                        )
                        .note("Search boxes\nEvery word you type must match. Enter adds the first box, Esc closes this.");
                    if a.fresh {
                        s.request_focus();
                        a.fresh = false;
                    }
                    let typed = a.search.trim().to_owned();
                    let groups: Vec<(tf_logic::Group, Vec<Op>)> = if typed.is_empty() {
                        tf_logic::Group::ALL
                            .iter()
                            .map(|g| {
                                (
                                    *g,
                                    Op::ALL.iter().copied().filter(|o| o.word().group == *g).collect(),
                                )
                            })
                            .collect()
                    } else {
                        search::found(&typed)
                    };
                    let groups: Vec<(tf_logic::Group, Vec<Op>)> = groups
                        .into_iter()
                        .map(|(g, ops)| {
                            let ops = ops
                                .into_iter()
                                .filter(|op| out.is_none_or(|k| first_fit(&LogicNode::new(*op), k).is_some()))
                                .collect::<Vec<_>>();
                            (g, ops)
                        })
                        .filter(|(_, ops)| !ops.is_empty())
                        .collect();
                    if s.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        chosen = groups.first().and_then(|(_, ops)| ops.first().copied());
                    }
                    if groups.is_empty() {
                        ui.label(RichText::new("No box matches. Try fewer words.").weak());
                    }
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (g, ops) in &groups {
                            ui.label(RichText::new(g.word()).weak());
                            for op in ops {
                                if ui
                                    .add(egui::Button::new(op.word().title).min_size(egui::vec2(ui.available_width(), 22.0)))
                                    .note(box_note(*op))
                                    .clicked()
                                {
                                    chosen = Some(*op);
                                }
                            }
                        }
                    });
                });
            });
        let clicked_outside = a.age > 0 && r.response.clicked_elsewhere();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || clicked_outside {
            close = true;
        }
        a.age = a.age.saturating_add(1);
        if let Some(op) = chosen {
            self.logic.adder = None;
            self.logic.next_at = Some(a.at);
            match &a.field {
                Some(f) => self.add_named_box(op, &f.name.clone()),
                None => self.add_box(op),
            }
            if let (Some(from), Some(k)) = (a.from, out) {
                self.link_new_box(from, k);
            }
            return;
        }
        self.logic.adder = if close { None } else { Some(a) };
    }

    /// Link `from` into the box just added (the picked one).
    fn link_new_box(&mut self, from: OutPin, out: PinKind) {
        let Some(&id) = self.logic.view.selected.iter().next() else {
            return;
        };
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        let Some(pin) = b.graph.node(id).and_then(|n| first_fit(&n.kind, out)) else {
            return;
        };
        if b.graph.connect(from, InPin { node: id, pin }).is_ok() {
            b.sync_boxes();
            self.logic.label("Added and linked a box");
        }
    }

    /// The strip under the canvas: what to fix in these rules, with Show me.
    /// It sits here, not in the Inspector, so the fields there never move
    /// when a problem comes or goes (Unreal and Unity list problems in a
    /// panel of their own too).
    pub(super) fn logic_problems(&mut self, ui: &mut egui::Ui) {
        let targets = self.link_targets();
        let issues: Vec<tf_logic::Issue> = self
            .logic
            .current()
            .map(|b| {
                let mut all = tf_logic::check(b);
                all.extend(tf_logic::scene_issues(&self.logic.behaviours, b));
                all.extend(tf_logic::links::issues(b, &targets));
                all.extend(tf_logic::input::control_issues(b, &self.logic.controls));
                all
            })
            .unwrap_or_default();
        ui.horizontal_centered(|ui| {
            if issues.is_empty() {
                ui.label(RichText::new("Nothing to fix.").weak())
                    .note("Things to fix\nProblems in these rules show here, with Show me to go to the box.");
                return;
            }
            let warn = ui.visuals().warn_fg_color;
            let n = issues.len();
            ui.label(RichText::new(format!("Things to fix: {n}")).strong().color(warn));
            let first = &issues[0];
            ui.add(egui::Label::new(&first.message).truncate());
            if let Some(node) = first.node
                && ui
                    .small_button("Show me")
                    .note("Picks the box and moves the canvas to it.")
                    .clicked()
            {
                self.show_logic_box(node);
            }
            if n > 1 {
                ui.menu_button(format!("All {n}"), |ui| {
                    for i in &issues {
                        ui.horizontal(|ui| {
                            ui.label(&i.message);
                            if let Some(node) = i.node
                                && ui.small_button("Show me").clicked()
                            {
                                self.show_logic_box(node);
                                ui.close();
                            }
                        });
                    }
                })
                .response
                .note("Every thing to fix in these rules.");
            }
        });
    }

    fn show_logic_box(&mut self, node: tf_graph::NodeId) {
        self.logic.view.selected = [node].into();
        self.logic.locked = None;
        let at = self
            .logic
            .current()
            .and_then(|b| b.graph.node(node))
            .map(|n| (n.pos, crate::graph_view::node_size(&n.kind)));
        if let Some((pos, size)) = at {
            self.logic.view.show_area(pos, size);
        }
    }
}
