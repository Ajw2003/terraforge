//! Logic tools: game rules in the same boxes and links a person uses.
//! Boxes are found by their titles in the Add a box list, pins by their
//! names on the box. An edit is checked whole before it lands, and is one
//! History step.

use super::look::parse_thing;
use super::{Tool, as_one_step};
use crate::app::EditorApp;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use tf_graph::{InPin, NodeId, OutPin};
use tf_logic::vocab::{Op, PinKind};
use tf_logic::{Behaviour, LogicNode, Value};

pub const TOOLS: [Tool; 5] = [
    Tool {
        name: "list_boxes",
        note: "Search the Add a box list, with the editor's rule: every word typed must be in \
a box's title, C# words, note or group (\"turn\", \"touch\", \"timer\", \"+=\"). Gives each \
box's title, what it does, where to use it, and its pins (name and type). With no search, \
gives every box's title by group.",
        args: search_args,
        call: list_boxes,
    },
    Tool {
        name: "read_logic",
        note: "The rules (behaviours) on a thing: their fields, every box with its number, \
title, name and values, every link, the same rules as C# (Show as C#), and any mistakes \
Logic finds. Placed Library objects share rules with every copy of the same object.",
        args: owner_args,
        call: read_logic,
    },
    Tool {
        name: "edit_logic",
        note: "Change a thing's rules in one step. `behaviour` is its name (made new if the \
thing has none by that name). `changes` run in order: {\"add\": box title, \"as\": a label \
for this call, \"name\": the box's name (key, variable, message...), \"values\": {pin: value}}, \
{\"link\": [box, output pin], \"to\": [box, input pin]}, {\"set\": box, \"name\"/\"values\"}, \
{\"unlink\": [box, input pin]}, {\"remove\": box}. A box is its number from read_logic or an \
\"as\" label; a pin is its name or number. If any change can't be made, nothing changes. \
Gives back the boxes and the mistakes Logic finds.",
        args: edit_args,
        call: edit_logic,
    },
    Tool {
        name: "set_public_value",
        note: "Change a public field of a thing's rules, as the Inspector does: the player's \
walkSpeed, a coin's points. read_logic or get_thing lists them.",
        args: value_args,
        call: set_public_value,
    },
    Tool {
        name: "check_logic",
        note: "The mistakes Logic finds in a thing's rules, in plain words, with the box each \
is on. Run it after edit_logic; play_test then shows what the rules do.",
        args: owner_args,
        call: check_logic,
    },
];

fn search_args() -> Json {
    json!({ "type": "object", "properties": { "search": { "type": "string" } } })
}

fn owner_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "id": { "type": "string", "description": "model:3, object:7 or player" },
            "behaviour": { "type": "string", "description": "One behaviour by name; all if not given" },
        },
        "required": ["id"],
    })
}

fn edit_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "id": { "type": "string" },
            "behaviour": { "type": "string" },
            "summary": { "type": "string", "description": "What the change does, for History: Spin and give a point" },
            "changes": { "type": "array", "items": { "type": "object" } },
        },
        "required": ["id", "behaviour", "changes"],
    })
}

fn value_args() -> Json {
    json!({
        "type": "object",
        "properties": { "id": { "type": "string" }, "name": { "type": "string" }, "value": {} },
        "required": ["id", "name", "value"],
    })
}

fn pins(list: &[tf_logic::node::PinInfo]) -> Vec<String> {
    list.iter()
        .map(|p| format!("{}: {}", p.name, p.kind.word()))
        .collect()
}

fn list_boxes(_: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let typed = args["search"].as_str().unwrap_or("").trim();
    let found = tf_logic::search::found(typed);
    if typed.is_empty() {
        let groups: Map<String, Json> = found
            .into_iter()
            .map(|(g, ops)| {
                (
                    g.word().to_string(),
                    json!(ops.iter().map(|o| o.word().title).collect::<Vec<_>>()),
                )
            })
            .collect();
        return Ok(
            json!({ "groups": groups, "note": "Search to see what each box does and its pins." }),
        );
    }
    let boxes: Vec<Json> = found
        .into_iter()
        .flat_map(|(_, ops)| ops)
        .take(25)
        .map(|op| {
            let w = op.word();
            let node = LogicNode::new(op);
            json!({
                "title": w.title,
                "group": w.group.word(),
                "csharp": w.csharp,
                "does": w.help,
                "use_when": op.use_when(),
                "name": w.named,
                "inputs": pins(&node.inputs()),
                "outputs": pins(&node.outputs()),
            })
        })
        .collect();
    if boxes.is_empty() {
        return Err(format!("No box fits {typed:?}. Try fewer or other words."));
    }
    Ok(json!({ "boxes": boxes }))
}

fn owner(app: &EditorApp, args: &Json) -> Result<String, String> {
    let t = parse_thing(app, args["id"].as_str().ok_or("Give the thing's id.")?)?;
    app.logic_owner_of(t)
        .ok_or_else(|| format!("{} can't have rules.", app.thing_name(t)))
}

fn value_json(v: &Option<Value>) -> Json {
    match v {
        None => Json::Null,
        Some(Value::Number(n)) => json!(n),
        Some(Value::Int(n)) => json!(n),
        Some(Value::Double(n)) => json!(n),
        Some(Value::YesNo(b)) => json!(b),
        Some(Value::Position(p)) => json!(p),
        Some(Value::Vector2(p)) => json!(p),
        Some(Value::Color(c)) => json!(c),
        Some(v) => json!(v.text()),
    }
}

/// One behaviour as boxes, links, C# and mistakes.
fn describe(b: &Behaviour) -> Json {
    if let Some(script) = &b.script {
        return json!({ "name": b.name, "written_in": "C#", "csharp": script });
    }
    let boxes: Vec<Json> = b
        .graph
        .nodes()
        .iter()
        .map(|n| {
            let k = &n.kind;
            let ins = k.inputs();
            let values: Map<String, Json> = ins
                .iter()
                .zip(&k.values)
                .filter(|(p, _)| p.kind != PinKind::Flow)
                .filter(|(p, _)| {
                    b.graph
                        .source(InPin {
                            node: n.id,
                            pin: index_of(&ins, &p.name),
                        })
                        .is_none()
                })
                .map(|(p, v)| (p.name.to_string(), value_json(v)))
                .collect();
            json!({
                "box": n.id.0,
                "title": k.op.word().title,
                "name": (!k.name.is_empty()).then_some(&k.name),
                "constant": k.constant.as_ref().map(|c| value_json(&Some(c.clone()))),
                "values": values,
                "inputs": ins.iter().map(|p| p.name.to_string()).collect::<Vec<_>>(),
                "outputs": k.outputs().iter().map(|p| p.name.to_string()).collect::<Vec<_>>(),
            })
        })
        .collect();
    let name_of = |pin: usize, id: NodeId, out: bool| -> String {
        b.graph
            .node(id)
            .and_then(|n| {
                if out {
                    n.kind.outputs().get(pin).map(|p| p.name.to_string())
                } else {
                    n.kind.inputs().get(pin).map(|p| p.name.to_string())
                }
            })
            .unwrap_or_else(|| pin.to_string())
    };
    let links: Vec<Json> = b
        .graph
        .links()
        .iter()
        .map(|l| {
            json!({
                "from": [l.from.node.0, name_of(l.from.pin, l.from.node, true)],
                "to": [l.to.node.0, name_of(l.to.pin, l.to.node, false)],
            })
        })
        .collect();
    json!({
        "name": b.name,
        "fields": b.fields.iter().map(|f| json!({
            "name": f.name, "type": b.type_name(f.kind), "start": f.start.text(),
            "public": f.public, "constant": f.constant, "shared": f.shared,
        })).collect::<Vec<_>>(),
        "boxes": boxes,
        "links": links,
        "csharp": tf_logic::csharp::text(b),
        "mistakes": mistakes(b),
    })
}

fn index_of(pins: &[tf_logic::node::PinInfo], name: &str) -> usize {
    pins.iter()
        .position(|p| p.name == name)
        .unwrap_or(usize::MAX)
}

fn mistakes(b: &Behaviour) -> Vec<Json> {
    tf_logic::check::check(b)
        .into_iter()
        .map(|i| json!({ "box": i.node.map(|n| n.0), "problem": i.message }))
        .collect()
}

fn chosen<'a>(list: &'a [Behaviour], args: &Json) -> Result<Vec<&'a Behaviour>, String> {
    match args["behaviour"].as_str() {
        None => Ok(list.iter().collect()),
        Some(name) => list
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(name.trim()))
            .map(|b| vec![b])
            .ok_or(format!(
                "There is no behaviour called {name:?}. These are: {}.",
                list.iter()
                    .map(|b| b.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
    }
}

fn read_logic(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let key = owner(app, args)?;
    let list = app
        .logic
        .behaviours
        .get(&key)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let behaviours: Vec<Json> = chosen(list, args)?.into_iter().map(describe).collect();
    Ok(json!({ "rules_key": key, "behaviours": behaviours }))
}

fn check_logic(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let key = owner(app, args)?;
    let list = app
        .logic
        .behaviours
        .get(&key)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let out: Vec<Json> = chosen(list, args)?
        .into_iter()
        .map(|b| json!({ "behaviour": b.name, "mistakes": mistakes(b) }))
        .collect();
    Ok(json!({ "checked": out }))
}

/// A box by its title, or "title (group)" when two boxes share a title.
fn op_named(title: &str) -> Result<Op, String> {
    let t = title.trim().to_lowercase();
    let hits: Vec<Op> = Op::ALL
        .iter()
        .copied()
        .filter(|o| {
            let w = o.word();
            w.title.to_lowercase() == t
                || format!("{} ({})", w.title, w.group.word()).to_lowercase() == t
        })
        .collect();
    match hits[..] {
        [op] => Ok(op),
        [] => Err(format!(
            "There is no box called {title:?}. list_boxes searches for one."
        )),
        _ => Err(format!(
            "More than one box is called {title:?}: say which, as {}.",
            hits.iter()
                .map(|o| format!("\"{} ({})\"", o.word().title, o.word().group.word()))
                .collect::<Vec<_>>()
                .join(" or ")
        )),
    }
}

/// A value for a pin of `kind`, from JSON.
fn to_value(kind: PinKind, j: &Json) -> Result<Value, String> {
    let num = || j.as_f64().ok_or(format!("{j} is not a number."));
    let list = |n: usize| -> Result<Vec<f32>, String> {
        let v: Vec<f32> = j
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_f64().map(|x| x as f32))
                    .collect()
            })
            .unwrap_or_default();
        if v.len() == n {
            Ok(v)
        } else {
            Err(format!("{j} is not {n} numbers."))
        }
    };
    Ok(match kind {
        PinKind::Number => Value::Number(num()? as f32),
        PinKind::Double => Value::Double(num()?),
        PinKind::Int => {
            let n = num()?;
            if n.fract() != 0.0 || n.abs() > i32::MAX as f64 {
                return Err(format!("{j} is not a whole number (an int)."));
            }
            Value::Int(n as i32)
        }
        PinKind::YesNo => Value::YesNo(j.as_bool().ok_or(format!("{j} is not true or false."))?),
        PinKind::Text => Value::Text(j.as_str().map_or_else(|| j.to_string(), str::to_string)),
        PinKind::Char => {
            let s = j.as_str().unwrap_or_default();
            let mut c = s.chars();
            match (c.next(), c.next()) {
                (Some(ch), None) => Value::Char(ch),
                _ => return Err(format!("{j} is not one letter (a char).")),
            }
        }
        PinKind::Position => {
            let v = list(3)?;
            Value::Position([v[0], v[1], v[2]])
        }
        PinKind::Vector2 => {
            let v = list(2)?;
            Value::Vector2([v[0], v[1]])
        }
        PinKind::Color => {
            let v = list(4).or_else(|_| {
                list(3).map(|mut v| {
                    v.push(1.0);
                    v
                })
            })?;
            Value::Color([v[0], v[1], v[2], v[3]])
        }
        // Whatever type the box works with: take the JSON's own type.
        PinKind::Same | PinKind::Item => match j {
            Json::Bool(b) => Value::YesNo(*b),
            Json::String(s) => Value::Text(s.clone()),
            _ => Value::Number(num()? as f32),
        },
        // shortcut: things, lists, enums and structs come from links only;
        // give them typed values when an agent needs them.
        k => {
            return Err(format!(
                "A {} value can't be typed in; link a box that gives one.",
                k.word()
            ));
        }
    })
}

/// A box reference: its number, or a label given with "as" in this call.
fn box_ref(v: &Json, labels: &BTreeMap<String, NodeId>, b: &Behaviour) -> Result<NodeId, String> {
    let id = match v {
        Json::Number(n) => NodeId(n.as_u64().ok_or(format!("{v} is not a box number."))?),
        Json::String(s) => match labels.get(s) {
            Some(id) => *id,
            None => match s.trim().parse::<u64>() {
                Ok(n) => NodeId(n),
                Err(_) => return Err(format!("No box was added \"as\" {s:?} in this call.")),
            },
        },
        _ => {
            return Err(format!(
                "{v} is not a box: give its number or its \"as\" label."
            ));
        }
    };
    b.graph
        .node(id)
        .map(|_| id)
        .ok_or(format!("There is no box {} in {}.", id.0, b.name))
}

fn pin_index(pins: &[tf_logic::node::PinInfo], v: &Json, what: &str) -> Result<usize, String> {
    if let Some(n) = v.as_u64() {
        return (n as usize)
            .lt(&pins.len())
            .then_some(n as usize)
            .ok_or(format!("That box has no {what} pin {n}."));
    }
    let name = v.as_str().unwrap_or_default().trim().to_lowercase();
    pins.iter()
        .position(|p| p.name.to_lowercase() == name)
        .ok_or(format!(
            "That box has no {what} pin {v}. Its {what} pins: {}.",
            pins.iter()
                .map(|p| p.name.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))
}

/// [box, pin] from JSON.
fn box_and_pin(
    v: &Json,
    labels: &BTreeMap<String, NodeId>,
    b: &Behaviour,
    out: bool,
) -> Result<(NodeId, usize), String> {
    let pair = v
        .as_array()
        .filter(|a| a.len() == 2)
        .ok_or(format!("{v} is not [box, pin]."))?;
    let id = box_ref(&pair[0], labels, b)?;
    let node = &b.graph.node(id).expect("checked").kind;
    let pin = if out {
        pin_index(&node.outputs(), &pair[1], "output")?
    } else {
        pin_index(&node.inputs(), &pair[1], "input")?
    };
    Ok((id, pin))
}

/// A box's name and typed values.
fn set_box(node: &mut LogicNode, change: &Json) -> Result<(), String> {
    if let Some(name) = change.get("name").and_then(Json::as_str) {
        if node.op.word().named.is_none() && !node.op.has_constant() {
            return Err(format!("{} has no name to set.", node.op.word().title));
        }
        node.name = name.to_string();
    }
    if let Some(values) = change.get("values").and_then(Json::as_object) {
        let ins = node.inputs();
        for (pin, v) in values {
            let i = pin_index(&ins, &json!(pin), "input")?;
            if ins[i].kind == PinKind::Flow {
                return Err(format!("{pin} is a flow pin: link it instead."));
            }
            node.values[i] = Some(to_value(ins[i].kind, v)?);
        }
    }
    if let Some(c) = change.get("constant") {
        let kind = node
            .outputs()
            .first()
            .map(|p| p.kind)
            .ok_or("That box holds no value.")?;
        if !node.op.has_constant() {
            return Err(format!(
                "{} holds no value of its own; set its input pins with values.",
                node.op.word().title
            ));
        }
        node.constant = Some(to_value(kind, c)?);
    }
    Ok(())
}

/// Apply every change to `b`, or say which one couldn't be made.
fn apply(b: &mut Behaviour, changes: &[Json]) -> Result<(usize, usize, usize), String> {
    let mut labels = BTreeMap::new();
    let (mut added, mut linked, mut removed) = (0, 0, 0);
    let bottom = b
        .graph
        .nodes()
        .iter()
        .map(|n| n.pos[1])
        .fold(f32::MIN, f32::max);
    let start_y = if bottom == f32::MIN {
        40.0
    } else {
        bottom + 160.0
    };
    for (i, c) in changes.iter().enumerate() {
        let step = |e: String| format!("Change {} ({c}): {e}", i + 1);
        if let Some(title) = c.get("add").and_then(Json::as_str) {
            let op = op_named(title).map_err(step)?;
            let mut node = LogicNode::new(op);
            set_box(&mut node, c).map_err(step)?;
            // New boxes go in a row below what is there, so no box hides another.
            let id = b.graph.add(node, [40.0 + added as f32 * 240.0, start_y]);
            if let Some(label) = c.get("as").and_then(Json::as_str) {
                labels.insert(label.to_string(), id);
            }
            added += 1;
        } else if let Some(from) = c.get("link") {
            let (fid, fpin) = box_and_pin(from, &labels, b, true).map_err(step)?;
            let to = c
                .get("to")
                .ok_or("A link needs \"to\": [box, input pin].".to_string())
                .map_err(step)?;
            let (tid, tpin) = box_and_pin(to, &labels, b, false).map_err(step)?;
            b.graph
                .connect(
                    OutPin {
                        node: fid,
                        pin: fpin,
                    },
                    InPin {
                        node: tid,
                        pin: tpin,
                    },
                )
                .map_err(|e| step(e.message().into()))?;
            linked += 1;
        } else if let Some(target) = c.get("set") {
            let id = box_ref(target, &labels, b).map_err(step)?;
            set_box(&mut b.graph.node_mut(id).expect("checked").kind, c).map_err(step)?;
        } else if let Some(pin) = c.get("unlink") {
            let (id, p) = box_and_pin(pin, &labels, b, false).map_err(step)?;
            if !b.graph.disconnect(InPin { node: id, pin: p }) {
                return Err(step("nothing is linked to that pin.".into()));
            }
        } else if let Some(target) = c.get("remove") {
            let id = box_ref(target, &labels, b).map_err(step)?;
            b.graph.remove(id);
            removed += 1;
        } else {
            return Err(step("say add, link, set, unlink or remove.".into()));
        }
    }
    Ok((added, linked, removed))
}

fn edit_logic(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let key = owner(app, args)?;
    let name = args["behaviour"]
        .as_str()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .ok_or("Give the behaviour's name.")?;
    let changes = args["changes"].as_array().ok_or("Give changes: a list.")?;
    app.flush_logic_edits();
    let list = app.logic.behaviours.get(&key).cloned().unwrap_or_default();
    let at = list.iter().position(|b| b.name.eq_ignore_ascii_case(name));
    let mut b = at.map_or_else(|| Behaviour::new(name), |i| list[i].clone());
    if b.script.is_some() {
        return Err(format!("{name} is written in C#, not boxes."));
    }
    let was_empty = b.graph.nodes().is_empty();
    let (added, linked, removed) = apply(&mut b, changes)?;
    b.declare_missing();
    b.sync_boxes();
    if was_empty && added > 0 {
        tf_graph::auto_arrange(
            &mut b.graph,
            crate::graph_view::node_size,
            tf_graph::ArrangeSpacing::default(),
            None,
        );
    }
    let summary = args["summary"].as_str().map_or_else(
        || format!("{name}: {added} boxes added, {linked} links, {removed} removed"),
        str::to_string,
    );
    let shown = describe(&b);
    as_one_step(app, &format!("Logic: {summary}"), |app| {
        let list = app.logic.behaviours.entry(key.clone()).or_default();
        match at {
            Some(i) => list[i] = b,
            None => list.push(b),
        }
        app.logic.label("Changed game rules");
        app.flush_logic_edits();
        Ok(json!({ "behaviour": shown }))
    })
}

fn set_public_value(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let key = owner(app, args)?;
    let field = args["name"]
        .as_str()
        .ok_or("Give the field's name.")?
        .trim()
        .to_string();
    app.flush_logic_edits();
    let list = app
        .logic
        .behaviours
        .get_mut(&key)
        .ok_or("That thing has no rules.")?;
    let (b, f) = list
        .iter_mut()
        .enumerate()
        .find_map(|(bi, b)| {
            b.fields
                .iter()
                .position(|f| f.public && f.name.eq_ignore_ascii_case(&field))
                .map(|fi| (bi, fi))
        })
        .ok_or(format!(
            "No public field is called {field:?} on that thing."
        ))?;
    let kind = list[b].fields[f].kind;
    let value = to_value(kind, &args["value"])?;
    list[b].fields[f].start = value;
    let shown = list[b].fields[f].start.text();
    let fname = list[b].fields[f].name.clone();
    as_one_step(app, &format!("Set {fname} to {shown}"), |app| {
        app.logic.label("Set a value");
        app.flush_logic_edits();
        Ok(json!({ "field": fname, "value": shown }))
    })
}
