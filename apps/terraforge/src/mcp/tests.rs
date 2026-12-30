//! A pretend AI app: real MCP messages in, replies checked.

use super::{answer, headless, tools};
use crate::app::EditorApp;
use serde_json::{Value as Json, json};
use tf_model::Primitive;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tf_mcp_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn send(app: &mut EditorApp, msg: Json) -> Json {
    answer(app, &tools(), &msg.to_string()).expect("a reply")
}

/// Call a tool; the text it gives back, and whether it was a mistake.
fn call(app: &mut EditorApp, name: &str, args: Json) -> (String, bool) {
    let r = send(
        app,
        json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":name,"arguments":args}}),
    );
    let res = &r["result"];
    (
        res["content"][0]["text"].as_str().unwrap().to_string(),
        res["isError"].as_bool().unwrap(),
    )
}

fn call_json(app: &mut EditorApp, name: &str, args: Json) -> Json {
    let (text, err) = call(app, name, args);
    assert!(!err, "{name} failed: {text}");
    serde_json::from_str(&text).unwrap()
}

#[test]
fn the_handshake_lists_every_tool_with_a_note_and_schema() {
    let mut app = headless(temp_dir("hello"), None).unwrap();
    let r = send(
        &mut app,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
    );
    assert_eq!(r["id"], 1);
    assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(r["result"]["serverInfo"]["name"], "terraforge");
    // A notification gets no reply.
    assert!(
        answer(
            &mut app,
            &tools(),
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
        )
        .is_none()
    );
    let list = send(
        &mut app,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    );
    let listed = list["result"]["tools"].as_array().unwrap();
    assert_eq!(listed.len(), tools().len());
    for t in listed {
        assert!(t["description"].as_str().unwrap().len() > 40, "{t}");
        assert_eq!(t["inputSchema"]["type"], "object");
    }
}

#[test]
fn an_unknown_version_gets_the_newest_and_mistakes_get_errors() {
    let mut app = headless(temp_dir("errors"), None).unwrap();
    let r = send(
        &mut app,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}),
    );
    assert_eq!(r["result"]["protocolVersion"], super::VERSIONS[0]);
    let r = answer(&mut app, &tools(), "not json").unwrap();
    assert_eq!(r["error"]["code"], -32700);
    let r = send(&mut app, json!({"jsonrpc":"2.0","id":3,"method":"nope"}));
    assert_eq!(r["error"]["code"], -32601);
    let r = send(
        &mut app,
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nope"}}),
    );
    assert_eq!(r["error"]["code"], -32602);
    // A wrong id is the agent's to fix: it comes back as readable text.
    let (text, err) = call(&mut app, "get_thing", json!({"id":"model:999"}));
    assert!(err && text.contains("scene_overview"), "{text}");
    let (text, err) = call(&mut app, "get_thing", json!({"id":"banana"}));
    assert!(err && text.contains("Ids look like"), "{text}");
}

#[test]
fn a_saved_scene_opens_and_the_overview_and_thing_show_what_is_in_it() {
    let dir = temp_dir("saved");
    let path = dir.join("coins.tfscene");
    {
        let mut a = headless(dir.clone(), None).unwrap();
        a.add_shape("Coin", Primitive::presets()[0].1);
        assert!(a.save_scene_to(&path), "{}", a.message);
    }
    let mut app = headless(dir.clone(), Some(&path)).unwrap();
    let o = call_json(&mut app, "scene_overview", json!({}));
    assert!(o["file"].as_str().unwrap().ends_with("coins.tfscene"));
    let coin = &o["models"][0];
    assert_eq!(coin["name"], "Coin");
    assert!(o["terrain"]["width_m"].as_f64().unwrap() > 0.0);
    assert_eq!(o["player"]["id"], "player");
    // The new scene's player walks by boxes, so its rules are listed.
    assert!(!o["player"]["rules"].as_array().unwrap().is_empty());

    let id = coin["id"].as_str().unwrap();
    let t = call_json(&mut app, "get_thing", json!({ "id": id }));
    assert_eq!(t["name"], "Coin");
    assert_eq!(t["shown"], true);
    assert_eq!(t["position"], coin["position"]);
    assert_eq!(t["size"], json!([1.0, 1.0, 1.0]));

    let p = call_json(&mut app, "get_thing", json!({ "id": "player" }));
    let walk = p["rules"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r["public_values"].as_array().unwrap().iter())
        .find(|v| v["name"] == "walkSpeed")
        .expect("the player's walkSpeed");
    assert_eq!(walk["type"], "float");
}

#[test]
fn a_missing_scene_file_says_why() {
    let dir = temp_dir("missing");
    let Err(e) = headless(dir.clone(), Some(&dir.join("nope.tfscene"))) else {
        panic!("opened a file that is not there");
    };
    assert!(e.contains("nope.tfscene"), "{e}");
}

#[test]
fn the_library_lists_objects_with_notes() {
    let mut app = headless(temp_dir("library"), None).unwrap();
    let l = call_json(&mut app, "list_library", json!({}));
    let objects = l["objects"].as_array().unwrap();
    assert!(!objects.is_empty());
    assert!(
        objects
            .iter()
            .all(|o| o["key"].as_str().is_some() && o["name"].as_str().is_some())
    );
}

#[test]
fn looking_changes_nothing() {
    let mut app = headless(temp_dir("look"), None).unwrap();
    let before = app.history.state();
    for t in tools() {
        let args = if t.name == "get_thing" {
            json!({"id":"player"})
        } else {
            json!({})
        };
        call(&mut app, t.name, args);
    }
    assert_eq!(app.history.state(), before);
}

fn steps(app: &EditorApp) -> Vec<String> {
    app.history.recent().map(str::to_string).collect()
}

#[test]
fn an_added_shape_stands_where_asked_and_is_one_ai_step_that_undoes() {
    let mut app = headless(temp_dir("add_shape"), None).unwrap();
    let before = steps(&app).len();
    let r = call_json(
        &mut app,
        "add_object",
        json!({"what":"cube","name":"Coin","at":[100.0, 120.0]}),
    );
    let id = r["added"].as_str().unwrap().to_string();
    assert_eq!(r["name"], "Coin");
    let t = call_json(&mut app, "get_thing", json!({ "id": id }));
    let p = t["position"].as_array().unwrap();
    assert_eq!(
        (p[0].as_f64().unwrap(), p[2].as_f64().unwrap()),
        (100.0, 120.0)
    );
    // Its base sits on the ground: the middle of a 1 m cube is 0.5 m up.
    let ground = app.terrain.sample(100.0, 120.0) as f64;
    assert!(
        (p[1].as_f64().unwrap() - ground - 0.5).abs() < 0.01,
        "{p:?} ground {ground}"
    );
    let s = steps(&app);
    assert_eq!(s.len(), before + 1, "{s:?}");
    assert_eq!(s[0], "AI: Added Coin");
    call_json(&mut app, "undo", json!({}));
    assert!(app.models.doc.list.models.is_empty());
    call_json(&mut app, "redo", json!({}));
    assert_eq!(app.models.doc.list.models.len(), 1);
}

#[test]
fn a_library_object_is_placed_on_the_ground() {
    let mut app = headless(temp_dir("add_object"), None).unwrap();
    let key = app.scatter.library.iter().next().unwrap().key.clone();
    let r = call_json(
        &mut app,
        "add_object",
        json!({"what": key, "at": [90.0, 90.0]}),
    );
    let id = r["added"].as_str().unwrap();
    assert!(id.starts_with("object:"));
    let t = call_json(&mut app, "get_thing", json!({ "id": id }));
    let y = t["position"][1].as_f64().unwrap();
    assert!((y - app.terrain.sample(90.0, 90.0) as f64).abs() < 0.01);
    assert!(steps(&app)[0].starts_with("AI: Placed"));
    let (text, err) = call(&mut app, "add_object", json!({"what":"a unicorn"}));
    assert!(err && text.contains("Cube"), "{text}");
}

#[test]
fn every_change_to_a_thing_is_one_step_and_one_undo_puts_all_back() {
    let mut app = headless(temp_dir("change"), None).unwrap();
    let id = call_json(&mut app, "add_object", json!({"what":"cube","name":"Box"}))["added"]
        .as_str()
        .unwrap()
        .to_string();
    let before = call_json(&mut app, "get_thing", json!({ "id": id }));
    let n = steps(&app).len();
    call_json(
        &mut app,
        "change_thing",
        json!({
            "id": id, "position": [80.0, 5.0, 70.0], "turn_degrees": 90, "size": [2.0, 1.0, 1.0],
            "name": "Crate", "shown": false, "physics": { "bounce": 0.8 }
        }),
    );
    let t = call_json(&mut app, "get_thing", json!({ "id": id }));
    assert_eq!(t["name"], "Crate");
    assert_eq!(t["position"], json!([80.0, 5.0, 70.0]));
    assert_eq!(t["size"], json!([2.0, 1.0, 1.0]));
    assert_eq!(t["turn_degrees"][1], 90.0);
    assert_eq!(t["shown"], false);
    assert!((t["physics"]["bounce"].as_f64().unwrap() - 0.8).abs() < 1e-6);
    let s = steps(&app);
    assert_eq!(s.len(), n + 1, "{s:?}");
    assert_eq!(s[0], "AI: Changed Box");
    call_json(&mut app, "undo", json!({}));
    let back = call_json(&mut app, "get_thing", json!({ "id": id }));
    assert_eq!(back["name"], before["name"]);
    assert_eq!(back["position"], before["position"]);
    assert_eq!(back["shown"], true);
    assert_eq!(back["physics"], before["physics"]);
    // A mistake changes nothing.
    let (text, err) = call(
        &mut app,
        "change_thing",
        json!({"id": id, "physics": {"wings": 2}}),
    );
    assert!(err && text.contains("wings"), "{text}");
    assert_eq!(
        call_json(&mut app, "get_thing", json!({ "id": id }))["physics"],
        before["physics"]
    );
}

#[test]
fn deleting_several_is_one_step_and_the_player_stays() {
    let mut app = headless(temp_dir("delete"), None).unwrap();
    let a = call_json(&mut app, "add_object", json!({"what":"cube"}))["added"].clone();
    let key = app.scatter.library.iter().next().unwrap().key.clone();
    let b = call_json(&mut app, "add_object", json!({"what": key}))["added"].clone();
    let n = steps(&app).len();
    call_json(&mut app, "delete_things", json!({"ids": [a, b]}));
    assert!(app.models.doc.list.models.is_empty());
    assert_eq!(app.scatter.placements.len(), 0);
    assert_eq!(steps(&app).len(), n + 1, "{:?}", steps(&app));
    call_json(&mut app, "undo", json!({}));
    assert_eq!(app.models.doc.list.models.len(), 1);
    assert_eq!(app.scatter.placements.len(), 1);
    let (_, err) = call(&mut app, "delete_things", json!({"ids": ["player"]}));
    assert!(err);
}

#[test]
fn things_group_with_a_name_then_save_and_place_as_a_prefab() {
    let mut app = headless(temp_dir("group"), None).unwrap();
    let a = call_json(
        &mut app,
        "add_object",
        json!({"what":"cube","at":[60.0,60.0]}),
    )["added"]
        .clone();
    let b = call_json(
        &mut app,
        "add_object",
        json!({"what":"cylinder","at":[62.0,60.0]}),
    )["added"]
        .clone();
    let n = steps(&app).len();
    let g = call_json(
        &mut app,
        "group_things",
        json!({"ids": [a, b], "name": "Gate"}),
    );
    assert_eq!(g["name"], "Gate");
    assert_eq!(steps(&app).len(), n + 1, "{:?}", steps(&app));
    assert_eq!(steps(&app)[0], "AI: Grouped as Gate");
    let o = call_json(&mut app, "scene_overview", json!({}));
    assert_eq!(o["groups"][0]["holds"].as_array().unwrap().len(), 2);

    let p = call_json(&mut app, "save_prefab", json!({"id": g["group"]}));
    let prefab = p["prefab"].as_str().unwrap().to_string();
    let l = call_json(&mut app, "list_library", json!({}));
    assert!(
        l["prefabs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == prefab.as_str())
    );
    let copy = call_json(
        &mut app,
        "add_object",
        json!({"what": prefab, "at": [30.0, 30.0]}),
    );
    assert!(copy["added"].as_str().unwrap().starts_with("group:"));
    assert_eq!(app.models.doc.list.models.len(), 4);
}

#[test]
fn saving_keeps_the_owners_file_once_and_only_writes_scene_files() {
    let dir = temp_dir("save");
    let path = dir.join("level.tfscene");
    {
        let mut a = headless(dir.clone(), None).unwrap();
        a.add_shape("Original", Primitive::presets()[0].1);
        assert!(a.save_scene_to(&path));
    }
    let original = std::fs::read(&path).unwrap();
    let mut app = headless(dir.clone(), Some(&path)).unwrap();
    call_json(&mut app, "add_object", json!({"what":"cube","name":"New"}));
    let r = call_json(&mut app, "save_scene", json!({}));
    let backup = super::files::backup_path(&path);
    assert_eq!(r["old_file_kept_as"], backup.display().to_string());
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    // A second save keeps the owner's file as the backup, not the first save.
    call_json(
        &mut app,
        "add_object",
        json!({"what":"cube","name":"Newer"}),
    );
    let r = call_json(&mut app, "save_scene", json!({}));
    assert!(r["old_file_kept_as"].is_null());
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    let reopened = headless(dir.clone(), Some(&path)).unwrap();
    assert_eq!(reopened.models.doc.list.models.len(), 3);
    // Only scene files.
    let (text, err) = call(
        &mut app,
        "save_scene",
        json!({"path": dir.join("notes.txt").display().to_string()}),
    );
    assert!(err && text.contains(".tfscene"), "{text}");
    let (_, err) = call(
        &mut app,
        "open_scene",
        json!({"path": dir.join("gone.tfscene").display().to_string()}),
    );
    assert!(err);
}

#[test]
fn undo_with_nothing_to_undo_says_so() {
    let mut app = headless(temp_dir("undo_empty"), None).unwrap();
    while app.history.can_undo() {
        app.undo();
    }
    let (text, err) = call(&mut app, "undo", json!({}));
    assert!(err && text.contains("nothing"), "{text}");
    let (_, err) = call(&mut app, "redo", json!({}));
    assert!(!err || !app.history.can_redo());
}

#[test]
fn the_ground_raises_flattens_and_undoes_in_one_step_each() {
    let mut app = headless(temp_dir("terrain"), None).unwrap();
    let h0 = app.terrain.sample(128.0, 128.0);
    call_json(
        &mut app,
        "shape_terrain",
        json!({"how":"raise","at":[128.0,128.0],"amount":4.0}),
    );
    assert!((app.terrain.sample(128.0, 128.0) - h0 - 4.0).abs() < 0.05);
    assert_eq!(steps(&app)[0], "AI: Raised the ground");
    call_json(
        &mut app,
        "shape_terrain",
        json!({"how":"flatten","at":[128.0,128.0],"height":2.0,"radius":20.0}),
    );
    assert!((app.terrain.sample(128.0, 128.0) - 2.0).abs() < 0.05);
    call_json(&mut app, "undo", json!({}));
    call_json(&mut app, "undo", json!({}));
    assert!((app.terrain.sample(128.0, 128.0) - h0).abs() < 1e-4);
    let (_, err) = call(
        &mut app,
        "shape_terrain",
        json!({"how":"dig","at":[1.0,1.0]}),
    );
    assert!(err);
}

#[test]
fn weather_time_and_look_change_as_one_step() {
    let mut app = headless(temp_dir("sky"), None).unwrap();
    let n = steps(&app).len();
    let r = call_json(
        &mut app,
        "set_sky_and_look",
        json!({"weather":"storm","time_of_day":19.5,"look":"Soft toon"}),
    );
    assert_eq!(r["time_of_day"], 19.5);
    assert!(app.weather.rain > 0.5);
    assert_eq!(app.look, tf_look::LookPreset::SoftToon.settings());
    assert_eq!(steps(&app).len(), n + 1);
    call_json(&mut app, "undo", json!({}));
    assert_eq!(app.weather.rain, 0.0);
    assert_eq!(app.look, tf_look::LookSettings::default());
    let (text, err) = call(&mut app, "set_sky_and_look", json!({"weather":"lava"}));
    assert!(err && text.contains("lava"), "{text}");
}

/// The coin from the plan's example: it spins, and a touch adds a point.
fn coin_rules(id: &str) -> Json {
    json!({
        "id": id,
        "behaviour": "Coin",
        "summary": "Spin and give a point",
        "changes": [
            { "add": "Every frame", "as": "tick" },
            { "add": "Turn", "as": "turn", "values": { "Y": 90 } },
            { "link": ["tick", "Then"], "to": ["turn", "Go"] },
            { "add": "When something touches this", "as": "touch" },
            { "add": "Change variable", "as": "add", "name": "Score", "values": { "By": 1 } },
            { "link": ["touch", "Then"], "to": ["add", "Go"] },
        ]
    })
}

#[test]
fn boxes_are_found_by_words_with_their_pins() {
    let mut app = headless(temp_dir("boxes"), None).unwrap();
    let r = call_json(&mut app, "list_boxes", json!({"search": "turn"}));
    let turn = r["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["title"] == "Turn")
        .unwrap();
    assert!(
        turn["inputs"]
            .as_array()
            .unwrap()
            .contains(&json!("Y: float"))
    );
    let all = call_json(&mut app, "list_boxes", json!({}));
    assert!(
        all["groups"]["When"]
            .as_array()
            .unwrap()
            .contains(&json!("Every frame"))
    );
    let (_, err) = call(&mut app, "list_boxes", json!({"search": "zzqx"}));
    assert!(err);
}

#[test]
fn a_coin_gets_rules_in_one_step_that_read_back_check_clean_and_undo() {
    let mut app = headless(temp_dir("coin_rules"), None).unwrap();
    let coin = call_json(
        &mut app,
        "add_object",
        json!({"what":"cylinder","name":"Coin"}),
    )["added"]
        .as_str()
        .unwrap()
        .to_string();
    let n = steps(&app).len();
    let r = call_json(&mut app, "edit_logic", coin_rules(&coin));
    assert_eq!(steps(&app).len(), n + 1, "{:?}", steps(&app));
    assert_eq!(steps(&app)[0], "AI: Logic: Spin and give a point");
    let b = &r["behaviour"];
    assert_eq!(b["boxes"].as_array().unwrap().len(), 4);
    assert_eq!(b["links"].as_array().unwrap().len(), 2);
    assert_eq!(b["mistakes"], json!([]), "{b}");
    // Naming the variable box made the field it uses, as in the editor.
    assert!(
        b["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "Score"),
        "{b}"
    );
    assert!(b["csharp"].as_str().unwrap().contains("Score"));

    let read = call_json(
        &mut app,
        "read_logic",
        json!({"id": coin, "behaviour": "coin"}),
    );
    let turn = read["behaviours"][0]["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["title"] == "Turn")
        .unwrap();
    assert_eq!(turn["values"]["Y"], 90.0);
    let checked = call_json(&mut app, "check_logic", json!({"id": coin}));
    assert_eq!(checked["checked"][0]["mistakes"], json!([]));
    let thing = call_json(&mut app, "get_thing", json!({"id": coin}));
    assert_eq!(thing["rules"][0]["name"], "Coin");

    // A second edit changes a value and takes a box away, by number.
    let touch = read["behaviours"][0]["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["title"] == "When something touches this")
        .unwrap()["box"]
        .clone();
    let turn_box = turn["box"].clone();
    call_json(
        &mut app,
        "edit_logic",
        json!({"id": coin, "behaviour": "Coin", "changes": [
            { "set": turn_box, "values": { "Y": 45 } },
            { "remove": touch },
        ]}),
    );
    let read = call_json(&mut app, "read_logic", json!({"id": coin}));
    assert_eq!(read["behaviours"][0]["boxes"].as_array().unwrap().len(), 3);

    call_json(&mut app, "undo", json!({}));
    call_json(&mut app, "undo", json!({}));
    let (text, _) = call(
        &mut app,
        "read_logic",
        json!({"id": coin, "behaviour": "Coin"}),
    );
    assert!(text.contains("no behaviour called"), "{text}");
}

#[test]
fn a_change_that_cant_be_made_changes_nothing() {
    let mut app = headless(temp_dir("bad_logic"), None).unwrap();
    let coin = call_json(&mut app, "add_object", json!({"what":"cube"}))["added"]
        .as_str()
        .unwrap()
        .to_string();
    let n = steps(&app).len();
    for (changes, says) in [
        (
            json!([{ "add": "Every frame", "as": "a" }, { "link": ["a", "Wings"], "to": ["a", "Go"] }]),
            "Wings",
        ),
        (json!([{ "add": "Flap wings" }]), "list_boxes"),
        (
            json!([{ "add": "Turn", "values": { "Y": "fast" } }]),
            "not a number",
        ),
        (json!([{ "remove": 999 }]), "no box 999"),
        (json!([{ "jump": 1 }]), "add, link"),
    ] {
        let (text, err) = call(
            &mut app,
            "edit_logic",
            json!({"id": coin, "behaviour": "Coin", "changes": changes}),
        );
        assert!(err && text.contains(says), "{says}: {text}");
    }
    assert_eq!(steps(&app).len(), n);
    assert!(
        !app.logic
            .behaviours
            .contains_key(&crate::physics_ui::model_key(1))
    );
}

#[test]
fn the_players_walk_speed_changes_as_the_inspector_does() {
    let mut app = headless(temp_dir("walk"), None).unwrap();
    let r = call_json(
        &mut app,
        "set_public_value",
        json!({"id":"player","name":"walkspeed","value":9}),
    );
    assert_eq!(r["field"], "walkSpeed");
    assert_eq!(steps(&app)[0], "AI: Set walkSpeed to 9");
    let p = call_json(&mut app, "get_thing", json!({"id":"player"}));
    let v = p["rules"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r["public_values"].as_array().unwrap().iter())
        .find(|v| v["name"] == "walkSpeed")
        .unwrap()["value"]
        .clone();
    assert_eq!(v, "9");
    let (_, err) = call(
        &mut app,
        "set_public_value",
        json!({"id":"player","name":"wings","value":2}),
    );
    assert!(err);
}

#[test]
fn base64_matches_the_standard() {
    assert_eq!(super::base64(b"Man"), "TWFu");
    assert_eq!(super::base64(b"Ma"), "TWE=");
    assert_eq!(super::base64(b"M"), "TQ==");
    assert_eq!(super::base64(b""), "");
    assert_eq!(super::base64(&[0xfb, 0xff]), "+/8=");
}

#[test]
fn a_play_test_walks_the_player_and_puts_the_scene_back() {
    let mut app = headless(temp_dir("play_walk"), None).unwrap();
    let state = app.history.state();
    let r = call_json(&mut app, "play_test", json!({"seconds": 2, "hold": ["W"]}));
    assert!(r["player"]["moved_m"].as_f64().unwrap() > 1.0, "{r}");
    assert!(r["stopped_by_mistake"].is_null(), "{r}");
    assert!(!app.playing());
    assert_eq!(app.history.state(), state);
    let still = call_json(&mut app, "play_test", json!({"seconds": 1}));
    assert!(
        still["player"]["moved_m"].as_f64().unwrap() < 0.5,
        "{still}"
    );
    let (_, err) = call(&mut app, "play_test", json!({"seconds": 99}));
    assert!(err);
}

#[test]
fn a_play_test_shows_a_rule_changing_a_value() {
    let mut app = headless(temp_dir("play_score"), None).unwrap();
    let id = call_json(
        &mut app,
        "add_object",
        json!({"what":"cube","name":"Scorer"}),
    )["added"]
        .as_str()
        .unwrap()
        .to_string();
    call_json(
        &mut app,
        "edit_logic",
        json!({"id": id, "behaviour": "Points", "changes": [
            { "add": "When play starts", "as": "start" },
            { "add": "Change variable", "as": "add", "name": "Score", "values": { "By": 5 } },
            { "link": ["start", "Then"], "to": ["add", "Go"] },
        ]}),
    );
    let r = call_json(&mut app, "play_test", json!({"seconds": 0.5}));
    let score = r["values_changed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["value"].as_str().unwrap().ends_with("Points > Score"))
        .unwrap_or_else(|| panic!("{r}"));
    assert_eq!(score["now"], "5");
}

#[test]
fn the_scene_check_lists_screen_and_rule_problems() {
    let mut app = headless(temp_dir("check_scene"), None).unwrap();
    let r = call_json(&mut app, "check_scene", json!({}));
    assert!(r["screens"].is_array() && r["rules"].is_array());
    assert_eq!(
        r["all_clear"],
        r["screens"].as_array().unwrap().is_empty() && r["rules"].as_array().unwrap().is_empty()
    );
}

#[test]
fn a_picture_of_the_editor_comes_back_as_an_image_in_the_mode_asked() {
    let dir = temp_dir("editor_picture");
    let mut app = headless(dir.clone(), None).unwrap();
    let mode = app.mode;
    let path = dir.join("logic.png");
    let r = send(
        &mut app,
        json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"picture_of_editor","arguments":{"mode":"Logic","save_to": path.display().to_string()}}}),
    );
    let content = r["result"]["content"].as_array().unwrap();
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["mimeType"], "image/png");
    assert!(content[1]["data"].as_str().unwrap().len() > 1000);
    assert!(!content[0]["text"].as_str().unwrap().contains("png_base64"));
    let img = image::open(&path).unwrap();
    assert_eq!(img.width(), 1600);
    assert_eq!(app.mode, mode);
    let (_, err) = call(&mut app, "picture_of_editor", json!({"mode":"Dance"}));
    assert!(err);
}

#[test]
fn a_picture_of_a_thing_is_drawn_when_there_is_a_graphics_card() {
    let dir = temp_dir("take_picture");
    let mut app = headless(dir.clone(), None).unwrap();
    let id =
        call_json(&mut app, "add_object", json!({"what":"cube","name":"Box"}))["added"].clone();
    let camera = app.camera.clone();
    let path = dir.join("box.png");
    let (text, err) = call(
        &mut app,
        "take_picture",
        json!({"of": id, "width": 320, "height": 180, "save_to": path.display().to_string()}),
    );
    if err && text.contains("no graphics card") {
        eprintln!("Skipped: {text}");
        return;
    }
    assert!(!err, "{text}");
    let img = image::open(&path).unwrap().to_rgba8();
    assert_eq!((img.width(), img.height()), (320, 180));
    let first = img.get_pixel(0, 0);
    assert!(
        img.pixels().any(|p| p != first),
        "the picture is one colour"
    );
    // The editor's own camera stays where it was.
    assert_eq!(app.camera.position, camera.position);
}

/// A pretend AI app on another thread, talking to `app` through the live
/// link, while this thread runs the editor's frames. Gives back the replies.
fn through_the_window(
    app: &mut EditorApp,
    dir: &std::path::Path,
    msgs: Vec<Json>,
    stop_after: bool,
) -> Vec<Json> {
    use std::io::{BufRead, BufReader, Write};
    let ctx = eframe::egui::Context::default();
    app.settings.ai_agents = true;
    app.live_link_frame(&ctx);
    assert!(dir.join(super::live::LINK_FILE).exists());
    let dir2 = dir.to_path_buf();
    let n = msgs.len();
    let client = std::thread::spawn(move || {
        let stream = super::live::join(&dir2).expect("joined the window");
        let mut out = stream.try_clone().unwrap();
        let mut lines = BufReader::new(stream).lines();
        let mut replies = Vec::new();
        for m in msgs {
            writeln!(out, "{m}").unwrap();
            replies.push(serde_json::from_str::<Json>(&lines.next().unwrap().unwrap()).unwrap());
        }
        replies
    });
    let started = std::time::Instant::now();
    let mut seen_connected = false;
    while !client.is_finished() {
        app.live_link_frame(&ctx);
        seen_connected |= app.live.connected();
        assert!(started.elapsed().as_secs() < 20, "the window didn't answer");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(seen_connected || n == 0);
    if stop_after {
        app.live.stop_agent();
    }
    client.join().unwrap()
}

#[test]
fn an_agent_joins_the_open_window_and_its_change_is_in_that_windows_history() {
    let dir = temp_dir("live");
    let mut app = headless(dir.clone(), None).unwrap();
    let replies = through_the_window(
        &mut app,
        &dir,
        vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"add_object","arguments":{"what":"cube","name":"Watched"}}}),
        ],
        true,
    );
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "terraforge");
    assert_eq!(replies[1]["result"]["isError"], false);
    assert_eq!(app.models.doc.list.models[0].name, "Watched");
    assert_eq!(steps(&app)[0], "AI: Added Watched");
    assert!(!app.live.connected());
    // Turning the setting off takes the link file away.
    app.settings.ai_agents = false;
    app.live_link_frame(&eframe::egui::Context::default());
    assert!(!dir.join(super::live::LINK_FILE).exists());
    assert!(super::live::join(&dir).is_none());
}

#[test]
fn a_wrong_key_or_no_window_means_working_on_the_file_instead() {
    let dir = temp_dir("live_key");
    assert!(super::live::join(&dir).is_none());
    let mut app = headless(dir.clone(), None).unwrap();
    app.settings.ai_agents = true;
    let ctx = eframe::egui::Context::default();
    app.live_link_frame(&ctx);
    let file = dir.join(super::live::LINK_FILE);
    let mut link: Json = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    link["key"] = json!("0000");
    std::fs::write(&file, link.to_string()).unwrap();
    assert!(super::live::join(&dir).is_none());
    assert!(!app.live.connected());
}

/// The live link drawn: the purple bar and AI marks in History. For the
/// pull request: writes target/mcp-live.png (or the path in TF_PICTURE).
#[test]
#[ignore]
fn picture_of_the_live_window() {
    let dir = temp_dir("live_picture");
    let mut app = headless(dir.clone(), None).unwrap();
    app.set_mode(crate::layout::Mode::Scene);
    let coin = |id| json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"add_object","arguments":{"what":"cylinder","name":"Coin"}}});
    through_the_window(&mut app, &dir, vec![coin(1)], false);
    call_json(&mut app, "edit_logic", coin_rules("model:1"));
    call_json(&mut app, "change_thing", json!({"id":"model:1","size":0.6}));
    app.open_right_tab(crate::layout::RightTab::History);
    let path = std::env::var("TF_PICTURE").unwrap_or_else(|_| "target/mcp-live.png".into());
    // Keep the agent connected while drawing, so the bar shows.
    let stream = super::live::join(&dir);
    let ctx = eframe::egui::Context::default();
    for _ in 0..20 {
        app.live_link_frame(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    crate::scene_groups::picture::render_rgb(&mut app, eframe::egui::vec2(1600.0, 900.0))
        .save(&path)
        .unwrap();
    drop(stream);
}

#[test]
fn guides_and_glossary_words_are_found_in_terra_forges_own_words() {
    let mut app = headless(temp_dir("learn"), None).unwrap();
    let all = call_json(&mut app, "find_guide", json!({}));
    assert_eq!(
        all["guides"].as_array().unwrap().len(),
        crate::guide::ALL.len()
    );
    let coin = call_json(&mut app, "find_guide", json!({"search": "coin"}));
    let first = &coin["guides"][0];
    assert!(
        first["title"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("coin"),
        "{coin}"
    );
    assert!(!first["steps"].as_array().unwrap().is_empty());
    let ai = call_json(&mut app, "find_guide", json!({"search": "ai agent"}));
    assert_eq!(ai["guides"][0]["title"], "Let an AI agent help you build");
    let w = call_json(&mut app, "explain_word", json!({"word": "group"}));
    assert_eq!(w["word"], "Group");
    let (_, err) = call(&mut app, "explain_word", json!({"word": "flibber"}));
    assert!(err);
}

#[test]
fn a_button_is_pressed_by_its_words_as_one_ai_step() {
    let mut app = headless(temp_dir("press"), None).unwrap();
    let n = steps(&app).len();
    let r = call_json(
        &mut app,
        "press_button",
        json!({"words": "Storm", "mode": "Sky and Weather"}),
    );
    assert_eq!(r["pressed"], "Storm");
    assert!(app.weather.rain > 0.5);
    assert_eq!(steps(&app).len(), n + 1, "{:?}", steps(&app));
    assert_eq!(steps(&app)[0], "AI: Pressed Storm");
    call_json(&mut app, "undo", json!({}));
    assert_eq!(app.weather.rain, 0.0);
    // Files, programs and settings stay the owner's.
    for words in [
        "Save scene",
        "Open scene...",
        "Settings",
        "Export whole scene (.glb)",
        "Start phones",
    ] {
        let (text, err) = call(&mut app, "press_button", json!({"words": words}));
        assert!(err && text.contains("can't be pressed"), "{words}: {text}");
    }
    let (text, err) = call(
        &mut app,
        "press_button",
        json!({"words": "Storrm", "mode": "Sky and Weather"}),
    );
    assert!(err && text.contains("No control"), "{text}");
}

#[test]
fn the_manual_is_readable_as_resources_and_every_page_is_in_it() {
    let mut app = headless(temp_dir("docs"), None).unwrap();
    let list = send(
        &mut app,
        json!({"jsonrpc":"2.0","id":1,"method":"resources/list"}),
    );
    let uris: Vec<&str> = list["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["uri"].as_str().unwrap())
        .collect();
    assert!(uris.contains(&"terraforge://docs/MCP.md"));
    let read = send(
        &mut app,
        json!({"jsonrpc":"2.0","id":2,"method":"resources/read","params":{"uri":"terraforge://docs/LOGIC.md"}}),
    );
    assert!(
        read["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Logic")
    );
    let bad = send(
        &mut app,
        json!({"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"terraforge://docs/nope.md"}}),
    );
    assert!(bad["error"].is_object());
    // A new page in docs/ must be added to the list in mcp/learn.rs.
    let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    for e in std::fs::read_dir(docs).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().into_owned();
        if name.ends_with(".md") && name.starts_with(|c: char| c.is_ascii_uppercase()) {
            assert!(
                super::learn::DOCS.iter().any(|(n, _)| *n == name),
                "add docs/{name} to DOCS in mcp/learn.rs"
            );
        }
    }
}
