//! Look tools: what is in the scene, before anything changes. None of
//! them touch the scene or the History.

use super::Tool;
use crate::app::EditorApp;
use crate::scene_groups::Member;
use crate::things::Thing;
use serde_json::{Value as Json, json};
use tf_core::glam::{EulerRot, Vec3};

pub const TOOLS: [Tool; 3] = [
    Tool {
        name: "scene_overview",
        note: "Everything in the scene in one list: the terrain, the player, models, placed \
Library objects, sounds, groups, game screens and which things have rules (Logic). Start \
here, so you know what is there before you change anything.",
        args: no_args,
        call: scene_overview,
    },
    Tool {
        name: "get_thing",
        note: "One thing in full: where it is, how it is turned and sized, whether it is shown, \
its group, its physics and the public values of its rules (Logic). Give its id from \
scene_overview, such as model:3, object:7, sound:2 or player.",
        args: thing_arg,
        call: get_thing,
    },
    Tool {
        name: "list_library",
        note: "What can be placed: the Library's objects (trees, rocks, your imported models) \
and the prefabs in the prefab drawer, each with a one-line note.",
        args: no_args,
        call: list_library,
    },
];

fn no_args() -> Json {
    json!({ "type": "object", "properties": {} })
}

fn thing_arg() -> Json {
    json!({
        "type": "object",
        "properties": { "id": { "type": "string", "description": "model:3, object:7, sound:2 or player" } },
        "required": ["id"],
    })
}

/// A thing's id as the agent writes it.
pub fn thing_id(t: Thing) -> String {
    match t {
        Thing::Model(id) => format!("model:{id}"),
        Thing::Object(id) => format!("object:{id}"),
        Thing::Sound(id) => format!("sound:{id}"),
        Thing::Character => "player".into(),
        Thing::Bone(b) => format!("bone:{b}"),
    }
}

/// The thing an id names, if it is in the scene.
pub fn parse_thing(app: &EditorApp, id: &str) -> Result<Thing, String> {
    let id = id.trim();
    let num = |rest: &str| rest.trim().parse::<u64>().ok();
    let t = match id.split_once(':') {
        _ if id.eq_ignore_ascii_case("player") => Some(Thing::Character),
        Some(("model", n)) => num(n).map(Thing::Model),
        Some(("object", n)) => num(n).map(Thing::Object),
        Some(("sound", n)) => num(n).map(Thing::Sound),
        _ => None,
    };
    match t {
        Some(t) if app.thing_exists(t) => Ok(t),
        Some(_) => Err(format!(
            "There is nothing with the id {id} in the scene. scene_overview lists what there is."
        )),
        None => Err(format!(
            "{id:?} is not an id. Ids look like model:3, object:7, sound:2 or player."
        )),
    }
}

/// Millimetres are enough, and f64 keeps the JSON free of f32 noise.
fn round(v: f32) -> f64 {
    (f64::from(v) * 1000.0).round() / 1000.0
}

fn vec(v: Vec3) -> Json {
    json!([round(v.x), round(v.y), round(v.z)])
}

fn group_of(app: &EditorApp, m: Member) -> Option<String> {
    app.models
        .doc
        .groups
        .holder(m)
        .map(|g| format!("group:{g}"))
}

/// Names of the rules (behaviours) on a Logic owner.
fn rules_on(app: &EditorApp, owner: &str) -> Vec<String> {
    app.logic
        .behaviours
        .get(owner)
        .map(|bs| bs.iter().map(|b| b.name.clone()).collect())
        .unwrap_or_default()
}

fn position(app: &EditorApp, t: Thing) -> Json {
    app.thing_place(t).map_or(Json::Null, |p| vec(p.position))
}

fn scene_overview(app: &mut EditorApp, _: &Json) -> Result<Json, String> {
    let app = &*app;
    let doc = &app.models.doc;
    let models: Vec<Json> = doc
        .list
        .models
        .iter()
        .map(|m| {
            let t = Thing::Model(m.id);
            json!({
                "id": thing_id(t),
                "name": m.name,
                "position": position(app, t),
                "shown": m.visible,
                "group": group_of(app, Member::Model(m.id)),
                "rules": rules_on(app, &crate::physics_ui::model_key(m.id)),
            })
        })
        .collect();
    let objects: Vec<Json> = app
        .scatter
        .placements
        .iter()
        .map(|i| {
            let t = Thing::Object(i.id);
            json!({
                "id": thing_id(t),
                "name": app.thing_name(t),
                "position": position(app, t),
                "shown": !doc.groups.hidden.contains(&Member::Object(i.id)),
                "group": group_of(app, Member::Object(i.id)),
                "rules": app.logic_owner_of(t).map(|o| rules_on(app, &o)).unwrap_or_default(),
            })
        })
        .collect();
    let sounds: Vec<Json> = app
        .sound
        .doc
        .sources
        .iter()
        .map(|s| {
            json!({
                "id": thing_id(Thing::Sound(s.id)),
                "name": s.name,
                "position": vec(s.position),
                "shown": !doc.groups.hidden.contains(&Member::Sound(s.id)),
                "group": group_of(app, Member::Sound(s.id)),
            })
        })
        .collect();
    let groups: Vec<Json> = doc
        .groups
        .groups
        .iter()
        .map(|g| {
            json!({
                "id": format!("group:{}", g.id),
                "name": g.name,
                "shown": g.shown,
                "holds": g.members.iter().map(|m| member_id(*m)).collect::<Vec<_>>(),
                "prefab": g.prefab.and_then(|p| app.prefabs.get(p)).map(|p| p.name.clone()),
            })
        })
        .collect();
    let size = app.terrain.size();
    Ok(json!({
        "file": app.project.path.as_ref().map(|p| p.display().to_string()),
        "terrain": {
            "width_m": round(size.x),
            "depth_m": round(size.y),
            "points": [app.terrain.width(), app.terrain.depth()],
        },
        "player": {
            "id": "player",
            "plays_as": app.play.player.kind.word(),
            "has_character": app.chars.doc.character.is_some(),
            "position": position(app, Thing::Character),
            "rules": rules_on(app, tf_logic::PLAYER),
        },
        "models": models,
        "objects": objects,
        "sounds": sounds,
        "groups": groups,
        "screens": app.game_ui.doc.screens.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
        "lakes_and_rivers": app.water.doc.bodies.len(),
    }))
}

fn member_id(m: Member) -> String {
    match m {
        Member::Model(id) => thing_id(Thing::Model(id)),
        Member::Object(id) => thing_id(Thing::Object(id)),
        Member::Sound(id) => thing_id(Thing::Sound(id)),
        Member::Group(id) => format!("group:{id}"),
    }
}

fn get_thing(app: &mut EditorApp, args: &Json) -> Result<Json, String> {
    let id = args["id"]
        .as_str()
        .ok_or("Give the thing's id, such as model:3.")?;
    let t = parse_thing(app, id)?;
    Ok(describe(app, t))
}

/// One thing in full, as get_thing gives it.
pub fn describe(app: &EditorApp, t: Thing) -> Json {
    let Some(place) = app.thing_place(t) else {
        return json!({ "id": thing_id(t), "name": app.thing_name(t) });
    };
    let (y, x, z) = place.turn.to_euler(EulerRot::YXZ);
    let mut out = json!({
        "id": thing_id(t),
        "name": app.thing_name(t),
        "position": vec(place.position),
        "turn_degrees": vec(Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI)),
        "size": vec(place.size),
    });
    let member = match t {
        Thing::Model(id) => Some(Member::Model(id)),
        Thing::Object(id) => Some(Member::Object(id)),
        Thing::Sound(id) => Some(Member::Sound(id)),
        _ => None,
    };
    if let Some(m) = member {
        out["group"] = json!(group_of(app, m));
        out["shown"] = json!(match t {
            Thing::Model(id) => app.models.doc.list.get(id).is_some_and(|m| m.visible),
            _ => !app.models.doc.groups.hidden.contains(&m),
        });
    }
    if let Thing::Object(_) = t {
        out["note"] = json!(
            "A placed Library object: its rules and physics are shared by every copy of the same object."
        );
    }
    let owner = app.logic_owner_of(t);
    if let Some(key) = owner.as_deref().filter(|_| !matches!(t, Thing::Character)) {
        out["physics"] = app.physics.by_key.get(key).map_or(Json::Null, |s| {
            serde_json::to_value(s).unwrap_or(Json::Null)
        });
    }
    if let Some(owner) = owner {
        let rules: Vec<Json> = app
            .logic
            .behaviours
            .get(&owner)
            .into_iter()
            .flatten()
            .map(|b| {
                json!({
                    "name": b.name,
                    "written_in": if b.script.is_some() { "C#" } else { "boxes" },
                    "public_values": b.fields.iter().filter(|f| f.public).map(|f| json!({
                        "name": f.name,
                        "type": b.type_name(f.kind),
                        "value": f.start.text(),
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        out["rules"] = json!(rules);
    }
    out
}

fn list_library(app: &mut EditorApp, _: &Json) -> Result<Json, String> {
    let objects: Vec<Json> = app
        .scatter
        .library
        .iter()
        .map(|a| json!({ "key": a.key, "name": a.name, "kind": a.category.label(), "note": a.description }))
        .collect();
    let prefabs: Vec<Json> = app
        .prefabs
        .list
        .iter()
        .map(|p| json!({ "id": format!("prefab:{}", p.id), "name": p.name, "folder": p.folder, "holds": p.describe() }))
        .collect();
    Ok(json!({ "objects": objects, "prefabs": prefabs }))
}
