//! Coin hunt, made by code: the small game the "A small game" guides make,
//! for `--build-sample-game` (the release checks build and play it on each
//! computer) and for tests. Hills, five coins in a row in front of the
//! camera, a main menu, a HUD with the score, and screens for winning and
//! for running out of time.

use tf_core::glam::Vec3;
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{Behaviour, LogicNode, Op, SCENE, Value};

use crate::app::EditorApp;

struct G(Graph<LogicNode>);

impl G {
    fn add(&mut self, op: Op, name: &str) -> NodeId {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        self.0.add(n, [0.0, 0.0])
    }
    fn link(&mut self, a: NodeId, out: usize, b: NodeId, inp: usize) {
        let _ = self
            .0
            .connect(OutPin { node: a, pin: out }, InPin { node: b, pin: inp });
    }
    fn set(&mut self, n: NodeId, pin: usize, v: Value) {
        if let Some(node) = self.0.node_mut(n) {
            node.kind.values[pin] = Some(v);
        }
    }
    fn behaviour(self, name: &str) -> Behaviour {
        let mut b = Behaviour {
            name: name.into(),
            graph: self.0,
            ..Default::default()
        };
        b.declare_missing();
        b
    }
}

/// The coin's rules: the player walks in, the scene hears of it, the coin goes.
fn coin_rules(sound: bool) -> Behaviour {
    let mut g = G(Graph::new());
    let enters = g.add(Op::SomethingEnters, "");
    let is_player = g.add(Op::IsPlayer, "");
    let iff = g.add(Op::If, "");
    let send = g.add(Op::SendMessage, "Coin");
    let destroy = g.add(Op::Destroy, "");
    g.link(enters, 1, is_player, 0);
    g.link(enters, 0, iff, 0);
    g.link(is_player, 0, iff, 1);
    if sound {
        let play = g.add(Op::PlaySound, "Coin");
        g.link(iff, 0, play, 0);
        g.link(play, 0, send, 0);
    } else {
        g.link(iff, 0, send, 0);
    }
    g.link(send, 0, destroy, 0);
    g.behaviour("Coin")
}

/// The whole scene's rules: score from 0 and a 60 second clock when Play is
/// pressed, a coin adds 1, five wins, and the clock running out loses.
fn scene_rules() -> Behaviour {
    let mut g = G(Graph::new());
    let play = g.add(Op::ButtonPressed, "Play");
    let zero = g.add(Op::SetVariable, "Score");
    g.set(zero, 1, Value::Number(0.0));
    let clock = g.add(Op::StartTimer, "Clock");
    g.set(clock, 1, Value::Number(60.0));
    g.link(play, 0, zero, 0);
    g.link(zero, 0, clock, 0);

    let coin = g.add(Op::MessageArrives, "Coin");
    let add = g.add(Op::ChangeVariable, "Score");
    g.set(add, 1, Value::Number(1.0));
    let score = g.add(Op::GetVariable, "Score");
    let at_least = g.add(Op::AtLeast, "");
    g.set(at_least, 1, Value::Number(5.0));
    let iff = g.add(Op::If, "");
    let win = g.add(Op::ShowScreen, "You win");
    g.link(coin, 0, add, 0);
    g.link(add, 0, iff, 0);
    g.link(score, 0, at_least, 0);
    g.link(at_least, 0, iff, 1);
    g.link(iff, 0, win, 0);

    let ends = g.add(Op::TimerEnds, "Clock");
    let lose = g.add(Op::ShowScreen, "Time's up");
    g.link(ends, 0, lose, 0);
    let mut b = g.behaviour("Coin hunt");
    for f in &mut b.fields {
        f.public = true;
    }
    b
}

/// A screen with one line of big text in the middle, that pauses the game.
fn message_screen(name: &str, text: &str) -> tf_ui::Screen {
    let line = tf_ui::Element::new(
        "Message",
        tf_ui::Kind::Text(tf_ui::TextEl {
            text: text.into(),
            style: tf_ui::TextStyle {
                size: 96.0,
                shadow: true,
                ..Default::default()
            },
        }),
        tf_ui::Place::at([0.5, 0.5], [0.0, 0.0], [1200.0, 160.0]),
    );
    tf_ui::Screen {
        name: name.into(),
        pauses_game: true,
        dim_behind: true,
        elements: vec![line],
        ..Default::default()
    }
}

/// Make Coin hunt in `a` (a fresh scene). With `sound`, the coins play the
/// scene's sound called Coin, which must be in the scene.
pub fn coin_hunt(a: &mut EditorApp, sound: bool) {
    a.mode = crate::layout::Mode::Model;
    let ahead = a.new_model_spot();
    let back = a.camera.forward() * Vec3::new(1.0, 0.0, 1.0);
    let step = back.normalize_or_zero() * -3.0;
    let mut rules = vec![];
    for i in 0..5 {
        a.add_shape(
            "Coin",
            tf_model::Primitive::Cylinder {
                radius: 0.5,
                height: 0.12,
                sides: 24,
            },
        );
        let id = a.models.doc.active.expect("the coin");
        let at = ahead - step * (i as f32 + 1.0);
        let ground = a.terrain.sample(at.x, at.z);
        if let Some(m) = a.models.doc.list.models.iter_mut().find(|m| m.id == id) {
            m.transform.translation = Vec3::new(at.x, ground + 0.8, at.z);
        }
        let key = crate::physics_ui::model_key(id);
        a.physics.by_key.insert(
            key.clone(),
            tf_physics::Settings {
                trigger_zone: true,
                ..Default::default()
            },
        );
        rules.push((key, vec![coin_rules(sound)]));
    }
    a.models.generation += 1;
    for (key, r) in rules {
        a.logic.behaviours.insert(key, r);
    }
    a.logic.behaviours.insert(SCENE.into(), vec![scene_rules()]);
    a.game_ui.add_ready("Main menu");
    a.game_ui.add_ready("HUD");
    a.game_ui
        .doc
        .add_screen(message_screen("You win", "You found every coin!"));
    a.game_ui
        .doc
        .add_screen(message_screen("Time's up", "Time's up!"));
    a.game_ui.after_load();
    // The main menu's title says the game's name, as the guide has you type.
    fn title(e: &mut tf_ui::Element) {
        if e.name == "Title"
            && let tf_ui::Kind::Text(t) = &mut e.kind
        {
            t.text = "Coin hunt".into();
        }
        e.children.iter_mut().for_each(title);
    }
    for s in &mut a.game_ui.doc.screens {
        s.elements.iter_mut().for_each(title);
    }
    a.build.settings.name = "Coin hunt".into();
    a.play.kind = tf_play::PlayerKind::ThirdPerson;
    a.mode = crate::layout::Mode::Scene;
    a.flush_logic_edits();
    a.flush_game_ui_edits();
}

/// `--build-sample-game <folder>`: Coin hunt, built with this program.
pub fn build_sample(folder: &std::path::Path) -> i32 {
    let work = std::env::temp_dir().join("terraforge-sample-game");
    let _ = std::fs::create_dir_all(&work);
    let mut a = EditorApp::start(
        work.clone(),
        Default::default(),
        Default::default(),
        Default::default(),
        None,
    );
    coin_hunt(&mut a, false);
    let bytes = match a.game_file_bytes(None) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Couldn't write the game file: {e}");
            return 1;
        }
    };
    let source = match crate::build_game::this_program() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    match crate::build_game::build(&source, folder, "Coin hunt", &bytes, None, &work) {
        Ok(b) => {
            println!("Built Coin hunt in {}", b.folder.display());
            0
        }
        Err(e) => {
            eprintln!("Build game didn't finish: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> EditorApp {
        let dir = std::env::temp_dir().join(format!("tf-sample-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        EditorApp::start(
            dir,
            Default::default(),
            Default::default(),
            Default::default(),
            None,
        )
    }

    /// Coin hunt plays as the guides say it should: Play on the main menu
    /// starts the clock, five coins win, and the time running out loses.
    #[test]
    fn coin_hunt_can_be_won_and_lost() {
        let mut a = editor();
        coin_hunt(&mut a, false);
        assert!(
            a.before_build()
                .iter()
                .all(|c| c.light != tf_budget::Light::Over),
            "{:?}",
            a.before_build()
        );
        a.start_play();
        assert!(a.playing());
        let s = a.play.session.as_mut().unwrap();
        s.game.press_buttons(&["Play".to_string()]);
        let coins: Vec<u64> = (0..5)
            .map(|i| crate::play::MODEL_BIT | a.models.doc.list.models[i].id)
            .collect();
        let s = a.play.session.as_mut().unwrap();
        for _ in 0..2 {
            s.game.frame(1.0 / 60.0, &tf_play::Actions::default(), &[]);
        }
        // Each coin in turn comes to the player, as if they walked to it.
        for c in &coins {
            assert!(s.game.world.pose(*c).is_some(), "coin in play");
            let at = s.game.world.player_position();
            s.game.world.set_position(*c, at);
            for _ in 0..10 {
                s.game.frame(1.0 / 60.0, &tf_play::Actions::default(), &[]);
            }
        }
        assert!(s.game.error().is_none(), "{:?}", s.game.error());
        assert_eq!(s.game.ui_value("Score"), Some(5.0));
        for c in &coins {
            assert!(s.game.world.pose(*c).is_none(), "coin destroyed");
        }
        let shown: Vec<_> = s
            .game
            .take_screen_changes()
            .into_iter()
            .filter_map(|c| match c {
                tf_logic::ScreenChange::Show(n) => Some(n),
                _ => None,
            })
            .collect();
        assert_eq!(shown, vec!["You win".to_string()]);
        a.stop_play(None);

        // Again, standing still: the clock runs out.
        a.start_play();
        let s = a.play.session.as_mut().unwrap();
        s.game.press_buttons(&["Play".to_string()]);
        for _ in 0..(61 * 60) {
            s.game.frame(1.0 / 60.0, &tf_play::Actions::default(), &[]);
        }
        let shown: Vec<_> = s.game.take_screen_changes();
        assert!(
            shown.contains(&tf_logic::ScreenChange::Show("Time's up".into())),
            "{shown:?}"
        );
    }
}
