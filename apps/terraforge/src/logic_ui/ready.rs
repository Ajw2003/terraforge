//! Ready-made rules: whole behaviours of real, linked boxes, picked by what
//! they do in the game ("Collect when touched"), so a first game needs no
//! wiring. The boxes stay open to read and change, so they teach as well.

use crate::app::EditorApp;
use crate::sample_game::G;
use tf_graph::Graph;
use tf_logic::{Behaviour, Op, SCENE, Value};

/// One ready-made behaviour.
pub struct Ready {
    pub name: &'static str,
    /// What happens in the game, in plain words.
    pub does: &'static str,
    /// For the whole scene (score, clock), or for a thing (coin, sign).
    pub scene: bool,
    pub build: fn() -> Behaviour,
}

pub const READY: [Ready; 6] = [
    Ready {
        name: "Collect when touched",
        does: "When the player walks into it: plays the Coin sound, adds 1 to the score, then vanishes.",
        scene: false,
        build: || crate::sample_game::coin_rules(true),
    },
    Ready {
        name: "Spin around",
        does: "Turns all the time, a quarter turn a second, like a coin or a prize.",
        scene: false,
        build: spin,
    },
    Ready {
        name: "Bob up and down",
        does: "Floats gently up and down while playing.",
        scene: false,
        build: bob,
    },
    Ready {
        name: "Count the score",
        does: "Keeps Score: starts it at 0, and adds 1 each time something sends Coin.",
        scene: true,
        build: || score(false),
    },
    Ready {
        name: "Count the score and win at 5",
        does: "Keeps Score as Count the score does, and shows the You win screen at 5.",
        scene: true,
        build: || score(true),
    },
    Ready {
        name: "Countdown clock",
        does: "Starts a 60 second clock when play starts, and shows the Time's up screen when it ends.",
        scene: true,
        build: countdown,
    },
];

fn spin() -> Behaviour {
    let mut g = G(Graph::new());
    let step = g.add(Op::EveryStep, "");
    let me = g.add(Op::Me, "");
    let times = g.add(Op::Multiply, "");
    g.set(times, 1, Value::Number(90.0));
    let turn = g.add(Op::Turn, "");
    g.link(step, 0, turn, 0);
    g.link(me, 0, turn, 1);
    g.link(step, 1, times, 0);
    g.link(times, 0, turn, 3);
    g.behaviour("Spin around")
}

/// Moves by the change of 0.25 x sin(2t) each step: 0.5 x cos(2t) x seconds.
fn bob() -> Behaviour {
    let mut g = G(Graph::new());
    let step = g.add(Op::EveryStep, "");
    let played = g.add(Op::SecondsPlayed, "");
    let twice = g.add(Op::Multiply, "");
    g.set(twice, 1, Value::Number(2.0));
    let cos = g.add(Op::Cos, "");
    let half = g.add(Op::Multiply, "");
    g.set(half, 1, Value::Number(0.5));
    let per_step = g.add(Op::Multiply, "");
    let up = g.add(Op::MakePosition, "");
    let me = g.add(Op::Me, "");
    let mv = g.add(Op::MoveBy, "");
    g.link(played, 0, twice, 0);
    g.link(twice, 0, cos, 0);
    g.link(cos, 0, half, 0);
    g.link(half, 0, per_step, 0);
    g.link(step, 1, per_step, 1);
    g.link(per_step, 0, up, 1);
    g.link(step, 0, mv, 0);
    g.link(me, 0, mv, 1);
    g.link(up, 0, mv, 2);
    g.behaviour("Bob up and down")
}

fn score(win: bool) -> Behaviour {
    let mut g = G(Graph::new());
    let start = g.add(Op::PlayStarts, "");
    let zero = g.add(Op::SetVariable, "Score");
    g.set(zero, 1, Value::Number(0.0));
    g.link(start, 0, zero, 0);
    let coin = g.add(Op::MessageArrives, "Coin");
    let add = g.add(Op::ChangeVariable, "Score");
    g.set(add, 1, Value::Number(1.0));
    g.link(coin, 0, add, 0);
    if win {
        let score = g.add(Op::GetVariable, "Score");
        let at_least = g.add(Op::AtLeast, "");
        g.set(at_least, 1, Value::Number(5.0));
        let iff = g.add(Op::If, "");
        let show = g.add(Op::ShowScreen, "You win");
        g.link(add, 0, iff, 0);
        g.link(score, 0, at_least, 0);
        g.link(at_least, 0, iff, 1);
        g.link(iff, 0, show, 0);
    }
    let mut b = g.behaviour(if win {
        "Count the score and win at 5"
    } else {
        "Count the score"
    });
    // Public, so the scene's Inspector shows the score to change.
    for f in &mut b.fields {
        f.public = true;
    }
    b
}

fn countdown() -> Behaviour {
    let mut g = G(Graph::new());
    let start = g.add(Op::PlayStarts, "");
    let clock = g.add(Op::StartTimer, "Clock");
    g.set(clock, 1, Value::Number(60.0));
    g.link(start, 0, clock, 0);
    let ends = g.add(Op::TimerEnds, "Clock");
    let show = g.add(Op::ShowScreen, "Time's up");
    g.link(ends, 0, show, 0);
    g.behaviour("Countdown clock")
}

impl EditorApp {
    /// The ready-made rules that fit what the rules go on.
    pub fn ready_rules_for(owner: &str) -> impl Iterator<Item = &'static Ready> {
        let scene = owner == SCENE;
        let player = owner == tf_logic::PLAYER;
        READY.iter().filter(move |r| !player && r.scene == scene)
    }

    /// Add a ready-made behaviour to `owner`, with what it needs to work
    /// (the score on the scene, a trigger zone, the screen it shows, the
    /// Coin sound), as one step to undo.
    pub fn add_ready_rules(&mut self, owner: &str, ready: &Ready) {
        self.flush_logic_edits();
        self.flush_game_ui_edits();
        let before_logic = self.logic.behaviours.clone();
        let before_physics = self.physics.by_key.clone();
        let before_ui = self.game_ui.doc.clone();
        let mut also = Vec::new();

        let mut made = (ready.build)();
        made.name = ready.name.into();
        let list = self.logic.behaviours.entry(owner.to_owned()).or_default();
        list.push(made);
        let open = list.len() - 1;

        if ready.name == "Collect when touched" {
            let has_score = self
                .logic
                .behaviours
                .get(SCENE)
                .is_some_and(|l| l.iter().any(|b| b.fields.iter().any(|f| f.name == "Score")));
            if !has_score {
                self.logic
                    .behaviours
                    .entry(SCENE.into())
                    .or_default()
                    .push(score(false));
                also.push("Count the score on the whole scene");
            }
            let physics = self.physics.by_key.entry(owner.to_owned()).or_default();
            if !physics.trigger_zone {
                physics.trigger_zone = true;
                also.push("Trigger zone in its Physics, so the player passes through");
            }
            if !self.sound.store.contains("Coin.wav") {
                crate::guide::add_coin_sound(self);
                also.push("a Coin sound");
            }
        }
        for (screen, words) in [
            ("You win", "You found them all!"),
            ("Time's up", "Time's up!"),
        ] {
            let shows = self.logic.behaviours[owner][open]
                .graph
                .nodes()
                .iter()
                .any(|n| n.kind.op == Op::ShowScreen && n.kind.name == screen);
            if shows && !self.game_ui.doc.screens.iter().any(|s| s.name == screen) {
                self.game_ui
                    .doc
                    .add_screen(tf_ui::ready::message(screen, words));
                self.game_ui.after_load();
                also.push(if screen == "You win" {
                    "a You win screen"
                } else {
                    "a Time's up screen"
                });
            }
        }

        // One step to undo: rules, physics and screens together.
        tf_logic::link_scene(&mut self.logic.behaviours);
        self.logic.committed = self.logic.behaviours.clone();
        self.game_ui.committed = self.game_ui.doc.clone();
        let label = format!("Added the ready-made rules {}", ready.name);
        let mut snap = crate::history::Snapshot::logic(
            before_logic,
            self.logic.controls.clone(),
            self.logic.layers.clone(),
        );
        if before_physics != self.physics.by_key {
            snap.physics = Some(before_physics);
        }
        if before_ui != self.game_ui.doc {
            snap.ui = Some(Box::new(before_ui));
        }
        self.history.push(label, snap);

        self.logic.owner = Some(owner.to_owned());
        self.logic.open = open;
        self.logic.view = crate::graph_view::GraphView::default();
        self.message = if also.is_empty() {
            format!("Added {}: {} You can undo this.", ready.name, ready.does)
        } else {
            format!(
                "Added {}: {} Also added {}. You can undo this.",
                ready.name,
                ready.does,
                also.join(", ")
            )
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::LayoutState;

    fn editor() -> EditorApp {
        let dir = std::env::temp_dir().join(format!("tf_ready_rules_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        EditorApp::start(
            dir,
            crate::settings::Settings::default(),
            crate::left_off::LeftOff::default(),
            LayoutState::default(),
            None,
        )
    }

    /// Every ready-made behaviour is free of Things to fix, so a beginner
    /// never starts from a warning.
    #[test]
    fn every_ready_made_rule_has_nothing_to_fix() {
        for r in &READY {
            let b = (r.build)();
            let issues = tf_logic::check(&b);
            assert!(issues.is_empty(), "{}: {issues:?}", r.name);
            assert!(
                r.does.split_whitespace().count() <= 20,
                "{}: keep it short",
                r.name
            );
        }
    }

    /// Collect when touched on a fresh coin makes a coin you can pick up:
    /// the scene gets the score, the coin a trigger zone and a sound, and
    /// one Ctrl+Z takes it all back.
    #[test]
    fn collect_when_touched_brings_what_it_needs_and_undoes_in_one_step() {
        let mut a = editor();
        a.mode = crate::layout::Mode::Model;
        let spot = a.new_model_spot();
        let id = crate::sample_game::add_coin(&mut a, spot);
        let key = crate::physics_ui::model_key(id);
        a.physics.by_key.remove(&key);
        a.flush_model_edits();
        a.history = Default::default();
        let collect = READY
            .iter()
            .find(|r| r.name == "Collect when touched")
            .unwrap();
        a.add_ready_rules(&key, collect);
        assert_eq!(a.logic.behaviours[&key].len(), 1);
        assert!(
            a.logic.behaviours[SCENE]
                .iter()
                .any(|b| b.name == "Count the score")
        );
        assert!(a.physics.by_key[&key].trigger_zone);
        assert!(a.sound.store.contains("Coin.wav"));
        assert!(a.message.contains("Also added"), "{}", a.message);
        a.undo();
        assert!(a.logic.behaviours.get(&key).is_none_or(|l| l.is_empty()));
        assert!(!a.physics.by_key.get(&key).is_some_and(|p| p.trigger_zone));
    }

    /// The scene's score and win, and the clock, bring their screens.
    #[test]
    fn scene_rules_bring_their_screens() {
        let mut a = editor();
        let win = READY
            .iter()
            .find(|r| r.name == "Count the score and win at 5")
            .unwrap();
        a.add_ready_rules(SCENE, win);
        let clock = READY.iter().find(|r| r.name == "Countdown clock").unwrap();
        a.add_ready_rules(SCENE, clock);
        let names: Vec<_> = a
            .game_ui
            .doc
            .screens
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert!(
            names.contains(&"You win") && names.contains(&"Time's up"),
            "{names:?}"
        );
        assert_eq!(EditorApp::ready_rules_for(SCENE).count(), 3);
        assert_eq!(EditorApp::ready_rules_for(tf_logic::PLAYER).count(), 0);
    }

    /// Spin around turns its thing and Bob up and down moves it, in play.
    #[test]
    fn spin_and_bob_move_their_thing_in_play() {
        let mut a = editor();
        a.mode = crate::layout::Mode::Model;
        let spot = a.new_model_spot();
        let id = crate::sample_game::add_coin(&mut a, spot);
        let key = crate::physics_ui::model_key(id);
        for name in ["Spin around", "Bob up and down"] {
            let r = READY.iter().find(|r| r.name == name).unwrap();
            a.add_ready_rules(&key, r);
        }
        a.mode = crate::layout::Mode::Scene;
        a.start_play();
        let s = a.play.session.as_mut().expect("plays");
        let thing = crate::play::MODEL_BIT | id;
        let start = s.game.world.pose(thing).expect("in play");
        for _ in 0..30 {
            s.game.frame(1.0 / 60.0, &tf_play::Actions::default(), &[]);
        }
        assert!(s.game.error().is_none(), "{:?}", s.game.error());
        let now = s.game.world.pose(thing).unwrap();
        assert!(
            now.rotation.angle_between(start.rotation) > 0.3,
            "it turned"
        );
        assert!(
            (now.position.y - start.position.y).abs() > 0.05,
            "it floated"
        );
    }
}
