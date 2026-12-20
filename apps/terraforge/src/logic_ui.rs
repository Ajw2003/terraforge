//! Logic mode: game rules as Logic graphs. Pick what the rules are on (the
//! scene, a Library object or a model), open one of its behaviours, add
//! boxes from the list on the left and link them on the canvas. The
//! Inspector changes the picked box and shows the same rules as C#.
//! The rules run in Play mode (play.rs). docs/LOGIC.md.

use eframe::egui::{self, Color32, RichText};
use tf_graph::NodeId;
use tf_logic::{Behaviour, Behaviours, LogicNode, Op, PinKind, SCENE, ThingRef, Typing, Value};

use crate::app::EditorApp;
use crate::graph_view::{Copied, GraphEvent, GraphLook, GraphView, NodeAction, PinLook};
use crate::guide::spot;
use crate::guide::{Spot, Spotted};
use crate::help::Note;
use crate::ui_kit::{self, Kind};

mod box_list;
mod fields;
/// The Set variable button in Add a box, for a guide's outline.
const SET_VARIABLE_SPOT: Spot = Spot::Named("logic.add.set_variable");
/// The Set variable box that a walk asks you to link.
const LINK_SPOT: Spot = Spot::Named("logic.link");

#[derive(Default)]
pub struct LogicState {
    /// Every behaviour in the scene. Saved, and undoable.
    pub behaviours: Behaviours,
    /// What History last recorded, to tell when something changed.
    pub committed: Behaviours,
    pub edit_label: Option<String>,
    /// What the rules being edited are on: [`SCENE`] or a Library or model key.
    pub owner: Option<String>,
    /// Which of the owner's behaviours is open.
    pub open: usize,
    pub view: GraphView,
    pub copied: Option<Copied<LogicNode, ()>>,
    /// What is typed in the Add a box list's search box.
    pub search: String,
}

impl LogicState {
    pub fn label(&mut self, label: impl Into<String>) {
        self.edit_label = Some(label.into());
    }

    /// The behaviour open on the canvas.
    pub fn current(&self) -> Option<&Behaviour> {
        let owner = self.owner.as_ref()?;
        self.behaviours.get(owner)?.get(self.open)
    }

    pub fn current_mut(&mut self) -> Option<&mut Behaviour> {
        let owner = self.owner.as_ref()?;
        self.behaviours.get_mut(owner)?.get_mut(self.open)
    }

    /// After undo or opening a scene: keep what is open where it still exists.
    pub fn after_undo(&mut self) {
        self.committed = self.behaviours.clone();
        if self.current().is_none() {
            self.open = 0;
        }
        let keep: std::collections::BTreeSet<NodeId> = match self.current() {
            Some(b) => self
                .view
                .selected
                .iter()
                .copied()
                .filter(|id| b.graph.node(*id).is_some())
                .collect(),
            None => Default::default(),
        };
        self.view.selected = keep;
    }

    /// Mend everything after loading a scene file.
    pub fn after_load(&mut self) {
        for list in self.behaviours.values_mut() {
            for b in list {
                b.repair();
            }
        }
        self.behaviours.retain(|_, l| !l.is_empty());
        self.committed = self.behaviours.clone();
        self.owner = None;
        self.open = 0;
        self.view = GraphView::default();
    }
}

/// How a kind of pin looks: a colour, and always its name and kind in words too.
pub fn pin_colour(ui: &egui::Ui, kind: PinKind) -> Color32 {
    match kind {
        PinKind::Flow => ui.visuals().text_color(),
        PinKind::Number => Color32::from_rgb(80, 145, 230),
        PinKind::YesNo => Color32::from_rgb(225, 125, 55),
        PinKind::Text => Color32::from_rgb(195, 95, 185),
        PinKind::Position => Color32::from_rgb(70, 175, 110),
        PinKind::Thing => Color32::from_rgb(200, 170, 50),
        PinKind::Int => Color32::from_rgb(70, 200, 205),
        PinKind::Double => Color32::from_rgb(120, 110, 230),
        PinKind::Char => Color32::from_rgb(230, 150, 205),
        PinKind::Vector2 => Color32::from_rgb(130, 200, 90),
        PinKind::Color => Color32::from_rgb(235, 95, 95),
        // A list's pins wear its items' colour.
        PinKind::List(e) | PinKind::Array(e) => pin_colour(ui, e.kind()),
        PinKind::Same | PinKind::Item => ui.visuals().weak_text_color(),
    }
}

struct Look {
    colours: std::collections::BTreeMap<PinKind, Color32>,
    /// Types and scope of the open graph, for the pins' types.
    typing: Typing,
}

impl Look {
    fn new(ui: &egui::Ui, b: &Behaviour) -> Self {
        Self {
            colours: [PinKind::Flow, PinKind::Same]
                .into_iter()
                .chain(PinKind::VALUES)
                .chain(PinKind::collections())
                .map(|k| (k, pin_colour(ui, k)))
                .collect(),
            typing: Typing::of(b),
        }
    }

    fn colour(&self, k: PinKind) -> Color32 {
        self.colours.get(&k).copied().unwrap_or(Color32::GRAY)
    }

    fn pin(&self, p: Option<&tf_logic::Pin>, resolved: PinKind, flow_help: &str) -> PinLook {
        match p {
            Some(p) => {
                let kind = match p.kind {
                    PinKind::Same => resolved,
                    PinKind::Item => tf_logic::types::item_of(resolved),
                    k => k,
                };
                PinLook {
                    name: p.name.into(),
                    help: if kind == PinKind::Flow {
                        flow_help.into()
                    } else {
                        format!("{}: {}", kind.csharp(), kind.plain())
                    },
                    kind_word: kind.word().into(),
                    colour: self.colour(kind),
                }
            }
            None => PinLook {
                name: String::new(),
                help: String::new(),
                kind_word: String::new(),
                colour: Color32::GRAY,
            },
        }
    }
}

impl GraphLook<LogicNode> for Look {
    fn title(&self, _id: NodeId, kind: &LogicNode) -> String {
        kind.title()
    }

    fn help(&self, _id: NodeId, kind: &LogicNode) -> String {
        box_list::box_help(kind.op)
    }

    fn input(&self, id: NodeId, kind: &LogicNode, pin: usize) -> PinLook {
        self.pin(
            kind.op.word().inputs.get(pin),
            self.typing.box_kind(id),
            "Link a Then here: this box runs when the chain gets to it.",
        )
    }

    fn output(&self, id: NodeId, kind: &LogicNode, pin: usize) -> PinLook {
        self.pin(
            kind.op.word().outputs.get(pin),
            self.typing.box_kind(id),
            "Link this to the Go of the box that runs next.",
        )
    }

    fn preview(&self, _id: NodeId) -> Option<egui::TextureId> {
        None
    }

    fn badge(&self, _id: NodeId, kind: &LogicNode) -> Option<String> {
        Some(kind.op.word().group.word().into())
    }
}

/// One thing that can have rules, for the picker.
pub struct Owner {
    pub key: String,
    pub name: String,
}

impl EditorApp {
    /// What can have rules: the scene, every Library object placed in it,
    /// every model, and anything that still has rules from before.
    pub fn logic_owners(&self) -> Vec<Owner> {
        let mut out = vec![Owner {
            key: SCENE.into(),
            name: "The whole scene".into(),
        }];
        let mut seen = std::collections::BTreeSet::new();
        for i in self.scatter.placements.iter() {
            if let Some(a) = self.scatter.library.get(tf_assets::AssetId(i.object))
                && seen.insert(a.key.clone())
            {
                out.push(Owner {
                    key: a.key.clone(),
                    name: format!("Every {}", a.name),
                });
            }
        }
        for m in &self.models.doc.list.models {
            let key = crate::physics_ui::model_key(m.id);
            if seen.insert(key.clone()) {
                out.push(Owner {
                    key,
                    name: format!("Model: {}", m.name),
                });
            }
        }
        for key in self.logic.behaviours.keys() {
            if key != SCENE && !seen.contains(key) {
                out.push(Owner {
                    key: key.clone(),
                    name: format!("{key} (not in the scene now)"),
                });
            }
        }
        out
    }

    fn owner_name(&self, key: &str) -> String {
        self.logic_owners()
            .into_iter()
            .find(|o| o.key == key)
            .map_or_else(|| key.to_owned(), |o| o.name)
    }

    /// The Library region in Logic mode: what has rules, its behaviours,
    /// and the boxes to add.
    pub fn logic_library(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui_kit::heading(ui, Kind::Parts, "Game rules on");
            let owners = self.logic_owners();
            let current = self.logic.owner.clone().unwrap_or_else(|| SCENE.into());
            let shown = owners
                .iter()
                .find(|o| o.key == current)
                .map_or_else(|| current.clone(), |o| o.name.clone());
            egui::ComboBox::from_id_salt("logic_owner")
                .width(ui.available_width())
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for o in &owners {
                        let count = self.logic.behaviours.get(&o.key).map_or(0, Vec::len);
                        let text = if count > 0 {
                            format!("{} ({count})", o.name)
                        } else {
                            o.name.clone()
                        };
                        if ui.selectable_label(o.key == current, text).clicked() {
                            self.logic.owner = Some(o.key.clone());
                            self.logic.open = 0;
                            self.logic.view = GraphView::default();
                        }
                    }
                })
                .response
                .note("Rules on a Library object run on every copy of it. Rules on the whole scene run once.");
            if self.logic.owner.is_none() {
                self.logic.owner = Some(current.clone());
            }
            ui.add_space(4.0);
            let list: Vec<String> = self
                .logic
                .behaviours
                .get(&current)
                .map(|l| {
                    l.iter()
                        .map(|b| {
                            if b.script.is_some() {
                                format!("{} (C#)", b.name)
                            } else {
                                b.name.clone()
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            if list.is_empty() {
                ui.label(RichText::new("No behaviours here yet.").weak());
            }
            for (i, name) in list.iter().enumerate() {
                let row = egui::Button::selectable(self.logic.open == i, name)
                    .min_size(egui::vec2(ui.available_width(), 26.0));
                if ui.add(row).note("Opens these rules on the canvas.").clicked() {
                    self.logic.open = i;
                    self.logic.view = GraphView::default();
                }
            }
            ui.horizontal(|ui| {
                if ui
                    .button("Add a behaviour")
                    .note("Adds a new set of rules here, starting with When play starts.")
                    .spot(Spot::Named("logic.add_behaviour"))
                    .clicked()
                {
                    self.add_behaviour(&current);
                }
                if ui
                    .button("Add a C# script")
                    .note("Adds rules written in C# instead of boxes. Running them needs the free .NET 10 SDK.")
                    .clicked()
                {
                    self.add_script(&current);
                }
                if !list.is_empty()
                    && ui
                        .button("Delete")
                        .note("Removes the open behaviour. You can undo this.")
                        .clicked()
                {
                    self.delete_behaviour(&current);
                }
            });
            if self.logic.current().is_some_and(|b| b.script.is_none()) {
                ui.separator();
                self.logic_box_list(ui);
            }
        });
    }

    pub fn add_behaviour(&mut self, owner: &str) {
        let list = self.logic.behaviours.entry(owner.to_owned()).or_default();
        let name = format!("Rules {}", list.len() + 1);
        let mut b = Behaviour::new(name.clone());
        b.graph.add(LogicNode::new(Op::PlayStarts), [40.0, 40.0]);
        list.push(b);
        self.logic.owner = Some(owner.to_owned());
        self.logic.open = list.len() - 1;
        self.logic.view = GraphView::default();
        self.logic.label(format!("Added {name}"));
        self.message =
            format!("Added {name}. Add boxes from the list on the left. You can undo this.");
    }

    fn delete_behaviour(&mut self, owner: &str) {
        let open = self.logic.open;
        if let Some(list) = self.logic.behaviours.get_mut(owner)
            && open < list.len()
        {
            let b = list.remove(open);
            if list.is_empty() {
                self.logic.behaviours.remove(owner);
            }
            self.logic.open = open.saturating_sub(1);
            self.logic.label(format!("Deleted {}", b.name));
            self.message = format!("Deleted {}. Ctrl+Z brings it back.", b.name);
        }
    }

    pub fn add_box(&mut self, op: Op) {
        let at = self.logic.view.paste_spot(None);
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        let id = b.graph.add(LogicNode::new(op), at);
        let added = b.declare_missing();
        self.logic.view.selected = [id].into();
        self.logic.label(format!("Added {}", op.word().title));
        if let Some(name) = added.first() {
            self.message = format!(
                "Added {} and the field {name} (public float) it uses. Change the field under Fields in the Inspector.",
                op.word().title
            );
        }
    }

    /// The canvas in the middle in Logic mode.
    pub fn logic_canvas(&mut self, ui: &mut egui::Ui) {
        if self.logic.current().is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(
                        "Pick what the rules are on, on the left, then press Add a behaviour.",
                    )
                    .weak(),
                );
            });
            return;
        }
        if self.logic.current().is_some_and(|b| b.script.is_some()) {
            self.script_editor(ui);
            return;
        }
        let Some(look) = self.logic.current().map(|b| Look::new(ui, b)) else {
            return;
        };
        let l = &mut self.logic;
        let Some(owner) = l.owner.clone() else { return };
        let Some(b) = l.behaviours.get_mut(&owner).and_then(|v| v.get_mut(l.open)) else {
            return;
        };
        let events = l.view.show(ui, &mut b.graph, &look);
        // A walk pointing at the link to make: the Set variable box it names.
        if spot::wants(ui.ctx(), LINK_SPOT) {
            let name = self
                .guide
                .as_ref()
                .and_then(|g| g.words.iter().find(|(k, _)| k == "name"))
                .map(|(_, v)| v.trim().to_lowercase())
                .unwrap_or_default();
            let unlinked = b.graph.nodes().iter().find(|n| {
                n.kind.op == Op::SetVariable
                    && n.kind.name.trim().to_lowercase() == name
                    && b.graph
                        .source(tf_graph::InPin { node: n.id, pin: 0 })
                        .is_none()
            });
            if let Some(n) = unlinked {
                let size = crate::graph_view::node_size(&n.kind);
                if spot::take_scroll(ui.ctx()) {
                    l.view.show_area(n.pos, size);
                }
                spot::found(ui.ctx(), LINK_SPOT, l.view.screen_rect(n.pos, size));
            }
        }
        let mut actions = Vec::new();
        for e in events {
            match e {
                GraphEvent::Changed(label) => l.edit_label = Some(label),
                GraphEvent::Message(text) => self.message = text,
                GraphEvent::Action { action, at } => actions.push((action, at)),
            }
        }
        for (action, at) in actions {
            self.logic_node_action(ui.ctx(), action, Some(at));
        }
        if ui.input(|i| i.key_pressed(egui::Key::F)) && !ui.ctx().egui_wants_keyboard_input() {
            self.logic.view.fit_next_frame();
        }
    }

    pub fn logic_node_action(
        &mut self,
        ctx: &egui::Context,
        action: NodeAction,
        at: Option<[f32; 2]>,
    ) {
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let l = &mut self.logic;
        let at = at.unwrap_or_else(|| l.view.paste_spot(pointer));
        let Some(owner) = l.owner.clone() else { return };
        let Some(b) = l.behaviours.get_mut(&owner).and_then(|v| v.get_mut(l.open)) else {
            return;
        };
        let title = |k: &LogicNode| k.title();
        if let Some(done) = l.view.act(&mut b.graph, &mut l.copied, action, at, &title) {
            if let Some(label) = done.label {
                l.edit_label = Some(label);
            }
            if let Some(text) = done.clipboard_text {
                ctx.copy_text(text);
            }
            if !done.message.is_empty() {
                self.message = done.message;
            }
        }
    }

    /// Logic mode keys: copy, cut, paste, duplicate and delete boxes.
    pub fn logic_shortcuts(&mut self, ctx: &egui::Context) {
        let script = self.logic.current().is_some_and(|b| b.script.is_some());
        if script || ctx.egui_wants_keyboard_input() {
            return;
        }
        for action in ctx.input_mut(NodeAction::from_keys) {
            self.logic_node_action(ctx, action, None);
        }
    }

    /// The Inspector in Logic mode: the behaviour's name and things to fix,
    /// the picked box's settings, and the rules as C#.
    pub fn logic_inspector(&mut self, ui: &mut egui::Ui) {
        let Some(owner) = self.logic.owner.clone() else {
            ui.label(RichText::new("Pick what the rules are on, in the list on the left.").weak());
            return;
        };
        if self.logic.current().is_none() {
            ui.label(RichText::new("Add a behaviour to start making rules.").weak());
            return;
        }
        let owner_name = self.owner_name(&owner);
        ui_kit::heading(ui, Kind::Parts, "Behaviour");
        ui.label(RichText::new(owner_name).weak());
        let mut name = self
            .logic
            .current()
            .map(|b| b.name.clone())
            .unwrap_or_default();
        if ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY))
            .note("The behaviour's name. Show as C# uses it for the class name.")
            .changed()
            && let Some(b) = self.logic.current_mut()
        {
            b.name = name;
            self.logic.label("Renamed a behaviour");
        }
        if self.logic.current().is_some_and(|b| b.script.is_some()) {
            self.script_inspector(ui);
            return;
        }

        let issues = self
            .logic
            .current()
            .map(tf_logic::check)
            .unwrap_or_default();
        if !issues.is_empty() {
            ui.add_space(6.0);
            ui_kit::heading(ui, Kind::Look, &format!("Things to fix: {}", issues.len()));
            for i in issues.iter().take(6) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&i.message);
                    if let Some(node) = i.node
                        && ui
                            .small_button("Show me")
                            .note("Picks the box and moves the canvas to it.")
                            .clicked()
                    {
                        self.logic.view.selected = [node].into();
                        let at = self
                            .logic
                            .current()
                            .and_then(|b| b.graph.node(node))
                            .map(|n| (n.pos, crate::graph_view::node_size(&n.kind)));
                        if let Some((pos, size)) = at {
                            self.logic.view.show_area(pos, size);
                        }
                    }
                });
            }
        }

        ui.add_space(6.0);
        self.logic_fields(ui);

        ui.add_space(6.0);
        let picked: Vec<NodeId> = self.logic.view.selected.iter().copied().collect();
        match picked.as_slice() {
            [id] => self.logic_box_settings(ui, *id),
            [] => {
                ui.label(RichText::new("Click a box on the canvas to change it.").weak());
            }
            many => {
                ui.label(format!("{} boxes picked. Delete removes them.", many.len()));
            }
        }

        ui.add_space(6.0);
        egui::CollapsingHeader::new("Show as C#")
            .id_salt("logic_csharp")
            .show(ui, |ui| {
                ui.label(
                    RichText::new("The same rules written in C#, with the same words. Lines from the picked box are bold.")
                        .weak(),
                );
                let Some(b) = self.logic.current() else { return };
                let lines = tf_logic::csharp::lines(b);
                let text = tf_logic::csharp::text(b);
                if ui
                    .button("Copy the C#")
                    .note("Puts the C# on the clipboard, to paste into a script.")
                    .clicked()
                {
                    ui.ctx().copy_text(text);
                    self.message = "Copied the rules as C#.".into();
                }
                if ui
                    .button("Turn into a C# script")
                    .note("Replaces these boxes with the same rules in C#, to carry on in code. You can undo this.")
                    .clicked()
                {
                    self.graph_to_script();
                    return;
                }
                let picked = self.logic.view.selected.clone();
                egui::ScrollArea::both()
                    .id_salt("logic_csharp_lines")
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for l in lines {
                            let mut t = RichText::new(l.text).monospace();
                            if l.node.is_some_and(|n| picked.contains(&n)) {
                                t = t.strong().color(ui.visuals().selection.bg_fill);
                            }
                            ui.label(t);
                        }
                    });
            });
    }

    fn logic_box_settings(&mut self, ui: &mut egui::Ui, id: NodeId) {
        let Some(b) = self.logic.current() else {
            return;
        };
        let Some(node) = b.graph.node(id) else { return };
        let typing = Typing::of(b);
        let mut k = node.kind.clone();
        let linked: Vec<bool> = (0..k.values.len())
            .map(|p| {
                b.graph
                    .source(tf_graph::InPin { node: id, pin: p })
                    .is_some()
            })
            .collect();
        let w = k.op.word();
        ui_kit::heading(ui, Kind::Shape, w.title);
        ui.label(RichText::new(w.help).weak());
        ui.label(RichText::new(format!("Where to use it: {}", k.op.use_when())).weak());
        let mut changed = false;
        let mut renamed_variable = false;
        if let Some(what) = w.named {
            ui.horizontal(|ui| {
                ui.label(what);
                let r = ui.text_edit_singleline(&mut k.name);
                let r = if k.op == Op::SetVariable {
                    r.spot(Spot::Named("logic.box_name"))
                } else {
                    r
                };
                let r = r.note(match what {
                    "Key" => "The key's letter or name, such as E, Space or Up.",
                    "Message" => "Send message and When a message arrives with the same name go together.",
                    "Timer" => "Start timer and When a timer ends with the same name go together.",
                    "Variable" if k.op == Op::LocalVariable => {
                        "The local variable's C# name, used by the boxes after this one in its block. C# style is camelCase, like distanceToPlayer."
                    }
                    "Variable" => {
                        "The field or local variable this box uses. A name nothing has yet becomes a public float field."
                    }
                    _ => "Boxes with the same name go together.",
                });
                if r.changed() {
                    changed = true;
                    renamed_variable = k.op.uses_variable();
                }
            });
        }
        if k.op == Op::LocalVariable {
            ui.horizontal(|ui| {
                ui.label("Type");
                let mut t = k.ty.unwrap_or(PinKind::Number);
                if fields::type_picker(ui, ("logic_local_type", id), &mut t) {
                    k.ty = Some(t);
                    changed = true;
                }
            });
        }
        if k.op.follows_links() {
            let now = typing.box_kind(id);
            ui.horizontal(|ui| {
                ui.label("Works in");
                let text = match k.ty {
                    None => format!("{} (follows its links)", now.csharp()),
                    Some(t) => t.csharp().to_owned(),
                };
                egui::ComboBox::from_id_salt(("logic_box_type", id))
                    .selected_text(RichText::new(text).monospace())
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(&mut k.ty, None, "Follows its links")
                            .note("Follows its links\nThe type comes from what is linked in, as in C#: int and int make int, int and float make float.")
                            .changed();
                        let lists = matches!(k.op.word().group, tf_logic::Group::Lists | tf_logic::Group::Arrays)
                            || k.op == Op::ForEach;
                        let choices: Vec<PinKind> = if lists {
                            PinKind::collections()
                                .filter(|t| match k.op {
                                    Op::NewList | Op::ListAdd | Op::ListInsert | Op::ListRemove
                                    | Op::ListRemoveAt | Op::ListClear | Op::ListCount
                                    | Op::ListContains | Op::ListIndexOf => matches!(t, PinKind::List(_)),
                                    Op::NewArray | Op::ArrayLength => matches!(t, PinKind::Array(_)),
                                    _ => true,
                                })
                                .collect()
                        } else {
                            PinKind::VALUES.to_vec()
                        };
                        for t in choices {
                            changed |= ui
                                .selectable_value(&mut k.ty, Some(t), RichText::new(t.csharp()).monospace())
                                .note(format!("{}\n{}", t.csharp(), t.plain()))
                                .changed();
                        }
                    })
                    .response
                    .note("Works in\nThe type this box works with, by its C# name. Usually it follows what is linked in.");
            });
        }
        if let Some(c) = &mut k.constant {
            changed |= value_editor(ui, "Value", c);
        }
        for (pin, p) in w.inputs.iter().enumerate() {
            if p.kind == PinKind::Flow {
                continue;
            }
            if linked.get(pin).copied().unwrap_or(false) {
                ui.label(RichText::new(format!("{}: linked", p.name)).weak());
                continue;
            }
            let want = typing.in_kind(&b.graph, id, pin);
            if let Some(Some(v)) = k.values.get_mut(pin) {
                // Shown and typed in the pin's type, as C# would write it.
                let mut shown = v.cast(want);
                if value_editor(ui, p.name, &mut shown) {
                    *v = shown;
                    changed = true;
                }
            }
        }
        if changed
            && let Some(b) = self.logic.current_mut()
            && let Some(n) = b.graph.node_mut(id)
        {
            n.kind = k;
            let title = n.kind.op.word().title;
            if renamed_variable {
                let added = b.declare_missing();
                if let Some(name) = added.first() {
                    self.message = format!(
                        "Added the field {name} (public float). Change it under Fields in the Inspector."
                    );
                }
            }
            self.logic.label(format!("Changed {title}"));
        }
    }

    /// Record finished edits in History. Runs every frame; waits while a
    /// button is held or a text box is typed in, so one drag is one step.
    pub fn commit_logic_edits(&mut self, ctx: &egui::Context) {
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        if !busy {
            self.flush_logic_edits();
        }
    }

    pub fn flush_logic_edits(&mut self) {
        let l = &mut self.logic;
        if l.behaviours == l.committed {
            return;
        }
        let label = l
            .edit_label
            .take()
            .unwrap_or_else(|| "Changed game rules".into());
        let before = std::mem::replace(&mut l.committed, l.behaviours.clone());
        self.history
            .push(label, crate::history::Snapshot::logic(before));
    }
}

/// An editor for one value. True when it changed.
/// The items of a list or an array, each in its own row. Edits make a
/// new list, so a list shared with something else is never changed here.
fn items_editor(
    ui: &mut egui::Ui,
    label: &str,
    old: Value,
    items: tf_logic::Items,
    v: &mut Value,
) -> bool {
    const SHOWN: usize = 50;
    let array = matches!(old, Value::Array(_));
    let mut list = items.to_vec();
    let mut changed = false;
    ui.label(format!("{label}: {}", items_word(array, list.len())));
    let mut remove = None;
    for (i, item) in list.iter_mut().enumerate().take(SHOWN) {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            changed |= value_editor(ui, &format!("[{i}]"), item);
            if !array
                && ui
                    .small_button("Remove")
                    .note("Remove\nTakes this item out of the starting list.")
                    .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if list.len() > SHOWN {
        ui.label(RichText::new(format!("and {} more", list.len() - SHOWN)).weak());
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if array {
            let mut len = list.len();
            ui.label("Length");
            if ui
                .add(egui::DragValue::new(&mut len).range(0..=SHOWN))
                .note("Length\nHow many slots the array has. It can't change while playing.")
                .changed()
            {
                let blank = Value::array(items.elem, 1)
                    .as_items()
                    .and_then(|b| b.get(0))
                    .unwrap_or(Value::Number(0.0));
                list.resize(len, blank);
                changed = true;
            }
        } else if list.len() < SHOWN
            && ui
                .small_button("Add item")
                .note("Add item\nPuts one more item on the end of the starting list.")
                .clicked()
        {
            list.push(
                Value::array(items.elem, 1)
                    .as_items()
                    .and_then(|b| b.get(0))
                    .unwrap_or(Value::Number(0.0)),
            );
            changed = true;
        }
    });
    if changed {
        let fresh = tf_logic::Items::new(items.elem, list);
        *v = if array {
            Value::Array(fresh)
        } else {
            Value::List(fresh)
        };
    }
    changed
}

fn items_word(array: bool, n: usize) -> String {
    match (array, n) {
        (false, 0) => "empty".into(),
        (false, 1) => "1 item".into(),
        (false, n) => format!("{n} items"),
        (true, 1) => "1 slot".into(),
        (true, n) => format!("{n} slots"),
    }
}

fn value_editor(ui: &mut egui::Ui, label: &str, v: &mut Value) -> bool {
    if let Some(items) = v.as_items() {
        return items_editor(ui, label, v.clone(), items.clone(), v);
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        match v {
            Value::Number(n) => {
                changed |= ui.add(egui::DragValue::new(n).speed(0.1)).changed();
                ui.label(RichText::new("float").monospace().weak());
            }
            Value::Int(n) => {
                changed |= ui.add(egui::DragValue::new(n).speed(0.2)).changed();
                ui.label(RichText::new("int").monospace().weak());
            }
            Value::Double(n) => {
                changed |= ui.add(egui::DragValue::new(n).speed(0.1)).changed();
                ui.label(RichText::new("double").monospace().weak());
            }
            Value::Char(c) => {
                let mut t = c.to_string();
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut t)
                            .desired_width(24.0)
                            .char_limit(1),
                    )
                    .changed()
                    && let Some(first) = t.chars().next()
                {
                    *c = first;
                    changed = true;
                }
                ui.label(RichText::new("char").monospace().weak());
            }
            Value::YesNo(b) => {
                changed |= ui.checkbox(b, if *b { "true" } else { "false" }).changed()
            }
            Value::Text(t) => changed |= ui.text_edit_singleline(t).changed(),
            Value::Position(p) => {
                for (axis, c) in ["X", "Y", "Z"].iter().zip(p.iter_mut()) {
                    ui.label(*axis);
                    changed |= ui.add(egui::DragValue::new(c).speed(0.1)).changed();
                }
            }
            Value::List(_) | Value::Array(_) => {}
            Value::Vector2(p) => {
                for (axis, c) in ["x", "y"].iter().zip(p.iter_mut()) {
                    ui.label(*axis);
                    changed |= ui.add(egui::DragValue::new(c).speed(0.1)).changed();
                }
            }
            Value::Color(c) => {
                changed |= ui
                    .color_edit_button_rgba_unmultiplied(c)
                    .note("Color\nClick to pick the colour and how solid it is (alpha).")
                    .changed();
                ui.label(
                    RichText::new(format!(
                        "{:.2}, {:.2}, {:.2}, {:.2}",
                        c[0], c[1], c[2], c[3]
                    ))
                    .monospace()
                    .weak(),
                );
            }
            Value::Thing(t) => {
                let word = |t: ThingRef| match t {
                    ThingRef::Me => "This thing",
                    ThingRef::Player => "The player",
                    _ => "Nobody",
                };
                egui::ComboBox::from_id_salt(("thing", label))
                    .selected_text(word(*t))
                    .show_ui(ui, |ui| {
                        for c in [ThingRef::Me, ThingRef::Player, ThingRef::Nobody] {
                            changed |= ui.selectable_value(t, c, word(c)).changed();
                        }
                    });
            }
        }
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::LayoutState;
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_graph::{InPin, OutPin};

    fn editor() -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_logic_ui_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        EditorApp::start(
            dir,
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        )
    }

    #[test]
    fn adding_rules_is_one_undoable_step() {
        let mut a = editor();
        a.add_behaviour(SCENE);
        a.add_box(Op::ShowText);
        a.flush_logic_edits();
        assert_eq!(a.logic.behaviours[SCENE][0].graph.nodes().len(), 2);
        a.undo();
        assert!(a.logic.behaviours.is_empty(), "{:?}", a.logic.behaviours);
        a.redo();
        assert_eq!(a.logic.behaviours[SCENE].len(), 1);
    }

    #[test]
    fn rules_run_in_play_and_leave_the_scene_as_it_was() {
        let mut a = editor();
        // A bush is walked through, so only its rules bring it into play.
        let bush = a.scatter.library.by_key("builtin:bush").unwrap().id.0;
        let id = a.scatter.placements.extend([tf_scatter::Instance {
            id: 0,
            object: bush,
            x: 20.0,
            z: 20.0,
            sink: 0.0,
            yaw: 0.0,
            follow_slope: 0.0,
            scale: 1.0,
        }])[0];
        a.add_behaviour("builtin:bush");
        {
            let b = a.logic.current_mut().unwrap();
            let start = b.graph.nodes()[0].id;
            let mut mv = LogicNode::new(Op::MoveBy);
            mv.values[2] = Some(Value::Position([0.0, 5.0, 0.0]));
            let mv = b.graph.add(mv, [200.0, 40.0]);
            b.graph
                .connect(
                    OutPin {
                        node: start,
                        pin: 0,
                    },
                    InPin { node: mv, pin: 0 },
                )
                .unwrap();
        }
        a.add_behaviour(SCENE);
        {
            let b = a.logic.current_mut().unwrap();
            let start = b.graph.nodes()[0].id;
            let show = b.graph.add(LogicNode::new(Op::ShowText), [200.0, 40.0]);
            b.graph
                .connect(
                    OutPin {
                        node: start,
                        pin: 0,
                    },
                    InPin { node: show, pin: 0 },
                )
                .unwrap();
        }
        let before = a.scene_file(None).unwrap().to_bytes();
        a.start_play();
        let s = a.play.session.as_mut().unwrap();
        assert_eq!(s.game.running(), 2);
        for _ in 0..3 {
            s.game.frame(1.0 / 60.0, &tf_play::Actions::default(), &[]);
        }
        assert_eq!(s.game.shown_text(), Some("Hello"));
        let y = s.game.world.pose(id).unwrap().position.y;
        let ground = a.terrain.sample(20.0, 20.0);
        assert!(
            (y - ground - 5.0).abs() < 1e-3,
            "moved up 5 m: {y} on {ground}"
        );
        a.stop_play(None);
        assert_eq!(a.scene_file(None).unwrap().to_bytes(), before);
    }
}
