//! Practice scenes: made by code when you ask for one, not shipped as
//! files, so they always open in the current version of TerraForge.

use super::Practice;
use crate::app::EditorApp;
use tf_terrain::PaintLayers;

/// The new scene as it is: hills, painted by slope.
pub static HILLS: Practice = Practice {
    what: "Fresh hills, painted by slope. Nothing else in it yet.",
    build: |_| {},
};

/// Hills with a dry bowl in the middle, for water.
pub static VALLEY: Practice = Practice {
    what: "Hills with a dry valley in the middle, ready to fill with water.",
    build: |a| dig_valley(a, 0.22, 14.0),
};

/// A cube in Model mode, for texture painting.
pub static CUBE: Practice = Practice {
    what: "A cube in Model mode, ready to paint.",
    build: |a| {
        a.set_mode(crate::layout::Mode::Model);
        a.add_shape("Cube", tf_model::Primitive::Cube { size: 2.0 });
        a.tool = crate::app::Tool::Look;
        a.history = Default::default();
    },
};

/// Hills with a gold coin the player can walk through, and a Coin pickup
/// sound in the scene: what Make a coin and Make a sound leave you with.
pub static COIN: Practice = Practice {
    what: "Hills, a gold coin the player can walk through, and a pickup sound called Coin.",
    build: |a| {
        a.set_mode(crate::layout::Mode::Model);
        let spot = a.new_model_spot();
        crate::sample_game::add_coin(a, spot);
        add_coin_sound(a);
        nothing_picked(a);
    },
};

/// The coin's rules as Coin 1 and 2 build them, in that order.
const COIN_BOXES: [(O, &str); 6] = [
    (O::SomethingEnters, ""),
    (O::If, ""),
    (O::IsPlayer, ""),
    (O::PlaySound, "Coin"),
    (O::SendMessage, "Coin"),
    (O::Destroy, ""),
];
const COIN_LINKS: [(usize, usize, usize, usize); 6] = [
    (0, 0, 1, 0),
    (0, 1, 2, 0),
    (2, 0, 1, 1),
    (1, 0, 3, 0),
    (3, 0, 4, 0),
    (4, 0, 5, 0),
];

/// The coin and its Coin sound, with the first `boxes` of its rules.
fn coin_with_rules(a: &mut EditorApp, boxes: usize, links: usize) {
    a.set_mode(crate::layout::Mode::Model);
    let spot = a.new_model_spot();
    let id = crate::sample_game::add_coin(a, spot);
    add_coin_sound(a);
    let key = crate::physics_ui::model_key(id);
    add_rules(
        a,
        &key,
        "Coin",
        &COIN_BOXES[..boxes],
        &COIN_LINKS[..links],
        &[],
    );
    nothing_picked(a);
}

/// What Coin 1 leaves you with: a coin whose rules ask whether the player
/// touched it.
pub static COIN_NOTICES: Practice = Practice {
    what: "Hills, a gold coin with a Coin sound, and rules on the coin that notice the player.",
    build: |a| coin_with_rules(a, 3, 3),
};

/// What Coin 2 leaves you with: the coin plays its sound, sends Coin and
/// goes, with its rules open in Logic mode.
pub static COIN_GOES: Practice = Practice {
    what: "Hills and a gold coin whose rules play the Coin sound, send a Coin message and destroy it.",
    build: |a| {
        coin_with_rules(a, 6, 6);
        a.set_mode(crate::layout::Mode::Logic);
    },
};

/// Look around picked, with nothing picked, so a guide's first step is
/// picking the coin.
fn nothing_picked(a: &mut EditorApp) {
    a.tool = crate::app::Tool::Look;
    a.pick_thing(None, false, false);
    a.flush_model_edits();
    a.history = Default::default();
}

/// Coin hunt so far: a coin that counts, with a main menu and a HUD.
pub static COIN_GAME: Practice = Practice {
    what: "Hills, a coin with rules that count it, a main menu and a HUD: Coin hunt so far.",
    build: |a| {
        crate::sample_game::one_coin_game(a);
        nothing_picked(a);
    },
};

/// The whole of Coin hunt, finished, to look inside and change.
pub static COIN_HUNT: Practice = Practice {
    what: "Coin hunt, finished: hills, five coins with a sound, a score, a menu, winning and losing. Your own scenes are kept.",
    build: |a| {
        add_coin_sound(a);
        crate::sample_game::coin_hunt(a, true);
        a.tool = crate::app::Tool::Look;
        a.pick_thing(None, false, false);
        a.flush_model_edits();
        a.history = Default::default();
    },
};

/// What Coin 3 leaves you with: the coin plays its sound, sends Coin and
/// goes, and the whole scene adds 1 to Score for each Coin message.
fn coin_counted(a: &mut EditorApp) {
    coin_with_rules(a, 6, 6);
    add_rules(
        a,
        tf_logic::SCENE,
        "Rules 1",
        &[(O::MessageArrives, "Coin"), (O::ChangeVariable, "Score")],
        &[(0, 0, 1, 0)],
        &[(1, 1, 1.0)],
    );
    a.flush_logic_edits();
    nothing_picked(a);
}

pub static COIN_COUNTED: Practice = Practice {
    what: "Hills and a gold coin that counts: its rules play the Coin sound and send Coin, and the scene adds 1 to Score.",
    build: coin_counted,
};

/// What Menu 1 leaves you with: a main menu called Coin hunt and a HUD
/// that shows Coins: and the score, in Menus and HUD.
pub static MENU_MADE: Practice = Practice {
    what: "A coin that counts, a main menu called Coin hunt, and a HUD that shows Coins: and the score.",
    build: |a| {
        coin_counted(a);
        a.game_ui.add_ready("Main menu");
        a.game_ui.add_ready("HUD");
        for s in &mut a.game_ui.doc.screens {
            for e in &mut s.elements {
                set_texts(e, &[("Title", "Coin hunt"), ("Score", "Coins: {Score}")]);
            }
        }
        a.game_ui.after_load();
        a.flush_game_ui_edits();
        a.set_mode(crate::layout::Mode::GameUi);
        a.history = Default::default();
    },
};

/// Set the words of the texts with these names, inside `e` too.
fn set_texts(e: &mut tf_ui::model::Element, words: &[(&str, &str)]) {
    if let Some((_, w)) = words.iter().find(|(n, _)| *n == e.name)
        && let Some((t, _)) = e.kind.text_mut()
    {
        *t = (*w).into();
    }
    for c in &mut e.children {
        set_texts(c, words);
    }
}

/// The whole scene's rules as the Win guides build them, in that order:
/// what Coin hunt starts with (score from 0, a coin adds 1), then the five
/// coin check, You win and the clock, then Time's up.
const SCENE_BOXES: [(O, &str); 11] = [
    (O::ButtonPressed, "Play"),
    (O::SetVariable, "Score"),
    (O::MessageArrives, "Coin"),
    (O::ChangeVariable, "Score"),
    (O::If, ""),
    (O::GetVariable, "Score"),
    (O::AtLeast, ""),
    (O::ShowScreen, "You win"),
    (O::StartTimer, ""),
    (O::TimerEnds, ""),
    (O::ShowScreen, "Time's up"),
];
const SCENE_LINKS: [(usize, usize, usize, usize); 8] = [
    (0, 0, 1, 0),
    (2, 0, 3, 0),
    (3, 0, 4, 0),
    (5, 0, 6, 0),
    (6, 0, 4, 1),
    (4, 0, 7, 0),
    (1, 0, 8, 0),
    (9, 0, 10, 0),
];

/// Coin hunt so far with You win and Time's up screens, and the first
/// `boxes` of the scene's rules.
fn win_practice(a: &mut EditorApp, boxes: usize, links: usize) {
    crate::sample_game::one_coin_game(a);
    for (name, says) in [("You win", "You win"), ("Time's up", "Time's up")] {
        a.game_ui.doc.add_screen(tf_ui::ready::message(name, says));
    }
    a.game_ui.after_load();
    a.flush_game_ui_edits();
    if boxes > 4 {
        let numbers = [(1, 1, 0.0), (3, 1, 1.0), (6, 1, 5.0), (8, 1, 60.0)];
        let numbers: Vec<_> = numbers.into_iter().filter(|n| n.0 < boxes).collect();
        add_rules(
            a,
            tf_logic::SCENE,
            "Coin hunt",
            &SCENE_BOXES[..boxes],
            &SCENE_LINKS[..links],
            &numbers,
        );
        a.flush_logic_edits();
    }
    nothing_picked(a);
}

/// What Win 1 leaves you with: Coin hunt so far, with You win and Time's up
/// screens.
pub static WIN_SCREENS: Practice = Practice {
    what: "Coin hunt so far, with a You win screen and a Time's up screen.",
    build: |a| win_practice(a, 0, 0),
};

/// What Win 2 leaves you with: the scene's rules ask whether Score is at
/// least 5 after each coin.
pub static WIN_AT_FIVE: Practice = Practice {
    what: "Coin hunt so far, with rules that check whether the score is 5 after each coin.",
    build: |a| win_practice(a, 7, 5),
};

/// What Win 3 leaves you with: You win at five coins, and a 60 second clock.
pub static WIN_SHOWN: Practice = Practice {
    what: "Coin hunt so far: You win shows at five coins, and Play on the menu starts a 60 second clock.",
    build: |a| win_practice(a, 9, 7),
};

/// The Pickup preset, in the scene's sounds as Coin.wav.
pub fn add_coin_sound(a: &mut EditorApp) {
    let made = tf_sound::maker::make(&tf_sound::Preset::Pickup.settings());
    let bytes = tf_sound::wav_bytes(&made.frames, tf_sound::Channels::Mono);
    a.sound.store.insert("Coin.wav", bytes);
}

/// A heightmap picture beside TerraForge's other folders, to bring in.
pub static HEIGHTMAP: Practice = Practice {
    what: "Writes a sample heightmap, practice/sample-heightmap.png, in TerraForge's folder for you to bring in.",
    build: |a| {
        let mut hm = tf_terrain::Heightmap::flat(129, 129, 2.0);
        tf_terrain::add_hills(&mut hm, 7, 1.0);
        let dir = a.project.work_dir.join("practice");
        let written = tf_terrain::to_png16(&hm)
            .map_err(std::io::Error::other)
            .and_then(|png| {
                std::fs::create_dir_all(&dir)?;
                std::fs::write(dir.join("sample-heightmap.png"), png)
            });
        if let Err(e) = written {
            a.notices.push(format!(
                "Could not write the sample heightmap in {}: {e}",
                dir.display()
            ));
        }
    },
};

/// Lower a round valley in the middle of the terrain: `radius` is a share
/// of the terrain's width, `depth` in metres. Paint follows the new slopes.
pub fn dig_valley(a: &mut EditorApp, radius: f32, depth: f32) {
    let (w, d) = (a.terrain.width(), a.terrain.depth());
    let (cx, cz) = (w as f32 / 2.0, d as f32 / 2.0);
    let r = radius * w as f32;
    for z in 0..d {
        for x in 0..w {
            let dist = ((x as f32 - cx).powi(2) + (z as f32 - cz).powi(2)).sqrt();
            if dist < r {
                let t = dist / r;
                let h = a.terrain.get(x, z) - depth * (1.0 - t * t);
                a.terrain.set(x, z, h);
            }
        }
    }
    a.paint = PaintLayers::for_heightmap(&a.terrain);
    a.paint.auto_paint(&a.terrain);
    a.terrain_changed_shape();
    crate::app::frame_camera(&mut a.camera, &a.terrain);
}

/// What Get a scene ready for phone games leaves you with: flat ground,
/// the free camera, The player with no rules, and a pretend phone.
pub static PHONE_READY: Practice = Practice {
    what: "Flat ground, the free camera, no ready-made player, and a pretend phone in the Phones tab.",
    build: |a| {
        a.terrain = tf_terrain::Heightmap::flat(a.terrain.width(), a.terrain.depth(), 1.0);
        a.paint = PaintLayers::for_heightmap(&a.terrain);
        a.terrain_changed_shape();
        crate::app::frame_camera(&mut a.camera, &a.terrain);
        a.play.player.kind = tf_play::PlayerKind::FreeCamera;
        a.logic.behaviours.remove(tf_logic::PLAYER);
        if let Ok(mut p) = a.play.phones.hub.lock()
            && !(0..tf_motion::SEATS).any(|s| p.is_pretend(s))
        {
            p.pretend_join(0);
        }
        a.history = Default::default();
    },
};

/// What Tilt part 1 leaves you with: a scene ready for phone games and a
/// marble pushed by physics, with rules that roll it the way the phone leans.
pub static PHONE_MARBLE_ROLLS: Practice = Practice {
    what: "A scene ready for phone games, with a marble that rolls the way the pretend phone leans.",
    build: |a| {
        (PHONE_READY.build)(a);
        a.set_mode(crate::layout::Mode::Model);
        a.tool = crate::app::Tool::Look;
        let ball = tf_model::Primitive::presets()
            .into_iter()
            .find(|(n, _)| *n == "Ball (rings)")
            .map(|(_, p)| p)
            .unwrap_or(tf_model::Primitive::Cube { size: 1.0 });
        a.add_shape("Marble", ball);
        let Some(id) = a.models.doc.active else {
            return;
        };
        let key = crate::physics_ui::model_key(id);
        a.physics.by_key.insert(
            key.clone(),
            tf_physics::Settings {
                moves: tf_physics::Moves::PushedByPhysics,
                ..Default::default()
            },
        );
        use tf_graph::{InPin, OutPin};
        use tf_logic::{LogicNode, Op};
        let mut g = tf_graph::Graph::new();
        let every = g.add(LogicNode::new(Op::EveryStep), [0.0, 0.0]);
        let mut push = LogicNode::new(Op::AddForce);
        push.name = "VelocityChange".into();
        let push = g.add(push, [0.0, 0.0]);
        let tilt = g.add(LogicNode::new(Op::PhoneTilt), [0.0, 0.0]);
        let _ = g.connect(
            OutPin {
                node: every,
                pin: 0,
            },
            InPin { node: push, pin: 0 },
        );
        let _ = g.connect(OutPin { node: tilt, pin: 0 }, InPin { node: push, pin: 2 });
        tf_graph::auto_arrange(
            &mut g,
            crate::graph_view::node_size,
            tf_graph::ArrangeSpacing::default(),
            Some(every),
        );
        let mut b = tf_logic::Behaviour {
            name: "Marble".into(),
            graph: g,
            ..Default::default()
        };
        b.declare_missing();
        a.logic.behaviours.insert(key, vec![b]);
        a.models.generation += 1;
        a.history = Default::default();
    },
};

/// What Tilt part 2 leaves you with: the rolling marble, and a goal 5 m
/// away that is a trigger zone and says You win! when something enters.
pub static PHONE_MARBLE_GOAL: Practice = Practice {
    what: "The rolling marble, and a goal 5 metres away that says You win! when the marble rolls in.",
    build: |a| {
        (PHONE_MARBLE_ROLLS.build)(a);
        let cylinder = tf_model::Primitive::presets()
            .into_iter()
            .find(|(n, _)| *n == "Cylinder")
            .map(|(_, p)| p)
            .unwrap_or(tf_model::Primitive::Cube { size: 1.0 });
        a.add_shape("Goal", cylinder);
        let Some(id) = a.models.doc.active else {
            return;
        };
        if let Some(m) = a.models.doc.list.get_mut(id) {
            m.transform.translation.x += 5.0;
            m.transform.scale = tf_core::glam::Vec3::new(2.0, 1.0, 2.0);
        }
        let key = crate::physics_ui::model_key(id);
        a.physics.by_key.insert(
            key.clone(),
            tf_physics::Settings {
                trigger_zone: true,
                ..Default::default()
            },
        );
        use tf_graph::{InPin, OutPin};
        use tf_logic::{LogicNode, Op};
        let mut g = tf_graph::Graph::new();
        let enters = g.add(LogicNode::new(Op::SomethingEnters), [0.0, 0.0]);
        let mut show = LogicNode::new(Op::ShowText);
        show.values[1] = Some(tf_logic::Value::Text("You win!".into()));
        let show = g.add(show, [0.0, 0.0]);
        let _ = g.connect(
            OutPin {
                node: enters,
                pin: 0,
            },
            InPin { node: show, pin: 0 },
        );
        tf_graph::auto_arrange(
            &mut g,
            crate::graph_view::node_size,
            tf_graph::ArrangeSpacing::default(),
            Some(enters),
        );
        let mut b = tf_logic::Behaviour {
            name: "Goal".into(),
            graph: g,
            ..Default::default()
        };
        b.declare_missing();
        a.logic.behaviours.insert(key, vec![b]);
        a.models.generation += 1;
        a.history = Default::default();
    },
};

/// Add one of Add a shape's shapes by its name, named `name`, sized `size`
/// and moved `by` from where Add puts it, with these physics settings.
/// Gives its key for rules and physics.
fn add_model(
    a: &mut EditorApp,
    shape: &str,
    name: &str,
    size: [f32; 3],
    by: tf_core::glam::Vec3,
    physics: tf_physics::Settings,
) -> String {
    let preset = tf_model::Primitive::presets()
        .into_iter()
        .find(|(n, _)| *n == shape)
        .map(|(_, p)| p)
        .unwrap_or(tf_model::Primitive::Cube { size: 1.0 });
    a.add_shape(name, preset);
    let Some(id) = a.models.doc.active else {
        return String::new();
    };
    if let Some(m) = a.models.doc.list.get_mut(id) {
        m.transform.scale = size.into();
        m.transform.translation += by;
    }
    let key = crate::physics_ui::model_key(id);
    a.physics.by_key.insert(key.clone(), physics);
    a.models.generation += 1;
    key
}

/// Give the model with `key` rules called `name`: these boxes (op and its
/// name), these links (box, its right dot, box, its left dot) and these
/// numbers typed in (box, its left dot, number), tidied into columns.
fn add_rules(
    a: &mut EditorApp,
    key: &str,
    name: &str,
    boxes: &[(tf_logic::Op, &str)],
    links: &[(usize, usize, usize, usize)],
    numbers: &[(usize, usize, f32)],
) {
    use tf_graph::{InPin, OutPin};
    let mut g = tf_graph::Graph::new();
    let ids: Vec<_> = boxes
        .iter()
        .map(|(op, n)| {
            let mut node = tf_logic::LogicNode::new(*op);
            if !n.is_empty() {
                node.name = (*n).into();
            }
            g.add(node, [0.0, 0.0])
        })
        .collect();
    for &(f, fp, t, tp) in links {
        let _ = g.connect(
            OutPin {
                node: ids[f],
                pin: fp,
            },
            InPin {
                node: ids[t],
                pin: tp,
            },
        );
    }
    for &(b, pin, v) in numbers {
        if let Some(n) = g.node_mut(ids[b]) {
            n.kind.values[pin] = Some(tf_logic::Value::Number(v));
        }
    }
    tf_graph::auto_arrange(
        &mut g,
        crate::graph_view::node_size,
        tf_graph::ArrangeSpacing::default(),
        ids.first().copied(),
    );
    let mut b = tf_logic::Behaviour {
        name: name.into(),
        graph: g,
        ..Default::default()
    };
    b.declare_missing();
    a.logic.behaviours.insert(key.into(), vec![b]);
}

/// A scene ready for phone games, in Model mode with Look around.
fn phone_ready_in_model_mode(a: &mut EditorApp) {
    (PHONE_READY.build)(a);
    a.set_mode(crate::layout::Mode::Model);
    a.tool = crate::app::Tool::Look;
}

use tf_logic::Op as O;

/// The needle's turning boxes: Every step into Set rotation, Rotation from
/// angles into its To.
const NEEDLE_BOXES: [(O, &str); 3] = [
    (O::EveryStep, ""),
    (O::SetRotation, ""),
    (O::MakeRotation, ""),
];
const NEEDLE_LINKS: [(usize, usize, usize, usize); 2] = [(0, 0, 1, 0), (2, 0, 1, 2)];

/// The needle with Phone twist through Times (B -90) into Y.
const TWIST_BOXES: [(O, &str); 5] = [
    (O::EveryStep, ""),
    (O::SetRotation, ""),
    (O::MakeRotation, ""),
    (O::PhoneTwist, ""),
    (O::Multiply, ""),
];
const TWIST_LINKS: [(usize, usize, usize, usize); 4] =
    [(0, 0, 1, 0), (2, 0, 1, 2), (3, 0, 4, 0), (4, 0, 2, 1)];

fn needle(a: &mut EditorApp, twists: bool) -> String {
    phone_ready_in_model_mode(a);
    let key = add_model(
        a,
        "Cube",
        "Needle",
        [3.0, 0.2, 1.0],
        Default::default(),
        Default::default(),
    );
    if twists {
        add_rules(
            a,
            &key,
            "Needle",
            &TWIST_BOXES,
            &TWIST_LINKS,
            &[(4, 1, -90.0)],
        );
    } else {
        add_rules(a, &key, "Needle", &NEEDLE_BOXES, &NEEDLE_LINKS, &[]);
    }
    key
}

/// What Twist part 1 leaves you with: a needle that turns every step.
pub static NEEDLE_TURNS: Practice = Practice {
    what: "A scene ready for phone games, with a long thin needle that turns every step.",
    build: |a| {
        needle(a, false);
        a.history = Default::default();
    },
};

/// What Twist part 2 leaves you with: a needle that turns as the phone twists.
pub static NEEDLE_TWISTS: Practice = Practice {
    what: "A needle that turns as you twist the pretend phone like a key.",
    build: |a| {
        needle(a, true);
        a.history = Default::default();
    },
};

/// The door's boxes: When a phone button is pressed, If, Hide, Buzz phone,
/// then Phone twist, Take away, Abs and Is less than.
const DOOR_BOXES: [(O, &str); 8] = [
    (O::PhoneButtonPressed, ""),
    (O::If, ""),
    (O::Hide, ""),
    (O::BuzzPhone, ""),
    (O::PhoneTwist, ""),
    (O::Subtract, ""),
    (O::Abs, ""),
    (O::IsLess, ""),
];

fn door(a: &mut EditorApp, boxes: usize, links: &[(usize, usize, usize, usize)]) {
    needle(a, true);
    let key = add_model(
        a,
        "Cube",
        "Door",
        [2.0, 3.0, 1.0],
        tf_core::glam::Vec3::new(3.0, 0.0, 0.0),
        Default::default(),
    );
    add_rules(a, &key, "Door", &DOOR_BOXES[..boxes], links, &[]);
    a.history = Default::default();
}

/// What Twist part 3 leaves you with: the twisting needle, and a door with
/// four boxes not linked yet.
pub static SAFE_DOOR_BOXES: Practice = Practice {
    what: "The twisting needle, and a door whose rules have four boxes waiting to be linked.",
    build: |a| door(a, 4, &[]),
};

/// What Twist part 4 leaves you with: the door's boxes all linked, with
/// the secret spot's numbers still to type.
pub static SAFE_LINKED: Practice = Practice {
    what: "The twisting needle, and a door whose boxes are all linked, with its two numbers still to type.",
    build: |a| {
        door(
            a,
            8,
            &[
                (0, 0, 1, 0),
                (1, 0, 2, 0),
                (1, 1, 3, 0),
                (4, 0, 5, 0),
                (5, 0, 6, 0),
                (6, 0, 7, 0),
                (7, 0, 1, 1),
            ],
        )
    },
};

/// The puck's boxes: When a phone is swung into Add force (VelocityChange),
/// then Times and Position for how hard.
const PUCK_BOXES: [(O, &str); 4] = [
    (O::PhoneSwung, ""),
    (O::AddForce, "VelocityChange"),
    (O::Multiply, ""),
    (O::MakePosition, ""),
];

fn puck(a: &mut EditorApp, strength: bool) {
    phone_ready_in_model_mode(a);
    let key = add_model(
        a,
        "Ball (rings)",
        "Puck",
        [1.0; 3],
        Default::default(),
        tf_physics::Settings {
            moves: tf_physics::Moves::PushedByPhysics,
            ..Default::default()
        },
    );
    if strength {
        add_rules(
            a,
            &key,
            "Puck",
            &PUCK_BOXES,
            &[(0, 0, 1, 0), (0, 2, 2, 0), (2, 0, 3, 1), (3, 0, 1, 2)],
            &[(2, 1, 20.0)],
        );
    } else {
        add_rules(a, &key, "Puck", &PUCK_BOXES[..2], &[(0, 0, 1, 0)], &[]);
    }
    a.history = Default::default();
}

/// What Swing part 1 leaves you with: a puck that a swing pushes.
pub static PUCK_SWINGS: Practice = Practice {
    what: "A scene ready for phone games, with a puck that each swing of the phone pushes.",
    build: |a| puck(a, false),
};

/// What Swing part 2 leaves you with: a puck that flies up as hard as you
/// swing.
pub static PUCK_FLIES: Practice = Practice {
    what: "A puck that flies up as hard as you swing the pretend phone.",
    build: |a| puck(a, true),
};

/// The aim's boxes, in the order the Point guides add them.
const AIM_BOXES: [(O, &str); 9] = [
    (O::EveryStep, ""),
    (O::SetPosition, ""),
    (O::FindByName, "Board"),
    (O::PositionOf, ""),
    (O::Add, ""),
    (O::PhonePointer, ""),
    (O::Lerp, ""),
    (O::MakePosition, ""),
    (O::Lerp, ""),
];
const AIM_LINKS: [(usize, usize, usize, usize); 9] = [
    (0, 0, 1, 0),
    (2, 0, 3, 0),
    (3, 0, 4, 0),
    (4, 0, 1, 2),
    (5, 0, 6, 2),
    (6, 0, 7, 0),
    (7, 0, 4, 1),
    (5, 1, 8, 2),
    (8, 0, 7, 1),
];

/// A board standing on the ground and an aim moved by logic, with the
/// first `boxes` of its boxes and the first `links` of its links.
fn board_and_aim(a: &mut EditorApp, boxes: usize, links: usize, numbers: &[(usize, usize, f32)]) {
    phone_ready_in_model_mode(a);
    add_model(
        a,
        "Cube",
        "Board",
        [10.0, 6.0, 0.3],
        tf_core::glam::Vec3::Y * 2.5,
        Default::default(),
    );
    let key = add_model(
        a,
        "Ball (rings)",
        "Aim",
        [0.4; 3],
        tf_core::glam::Vec3::Z,
        tf_physics::Settings {
            moves: tf_physics::Moves::MovedByLogic,
            ..Default::default()
        },
    );
    // Part 2 ends with the board still to pick, so Point 3 can pick it.
    let mut list = AIM_BOXES;
    if boxes <= 5 {
        list[2].1 = "";
    }
    add_rules(a, &key, "Aim", &list[..boxes], &AIM_LINKS[..links], numbers);
    a.history = Default::default();
}

/// What Point part 1 leaves you with: a board, and an aim with empty rules.
pub static AIM_READY: Practice = Practice {
    what: "A board standing on the ground, and a small aim ball that your rules will move.",
    build: |a| board_and_aim(a, 0, 0, &[]),
};

/// What Point part 2 leaves you with: the aim's rules put it on the board,
/// with the board still to pick.
pub static AIM_ON_BOARD: Practice = Practice {
    what: "A board and an aim, with rules that put the aim at a thing's position every step.",
    build: |a| board_and_aim(a, 5, 4, &[]),
};

/// What Point part 3 leaves you with: the aim moves across the board with
/// the pointer.
pub static AIM_ACROSS: Practice = Practice {
    what: "A board and an aim that moves across it as you turn the pretend phone.",
    build: |a| board_and_aim(a, 8, 7, &[(6, 0, -4.0), (6, 1, 4.0)]),
};

/// What Point part 4 leaves you with: the aim follows the pointer across
/// and up the board.
pub static AIM_DONE: Practice = Practice {
    what: "A board and an aim that follows where the pretend phone points, across and up.",
    build: |a| {
        board_and_aim(
            a,
            9,
            9,
            &[
                (6, 0, -4.0),
                (6, 1, 4.0),
                (8, 0, 0.0),
                (8, 1, 5.5),
                (7, 2, 0.4),
            ],
        )
    },
};

/// What Point part 5 leaves you with: the aim, and one target on the board
/// that pops when the aim touches it.
pub static TARGET_READY: Practice = Practice {
    what: "The aim on its board, and one target that buzzes and pops when the aim touches it.",
    build: |a| {
        (AIM_DONE.build)(a);
        let board = a
            .models
            .doc
            .list
            .models
            .iter()
            .find(|m| m.name == "Board")
            .map(|m| m.transform.translation)
            .unwrap_or_default();
        let key = add_model(
            a,
            "Ball (rings)",
            "Target",
            [1.0; 3],
            Default::default(),
            tf_physics::Settings {
                trigger_zone: true,
                ..Default::default()
            },
        );
        if let Some(id) = a.models.doc.active
            && let Some(m) = a.models.doc.list.get_mut(id)
        {
            m.transform.translation = tf_core::glam::Vec3::new(board.x + 2.5, 1.5, board.z + 0.4);
        }
        add_rules(
            a,
            &key,
            "Target",
            &[
                (O::SomethingEnters, ""),
                (O::BuzzPhone, ""),
                (O::Destroy, ""),
            ],
            &[(0, 0, 1, 0), (1, 0, 2, 0)],
            &[],
        );
        a.history = Default::default();
    },
};
