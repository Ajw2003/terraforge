//! Build tools: add, change, delete and group things, and save prefabs.
//! Each call is one History step (`as_one_step`), made by the same editor
//! code the buttons run.

use super::look::{parse_thing, thing_id};
use super::{Tool, as_one_step, read_spot};
use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::scene_groups::Member;
use crate::things::{Thing, UndoPart};
use serde_json::{Value as Json, json};
use tf_core::glam::{EulerRot, Quat, Vec3};
use tf_model::Primitive;

pub const TOOLS: [Tool; 5] = [
    Tool {
        name: "add_object",
        note: "Add something to the scene: a shape (Cube, Plane, Cylinder, Ball and the other \
shapes in Model mode), a Library object by its key or name (list_library), or a copy of a \
prefab (prefab:2 or its name). It stands on the ground at `at` [x, z], or in the middle of \
the view. Gives back the new thing's id.",
        args: add_args,
        call: add_object,
    },
    Tool {
        name: "change_thing",
        note: "Change one thing: move it (position [x, z] keeps it on the ground, [x, y, z] \
puts it there), turn it (turn_degrees, one number turns it around the up axis), size it, \
rename it, hide or show it, or change its physics (the same names get_thing gives). Only \
what you give changes.",
        args: change_args,
        call: change_thing,
    },
    Tool {
        name: "delete_things",
        note: "Remove things from the scene by their ids. The player can't be removed.",
        args: ids_args,
        call: delete_things,
    },
    Tool {
        name: "group_things",
        note: "Put things in a new group, as the scene list's Group does, so they pick and \
move together. Gives back the group's id. Give a name, or one is made from what it holds.",
        args: group_args,
        call: group_things,
    },
    Tool {
        name: "save_prefab",
        note: "Save a thing or a group (group:4) as a prefab in the prefab drawer, down to its \
rules and physics, so copies can be placed with add_object. The prefab is a file in the \
prefabs folder, shared by every scene; it is not an undo step.",
        args: prefab_args,
        call: save_prefab,
    },
];

fn add_args() -> Json {
    json!({
        "type": "object",
        "properties": {
            "what": { "type": "string", "description": "A shape name (Cube), a Library key or name, or prefab:2" },
            "name": { "type": "string", "description": "A name for a new shape" },
            "at": { "type": "array", "items": { "type": "number" }, "description": "[x, z] on the ground, or [x, y, z]" },
        },
        "required": ["what"],
    })
}

fn change_args() -> Json {
    let three = json!({ "type": "array", "items": { "type": "number" } });
    json!({
        "type": "object",
        "properties": {
            "id": { "type": "string" },
            "position": three,
            "turn_degrees": { "description": "[x, y, z] degrees, or one number around the up axis" },
            "size": { "description": "One number, or [x, y, z] (models only)" },
            "name": { "type": "string" },
            "shown": { "type": "boolean" },
            "physics": { "type": "object", "description": "Physics values to change, named as get_thing gives them" },
        },
        "required": ["id"],
    })
}

fn ids_args() -> Json {
    json!({
        "type": "object",
        "properties": { "ids": { "type": "array", "items": { "type": "string" } } },
        "required": ["ids"],
    })
}

fn group_args() -> Json {
    json!({
        "type": "object",
        "properties": { "ids": { "type": "array", "items": { "type": "string" } }, "name": { "type": "string" } },
        "required": ["ids"],
    })
}

fn prefab_args() -> Json {
    json!({
        "type": "object",
        "properties": { "id": { "type": "string", "description": "A thing's id or group:4" } },
        "required": ["id"],
    })
}

fn text<'a>(args: &'a Json, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Json::as_str)
}

/// The editor's answer when a step it was asked for didn't happen.
fn unchanged(app: &EditorApp, since: u64) -> Result<(), String> {
    if app.history.newest_id() == since {
        Err(app.message.clone())
    } else {
        Ok(())
    }
}

fn add_object(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let what =
        text(args, "what").ok_or("Say what to add: a shape, a Library object or a prefab.")?;
    let at = args.get("at").map(|v| read_spot(app, v)).transpose()?;
    let low = what.trim().to_lowercase();
    let prefab = low
        .strip_prefix("prefab:")
        .and_then(|n| n.trim().parse::<u64>().ok())
        .filter(|id| app.prefabs.get(*id).is_some());
    let shape = Primitive::presets().into_iter().find(|(n, _)| {
        n.to_lowercase() == low || n.to_lowercase().split(' ').next() == Some(low.as_str())
    });
    let object = app
        .scatter
        .library
        .iter()
        .find(|a| a.key.to_lowercase() == low || a.name.to_lowercase() == low)
        .map(|a| (a.id, a.name.clone()));
    let named_prefab = app
        .prefabs
        .list
        .iter()
        .find(|p| p.name.to_lowercase() == low)
        .map(|p| p.id);
    if let Some((shape_name, prim)) = prefab.is_none().then_some(shape).flatten() {
        let name = text(args, "name").unwrap_or(shape_name).to_string();
        return as_one_step(app, &format!("Added {name}"), |app| {
            let since = app.history.newest_id();
            app.add_shape(&name, prim);
            unchanged(app, since)?;
            let id = app
                .models
                .doc
                .active
                .ok_or("The new shape wasn't picked.")?;
            if let Some(at) = at {
                app.model_step("Moved it", |doc| {
                    let m = doc.list.get_mut(id).ok_or("The new shape is gone.")?;
                    let lift = m
                        .mesh
                        .bounds()
                        .map_or(0.0, |(lo, _)| -lo.y * m.transform.scale.y);
                    m.transform.translation = at + Vec3::Y * lift;
                    Ok(())
                });
            }
            Ok(
                json!({ "added": thing_id(Thing::Model(id)), "name": app.thing_name(Thing::Model(id)) }),
            )
        });
    }
    if let Some((asset, name)) = prefab.is_none().then_some(object).flatten() {
        let spot = at.unwrap_or_else(|| app.view_middle_on_ground());
        return as_one_step(app, &format!("Placed {name}"), |app| {
            let before = app.scatter.placements.clone();
            let ids = app.scatter.placements.extend([tf_scatter::Instance {
                id: 0,
                object: asset.0,
                x: spot.x,
                z: spot.z,
                sink: app.terrain.sample(spot.x, spot.z) - spot.y,
                yaw: 0.0,
                follow_slope: 0.0,
                scale: 1.0,
            }]);
            app.scatter.objects_dirty = true;
            app.history
                .push(format!("Placed {name}"), Snapshot::objects(before));
            let id = ids.first().copied().ok_or("The object wasn't placed.")?;
            Ok(json!({ "added": thing_id(Thing::Object(id)), "name": name }))
        });
    }
    if let Some(id) = prefab.or(named_prefab) {
        let spot = at.unwrap_or_else(|| app.view_middle_on_ground());
        let name = app
            .prefabs
            .get(id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        return as_one_step(app, &format!("Placed {name}"), |app| {
            let since = app.history.newest_id();
            let group = app.place_prefab(id, spot);
            unchanged(app, since)?;
            Ok(json!({
                "added": group.map(|g| format!("group:{g}")),
                "name": name,
                "note": app.message,
            }))
        });
    }
    Err(format!(
        "Nothing is called {what:?}. Shapes: {}. Library objects and prefabs: list_library.",
        Primitive::presets()
            .iter()
            .map(|(n, _)| *n)
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

fn numbers(v: &Json) -> Option<Vec<f32>> {
    match v {
        Json::Number(n) => Some(vec![n.as_f64()? as f32]),
        Json::Array(a) => a.iter().map(|x| x.as_f64().map(|x| x as f32)).collect(),
        _ => None,
    }
}

fn change_thing(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let t = parse_thing(app, text(args, "id").ok_or("Give the thing's id.")?)?;
    let old = app
        .thing_place(t)
        .ok_or("That thing has no place in the world.")?;
    let moves = app.thing_moves(t);
    let mut place = old;
    if let Some(v) = args.get("position") {
        if !moves.moves {
            return Err(format!("{} can't move.", app.thing_name(t)));
        }
        place.position = read_spot(app, v)?;
    }
    if let Some(v) = args.get("turn_degrees") {
        let d = numbers(v).ok_or("turn_degrees is one number or [x, y, z].")?;
        place.turn = match d[..] {
            [y] => Quat::from_rotation_y(y.to_radians()),
            [x, y, z] if moves.turns_freely => Quat::from_euler(
                EulerRot::YXZ,
                y.to_radians(),
                x.to_radians(),
                z.to_radians(),
            ),
            [_, y, _] => Quat::from_rotation_y(y.to_radians()),
            _ => return Err("turn_degrees is one number or [x, y, z].".into()),
        };
        if !moves.turns {
            return Err(format!("{} can't turn.", app.thing_name(t)));
        }
    }
    if let Some(v) = args.get("size") {
        let s = numbers(v).ok_or("size is one number or [x, y, z].")?;
        place.size = match s[..] {
            [s] => Vec3::splat(s),
            [x, y, z] if moves.resizes_per_axis => Vec3::new(x, y, z),
            [x, ..] => Vec3::splat(x),
            _ => return Err("size is one number or [x, y, z].".into()),
        };
        if !moves.resizes || place.size.min_element() <= 0.0 {
            return Err(format!("{} can't take that size.", app.thing_name(t)));
        }
    }
    // Physics is worked out first, so a wrong value changes nothing at all.
    let physics = match args.get("physics").and_then(Json::as_object) {
        None => None,
        Some(changes) => {
            let key = app
                .logic_owner_of(t)
                .filter(|_| !matches!(t, Thing::Character | Thing::Sound(_)))
                .ok_or(format!("{} has no physics.", app.thing_name(t)))?;
            let mut value =
                serde_json::to_value(app.physics.by_key.get(&key).copied().unwrap_or_default())
                    .map_err(|e| e.to_string())?;
            for (k, v) in changes {
                if value.get(k).is_none() {
                    return Err(format!(
                        "Physics has no value called {k}. get_thing lists them."
                    ));
                }
                value[k] = v.clone();
            }
            let settings: tf_physics::Settings = serde_json::from_value(value)
                .map_err(|e| format!("Those physics values don't fit: {e}."))?;
            Some((key, settings))
        }
    };
    let name = app.thing_name(t);
    as_one_step(app, &format!("Changed {name}"), |app| {
        if place != old {
            match t {
                Thing::Model(id) => app.model_step("Moved", |doc| {
                    let m = doc.list.get_mut(id).ok_or("It is gone.")?;
                    m.transform.translation = place.position;
                    m.transform.rotation = place.turn.normalize();
                    m.transform.scale = place.size;
                    Ok(())
                }),
                _ => {
                    let before = match app.thing_undo_part(t) {
                        UndoPart::Objects => Snapshot::objects(app.scatter.placements.clone()),
                        UndoPart::Sound => Snapshot::sound(app.sound.doc.clone()),
                        _ => Snapshot::characters(app.chars.doc.clone()),
                    };
                    app.set_thing_place(t, place);
                    app.history.push("Moved", before);
                }
            }
        }
        if let Some(new) = text(args, "name") {
            match t {
                Thing::Model(id) => app.rename_model(id, new),
                Thing::Sound(id) => {
                    let before = Snapshot::sound(app.sound.doc.clone());
                    if let Some(s) = app.sound.doc.source_mut(id) {
                        s.name = new.trim().to_string();
                        app.history.push("Renamed", before);
                    }
                }
                _ => {
                    return Err(format!(
                        "{name} takes its name from the Library or the player, so it can't be renamed."
                    ));
                }
            }
        }
        if let Some(shown) = args.get("shown").and_then(Json::as_bool) {
            app.model_step("Shown", |doc| match t {
                Thing::Model(id) => {
                    doc.list.get_mut(id).ok_or("It is gone.")?.visible = shown;
                    Ok(())
                }
                Thing::Object(id) => doc.groups.set_hidden(Member::Object(id), !shown),
                Thing::Sound(id) => doc.groups.set_hidden(Member::Sound(id), !shown),
                _ => Err("The player is always there.".into()),
            });
        }
        if let Some((key, settings)) = physics {
            let before = app.physics.by_key.clone();
            app.physics.by_key.insert(key, settings);
            app.history.push("Physics", Snapshot::physics(before));
        }
        Ok(json!({ "changed": thing_id(t), "now": super::look::describe(app, t) }))
    })
}

fn parse_all(app: &EditorApp, args: &Json) -> Result<Vec<Thing>, String> {
    let ids = args["ids"]
        .as_array()
        .ok_or("Give ids: a list such as [\"model:3\"].")?;
    ids.iter()
        .map(|v| parse_thing(app, v.as_str().unwrap_or_default()))
        .collect()
}

fn delete_things(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let things = parse_all(app, args)?;
    if things.contains(&Thing::Character) {
        return Err("The player can't be removed.".into());
    }
    let names: Vec<String> = things.iter().map(|t| app.thing_name(*t)).collect();
    as_one_step(app, &format!("Deleted {}", names.join(", ")), |app| {
        for t in &things {
            app.delete_thing(*t);
        }
        Ok(json!({ "deleted": things.iter().map(|t| thing_id(*t)).collect::<Vec<_>>() }))
    })
}

fn group_things(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let things = parse_all(app, args)?;
    if things.is_empty() || things.contains(&Thing::Character) {
        return Err(
            "Give models, objects or sounds to group. The player can't go in a group.".into(),
        );
    }
    as_one_step(app, "Grouped things", |app| {
        app.pick_nothing();
        for t in &things {
            app.pick_thing(Some(*t), true, false);
        }
        let since = app.history.newest_id();
        app.group_picked();
        unchanged(app, since)?;
        let g = app
            .models
            .doc
            .picked_group
            .ok_or("The group wasn't made.")?;
        if let Some(name) = text(args, "name") {
            app.rename_group(g, name);
        }
        let label = format!("Grouped as {}", app.group_name(g));
        Ok(json!({ "group": format!("group:{g}"), "name": app.group_name(g), "label": label }))
    })
    .inspect(|v| {
        if let Some(l) = v["label"].as_str() {
            app.history.relabel_last(format!("AI: {l}"));
        }
    })
}

fn save_prefab(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let id = text(args, "id").ok_or("Give a thing's id or group:4.")?;
    let group = id
        .trim()
        .strip_prefix("group:")
        .map(|n| {
            n.trim()
                .parse::<u64>()
                .map_err(|_| format!("{id:?} is not a group id."))
        })
        .transpose()?;
    let thing = match group {
        Some(g) if app.models.doc.groups.get(g).is_none() => {
            return Err(format!("There is no group {id}."));
        }
        Some(_) => None,
        None => Some(parse_thing(app, id)?),
    };
    if let Some(t) = thing {
        // Saving a thing saves what is picked, so pick it alone first.
        let name = app.thing_name(t);
        as_one_step(app, &format!("Picked {name} to save as a prefab"), |app| {
            app.pick_thing(Some(t), false, false);
            Ok(Json::Null)
        })?;
    }
    let count = app.prefabs.list.len();
    app.save_as_prefab(group);
    let p = app
        .prefabs
        .list
        .iter()
        .max_by_key(|p| p.id)
        .filter(|_| app.prefabs.list.len() > count)
        .ok_or_else(|| app.message.clone())?;
    Ok(json!({ "prefab": format!("prefab:{}", p.id), "name": p.name, "holds": p.describe() }))
}
