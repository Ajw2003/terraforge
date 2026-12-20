//! Reaching other behaviours: Field of and Set field of name a behaviour by
//! its C# class and one of its public fields, as
//! `other.Get<Enemy>().health` does in C#. A box only knows its own graph,
//! so the field's type and whether it is shared are copied onto the box
//! here, from the whole scene's behaviours.

use crate::check::Issue;
use crate::node::{Behaviour, Behaviours, Field};
use crate::vocab::{Op, PinKind};

/// A box that reaches into another behaviour.
pub fn reaches_out(op: Op) -> bool {
    matches!(op, Op::FieldOf | Op::SetFieldOf)
}

/// Every behaviour in the scene with this C# class name.
pub fn classes<'a>(all: &'a Behaviours, class: &str) -> impl Iterator<Item = &'a Behaviour> + 'a {
    let class = class.trim().to_owned();
    all.values().flatten().filter(move |b| b.class() == class)
}

/// The field `class.field` names, when the scene's behaviours of that class
/// agree on it.
pub fn field<'a>(all: &'a Behaviours, class: &str, name: &str) -> Result<&'a Field, String> {
    let class = class.trim();
    let name = name.trim();
    if class.is_empty() || name.is_empty() {
        return Err("Pick a behaviour and one of its fields in the Inspector.".into());
    }
    let found: Vec<&Behaviour> = classes(all, class).collect();
    let Some(first) = found.first() else {
        return Err(format!(
            "There is no behaviour called {class} in this scene."
        ));
    };
    if first.script.is_some() {
        return Err(format!(
            "{class} is a C# script. Boxes reach the fields of graph behaviours; a C# script reaches it with Get<{class}>()."
        ));
    }
    let mut kinds = found
        .iter()
        .map(|b| b.fields.iter().find(|f| f.name.trim() == name));
    let Some(Some(f)) = kinds.next() else {
        return Err(format!("{class} has no field called {name}."));
    };
    if kinds.any(|g| g.is_none_or(|g| g.kind != f.kind || g.shared != f.shared)) {
        return Err(format!(
            "More than one behaviour is called {class}, and their {name} fields differ. Rename one: C# needs each class to have its own name."
        ));
    }
    if !f.public {
        return Err(format!(
            "{name} is private in {class}. Tick Public on it: C# lets other classes reach only public fields."
        ));
    }
    if matches!(f.kind, PinKind::Enum(_) | PinKind::Struct(_)) {
        return Err(format!(
            "{name} is one of {class}'s own types, which only {class} knows. Reach it from inside {class}, or keep it in a field of a built-in type."
        ));
    }
    Ok(f)
}

/// Copy each Field of and Set field of box's field type and sharing from
/// the behaviour it names, so typing, Show as C# and play all see them.
/// Call after loading, after any edit, and when play starts.
pub fn link_scene(all: &mut Behaviours) {
    // (owner key, behaviour, box, the field's type and whether it is shared)
    type Found = (String, usize, tf_graph::NodeId, Option<(PinKind, bool)>);
    let mut found: Vec<Found> = Vec::new();
    for (key, list) in all.iter() {
        for (i, b) in list.iter().enumerate() {
            for n in b.graph.nodes() {
                if reaches_out(n.kind.op) {
                    let f = field(all, &n.kind.name, &n.kind.member)
                        .ok()
                        // A const is static in C# too: Enemy.MaxHealth.
                        .map(|f| (f.kind, f.shared || f.constant));
                    found.push((key.clone(), i, n.id, f));
                }
            }
        }
    }
    for (key, i, id, f) in found {
        let Some(n) = all
            .get_mut(&key)
            .and_then(|l| l.get_mut(i))
            .and_then(|b| b.graph.node_mut(id))
        else {
            continue;
        };
        n.kind.ty = f.map(|(k, _)| k);
        n.kind.shared = f.is_some_and(|(_, s)| s);
    }
}

/// What stops a behaviour's Field of and Set field of boxes working, with
/// the box each is on.
pub fn scene_issues(all: &Behaviours, b: &Behaviour) -> Vec<Issue> {
    let mut out = Vec::new();
    for n in b.graph.nodes() {
        if !reaches_out(n.kind.op) {
            continue;
        }
        match field(all, &n.kind.name, &n.kind.member) {
            Err(message) => out.push(Issue {
                node: Some(n.id),
                message,
            }),
            Ok(f) if n.kind.op == Op::SetFieldOf && f.constant => out.push(Issue {
                node: Some(n.id),
                message: format!(
                    "{} is a constant in {}, so it can't be set.",
                    f.name.trim(),
                    n.kind.name.trim()
                ),
            }),
            Ok(_) => {}
        }
    }
    out
}
