//! What a box names, picked from a list of what exists: the screen a Show
//! screen box shows, the button a When a button is pressed box hears, the
//! object Every copy of finds, the variable, message, timer, key, axis,
//! input button, phone button or force mode. Screens, buttons and objects
//! are linked by their fixed keys, so renaming one never breaks a box
//! (see `tf_logic::links`).

use eframe::egui::{self, RichText};
use tf_graph::NodeId;
use tf_logic::links::{self, Kind as LinkKind, Targets};
use tf_logic::{Behaviour, LogicNode, Op};

use crate::app::EditorApp;
use crate::guide::Spot;
use crate::pick_list::{Choice, Picked, Picker};

/// Everything the name lists need, gathered before the box is edited.
pub(super) struct Names {
    pub targets: Targets,
    /// Every message a box or a button sends or hears, in the whole scene.
    pub messages: Vec<String>,
    /// Every timer the open rules start or hear.
    pub timers: Vec<String>,
    /// The open rules' fields and local variables.
    pub variables: Vec<Choice>,
    /// Values the screens name, and the menu and text size, that aren't
    /// among `variables` yet. Picking one adds the field, as New variable
    /// does, and the screens show and set it by name.
    pub screen_values: Vec<Choice>,
    pub axes: Vec<String>,
    pub input_buttons: Vec<String>,
    /// The layers that have names.
    pub layers: Vec<String>,
    /// The scenes beside this one, for Load scene.
    pub scenes: Vec<String>,
    /// The character's clips, for the Animation boxes.
    pub clips: Vec<String>,
    /// The scene's effect, for Play effect.
    pub effects: Vec<String>,
}

/// What changed on the box.
#[derive(Default)]
pub(super) struct Edited {
    pub changed: bool,
    /// It names another variable now, so fields may need adding.
    pub variable: bool,
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.retain(|s| !s.trim().is_empty());
    v.sort_by_key(|s| s.to_lowercase());
    v.dedup_by(|a, b| a.trim().eq_ignore_ascii_case(b.trim()));
    v
}

impl EditorApp {
    /// Every screen, button and object a box can point at.
    pub fn link_targets(&self) -> Targets {
        let mut t = Targets::default();
        for s in &self.game_ui.doc.screens {
            t.screens
                .push(links::Target::new(links::screen_key(s.id), &s.name, ""));
            for e in tf_ui::model::walk(&s.elements) {
                if matches!(e.kind, tf_ui::Kind::Button(_)) {
                    t.buttons.push(links::Target::new(
                        links::button_key(e.id),
                        &e.name,
                        s.name.trim(),
                    ));
                }
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for i in self.scatter.placements.iter() {
            if let Some(a) = self.scatter.library.get(tf_assets::AssetId(i.object))
                && seen.insert(a.key.clone())
            {
                t.objects.push(links::Target::new(&a.key, &a.name, ""));
            }
        }
        for m in &self.models.doc.list.models {
            t.objects.push(links::Target::new(
                crate::physics_ui::model_key(m.id),
                &m.name,
                "",
            ));
        }
        t
    }

    /// Keep every box and button pointing at its screen, button or object
    /// after a rename, a delete or an undo. Runs every frame. The names are
    /// worked out from the links, so the same is done to what History last
    /// recorded, and following a rename is never an undo step of its own.
    pub fn follow_links(&mut self) {
        let g = &mut self.game_ui;
        g.doc.follow_screen_ids();
        g.committed.follow_screen_ids();
        if self.logic.behaviours.is_empty() {
            return;
        }
        let t = self.link_targets();
        links::follow(&mut self.logic.behaviours, &t);
        links::follow(&mut self.logic.committed, &t);
    }

    /// Every message name in the scene: boxes that send or hear one, and
    /// buttons that send one.
    pub fn message_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for b in self.logic.behaviours.values().flatten() {
            for n in b.graph.nodes() {
                if matches!(
                    n.kind.op,
                    Op::SendMessage | Op::MessageArrives | Op::SendMessageTo
                ) {
                    out.push(n.kind.name.trim().to_owned());
                }
            }
        }
        for s in &self.game_ui.doc.screens {
            for e in tf_ui::model::walk(&s.elements) {
                if let tf_ui::Kind::Button(b) = &e.kind {
                    for a in &b.actions {
                        if let tf_ui::model::Action::SendMessage { message } = a {
                            out.push(message.trim().to_owned());
                        }
                    }
                }
            }
        }
        sorted(out)
    }

    /// What the name lists need, for a box of the open rules `b`.
    pub(super) fn names_for(&self, b: &Behaviour) -> Names {
        let timers = b
            .graph
            .nodes()
            .iter()
            .filter(|n| matches!(n.kind.op, Op::StartTimer | Op::TimerEnds))
            .map(|n| n.kind.name.trim().to_owned())
            .collect();
        let mut variables: Vec<Choice> = b
            .fields
            .iter()
            .map(|f| {
                Choice::new(f.name.trim()).with_note(format!(
                    "{}\nA field: {}",
                    f.name.trim(),
                    tf_logic::csharp::field_line(b, f)
                ))
            })
            .collect();
        for n in b.graph.nodes() {
            let name = n.kind.name.trim();
            if n.kind.op == Op::LocalVariable
                && !name.is_empty()
                && !variables.iter().any(|c| c.value == name)
            {
                variables.push(Choice::new(name).with_note(format!(
                    "{name}\nA local variable, made by a Local variable box. Boxes after it in its block can use it."
                )));
            }
        }
        let mut on_screens = vec![tf_ui::UI_SCALE.to_owned()];
        on_screens.extend(self.game_ui.doc.values_used());
        let screen_values = on_screens
            .iter()
            .map(|n| tf_logic::names::csharp_name(n))
            .filter(|n| {
                !variables
                    .iter()
                    .any(|c| tf_logic::names::same_name(&c.value, n))
            })
            .filter({
                let mut seen = std::collections::BTreeSet::new();
                move |n| seen.insert(tf_logic::names::key(n))
            })
            .map(|n| {
                let note = if n == tf_ui::UI_SCALE {
                    format!("{n}\nThe player's Menu and text size. Picking it adds a public field these rules can set it with.")
                } else {
                    format!("{n}\nA value on your screens from Menus and HUD. Picking it adds it as a public field, which the screens show and set.")
                };
                Choice::new(n).with_note(note)
            })
            .collect();
        Names {
            targets: self.link_targets(),
            messages: self.message_names(),
            timers: sorted(timers),
            variables,
            screen_values,
            axes: tf_logic::input::axis_names(&self.logic.controls),
            input_buttons: tf_logic::input::button_names(&self.logic.controls),
            layers: super::layers::named(&self.logic.layers)
                .into_iter()
                .map(|l| self.logic.layers.name(l).to_owned())
                .collect(),
            effects: if self.fx.effect.emitters.is_empty() {
                Vec::new()
            } else {
                vec![self.fx.effect.name.trim().to_owned()]
            },
            clips: self
                .chars
                .doc
                .character
                .as_ref()
                .map(|c| c.clips.iter().map(|k| k.name.clone()).collect())
                .unwrap_or_default(),
            scenes: if b.graph.nodes().iter().any(|n| n.kind.op == Op::LoadScene) {
                self.level_names()
            } else {
                Vec::new()
            },
        }
    }
}

fn plain(list: &[String]) -> Vec<Choice> {
    list.iter().map(Choice::new).collect()
}

/// The box's name, from a list: one line of the Inspector. `what` is the
/// word's kind of name ("Screen", "Message"...).
pub(super) fn name_picker(
    ui: &mut egui::Ui,
    id: NodeId,
    what: &str,
    k: &mut LogicNode,
    names: &Names,
) -> Edited {
    let mut out = Edited::default();
    if let Some(kind) = LinkKind::of(k.op) {
        let list = names.targets.of(kind);
        let choices: Vec<Choice> = list
            .iter()
            .map(|t| Choice::labelled(&t.key, t.label()))
            .collect();
        let at = list
            .iter()
            .position(|t| !k.link.is_empty() && t.key == k.link);
        let find = k.op == Op::FindByName;
        let picker = Picker {
            what: kind.word(),
            note: match kind {
                LinkKind::Screen => {
                    "Screen\nWhich of the screens from Menus and HUD this box shows or hides. It follows the screen when you rename it."
                }
                LinkKind::Button => {
                    "Button\nWhich button on your screens starts this box. It follows the button when you rename it."
                }
                LinkKind::Object if find => {
                    "Object\nThe first copy of this object, or pick Another name to find one thing by its own name, like Coin 12."
                }
                LinkKind::Object => {
                    "Object\nWhich Library object or model's copies this box lists. It follows the object when you rename it."
                }
            },
            new: find.then_some("Another name..."),
            must_exist: !find,
            empty: kind.where_made(),
            spot: None,
        };
        // Wrapped, so a new name's box goes under the list, not off the edge.
        ui.horizontal_wrapped(|ui| {
            ui.label(if find { "Object" } else { what });
            match picker.show(ui, ("logic_box_link", id), &k.name, at, &choices) {
                Some(Picked::At(i)) => {
                    links::pick(k, &list[i]);
                    out.changed = true;
                }
                Some(Picked::New(name)) => {
                    k.link.clear();
                    k.name = name;
                    out.changed = true;
                }
                None => {}
            }
        });
        return out;
    }
    let variable = what == "Variable";
    let (choices, picker): (Vec<Choice>, Picker) = match what {
        "Key" => (
            plain(&tf_logic::input::KEYS.map(str::to_owned)),
            Picker {
                what: "key",
                note: "Key\nWhich key on the keyboard. Mouse0, Mouse1 and Mouse2 are the mouse buttons.",
                new: None,
                must_exist: false,
                empty: "",
                spot: None,
            },
        ),
        "Axis" => (
            plain(&names.axes),
            Picker {
                what: "axis",
                note: "Axis\nOne of Unity's axes (Horizontal, Vertical, Mouse X, Mouse Y, Mouse ScrollWheel), or one of your own controls with negative keys, under Controls.",
                new: None,
                must_exist: true,
                empty: "",
                spot: None,
            },
        ),
        "Input button" => (
            plain(&names.input_buttons),
            Picker {
                what: "input button",
                note: "Input button\nOne of Unity's input buttons (Jump, Fire1, Fire2, Fire3, Submit, Cancel), or one of your own under Controls.",
                new: None,
                must_exist: true,
                empty: "",
                spot: None,
            },
        ),
        "Layer" => (
            plain(&names.layers),
            Picker {
                what: "layer",
                note: "Layer\nOne of your layers, named under Layers in the Logic list. A name that isn't one gives -1, as Unity's LayerMask.NameToLayer.",
                new: None,
                must_exist: true,
                empty: "",
                spot: None,
            },
        ),
        "Mode" => (
            tf_logic::ForceMode::ALL
                .iter()
                .map(|m| Choice::new(m.name()))
                .collect(),
            Picker {
                what: "mode",
                note: "Mode\nHow the force acts, as Unity's ForceMode: Force or Acceleration over one step, Impulse or VelocityChange at once.",
                new: None,
                must_exist: true,
                empty: "",
                spot: None,
            },
        ),
        // Phone buttons: what a phone's screen shows.
        "Button" => (
            plain(&tf_motion::BUTTONS.map(str::to_owned)),
            Picker {
                what: "phone button",
                note: "Button\nWhich button on the phone's screen.",
                new: None,
                must_exist: true,
                empty: "",
                spot: None,
            },
        ),
        "Effect" => (
            plain(&names.effects),
            Picker {
                what: "effect",
                note: "Effect\nThe scene's effect, made in Effects mode.",
                new: None,
                must_exist: false,
                empty: "This scene has no effect yet. Make one in Effects mode.",
                spot: None,
            },
        ),
        "Clip" => (
            plain(&names.clips),
            Picker {
                what: "clip",
                note: "Clip\nWhich of the character's clips, made in Characters and Rigging. On When an animation ends, none picked means any clip.",
                new: None,
                must_exist: false,
                empty: "The scene's character has no clips yet. Make them in Characters and Rigging.",
                spot: None,
            },
        ),
        "Scene" => (
            plain(&names.scenes),
            Picker {
                what: "scene",
                note: "Scene\nWhich scene file beside this one plays next, by its name. Save this scene first, then keep your levels in the same folder.",
                new: Some("Another name..."),
                must_exist: false,
                empty: "Save this scene, and keep your levels beside it, to pick them here.",
                spot: None,
            },
        ),
        "Message" => (
            plain(&names.messages),
            Picker {
                what: "message",
                note: "Message\nSend message and When a message arrives with the same message go together. Pick one from the list, or make a new one.",
                new: Some("New message..."),
                must_exist: false,
                empty: "",
                spot: None,
            },
        ),
        "Timer" => (
            plain(&names.timers),
            Picker {
                what: "timer",
                note: "Timer\nStart timer and When a timer ends with the same timer go together. Pick one from the list, or make a new one.",
                new: Some("New timer..."),
                must_exist: false,
                empty: "",
                spot: None,
            },
        ),
        _ if variable => (
            // A struct's field box names a struct, which screens never show.
            names
                .variables
                .iter()
                .chain(if k.op == Op::SetStructField {
                    &[][..]
                } else {
                    &names.screen_values
                })
                .cloned()
                .collect(),
            Picker {
                what: "variable",
                note: "Variable\nWhich of these rules' fields or local variables, or values on your screens, this box uses. Picking another changes this box only. New variable adds a field.",
                new: Some("New variable..."),
                must_exist: false,
                empty: "",
                spot: (k.op == Op::SetVariable).then_some(BOX_NAME_SPOT),
            },
        ),
        _ => return out,
    };
    // Wrapped, so a new name's box goes under the list, not off the edge.
    ui.horizontal_wrapped(|ui| {
        ui.label(what);
        let at = crate::pick_list::find(&choices, &k.name);
        match picker.show(ui, ("logic_box_name", id), &k.name, at, &choices) {
            Some(Picked::At(i)) => k.name = choices[i].value.clone(),
            Some(Picked::New(name)) => k.name = name,
            None => return,
        }
        out.changed = true;
        out.variable = variable;
    });
    out
}

/// The spot a walk outlines for a Set variable box's name.
pub(super) const BOX_NAME_SPOT: Spot = Spot::Named("logic.box_name");

/// A line under a variable list that says the box picked a variable that
/// isn't a field yet, so the next change adds it.
pub(super) fn new_field_hint(ui: &mut egui::Ui, k: &LogicNode, names: &Names) {
    if k.op.uses_variable()
        && k.op != Op::LocalVariable
        && !k.name.trim().is_empty()
        && !names.variables.iter().any(|c| c.value == k.name.trim())
    {
        ui.label(
            RichText::new(format!(
                "{} becomes a public float field. Change it under Fields.",
                k.name.trim()
            ))
            .weak(),
        );
    }
}
