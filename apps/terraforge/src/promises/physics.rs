//! Promises of the Physics section in the Inspector: Solid, Trigger zone,
//! Shape, Moves, Weight, Bounce, Grip, Can skip on water and Show shapes.
//! Each one is kept by both a Model-mode model and a placed Library object,
//! because their settings reach Play by different roads (the 0.7.0 bug was
//! on the models' road only).

use super::stage::{Owner, Prop, R, Rules, Stage, cube, want};
use super::{Keep, Promise};
use tf_core::glam::Vec3;
use tf_logic::{Op, Value};
use tf_physics::{Moves, Settings, Shape};

const PLACE: &str = "Inspector > Physics";

// Sliders are known on screen by their hover note (what screen readers say).
const WEIGHT: &str = "How heavy it is. Heavy things are harder to push";
const BOUNCE: &str = "0 lands without bouncing; 1 bounces back as high as it fell";
const LAYER: &str = "Layer\nWhich layer it is on, as Unity's gameObject.layer. Name layers and choose which pass through each other under Layers in the Logic list.";
const LAYER_SAYS: &str =
    "Which layer it is on. Things on layers set to pass through each other don't bump.";
const GRIP: &str = "How much it grips what it touches: 0 slides like ice, 1 sticks";

pub fn promises() -> Vec<Promise> {
    // Every Physics setting is listed here, field by field. A new field in
    // tf_physics::Settings stops this from building until it is added below
    // with its promise.
    let Settings {
        solid: _,
        trigger_zone: _,
        shape: _,
        moves: _,
        weight_kg: _,
        bounce: _,
        grip: _,
        can_skip_on_water: _,
        layer: _,
    } = Settings::default();

    let mut out = Vec::new();
    for owner in Owner::ALL {
        out.push(on(
            owner,
            "Solid",
            "Things bump into it while playing. Turn this off for grass, flowers and anything people should walk through.",
            solid,
        ));
        out.push(on(
            owner,
            "Trigger zone",
            "An invisible area that notices when something goes in or out. Nothing bumps into it.",
            trigger_zone,
        ));
        for m in Moves::ALL {
            out.push(moves(owner, m));
        }
        out.push(on(
            owner,
            WEIGHT,
            "Weight (kg): how heavy it is. Heavy things are harder to push.",
            weight,
        ));
        out.push(on(
            owner,
            BOUNCE,
            "Bounce: 0 lands without bouncing; 1 bounces back as high as it fell.",
            bounce,
        ));
        out.push(on(
            owner,
            GRIP,
            "Grip: how much it grips what it touches: 0 slides like ice, 1 sticks.",
            grip,
        ));
        out.push(on(
            owner,
            "",
            "Play gets every Physics setting the Inspector shows, unchanged.",
            handoff,
        ));
        out.push(Promise {
            place: PLACE,
            control: "Can skip on water",
            on: owner.words(),
            says: "Skips across lakes and rivers when it hits them fast and flat.",
            keep: Keep::NotYet(
                "Play doesn't float or skip things on water yet (that work was put off); \
                 the setting only goes into the exports.",
            ),
        });
        out.push(on(owner, LAYER, LAYER_SAYS, layer));
        out.push(on(
            owner,
            "Show shapes",
            "Draws the shape physics uses for each solid thing as an outline.",
            show_shapes,
        ));
    }
    // Shapes are checked on models, whose shape is known exactly (a cube, a
    // tall cylinder, a ring). Placed objects make theirs with the same
    // tf_physics::resolve; the handoff promise checks they get the setting.
    for s in Shape::ALL {
        out.push(shape(s));
    }
    out
}

fn on(owner: Owner, control: &'static str, says: &'static str, f: fn(Owner) -> R) -> Promise {
    Promise {
        place: PLACE,
        control,
        on: owner.words(),
        says,
        keep: Keep::Check(Box::new(move || f(owner))),
    }
}

fn moves(owner: Owner, m: Moves) -> Promise {
    let (says, f): (&'static str, fn(Owner) -> R) = match m {
        Moves::StaysStill => (
            "Never moves, like rocks, buildings and the ground.",
            stays_still,
        ),
        Moves::PushedByPhysics => ("Falls, rolls and gets pushed around.", pushed_by_physics),
        Moves::MovedByLogic => (
            "Moved by game rules, and pushes things out of its way.",
            moved_by_logic,
        ),
    };
    Promise {
        place: "Inspector > Physics > Moves",
        control: m.word(),
        on: owner.words(),
        says,
        keep: Keep::Check(Box::new(move || f(owner))),
    }
}

// ---- The checks ---------------------------------------------------------------

/// A stage with the player at the start, looking at a prop `ahead` metres
/// away whose base is `lift` metres off the ground.
fn stage_with(owner: Owner, ahead: f32, lift: f32) -> (Stage, Prop) {
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(ahead);
    let p = s.add(owner, cube(), at, lift);
    (s, p)
}

fn solid(owner: Owner) -> R {
    // On (the default): walking at it, the player stops in front of it.
    let (mut s, p) = stage_with(owner, 6.0, 0.0);
    s.play()?;
    s.h.hold(&["W"], 240);
    let eye = s.eye();
    want(eye.z > p.start.z + 0.2, || {
        format!(
            "with Solid on, the player walked through it: the player is at z {:.2}, it is at z {:.2}",
            eye.z, p.start.z
        )
    })?;
    // Off: the player walks through.
    let (mut s, p) = stage_with(owner, 6.0, 0.0);
    s.physics(&p, &["Solid"])?;
    s.play()?;
    s.h.hold(&["W"], 240);
    let eye = s.eye();
    want(eye.z < p.start.z - 1.0, || {
        format!(
            "with Solid off, the player couldn't walk through it: the player stopped at z {:.2}, it is at z {:.2}",
            eye.z, p.start.z
        )
    })
}

fn trigger_zone(owner: Owner) -> R {
    let (mut s, p) = stage_with(owner, 6.0, 0.0);
    s.physics(&p, &["Trigger zone"])?;
    let mut r = Rules::new();
    let enters = r.add(Op::SomethingEnters);
    r.keep((enters, 0), "entered", None);
    let leaves = r.add(Op::SomethingLeaves);
    r.keep((leaves, 0), "left", None);
    s.rules(&p.key, r.done("Zone"));
    s.play()?;
    s.h.hold(&["W"], 240);
    let eye = s.eye();
    want(eye.z < p.start.z - 1.0, || {
        format!(
            "something bumped into the trigger zone: the player stopped at z {:.2}, the zone is at z {:.2}",
            eye.z, p.start.z
        )
    })?;
    want(s.variable(&p.key, "entered") == Some(1.0), || {
        "the zone didn't notice the player going in (When something enters didn't start)".into()
    })?;
    want(s.variable(&p.key, "left") == Some(1.0), || {
        "the zone didn't notice the player coming out (When something leaves didn't start)".into()
    })
}

/// Lift a prop 3 m, set how it moves, play for `seconds` and say where its
/// base went.
fn dropped(
    owner: Owner,
    clicks: &[&str],
    rules: Option<Rules>,
    seconds: f32,
) -> Result<(Prop, Vec3), String> {
    let (mut s, p) = stage_with(owner, 12.0, 3.0);
    s.physics(&p, clicks)?;
    if let Some(r) = rules {
        s.rules(&p.key, r.done("Rules"));
    }
    s.play()?;
    let first = s.pose(&p)?.position;
    s.wait(seconds);
    let now = s.pose(&p)?.position;
    Ok((Prop { start: first, ..p }, now))
}

fn stays_still(owner: Owner) -> R {
    let (p, now) = dropped(owner, &["Stays still"], None, 2.0)?;
    want(now.distance(p.start) < 0.01, || {
        format!(
            "set to Stays still 3 m up, it moved {:.2} m in 2 seconds",
            now.distance(p.start)
        )
    })
}

fn pushed_by_physics(owner: Owner) -> R {
    let (p, now) = dropped(owner, &["Pushed by physics"], None, 2.0)?;
    want(now.y < p.start.y - 1.5, || {
        format!(
            "set to Pushed by physics 3 m up, it didn't fall: its base went from {:.2} to {:.2} m in 2 seconds",
            p.start.y, now.y
        )
    })
}

fn moved_by_logic(owner: Owner) -> R {
    // Every step, Move it 5 cm across.
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let mv = r.add(Op::MoveBy);
    r.set(mv, 2, Value::Position([0.05, 0.0, 0.0]));
    r.link(every, 0, mv, 0);
    let (p, now) = dropped(owner, &["Moved by logic"], Some(r), 1.0)?;
    let d = now - p.start;
    want((2.5..3.5).contains(&d.x), || {
        format!(
            "game rules moved it 5 cm a step for 60 steps, but it went {:.2} m, not 3 m",
            d.x
        )
    })?;
    want(d.y.abs() < 0.05, || {
        format!(
            "set to Moved by logic 3 m up, it fell or rose {:.2} m: only game rules should move it",
            d.y
        )
    })
}

/// How far a prop slides in 1.5 seconds after one push across, given once
/// it has landed and settled.
fn pushed_across(
    owner: Owner,
    clicks: &[&str],
    setting: Option<(&str, f64)>,
    strength: f32,
) -> Result<f32, String> {
    let (mut s, p) = stage_with(owner, 12.0, 0.3);
    s.physics(&p, clicks)?;
    if let Some((label, v)) = setting {
        s.set(label, v)?;
    }
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let wait = r.add(Op::Wait);
    r.set(wait, 1, Value::Number(1.0));
    let push = r.add(Op::Push);
    r.set(push, 2, Value::Position([1.0, 0.0, 0.0]));
    r.set(push, 3, Value::Number(strength));
    r.link(start, 0, wait, 0);
    r.link(wait, 0, push, 0);
    s.rules(&p.key, r.done("Shove"));
    s.play()?;
    s.wait(0.95);
    let a = s.pose(&p)?.position;
    s.wait(1.5);
    let b = s.pose(&p)?.position;
    Ok(b.x - a.x)
}

fn weight(owner: Owner) -> R {
    let light = pushed_across(
        owner,
        &["Pushed by physics", "Box"],
        Some((WEIGHT, 1.0)),
        20.0,
    )?;
    let heavy = pushed_across(
        owner,
        &["Pushed by physics", "Box"],
        Some((WEIGHT, 1000.0)),
        20.0,
    )?;
    want(light > 0.5 && light > heavy * 5.0, || {
        format!(
            "the same push moved a 1 kg one {light:.2} m and a 1000 kg one {heavy:.2} m: heavy things should be much harder to push"
        )
    })
}

/// How high it comes back up after first landing, dropped from 3 m.
fn rebound(owner: Owner, bounce: f64) -> Result<f32, String> {
    let (mut s, p) = stage_with(owner, 12.0, 3.0);
    s.physics(&p, &["Pushed by physics", "Box"])?;
    s.set(BOUNCE, bounce)?;
    s.play()?;
    let top = s.pose(&p)?.position.y;
    let mut lowest = f32::INFINITY;
    let mut landed = false;
    let mut back_up: f32 = 0.0;
    let mut last = top;
    for _ in 0..240 {
        s.h.frames(1);
        let y = s.pose(&p)?.position.y;
        if !landed && y > last && lowest < top - 1.0 {
            landed = true;
        }
        if landed {
            back_up = back_up.max(y - lowest);
        } else {
            lowest = lowest.min(y);
        }
        last = y;
    }
    Ok(back_up)
}

fn bounce(owner: Owner) -> R {
    let dead = rebound(owner, 0.0)?;
    let lively = rebound(owner, 1.0)?;
    want(dead < 0.1, || {
        format!(
            "with Bounce 0 it came back up {dead:.2} m after landing: it should land without bouncing"
        )
    })?;
    // As high as it fell, give or take what a box loses to turning.
    want(lively > 3.0 * 0.7, || {
        format!("with Bounce 1 it came back up only {lively:.2} m after falling 3 m")
    })
}

fn grip(owner: Owner) -> R {
    let ice = pushed_across(
        owner,
        &["Pushed by physics", "Box"],
        Some((GRIP, 0.0)),
        40.0,
    )?;
    let sticky = pushed_across(
        owner,
        &["Pushed by physics", "Box"],
        Some((GRIP, 1.0)),
        40.0,
    )?;
    // A push to 4 m/s: on ice that slides many metres; sticking, it barely moves.
    want(ice > 1.0 && sticky < ice * 0.5, || {
        format!(
            "pushed to 4 m/s, it slid {ice:.2} m with Grip 0 and {sticky:.2} m with Grip 1: \
             no grip should slide like ice, far further than full grip"
        )
    })
}

/// Play gets the Inspector's settings, whatever they are. This is the
/// promise the 0.7.0 bug broke: play swapped a model's Moves for Stays still.
fn handoff(owner: Owner) -> R {
    let combos: &[&[&str]] = &[
        &["Pushed by physics"],
        &["Moved by logic"],
        &["Stays still"],
        &["Ball", "Pushed by physics"],
        &["Capsule", "Moved by logic"],
        &["Trigger zone"],
        &["Solid", "Trigger zone"],
    ];
    for clicks in combos {
        let (mut s, p) = stage_with(owner, 12.0, 1.0);
        s.physics(&p, clicks)?;
        // A rule, so the thing is in play even when it is neither solid nor
        // a trigger zone.
        let mut r = Rules::new();
        r.add(Op::PlayStarts);
        s.rules(&p.key, r.done("Here"));
        let shown = s.h.app.physics.by_key.get(&p.key).copied();
        let shown = shown.unwrap_or_else(|| {
            let cat = (owner == Owner::Placed).then_some(tf_assets::Category::Rocks);
            s.h.app.physics.get(&p.key, cat)
        });
        s.play()?;
        let got = s.game().world.settings_of(p.play_id);
        want(got == Some(shown), || {
            format!(
                "after clicking {clicks:?}, the Inspector shows {shown:?} but play was given {got:?}"
            )
        })?;
    }
    Ok(())
}

/// Lines drawn by Show shapes in one frame of the 3D view.
fn outline_lines(s: &mut Stage) -> usize {
    let ctx = tf_core_ctx();
    let a = &mut s.h.app;
    let mut out = ctx.run_ui(egui_input(), |ui| {
        let rect = ui.max_rect();
        a.draw_physics_overlay(ui, rect, rect.width() / rect.height());
    });
    out.textures_delta.clear();
    out.shapes.len()
}

fn tf_core_ctx() -> eframe::egui::Context {
    eframe::egui::Context::default()
}

fn egui_input() -> eframe::egui::RawInput {
    eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(1600.0, 900.0),
        )),
        ..Default::default()
    }
}

fn show_shapes(owner: Owner) -> R {
    let (mut s, p) = stage_with(owner, 8.0, 0.0);
    s.app().camera.position.y += 3.0;
    s.app().camera.pitch = -0.3;
    let off = outline_lines(&mut s);
    s.physics(&p, &["Show shapes"])?;
    let on = outline_lines(&mut s);
    want(off == 0 && on > 0, || {
        format!("Show shapes drew {off} lines while off and {on} while on")
    })
}

// ---- Shapes --------------------------------------------------------------------

fn shape(sh: Shape) -> Promise {
    let (says, f): (&'static str, fn() -> R) = match sh {
        Shape::Automatic => (
            "TerraForge picks a box, a capsule or a wrapped shape from the model.",
            automatic,
        ),
        Shape::Box => (
            "A box around the model. Quick, and good for crates and buildings.",
            boxy,
        ),
        Shape::Ball => ("A ball around the model. Rolls.", ball),
        Shape::Capsule => (
            "An upright pill shape. Good for posts, trunks and people.",
            capsule,
        ),
        Shape::Exact => (
            "The model's own triangles. Only for things that stay still.",
            exact,
        ),
    };
    Promise {
        place: "Inspector > Physics > Shape",
        control: sh.word(),
        on: Owner::Model.words(),
        says,
        keep: Keep::Check(Box::new(f)),
    }
}

fn tall() -> tf_model::Primitive {
    tf_model::Primitive::Cylinder {
        radius: 0.5,
        height: 2.0,
        sides: 24,
    }
}

/// A post tall enough for Automatic to pick a capsule.
fn taller() -> tf_model::Primitive {
    tf_model::Primitive::Cylinder {
        radius: 0.5,
        height: 3.0,
        sides: 24,
    }
}

fn ring() -> tf_model::Primitive {
    tf_model::Primitive::Torus {
        radius: 1.0,
        tube_radius: 0.25,
        segments: 32,
        tube_segments: 12,
    }
}

/// What the player would stand on at these spots across a still model, as
/// (hit the model?, height) for each, after picking a shape.
fn probe(
    model: tf_model::Primitive,
    clicks: &[&str],
    spots: &[(f32, f32)],
) -> Result<Vec<(bool, f32)>, String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(15.0);
    let p = s.add(Owner::Model, model, at, 0.0);
    s.physics(&p, clicks)?;
    s.play()?;
    // The model's base, where the editor shows it.
    let c = p.start;
    spots
        .iter()
        .map(|(dx, dz)| {
            let (thing, y) = s
                .game()
                .world
                .solid_below(c.x + dx, c.z + dz)
                .ok_or("nothing at all below, not even the ground")?;
            Ok((thing == Some(p.play_id), y - c.y))
        })
        .collect()
}

const CORNER: (f32, f32) = (0.45, 0.45);
const MIDDLE: (f32, f32) = (0.0, 0.0);
const WIDE: (f32, f32) = (0.8, 0.0);

fn boxy() -> R {
    let hits = probe(tall(), &["Box"], &[CORNER, WIDE])?;
    want(hits[0].0 && !hits[1].0, || {
        format!("a Box around a 1 m wide post should cover its corners and nothing wider: {hits:?}")
    })
}

fn ball() -> R {
    // A ball around a 2 m tall post is 2 m across, wider than the post.
    let hits = probe(tall(), &["Ball"], &[WIDE])?;
    want(hits[0].0, || {
        format!("a Ball around a 2 m tall post should reach 0.8 m out: {hits:?}")
    })
}

fn capsule() -> R {
    let hits = probe(tall(), &["Capsule"], &[MIDDLE, CORNER, WIDE])?;
    want(
        hits[0].0 && (hits[0].1 - 2.0).abs() < 0.1 && !hits[1].0 && !hits[2].0,
        || format!("a Capsule on a 2 m post should be round (no corners) and 2 m tall: {hits:?}"),
    )
}

fn automatic() -> R {
    let block = probe(cube(), &["Automatic"], &[CORNER])?;
    want(block[0].0, || {
        format!("Automatic on a cube should pick a box: {block:?}")
    })?;
    let post = probe(taller(), &["Automatic"], &[CORNER, MIDDLE])?;
    want(!post[0].0 && post[1].0, || {
        format!("Automatic on a tall post should pick a capsule (no corners): {post:?}")
    })
}

fn exact() -> R {
    // A still ring: the middle is open, the ring itself is solid.
    let still = probe(ring(), &["Exact"], &[MIDDLE, (1.0, 0.0)])?;
    want(!still[0].0 && still[1].0, || {
        format!("Exact on a still ring should leave its hole open and the ring solid: {still:?}")
    })?;
    // Moving, Exact can't be used, so Automatic (a wrapped shape) is.
    let moving = probe(ring(), &["Exact", "Moved by logic"], &[MIDDLE])?;
    want(moving[0].0, || {
        format!(
            "Exact on a moving ring should fall back to Automatic, which covers the hole: {moving:?}"
        )
    })
}

fn layer(owner: Owner) -> R {
    // On Wall, picked from the Inspector's list: the player bumps into it,
    // until Default and Wall are set to pass through each other.
    for pass in [false, true] {
        let (mut s, p) = stage_with(owner, 6.0, 0.0);
        s.app().logic.layers.names[7] = "Wall".into();
        if pass {
            s.app().logic.layers.set_ignore(0, 7, true);
        }
        s.physics(&p, &[LAYER, "7: Wall"])?;
        s.play()?;
        let on = s.game().world.layer(p.play_id);
        want(on == Some(7), || {
            format!("picked Wall (layer 7) in the Inspector, it plays on layer {on:?}")
        })?;
        s.h.hold(&["W"], 240);
        let eye = s.eye();
        if pass {
            want(eye.z < p.start.z - 1.0, || {
                format!(
                    "on Wall, which passes through Default, the player should walk through it; the player stopped at z {:.2}, it is at z {:.2}",
                    eye.z, p.start.z
                )
            })?;
        } else {
            want(eye.z > p.start.z + 0.2, || {
                format!(
                    "on Wall, the player (on Default) should bump into it; the player is at z {:.2}, it is at z {:.2}",
                    eye.z, p.start.z
                )
            })?;
        }
    }
    Ok(())
}
