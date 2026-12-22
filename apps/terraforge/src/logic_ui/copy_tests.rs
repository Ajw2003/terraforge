//! A copied box is a box of its own: picking another variable, screen or
//! message on it never changes the box it was copied from. Also what the
//! variable list offers.

use crate::app::EditorApp;
use crate::graph_view::NodeAction;
use crate::layout::Mode;
use crate::monkey::{Harness, Step, Widget};
use tf_graph::NodeId;
use tf_logic::{Op, SCENE};

fn harness(name: &str) -> Harness<EditorApp> {
    let dir = std::env::temp_dir().join(format!("tf_box_copy_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Harness::<EditorApp>::new(&dir)
}

fn wait(h: &mut Harness<EditorApp>) {
    for _ in 0..10 {
        h.run_with_ctx(|_, _| {});
    }
}

/// A box of `op`, then a copy of it pasted beside it, picked. Returns the
/// first box and the copy.
fn box_and_copy(h: &mut Harness<EditorApp>, op: Op) -> (NodeId, NodeId) {
    h.app.set_mode(Mode::Logic);
    h.app.add_behaviour(SCENE);
    h.app.add_box(op);
    h.app.flush_logic_edits();
    h.run_with_ctx(|a, ctx| a.logic_node_action(ctx, NodeAction::Copy, None));
    h.run_with_ctx(|a, ctx| a.logic_node_action(ctx, NodeAction::Paste, Some([400.0, 400.0])));
    wait(h);
    let ids: Vec<NodeId> = h
        .app
        .logic
        .current()
        .unwrap()
        .graph
        .nodes()
        .iter()
        .filter(|n| n.kind.op == op)
        .map(|n| n.id)
        .collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(
        h.app.logic.view.selected,
        [ids[1]].into(),
        "the copy is picked"
    );
    (ids[0], ids[1])
}

fn name(h: &Harness<EditorApp>, id: NodeId) -> String {
    let b = h.app.logic.current().unwrap();
    b.graph.node(id).unwrap().kind.name.clone()
}

/// The first control whose role is `role` and whose words start with `start`.
fn find(h: &Harness<EditorApp>, role: &str, start: &str) -> Widget {
    h.seen()
        .iter()
        .find(|s| s.widget.role == role && s.widget.label.starts_with(start))
        .map(|s| s.widget.clone())
        .unwrap_or_else(|| {
            let all: Vec<String> = h.seen().iter().map(|s| s.widget.to_string()).collect();
            panic!("no {role} \"{start}...\" among {all:#?}")
        })
}

fn press(h: &mut Harness<EditorApp>, role: &str, start: &str) {
    let w = find(h, role, start);
    click(h, w);
}

/// Like `press`, but the last such control drawn: an open drop-down's item
/// rather than a row of the same name in the Logic list on the left.
fn press_last(h: &mut Harness<EditorApp>, role: &str, start: &str) {
    let w = h
        .seen()
        .iter()
        .rev()
        .find(|s| s.widget.role == role && s.widget.label.starts_with(start))
        .map(|s| s.widget.clone())
        .unwrap_or_else(|| panic!("no {role} \"{start}...\""));
    click(h, w);
}

fn click(h: &mut Harness<EditorApp>, w: Widget) {
    assert!(h.step(&Step::Click(w.clone())), "couldn't click {w}");
    wait(h);
}

#[test]
fn picking_another_variable_on_a_copy_leaves_the_first_box_alone() {
    let mut h = harness("variable");
    let (first, copy) = box_and_copy(&mut h, Op::SetVariable);
    assert_eq!(
        (name(&h, first), name(&h, copy)),
        ("Score".into(), "Score".into())
    );
    // A second variable to pick.
    h.app
        .logic
        .current_mut()
        .unwrap()
        .fields
        .push(tf_logic::Field::new("health", tf_logic::PinKind::Number));
    h.app.flush_logic_edits();
    wait(&mut h);

    press(&mut h, "ComboBox", "Variable\n");
    press_last(&mut h, "Button", "health");
    assert_eq!(name(&h, copy), "health");
    assert_eq!(
        name(&h, first),
        "Score",
        "the box it was copied from keeps its variable"
    );

    // A new variable, typed under the list, is the copy's alone too.
    press(&mut h, "ComboBox", "Variable\n");
    press(&mut h, "Button", "New variable");
    let typed = find(&h, "TextInput", "Variable name");
    assert!(h.type_letters(&typed, "lives"));
    wait(&mut h);
    assert_eq!(name(&h, copy), "lives");
    assert_eq!(name(&h, first), "Score");
    let b = h.app.logic.current().unwrap();
    assert!(b.field("lives").is_some(), "the new variable is a field");
    assert!(b.field("Score").is_some(), "the first box's field stays");
}

/// A value a screen shows, like the ready-made HUD's Health bar, can be
/// picked on a Set variable box before any rules have it, as Menus and HUD
/// can, and becomes the field the bar reads.
#[test]
fn a_value_on_the_screens_is_in_the_variable_list() {
    let mut h = harness("screen_value");
    h.app.set_mode(Mode::GameUi);
    h.app.game_ui.doc.add_screen(tf_ui::ready::hud());
    h.app.flush_game_ui_edits();
    h.app.set_mode(Mode::Logic);
    h.app.add_behaviour(SCENE);
    h.app.add_box(Op::SetVariable);
    h.app.flush_logic_edits();
    wait(&mut h);
    let b = h.app.logic.current().unwrap();
    assert!(b.field("Health").is_none(), "no rules have Health yet");
    let id = b
        .graph
        .nodes()
        .iter()
        .find(|n| n.kind.op == Op::SetVariable)
        .unwrap()
        .id;
    h.app.logic.view.selected = [id].into();
    wait(&mut h);

    press(&mut h, "ComboBox", "Variable\n");
    find(&h, "Button", "UiScale");
    press_last(&mut h, "Button", "Health");
    assert_eq!(name(&h, id), "Health");
    let b = h.app.logic.current().unwrap();
    let at = b.field("Health").expect("picking it adds the field");
    assert!(b.fields[at].public, "a screen can only read a public field");
}

#[test]
fn picking_another_message_on_a_copy_leaves_the_first_box_alone() {
    let mut h = harness("message");
    let (first, copy) = box_and_copy(&mut h, Op::SendMessage);
    press(&mut h, "ComboBox", "Message\n");
    press(&mut h, "Button", "New message...");
    let typed = find(&h, "TextInput", "Message name");
    assert!(h.type_letters(&typed, "Coin"));
    wait(&mut h);
    assert_eq!(name(&h, copy), "Coin");
    assert_eq!(name(&h, first), "Open");
    // Both names are in the list now: pick the first box's for the copy.
    press(&mut h, "ComboBox", "Message\n");
    press(&mut h, "Button", "Open");
    assert_eq!(name(&h, copy), "Open");
}

#[test]
fn a_show_screen_box_picks_a_screen_and_follows_its_rename() {
    let mut h = harness("screen");
    h.app.set_mode(Mode::GameUi);
    for (name, text) in [("You win", "You win!"), ("You lose", "Out of time")] {
        let s = tf_ui::ready::message(name, text);
        h.app.game_ui.doc.add_screen(s);
    }
    h.app.flush_game_ui_edits();
    let (first, copy) = box_and_copy(&mut h, Op::ShowScreen);
    assert_eq!(
        name(&h, copy),
        "",
        "a new box has no screen until one is picked"
    );
    press(&mut h, "ComboBox", "Screen\n");
    press(&mut h, "Button", "You lose");
    assert_eq!(name(&h, copy), "You lose");
    assert_eq!(name(&h, first), "", "the first box keeps its own");
    let link = h
        .app
        .logic
        .current()
        .unwrap()
        .graph
        .node(copy)
        .unwrap()
        .kind
        .link
        .clone();
    assert!(link.starts_with("screen:"), "{link}");

    // Renamed in Menus and HUD: the box follows, with no undo step of its
    // own, so one undo takes the rename back from both.
    let s = h
        .app
        .game_ui
        .doc
        .screens
        .iter_mut()
        .find(|s| s.name == "You lose")
        .unwrap();
    s.name = "Game over".into();
    wait(&mut h);
    assert_eq!(name(&h, copy), "Game over");
    h.app.undo();
    wait(&mut h);
    assert_eq!(
        name(&h, copy),
        "You lose",
        "undo brings the old name back to the box too"
    );
}

/// A 0.9.0 project: boxes and buttons that only name their screen. They
/// link to it by name once it opens, and from then on follow a rename.
#[test]
fn boxes_from_older_projects_link_by_name() {
    let mut h = harness("older");
    let mut you_win = tf_ui::ready::message("You win", "You win!");
    you_win.id = 0;
    h.app.game_ui.doc.screens.push(you_win);
    h.app.game_ui.after_load();
    h.app.add_behaviour(SCENE);
    let b = h.app.logic.current_mut().unwrap();
    let show = b.graph.add(
        tf_logic::LogicNode {
            name: "you win".into(),
            ..tf_logic::LogicNode::new(Op::ShowScreen)
        },
        [200.0, 40.0],
    );
    h.app.flush_logic_edits();
    wait(&mut h);
    let id = h.app.game_ui.doc.screens[0].id;
    assert_ne!(id, 0, "the screen got an id when it opened");
    assert_eq!(name(&h, show), "You win");
    h.app.game_ui.doc.screens[0].name = "Victory".into();
    wait(&mut h);
    assert_eq!(name(&h, show), "Victory");
}
