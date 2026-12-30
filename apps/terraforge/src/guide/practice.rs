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
