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
