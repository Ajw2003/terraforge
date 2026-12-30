//! Promises of Logic's boxes that act on the game while playing: things
//! (turning, sizing, copying, attaching, finding, names), screens, sounds,
//! physics, keys and the mouse, and phones. Each check builds the scene a
//! person would, presses Play and measures what happens.

use super::logic::{behaviour, field, lit, show, stopped};
use super::stage::{Owner, Prop, R, Rules, Stage, cube, want};
use eframe::egui;
use tf_core::glam::{Quat, Vec3};
use tf_logic::{Behaviour, Field, MethodDef, Op, Param, PinKind, SCENE, Value};

type B = super::stage::Box;

fn n(x: f32) -> Value {
    Value::Number(x)
}
fn pos(x: f32, y: f32, z: f32) -> Value {
    Value::Position([x, y, z])
}

// ---- The stage --------------------------------------------------------------

/// A Model-mode prop `ahead` of the player, its base `lift` metres up, with
/// these Physics clicks, and the stage not playing yet.
fn prop(ahead: f32, lift: f32, clicks: &[&str]) -> Result<(Stage, Prop), String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(ahead);
    let p = s.add(Owner::Model, cube(), at, lift);
    s.physics(&p, clicks)?;
    Ok((s, p))
}

/// The prop's name, as the Model list shows it and play knows it.
fn name_of(s: &Stage, p: &Prop) -> String {
    s.h.app
        .models
        .doc
        .list
        .get(p.play_id & !super::stage::MODEL_BIT)
        .map(|m| m.name.clone())
        .unwrap_or_default()
}

/// Put rules on `key` and keep boxes that reach other behaviours in step,
/// as Logic mode does when they are picked.
fn put(s: &mut Stage, key: &str, b: Behaviour) {
    s.rules(key, b);
    tf_logic::link_scene(&mut s.app().logic.behaviours);
}

/// Press Play and let it run, failing on a stopped rule.
fn play(s: &mut Stage, seconds: f32) -> R {
    s.play()?;
    s.wait(seconds);
    stopped(s)
}

/// A field of the rules on `key`.
fn val(s: &Stage, key: &str, name: &str) -> Option<Value> {
    s.game().field_value(key, 0, name)
}

fn is(s: &Stage, key: &str, name: &str, v: Value, what: &str) -> R {
    let got = val(s, key, name);
    want(
        got.as_ref().is_some_and(|g| super::logic::close(g, &v)),
        || {
            format!(
                "{what}: expected {}, the game has {}",
                show(&v),
                got.as_ref().map_or("nothing".into(), show)
            )
        },
    )
}

fn number(s: &Stage, key: &str, name: &str) -> f32 {
    val(s, key, name).map_or(f32::NAN, |v| v.number())
}

fn position(s: &Stage, key: &str, name: &str) -> Vec3 {
    match val(s, key, name) {
        Some(Value::Position(v)) => v.into(),
        _ => Vec3::NAN,
    }
}

fn vector2(s: &Stage, key: &str, name: &str) -> [f32; 2] {
    match val(s, key, name) {
        Some(Value::Vector2(v)) => v,
        _ => [f32::NAN; 2],
    }
}

/// A Find by name box for the prop.
fn find(r: &mut Rules, name: &str) -> B {
    r.named(Op::FindByName, name)
}

/// A box giving the prop's position plus `by`.
fn beside(r: &mut Rules, thing: B, by: [f32; 3]) -> B {
    let at = r.add(Op::PositionOf);
    r.link(thing, 0, at, 0);
    let plus = r.add(Op::Add);
    let off = lit(r, Value::Position(by));
    r.link(at, 0, plus, 0);
    r.link(off, 0, plus, 1);
    plus
}

/// A rotation box from angles.
fn rot(r: &mut Rules, x: f32, y: f32, z: f32) -> B {
    let b = r.add(Op::MakeRotation);
    for (k, v) in [x, y, z].into_iter().enumerate() {
        r.set(b, k, n(v));
    }
    b
}

/// Link flow boxes one after another from `from`.
fn chain(r: &mut Rules, from: (B, usize), boxes: &[B]) -> (B, usize) {
    let mut at = from;
    for b in boxes {
        r.link(at.0, at.1, *b, 0);
        at = (*b, 0);
    }
    at
}

fn turned(a: Quat, b: Quat) -> f32 {
    a.angle_between(b).to_degrees()
}

// ---- Screens, sounds, destroy, hide ---------------------------------------------

/// The key a pick list would give for the target called `name`.
fn picked(
    s: &Stage,
    kind: tf_logic::links::Kind,
    name: &str,
) -> Result<tf_logic::links::Target, String> {
    s.h.app
        .link_targets()
        .named(kind, name)
        .cloned()
        .ok_or_else(|| format!("the pick list has no {} called {name}", kind.word()))
}

/// A box pointing at `t`, as picking it from the box's list makes it.
fn pointing(r: &mut Rules, op: Op, t: &tf_logic::links::Target) -> B {
    let b = r.named(op, &t.name);
    r.0.node_mut(b).unwrap().kind.link = t.key.clone();
    b
}

/// Rename the screen called `from`; the boxes pointing at it follow.
fn rename_screen(s: &mut Stage, from: &str, to: &str) {
    let doc = &mut s.app().game_ui.doc;
    if let Some(i) = doc.screen_index(from) {
        doc.screens[i].name = to.into();
    }
    s.h.frames(2);
}

fn hud_shown(s: &Stage, name: &str) -> bool {
    let doc = &s.h.app.game_ui.doc;
    let session = s.h.app.play.session.as_ref().expect("playing");
    doc.screen_index(name)
        .is_some_and(|i| session.ui.is_shown(i))
}

/// When play starts: hide the HUD, wait, show it again.
fn hide_then_show(rename: bool) -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    s.app().game_ui.add_ready("HUD");
    s.h.frames(2);
    let hud = picked(&s, tf_logic::links::Kind::Screen, "HUD")?;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let hide = pointing(&mut r, Op::HideScreen, &hud);
    let wait = r.add(Op::Wait);
    r.set(wait, 1, n(0.5));
    let show = pointing(&mut r, Op::ShowScreen, &hud);
    chain(&mut r, (start, 0), &[hide, wait, show]);
    put(&mut s, SCENE, behaviour(r, vec![])?);
    let name = if rename {
        rename_screen(&mut s, "HUD", "Score bar");
        "Score bar"
    } else {
        "HUD"
    };
    play(&mut s, 0.2)?;
    want(!hud_shown(&s, name), || {
        format!("Hide screen {name} should hide it; it is still shown")
    })?;
    s.wait(0.6);
    want(hud_shown(&s, name), || {
        format!("Show screen {name} should show it again; it isn't shown")
    })
}

pub fn show_and_hide_screen() -> R {
    hide_then_show(false)
}

pub fn show_screen_renamed() -> R {
    hide_then_show(true)
}

pub fn hide_screen_renamed() -> R {
    hide_then_show(true)
}

fn key_event(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn tap(s: &mut Stage, key: egui::Key) {
    s.h.events(vec![key_event(key, true)]);
    s.h.events(vec![key_event(key, false)]);
    s.h.frames(2);
}

/// The main menu's Play button pressed from the keyboard, as a person can.
fn press_play_button(rename: bool) -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    s.app().game_ui.add_ready("Main menu");
    s.h.frames(2);
    let button = picked(&s, tf_logic::links::Kind::Button, "Play")?;
    let mut r = Rules::new();
    let pressed = pointing(&mut r, Op::ButtonPressed, &button);
    r.keep((pressed, 0), "pressed", None);
    put(
        &mut s,
        SCENE,
        behaviour(r, vec![field("pressed", PinKind::Number)])?,
    );
    if rename {
        let id: u64 = button
            .key
            .trim_start_matches("button:")
            .parse()
            .unwrap_or(0);
        if let Some(e) = s.app().game_ui.doc.find_mut(id) {
            e.name = "Start".into();
        }
        s.h.frames(2);
    }
    play(&mut s, 0.1)?;
    want(s.game().variable(SCENE, 0, "pressed") != Some(1.0), || {
        "When a button is pressed started before anything was pressed".into()
    })?;
    // The arrow keys move between a menu's buttons, Enter presses one.
    tap(&mut s, egui::Key::ArrowDown);
    tap(&mut s, egui::Key::Enter);
    s.wait(0.2);
    want(s.game().variable(SCENE, 0, "pressed") == Some(1.0), || {
        format!(
            "the main menu's {} button was pressed, but When a button is pressed didn't start",
            if rename { "renamed Play" } else { "Play" }
        )
    })
}

pub fn button_pressed() -> R {
    press_play_button(false)
}

pub fn button_renamed() -> R {
    press_play_button(true)
}

pub fn destroy() -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let wait = r.add(Op::Wait);
    r.set(wait, 1, n(0.3));
    let destroy = r.add(Op::Destroy);
    chain(&mut r, (start, 0), &[wait, destroy]);
    put(&mut s, &p.key, behaviour(r, vec![])?);
    play(&mut s, 0.1)?;
    want(s.game().world.in_physics(p.play_id), || {
        "it was out of the game before Destroy ran".into()
    })?;
    s.wait(0.5);
    let w = &s.game().world;
    want(w.gone().any(|g| g == p.play_id), || {
        "Destroy should take it out of the game; it is still there".into()
    })?;
    want(!w.in_physics(p.play_id), || {
        "a destroyed thing should bump nothing; physics still has it".into()
    })?;
    s.click("Stop")?;
    let id = p.play_id & !super::stage::MODEL_BIT;
    want(s.h.app.models.doc.list.get(id).is_some(), || {
        "Stop should bring a destroyed thing back; the model is gone from the scene".into()
    })
}

pub fn hide_and_show() -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let name = name_of(&s, &p);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let hide = r.add(Op::Hide);
    let it = find(&mut r, &name);
    r.link(it, 0, hide, 1);
    let wait = r.add(Op::Wait);
    r.set(wait, 1, n(0.5));
    let show = r.add(Op::Show);
    r.link(it, 0, show, 1);
    chain(&mut r, (start, 0), &[hide, wait, show]);
    put(&mut s, SCENE, behaviour(r, vec![])?);
    play(&mut s, 0.2)?;
    let w = &s.game().world;
    want(!w.is_active(p.play_id), || {
        "Hide should hide it; it is still shown".into()
    })?;
    want(!w.in_physics(p.play_id), || {
        "a hidden thing should bump nothing; physics still has it".into()
    })?;
    s.wait(0.6);
    want(s.game().world.is_active(p.play_id), || {
        "Show should bring it back; it is still hidden".into()
    })?;
    let at = s.pose(&p)?.position;
    want(at.distance(p.start) < 0.05, || {
        format!(
            "Show should bring it back where it was, {}; it is at {at}",
            p.start
        )
    })
}

pub fn play_sound() -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let tone: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.06).sin() * 0.4).collect();
    let data = tf_sound::SoundData::from_mono(&tone);
    s.app().sound.store.insert(
        "door bell.wav",
        tf_sound::wav_bytes(&data.frames, tf_sound::Channels::Mono),
    );
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let bell = r.named(Op::PlaySound, "Door bell");
    let missing = r.named(Op::PlaySound, "Thunder");
    chain(&mut r, (every, 0), &[bell, missing]);
    put(&mut s, SCENE, behaviour(r, vec![])?);
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let bell = r.named(Op::PlaySound, "Door bell");
    r.link(every, 0, bell, 0);
    put(&mut s, &p.key.clone(), behaviour(r, vec![])?);
    play(&mut s, 0.2)?;
    let notices = &s.h.app.notices;
    want(
        notices
            .iter()
            .any(|n| n.contains("Thunder") && n.contains("no sound of that name")),
        || "Play a sound naming a sound the scene hasn't got should say so in Notices".into(),
    )?;
    want(!notices.iter().any(|n| n.contains("Door bell")), || {
        "Play a sound \"Door bell\" should find the scene's door bell.wav, but Notices says it has none".into()
    })?;
    // shortcut: tests clear the mixer every frame (no sound card), so this
    // reads the sounds the game asks for, as play hands them to the mixer.
    let game = &mut s.app().play.session.as_mut().expect("playing").game;
    game.step_once(&tf_play::Actions::default());
    let sounds = game.take_sounds();
    want(
        sounds
            .iter()
            .any(|x| x.name == "Door bell" && x.at.is_none()),
        || format!("the scene's own rules should play the sound everywhere: {sounds:?}"),
    )?;
    want(
        sounds
            .iter()
            .any(|x| x.name == "Door bell" && x.at.is_some_and(|at| at.distance(p.start) < 1.0)),
        || {
            format!(
                "a thing's rules should play the sound from where the thing is, {}: {sounds:?}",
                p.start
            )
        },
    )
}

/// Play sound on loop, Set sound volume, Set sound pitch, Stop sound and
/// Is sound playing, on a thing's rules.
pub fn sounds() -> R {
    use tf_logic::SoundDo;
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let looped = r.named(Op::PlaySoundLooping, "Hum");
    let volume = r.named(Op::SetSoundVolume, "Hum");
    r.set(volume, 1, n(0.5));
    let pitch = r.named(Op::SetSoundPitch, "Hum");
    r.set(pitch, 1, n(2.0));
    let stop = r.named(Op::StopSound, "Hum");
    let end = chain(&mut r, (every, 0), &[looped, volume, pitch, stop]);
    let on = r.named(Op::IsSoundPlaying, "Hum");
    r.keep(end, "on", Some((on, 0)));
    put(
        &mut s,
        &p.key.clone(),
        behaviour(r, vec![field("on", PinKind::YesNo)])?,
    );
    play(&mut s, 0.2)?;
    // shortcut: tests clear the mixer every frame (no sound card), so this
    // reads what the game asks the mixer for and tells it what plays.
    let game = &mut s.app().play.session.as_mut().expect("playing").game;
    game.step_once(&tf_play::Actions::default());
    let sounds = game.take_sounds();
    let what: Vec<SoundDo> = sounds.iter().map(|x| x.what).collect();
    want(
        what == [
            SoundDo::Loop,
            SoundDo::Volume(0.5),
            SoundDo::Pitch(2.0),
            SoundDo::Stop,
        ],
        || {
            format!(
                "the boxes should loop, set volume 0.5, set pitch 2 and stop, in that order: {sounds:?}"
            )
        },
    )?;
    let from = sounds[0].from;
    want(
        sounds.iter().all(|x| {
            x.name == "Hum" && x.from == from && x.at.is_some_and(|at| at.distance(p.start) < 1.0)
        }) && from.is_some(),
        || {
            format!(
                "each should be the thing's Hum, from where the thing is, {}: {sounds:?}",
                p.start
            )
        },
    )?;
    game.set_playing_sounds(vec![("hum.wav".into(), from)]);
    game.step_once(&tf_play::Actions::default());
    is(
        &s,
        &p.key,
        "on",
        Value::YesNo(true),
        "Is sound playing while the thing's hum plays",
    )?;
    let game = &mut s.app().play.session.as_mut().expect("playing").game;
    game.set_playing_sounds(vec![("hum".into(), None)]);
    game.step_once(&tf_play::Actions::default());
    is(
        &s,
        &p.key,
        "on",
        Value::YesNo(false),
        "Is sound playing when only the whole scene plays a hum",
    )
}

// ---- Turning, size, copies, attaching, names --------------------------------------

/// Rules on a Moved by logic prop; play `seconds`.
fn on_prop(r: Rules, fields: Vec<Field>, seconds: f32) -> Result<(Stage, Prop), String> {
    let (mut s, p) = prop(8.0, 0.0, &["Moved by logic"])?;
    put(&mut s, &p.key.clone(), behaviour(r, fields)?);
    play(&mut s, seconds)?;
    Ok((s, p))
}

pub fn set_rotation() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let set = r.add(Op::SetRotation);
    let to = rot(&mut r, 0.0, 90.0, 0.0);
    r.link(to, 0, set, 2);
    let me = r.add(Op::Me);
    let of = r.add(Op::RotationOf);
    r.link(me, 0, of, 0);
    let angles = r.add(Op::RotationAngles);
    r.link(of, 0, angles, 0);
    let at = chain(&mut r, (start, 0), &[set]);
    r.keep(at, "angles", Some((angles, 0)));
    let (s, p) = on_prop(r, vec![field("angles", PinKind::Position)], 0.2)?;
    let now = s.pose(&p)?.rotation;
    let want_q = Quat::from_rotation_y(90f32.to_radians());
    want(turned(now, want_q) < 1.0, || {
        format!(
            "Set rotation to (0, 90, 0) left it turned {:.1} degrees from that",
            turned(now, want_q)
        )
    })?;
    is(
        &s,
        &p.key,
        "angles",
        pos(0.0, 90.0, 0.0),
        "Angles of Rotation of this thing after that",
    )
}

pub fn turn() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let a = r.add(Op::Turn);
    r.set(a, 3, n(45.0));
    let b = r.add(Op::Turn);
    r.set(b, 3, n(45.0));
    chain(&mut r, (start, 0), &[a, b]);
    let (s, p) = on_prop(r, vec![], 0.2)?;
    let now = s.pose(&p)?.rotation;
    let want_q = Quat::from_rotation_y(90f32.to_radians());
    want(turned(now, want_q) < 1.0, || {
        format!(
            "Turn 45 degrees around Y twice should turn it 90; it is {:.1} degrees from that",
            turned(now, want_q)
        )
    })
}

pub fn look_at() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let look = r.add(Op::LookAt);
    let me = r.add(Op::Me);
    let target = beside(&mut r, me, [5.0, 3.0, 0.0]);
    r.link(target, 0, look, 2);
    let dirs = r.add(Op::Directions);
    r.link(me, 0, dirs, 0);
    let at = chain(&mut r, (start, 0), &[look]);
    let at = (r.keep(at, "forward", Some((dirs, 0))), 0);
    r.keep(at, "up", Some((dirs, 2)));
    let (s, p) = on_prop(
        r,
        vec![
            field("forward", PinKind::Position),
            field("up", PinKind::Position),
        ],
        0.2,
    )?;
    let front = s.pose(&p)?.rotation * Vec3::NEG_Z;
    let aim = Vec3::new(5.0, 3.0, 0.0).normalize();
    want(front.angle_between(aim).to_degrees() < 2.0, || {
        format!("Look at a point should turn its front (-Z) at it; it points {front}")
    })?;
    let up = position(&s, &p.key, "up");
    want(up.y > 0.8, || {
        format!("Look at keeps it upright; its up is {up}")
    })?;
    let fwd = position(&s, &p.key, "forward");
    want(fwd.angle_between(aim).to_degrees() < 2.0, || {
        format!("its Forward after Look at should point at the target; it is {fwd}")
    })
}

pub fn directions() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let me = r.add(Op::Me);
    let dirs = r.add(Op::Directions);
    r.link(me, 0, dirs, 0);
    for (k, name) in ["forward", "right", "up"].into_iter().enumerate() {
        r.keep((start, 0), name, Some((dirs, k)));
    }
    let (s, p) = on_prop(
        r,
        ["forward", "right", "up"]
            .into_iter()
            .map(|n| field(n, PinKind::Position))
            .collect(),
        0.1,
    )?;
    is(
        &s,
        &p.key,
        "forward",
        pos(0.0, 0.0, -1.0),
        "Forward of an unturned thing (its front is -Z)",
    )?;
    is(
        &s,
        &p.key,
        "right",
        pos(1.0, 0.0, 0.0),
        "Right of an unturned thing",
    )?;
    is(
        &s,
        &p.key,
        "up",
        pos(0.0, 1.0, 0.0),
        "Up of an unturned thing",
    )
}

pub fn size() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let me = r.add(Op::Me);
    let size = r.add(Op::SizeOf);
    r.link(me, 0, size, 0);
    let before = r.keep((start, 0), "before", Some((size, 0)));
    let set = r.add(Op::SetSize);
    r.set(set, 2, n(2.0));
    let at = chain(&mut r, (before, 0), &[set]);
    r.keep(at, "after", Some((size, 0)));
    let (s, p) = on_prop(
        r,
        vec![
            field("before", PinKind::Number),
            field("after", PinKind::Number),
        ],
        0.1,
    )?;
    is(&s, &p.key, "before", n(1.0), "Size of a thing as made")?;
    is(&s, &p.key, "after", n(2.0), "Size of it after Set size 2")?;
    let real = s.game().world.scale_of(p.play_id);
    want(real.is_some_and(|v| (v - 2.0).abs() < 1e-3), || {
        format!("Set size 2 should make it twice as big; play has it at {real:?}")
    })
}

pub fn make_copy() -> R {
    let (mut s, p) = prop(8.0, 0.0, &["Moved by logic"])?;
    let name = name_of(&s, &p);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let it = find(&mut r, &name);
    let copy = r.add(Op::MakeCopy);
    r.link(it, 0, copy, 1);
    let at = beside(&mut r, it, [3.0, 0.0, 0.0]);
    r.link(at, 0, copy, 2);
    let still = rot(&mut r, 0.0, 0.0, 0.0);
    r.link(still, 0, copy, 3);
    let called = r.add(Op::NameOf);
    r.link(copy, 1, called, 0);
    chain(&mut r, (start, 0), &[copy]);
    r.keep((copy, 0), "copyName", Some((called, 0)));
    put(
        &mut s,
        SCENE,
        behaviour(r, vec![field("copyName", PinKind::Text)])?,
    );
    play(&mut s, 0.2)?;
    let copies: Vec<_> = s.game().world.copies().collect();
    want(copies.len() == 1, || {
        format!(
            "Make a copy should make one copy; play has {}",
            copies.len()
        )
    })?;
    let (_, from, pose, scale) = copies[0];
    want(from == p.play_id, || "the copy isn't of the thing".into())?;
    want(
        pose.position.distance(p.start + Vec3::X * 3.0) < 0.05,
        || {
            format!(
                "the copy should be 3 m across from it, at {}; it is at {}",
                p.start + Vec3::X * 3.0,
                pose.position
            )
        },
    )?;
    want((scale - 1.0).abs() < 1e-3, || {
        format!("the copy should have its size; it is {scale}")
    })?;
    let got = val(&s, SCENE, "copyName")
        .map(|v| v.text())
        .unwrap_or_default();
    want(got.starts_with(&name) && got.contains("copy"), || {
        format!("Copy should be the new thing, named like \"{name} copy 1\"; its name is \"{got}\"")
    })
}

pub fn attach() -> R {
    let (mut s, p) = prop(4.0, 0.0, &[])?;
    let name = name_of(&s, &p);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let it = find(&mut r, &name);
    let player = r.add(Op::ThePlayer);
    let attach = r.add(Op::AttachTo);
    r.link(it, 0, attach, 1);
    r.link(player, 0, attach, 2);
    let parent = r.add(Op::ParentOf);
    r.link(it, 0, parent, 0);
    let is_player = r.add(Op::IsPlayer);
    r.link(parent, 0, is_player, 0);
    chain(&mut r, (start, 0), &[attach]);
    r.keep((attach, 0), "onPlayer", Some((is_player, 0)));
    let key = r.named(Op::KeyPressed, "R");
    let detach = r.add(Op::Detach);
    r.link(it, 0, detach, 1);
    r.link(key, 0, detach, 0);
    let none = r.add(Op::IsEqual);
    let nobody = r.add(Op::Nobody);
    r.link(parent, 0, none, 0);
    r.link(nobody, 0, none, 1);
    r.keep((detach, 0), "letGo", Some((none, 0)));
    put(
        &mut s,
        SCENE,
        behaviour(
            r,
            vec![
                field("onPlayer", PinKind::YesNo),
                field("letGo", PinKind::YesNo),
            ],
        )?,
    );
    play(&mut s, 0.1)?;
    is(
        &s,
        SCENE,
        "onPlayer",
        Value::YesNo(true),
        "Parent of it after Attach to the player is the player",
    )?;
    let walk = |s: &mut Stage| -> Result<(Vec3, Vec3), String> {
        let a = (s.game().world.player_position(), s.pose(&p)?.position);
        s.h.hold(&["D"], 60);
        let b = (s.game().world.player_position(), s.pose(&p)?.position);
        Ok((b.0 - a.0, b.1 - a.1))
    };
    let (walked, carried) = walk(&mut s)?;
    want(
        walked.length() > 1.0 && carried.distance(walked) < 0.1,
        || {
            format!(
                "attached to the player, it should go where the player goes: the player went {walked}, it went {carried}"
            )
        },
    )?;
    tap(&mut s, egui::Key::R);
    is(
        &s,
        SCENE,
        "letGo",
        Value::YesNo(true),
        "Parent of it after Let go is nobody",
    )?;
    let (walked, carried) = walk(&mut s)?;
    want(walked.length() > 1.0 && carried.length() < 0.05, || {
        format!(
            "after Let go it should stay where it is: the player went {walked}, it went {carried}"
        )
    })
}

pub fn names() -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let name = name_of(&s, &p);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let me = r.add(Op::Me);
    let called = r.add(Op::NameOf);
    r.link(me, 0, called, 0);
    let found = find(&mut r, &name);
    let same = r.add(Op::IsEqual);
    r.link(found, 0, same, 0);
    r.link(me, 0, same, 1);
    let missing = find(&mut r, "Nothing called this");
    let none = r.add(Op::IsEqual);
    let nobody = r.add(Op::Nobody);
    r.link(missing, 0, none, 0);
    r.link(nobody, 0, none, 1);
    let player = r.add(Op::ThePlayer);
    let pname = r.add(Op::NameOf);
    r.link(player, 0, pname, 0);
    for (f, b) in [
        ("name", called),
        ("found", same),
        ("missing", none),
        ("playerName", pname),
    ] {
        r.keep((start, 0), f, Some((b, 0)));
    }
    put(
        &mut s,
        &p.key.clone(),
        behaviour(
            r,
            vec![
                field("name", PinKind::Text),
                field("found", PinKind::YesNo),
                field("missing", PinKind::YesNo),
                field("playerName", PinKind::Text),
            ],
        )?,
    );
    play(&mut s, 0.1)?;
    let real = s
        .game()
        .world
        .name_of(p.play_id)
        .unwrap_or_default()
        .to_owned();
    is(
        &s,
        &p.key,
        "name",
        Value::Text(real.clone()),
        "Name of this thing",
    )?;
    want(real == name, || {
        format!("play names it \"{real}\", the Model list \"{name}\"")
    })?;
    is(
        &s,
        &p.key,
        "found",
        Value::YesNo(true),
        &format!("Find by name \"{name}\" finds this thing"),
    )?;
    is(
        &s,
        &p.key,
        "missing",
        Value::YesNo(true),
        "Find by name with a name nothing has gives nobody",
    )?;
    let pn = val(&s, &p.key, "playerName")
        .map(|v| v.text())
        .unwrap_or_default();
    want(pn.to_lowercase().contains("player"), || {
        format!("Name of the player should be the player; it is \"{pn}\"")
    })
}

/// Two placed boulders; Every copy of picked from the list counts them.
pub fn every_copy() -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    for ahead in [6.0, 9.0] {
        let at = s.spot(ahead);
        s.add(Owner::Placed, cube(), at, 0.0);
    }
    let rocks =
        s.h.app
            .link_targets()
            .objects
            .into_iter()
            .find(|t| t.key == "builtin:boulder")
            .ok_or("the pick list has no boulder")?;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let every = pointing(&mut r, Op::EveryCopyOf, &rocks);
    let count = r.add(Op::ListCount);
    r.link(every, 0, count, 0);
    r.keep((start, 0), "count", Some((count, 0)));
    put(
        &mut s,
        SCENE,
        behaviour(r, vec![field("count", PinKind::Int)])?,
    );
    play(&mut s, 0.1)?;
    is(
        &s,
        SCENE,
        "count",
        Value::Int(2),
        "Count of Every copy of the boulder, with two placed",
    )
}

/// A model picked in Every copy of or Find by name, then renamed.
fn model_renamed(op: Op) -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let name = name_of(&s, &p);
    let t = picked(&s, tf_logic::links::Kind::Object, &name)?;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let b = pointing(&mut r, op, &t);
    let found = if op == Op::EveryCopyOf {
        let c = r.add(Op::ListCount);
        r.link(b, 0, c, 0);
        c
    } else {
        let is_me = r.add(Op::IsEqual);
        let me = r.add(Op::Me);
        r.link(b, 0, is_me, 0);
        r.link(me, 0, is_me, 1);
        is_me
    };
    r.keep((start, 0), "found", Some((found, 0)));
    let kind = if op == Op::EveryCopyOf {
        PinKind::Int
    } else {
        PinKind::YesNo
    };
    put(
        &mut s,
        &p.key.clone(),
        behaviour(r, vec![field("found", kind)])?,
    );
    let id = p.play_id & !super::stage::MODEL_BIT;
    if let Some(m) = s.app().models.doc.list.get_mut(id) {
        m.name = "Crate".into();
    }
    s.app().models.generation += 1;
    s.h.frames(2);
    let follows = s.h.app.logic.behaviours[&p.key][0]
        .graph
        .nodes()
        .iter()
        .any(|n| n.kind.op == op && n.kind.name == "Crate");
    want(follows, || {
        format!(
            "{} picked from the list should follow the model renamed Crate",
            op.word().title
        )
    })?;
    play(&mut s, 0.1)?;
    let expect = if op == Op::EveryCopyOf {
        Value::Int(1)
    } else {
        Value::YesNo(true)
    };
    is(
        &s,
        &p.key,
        "found",
        expect,
        &format!("{} after the model was renamed", op.word().title),
    )
}

pub fn every_copy_renamed() -> R {
    model_renamed(Op::EveryCopyOf)
}

pub fn find_renamed() -> R {
    model_renamed(Op::FindByName)
}

/// Enemy: public int health = 10;
/// public int TakeDamage(int amount) { health -= amount; return health; }
/// When a message ping arrives: got = value.
fn enemy() -> Behaviour {
    let mut r = Rules::new();
    let m = r.named(Op::Method, "TakeDamage");
    let less = r.add(Op::Subtract);
    let down = r.named(Op::ChangeVariable, "health");
    let health = r.named(Op::GetVariable, "health");
    let ret = r.named(Op::Return, "TakeDamage");
    let ping = r.named(Op::MessageArrives, "ping");
    let got = r.named(Op::SetVariable, "got");
    let mut b = r.done("Enemy");
    b.methods = vec![MethodDef {
        public: true,
        name: "TakeDamage".into(),
        params: vec![Param {
            name: "amount".into(),
            kind: PinKind::Int,
        }],
        returns: Some(PinKind::Int),
    }];
    let mut hp = field("health", PinKind::Int);
    hp.start = Value::Int(10);
    b.fields = vec![hp, field("got", PinKind::Number)];
    b.sync_boxes();
    b.graph.node_mut(less).unwrap().kind.values[0] = Some(Value::Int(0));
    let mut link = |a, ap, c, cp| {
        b.graph
            .connect(
                tf_graph::OutPin { node: a, pin: ap },
                tf_graph::InPin { node: c, pin: cp },
            )
            .unwrap();
    };
    link(m, 0, down, 0);
    link(m, 1, less, 1);
    link(less, 0, down, 1);
    link(down, 0, ret, 0);
    link(health, 0, ret, 1);
    link(ping, 0, got, 0);
    link(ping, 1, got, 1);
    b
}

pub fn other_behaviours() -> R {
    // left = Find(prop).Get<Enemy>().TakeDamage(3);
    // Find(prop).Get<Enemy>().health = 100; after = ...health;
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let name = name_of(&s, &p);
    put(&mut s, &p.key.clone(), enemy());
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let it = find(&mut r, &name);
    let mut call = tf_logic::LogicNode::new(Op::CallOn);
    call.name = "Enemy".into();
    call.member = "TakeDamage".into();
    let call = r.0.add(call, [0.0, 0.0]);
    let mut set = tf_logic::LogicNode::new(Op::SetFieldOf);
    set.name = "Enemy".into();
    set.member = "health".into();
    let set = r.0.add(set, [0.0, 0.0]);
    let mut get = tf_logic::LogicNode::new(Op::FieldOf);
    get.name = "Enemy".into();
    get.member = "health".into();
    let get = r.0.add(get, [0.0, 0.0]);
    let mut b = r.done("Rules");
    b.fields = vec![field("left", PinKind::Int), field("after", PinKind::Int)];
    let rules = &mut s.app().logic.behaviours;
    rules.entry(SCENE.into()).or_default().push(b);
    tf_logic::link_scene(rules);
    // Pins came from the other behaviour: now link and type in values.
    let b = rules.get_mut(SCENE).unwrap().last_mut().unwrap();
    let keep_left = b.graph.add(
        {
            let mut n = tf_logic::LogicNode::new(Op::SetVariable);
            n.name = "left".into();
            n
        },
        [0.0, 0.0],
    );
    let keep_after = b.graph.add(
        {
            let mut n = tf_logic::LogicNode::new(Op::SetVariable);
            n.name = "after".into();
            n
        },
        [0.0, 0.0],
    );
    let mut link = |a, ap, c, cp| {
        b.graph
            .connect(
                tf_graph::OutPin { node: a, pin: ap },
                tf_graph::InPin { node: c, pin: cp },
            )
            .map_err(|e| format!("can't link: {e:?}"))
    };
    link(start, 0, call, 0)?;
    link(it, 0, call, 1)?;
    link(call, 0, keep_left, 0)?;
    link(call, 1, keep_left, 1)?;
    link(keep_left, 0, set, 0)?;
    link(it, 0, set, 1)?;
    link(set, 0, keep_after, 0)?;
    link(it, 0, get, 0)?;
    link(get, 0, keep_after, 1)?;
    b.graph.node_mut(call).unwrap().kind.values[2] = Some(Value::Int(3));
    b.graph.node_mut(set).unwrap().kind.values[2] = Some(Value::Int(100));
    super::logic::fixable(b)?;
    play(&mut s, 0.1)?;
    is(
        &s,
        SCENE,
        "left",
        Value::Int(7),
        "Call on Enemy.TakeDamage(3), from health 10",
    )?;
    is(
        &s,
        SCENE,
        "after",
        Value::Int(100),
        "Field of Enemy.health after Set field of it to 100",
    )?;
    is(
        &s,
        &p.key,
        "health",
        Value::Int(100),
        "the Enemy's own health field",
    )
}

pub fn send_message_to() -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let name = name_of(&s, &p);
    put(&mut s, &p.key.clone(), enemy());
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let it = find(&mut r, &name);
    let send = r.named(Op::SendMessageTo, "ping");
    r.link(start, 0, send, 0);
    r.link(it, 0, send, 1);
    r.set(send, 2, n(5.0));
    let heard = r.named(Op::MessageArrives, "ping");
    r.keep((heard, 0), "wrong", None);
    put(
        &mut s,
        SCENE,
        behaviour(r, vec![field("wrong", PinKind::Number)])?,
    );
    play(&mut s, 0.2)?;
    is(
        &s,
        &p.key,
        "got",
        n(5.0),
        "When a message ping arrives on the thing it was sent to: Value",
    )?;
    is(
        &s,
        SCENE,
        "wrong",
        n(0.0),
        "the scene's own When a message ping arrives, which it wasn't sent to",
    )
}

// ---- Physics --------------------------------------------------------------------

/// A box 3 m up, Pushed by physics, with these rules.
fn floating(r: Rules, fields: Vec<Field>) -> Result<(Stage, Prop), String> {
    let (mut s, p) = prop(8.0, 3.0, &["Pushed by physics"])?;
    put(&mut s, &p.key.clone(), behaviour(r, fields)?);
    play(&mut s, 0.0)?;
    Ok((s, p))
}

/// Gravity off for this thing when play starts; the flow after it.
fn no_gravity(r: &mut Rules) -> (B, usize) {
    let start = r.add(Op::PlayStarts);
    let g = r.add(Op::UseGravity);
    r.set(g, 2, Value::YesNo(false));
    chain(r, (start, 0), &[g])
}

pub fn velocity() -> R {
    let mut r = Rules::new();
    let at = no_gravity(&mut r);
    let set = r.add(Op::SetVelocity);
    r.set(set, 2, pos(3.0, 0.0, 0.0));
    chain(&mut r, at, &[set]);
    let every = r.add(Op::EveryStep);
    let me = r.add(Op::Me);
    let v = r.add(Op::VelocityOf);
    r.link(me, 0, v, 0);
    r.keep((every, 0), "v", Some((v, 0)));
    let key = r.named(Op::KeyPressed, "G");
    let on = r.add(Op::UseGravity);
    r.link(key, 0, on, 0);
    r.set(on, 2, Value::YesNo(true));
    let (mut s, p) = floating(r, vec![field("v", PinKind::Position)])?;
    let a = s.pose(&p)?.position;
    s.wait(0.5);
    let b = s.pose(&p)?.position;
    let v = position(&s, &p.key, "v");
    want(v.distance(Vec3::X * 3.0) < 0.1, || {
        format!("Velocity of it after Set velocity (3, 0, 0) with gravity off: {v}")
    })?;
    want(
        (b.x - a.x - 1.5).abs() < 0.15 && (b.y - a.y).abs() < 0.05,
        || {
            format!(
                "at 3 m a second with gravity off it should go 1.5 m across in half a second and not fall; it went {}",
                b - a
            )
        },
    )?;
    tap(&mut s, egui::Key::G);
    s.wait(0.5);
    let c = s.pose(&p)?.position;
    want(c.y < b.y - 0.3, || {
        format!(
            "Use gravity on again should make it fall; its height went from {:.2} to {:.2}",
            b.y, c.y
        )
    })
}

fn force(mode: &str, push: f32) -> Result<(f32, f32), String> {
    let mut r = Rules::new();
    let at = no_gravity(&mut r);
    let f = r.named(Op::AddForce, mode);
    r.set(f, 2, pos(push, 0.0, 0.0));
    chain(&mut r, at, &[f]);
    let every = r.add(Op::EveryStep);
    let me = r.add(Op::Me);
    let v = r.add(Op::VelocityOf);
    r.link(me, 0, v, 0);
    let mass = r.add(Op::MassOf);
    r.link(me, 0, mass, 0);
    let then = r.keep((every, 0), "v", Some((v, 0)));
    r.keep((then, 0), "mass", Some((mass, 0)));
    let (mut s, p) = floating(
        r,
        vec![
            field("v", PinKind::Position),
            field("mass", PinKind::Number),
        ],
    )?;
    s.wait(0.2);
    Ok((position(&s, &p.key, "v").x, number(&s, &p.key, "mass")))
}

pub fn add_force() -> R {
    let (v, _) = force("VelocityChange", 2.0)?;
    want((v - 2.0).abs() < 0.1, || {
        format!(
            "Add force VelocityChange (2, 0, 0) should make it move 2 m a second at once; it moves {v:.2}"
        )
    })?;
    let (v, mass) = force("Impulse", 2.0)?;
    want(mass > 0.0 && (v - 2.0 / mass).abs() < 0.1, || {
        format!(
            "Add force Impulse (2, 0, 0) on {mass:.2} kg should give {:.2} m a second; it moves {v:.2}",
            2.0 / mass
        )
    })
}

pub fn spin() -> R {
    let mut r = Rules::new();
    let at = no_gravity(&mut r);
    let set = r.add(Op::SetSpin);
    r.set(set, 2, pos(0.0, 2.0, 0.0));
    chain(&mut r, at, &[set]);
    let every = r.add(Op::EveryStep);
    let me = r.add(Op::Me);
    let spin = r.add(Op::SpinOf);
    r.link(me, 0, spin, 0);
    r.keep((every, 0), "spin", Some((spin, 0)));
    let (mut s, p) = floating(r, vec![field("spin", PinKind::Position)])?;
    let a = s.pose(&p)?.rotation;
    s.wait(0.5);
    let b = s.pose(&p)?.rotation;
    let spin = position(&s, &p.key, "spin");
    want(
        spin.y > 1.5 && spin.x.abs() < 0.1 && spin.z.abs() < 0.1,
        || format!("Spin of it after Set spin (0, 2, 0): {spin}"),
    )?;
    let deg = turned(a, b);
    want(deg > 30.0, || {
        format!(
            "spinning at 2 radians a second it should turn about 57 degrees in half a second; it turned {deg:.1}"
        )
    })
}

pub fn mass() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let me = r.add(Op::Me);
    let m = r.add(Op::MassOf);
    r.link(me, 0, m, 0);
    r.keep((start, 0), "mass", Some((m, 0)));
    let (s, p) = floating(r, vec![field("mass", PinKind::Number)])?;
    let weight = s
        .game()
        .world
        .settings_of(p.play_id)
        .map(|w| w.weight_kg)
        .unwrap_or(f32::NAN);
    let got = number(&s, &p.key, "mass");
    want((got - weight).abs() < 1e-3 && got > 0.0, || {
        format!(
            "Mass of it should be its Weight from the Physics settings, {weight} kg; it says {got}"
        )
    })
}

pub fn ray() -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let name = name_of(&s, &p);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let it = find(&mut r, &name);
    let from = beside(&mut r, it, [0.0, 5.0, 0.0]);
    let ray = r.add(Op::CastRay);
    r.link(from, 0, ray, 1);
    r.set(ray, 2, pos(0.0, -1.0, 0.0));
    r.set(ray, 3, n(10.0));
    let same = r.add(Op::IsEqual);
    r.link(ray, 2, same, 0);
    r.link(it, 0, same, 1);
    chain(&mut r, (start, 0), &[ray]);
    let a = r.keep((ray, 0), "hit", Some((ray, 1)));
    let b = r.keep((a, 0), "onIt", Some((same, 0)));
    let c = r.keep((b, 0), "dist", Some((ray, 5)));
    let short = r.add(Op::CastRay);
    r.link(from, 0, short, 1);
    r.set(short, 2, pos(0.0, -1.0, 0.0));
    r.set(short, 3, n(2.0));
    chain(&mut r, (c, 0), &[short]);
    r.keep((short, 0), "shortHit", Some((short, 1)));
    put(
        &mut s,
        SCENE,
        behaviour(
            r,
            vec![
                field("hit", PinKind::YesNo),
                field("onIt", PinKind::YesNo),
                field("dist", PinKind::Number),
                field("shortHit", PinKind::YesNo),
            ],
        )?,
    );
    play(&mut s, 0.1)?;
    is(
        &s,
        SCENE,
        "hit",
        Value::YesNo(true),
        "a Ray straight down onto the box",
    )?;
    is(
        &s,
        SCENE,
        "onIt",
        Value::YesNo(true),
        "the Ray's Thing is the box it hit",
    )?;
    is(
        &s,
        SCENE,
        "dist",
        n(4.0),
        "Distance from 5 m above the box's base to its top, 1 m up",
    )?;
    is(
        &s,
        SCENE,
        "shortHit",
        Value::YesNo(false),
        "a Ray 2 m long that ends above the box",
    )
}

pub fn things_near() -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    let name = name_of(&s, &p);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let it = find(&mut r, &name);
    let at = r.add(Op::PositionOf);
    r.link(it, 0, at, 0);
    let near = r.add(Op::ThingsNear);
    r.link(at, 0, near, 0);
    r.set(near, 1, n(1.5));
    let count = r.add(Op::ListCount);
    r.link(near, 0, count, 0);
    let first = r.add(Op::GetItem);
    r.link(near, 0, first, 0);
    r.set(first, 1, Value::Int(0));
    let same = r.add(Op::IsEqual);
    r.link(first, 0, same, 0);
    r.link(it, 0, same, 1);
    let high = beside(&mut r, it, [0.0, 50.0, 0.0]);
    let none = r.add(Op::ThingsNear);
    r.link(high, 0, none, 0);
    r.set(none, 1, n(1.0));
    let count2 = r.add(Op::ListCount);
    r.link(none, 0, count2, 0);
    let a = r.keep((start, 0), "count", Some((count, 0)));
    let b = r.keep((a, 0), "first", Some((same, 0)));
    r.keep((b, 0), "away", Some((count2, 0)));
    put(
        &mut s,
        SCENE,
        behaviour(
            r,
            vec![
                field("count", PinKind::Int),
                field("first", PinKind::YesNo),
                field("away", PinKind::Int),
            ],
        )?,
    );
    play(&mut s, 0.1)?;
    is(
        &s,
        SCENE,
        "count",
        Value::Int(1),
        "Count of Things near the box within 1.5 m (the player is 8 m away)",
    )?;
    is(
        &s,
        SCENE,
        "first",
        Value::YesNo(true),
        "the first of them is the box",
    )?;
    is(
        &s,
        SCENE,
        "away",
        Value::Int(0),
        "Things near a point 50 m up in the air",
    )
}

// ---- Keys and the mouse -------------------------------------------------------------

/// Every step: if `yes` is true, add 1 to `name`.
fn count_when(r: &mut Rules, every: B, yes: B, name: &str) {
    let iff = r.add(Op::If);
    r.link(every, 0, iff, 0);
    r.link(yes, 0, iff, 1);
    let up = r.named(Op::CountUp, name);
    r.link(iff, 0, up, 0);
}

fn playing(r: Rules, fields: Vec<Field>) -> Result<Stage, String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    put(&mut s, SCENE, behaviour(r, fields)?);
    play(&mut s, 0.1)?;
    Ok(s)
}

fn yes_no(s: &Stage, name: &str) -> bool {
    val(s, SCENE, name) == Some(Value::YesNo(true))
}

/// `held` (Is ... held), `downs` (went down) and `ups` (came up) for one
/// key or button, read while `key` is held and after.
fn held_down_up(held: B, down: B, up: B, r: Rules, key: egui::Key, what: &str) -> R {
    let mut r = r;
    let every = r.add(Op::EveryStep);
    r.keep((every, 0), "held", Some((held, 0)));
    count_when(&mut r, every, down, "downs");
    count_when(&mut r, every, up, "ups");
    let mut s = playing(
        r,
        vec![
            field("held", PinKind::YesNo),
            field("downs", PinKind::Int),
            field("ups", PinKind::Int),
        ],
    )?;
    want(!yes_no(&s, "held"), || {
        format!("{what} was held before anything was pressed")
    })?;
    s.h.events(vec![key_event(key, true)]);
    s.h.frames(20);
    want(yes_no(&s, "held"), || {
        format!("{what} is held, but Is held says false")
    })?;
    is(
        &s,
        SCENE,
        "downs",
        Value::Int(1),
        &format!("steps on which {what} went down, holding it"),
    )?;
    s.h.events(vec![key_event(key, false)]);
    s.h.frames(10);
    want(!yes_no(&s, "held"), || {
        format!("{what} was let go, but Is held still says true")
    })?;
    is(
        &s,
        SCENE,
        "downs",
        Value::Int(1),
        &format!("steps on which {what} went down"),
    )?;
    is(
        &s,
        SCENE,
        "ups",
        Value::Int(1),
        &format!("steps on which {what} came up"),
    )
}

pub fn keys() -> R {
    let mut r = Rules::new();
    let held = r.named(Op::IsKeyHeld, "E");
    let down = r.named(Op::KeyWentDown, "E");
    let up = r.named(Op::KeyWentUp, "E");
    held_down_up(held, down, up, r, egui::Key::E, "the E key")
}

pub fn input_button() -> R {
    let mut r = Rules::new();
    let held = r.named(Op::IsInputButtonHeld, "Jump");
    let down = r.named(Op::InputButtonWentDown, "Jump");
    let up = r.named(Op::InputButtonWentUp, "Jump");
    held_down_up(held, down, up, r, egui::Key::Space, "Jump (Space)")
}

/// A point over the game's view, under the play strip.
fn over_view(s: &Stage) -> Result<egui::Pos2, String> {
    let stop = s
        .find("Stop")
        .into_iter()
        .find_map(|w| w.rect)
        .ok_or("no Stop button on the play strip to find the view by")?;
    Ok(stop.left_bottom() + egui::vec2(120.0, 160.0))
}

fn button_event(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

pub fn mouse_button() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let held = r.add(Op::IsMouseButtonHeld);
    r.set(held, 0, Value::Int(0));
    let right = r.add(Op::IsMouseButtonHeld);
    r.set(right, 0, Value::Int(1));
    let a = r.keep((every, 0), "left", Some((held, 0)));
    r.keep((a, 0), "right", Some((right, 0)));
    let mut s = playing(
        r,
        vec![
            field("left", PinKind::YesNo),
            field("right", PinKind::YesNo),
        ],
    )?;
    let at = over_view(&s)?;
    s.h.events(vec![egui::Event::PointerMoved(at)]);
    s.h.events(vec![button_event(at, true)]);
    s.h.frames(5);
    want(yes_no(&s, "left"), || {
        "the left mouse button is held over the view, but Is mouse button held 0 says false".into()
    })?;
    want(!yes_no(&s, "right"), || {
        "only the left button is held, but Is mouse button held 1 says true".into()
    })?;
    s.h.events(vec![button_event(at, false)]);
    s.h.frames(5);
    want(!yes_no(&s, "left"), || {
        "the left mouse button was let go, but Is mouse button held 0 still says true".into()
    })
}

pub fn mouse_pointer() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let pos = r.add(Op::MousePosition);
    let moved = r.add(Op::MouseMovement);
    let a = r.keep((every, 0), "pos", Some((pos, 0)));
    r.keep((a, 0), "moved", Some((moved, 0)));
    let mut s = playing(
        r,
        vec![
            field("pos", PinKind::Vector2),
            field("moved", PinKind::Vector2),
        ],
    )?;
    let at = over_view(&s)?;
    s.h.events(vec![egui::Event::PointerMoved(at)]);
    s.h.frames(3);
    let a = vector2(&s, SCENE, "pos");
    let still = vector2(&s, SCENE, "moved");
    s.h.events(vec![egui::Event::PointerMoved(
        at + egui::vec2(40.0, -30.0),
    )]);
    let b = vector2(&s, SCENE, "pos");
    let m = vector2(&s, SCENE, "moved");
    let ppp = 1.0; // the harness draws at one pixel a point
    want(
        (b[0] - a[0] - 40.0 * ppp).abs() < 1.0 && (b[1] - a[1] - 30.0 * ppp).abs() < 1.0,
        || {
            format!(
                "moving the pointer 40 right and 30 up should move Mouse position as much, up positive; it went from {a:?} to {b:?}"
            )
        },
    )?;
    want(a[0] > 0.0 && a[1] > 0.0, || {
        format!(
            "Mouse position is in pixels from the view's bottom left; over the view it is {a:?}"
        )
    })?;
    want(still == [0.0, 0.0], || {
        format!("Mouse movement while the mouse is still: {still:?}")
    })?;
    want(
        (m[0] - 40.0 * ppp).abs() < 1.0 && (m[1] - 30.0 * ppp).abs() < 1.0,
        || format!("Mouse movement after moving 40 right and 30 up, up positive: {m:?}"),
    )
}

pub fn mouse_wheel() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let wheel = r.add(Op::MouseWheel);
    let add = r.named(Op::ChangeVariable, "turned");
    r.link(every, 0, add, 0);
    r.link(wheel, 0, add, 1);
    let mut s = playing(r, vec![field("turned", PinKind::Number)])?;
    let at = over_view(&s)?;
    s.h.events(vec![egui::Event::PointerMoved(at)]);
    s.h.frames(5);
    let before = number(&s, SCENE, "turned");
    s.h.events(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 50.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    }]);
    s.wait(0.5);
    let after = number(&s, SCENE, "turned");
    want(before == 0.0, || {
        format!("Mouse wheel turned {before} notches before the wheel moved")
    })?;
    want(after > 0.5 && after < 1.5, || {
        format!(
            "one notch of the wheel away from you should add up to about 1; Mouse wheel gave {after:.2}"
        )
    })
}

pub fn axis() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let eased = r.named(Op::Axis, "Horizontal");
    let raw = r.named(Op::AxisRaw, "Horizontal");
    let a = r.keep((every, 0), "eased", Some((eased, 0)));
    r.keep((a, 0), "raw", Some((raw, 0)));
    let mut s = playing(
        r,
        vec![
            field("eased", PinKind::Number),
            field("raw", PinKind::Number),
        ],
    )?;
    s.h.events(vec![key_event(egui::Key::D, true)]);
    s.h.frames(3);
    let raw = number(&s, SCENE, "raw");
    let early = number(&s, SCENE, "eased");
    want((raw - 1.0).abs() < 1e-3, || {
        format!("Axis (raw) Horizontal with D held should be 1 at once; it is {raw}")
    })?;
    want(early > 0.0 && early < 0.5, || {
        format!(
            "Axis Horizontal should ease in over a third of a second; just after D went down it is {early:.2}"
        )
    })?;
    s.wait(0.5);
    let later = number(&s, SCENE, "eased");
    s.h.events(vec![key_event(egui::Key::D, false)]);
    want((later - 1.0).abs() < 1e-3, || {
        format!("Axis Horizontal after half a second of D: {later:.2}")
    })
}

pub fn move_input() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let mv = r.add(Op::MoveInput);
    r.keep((every, 0), "move", Some((mv, 0)));
    let mut s = playing(r, vec![field("move", PinKind::Vector2)])?;
    s.h.events(vec![
        key_event(egui::Key::W, true),
        key_event(egui::Key::D, true),
    ]);
    s.h.frames(3);
    let v = vector2(&s, SCENE, "move");
    s.h.events(vec![
        key_event(egui::Key::W, false),
        key_event(egui::Key::D, false),
    ]);
    let d = std::f32::consts::FRAC_1_SQRT_2;
    want((v[0] - d).abs() < 0.01 && (v[1] - d).abs() < 0.01, || {
        format!(
            "Move input with W and D held should be right and forward, no longer than 1 ({d:.3}, {d:.3}); it is {v:?}"
        )
    })
}

// ---- Phones ---------------------------------------------------------------------------

/// Play these scene rules, open Phones from the play strip and add a
/// pretend phone, as a person tries a phone game without a phone.
pub fn with_phone(r: Rules, fields: Vec<Field>) -> Result<Stage, String> {
    let mut s = playing(r, fields)?;
    s.click("Phones")?;
    s.click("Add a pretend phone")?;
    s.wait(0.1);
    Ok(s)
}

pub fn phone_joins() -> R {
    let mut r = Rules::new();
    let joins = r.add(Op::PhoneJoins);
    r.keep((joins, 0), "joined", Some((joins, 1)));
    let leaves = r.add(Op::PhoneLeaves);
    r.keep((leaves, 0), "left", Some((leaves, 1)));
    let every = r.add(Op::EveryStep);
    let count = r.add(Op::PhonesJoined);
    let one = r.add(Op::PhoneJoined);
    r.set(one, 0, n(1.0));
    let two = r.add(Op::PhoneJoined);
    r.set(two, 0, n(2.0));
    let a = r.keep((every, 0), "count", Some((count, 0)));
    let b = r.keep((a, 0), "one", Some((one, 0)));
    r.keep((b, 0), "two", Some((two, 0)));
    let mut s = with_phone(
        r,
        vec![
            field("joined", PinKind::Number),
            field("left", PinKind::Number),
            field("count", PinKind::Number),
            field("one", PinKind::YesNo),
            field("two", PinKind::YesNo),
        ],
    )?;
    is(
        &s,
        SCENE,
        "joined",
        n(1.0),
        "When a phone joins, adding a pretend phone: its Phone",
    )?;
    is(
        &s,
        SCENE,
        "count",
        n(1.0),
        "Phones joined with one pretend phone",
    )?;
    is(
        &s,
        SCENE,
        "one",
        Value::YesNo(true),
        "Is a phone joined, phone 1",
    )?;
    is(
        &s,
        SCENE,
        "two",
        Value::YesNo(false),
        "Is a phone joined, phone 2",
    )?;
    // The Phones tab fits its column: it once grew the column a little
    // every frame, which squeezed the canvas beside it.
    let wide = s.h.app.layout_state.drawn.right;
    s.wait(1.0);
    let now = s.h.app.layout_state.drawn.right;
    if now > wide + 1.0 {
        return Err(format!(
            "the Phones tab widened its column from {wide} to {now} in a second"
        ));
    }
    s.click("Remove")?;
    s.wait(0.1);
    is(
        &s,
        SCENE,
        "left",
        n(1.0),
        "When a phone leaves, removing the pretend phone: its Phone",
    )?;
    is(&s, SCENE, "count", n(0.0), "Phones joined after it left")
}

pub fn phone_swing() -> R {
    let mut r = Rules::new();
    let swung = r.add(Op::PhoneSwung);
    let up = r.named(Op::CountUp, "swings");
    r.link(swung, 0, up, 0);
    r.keep((up, 0), "strength", Some((swung, 2)));
    let every = r.add(Op::EveryStep);
    let speed = r.add(Op::PhoneSwingSpeed);
    let swinging = r.add(Op::If);
    r.link(every, 0, swinging, 0);
    r.link(speed, 1, swinging, 1);
    r.keep((swinging, 0), "swinging", None);
    let mut s = with_phone(
        r,
        vec![
            field("swings", PinKind::Int),
            field("strength", PinKind::Number),
            field("swinging", PinKind::Number),
        ],
    )?;
    s.click("Swing")?;
    s.wait(0.6);
    is(
        &s,
        SCENE,
        "swings",
        Value::Int(1),
        "When a phone is swung, after one Swing of the pretend phone",
    )?;
    let st = number(&s, SCENE, "strength");
    want(st > 0.3 && st <= 1.0, || {
        format!("a hard flick's Strength, 0 to 1: {st}")
    })?;
    is(
        &s,
        SCENE,
        "swinging",
        n(1.0),
        "Phone swing speed's Swinging during the Swing",
    )
}

pub fn phone_shake() -> R {
    let mut r = Rules::new();
    let shaken = r.add(Op::PhoneShaken);
    let up = r.named(Op::CountUp, "shakes");
    r.link(shaken, 0, up, 0);
    let mut s = with_phone(r, vec![field("shakes", PinKind::Int)])?;
    s.wait(0.3);
    is(
        &s,
        SCENE,
        "shakes",
        Value::Int(0),
        "When a phone is shaken, before any shake",
    )?;
    s.click("Shake")?;
    s.wait(1.5);
    is(
        &s,
        SCENE,
        "shakes",
        Value::Int(1),
        "When a phone is shaken, after one Shake of the pretend phone",
    )
}

pub fn phone_throw() -> R {
    let mut r = Rules::new();
    let throws = r.add(Op::PhoneThrows);
    let up = r.named(Op::CountUp, "throws");
    r.link(throws, 0, up, 0);
    r.keep((up, 0), "power", Some((throws, 2)));
    let mut s = with_phone(
        r,
        vec![
            field("throws", PinKind::Int),
            field("power", PinKind::Number),
        ],
    )?;
    s.click("Throw")?;
    s.wait(1.5);
    is(
        &s,
        SCENE,
        "throws",
        Value::Int(1),
        "When a phone throws, after one Throw of the pretend phone",
    )?;
    let power = number(&s, SCENE, "power");
    want(power > 0.0 && power <= 1.0, || {
        format!("the throw's Power, 0 to 1: {power}")
    })
}

pub fn phone_button() -> R {
    let mut r = Rules::new();
    let pressed = r.named(Op::PhoneButtonPressed, "A");
    let a = r.named(Op::CountUp, "downs");
    r.link(pressed, 0, a, 0);
    let released = r.named(Op::PhoneButtonReleased, "A");
    let b = r.named(Op::CountUp, "ups");
    r.link(released, 0, b, 0);
    let every = r.add(Op::EveryStep);
    let held = r.named(Op::PhoneButtonHeld, "A");
    r.keep((every, 0), "held", Some((held, 0)));
    let mut s = with_phone(
        r,
        vec![
            field("downs", PinKind::Int),
            field("ups", PinKind::Int),
            field("held", PinKind::YesNo),
        ],
    )?;
    s.click("Hold A")?;
    s.wait(0.2);
    is(
        &s,
        SCENE,
        "downs",
        Value::Int(1),
        "When a phone button A is pressed, after Hold A",
    )?;
    is(
        &s,
        SCENE,
        "held",
        Value::YesNo(true),
        "Phone button held A, while held",
    )?;
    s.click("Hold A")?;
    s.wait(0.2);
    is(
        &s,
        SCENE,
        "ups",
        Value::Int(1),
        "When a phone button A is let go, after letting it go",
    )?;
    is(
        &s,
        SCENE,
        "held",
        Value::YesNo(false),
        "Phone button held A, after letting it go",
    )
}

pub fn buzz_phone() -> R {
    let mut r = Rules::new();
    let joins = r.add(Op::PhoneJoins);
    let buzz = r.add(Op::BuzzPhone);
    r.link(joins, 0, buzz, 0);
    r.link(joins, 1, buzz, 1);
    r.set(buzz, 2, n(1.0));
    r.set(buzz, 3, n(1.5));
    let s = with_phone(r, vec![])?;
    let left =
        s.h.app
            .play
            .phones
            .hub
            .lock()
            .map(|p| p.buzz_left(0))
            .unwrap_or(0.0);
    want(left > 0.5, || {
        format!(
            "Buzz phone for 1.5 s when it joins: the pretend phone has {left:.2} s of buzz left"
        )
    })
}

/// Set a pretend phone slider, as dragging it does. Its words on screen
/// are its hover note, which starts with `starts`.
fn slide(s: &mut Stage, starts: &str, degrees: f64) -> R {
    let label =
        s.h.seen()
            .iter()
            .find(|w| w.number.is_some() && w.widget.label.starts_with(starts))
            .map(|w| w.widget.label.clone())
            .ok_or_else(|| format!("there is no pretend phone slider \"{starts}...\" on screen"))?;
    s.set(&label, degrees)?;
    s.wait(0.1);
    Ok(())
}

pub fn phone_turn() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let turn = r.add(Op::PhoneTurn);
    let pointer = r.add(Op::PhonePointer);
    let a = r.keep((every, 0), "turn", Some((turn, 0)));
    let b = r.keep((a, 0), "degrees", Some((turn, 1)));
    r.keep((b, 0), "x", Some((pointer, 0)));
    let key = r.named(Op::KeyPressed, "R");
    let centre = r.add(Op::RecentrePhone);
    r.link(key, 0, centre, 0);
    let mut s = with_phone(
        r,
        vec![
            field("turn", PinKind::Number),
            field("degrees", PinKind::Number),
            field("x", PinKind::Number),
        ],
    )?;
    slide(&mut s, "Turns the pretend phone right", 20.0)?;
    let deg = number(&s, SCENE, "degrees");
    let turn = number(&s, SCENE, "turn");
    let x = number(&s, SCENE, "x");
    want((deg - 20.0).abs() < 1.5, || {
        format!("Phone turn's Degrees with the phone turned 20 right: {deg:.1}")
    })?;
    want((turn - 20.0 / 90.0).abs() < 0.03, || {
        format!("Phone turn, -1 to 1 for 90 degrees, turned 20 right: {turn:.2}")
    })?;
    want(x > 0.55, || {
        format!("Phone pointer X turned right should be right of the middle, 0.5: {x:.2}")
    })?;
    tap(&mut s, egui::Key::R);
    s.wait(0.1);
    let deg = number(&s, SCENE, "degrees");
    let x = number(&s, SCENE, "x");
    want(deg.abs() < 1.5 && (x - 0.5).abs() < 0.03, || {
        format!(
            "Recentre phone should make the way it is held now straight ahead: Degrees {deg:.1}, pointer X {x:.2}"
        )
    })
}

pub fn phone_tilt() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let tilt = r.add(Op::PhoneTilt);
    let twist = r.add(Op::PhoneTwist);
    let a = r.keep((every, 0), "move", Some((tilt, 0)));
    let b = r.keep((a, 0), "lean", Some((tilt, 1)));
    r.keep((b, 0), "twist", Some((twist, 0)));
    let mut s = with_phone(
        r,
        vec![
            field("move", PinKind::Position),
            field("lean", PinKind::Number),
            field("twist", PinKind::Number),
        ],
    )?;
    let still = number(&s, SCENE, "lean");
    want(still.abs() < 0.05, || {
        format!("Phone tilt held level: {still:.2}")
    })?;
    slide(&mut s, "Leans the pretend phone right", 33.0)?;
    let lean = number(&s, SCENE, "lean");
    let mv = position(&s, SCENE, "move");
    let twist = number(&s, SCENE, "twist");
    want(lean > 0.9 && lean <= 1.0, || {
        format!("Phone tilt's Left-right leaning full right, -1 to 1: {lean:.2}")
    })?;
    want(mv.x > 0.0 && mv.z.abs() < 1e-3, || {
        format!("Phone tilt's Move leaning right should go right: {mv}")
    })?;
    want(twist > 0.5, || {
        format!(
            "Phone twist, the pretend phone held upright and leaned right like a key: {twist:.2}"
        )
    })
}

pub fn phone_stick() -> R {
    // The pretend phone has no stick, so this one comes the way Drop Motion
    // sends a real phone's: phone 2 with its left stick pushed right.
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let stick = r.add(Op::PhoneStick);
    r.set(stick, 0, n(2.0));
    r.set(stick, 1, n(1.0));
    let a = r.keep((every, 0), "move", Some((stick, 0)));
    r.keep((a, 0), "lr", Some((stick, 1)));
    let mut s = playing(
        r,
        vec![
            field("move", PinKind::Position),
            field("lr", PinKind::Number),
        ],
    )?;
    s.app()
        .play
        .phones
        .hub
        .lock()
        .map_err(|_| "the phones are locked")?
        .apply(&tf_motion::FeedMessage::Pad {
            seat: 1,
            buttons: 0,
            sticks: [1.0, 0.0, 0.0, 0.0],
        });
    s.wait(0.1);
    let lr = number(&s, SCENE, "lr");
    let mv = position(&s, SCENE, "move");
    want((lr - 1.0).abs() < 1e-3, || {
        format!("Phone stick's Left-right with the stick pushed right: {lr:.2}")
    })?;
    want(
        (mv.x - 1.0 / 60.0).abs() < 1e-3 && mv.z.abs() < 1e-3,
        || {
            format!(
                "Phone stick's Move is the stick times Speed (1) for one step, 1/60 m across: {mv}"
            )
        },
    )
}

// ---- Layers -----------------------------------------------------------------

/// The stage's layers, with layers 6 and 7 named Enemy and Wall.
fn with_layers(s: &mut Stage) {
    let l = &mut s.app().logic.layers;
    l.names[6] = "Enemy".into();
    l.names[7] = "Wall".into();
}

fn layer_named(r: &mut Rules, op: Op, name: &str) -> B {
    r.named(op, name)
}

pub fn layer_names() -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    with_layers(&mut s);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let water = layer_named(&mut r, Op::LayerNamed, "Water");
    let enemy = layer_named(&mut r, Op::LayerNamed, "Enemy");
    let none = layer_named(&mut r, Op::LayerNamed, "Nothing");
    let mask = layer_named(&mut r, Op::LayerMask, "Default, Enemy");
    let a = r.keep((start, 0), "water", Some((water, 0)));
    let b = r.keep((a, 0), "enemy", Some((enemy, 0)));
    let c = r.keep((b, 0), "none", Some((none, 0)));
    r.keep((c, 0), "mask", Some((mask, 0)));
    put(
        &mut s,
        SCENE,
        behaviour(
            r,
            vec![
                field("water", PinKind::Int),
                field("enemy", PinKind::Int),
                field("none", PinKind::Int),
                field("mask", PinKind::Int),
            ],
        )?,
    );
    play(&mut s, 0.1)?;
    is(
        &s,
        SCENE,
        "water",
        Value::Int(4),
        "Layer \"Water\", one of Unity's built-in layers",
    )?;
    is(
        &s,
        SCENE,
        "enemy",
        Value::Int(6),
        "Layer \"Enemy\", named under Layers as layer 6",
    )?;
    is(
        &s,
        SCENE,
        "none",
        Value::Int(-1),
        "Layer of a name no layer has",
    )?;
    is(
        &s,
        SCENE,
        "mask",
        Value::Int(1 | 1 << 6),
        "Layer mask \"Default, Enemy\" (layers 0 and 6)",
    )
}

pub fn set_layer() -> R {
    // The box moves to Enemy; a Ray that looks at Wall only goes through it.
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    with_layers(&mut s);
    let name = name_of(&s, &p);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let it = find(&mut r, &name);
    let set = r.add(Op::SetLayer);
    r.link(it, 0, set, 1);
    r.set(set, 2, Value::Int(6));
    r.link(start, 0, set, 0);
    let of = r.add(Op::LayerOf);
    r.link(it, 0, of, 0);
    let a = r.keep((set, 0), "layer", Some((of, 0)));
    let me = r.add(Op::ThePlayer);
    let player = r.add(Op::LayerOf);
    r.link(me, 0, player, 0);
    let b = r.keep((a, 0), "player", Some((player, 0)));
    let from = beside(&mut r, it, [0.0, 5.0, 0.0]);
    let mut flow = (b, 0);
    for (layers, keep) in [("Wall", "wallHit"), ("Enemy", "enemyHit")] {
        let ray = r.add(Op::CastRay);
        r.link(flow.0, flow.1, ray, 0);
        r.link(from, 0, ray, 1);
        r.set(ray, 2, pos(0.0, -1.0, 0.0));
        r.set(ray, 3, n(10.0));
        let mask = r.named(Op::LayerMask, layers);
        r.link(mask, 0, ray, 4);
        flow = (r.keep((ray, 0), keep, Some((ray, 1))), 0);
    }
    put(
        &mut s,
        SCENE,
        behaviour(
            r,
            vec![
                field("layer", PinKind::Int),
                field("player", PinKind::Int),
                field("wallHit", PinKind::YesNo),
                field("enemyHit", PinKind::YesNo),
            ],
        )?,
    );
    play(&mut s, 0.1)?;
    is(
        &s,
        SCENE,
        "layer",
        Value::Int(6),
        "Layer of the box after Set layer 6",
    )?;
    want(s.game().world.layer(p.play_id) == Some(6), || {
        format!(
            "Set layer 6 should put the box on layer 6 in play; it is on {:?}",
            s.game().world.layer(p.play_id)
        )
    })?;
    is(
        &s,
        SCENE,
        "player",
        Value::Int(0),
        "Layer of the player (Default)",
    )?;
    is(
        &s,
        SCENE,
        "wallHit",
        Value::YesNo(false),
        "a Ray down onto the box, now on Enemy, that looks at Wall only",
    )?;
    is(
        &s,
        SCENE,
        "enemyHit",
        Value::YesNo(true),
        "a Ray down onto the box, now on Enemy, that looks at Enemy",
    )
}

/// A ball on layer 6 dropped on a box on layer 7: where its base is after
/// 1.5 s, with Layers pass through set to `pass`, above the box's base.
fn drop_through(pass: bool) -> Result<f32, String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    with_layers(&mut s);
    let at = s.spot(10.0);
    let wall = s.add(Owner::Model, cube(), at, 0.0);
    s.physics(&wall, &[])?;
    let ball = s.add(
        Owner::Model,
        tf_model::Primitive::IcoSphere {
            radius: 0.3,
            subdivisions: 1,
        },
        at,
        3.0,
    );
    s.physics(&ball, &["Pushed by physics"])?;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let mut flow = (start, 0);
    for (p, layer) in [(&ball, 6), (&wall, 7)] {
        let it = find(&mut r, &name_of(&s, p));
        let set = r.add(Op::SetLayer);
        r.link(flow.0, flow.1, set, 0);
        r.link(it, 0, set, 1);
        r.set(set, 2, Value::Int(layer));
        flow = (set, 0);
    }
    let pass_box = r.add(Op::IgnoreLayers);
    r.link(flow.0, flow.1, pass_box, 0);
    r.set(pass_box, 1, Value::Int(6));
    r.set(pass_box, 2, Value::Int(7));
    r.set(pass_box, 3, Value::YesNo(pass));
    put(&mut s, SCENE, behaviour(r, vec![])?);
    play(&mut s, 1.5)?;
    Ok(s.pose(&ball)?.position.y - wall.start.y)
}

pub fn ignore_layers() -> R {
    let through = drop_through(true)?;
    want(through < 0.5, || {
        format!(
            "a ball on Enemy should fall through a box on Wall when they pass through; it stopped {through:.2} m up"
        )
    })?;
    let on = drop_through(false)?;
    want(on > 0.8, || {
        format!(
            "a ball on Enemy should land on a box on Wall when they don't pass through; it is {on:.2} m up"
        )
    })
}

// ---- Touching ---------------------------------------------------------------

pub fn stops_touching() -> R {
    let mut r = Rules::new();
    let t = r.add(Op::SomethingTouches);
    r.keep((t, 0), "touched", None);
    let apart = r.add(Op::SomethingStopsTouching);
    let player = r.add(Op::IsPlayer);
    r.link(apart, 1, player, 0);
    let iff = r.add(Op::If);
    r.link(apart, 0, iff, 0);
    r.link(player, 0, iff, 1);
    r.keep((iff, 0), "apart", None);
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(4.0);
    let p = s.add(Owner::Model, cube(), at, 0.0);
    s.physics(&p, &[])?;
    s.rules(&p.key, r.done("Rules"));
    s.play()?;
    s.h.hold(&["W"], 120);
    want(super::logic::ran(&s, &p.key, "touched"), || {
        "the player walked into the box, but When something touches this didn't start".into()
    })?;
    want(!super::logic::ran(&s, &p.key, "apart"), || {
        "When something stops touching this started while the player still pushed against the box"
            .into()
    })?;
    s.h.hold(&["S"], 60);
    s.wait(0.2);
    want(super::logic::ran(&s, &p.key, "apart"), || {
        "the player backed away from the box, but When something stops touching this didn't start with the player as Other".into()
    })
}

// ---- The player -------------------------------------------------------------

fn third_person(r: Rules, fields: Vec<Field>) -> Result<Stage, String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    super::play::play_as(&mut s, tf_play::PlayerKind::ThirdPerson)?;
    // These rules alone walk and animate the player, not a new scene's own.
    s.app().logic.behaviours.remove(tf_logic::PLAYER);
    put(&mut s, SCENE, behaviour(r, fields)?);
    play(&mut s, 0.1)?;
    Ok(s)
}

pub fn walk_player() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let walk = r.add(Op::WalkPlayer);
    r.link(every, 0, walk, 0);
    r.set(walk, 1, Value::Vector2([0.0, -2.0]));
    r.set(walk, 2, n(0.0));
    r.keep((walk, 0), "moved", Some((walk, 1)));
    let mut s = third_person(r, vec![field("moved", PinKind::Vector2)])?;
    s.wait(0.5);
    let from = s.game().world.player_position();
    s.wait(1.0);
    let to = s.game().world.player_position();
    let went = to - from;
    want((went.z + 2.0).abs() < 0.3 && went.x.abs() < 0.1, || {
        format!("Walk the player at (0, -2) for a second should go 2 m along -Z; it went {went}")
    })?;
    let moved = vector2(&s, SCENE, "moved");
    want((moved[1] + 2.0).abs() < 0.2 && moved[0].abs() < 0.1, || {
        format!("Moved should be how fast it really went, (0, -2); it is {moved:?}")
    })
}

pub fn jump_and_ground() -> R {
    // Wait half a second on the ground, then one step jumps at Jump speed.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let w = r.add(Op::Wait);
    r.set(w, 1, n(0.5));
    r.link(start, 0, w, 0);
    let ground = r.add(Op::IsOnGround);
    let iff = r.add(Op::If);
    r.link(w, 0, iff, 0);
    r.link(ground, 0, iff, 1);
    let speed = r.add(Op::JumpSpeed);
    let a = r.keep((iff, 0), "onGround", None);
    let b = r.keep((a, 0), "jumpSpeed", Some((speed, 0)));
    r.keep((b, 0), "jump", None);
    let every = r.add(Op::EveryStep);
    let walk = r.add(Op::WalkPlayer);
    r.link(every, 0, walk, 0);
    r.set(walk, 1, Value::Vector2([0.0, 0.0]));
    let want_jump = r.named(Op::GetVariable, "jump");
    let times = r.add(Op::Multiply);
    r.link(want_jump, 0, times, 0);
    r.link(speed, 0, times, 1);
    r.link(times, 0, walk, 2);
    let once = r.keep((walk, 0), "jump", None);
    r.set(once, 1, n(0.0));
    let air = r.add(Op::IsOnGround);
    let not = r.add(Op::Not);
    r.link(air, 0, not, 0);
    count_when(&mut r, every, not, "inAir");
    let mut s = third_person(
        r,
        vec![
            field("onGround", PinKind::Number),
            field("jumpSpeed", PinKind::Number),
            field("jump", PinKind::Number),
            field("inAir", PinKind::Int),
        ],
    )?;
    // Play has run 0.1 s; the jump comes at 0.5 s.
    s.wait(0.3);
    let before = s.game().world.player_position().y;
    let mut top = before;
    for _ in 0..90 {
        s.wait(1.0 / 60.0);
        top = top.max(s.game().world.player_position().y);
    }
    s.wait(1.0);
    is(
        &s,
        SCENE,
        "onGround",
        n(1.0),
        "Is on the ground, half a second after play starts",
    )?;
    let speed = number(&s, SCENE, "jumpSpeed");
    want(speed > 1.0, || {
        format!("Jump speed should be the up speed of a jump; it is {speed}")
    })?;
    let height = speed * speed / (2.0 * 9.81);
    let rose = top - before;
    want((rose - height).abs() < 0.25, || {
        format!(
            "a jump at Jump speed {speed:.2} m/s should rise about {height:.2} m; it rose {rose:.2} m"
        )
    })?;
    let air = number(&s, SCENE, "inAir");
    want(air > 10.0, || {
        format!("Is on the ground should be false while jumping; it was false for {air} steps")
    })?;
    want(s.game().world.on_ground(), || {
        "the player should be on the ground again a second after the jump".into()
    })
}

pub fn facing() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let set = r.add(Op::SetPlayerFacing);
    r.set(set, 1, n(90.0));
    r.link(start, 0, set, 0);
    let face = r.add(Op::PlayerFacing);
    r.keep((set, 0), "facing", Some((face, 0)));
    let s = third_person(r, vec![field("facing", PinKind::Number)])?;
    is(
        &s,
        SCENE,
        "facing",
        n(90.0),
        "Facing of the player after Set facing 90",
    )?;
    let body = s.game().world.player_facing().map(f32::to_degrees);
    want(body.is_some_and(|d| (d - 90.0).abs() < 0.5), || {
        format!("Set facing 90 should turn the body to 90 degrees; it faces {body:?}")
    })
}

pub fn animations() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let first = r.add(Op::PlayingAnimation);
    let idle = lit(&mut r, Value::Text("Idle".into()));
    let same = r.add(Op::IsEqual);
    r.link(first, 0, same, 0);
    r.link(idle, 0, same, 1);
    let iff = r.add(Op::If);
    r.link(start, 0, iff, 0);
    r.link(same, 0, iff, 1);
    let kept = r.keep((iff, 0), "idleFirst", None);
    let play_it = r.add(Op::PlayAnimation);
    r.set(play_it, 1, Value::Text("Run".into()));
    r.set(play_it, 2, n(0.2));
    let speed = r.add(Op::SetAnimationSpeed);
    r.set(speed, 1, n(2.0));
    chain(&mut r, (kept, 0), &[play_it, speed]);
    let now = r.add(Op::PlayingAnimation);
    let run = lit(&mut r, Value::Text("Run".into()));
    let same2 = r.add(Op::IsEqual);
    r.link(now, 0, same2, 0);
    r.link(run, 0, same2, 1);
    let iff2 = r.add(Op::If);
    r.link(speed, 0, iff2, 0);
    r.link(same2, 0, iff2, 1);
    let k2 = r.keep((iff2, 0), "running", None);
    let walk = r.add(Op::StrideOf);
    r.set(walk, 0, Value::Text("Walk".into()));
    let runs = r.add(Op::StrideOf);
    r.set(runs, 0, Value::Text("Run".into()));
    let k3 = r.keep((k2, 0), "walkStride", Some((walk, 0)));
    r.keep((k3, 0), "runStride", Some((runs, 0)));
    let s = third_person(
        r,
        vec![
            field("idleFirst", PinKind::Number),
            field("running", PinKind::Number),
            field("walkStride", PinKind::Number),
            field("runStride", PinKind::Number),
        ],
    )?;
    is(
        &s,
        SCENE,
        "idleFirst",
        n(1.0),
        "Playing animation is Idle before one is played",
    )?;
    is(
        &s,
        SCENE,
        "running",
        n(1.0),
        "Playing animation after Play animation Run",
    )?;
    let a = s.game().animation().cloned();
    want(
        a.as_ref().is_some_and(|a| {
            a.name == "Run" && (a.fade - 0.2).abs() < 1e-4 && (a.speed - 2.0).abs() < 1e-4
        }),
        || format!("the character should fade into Run over 0.2 s at speed 2; play has {a:?}"),
    )?;
    let (walk, run) = (
        number(&s, SCENE, "walkStride"),
        number(&s, SCENE, "runStride"),
    );
    want(walk > 0.0 && run > walk, || {
        format!(
            "Stride of Walk and Run should be how fast the feet go, Run faster; they are {walk} and {run}"
        )
    })
}

/// The Animation clips group: Fade into clip, Set clip speed, Is clip
/// playing, When a clip ends, Play clip and Stop clip, on the Third-person
/// character's own "Wave".
pub fn clips() -> R {
    let mut ch = tf_anim::samples::Sample::Person.build();
    let markers =
        tf_anim::rig::fit_markers(&ch.mesh, tf_anim::BodyType::TwoLegs, Default::default());
    ch.rig(&markers, tf_anim::weights::WeightOptions::default());
    let loco = tf_anim::locomotion::Locomotion::for_character(&ch).ok_or("no locomotion")?;
    let mut wave = loco.clip(tf_anim::locomotion::Gait::Jump).clone();
    wave.name = "Wave".into();
    wave.looping = false;
    let length = wave.length;
    ch.clips.push(wave);
    let mut r = Rules::new();
    // When play starts: fade into Wave at twice its speed.
    let start = r.add(Op::PlayStarts);
    let fade = r.named(Op::CrossfadeClip, "Wave");
    r.set(fade, 1, n(0.1));
    let speed = r.add(Op::SetClipSpeed);
    r.set(speed, 1, n(2.0));
    chain(&mut r, (start, 0), &[fade, speed]);
    // Every step: on = Is clip playing Wave, counting the steps it was.
    let every = r.add(Op::EveryStep);
    let on = r.named(Op::IsClipPlaying, "Wave");
    let kept = r.keep((every, 0), "on", Some((on, 0)));
    let on2 = r.named(Op::IsClipPlaying, "Wave");
    count_when(&mut r, kept, on2, "steps");
    // When Wave ends: last = its name, then play it again and stop it.
    let ends = r.named(Op::ClipEnds, "Wave");
    let last = r.keep((ends, 0), "last", Some((ends, 1)));
    let again = r.named(Op::PlayClip, "Wave");
    let stop = r.add(Op::StopClip);
    let up = r.named(Op::CountUp, "ended");
    chain(&mut r, (last, 0), &[again, stop, up]);
    let mut s = Stage::new();
    s.start_player(1.7);
    s.app().chars.doc.character = Some(std::sync::Arc::new(ch));
    super::play::play_as(&mut s, tf_play::PlayerKind::ThirdPerson)?;
    s.app().logic.behaviours.remove(tf_logic::PLAYER);
    put(
        &mut s,
        SCENE,
        behaviour(
            r,
            vec![
                field("on", PinKind::YesNo),
                field("steps", PinKind::Number),
                field("last", PinKind::Text),
                field("ended", PinKind::Number),
            ],
        )?,
    );
    // At twice its speed the clip ends in half its length.
    play(&mut s, length * 0.75)?;
    want(number(&s, SCENE, "steps") > 0.0, || {
        "Is clip playing should be true while Wave plays".into()
    })?;
    is(
        &s,
        SCENE,
        "ended",
        n(1.0),
        "When a clip ends, once, by 3/4 of Wave's length at speed 2",
    )?;
    is(
        &s,
        SCENE,
        "last",
        Value::Text("Wave".into()),
        "When a clip ends's Clip",
    )?;
    s.wait(0.1);
    is(
        &s,
        SCENE,
        "on",
        Value::YesNo(false),
        "Is clip playing after Play clip then Stop clip",
    )?;
    is(
        &s,
        SCENE,
        "ended",
        n(1.0),
        "a stopped clip doesn't end again",
    )
}

/// Play effect and Stop effects, on a thing's rules.
pub fn effects() -> R {
    let (mut s, p) = prop(8.0, 0.0, &[])?;
    s.app().fx.effect = tf_fx::Preset::Sparks.effect();
    let name = s.app().fx.effect.name.clone();
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let play_it = r.named(Op::PlayEffect, &name);
    let me = r.add(Op::Me);
    r.link(me, 0, play_it, 1);
    r.set(play_it, 2, pos(0.0, 1.0, 0.0));
    let wait = r.add(Op::Wait);
    r.set(wait, 1, n(0.5));
    let stop = r.add(Op::StopEffects);
    let me2 = r.add(Op::Me);
    r.link(me2, 0, stop, 1);
    chain(&mut r, (start, 0), &[play_it, wait, stop]);
    put(&mut s, &p.key.clone(), behaviour(r, vec![])?);
    play(&mut s, 0.3)?;
    let fx = s.h.app.playing_effects();
    let at = s.pose(&p)?.position + Vec3::Y;
    want(
        fx.len() == 1 && fx[0].0.distance(at) < 0.2 && fx[0].1 > 0,
        || {
            format!(
                "Play effect should start the scene's sparks 1 m above the thing, {at}, with sparks flying: {fx:?}"
            )
        },
    )?;
    s.wait(4.0);
    let fx = s.h.app.playing_effects();
    want(fx.is_empty(), || {
        format!("Stop effects should end the repeating sparks once those out have faded: {fx:?}")
    })
}

/// Set colour on a Model-mode model and on a placed Library object, and on
/// a copy of the model.
pub fn colour() -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    let model = s.add(Owner::Model, cube(), s.spot(8.0), 0.0);
    let placed = s.add(Owner::Placed, cube(), s.spot(12.0), 0.0);
    // The placed object's own rules colour it red, with an empty Thing.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let set = r.add(Op::SetColour);
    r.set(set, 2, Value::Color([1.0, 0.2, 0.2, 1.0]));
    chain(&mut r, (start, 0), &[set]);
    put(&mut s, &placed.key.clone(), behaviour(r, vec![])?);
    // The scene's rules colour the model red, copy it and colour the copy blue.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let found = find(&mut r, &name_of(&s, &model));
    let red = r.add(Op::SetColour);
    r.link(found, 0, red, 1);
    r.set(red, 2, Value::Color([1.0, 0.2, 0.2, 1.0]));
    let copy = r.add(Op::MakeCopy);
    r.link(found, 0, copy, 1);
    let set = r.add(Op::SetColour);
    r.link(copy, 1, set, 1);
    r.set(set, 2, Value::Color([0.0, 0.0, 1.0, 1.0]));
    chain(&mut r, (start, 0), &[red, copy, set]);
    put(&mut s, SCENE, behaviour(r, vec![])?);
    play(&mut s, 0.2)?;
    let red = [1.0, 0.2, 0.2];
    let id = model.play_id & !super::stage::MODEL_BIT;
    let got = s.h.app.models.play_tints.get(&id).copied();
    want(got == Some(red), || {
        format!("the model should be drawn tinted {red:?}; it is drawn with {got:?}")
    })?;
    let got = s.h.app.scatter.play_tints.get(&placed.play_id).copied();
    want(got == Some(red), || {
        format!("the placed object should be drawn tinted {red:?}; it is drawn with {got:?}")
    })?;
    let copies = &s.h.app.models.play_copies;
    want(
        copies.len() == 1 && copies[0].2 == Some([0.0, 0.0, 1.0]),
        || {
            format!(
                "the model's copy should be drawn blue: {:?}",
                copies.iter().map(|c| c.2).collect::<Vec<_>>()
            )
        },
    )?;
    s.click("Stop")?;
    want(s.h.app.models.play_tints.is_empty(), || {
        "Stop should give the model its own colours back".into()
    })
}

/// Set sun colour and Set sun brightness change the sunlight the 3D view
/// is drawn with.
pub fn sunlight() -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    let before = s.h.app.frame_settings(1.0).weather.light_color;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let colour = r.add(Op::SetSunColour);
    r.set(colour, 1, Value::Color([0.0, 0.0, 1.0, 1.0]));
    let bright = r.add(Op::SetSunBrightness);
    r.set(bright, 1, n(0.5));
    chain(&mut r, (start, 0), &[colour, bright]);
    put(&mut s, SCENE, behaviour(r, vec![])?);
    play(&mut s, 0.1)?;
    let light = s.h.app.frame_settings(1.0).weather.light_color;
    let strength = before[..3].iter().copied().fold(0.0f32, f32::max);
    want(
        light[0].abs() < 1e-4 && light[1].abs() < 1e-4 && (light[2] - strength * 0.5).abs() < 1e-3,
        || {
            format!(
                "blue sunlight at half brightness from {before:?} should be (0, 0, {}); the view has {light:?}",
                strength * 0.5
            )
        },
    )?;
    s.click("Stop")?;
    let after = s.h.app.frame_settings(1.0).weather.light_color;
    want(after == before, || {
        format!("Stop should give the weather's sunlight back, {before:?}; the view has {after:?}")
    })
}
