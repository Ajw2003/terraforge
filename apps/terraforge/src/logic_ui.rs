//! Logic mode: game rules as Logic graphs. Pick what the rules are on (the
//! scene, a Library object or a model), open one of its behaviours, add
//! boxes from the Boxes tab on the left (or right-click the canvas) and
//! link them on the canvas. The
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

pub use adder::Adder;
pub use list::FieldDrag;

mod adder;
mod box_list;
mod controls;
#[cfg(test)]
mod copy_tests;
mod defs;
mod fields;
mod layers;
#[cfg(test)]
mod layout_tests;
mod list;
mod names;
pub mod ready;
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
    /// The game's own controls (Unity's Input Manager). Saved, and undoable
    /// with the rules.
    pub controls: tf_logic::input::Controls,
    pub committed_controls: tf_logic::input::Controls,
    /// The game's layers: names, and which don't touch (Unity's Tags and
    /// Layers and layer collision matrix). Saved, and undoable with the rules.
    pub layers: tf_physics::Layers,
    pub committed_layers: tf_physics::Layers,
    pub edit_label: Option<String>,
    /// What the rules being edited are on: [`SCENE`] or a Library or model key.
    pub owner: Option<String>,
    /// Which of the owner's behaviours is open.
    pub open: usize,
    pub view: GraphView,
    pub copied: Option<Copied<LogicNode, ()>>,
    /// What is typed in the Add a box list's search box.
    pub search: String,
    /// Fields that naming a box added by itself, by owner and behaviour.
    /// Renaming the box takes them away again once nothing uses them.
    pub auto_fields:
        std::collections::BTreeMap<(String, usize), std::collections::BTreeSet<String>>,
    /// A field, method, enum, struct or control picked in the Logic list.
    /// The Inspector shows it while no box is picked on the canvas.
    pub picked_def: Option<DefPick>,
    /// Which tab the left column shows: the Logic list or the Boxes list.
    pub left_tab: LeftTab,
    /// The box the Inspector stays on whatever is picked (its lock button).
    pub locked: Option<NodeId>,
    /// The behaviour being renamed in the Logic list.
    pub renaming: Option<usize>,
    /// Its name box takes the keyboard on the next frame.
    pub rename_focus: bool,
    /// The Add a box search open on the canvas.
    pub adder: Option<adder::Adder>,
    /// Where the next added box goes, in graph units. Taken by `add_box`.
    pub next_at: Option<[f32; 2]>,
    /// The behaviour the left column last showed, to drop a stale pick.
    pub last_open: Option<(String, usize)>,
}

/// Something picked in the Logic list, by its place in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefPick {
    Field(usize),
    Method(usize),
    Enum(usize),
    Struct(usize),
    Control(usize),
    /// A layer, by its number.
    Layer(u8),
}

/// The tabs of the left column in Logic mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeftTab {
    /// What the rules are on, the behaviours and their parts.
    #[default]
    List,
    /// Every box, by group, with a search.
    Boxes,
}

impl LogicState {
    /// After a box's variable name changed: declare the fields its name
    /// needs, and take away fields that naming boxes added by themselves
    /// and nothing uses now. Returns the fields added.
    pub fn declare_and_tidy(&mut self) -> Vec<String> {
        let key = (self.owner.clone().unwrap_or_default(), self.open);
        let mut auto = self.auto_fields.remove(&key).unwrap_or_default();
        let Some(b) = self.current_mut() else {
            return Vec::new();
        };
        let added = b.declare_missing();
        auto.extend(added.iter().cloned());
        let gone = b.drop_unused_fields(&auto);
        auto.retain(|f| !gone.contains(f));
        if !auto.is_empty() {
            self.auto_fields.insert(key, auto);
        }
        added
    }

    /// Remember fields that adding or naming a box added by itself.
    fn note_auto_fields(&mut self, added: &[String]) {
        if added.is_empty() {
            return;
        }
        let key = (self.owner.clone().unwrap_or_default(), self.open);
        self.auto_fields
            .entry(key)
            .or_default()
            .extend(added.iter().cloned());
    }

    /// The sound names every Play a sound or Play sound on loop box and
    /// every C# `PlaySound("...")` or `PlaySoundLooping("...")` asks for, so the scene keeps those sound files.
    pub fn sounds_played(&self) -> Vec<String> {
        let mut out = Vec::new();
        for b in self.behaviours.values().flatten() {
            for n in b.graph.nodes() {
                if matches!(n.kind.op, Op::PlaySound | Op::PlaySoundLooping)
                    && !n.kind.name.trim().is_empty()
                {
                    out.push(n.kind.name.trim().to_owned());
                }
            }
            if let Some(script) = &b.script {
                for call in ["PlaySound(\"", "PlaySoundLooping(\""] {
                    for part in script.split(call).skip(1) {
                        if let Some(end) = part.find('"') {
                            out.push(part[..end].to_owned());
                        }
                    }
                }
            }
        }
        out
    }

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
        self.committed_controls = self.controls.clone();
        self.committed_layers = self.layers.clone();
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
        tf_logic::link_scene(&mut self.behaviours);
        self.behaviours.retain(|_, l| !l.is_empty());
        self.committed = self.behaviours.clone();
        self.committed_controls = self.controls.clone();
        self.committed_layers = self.layers.clone();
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
        PinKind::Rotation => Color32::from_rgb(160, 205, 235),
        // A list's pins wear its items' colour.
        PinKind::List(e) | PinKind::Array(e) => pin_colour(ui, e.kind()),
        // Your own types: one colour each, enums warm and structs cool.
        PinKind::Enum(i) => OWN_ENUMS[usize::from(i) % OWN_ENUMS.len()],
        PinKind::Struct(i) => OWN_STRUCTS[usize::from(i) % OWN_STRUCTS.len()],
        PinKind::Same | PinKind::Item => ui.visuals().weak_text_color(),
    }
}

const OWN_ENUMS: [Color32; 4] = [
    Color32::from_rgb(240, 180, 90),
    Color32::from_rgb(215, 140, 120),
    Color32::from_rgb(190, 200, 120),
    Color32::from_rgb(245, 130, 160),
];
const OWN_STRUCTS: [Color32; 4] = [
    Color32::from_rgb(110, 170, 200),
    Color32::from_rgb(160, 140, 210),
    Color32::from_rgb(110, 190, 160),
    Color32::from_rgb(150, 170, 230),
];

/// Just the methods, enums and structs of a behaviour: enough to name its
/// own types and fill in their values, cheap to copy each frame.
fn defs_of(b: &Behaviour) -> Behaviour {
    let mut d = Behaviour::new(b.name.clone());
    d.methods = b.methods.clone();
    d.enums = b.enums.clone();
    d.structs = b.structs.clone();
    d
}

struct Look {
    colours: std::collections::BTreeMap<PinKind, Color32>,
    /// Types and scope of the open graph, for the pins' types.
    typing: Typing,
    /// The behaviour's own methods and types, for their names.
    defs: Behaviour,
}

impl Look {
    fn new(ui: &egui::Ui, b: &Behaviour) -> Self {
        Self {
            colours: [PinKind::Flow, PinKind::Same]
                .into_iter()
                .chain(PinKind::VALUES)
                .chain(PinKind::collections())
                .chain(b.own_types().into_iter().flat_map(|k| {
                    let e = tf_logic::Elem::of(k);
                    [Some(k), e.map(PinKind::List), e.map(PinKind::Array)]
                        .into_iter()
                        .flatten()
                }))
                .map(|k| (k, pin_colour(ui, k)))
                .collect(),
            typing: Typing::of(b),
            defs: defs_of(b),
        }
    }

    fn colour(&self, k: PinKind) -> Color32 {
        self.colours.get(&k).copied().unwrap_or(Color32::GRAY)
    }

    fn pin(&self, p: Option<tf_logic::PinInfo>, resolved: PinKind, flow_help: &str) -> PinLook {
        match p {
            Some(p) => {
                let kind = match p.kind {
                    PinKind::Same => resolved,
                    PinKind::Item => tf_logic::types::item_of(resolved),
                    k => k,
                };
                let ty = match kind {
                    PinKind::Flow | PinKind::Same | PinKind::Item => kind.word().to_owned(),
                    k => self.defs.type_name(k),
                };
                PinLook {
                    name: p.name.into_owned(),
                    help: if kind == PinKind::Flow {
                        flow_help.into()
                    } else {
                        format!("{ty}: {}", kind.plain())
                    },
                    kind_word: ty,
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
        match kind.op {
            // A method's box reads as its C# line: int Bonus(int score).
            Op::Method => match self.defs.method(&kind.name) {
                Some(m) => tf_logic::csharp::method_line(&self.defs, m),
                None => kind.title(),
            },
            Op::EnumValue => match &kind.constant {
                Some(c) => format!(
                    "Enum value: {}",
                    tf_logic::csharp::literal_in(Some(&self.defs), c)
                ),
                None => kind.title(),
            },
            Op::NewStruct => match kind.ty {
                Some(t) => format!("new {}", self.defs.type_name(t)),
                None => kind.title(),
            },
            Op::FromJson => match kind.ty {
                Some(t) => format!("From JSON: {}", self.defs.type_name(t)),
                None => kind.title(),
            },
            Op::SetStructField if !kind.member.is_empty() => {
                format!("Set field: {}.{}", kind.name.trim(), kind.member)
            }
            Op::SendMessageTo if !kind.name.trim().is_empty() => {
                format!("Send message to: {}", kind.name.trim())
            }
            Op::FieldOf | Op::SetFieldOf | Op::CallOn if !kind.member.trim().is_empty() => format!(
                "{}: {}.{}",
                kind.op.word().title,
                kind.name.trim(),
                kind.member.trim()
            ),
            _ => kind.title(),
        }
    }

    fn help(&self, _id: NodeId, kind: &LogicNode) -> String {
        box_list::box_help(kind.op)
    }

    fn input(&self, id: NodeId, kind: &LogicNode, pin: usize) -> PinLook {
        self.pin(
            kind.input(pin),
            self.typing.box_kind(id),
            "Link a Then here: this box runs when the chain gets to it.",
        )
    }

    fn output(&self, id: NodeId, kind: &LogicNode, pin: usize) -> PinLook {
        self.pin(
            kind.output(pin),
            self.typing.box_kind(id),
            "Link this to the Go of the box that runs next.",
        )
    }

    fn preview(&self, _id: NodeId) -> Option<egui::TextureId> {
        None
    }

    fn badge(&self, _id: NodeId, kind: &LogicNode) -> Option<String> {
        // A method's title is its whole C# line, which needs the room.
        if kind.op == Op::Method {
            return None;
        }
        Some(kind.op.word().group.word().into())
    }
}

/// One thing that can have rules, for the picker.
pub struct Owner {
    pub key: String,
    pub name: String,
}

impl EditorApp {
    /// The sound file names in the scene, and the Library's that aren't in
    /// it yet, for Play a sound's settings.
    fn sound_choices(&self) -> (Vec<String>, Vec<String>) {
        let scene: Vec<String> = self.sound.store.names().map(str::to_owned).collect();
        let library = self
            .sound
            .library
            .iter()
            .map(|l| l.file.clone())
            .filter(|f| {
                tf_logic::find_sound(&sound_stem(f), scene.iter().map(String::as_str)).is_none()
            })
            .collect();
        (scene, library)
    }

    /// Play a sound's settings: which of the scene's sounds it plays. A
    /// Library sound picked here goes in `bring`, to be copied into the
    /// scene, so the scene file and a built game have it.
    fn sound_picker(
        ui: &mut egui::Ui,
        id: NodeId,
        name: &mut String,
        (scene, library): &(Vec<String>, Vec<String>),
        bring: &mut Option<String>,
    ) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("Sound");
            let now = if name.trim().is_empty() { "pick one".to_owned() } else { name.clone() };
            egui::ComboBox::from_id_salt(("logic_box_sound", id))
                .selected_text(now)
                .show_ui(ui, |ui| {
                    for f in scene {
                        let n = sound_stem(f);
                        if ui.selectable_label(name.as_str() == n, &n).note(format!("{n}\nIn this scene: {f}.")).clicked() {
                            *name = n;
                            changed = true;
                        }
                    }
                    if !library.is_empty() {
                        ui.separator();
                        ui.label(RichText::new("From the Library").weak());
                        for f in library {
                            let n = sound_stem(f);
                            if ui.selectable_label(false, &n).note(format!("{n}\nCopies {f} from the Library into this scene.")).clicked() {
                                *bring = Some(f.clone());
                            }
                        }
                    }
                    if scene.is_empty() && library.is_empty() {
                        ui.label(RichText::new("No sounds yet. Make one in Sound mode and save it to the Library.").weak());
                    }
                })
                .response
                .spot(Spot::Named("logic.box_sound"))
                .note("Sound\nWhich of the scene's sounds this box plays. Make one in Sound mode, or bring a file into the Library.");
        });
        if bring.is_none()
            && !name.trim().is_empty()
            && tf_logic::find_sound(name, scene.iter().map(String::as_str)).is_none()
        {
            ui.label(
                RichText::new(format!(
                    "There is no sound called {} in this scene yet. Pick one above.",
                    name.trim()
                ))
                .color(ui.visuals().warn_fg_color),
            );
        }
        changed
    }
}

/// "big_coin.wav" to "Big coin", as a Play a sound box names it.
fn sound_stem(file: &str) -> String {
    crate::sound::nice_name(
        std::path::Path::new(file)
            .file_stem()
            .and_then(|x| x.to_str())
            .unwrap_or(file),
    )
}

impl EditorApp {
    /// What can have rules: the scene, every Library object placed in it,
    /// every model, and anything that still has rules from before.
    pub fn logic_owners(&self) -> Vec<Owner> {
        let mut out = vec![
            Owner {
                key: SCENE.into(),
                name: "The whole scene".into(),
            },
            Owner {
                key: tf_logic::PLAYER.into(),
                name: "The player".into(),
            },
        ];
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
            if key != SCENE && key != tf_logic::PLAYER && !seen.contains(key) {
                out.push(Owner {
                    key: key.clone(),
                    name: format!("{key} (not in the scene now)"),
                });
            }
        }
        out
    }

    pub(super) fn owner_name(&self, key: &str) -> String {
        self.logic_owners()
            .into_iter()
            .find(|o| o.key == key)
            .map_or_else(|| key.to_owned(), |o| o.name)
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
        self.logic.search.clear();
        self.logic.label(format!("Added {name}"));
        self.message = format!(
            "Added {name}. Add boxes from Boxes on the left, or right-click the canvas. You can undo this."
        );
    }

    /// Show as boxes: put the player's built-in walking and animation on
    /// The player as boxes that do the same, to read and change.
    pub fn show_player_code(&mut self) {
        if !tf_logic::player_code::add_to(&mut self.logic.behaviours) {
            return;
        }
        self.logic.owner = Some(tf_logic::PLAYER.into());
        self.logic.open = 0;
        self.logic.view = GraphView::default();
        self.logic.label("Showed the player's code as boxes");
        self.message = "The player now walks and animates by these boxes, which do what the built-in code did. Change them to change how it moves. You can undo this.".into();
    }

    pub(super) fn delete_behaviour(&mut self, owner: &str) {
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

    /// Where a box added from the Boxes list lands: the middle of the view,
    /// stepped down past the boxes already there, so a new box never hides
    /// under (or on top of) another one.
    pub(crate) fn free_spot(&self, node: &LogicNode) -> [f32; 2] {
        let c = self.logic.view.paste_spot(None);
        let Some(b) = self.logic.current() else {
            return c;
        };
        let size = crate::graph_view::node_size(node);
        let mut pos = [c[0] - size[0] * 0.5, c[1] - size[1] * 0.5];
        let overlaps = |pos: [f32; 2]| {
            b.graph.nodes().iter().any(|n| {
                let s = crate::graph_view::node_size(&n.kind);
                pos[0] < n.pos[0] + s[0] + 20.0
                    && n.pos[0] < pos[0] + size[0] + 20.0
                    && pos[1] < n.pos[1] + s[1] + 20.0
                    && n.pos[1] < pos[1] + size[1] + 20.0
            })
        };
        for _ in 0..200 {
            if !overlaps(pos) {
                break;
            }
            pos[1] += 40.0;
        }
        pos
    }

    pub fn add_box(&mut self, op: Op) {
        let at = match self.logic.next_at.take() {
            Some(at) => at,
            None => self.free_spot(&LogicNode::new(op)),
        };
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        let mut node = LogicNode::new(op);
        if matches!(op, Op::Method | Op::Call | Op::Return)
            && let Some(m) = b.methods.first()
        {
            node.name = m.name.clone();
        }
        // A new variable box names a number field these rules already have,
        // so it never quietly adds a second one spelled differently ("score"
        // beside "Score"). Another can be picked from its list.
        if matches!(
            op,
            Op::GetVariable | Op::SetVariable | Op::ChangeVariable | Op::CountUp | Op::CountDown
        ) && let Some(f) = b
            .fields
            .iter()
            .find(|f| f.kind == tf_logic::PinKind::Number)
        {
            node.name = f.name.clone();
        }
        let id = b.graph.add(node, at);
        let size = crate::graph_view::node_size(&LogicNode::new(op));
        let added = b.declare_missing();
        b.sync_boxes();
        self.logic.note_auto_fields(&added);
        self.logic.view.selected = [id].into();
        self.logic.view.show_area(at, size);
        self.logic.label(format!("Added {}", op.word().title));
        if let Some(name) = added.first() {
            self.message = format!(
                "Added {} and the field {name} (public float) it uses. Change it under Fields in the Logic list on the left.",
                op.word().title
            );
        }
    }

    /// The strip above the Logic canvas: behaviour name, Tidy up, Show whole graph.
    pub fn logic_tool_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            let Some(b) = self.logic.current() else {
                ui.label(RichText::new("Pick what the rules are on, on the left.").weak());
                return;
            };
            ui.label(RichText::new(b.name.clone()).strong());
            if b.script.is_some() {
                return;
            }
            ui.separator();
            if ui
                .button("Tidy up")
                .note("Puts the boxes in neat columns, flowing left to right from the When boxes. You can undo this.")
                .clicked()
            {
                self.tidy_logic();
            }
            if ui
                .button("Show whole graph")
                .note("Fits every box into the view. Key: F")
                .clicked()
            {
                self.logic.view.fit_next_frame();
            }
            ui.separator();
            ui.label(
                RichText::new("Right-click the canvas or press Space to add a box.").weak(),
            );
        });
    }

    /// Puts the open behaviour's boxes in neat columns, as Tidy up does in Materials.
    pub fn tidy_logic(&mut self) {
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        if b.script.is_some() || b.graph.nodes().is_empty() {
            return;
        }
        // Keep the first box (When play starts) where it is, so the view does not jump.
        let anchor = b.graph.nodes().first().map(|n| n.id);
        tf_graph::auto_arrange(
            &mut b.graph,
            crate::graph_view::node_size,
            tf_graph::ArrangeSpacing::default(),
            anchor,
        );
        self.logic.view.fit_next_frame();
        self.logic.label("Tidied up the boxes");
        self.message = "Put the boxes in neat columns. You can undo this.".into();
    }

    /// The canvas in the middle in Logic mode.
    pub fn logic_canvas(&mut self, ui: &mut egui::Ui) {
        if self.logic.current().is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(
                        "Pick what the rules are on, on the left, then pick a ready-made rule or press Add a behaviour.",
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
        // Things to fix sit in a strip under the canvas.
        egui::Panel::bottom("logic_problems")
            .exact_size(30.0)
            .show(ui, |ui| self.logic_problems(ui));
        let canvas_rect = ui.available_rect_before_wrap();
        let Some(look) = self.logic.current().map(|b| Look::new(ui, b)) else {
            return;
        };
        self.logic.view.offers_add = true;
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
        let mut edited = false;
        for e in events {
            match e {
                GraphEvent::Changed(label) => {
                    l.edit_label = Some(label);
                    edited = true;
                }
                GraphEvent::Message(text) => self.message = text,
                GraphEvent::Action { action, at } => actions.push((action, at)),
                GraphEvent::AddHere { at, screen } => {
                    l.adder = Some(Adder::new(screen, at));
                }
                GraphEvent::DroppedLink { from, at, screen } => {
                    let mut a = Adder::new(screen, at);
                    a.from = Some(from);
                    l.adder = Some(a);
                }
            }
        }
        // Space opens the Add a box search: at the mouse when it is over
        // the canvas, else in the middle of the canvas. Only typing in a
        // box keeps Space for itself; a button or list row that still has
        // focus from a click or Tab does not.
        let pointer = ui.input(|i| i.pointer.hover_pos());
        if l.adder.is_none()
            && !ui.ctx().text_edit_focused()
            && ui.input(|i| i.key_pressed(egui::Key::Space))
        {
            let p = pointer
                .filter(|p| canvas_rect.contains(*p))
                .unwrap_or_else(|| canvas_rect.center());
            let g = l.view.to_graph(p);
            l.adder = Some(Adder::new(p, g));
        }
        // A field from the Logic list dropped on the canvas: Get or Set.
        if let Some(p) = pointer
            && canvas_rect.contains(p)
            && ui.input(|i| i.pointer.any_released())
            && let Some(f) = egui::DragAndDrop::take_payload::<FieldDrag>(ui.ctx())
        {
            let g = l.view.to_graph(p);
            let mut a = Adder::new(p, g);
            a.field = Some((*f).clone());
            l.adder = Some(a);
        }
        if edited {
            // A new link can change a box's pins: Fields of follows the
            // struct linked in, and Switch has a Then for each case.
            b.sync_boxes();
        }
        for (action, at) in actions {
            self.logic_node_action(ui.ctx(), action, Some(at));
        }
        if ui.input(|i| i.key_pressed(egui::Key::F)) && !ui.ctx().egui_wants_keyboard_input() {
            self.logic.view.fit_next_frame();
        }
        self.logic_adder(ui.ctx());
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

    /// The Inspector in Logic mode shows one thing at a time, named in a
    /// header: the picked (or locked) box, else what is picked in the Logic
    /// list, else the behaviour itself. Things to fix sit under the canvas,
    /// and the lists are in the left column (list.rs), as in Unreal's
    /// Blueprint editor, so nothing here moves while you click.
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
        let behaviour = self
            .logic
            .current()
            .map(|b| b.name.clone())
            .unwrap_or_default();
        if self.logic.current().is_some_and(|b| b.script.is_some()) {
            ui_kit::editing_header(
                ui,
                Kind::Parts,
                "C# script",
                &behaviour,
                &format!("on {owner_name}"),
            );
            self.behaviour_name_row(ui);
            self.script_inspector(ui);
            return;
        }

        // A box picked on the canvas wins over a pick in the Logic list.
        let picked: Vec<NodeId> = self.logic.view.selected.iter().copied().collect();
        if !picked.is_empty() {
            self.logic.picked_def = None;
        }
        if let Some(id) = self.logic.locked
            && self
                .logic
                .current()
                .is_none_or(|b| b.graph.node(id).is_none())
        {
            self.logic.locked = None;
        }
        let place = format!("in {behaviour}, on {owner_name}");
        let shown = self.logic.locked.or(if picked.len() == 1 {
            Some(picked[0])
        } else {
            None
        });
        if let Some(id) = shown {
            self.lock_row(ui, id);
            self.logic_box_settings(ui, id, &place);
        } else if picked.len() > 1 {
            ui_kit::editing_header(
                ui,
                Kind::Shape,
                "Boxes",
                &format!("{} picked", picked.len()),
                &place,
            );
            ui.label("Delete removes them. Ctrl+C copies them, Ctrl+D duplicates them.");
        } else if let Some(def) = self.logic.picked_def.filter(|d| self.def_exists(*d)) {
            self.def_inspector(ui, def, &place);
        } else {
            self.logic.picked_def = None;
            ui_kit::editing_header(
                ui,
                Kind::Parts,
                "Behaviour",
                &behaviour,
                &format!("on {owner_name}"),
            );
            self.behaviour_name_row(ui);
            if let Some(b) = self.logic.current() {
                ui.add_space(6.0);
                ui_kit::counts(
                    ui,
                    &[
                        (Kind::Links, b.graph.nodes().len(), "boxes"),
                        (Kind::Amount, b.fields.len(), "fields"),
                        (Kind::Play, b.methods.len(), "methods"),
                    ],
                );
                ui_kit::does(
                    ui,
                    "Click a box on the canvas, or something in the Logic list, to change it here.",
                );
            }
        }

        ui.add_space(8.0);
        let c_lines = self
            .logic
            .current()
            .map_or(0, |b| tf_logic::csharp::lines(b).len());
        ui_kit::Sections::new("logic_inspector").show(
            ui,
            "csharp",
            Kind::Files,
            "Show as C#",
            format!("{c_lines} lines, to read, copy or turn into a script"),
            |ui| {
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
            },
        );
    }

    /// The behaviour's name, which changes on Enter or clicking away.
    fn behaviour_name_row(&mut self, ui: &mut egui::Ui) {
        let mut name = self
            .logic
            .current()
            .map(|b| b.name.clone())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label("Name");
            let (r, changed) =
                ui_kit::commit_text(ui, ("logic_behaviour_name", self.logic.open), &mut name, ui.available_width());
            r.note("Name\nThe behaviour's name. Show as C# uses it for the class name. Enter keeps it, Esc puts back the old one. You can also double-click it in the Logic list.");
            if changed
                && !name.trim().is_empty()
                && let Some(b) = self.logic.current_mut()
            {
                b.name = name.trim().to_owned();
                self.logic.label("Renamed a behaviour");
            }
        });
    }

    /// The Inspector's lock: while on, it stays on this box whatever you
    /// pick on the canvas, as Unity's Inspector lock and Unreal's Details
    /// lock do.
    fn lock_row(&mut self, ui: &mut egui::Ui, id: NodeId) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let locked = self.logic.locked == Some(id);
                let word = if locked { "Locked" } else { "Lock" };
                if ui
                    .add(egui::Button::selectable(locked, word))
                    .note(if locked {
                        "Locked\nThe Inspector stays on this box whatever you pick. Press to follow what you pick again."
                    } else {
                        "Lock\nKeeps the Inspector on this box while you click other boxes on the canvas."
                    })
                    .clicked()
                {
                    self.logic.locked = if locked { None } else { Some(id) };
                }
            });
        });
    }

    /// Whether something picked in the Logic list still exists.
    fn def_exists(&self, def: DefPick) -> bool {
        let Some(b) = self.logic.current() else {
            return false;
        };
        match def {
            DefPick::Field(i) => i < b.fields.len(),
            DefPick::Method(i) => i < b.methods.len(),
            DefPick::Enum(i) => i < b.enums.len(),
            DefPick::Struct(i) => i < b.structs.len(),
            DefPick::Control(i) => i < self.logic.controls.len(),
            DefPick::Layer(l) => !self.logic.layers.name(l).is_empty(),
        }
    }

    /// A field, method, enum, struct or control on its own, under a header.
    fn def_inspector(&mut self, ui: &mut egui::Ui, def: DefPick, place: &str) {
        let Some(b) = self.logic.current() else {
            return;
        };
        let (what, kind, name) = match def {
            DefPick::Field(i) => ("Field", Kind::Amount, b.fields[i].name.clone()),
            // The same colours as their lists in the Logic list.
            DefPick::Method(i) => ("Method", Kind::Play, b.methods[i].name.clone()),
            DefPick::Enum(i) => ("Enum", Kind::Shape, b.enums[i].name.clone()),
            DefPick::Struct(i) => ("Struct", Kind::Shape, b.structs[i].name.clone()),
            DefPick::Control(i) => ("Control", Kind::Motion, self.logic.controls[i].name.clone()),
            DefPick::Layer(l) => ("Layer", Kind::World, self.logic.layers.name(l).to_owned()),
        };
        let place = if matches!(def, DefPick::Control(_) | DefPick::Layer(_)) {
            "shared by every behaviour in the scene".to_owned()
        } else {
            place.to_owned()
        };
        ui_kit::editing_header(ui, kind, what, &name, &place);
        match def {
            DefPick::Field(i) => self.logic_fields(ui, Some(i)),
            DefPick::Control(i) => self.logic_controls(ui, Some(i)),
            DefPick::Layer(l) => self.logic_layer(ui, l),
            other => self.logic_defs(ui, Some(other)),
        }
    }

    fn logic_box_settings(&mut self, ui: &mut egui::Ui, id: NodeId, place: &str) {
        let sounds = self.sound_choices();
        let mut bring: Option<String> = None;
        let Some(b) = self.logic.current() else {
            return;
        };
        let names = self.names_for(b);
        let Some(node) = b.graph.node(id) else { return };
        let typing = Typing::of(b);
        let defs = defs_of(b);
        let mut k = node.kind.clone();
        let linked: Vec<bool> = (0..k.values.len())
            .map(|p| {
                b.graph
                    .source(tf_graph::InPin { node: id, pin: p })
                    .is_some()
            })
            .collect();
        let w = k.op.word();
        ui_kit::editing_header(ui, Kind::Shape, "Box", w.title, place);
        ui.label(RichText::new(w.help).weak());
        ui.label(RichText::new(format!("Where to use it: {}", k.op.use_when())).weak());
        let mut changed = false;
        let mut renamed_variable = false;
        if w.named == Some("Method") {
            ui.horizontal(|ui| {
                ui.label("Method");
                let now = if k.name.trim().is_empty() { "pick one".to_owned() } else { k.name.clone() };
                egui::ComboBox::from_id_salt(("logic_box_method", id))
                    .selected_text(RichText::new(now).monospace())
                    .show_ui(ui, |ui| {
                        for m in &defs.methods {
                            changed |= ui
                                .selectable_value(&mut k.name, m.name.clone(), RichText::new(&m.name).monospace())
                                .note(tf_logic::csharp::method_line(&defs, m))
                                .changed();
                        }
                    })
                    .response
                    .note("Method\nWhich of your methods this box is for. Add them under Methods in the Logic list on the left.");
            });
            if defs.methods.is_empty() {
                ui.label(
                    RichText::new(
                        "Add a method under Methods in the Logic list on the left first.",
                    )
                    .weak(),
                );
            }
        } else if w.named == Some("Sound") {
            changed |= Self::sound_picker(ui, id, &mut k.name, &sounds, &mut bring);
        } else if k.op == Op::LocalVariable || w.named == Some("Text") {
            // A local variable's own name, or text with values: typed.
            let what = w.named.unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(what);
                // Changes on Enter or clicking away, so a half-typed name
                // never renames anything (Esc puts back the old one).
                let (r, new_name) =
                    ui_kit::commit_text(ui, ("logic_box_text", id), &mut k.name, 140.0);
                r.note(if k.op == Op::LocalVariable {
                    "The local variable's C# name, used by the boxes after this one in its block. C# style is camelCase, like distanceToPlayer. Enter keeps it, Esc puts back the old one."
                } else {
                    "The text, with {name} where a variable's value goes, as C#'s $\"...\" writes it. Enter keeps it, Esc puts back the old one."
                });
                if new_name {
                    changed = true;
                    renamed_variable = k.op.uses_variable();
                }
            });
            if k.op == Op::TextWithValues && !names.variables.is_empty() {
                ui.horizontal(|ui| {
                    ui.label("Put in");
                    let choices = names.variables.clone();
                    let picker = crate::pick_list::Picker {
                        what: "variable",
                        note: "Put in\nAdds a variable's value to the end of the text, as {name}.",
                        new: None,
                        must_exist: false,
                        empty: "",
                        spot: None,
                    };
                    if let Some(crate::pick_list::Picked::At(i)) =
                        picker.show(ui, ("logic_box_put_in", id), "", None, &choices)
                    {
                        k.name.push_str(&format!("{{{}}}", choices[i].value));
                        changed = true;
                    }
                });
            }
        } else if let Some(what) = w.named {
            let e = names::name_picker(ui, id, what, &mut k, &names);
            changed |= e.changed;
            renamed_variable |= e.variable;
            names::new_field_hint(ui, &k, &names);
        }
        if k.op == Op::LocalVariable {
            ui.horizontal(|ui| {
                ui.label("Type");
                let mut t = k.ty.unwrap_or(PinKind::Number);
                if fields::type_picker(ui, ("logic_local_type", id), &mut t, &defs) {
                    k.ty = Some(t);
                    changed = true;
                }
            });
        }
        let mut reached = false;
        if tf_logic::others::reaches_out(k.op) || k.op == Op::CallOn {
            reached = reach_settings(ui, id, &self.logic.behaviours, &mut k);
            changed |= reached;
        }
        // From JSON's type is its Struct picker.
        if k.op.follows_links() && !tf_logic::others::reaches_out(k.op) && k.op != Op::FromJson {
            let now = typing.box_kind(id);
            ui.horizontal(|ui| {
                ui.label("Works in");
                let text = match k.ty {
                    None => format!("{} (follows its links)", defs.type_name(now)),
                    Some(t) => defs.type_name(t),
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
                            PinKind::VALUES.into_iter().chain(defs.own_types()).collect()
                        };
                        for t in choices {
                            let name = defs.type_name(t);
                            changed |= ui
                                .selectable_value(&mut k.ty, Some(t), RichText::new(&name).monospace())
                                .note(format!("{name}\n{}", t.plain()))
                                .changed();
                        }
                    })
                    .response
                    .note("Works in\nThe type this box works with, by its C# name. Usually it follows what is linked in.");
            });
        }
        changed |= own_type_settings(ui, id, &defs, &typing, &mut k);
        if let Some(c) = &mut k.constant {
            changed |= value_editor(ui, "Value", c, &defs);
        }
        let inputs = k.inputs();
        for (pin, p) in inputs.iter().enumerate() {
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
                if value_editor(ui, &p.name, &mut shown, &defs) {
                    *v = shown;
                    changed = true;
                }
            }
        }
        if let Some(f) = bring {
            match self.library_sound_to_scene(&f) {
                Ok(file) => {
                    k.name = sound_stem(&file);
                    changed = true;
                }
                Err(e) => self.notices.push(format!("Couldn't use that sound: {e}")),
            }
        }
        if changed
            && let Some(b) = self.logic.current_mut()
            && let Some(n) = b.graph.node_mut(id)
        {
            n.kind = k;
            let title = n.kind.op.word().title;
            b.sync_boxes();
            if renamed_variable && let Some(name) = self.logic.declare_and_tidy().first() {
                self.message = format!(
                    "Added the field {name} (public float). Change it under Fields in the Logic list on the left."
                );
            }
            self.logic.label(format!("Changed {title}"));
        }
        if reached {
            tf_logic::link_scene(&mut self.logic.behaviours);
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
        if l.behaviours == l.committed
            && l.controls == l.committed_controls
            && l.layers == l.committed_layers
        {
            return;
        }
        // A field's type or sharing may have changed: the Field of boxes in
        // other behaviours follow it.
        tf_logic::link_scene(&mut l.behaviours);
        let label = l
            .edit_label
            .take()
            .unwrap_or_else(|| "Changed game rules".into());
        let before = std::mem::replace(&mut l.committed, l.behaviours.clone());
        let controls = std::mem::replace(&mut l.committed_controls, l.controls.clone());
        let layers = std::mem::replace(&mut l.committed_layers, l.layers.clone());
        self.history.push(
            label,
            crate::history::Snapshot::logic(before, controls, layers),
        );
    }
}

/// Field of, Set field of and Call on: which behaviour (by its C# class) and
/// which of its public fields or methods. True when one changed.
fn reach_settings(
    ui: &mut egui::Ui,
    id: NodeId,
    all: &tf_logic::Behaviours,
    k: &mut LogicNode,
) -> bool {
    let mut changed = false;
    let calls = k.op == Op::CallOn;
    let (member, what) = if calls {
        ("Method", "methods")
    } else {
        ("Field", "fields")
    };
    // Graph behaviours with public fields (or methods) of built-in types, by class.
    let mut classes: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for b in all.values().flatten().filter(|b| b.script.is_none()) {
        let class = b.class();
        if classes.iter().any(|(c, _)| *c == class) {
            continue;
        }
        let own = |t: PinKind| matches!(t, PinKind::Enum(_) | PinKind::Struct(_));
        let fields: Vec<(String, String)> = if calls {
            b.methods
                .iter()
                .filter(|m| m.public && !m.params.iter().any(|p| own(p.kind)))
                .filter(|m| !m.returns.is_some_and(own))
                .map(|m| {
                    (
                        m.name.trim().to_owned(),
                        tf_logic::csharp::method_line(b, m),
                    )
                })
                .collect()
        } else {
            b.fields
                .iter()
                .filter(|f| f.public && !own(f.kind))
                .filter(|f| !(k.op == Op::SetFieldOf && f.constant))
                .map(|f| (f.name.trim().to_owned(), tf_logic::csharp::field_line(b, f)))
                .collect()
        };
        if !fields.is_empty() {
            classes.push((class, fields));
        }
    }
    if classes.is_empty() {
        ui.label(
            RichText::new(format!(
                "Tick Public on a {} of another behaviour first: only public {what} can be reached, as in C#.",
                member.to_lowercase()
            ))
            .weak(),
        );
        return false;
    }
    ui.horizontal(|ui| {
        ui.label("Behaviour");
        let now = if k.name.trim().is_empty() { "pick one".to_owned() } else { k.name.clone() };
        egui::ComboBox::from_id_salt(("logic_reach_class", id))
            .selected_text(RichText::new(now).monospace())
            .show_ui(ui, |ui| {
                for (class, _) in &classes {
                    if ui
                        .selectable_value(&mut k.name, class.clone(), RichText::new(class).monospace())
                        .changed()
                    {
                        k.member.clear();
                        changed = true;
                    }
                }
            })
            .response
            .note(format!("Behaviour\nWhose {}: the behaviour's C# class name, as in Get<Enemy>(). The Thing must have this behaviour when it runs.", member.to_lowercase()));
    });
    let fields = classes
        .iter()
        .find(|(c, _)| *c == k.name.trim())
        .map(|(_, f)| f.clone())
        .unwrap_or_default();
    if fields.is_empty() {
        return changed;
    }
    ui.horizontal(|ui| {
        ui.label(member);
        let now = if k.member.trim().is_empty() {
            "pick one".to_owned()
        } else {
            k.member.clone()
        };
        egui::ComboBox::from_id_salt(("logic_reach_field", id))
            .selected_text(RichText::new(now).monospace())
            .show_ui(ui, |ui| {
                for (name, line) in &fields {
                    changed |= ui
                        .selectable_value(
                            &mut k.member,
                            name.clone(),
                            RichText::new(name).monospace(),
                        )
                        .note(line)
                        .changed();
                }
            })
            .response
            .note(if calls {
                "Method\nWhich of its public methods. Its inputs and Result follow the method."
            } else {
                "Field\nWhich of its public fields. A shared (static) field needs no Thing."
            });
    });
    if k.shared {
        ui.label(
            RichText::new("A shared field: one value for every thing, so no Thing is needed.")
                .weak(),
        );
    }
    changed
}

/// The settings boxes for your own types have: which enum or struct, which
/// field to set, and a Switch's cases. True when one changed.
fn own_type_settings(
    ui: &mut egui::Ui,
    id: NodeId,
    defs: &Behaviour,
    typing: &Typing,
    k: &mut LogicNode,
) -> bool {
    let mut changed = false;
    match k.op {
        Op::EnumValue | Op::NewStruct | Op::FromJson => {
            let enums = k.op == Op::EnumValue;
            let (word, choices): (&str, Vec<PinKind>) = if enums {
                (
                    "Enum",
                    defs.own_types()
                        .into_iter()
                        .filter(|t| matches!(t, PinKind::Enum(_)))
                        .collect(),
                )
            } else {
                (
                    "Struct",
                    defs.own_types()
                        .into_iter()
                        .filter(|t| matches!(t, PinKind::Struct(_)))
                        .collect(),
                )
            };
            if choices.is_empty() {
                ui.label(
                    RichText::new(format!("Add one under {word}s in the Inspector first.")).weak(),
                );
                return false;
            }
            ui.horizontal(|ui| {
                ui.label(word);
                let now = k.ty.map_or_else(|| "pick one".to_owned(), |t| defs.type_name(t));
                egui::ComboBox::from_id_salt(("logic_box_own_type", id))
                    .selected_text(RichText::new(now).monospace())
                    .show_ui(ui, |ui| {
                        for t in choices {
                            if ui
                                .selectable_value(&mut k.ty, Some(t), RichText::new(defs.type_name(t)).monospace())
                                .changed()
                            {
                                changed = true;
                                if let PinKind::Enum(ty) = t {
                                    k.constant = Some(defs.label(tf_logic::Value::Enum {
                                        ty,
                                        index: 0,
                                        label: Default::default(),
                                    }));
                                }
                            }
                        }
                    })
                    .response
                    .note(if enums {
                        "Enum\nWhich of your enums this value is from."
                    } else {
                        if k.op == Op::FromJson {
                            "Struct\nWhich of your structs the JSON text is turned into."
                        } else {
                            "Struct\nWhich of your structs this box makes. Its fields become the box's inputs."
                        }
                    });
            });
        }
        Op::SetStructField => {
            let fields: Vec<String> = match typing.box_kind(id) {
                PinKind::Struct(t) => defs
                    .structs
                    .get(usize::from(t))
                    .map(|d| d.fields.iter().map(|f| f.name.clone()).collect())
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            if fields.is_empty() {
                ui.label(
                    RichText::new("Name a variable that holds a struct, then pick its field here.")
                        .weak(),
                );
                return false;
            }
            ui.horizontal(|ui| {
                ui.label("Field");
                egui::ComboBox::from_id_salt(("logic_box_member", id))
                    .selected_text(RichText::new(&k.member).monospace())
                    .show_ui(ui, |ui| {
                        for f in fields {
                            changed |= ui
                                .selectable_value(
                                    &mut k.member,
                                    f.clone(),
                                    RichText::new(&f).monospace(),
                                )
                                .changed();
                        }
                    })
                    .response
                    .note("Field\nWhich of the struct's fields to set, as in boss.health = 40;");
            });
        }
        Op::Switch => {
            let on = typing.box_kind(id);
            if matches!(on, PinKind::Enum(_)) {
                ui.label(
                    RichText::new(format!(
                        "One case for each value of {}, then default.",
                        defs.type_name(on)
                    ))
                    .weak(),
                );
                return false;
            }
            ui.label(
                RichText::new("Cases: each has its own Then. default runs when none match.").weak(),
            );
            let mut remove = None;
            for (i, c) in k.cases.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    changed |= value_editor(ui, &format!("case {}", i + 1), c, defs);
                    if ui
                        .small_button("Remove")
                        .note("Remove\nTakes this case and its Then off the box.")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                k.cases.remove(i);
                changed = true;
            }
            if k.cases.len() < 20
                && ui
                    .small_button("Add a case")
                    .note("Add a case\nOne more value to match, with its own Then.")
                    .clicked()
            {
                let next = match on {
                    PinKind::Text => tf_logic::Value::Text(format!("case{}", k.cases.len() + 1)),
                    PinKind::Char => tf_logic::Value::Char('a'),
                    _ => tf_logic::Value::Int(
                        k.cases.iter().map(|c| c.double() as i32).max().unwrap_or(0) + 1,
                    ),
                };
                k.cases.push(next);
                changed = true;
            }
        }
        _ => {}
    }
    changed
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
    defs: &Behaviour,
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
            changed |= value_editor(ui, &format!("[{i}]"), item, defs);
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
                let blank = defs.default_value(items.elem.kind());
                list.resize(len, blank);
                changed = true;
            }
        } else if list.len() < SHOWN
            && ui
                .small_button("Add item")
                .note("Add item\nPuts one more item on the end of the starting list.")
                .clicked()
        {
            list.push(defs.default_value(items.elem.kind()));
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

fn value_editor(ui: &mut egui::Ui, label: &str, v: &mut Value, defs: &Behaviour) -> bool {
    if let Some(items) = v.as_items() {
        return items_editor(ui, label, v.clone(), items.clone(), v, defs);
    }
    if let Value::Struct { ty, fields, .. } = v {
        // A struct: each of its fields in a row of its own, by name.
        let Some(d) = defs.structs.get(usize::from(*ty)) else {
            ui.label(
                RichText::new(format!("{label}: a struct this behaviour doesn't have")).weak(),
            );
            return false;
        };
        let names: Vec<String> = d.fields.iter().map(|f| f.name.clone()).collect();
        ui.label(format!("{label}: {}", d.name));
        let mut changed = false;
        for (name, f) in names.iter().zip(fields.iter_mut()) {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                changed |= value_editor(ui, name, f, defs);
            });
        }
        if changed {
            *v = defs.label(v.clone());
        }
        return changed;
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        match v {
            Value::Number(n) => {
                let r = ui.add(egui::DragValue::new(n).speed(0.1));
                crate::ui_kit::name_number(&r, label, f64::from(*n));
                changed |= r.changed();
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
            Value::Text(t) => {
                let r = ui.text_edit_singleline(t);
                crate::ui_kit::name_text(&r, label, t);
                changed |= r.changed();
            }
            Value::Position(p) => {
                for (axis, c) in ["X", "Y", "Z"].iter().zip(p.iter_mut()) {
                    ui.label(*axis);
                    let r = ui.add(egui::DragValue::new(c).speed(0.1));
                    crate::ui_kit::name_number(&r, &format!("{label} {axis}"), f64::from(*c));
                    changed |= r.changed();
                }
            }
            Value::List(_) | Value::Array(_) | Value::Struct { .. } => {}
            Value::Enum { ty, index, .. } => {
                let names = defs
                    .enums
                    .get(usize::from(*ty))
                    .map(|d| (d.name.clone(), d.values.clone()));
                if let Some((enum_name, values)) = names {
                    let now = usize::try_from(*index)
                        .ok()
                        .and_then(|i| values.get(i))
                        .cloned()
                        .unwrap_or_else(|| index.to_string());
                    egui::ComboBox::from_id_salt(("enum_value", label))
                        .selected_text(RichText::new(format!("{enum_name}.{now}")).monospace())
                        .show_ui(ui, |ui| {
                            for (i, name) in values.iter().enumerate() {
                                changed |= ui
                                    .selectable_value(
                                        index,
                                        i as i32,
                                        RichText::new(format!("{enum_name}.{name}")).monospace(),
                                    )
                                    .changed();
                            }
                        })
                        .response
                        .note(format!(
                            "{enum_name}\nOne of the values listed under Enums in the Inspector."
                        ));
                    if changed {
                        *v = defs.label(v.clone());
                    }
                }
            }
            Value::Vector2(p) => {
                for (axis, c) in ["x", "y"].iter().zip(p.iter_mut()) {
                    ui.label(*axis);
                    changed |= ui.add(egui::DragValue::new(c).speed(0.1)).changed();
                }
            }
            Value::Rotation(q) => {
                // Edited as angles in degrees, as Unity's Inspector shows a rotation.
                let mut a = tf_logic::rotation::angles(*q);
                let mut moved = false;
                for (axis, c) in ["X", "Y", "Z"].iter().zip(a.iter_mut()) {
                    ui.label(*axis);
                    moved |= ui
                        .add(egui::DragValue::new(c).speed(1.0).suffix("°"))
                        .note(format!(
                            "{axis}\nDegrees around {axis}. Y turns left and right, X tips forward and back, Z leans to the side."
                        ))
                        .changed();
                }
                if moved {
                    *q = tf_logic::rotation::euler(a[0], a[1], a[2]);
                    changed = true;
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

    /// Typing Score over a new box's "score", a letter at a time, leaves
    /// one field: Score. Two fields that differ only in capitals read as
    /// one variable to a HUD, so the second one hid the score.
    #[test]
    fn renaming_a_box_leaves_no_fields_behind() {
        let mut a = editor();
        a.add_behaviour(SCENE);
        a.add_box(Op::ChangeVariable);
        let id = a.logic.current().unwrap().graph.nodes()[1].id;
        for typed in ["", "S", "Sc", "Sco", "Scor", "Score"] {
            let b = a.logic.current_mut().unwrap();
            b.graph.node_mut(id).unwrap().kind.name = typed.into();
            a.logic.declare_and_tidy();
        }
        let names: Vec<_> = a
            .logic
            .current()
            .unwrap()
            .fields
            .iter()
            .map(|f| f.name.clone())
            .collect();
        assert_eq!(names, ["Score"]);
    }

    /// A field you made yourself stays, even when no box uses it.
    #[test]
    fn your_own_fields_stay_when_a_box_is_renamed() {
        let mut a = editor();
        a.add_behaviour(SCENE);
        a.logic
            .current_mut()
            .unwrap()
            .fields
            .push(tf_logic::Field::new("lives", PinKind::Number));
        a.add_box(Op::SetVariable);
        let id = a.logic.current().unwrap().graph.nodes()[1].id;
        let b = a.logic.current_mut().unwrap();
        b.graph.node_mut(id).unwrap().kind.name = "Score".into();
        a.logic.declare_and_tidy();
        let names: Vec<_> = a
            .logic
            .current()
            .unwrap()
            .fields
            .iter()
            .map(|f| f.name.clone())
            .collect();
        assert_eq!(names, ["lives", "Score"]);
    }

    #[test]
    fn changing_the_controls_is_one_undo_step() {
        let mut a = editor();
        a.logic.controls.push(tf_logic::input::Control {
            name: "Shoot".into(),
            keys: vec!["F".into()],
            negative: Vec::new(),
        });
        a.logic.label("Added the control Shoot");
        a.flush_logic_edits();
        assert_eq!(a.logic.controls.len(), 1);
        a.undo();
        assert!(a.logic.controls.is_empty(), "undo takes the control out");
        a.redo();
        assert_eq!(a.logic.controls[0].name, "Shoot");
    }

    #[test]
    fn naming_a_layer_is_one_undo_step() {
        let mut a = editor();
        let layer = a.add_layer().expect("a free layer");
        assert_eq!(layer, 3, "Unity's first free layer");
        a.flush_logic_edits();
        assert_eq!(a.logic.layers.name(3), "Layer 3");
        a.undo();
        assert_eq!(a.logic.layers.name(3), "", "undo takes the name off");
        a.redo();
        assert_eq!(a.logic.layers.name(3), "Layer 3");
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
