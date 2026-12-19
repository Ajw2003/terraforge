//! Menus and HUD in the whole app: undo, the scene file, and screens in Play.

use eframe::egui::{self, Event, PointerButton, Pos2, RawInput, pos2, vec2};
use tf_graph::{InPin, OutPin};
use tf_logic::{LogicNode, Op, SCENE, Value};

use crate::app::EditorApp;
use crate::layout::{LayoutState, Mode};
use crate::left_off::LeftOff;
use crate::settings::Settings;

fn editor(name: &str) -> EditorApp {
    let dir = std::env::temp_dir().join(format!("tf_game_ui_{}_{name}", std::process::id()));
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

#[test]
fn a_ready_made_screen_is_one_undo_step_and_saves_with_the_scene() {
    let mut a = editor("undo");
    a.set_mode(Mode::GameUi);
    assert!(a.game_ui.add_ready("HUD"));
    a.flush_game_ui_edits();
    assert_eq!(a.game_ui.doc.screens.len(), 1);
    a.undo();
    assert!(a.game_ui.doc.screens.is_empty());
    a.redo();
    assert_eq!(a.game_ui.doc.screens[0].name, "HUD");

    a.game_ui.add_ready("Main menu");
    a.flush_game_ui_edits();
    let bytes = a.scene_file(None).unwrap().to_bytes();
    let file = crate::project::SceneFile::from_bytes(&bytes).unwrap();
    let mut b = editor("load");
    b.load_scene_file(&file);
    assert_eq!(b.game_ui.doc, a.game_ui.doc);
    assert!(!b.history.can_undo());
}

/// Rules: When the button Play is pressed, Score becomes 7.
fn score_on_play(a: &mut EditorApp) {
    let mut b = tf_logic::Behaviour::new("Rules");
    let mut pressed = LogicNode::new(Op::ButtonPressed);
    pressed.name = "Play".into();
    let pressed = b.graph.add(pressed, [0.0, 0.0]);
    let mut set = LogicNode::new(Op::SetVariable);
    set.name = "Score".into();
    set.values[1] = Some(Value::Number(7.0));
    let set = b.graph.add(set, [200.0, 0.0]);
    b.graph
        .connect(
            OutPin {
                node: pressed,
                pin: 0,
            },
            InPin { node: set, pin: 0 },
        )
        .unwrap();
    a.logic.behaviours.insert(SCENE.into(), vec![b]);
}

fn frame(ctx: &egui::Context, a: &mut EditorApp, events: Vec<Event>) -> super::play::PlayUi {
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 760.0))),
        events,
        ..Default::default()
    };
    let mut got = super::play::PlayUi::default();
    let mut out = ctx.run_ui(input, |ui| {
        let rect = ui.max_rect();
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        got = a.game_ui_play_input(ui, &response);
    });
    out.textures_delta.clear();
    got
}

#[test]
fn the_main_menu_holds_the_game_until_play_is_pressed() {
    let mut a = editor("play");
    a.game_ui.add_ready("HUD");
    a.game_ui.add_ready("Main menu");
    score_on_play(&mut a);
    a.start_play();
    assert!(a.playing());
    let ctx = egui::Context::default();
    let first = frame(&ctx, &mut a, vec![]);
    assert!(first.pauses && first.wants_mouse);

    // Where Play is, in points.
    let s = a.play.session.as_ref().unwrap();
    let menu = a.game_ui.doc.screen_index("Main menu").unwrap();
    let play = tf_ui::model::walk(&a.game_ui.doc.screens[menu].elements)
        .into_iter()
        .find(|e| e.name == "Play")
        .unwrap()
        .id;
    let r = s.ui_laid.iter().find_map(|(_, l)| l.rect(play)).unwrap();
    let ppp = ctx.pixels_per_point();
    let at = pos2(r.centre()[0] / ppp, r.centre()[1] / ppp + 40.0);
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(&ctx, &mut a, vec![Event::PointerMoved(at), press(true)]);
    let after = frame(&ctx, &mut a, vec![Event::PointerMoved(at), press(false)]);
    assert!(!after.pauses, "Play hid the main menu");
    assert!(!after.wants_mouse, "the HUD has nothing to press");
    assert!(
        after.used_mouse,
        "the click pressed Play, so it doesn't lock the mouse"
    );
    // The press reaches the rules on the next step.
    let s = a.play.session.as_mut().unwrap();
    s.game.step_once(&tf_play::Actions::default());
    assert_eq!(s.game.ui_value("Score"), Some(7.0));
}

#[test]
fn show_screen_from_the_rules_brings_up_pause() {
    let mut a = editor("pause");
    a.game_ui.add_ready("HUD");
    a.game_ui.add_ready("Pause");
    let mut b = tf_logic::Behaviour::new("Rules");
    let start = b.graph.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
    let mut show = LogicNode::new(Op::ShowScreen);
    show.name = "pause".into();
    let show = b.graph.add(show, [200.0, 0.0]);
    b.graph
        .connect(
            OutPin {
                node: start,
                pin: 0,
            },
            InPin { node: show, pin: 0 },
        )
        .unwrap();
    a.logic.behaviours.insert(SCENE.into(), vec![b]);
    a.start_play();
    let ctx = egui::Context::default();
    assert!(!frame(&ctx, &mut a, vec![]).pauses);
    a.play
        .session
        .as_mut()
        .unwrap()
        .game
        .step_once(&tf_play::Actions::default());
    let now = frame(&ctx, &mut a, vec![]);
    assert!(now.pauses && now.wants_mouse);
    // The Pause screen is up, found by its name in any case.
    let s = a.play.session.as_mut().unwrap();
    let pause = a.game_ui.doc.screen_index("Pause").unwrap();
    assert!(s.ui.is_shown(pause));
}
