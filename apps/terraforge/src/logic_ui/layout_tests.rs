//! The Logic layout done as a person does it, with real keys and mouse
//! clicks: renaming in the Inspector and the Logic list, and opening the
//! Add a box search with a right-click or Space on the canvas. Each of
//! these once looked fine in tests that set values directly, and did
//! nothing on a real screen.

use super::{DefPick, LeftTab};
use crate::app::EditorApp;
use crate::layout::Mode;
use crate::monkey::{Harness, Widget};
use eframe::egui;
use tf_logic::{Op, SCENE};

fn harness(name: &str) -> Harness<EditorApp> {
    let dir = std::env::temp_dir().join(format!("tf_layout_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Harness::<EditorApp>::new(&dir);
    h.app.set_mode(Mode::Logic);
    h.app.add_behaviour(SCENE);
    h.app.flush_logic_edits();
    wait(&mut h, 5);
    h
}

fn wait(h: &mut Harness<EditorApp>, frames: usize) {
    for _ in 0..frames {
        h.run_with_ctx(|_, _| {});
    }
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

/// A spot on the empty canvas, away from the boxes.
fn empty_canvas(h: &Harness<EditorApp>) -> egui::Pos2 {
    let r = h.app.logic.view.screen_rect([0.0, 0.0], [1.0e5, 1.0e5]);
    egui::pos2(r.right() - 60.0, r.bottom() - 60.0)
}

#[test]
fn renaming_a_field_in_the_inspector_takes_the_new_name() {
    let mut h = harness("field");
    h.app
        .logic
        .current_mut()
        .unwrap()
        .fields
        .push(tf_logic::Field::new("score", tf_logic::PinKind::Number));
    h.app.flush_logic_edits();
    h.app.logic.picked_def = Some(DefPick::Field(0));
    wait(&mut h, 3);
    let name = find(&h, "TextInput", "Name\nThe field's C# name");
    assert!(h.type_letters(&name, "lives"));
    wait(&mut h, 3);
    let b = h.app.logic.current().unwrap();
    assert_eq!(b.fields[0].name, "lives", "the field keeps its old name");
}

#[test]
fn renaming_the_behaviour_in_the_inspector_takes_the_new_name() {
    let mut h = harness("behaviour");
    let name = find(&h, "TextInput", "Name\nThe behaviour's name");
    assert!(h.type_letters(&name, "Coin rules"));
    wait(&mut h, 3);
    assert_eq!(h.app.logic.current().unwrap().name, "Coin rules");
}

#[test]
fn renaming_the_behaviour_in_the_logic_list_takes_the_new_name() {
    let mut h = harness("list");
    h.app.logic.left_tab = LeftTab::List;
    let rename = find(&h, "Button", "Rename");
    let r = h.rect_of(&rename).unwrap();
    h.mouse_click(r.center(), egui::PointerButton::Primary);
    let name = find(&h, "TextInput", "Name\nEnter keeps the new name");
    assert!(h.type_letters(&name, "Door"));
    wait(&mut h, 3);
    assert_eq!(h.app.logic.current().unwrap().name, "Door");
    assert_eq!(h.app.logic.renaming, None, "the list leaves renaming");
}

#[test]
fn space_over_the_canvas_opens_the_add_search_and_it_stays_open() {
    let mut h = harness("space");
    let at = empty_canvas(&h);
    h.key_at(at, egui::Key::Space);
    wait(&mut h, 5);
    assert!(
        h.app.logic.adder.is_some(),
        "Space opened nothing, or it closed at once"
    );
    // The search box has the keyboard already: type, as on a keyboard.
    find(&h, "TextInput", "Search boxes");
    h.keyboard("timer");
    wait(&mut h, 3);
    let before = h.app.logic.current().unwrap().graph.nodes().len();
    let pick = find(&h, "Button", "Start timer");
    let r = h.rect_of(&pick).unwrap();
    h.mouse_click(r.center(), egui::PointerButton::Primary);
    let b = h.app.logic.current().unwrap();
    assert_eq!(b.graph.nodes().len(), before + 1, "picking a box adds it");
    assert!(b.graph.nodes().iter().any(|n| n.kind.op == Op::StartTimer));
    assert!(
        h.app.logic.adder.is_none(),
        "the search closes after adding"
    );
}

#[test]
fn right_click_add_a_box_here_opens_the_search_and_it_stays_open() {
    let mut h = harness("menu");
    let at = empty_canvas(&h);
    h.mouse_click(at, egui::PointerButton::Secondary);
    let item = find(&h, "Button", "Add a box here");
    let r = h.rect_of(&item).unwrap();
    h.mouse_click(r.center(), egui::PointerButton::Primary);
    wait(&mut h, 5);
    assert!(
        h.app.logic.adder.is_some(),
        "the Add a box search closed as soon as it opened"
    );
    find(&h, "TextInput", "Search boxes");
}

/// Click a text box with the mouse, type on the keyboard, then press
/// Enter, as a person does.
fn click_and_type(h: &mut Harness<EditorApp>, w: &Widget, text: &str) {
    let r = h.rect_of(w).expect("the box is on screen");
    h.mouse_click(
        r.right_center() - egui::vec2(4.0, 0.0),
        egui::PointerButton::Primary,
    );
    h.keyboard(text);
    h.press_key(egui::Key::Enter);
    wait(h, 3);
}

#[test]
fn renaming_a_field_with_mouse_and_keyboard_takes_the_new_name() {
    let mut h = harness("field_real");
    h.app
        .logic
        .current_mut()
        .unwrap()
        .fields
        .push(tf_logic::Field::new("score", tf_logic::PinKind::Number));
    h.app.flush_logic_edits();
    h.app.logic.picked_def = Some(DefPick::Field(0));
    wait(&mut h, 3);
    let name = find(&h, "TextInput", "Name\nThe field's C# name");
    click_and_type(&mut h, &name, "Best");
    let b = h.app.logic.current().unwrap();
    assert_eq!(
        b.fields[0].name, "scoreBest",
        "typing at the end of the name and pressing Enter"
    );
}

#[test]
fn renaming_the_behaviour_with_mouse_and_keyboard_takes_the_new_name() {
    let mut h = harness("behaviour_real");
    let name = find(&h, "TextInput", "Name\nThe behaviour's name");
    click_and_type(&mut h, &name, "x");
    assert_eq!(h.app.logic.current().unwrap().name, "Rules 1x");
}

#[test]
fn a_field_name_typed_then_clicking_the_canvas_keeps_the_new_name() {
    let mut h = harness("field_click_away");
    h.app
        .logic
        .current_mut()
        .unwrap()
        .fields
        .push(tf_logic::Field::new("score", tf_logic::PinKind::Number));
    h.app.flush_logic_edits();
    h.app.logic.picked_def = Some(DefPick::Field(0));
    wait(&mut h, 3);
    let name = find(&h, "TextInput", "Name\nThe field's C# name");
    let r = h.rect_of(&name).unwrap();
    h.mouse_click(
        r.right_center() - egui::vec2(4.0, 0.0),
        egui::PointerButton::Primary,
    );
    h.keyboard("Best");
    // Click a box on the canvas: the Inspector then shows the box.
    let id = h.app.logic.current().unwrap().graph.nodes()[0].id;
    let n = h.app.logic.current().unwrap().graph.node(id).unwrap();
    let at = h
        .app
        .logic
        .view
        .screen_rect(n.pos, crate::graph_view::node_size(&n.kind))
        .center();
    h.mouse_click(at, egui::PointerButton::Primary);
    wait(&mut h, 3);
    let b = h.app.logic.current().unwrap();
    assert_eq!(
        b.fields[0].name, "scoreBest",
        "clicking away keeps what was typed"
    );
}

#[test]
fn a_field_name_typed_then_picking_another_field_keeps_the_new_name() {
    let mut h = harness("field_pick_other");
    for n in ["score", "health"] {
        h.app
            .logic
            .current_mut()
            .unwrap()
            .fields
            .push(tf_logic::Field::new(n, tf_logic::PinKind::Number));
    }
    h.app.flush_logic_edits();
    h.app.logic.picked_def = Some(DefPick::Field(0));
    wait(&mut h, 3);
    let name = find(&h, "TextInput", "Name\nThe field's C# name");
    let r = h.rect_of(&name).unwrap();
    h.mouse_click(
        r.right_center() - egui::vec2(4.0, 0.0),
        egui::PointerButton::Primary,
    );
    h.keyboard("Best");
    // Pick the other field in the Logic list, on the left.
    let other = find(&h, "Button", "health");
    let r = h.rect_of(&other).unwrap();
    h.mouse_click(r.center(), egui::PointerButton::Primary);
    wait(&mut h, 3);
    let b = h.app.logic.current().unwrap();
    assert_eq!(
        b.fields[0].name, "scoreBest",
        "picking something else keeps what was typed"
    );
}

/// Space as a keyboard sends it: the key and a space of text.
fn space_at(h: &mut Harness<EditorApp>, at: egui::Pos2) {
    h.mouse_move(at);
    h.keyboard(" ");
    wait(h, 3);
}

#[test]
fn space_after_clicking_a_button_still_opens_the_add_search() {
    let mut h = harness("space_after_button");
    // Press Add a behaviour with the mouse, as people do first.
    let add = find(&h, "Button", "Add a behaviour");
    let r = h.rect_of(&add).unwrap();
    h.mouse_click(r.center(), egui::PointerButton::Primary);
    let behaviours = h.app.logic.behaviours.get(SCENE).map_or(0, Vec::len);
    let at = empty_canvas(&h);
    space_at(&mut h, at);
    assert!(
        h.app.logic.adder.is_some(),
        "Space over the canvas opened nothing"
    );
    assert_eq!(
        h.app.logic.behaviours.get(SCENE).map_or(0, Vec::len),
        behaviours,
        "Space pressed the last button clicked again"
    );
}

#[test]
fn space_after_clicking_the_canvas_opens_the_add_search() {
    let mut h = harness("space_after_canvas");
    let at = empty_canvas(&h);
    h.mouse_click(at, egui::PointerButton::Primary);
    space_at(&mut h, at);
    assert!(
        h.app.logic.adder.is_some(),
        "Space over the canvas opened nothing"
    );
}

#[test]
fn space_after_a_right_click_menu_still_opens_the_add_search() {
    let mut h = harness("space_after_menu");
    let at = empty_canvas(&h);
    // Open the right-click menu, then close it by clicking the canvas.
    h.mouse_click(at, egui::PointerButton::Secondary);
    h.mouse_click(at, egui::PointerButton::Primary);
    wait(&mut h, 3);
    space_at(&mut h, at);
    assert!(
        h.app.logic.adder.is_some(),
        "Space over the canvas opened nothing"
    );
}

#[test]
fn space_after_picking_a_box_opens_the_add_search() {
    let mut h = harness("space_after_pick");
    let id = h.app.logic.current().unwrap().graph.nodes()[0].id;
    let n = h.app.logic.current().unwrap().graph.node(id).unwrap();
    let r = h
        .app
        .logic
        .view
        .screen_rect(n.pos, crate::graph_view::node_size(&n.kind));
    h.mouse_click(r.center(), egui::PointerButton::Primary);
    let at = empty_canvas(&h);
    space_at(&mut h, at);
    assert!(
        h.app.logic.adder.is_some(),
        "Space over the canvas opened nothing"
    );
}

#[test]
fn space_after_typing_a_name_and_clicking_the_canvas_opens_the_add_search() {
    let mut h = harness("space_after_typing");
    h.app
        .logic
        .current_mut()
        .unwrap()
        .fields
        .push(tf_logic::Field::new("score", tf_logic::PinKind::Number));
    h.app.flush_logic_edits();
    h.app.logic.picked_def = Some(DefPick::Field(0));
    wait(&mut h, 3);
    let name = find(&h, "TextInput", "Name\nThe field's C# name");
    let r = h.rect_of(&name).unwrap();
    h.mouse_click(
        r.right_center() - egui::vec2(4.0, 0.0),
        egui::PointerButton::Primary,
    );
    h.keyboard("s");
    // Pick the field in the list again, then go to the canvas.
    let row = find(&h, "Button", "score");
    let r = h.rect_of(&row).unwrap();
    h.mouse_click(r.center(), egui::PointerButton::Primary);
    let at = empty_canvas(&h);
    h.mouse_click(at, egui::PointerButton::Primary);
    space_at(&mut h, at);
    assert!(
        h.app.logic.adder.is_some(),
        "Space over the canvas opened nothing"
    );
}

#[test]
fn space_while_a_button_has_keyboard_focus_still_opens_the_add_search() {
    let mut h = harness("space_button_focus");
    // Tab gives a button or list row the keyboard focus, as a click on
    // one can on some systems. That focus is not typing, so Space still
    // belongs to the canvas.
    for _ in 0..20 {
        h.press_key(egui::Key::Tab);
        if h.ctx_focused().is_some() && !h.text_edit_focused() {
            break;
        }
    }
    assert!(
        h.ctx_focused().is_some() && !h.text_edit_focused(),
        "Tab focused no button"
    );
    let at = empty_canvas(&h);
    space_at(&mut h, at);
    assert!(
        h.app.logic.adder.is_some(),
        "Space opened nothing while a button had focus"
    );
}

#[test]
fn space_with_the_mouse_off_the_canvas_opens_the_add_search_in_its_middle() {
    let mut h = harness("space_off_canvas");
    let row = find(&h, "Button", "Logic list");
    let r = h.rect_of(&row).unwrap();
    space_at(&mut h, r.center());
    let a = h
        .app
        .logic
        .adder
        .as_ref()
        .expect("Space with the mouse on the left opened nothing");
    let canvas = h.app.logic.view.screen_rect([0.0, 0.0], [1.0e5, 1.0e5]);
    assert!(
        canvas.contains(a.screen),
        "the search opened off the canvas at {:?}",
        a.screen
    );
}

#[test]
fn space_while_typing_a_name_types_a_space_and_opens_nothing() {
    let mut h = harness("space_typing");
    let name = find(&h, "TextInput", "Name\nThe behaviour's name");
    let r = h.rect_of(&name).unwrap();
    h.mouse_click(
        r.right_center() - egui::vec2(4.0, 0.0),
        egui::PointerButton::Primary,
    );
    assert!(
        h.text_edit_focused(),
        "clicking the name box did not focus it"
    );
    h.keyboard(" ");
    wait(&mut h, 2);
    assert!(
        h.app.logic.adder.is_none(),
        "Space in a name box opened the box search"
    );
}

#[test]
fn tidy_up_in_the_strip_above_the_canvas_puts_the_boxes_in_columns() {
    let mut h = harness("tidy");
    // A second box dropped on top of When play starts, and linked to it.
    let b = h.app.logic.current_mut().unwrap();
    let start = b.graph.nodes()[0].id;
    let start_pos = b.graph.nodes()[0].pos;
    let wait_box = b.graph.add(tf_logic::LogicNode::new(Op::Wait), start_pos);
    b.graph
        .connect(
            tf_graph::OutPin {
                node: start,
                pin: 0,
            },
            tf_graph::InPin {
                node: wait_box,
                pin: 0,
            },
        )
        .unwrap();
    h.app.flush_logic_edits();
    wait(&mut h, 3);
    let tidy = find(&h, "Button", "Tidy up");
    let r = h.rect_of(&tidy).unwrap();
    h.mouse_click(r.center(), egui::PointerButton::Primary);
    let g = &h.app.logic.current().unwrap().graph;
    let (a, w) = (g.node(start).unwrap().pos, g.node(wait_box).unwrap().pos);
    assert_eq!(a, start_pos, "When play starts moved");
    assert!(
        w[0] > a[0],
        "the linked box is not in a column to the right"
    );
    assert_eq!(
        h.app.history.recent().next(),
        Some("Tidied up the boxes"),
        "Tidy up is not in the undo history"
    );
}
