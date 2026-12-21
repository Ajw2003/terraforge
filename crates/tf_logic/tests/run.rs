//! Logic graphs running in Play mode: events, actions, Wait, Repeat,
//! variables, timers, keys, mistakes that pause play, the same game every
//! time, and C# behaviours beside the graphs. docs/engine/logic.md.

use tf_core::glam::{Quat, Vec2, Vec3};
use tf_graph::{Graph, InPin, NodeId, OutPin};
use tf_logic::{Behaviour, Behaviours, Game, KeyChange, LogicNode, Op, SCENE, ThingRef, Value};
use tf_physics::{Moves, Shape, resolve};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, PlayerSettings, Pose, SceneThing, Settings,
};

/// A small graph builder for tests.
struct G(Graph<LogicNode>);

impl G {
    fn new() -> Self {
        Self(Graph::new())
    }
    fn add(&mut self, op: Op) -> NodeId {
        self.0.add(LogicNode::new(op), [0.0, 0.0])
    }
    fn named(&mut self, op: Op, name: &str) -> NodeId {
        let mut n = LogicNode::new(op);
        n.name = name.into();
        self.0.add(n, [0.0, 0.0])
    }
    fn number(&mut self, v: f32) -> NodeId {
        let mut n = LogicNode::new(Op::Number);
        n.constant = Some(Value::Number(v));
        self.0.add(n, [0.0, 0.0])
    }
    fn set(&mut self, node: NodeId, pin: usize, v: Value) {
        self.0.node_mut(node).unwrap().kind.values[pin] = Some(v);
    }
    fn link(&mut self, from: NodeId, out: usize, to: NodeId, inp: usize) {
        self.0
            .connect(
                OutPin {
                    node: from,
                    pin: out,
                },
                InPin { node: to, pin: inp },
            )
            .unwrap();
    }
    fn behaviour(self, name: &str) -> Behaviour {
        Behaviour {
            name: name.into(),
            graph: self.0,
            ..Default::default()
        }
    }
}

fn cube() -> Vec<Vec3> {
    let mut p = Vec::new();
    for x in [-0.5, 0.5] {
        for y in [0.0, 1.0] {
            for z in [-0.5, 0.5] {
                p.push(Vec3::new(x, y, z));
            }
        }
    }
    p
}

fn thing(id: u64, key: &str, settings: Settings, at: Vec3, scale: f32) -> SceneThing {
    SceneThing {
        id,
        name: format!("{key} {id}"),
        key: key.into(),
        shape: resolve(&settings, &cube(), &[]).ok(),
        settings,
        pose: Pose {
            position: at,
            rotation: Quat::IDENTITY,
        },
        scale,
    }
}

fn world(things: Vec<SceneThing>, kind: PlayerKind) -> PlayWorld {
    PlayWorld::new(
        &PlayScene {
            ground: Ground::flat(65, 65, 1.0, 0.0),
            things,
            start: Vec3::new(32.0, 1.7, 40.0),
            yaw: 0.0,
            pitch: 0.0,
            character: None,
        },
        kind,
        PlayerSettings::default(),
    )
}

fn scene_rules(b: Behaviour) -> Behaviours {
    Behaviours::from([(SCENE.to_string(), vec![b])])
}

fn run(g: &mut Game, steps: usize, a: &Actions) {
    for _ in 0..steps {
        g.frame(1.0 / 60.0, a, &[]);
    }
}

#[test]
fn hello_when_play_starts() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let show = g.add(Op::ShowText);
    g.set(show, 1, Value::Text("Hello".into()));
    g.link(start, 0, show, 0);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Greeting")),
    );
    assert_eq!(game.shown_text(), None);
    run(&mut game, 1, &Actions::default());
    assert_eq!(game.shown_text(), Some("Hello"));
    run(&mut game, 300, &Actions::default());
    assert_eq!(game.shown_text(), None, "the text goes after a few seconds");
}

#[test]
fn a_door_opens_when_the_player_walks_into_its_zone() {
    // The zone sends Open when the player goes in; the door moves up 3 m.
    let mut zone = G::new();
    let enters = zone.add(Op::SomethingEnters);
    let is_player = zone.add(Op::IsPlayer);
    let iff = zone.add(Op::If);
    let send = zone.named(Op::SendMessage, "Open");
    zone.link(enters, 1, is_player, 0);
    zone.link(enters, 0, iff, 0);
    zone.link(is_player, 0, iff, 1);
    zone.link(iff, 0, send, 0);
    let mut door = G::new();
    let got = door.named(Op::MessageArrives, "Open");
    let mv = door.add(Op::MoveBy);
    door.set(mv, 2, Value::Position([0.0, 3.0, 0.0]));
    door.link(got, 0, mv, 0);

    let zone_settings = Settings {
        trigger_zone: true,
        shape: Shape::Box,
        ..Settings::default()
    };
    let door_settings = Settings {
        moves: Moves::MovedByLogic,
        shape: Shape::Box,
        ..Settings::default()
    };
    let things = vec![
        thing(
            1,
            "test:zone",
            zone_settings,
            Vec3::new(32.0, 0.0, 34.0),
            3.0,
        ),
        thing(
            2,
            "test:door",
            door_settings,
            Vec3::new(32.0, 0.0, 28.0),
            1.0,
        ),
    ];
    let rules = Behaviours::from([
        ("test:zone".to_string(), vec![zone.behaviour("Zone")]),
        ("test:door".to_string(), vec![door.behaviour("Door")]),
    ]);
    let mut game = Game::new(world(things, PlayerKind::FirstPerson), &rules);
    assert_eq!(game.running(), 2);
    let walk = Actions {
        moving: Vec2::Y,
        ..Default::default()
    };
    run(&mut game, 30, &Actions::default());
    assert_eq!(game.world.pose(2).unwrap().position.y, 0.0, "shut before");
    run(&mut game, 120, &walk);
    assert!(game.error().is_none(), "{:?}", game.error());
    let y = game.world.pose(2).unwrap().position.y;
    assert!((y - 3.0).abs() < 1e-3, "open after the player went in: {y}");
}

#[test]
fn wait_carries_on_after_the_right_number_of_steps() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let wait = g.add(Op::Wait);
    g.set(wait, 1, Value::Number(1.0));
    let set = g.named(Op::SetVariable, "done");
    g.set(set, 1, Value::Number(1.0));
    g.link(start, 0, wait, 0);
    g.link(wait, 0, set, 0);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Later")),
    );
    run(&mut game, 60, &Actions::default());
    // done is a field, as in C#: it exists from the start, at 0.
    assert_eq!(
        game.variable(SCENE, 0, "done"),
        Some(0.0),
        "not yet: started on step 0"
    );
    run(&mut game, 1, &Actions::default());
    assert_eq!(
        game.variable(SCENE, 0, "done"),
        Some(1.0),
        "60 steps after it started"
    );
}

#[test]
fn repeat_and_change_variable_count_up() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let rep = g.add(Op::Repeat);
    g.set(rep, 1, Value::Number(5.0));
    let add = g.named(Op::ChangeVariable, "coins");
    g.set(add, 1, Value::Number(2.0));
    let after = g.named(Op::ChangeVariable, "coins");
    g.set(after, 1, Value::Number(100.0));
    g.link(start, 0, rep, 0);
    g.link(rep, 0, add, 0);
    g.link(rep, 1, after, 0);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Count")),
    );
    run(&mut game, 1, &Actions::default());
    assert_eq!(game.variable(SCENE, 0, "coins"), Some(110.0));
}

#[test]
fn a_repeat_over_the_limit_pauses_play_and_names_the_box() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let rep = g.add(Op::Repeat);
    let n = g.number(1.0e9);
    g.link(start, 0, rep, 0);
    g.link(n, 0, rep, 1);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Too much")),
    );
    let f = game.frame(1.0 / 60.0, &Actions::default(), &[]);
    let e = f.error.expect("an error");
    assert_eq!(e.node, Some(rep));
    assert_eq!(e.behaviour_name, "Too much");
    assert!(game.world.clock.paused);
    assert!(e.line().contains("Repeat"), "{}", e.line());
    // A nested repeat that runs too many boxes in one step stops too.
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let outer = g.add(Op::Repeat);
    g.set(outer, 1, Value::Number(5000.0));
    let inner = g.add(Op::Repeat);
    g.set(inner, 1, Value::Number(5000.0));
    g.link(start, 0, outer, 0);
    g.link(outer, 0, inner, 0);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Nested")),
    );
    let f = game.frame(1.0 / 60.0, &Actions::default(), &[]);
    assert!(f.error.is_some());
}

#[test]
fn timers_keys_and_values() {
    let mut g = G::new();
    let key = g.named(Op::KeyPressed, "E");
    let timer = g.named(Op::StartTimer, "T");
    g.set(timer, 1, Value::Number(0.5));
    g.link(key, 0, timer, 0);
    let ends = g.named(Op::TimerEnds, "T");
    let set = g.named(Op::SetVariable, "rang");
    let secs = g.add(Op::SecondsPlayed);
    g.link(ends, 0, set, 0);
    g.link(secs, 0, set, 1);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Bell")),
    );
    game.frame(
        1.0 / 60.0,
        &Actions::default(),
        &[KeyChange::Pressed("e".into())],
    );
    run(&mut game, 40, &Actions::default());
    let rang = game.variable(SCENE, 0, "rang").expect("the timer rang");
    assert!((0.45..0.6).contains(&rang), "{rang}");
}

#[test]
fn an_events_value_is_only_known_in_its_own_chain() {
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let start = g.add(Op::PlayStarts);
    let set = g.named(Op::SetVariable, "x");
    g.link(start, 0, set, 0);
    g.link(every, 1, set, 1);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Mixed")),
    );
    let f = game.frame(1.0 / 60.0, &Actions::default(), &[]);
    let e = f.error.expect("an error");
    assert!(e.message.contains("only known"), "{}", e.message);
}

#[test]
fn every_word_has_a_title_csharp_name_and_help() {
    for op in Op::ALL {
        let w = op.word();
        assert!(
            !w.title.is_empty() && !w.csharp.is_empty() && w.help.ends_with('.'),
            "{op:?}"
        );
        let n = LogicNode::new(op);
        assert_eq!(n.values.len(), w.inputs.len());
    }
    // No two boxes share a title.
    let mut titles: Vec<&str> = Op::ALL.iter().map(|o| o.word().title).collect();
    titles.sort();
    titles.dedup();
    assert_eq!(titles.len(), Op::ALL.len());
}

#[test]
fn the_same_rules_give_the_same_game() {
    let play = || {
        let mut g = G::new();
        let every = g.add(Op::EveryStep);
        let mv = g.add(Op::MoveBy);
        let pos = g.add(Op::MakePosition);
        let r = g.add(Op::Random);
        g.set(r, 0, Value::Number(-0.1));
        g.set(r, 1, Value::Number(0.1));
        g.link(every, 0, mv, 0);
        g.link(r, 0, pos, 0);
        g.link(pos, 0, mv, 2);
        let s = Settings {
            solid: false,
            ..Settings::default()
        };
        let mut game = Game::new(
            world(
                vec![thing(5, "test:bug", s, Vec3::new(30.0, 0.0, 30.0), 1.0)],
                PlayerKind::FreeCamera,
            ),
            &Behaviours::from([("test:bug".to_string(), vec![g.behaviour("Wander")])]),
        );
        run(&mut game, 300, &Actions::default());
        game.world.pose(5).unwrap().position
    };
    let a = play();
    assert_eq!(a, play());
    assert!(a.x != 30.0, "it wandered");
    let _ = ThingRef::Me;
}

/// Stands in for the C# host: on play start it shows text, on a message it
/// moves the thing it is on, and on the step it is told to it fails.
struct FakeScripts {
    me: Option<u64>,
    fail_at: u64,
}

impl tf_logic::Scripts for FakeScripts {
    fn start(&mut self, start: &tf_logic::ScriptStart) -> Result<(), tf_logic::ScriptError> {
        assert_eq!(start.instances.len(), 1);
        assert_eq!(start.instances[0].class, "Door");
        assert_eq!(start.instances[0].tweaks, vec![("openHeight".into(), 3.0)]);
        self.me = start.instances[0].me;
        Ok(())
    }
    fn step(
        &mut self,
        step: &tf_logic::ScriptStep,
    ) -> Result<Vec<tf_logic::ScriptCommand>, tf_logic::ScriptError> {
        use tf_logic::ScriptCommand::*;
        if step.step >= self.fail_at {
            return Err(tf_logic::ScriptError {
                class: "Door".into(),
                file: Some("Door.cs".into()),
                line: Some(12),
                message: "openHeight is too high".into(),
            });
        }
        let mut out = Vec::new();
        if step.first {
            out.push(Text("Hi from C#".into()));
            out.push(Message("Open".into()));
        }
        if step.messages.iter().any(|m| m.name == "Open") {
            out.push(Set(self.me.unwrap(), Vec3::new(5.0, 3.0, 5.0)));
        }
        Ok(out)
    }
}

#[test]
fn csharp_behaviours_run_beside_the_graphs() {
    let door_settings = Settings {
        moves: Moves::MovedByLogic,
        ..Settings::default()
    };
    let mut door = Behaviour::script(
        "Door",
        "public class Door : Behaviour { [Tweak] public float openHeight = 3; }",
    );
    door.tweaks.insert("openHeight".into(), 3.0);
    let behaviours = Behaviours::from([("builtin:door".to_string(), vec![door])]);
    let w = world(
        vec![thing(
            7,
            "builtin:door",
            door_settings,
            Vec3::new(5.0, 0.0, 5.0),
            1.0,
        )],
        PlayerKind::FreeCamera,
    );
    let mut game = Game::with_scripts(
        w,
        &behaviours,
        Box::new(FakeScripts {
            me: None,
            fail_at: 40,
        }),
    )
    .unwrap();
    assert_eq!(game.running_scripts(), 1);
    run(&mut game, 1, &Actions::default());
    assert_eq!(game.shown_text(), Some("Hi from C#"));
    // The message arrives on the next step, and the door goes up.
    run(&mut game, 30, &Actions::default());
    let y = game.world.pose(7).unwrap().position.y;
    assert!((y - 3.0).abs() < 0.2, "door at {y}");
    run(&mut game, 20, &Actions::default());
    let e = game.error().expect("the script's mistake stops the game");
    assert_eq!(e.node, None);
    assert_eq!(e.line, Some(12));
    assert_eq!(e.behaviour_name, "Door");
    assert!(e.line().contains("Door.cs line 12"), "{}", e.line());
}

/// Move on a ball that physics pushes around: Every step, Move by 5 m
/// across. It goes 5 m a step, as it would with no physics, whatever it is
/// resting on.
#[test]
fn move_carries_a_thing_that_physics_pushes() {
    for by in [5.0f32, 50.0] {
        let mut g = G::new();
        let every = g.add(Op::EveryStep);
        let mv = g.add(Op::MoveBy);
        g.set(mv, 2, Value::Position([by, 0.0, 0.0]));
        g.link(every, 0, mv, 0);
        let settings = Settings {
            shape: Shape::Ball,
            moves: Moves::PushedByPhysics,
            ..Settings::default()
        };
        let ball = thing(4, "builtin:ball", settings, Vec3::new(10.0, 0.0, 32.0), 1.0);
        let behaviours =
            Behaviours::from([("builtin:ball".to_string(), vec![g.behaviour("Roll")])]);
        let mut game = Game::new(world(vec![ball], PlayerKind::FreeCamera), &behaviours);
        for _ in 0..6 {
            game.step_once(&Actions::default());
        }
        assert!(game.error().is_none(), "{:?}", game.error());
        let x = game.world.pose(4).unwrap().position.x;
        assert!(
            (x - (10.0 + 6.0 * by)).abs() < by * 0.5,
            "moved {by} m a step: at {x}, wanted {}",
            10.0 + 6.0 * by
        );
    }
}

#[test]
fn a_button_press_adds_to_the_score_and_shows_a_screen() {
    // When Shop is pressed: Score goes up by 5 and the Shop screen shows.
    let mut g = G::new();
    let pressed = g.named(Op::ButtonPressed, "Shop");
    let add = g.named(Op::ChangeVariable, "Score");
    g.set(add, 1, Value::Number(5.0));
    let show = g.named(Op::ShowScreen, "Shop");
    let hide = g.named(Op::HideScreen, "HUD");
    g.link(pressed, 0, add, 0);
    g.link(add, 0, show, 0);
    g.link(show, 0, hide, 0);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Shop")),
    );
    run(&mut game, 2, &Actions::default());
    // The score field exists from the start, at 0, as a C# field does.
    assert_eq!(game.ui_value("score"), Some(0.0));
    game.press_buttons(&["shop".to_string()]);
    run(&mut game, 1, &Actions::default());
    assert_eq!(game.ui_value("Score"), Some(5.0));
    assert_eq!(
        game.take_screen_changes(),
        [
            tf_logic::ScreenChange::Show("Shop".into()),
            tf_logic::ScreenChange::Hide("HUD".into())
        ]
    );
    assert!(game.take_screen_changes().is_empty());
    // Another button name starts nothing.
    game.press_buttons(&["Quit".to_string()]);
    run(&mut game, 1, &Actions::default());
    assert_eq!(game.ui_value("Score"), Some(5.0));
}

#[test]
fn a_screen_value_reaches_the_graphs_variables() {
    // Every step copies Volume into Seen, so the graph can read what a slider set.
    let mut g = G::new();
    let step = g.add(Op::EveryStep);
    let get = g.named(Op::GetVariable, "Volume");
    let set = g.named(Op::SetVariable, "Seen");
    g.link(step, 0, set, 0);
    g.link(get, 0, set, 1);
    let mut game = Game::new(
        world(vec![], PlayerKind::FreeCamera),
        &scene_rules(g.behaviour("Copy")),
    );
    game.set_ui_value("Volume", 0.4);
    run(&mut game, 1, &Actions::default());
    assert_eq!(game.ui_value("Seen"), Some(0.4));
    assert_eq!(game.ui_value("volume"), Some(0.4));
    game.set_ui_value("Volume", 0.8);
    run(&mut game, 1, &Actions::default());
    assert_eq!(game.ui_value("Seen"), Some(0.8));
}

/// Five coins in a row the player walks through: each plays its sound,
/// tells the scene, and destroys itself; the scene counts them.
#[test]
fn coins_play_a_sound_tell_the_scene_and_destroy_themselves() {
    let mut coin = G::new();
    let enters = coin.add(Op::SomethingEnters);
    let is_player = coin.add(Op::IsPlayer);
    let iff = coin.add(Op::If);
    let sound = coin.named(Op::PlaySound, "Coin");
    let send = coin.named(Op::SendMessage, "Coin");
    let destroy = coin.add(Op::Destroy);
    coin.link(enters, 1, is_player, 0);
    coin.link(enters, 0, iff, 0);
    coin.link(is_player, 0, iff, 1);
    coin.link(iff, 0, sound, 0);
    coin.link(sound, 0, send, 0);
    coin.link(send, 0, destroy, 0);
    let mut count = G::new();
    let got = count.named(Op::MessageArrives, "Coin");
    let add = count.named(Op::ChangeVariable, "Score");
    count.set(add, 1, Value::Number(1.0));
    count.link(got, 0, add, 0);

    let zone = Settings {
        trigger_zone: true,
        shape: Shape::Box,
        ..Settings::default()
    };
    let things: Vec<SceneThing> = (0..5)
        .map(|i| {
            thing(
                10 + i,
                "test:coin",
                zone,
                Vec3::new(32.0, 0.0, 36.0 - 3.0 * i as f32),
                1.0,
            )
        })
        .collect();
    let mut rules = scene_rules(count.behaviour("Count coins"));
    rules.insert("test:coin".into(), vec![coin.behaviour("Coin")]);
    let mut game = Game::new(world(things, PlayerKind::FirstPerson), &rules);
    assert_eq!(game.running(), 6);
    let walk = |y: f32| Actions {
        moving: Vec2::new(0.0, y),
        ..Default::default()
    };
    run(&mut game, 30, &Actions::default());
    run(&mut game, 420, &walk(1.0));
    assert!(game.error().is_none(), "{:?}", game.error());
    assert_eq!(game.ui_value("Score"), Some(5.0));
    for id in 10..15 {
        assert!(game.world.pose(id).is_none(), "coin {id} destroyed");
        assert!(game.world.gone().any(|g| g == id));
    }
    let sounds = game.take_sounds();
    assert_eq!(sounds.len(), 5);
    assert!(sounds.iter().all(|s| s.name == "Coin"));
    let z: Vec<f32> = sounds
        .iter()
        .map(|s| s.at.expect("from the coin").z)
        .collect();
    assert_eq!(
        z,
        vec![36.0, 33.0, 30.0, 27.0, 24.0],
        "each from its own coin"
    );
    // Walking back over where they were adds nothing.
    run(&mut game, 420, &walk(-1.0));
    assert_eq!(game.ui_value("Score"), Some(5.0));
    assert!(game.take_sounds().is_empty());
}

#[test]
fn hide_and_show_and_a_hidden_things_rules_wait() {
    // The lamp counts its own steps; the scene hides it at once and shows
    // it again half a second later.
    let mut lamp = G::new();
    let every = lamp.add(Op::EveryStep);
    let tick = lamp.named(Op::ChangeVariable, "Ticks");
    lamp.set(tick, 1, Value::Number(1.0));
    lamp.link(every, 0, tick, 0);
    let mut scene = G::new();
    let start = scene.add(Op::PlayStarts);
    let hide = scene.add(Op::Hide);
    let wait = scene.add(Op::Wait);
    scene.set(wait, 1, Value::Number(0.5));
    let show = scene.add(Op::Show);
    // A Thing value names the lamp by its id.
    scene.set(hide, 1, Value::Thing(ThingRef::Id(3)));
    scene.set(show, 1, Value::Thing(ThingRef::Id(3)));
    scene.link(start, 0, hide, 0);
    scene.link(hide, 0, wait, 0);
    scene.link(wait, 0, show, 0);
    let still = Settings {
        shape: Shape::Box,
        ..Settings::default()
    };
    let mut rules = scene_rules(scene.behaviour("Blink"));
    rules.insert("test:lamp".into(), vec![lamp.behaviour("Lamp")]);
    let mut game = Game::new(
        world(
            vec![thing(
                3,
                "test:lamp",
                still,
                Vec3::new(20.0, 0.0, 20.0),
                1.0,
            )],
            PlayerKind::FreeCamera,
        ),
        &rules,
    );
    run(&mut game, 10, &Actions::default());
    assert!(game.error().is_none(), "{:?}", game.error());
    assert!(!game.world.is_active(3));
    let ticks = |g: &Game| g.field_value("test:lamp", 0, "Ticks").map(|v| v.number());
    let held = ticks(&game);
    run(&mut game, 10, &Actions::default());
    assert_eq!(ticks(&game), held, "its rules wait while it is hidden");
    run(&mut game, 30, &Actions::default());
    assert!(game.world.is_active(3), "Show brought it back");
    let back = ticks(&game).unwrap_or(0.0);
    run(&mut game, 10, &Actions::default());
    assert!(
        ticks(&game).unwrap_or(0.0) >= back + 9.0,
        "and its rules run again"
    );
}

#[test]
fn the_player_cant_be_destroyed() {
    let mut g = G::new();
    let start = g.add(Op::PlayStarts);
    let player = g.add(Op::ThePlayer);
    let destroy = g.add(Op::Destroy);
    g.link(start, 0, destroy, 0);
    g.link(player, 0, destroy, 1);
    let mut game = Game::new(
        world(vec![], PlayerKind::FirstPerson),
        &scene_rules(g.behaviour("Oops")),
    );
    run(&mut game, 2, &Actions::default());
    let e = game.error().expect("an error");
    assert!(e.message.contains("can't be destroyed"), "{}", e.message);
}

#[test]
fn a_still_thing_hears_the_player_walk_into_it_once() {
    // "When something touches this" on a crate that stays still counts the
    // player's bumps. The player walks into it, presses against it, backs
    // off and walks in again: two bumps.
    let mut g = G::new();
    let touches = g.add(Op::SomethingTouches);
    let is_player = g.add(Op::IsPlayer);
    let iff = g.add(Op::If);
    let add = g.named(Op::ChangeVariable, "bumps");
    g.set(add, 1, Value::Number(1.0));
    g.link(touches, 1, is_player, 0);
    g.link(touches, 0, iff, 0);
    g.link(is_player, 0, iff, 1);
    g.link(iff, 0, add, 0);
    // How hard the bump was, and the player walking away from it.
    let speed = g.named(Op::SetVariable, "speed");
    g.link(add, 0, speed, 0);
    g.link(touches, 4, speed, 1);
    let parts = g.add(Op::SomethingStopsTouching);
    let parted = g.named(Op::ChangeVariable, "partings");
    g.set(parted, 1, Value::Number(1.0));
    g.link(parts, 0, parted, 0);
    let crate_settings = Settings {
        shape: Shape::Box,
        ..Settings::default()
    };
    let things = vec![thing(
        1,
        "test:crate",
        crate_settings,
        Vec3::new(32.0, 0.0, 34.0),
        2.0,
    )];
    let rules = Behaviours::from([("test:crate".to_string(), vec![g.behaviour("Bumps")])]);
    let mut game = Game::new(world(things, PlayerKind::FirstPerson), &rules);
    let walk = |dir: f32| Actions {
        moving: Vec2::Y * dir,
        ..Default::default()
    };
    run(&mut game, 30, &Actions::default());
    assert_eq!(
        game.variable("test:crate", 0, "bumps"),
        Some(0.0),
        "no bump yet"
    );
    run(&mut game, 180, &walk(1.0));
    assert!(game.error().is_none(), "{:?}", game.error());
    assert_eq!(game.variable("test:crate", 0, "bumps"), Some(1.0));
    let speed = game.variable("test:crate", 0, "speed").unwrap_or(0.0);
    assert!(speed > 1.0, "walked in at {speed}");
    assert_eq!(game.variable("test:crate", 0, "partings"), Some(0.0));
    run(&mut game, 60, &walk(-1.0));
    assert_eq!(game.variable("test:crate", 0, "partings"), Some(1.0));
    run(&mut game, 120, &walk(1.0));
    assert_eq!(game.variable("test:crate", 0, "bumps"), Some(2.0));
    assert!(game.world.touched().contains(&1));
}

#[test]
fn rules_turned_off_wait_and_a_destroyed_thing_hears_it_once() {
    // Every step counts, but the rules turn themselves off when play
    // starts: the first step's chains were already started, later steps
    // start none. When destroyed still runs after the scene's rules destroy
    // the crate.
    let mut g = G::new();
    let every = g.add(Op::EveryStep);
    let count = g.named(Op::ChangeVariable, "steps");
    g.set(count, 1, Value::Number(1.0));
    g.link(every, 0, count, 0);
    let start = g.add(Op::PlayStarts);
    let off = g.add(Op::SetRulesOn);
    g.set(off, 1, Value::YesNo(false));
    g.link(start, 0, off, 0);
    let is_on = g.add(Op::RulesOn);
    let keep = g.named(Op::SetVariable, "on");
    g.link(off, 0, keep, 0);
    g.link(is_on, 0, keep, 1);
    let gone = g.add(Op::WhenDestroyed);
    let bye = g.add(Op::ShowText);
    g.set(bye, 1, Value::Text("Goodbye".into()));
    g.link(gone, 0, bye, 0);
    let mut s = G::new();
    let start2 = s.add(Op::PlayStarts);
    let wait = s.add(Op::Wait);
    s.set(wait, 1, Value::Number(0.5));
    s.link(start2, 0, wait, 0);
    let find = s.named(Op::FindByName, "test:crate");
    let destroy = s.add(Op::Destroy);
    s.link(wait, 0, destroy, 0);
    s.link(find, 0, destroy, 1);
    let things = vec![thing(
        1,
        "test:crate",
        Settings::default(),
        Vec3::new(32.0, 0.0, 34.0),
        1.0,
    )];
    let mut rules = Behaviours::from([("test:crate".to_string(), vec![g.behaviour("Crate")])]);
    rules.insert(SCENE.to_string(), vec![s.behaviour("Scene")]);
    let mut game = Game::new(world(things, PlayerKind::FirstPerson), &rules);
    run(&mut game, 20, &Actions::default());
    assert!(game.error().is_none(), "{:?}", game.error());
    assert_eq!(game.variable("test:crate", 0, "steps"), Some(1.0));
    // The made-up field is a float: false reads 0.
    assert_eq!(game.variable("test:crate", 0, "on"), Some(0.0));
    assert_eq!(game.shown_text(), None);
    run(&mut game, 30, &Actions::default());
    // Its fields are freed once that chain has run.
    assert_eq!(game.shown_text(), Some("Goodbye"));
    assert_eq!(game.variable("test:crate", 0, "steps"), None);
}
