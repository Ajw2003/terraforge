//! Promises of every Logic box. A box's promise is its help line, the words
//! people read in Logic mode's box list. Each check builds a small game with
//! that box, presses Play and watches what the game does.

use super::stage::{Owner, Prop, R, Rules, Stage, cube, want};
use super::{Keep, Promise, things, values};
use tf_logic::{Behaviour, Field, Op, PinKind, SCENE, ThingRef, Value};

pub fn promises() -> Vec<Promise> {
    let mut out: Vec<Promise> = Op::ALL
        .into_iter()
        .map(|op| {
            let w = op.word();
            Promise {
                place: "Logic > box list",
                control: w.title,
                on: "",
                says: w.help,
                keep: Keep::Check(Box::new(move || check(op))),
            }
        })
        .collect();
    let w = Op::SomethingTouches.word();
    out.push(Promise {
        place: "Logic > box list",
        control: w.title,
        on: "the player",
        says: w.help,
        keep: Keep::Check(Box::new(player_touches)),
    });
    // Boxes that point at a screen, a button or an object are set by
    // picking it from a list, and keep working when it is renamed.
    for (op, f) in [
        (Op::ShowScreen, things::show_screen_renamed as fn() -> R),
        (Op::HideScreen, things::hide_screen_renamed),
        (Op::ButtonPressed, things::button_renamed),
        (Op::EveryCopyOf, things::every_copy_renamed),
        (Op::FindByName, things::find_renamed),
    ] {
        out.push(Promise {
            place: "Logic > box settings > pick from the list",
            control: op.word().title,
            on: "a renamed pick",
            says: "Renaming the screen, button or object never breaks the box.",
            keep: Keep::Check(Box::new(f)),
        });
    }
    out
}

/// Every box has its check here. A new box stops this from building until
/// its check is added.
fn check(op: Op) -> R {
    use things as t;
    use values as v;
    match op {
        // ---- Events ----
        Op::PlayStarts => play_starts(),
        Op::EveryStep => every_step(),
        Op::KeyPressed => key(true),
        Op::KeyReleased => key(false),
        Op::SomethingEnters | Op::SomethingLeaves => zone(),
        Op::SomethingTouches => touches(),
        Op::TimerEnds | Op::StartTimer => timer(),
        Op::MessageArrives | Op::SendMessage => message(),
        Op::ButtonPressed => t::button_pressed(),
        // ---- Actions ----
        Op::MoveBy => move_by(),
        Op::SetPosition | Op::MakePosition => set_position(),
        Op::Push => push(),
        Op::ShowText | Op::Text => show_text(),
        Op::ShowScreen | Op::HideScreen => t::show_and_hide_screen(),
        Op::StopPlay => stop_play(),
        Op::Destroy => t::destroy(),
        Op::Hide | Op::Show => t::hide_and_show(),
        Op::PlaySound => t::play_sound(),
        Op::DebugLog => v::debug_log(),
        // ---- Flow ----
        Op::If | Op::YesNo => if_box(),
        Op::Switch => v::switch(),
        Op::Repeat => repeat(),
        Op::While => v::while_box(),
        Op::ForEach => v::for_each(),
        Op::Break => v::break_box(),
        Op::Continue => v::continue_box(),
        Op::Wait => wait(),
        // ---- Values and maths ----
        Op::Number => number(),
        Op::Int | Op::Double | Op::Char => v::literals(),
        Op::Me | Op::PositionOf => me(),
        Op::ThePlayer | Op::IsPlayer | Op::Distance => the_player(),
        Op::Nobody => v::nobody(),
        Op::PositionParts => v::position_parts(),
        Op::MakeVector2 | Op::Vector2Parts => v::vector2(),
        Op::MakeColor | Op::ColorParts => v::color(),
        Op::Add => sum(Op::Add, 7.0, 2.0, 9.0).and_then(|_| v::add_any_type()),
        Op::Subtract => sum(Op::Subtract, 7.0, 2.0, 5.0),
        Op::Multiply => sum(Op::Multiply, 7.0, 2.0, 14.0),
        Op::Divide => v::divide(),
        Op::Remainder => v::remainder(),
        Op::Negate => v::negate(),
        Op::Scale => v::scale(),
        Op::VectorLength => v::vector_length(),
        Op::Normalize => v::normalize(),
        Op::Dot => v::dot(),
        Op::Cross => v::cross(),
        Op::Abs => v::abs(),
        Op::Min | Op::Max => v::min_max(),
        Op::Clamp => v::clamp(),
        Op::Round | Op::RoundToInt => v::round(),
        Op::Floor | Op::FloorToInt => v::floor(),
        Op::Ceil => v::ceil(),
        Op::Sqrt => v::sqrt(),
        Op::Pow => v::pow(),
        Op::Sin | Op::Cos | Op::Pi => v::trig(),
        Op::Lerp => v::lerp(),
        Op::MoveTowards => v::move_towards(),
        Op::IsMore => yes_no(
            Op::IsMore,
            &[(3.0, 2.0, true), (2.0, 3.0, false), (2.0, 2.0, false)],
        ),
        Op::IsLess => yes_no(
            Op::IsLess,
            &[(2.0, 3.0, true), (3.0, 2.0, false), (2.0, 2.0, false)],
        ),
        Op::IsEqual => yes_no(Op::IsEqual, &[(2.0, 2.0, true), (2.0, 3.0, false)])
            .and_then(|_| v::same_for_any_type()),
        Op::IsNotEqual => yes_no(Op::IsNotEqual, &[(2.0, 2.0, false), (2.0, 3.0, true)]),
        Op::AtLeast => yes_no(
            Op::AtLeast,
            &[(3.0, 2.0, true), (2.0, 2.0, true), (2.0, 3.0, false)],
        ),
        Op::AtMost => yes_no(
            Op::AtMost,
            &[(2.0, 3.0, true), (2.0, 2.0, true), (3.0, 2.0, false)],
        ),
        Op::Not => not(),
        Op::And => both(Op::And, [false, false, false, true]),
        Op::Or => both(Op::Or, [false, true, true, true]),
        Op::PickOne => v::pick_one(),
        Op::Random => random(),
        Op::SecondsPlayed => seconds_played(),
        // ---- Text and turning one type into another ----
        Op::Join => v::join(),
        Op::TextWithValues => v::text_with_values(),
        Op::TextLength | Op::ToUpper | Op::ToLower | Op::TextContains | Op::Replace => {
            v::text_methods()
        }
        Op::Substring => v::substring(),
        Op::ToInt | Op::ToFloat | Op::ToDouble | Op::ToText => v::convert(),
        Op::ReadInt | Op::ReadFloat => v::read_from_text(),
        // ---- Variables ----
        Op::GetVariable | Op::SetVariable | Op::ChangeVariable => variables(),
        Op::LocalVariable => v::local_variable(),
        Op::TakeFromVariable | Op::CountUp | Op::CountDown => v::count(),
        // ---- Lists and arrays ----
        Op::NewList | Op::ListAdd | Op::ListCount | Op::GetItem => v::list_add(),
        Op::ListInsert => v::list_insert(),
        Op::ListRemove | Op::ListRemoveAt | Op::ListClear => v::list_remove(),
        Op::ListContains | Op::ListIndexOf => v::list_find(),
        Op::SetItem => v::set_item(),
        Op::ListSort | Op::ListReverse => v::sort_and_reverse(),
        Op::NewArray | Op::ArrayLength => v::array(),
        // ---- Your own methods, enums and structs ----
        Op::Method | Op::Call | Op::Return => v::method(),
        Op::EnumValue => v::enum_value(),
        Op::NewStruct | Op::StructFields | Op::SetStructField => v::structs(),
        // ---- Phones ----
        Op::PhoneJoins | Op::PhoneLeaves | Op::PhoneJoined | Op::PhonesJoined => t::phone_joins(),
        Op::PhoneSwung | Op::PhoneSwingSpeed => t::phone_swing(),
        Op::PhoneShaken => t::phone_shake(),
        Op::PhoneThrows => t::phone_throw(),
        Op::PhoneButtonPressed | Op::PhoneButtonReleased | Op::PhoneButtonHeld => t::phone_button(),
        Op::BuzzPhone => t::buzz_phone(),
        Op::RecentrePhone | Op::PhoneTurn | Op::PhonePointer => t::phone_turn(),
        Op::PhoneTilt | Op::PhoneTwist => t::phone_tilt(),
        Op::PhoneStick => t::phone_stick(),
        // ---- Things while playing ----
        Op::MakeRotation | Op::RotationAngles => v::rotation_angles(),
        Op::TurnPosition | Op::CombineRotations | Op::LookRotation => v::rotation_maths(),
        Op::SetRotation | Op::RotationOf => t::set_rotation(),
        Op::Turn => t::turn(),
        Op::LookAt => t::look_at(),
        Op::Directions => t::directions(),
        Op::SetSize | Op::SizeOf => t::size(),
        Op::MakeCopy => t::make_copy(),
        Op::AttachTo | Op::Detach | Op::ParentOf => t::attach(),
        Op::NameOf | Op::FindByName => t::names(),
        Op::EveryCopyOf => t::every_copy(),
        Op::FieldOf | Op::SetFieldOf | Op::CallOn => t::other_behaviours(),
        Op::SendMessageTo => t::send_message_to(),
        // ---- Physics ----
        Op::VelocityOf | Op::SetVelocity | Op::UseGravity => t::velocity(),
        Op::AddForce => t::add_force(),
        Op::SpinOf | Op::SetSpin => t::spin(),
        Op::MassOf => t::mass(),
        Op::CastRay => t::ray(),
        Op::ThingsNear => t::things_near(),
        // ---- Keys and mouse ----
        Op::IsKeyHeld | Op::KeyWentDown | Op::KeyWentUp => t::keys(),
        Op::IsMouseButtonHeld => t::mouse_button(),
        Op::MousePosition | Op::MouseMovement => t::mouse_pointer(),
        Op::MouseWheel => t::mouse_wheel(),
        Op::Axis | Op::AxisRaw => t::axis(),
        Op::MoveInput => t::move_input(),
        Op::IsInputButtonHeld | Op::InputButtonWentDown | Op::InputButtonWentUp => {
            t::input_button()
        }
    }
}

// ---- Shared helpers ---------------------------------------------------------

/// A public field, as the Inspector's Fields section makes them.
pub fn field(name: &str, kind: PinKind) -> Field {
    let mut f = Field::new(name, kind);
    f.public = true;
    f
}

/// Rules with these fields, refused when Logic would list Things to fix
/// (Play would stop on them too).
pub fn behaviour(r: Rules, fields: Vec<Field>) -> Result<Behaviour, String> {
    let mut b = r.done("Rules");
    b.fields = fields;
    fixable(&b)?;
    Ok(b)
}

/// Fail with Logic's Things to fix, if it lists any.
pub fn fixable(b: &Behaviour) -> R {
    let issues = tf_logic::check(b);
    want(issues.is_empty(), || {
        format!(
            "Logic lists Things to fix: {}",
            issues
                .iter()
                .map(|i| i.message.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        )
    })
}

/// Play a behaviour on the scene for `seconds`; stopped rules fail.
pub fn on_scene(b: Behaviour, seconds: f32) -> Result<Stage, String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    s.rules(SCENE, b);
    s.play()?;
    s.wait(seconds);
    stopped(&s)?;
    Ok(s)
}

/// Fail when the game rules stopped play with a mistake.
pub fn stopped(s: &Stage) -> R {
    match s.game().error() {
        Some(e) => Err(format!("the game rules stopped: {}", e.line())),
        None => Ok(()),
    }
}

/// The value of a field of the scene's rules.
pub fn val(s: &Stage, name: &str) -> Option<Value> {
    s.game().field_value(SCENE, 0, name)
}

/// The same value, with floats close enough (NaN is NaN).
pub fn close(a: &Value, b: &Value) -> bool {
    let f = |x: f32, y: f32| (x.is_nan() && y.is_nan()) || x == y || (x - y).abs() < 1e-3;
    let all = |x: &[f32], y: &[f32]| x.len() == y.len() && x.iter().zip(y).all(|(x, y)| f(*x, *y));
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => f(*x, *y),
        (Value::Double(x), Value::Double(y)) => (x - y).abs() < 1e-9 || x == y,
        (Value::Position(x), Value::Position(y)) => all(x, y),
        (Value::Vector2(x), Value::Vector2(y)) => all(x, y),
        (Value::Color(x), Value::Color(y)) => all(x, y),
        (Value::Rotation(x), Value::Rotation(y)) => {
            // q and -q turn the same way.
            let n: Vec<f32> = y.iter().map(|v| -v).collect();
            all(x, y) || all(x, &n)
        }
        (Value::List(x), Value::List(y)) | (Value::Array(x), Value::Array(y)) => {
            let (x, y) = (x.to_vec(), y.to_vec());
            x.len() == y.len() && x.iter().zip(&y).all(|(a, b)| close(a, b))
        }
        _ => a == b,
    }
}

/// Field `name` holds `want`.
pub fn is(s: &Stage, name: &str, want_v: Value, what: &str) -> R {
    let got = val(s, name);
    want(got.as_ref().is_some_and(|g| close(g, &want_v)), || {
        format!(
            "{what}: expected {}, the game has {}",
            show(&want_v),
            got.as_ref().map_or("nothing".into(), show)
        )
    })
}

/// A value as people would write it.
pub fn show(v: &Value) -> String {
    match v {
        Value::List(i) | Value::Array(i) => {
            format!(
                "[{}]",
                i.to_vec().iter().map(show).collect::<Vec<_>>().join(", ")
            )
        }
        Value::Text(t) => format!("\"{t}\""),
        v => format!("{v:?}"),
    }
}

/// A box giving `v`, as a person would make it: a value box, or a
/// Position, Vector2 or Color box with its numbers typed in.
pub fn lit(r: &mut Rules, v: Value) -> super::stage::Box {
    let parts = |r: &mut Rules, op: Op, xs: &[f32]| {
        let b = r.add(op);
        for (i, x) in xs.iter().enumerate() {
            r.set(b, i, Value::Number(*x));
        }
        b
    };
    match v {
        Value::Number(_) => r.value(Op::Number, v),
        Value::Int(_) => r.value(Op::Int, v),
        Value::Double(_) => r.value(Op::Double, v),
        Value::Char(_) => r.value(Op::Char, v),
        Value::Text(_) => r.value(Op::Text, v),
        Value::YesNo(_) => r.value(Op::YesNo, v),
        Value::Position(p) => parts(r, Op::MakePosition, &p),
        Value::Vector2(p) => parts(r, Op::MakeVector2, &p),
        Value::Color(p) => parts(r, Op::MakeColor, &p),
        Value::Thing(ThingRef::Me) => r.add(Op::Me),
        Value::Thing(ThingRef::Player) => r.add(Op::ThePlayer),
        Value::Thing(_) => r.add(Op::Nobody),
        v => panic!("no box types {v:?}"),
    }
}

/// One game with a box of `op` for each case: its inputs come from value
/// boxes, and its output `out` must be the case's answer.
pub fn gives(op: Op, out: usize, cases: &[(&[Value], Value)]) -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let mut fields = Vec::new();
    for (n, (ins, _)) in cases.iter().enumerate() {
        let b = r.add(op);
        for (pin, v) in ins.iter().enumerate() {
            let l = lit(&mut r, v.clone());
            r.link(l, 0, b, pin);
        }
        let name = format!("r{n}");
        r.keep((start, 0), &name, Some((b, out)));
        fields.push(field(&name, cases[n].1.kind()));
    }
    let s = on_scene(behaviour(r, fields)?, 0.1)?;
    let title = op.word().title;
    for (n, (ins, want_v)) in cases.iter().enumerate() {
        let what = format!(
            "{title} of {}",
            ins.iter().map(show).collect::<Vec<_>>().join(" and ")
        );
        is(&s, &format!("r{n}"), want_v.clone(), &what)?;
    }
    Ok(())
}

/// Rules that must stop play with a mistake whose words have `words`, as
/// C# throws.
pub fn stops(r: Rules, fields: Vec<Field>, words: &str, what: &str) -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    s.rules(SCENE, behaviour(r, fields)?);
    s.click("Play")?;
    s.wait(0.1);
    let e = s.game().error().map(|e| e.line());
    want(e.as_deref().is_some_and(|e| e.contains(words)), || {
        format!("{what} should stop play saying \"{words}\"; it said {e:?}")
    })
}

/// The rules ran the chain that sets `name` to 1.
pub fn ran(s: &Stage, key: &str, name: &str) -> bool {
    s.game().variable(key, 0, name) == Some(1.0)
}

/// Play the scene with these rules on the scene for `seconds`.
fn scene(r: Rules, seconds: f32) -> Result<Stage, String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    s.rules(SCENE, r.done("Rules"));
    s.play()?;
    s.wait(seconds);
    Ok(s)
}

fn var(s: &Stage, name: &str) -> Option<f32> {
    s.variable(SCENE, name)
}

fn expect(s: &Stage, name: &str, v: f32, what: &str) -> R {
    let got = var(s, name);
    want(got.is_some_and(|g| (g - v).abs() < 1e-3), || {
        format!("{what}: expected {v}, the game has {got:?}")
    })
}

fn play_starts() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let n = r.named(Op::ChangeVariable, "runs");
    r.set(n, 1, Value::Number(1.0));
    r.link(start, 0, n, 0);
    let s = scene(r, 1.0)?;
    expect(
        &s,
        "runs",
        1.0,
        "When play starts should start its chain once in a second of play",
    )
}

fn every_step() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let n = r.named(Op::ChangeVariable, "steps");
    r.set(n, 1, Value::Number(1.0));
    r.link(every, 0, n, 0);
    r.keep((n, 0), "seconds", Some((every, 1)));
    let s = scene(r, 1.0)?;
    let steps = var(&s, "steps").unwrap_or(0.0);
    let ran = s.game().world.clock.steps as f32;
    want((steps - ran).abs() <= 1.0 && ran >= 59.0, || {
        format!("Every step ran its chain {steps} times in {ran} steps")
    })?;
    expect(
        &s,
        "seconds",
        1.0 / 60.0,
        "Every step's Seconds should be one step long",
    )
}

fn key(pressed: bool) -> R {
    let mut r = Rules::new();
    let op = if pressed {
        Op::KeyPressed
    } else {
        Op::KeyReleased
    };
    let k = r.named(op, "E");
    let set = r.named(Op::SetVariable, "at");
    r.link(k, 0, set, 0);
    let secs = r.add(Op::SecondsPlayed);
    r.link(secs, 0, set, 1);
    let mut s = scene(r, 0.5)?;
    want(var(&s, "at").unwrap_or(0.0) == 0.0, || {
        "the key's chain ran before the key was touched".into()
    })?;
    // Hold E for half a second.
    s.h.hold(&["E"], 30);
    s.wait(0.2);
    let at = var(&s, "at");
    let word = if pressed { "pressed" } else { "let go" };
    want(at.unwrap_or(0.0) > 0.0, || {
        format!("E was {word}, but the box's chain didn't start")
    })?;
    let at = at.unwrap_or_default();
    let (lo, hi) = if pressed { (0.45, 0.6) } else { (0.95, 1.1) };
    want((lo..hi).contains(&at), || {
        format!("E was {word} at about {lo} s, but the chain started at {at:.2} s")
    })
}

/// A prop with rules on it, `ahead` of the player.
fn prop_with(owner: Owner, ahead: f32, clicks: &[&str], r: Rules) -> Result<(Stage, Prop), String> {
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(ahead);
    let p = s.add(owner, cube(), at, 0.0);
    s.physics(&p, clicks)?;
    s.rules(&p.key, r.done("Rules"));
    Ok((s, p))
}

fn zone() -> R {
    let mut r = Rules::new();
    let enters = r.add(Op::SomethingEnters);
    let player = r.add(Op::IsPlayer);
    r.link(enters, 1, player, 0);
    let is = r.add(Op::If);
    r.link(enters, 0, is, 0);
    r.link(player, 0, is, 1);
    r.keep((is, 0), "playerIn", None);
    let leaves = r.add(Op::SomethingLeaves);
    r.keep((leaves, 0), "left", None);
    let (mut s, p) = prop_with(Owner::Model, 6.0, &["Trigger zone"], r)?;
    s.play()?;
    s.h.hold(&["W"], 120);
    want(ran(&s, &p.key, "playerIn"), || {
        "the player walked into the zone, but When something enters didn't start with the player as Other".into()
    })?;
    s.h.hold(&["W"], 120);
    want(ran(&s, &p.key, "left"), || {
        "the player walked out of the zone, but When something leaves didn't start".into()
    })
}

fn touches() -> R {
    // A ball dropped on a still box touches it.
    let mut r = Rules::new();
    let t = r.add(Op::SomethingTouches);
    r.keep((t, 0), "touched", None);
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(10.0);
    let target = s.add(Owner::Model, cube(), at, 0.0);
    s.physics(&target, &[])?;
    s.rules(&target.key, r.done("Rules"));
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
    s.play()?;
    s.wait(0.2);
    want(!ran(&s, &target.key, "touched"), || {
        "When something touches this started before anything touched it".into()
    })?;
    s.wait(1.5);
    want(ran(&s, &target.key, "touched"), || {
        "a ball fell on it, but When something touches this didn't start".into()
    })
}

/// The player walking into a solid thing touches it.
pub fn player_touches() -> R {
    let mut r = Rules::new();
    let t = r.add(Op::SomethingTouches);
    r.keep((t, 0), "touched", None);
    let (mut s, p) = prop_with(Owner::Model, 4.0, &[], r)?;
    s.play()?;
    s.h.hold(&["W"], 120);
    want(ran(&s, &p.key, "touched"), || {
        "the player walked into it and stopped against it, but When something touches this didn't start".into()
    })
}

fn timer() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let t = r.named(Op::StartTimer, "T");
    r.set(t, 1, Value::Number(0.5));
    r.link(start, 0, t, 0);
    let ends = r.named(Op::TimerEnds, "T");
    let secs = r.add(Op::SecondsPlayed);
    r.keep((ends, 0), "rang", Some((secs, 0)));
    let s = scene(r, 1.0)?;
    let rang = var(&s, "rang");
    want(rang.is_some_and(|x| (0.45..0.6).contains(&x)), || {
        format!("a 0.5 s timer should end at about 0.5 s; it ended at {rang:?}")
    })
}

fn message() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let send = r.named(Op::SendMessage, "go");
    r.link(start, 0, send, 0);
    let got = r.named(Op::MessageArrives, "go");
    r.keep((got, 0), "got", None);
    let other = r.named(Op::MessageArrives, "nothing sent");
    r.keep((other, 0), "wrong", None);
    let s = scene(r, 0.5)?;
    expect(
        &s,
        "got",
        1.0,
        "Send message \"go\" should start When a message arrives \"go\"",
    )?;
    want(!ran(&s, SCENE, "wrong"), || {
        "a message nobody sent arrived".into()
    })
}

fn move_by() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let mv = r.add(Op::MoveBy);
    r.set(mv, 2, Value::Position([0.1, 0.0, 0.0]));
    r.link(every, 0, mv, 0);
    let (mut s, p) = prop_with(Owner::Model, 10.0, &["Moved by logic"], r)?;
    s.play()?;
    let a = s.pose(&p)?.position;
    s.wait(0.5);
    let b = s.pose(&p)?.position;
    let d = b.x - a.x;
    want((2.7..3.3).contains(&d), || {
        format!("Move by 0.1 m every step for 30 steps should go 3 m; it went {d:.2} m")
    })
}

fn set_position() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let set = r.add(Op::SetPosition);
    let to = r.add(Op::MakePosition);
    r.set(to, 0, Value::Number(100.0));
    r.set(to, 1, Value::Number(40.0));
    r.set(to, 2, Value::Number(90.0));
    r.link(start, 0, set, 0);
    r.link(to, 0, set, 2);
    let (mut s, p) = prop_with(Owner::Model, 10.0, &["Moved by logic"], r)?;
    s.play()?;
    s.wait(0.5);
    let at = s.pose(&p)?.position;
    want(at.distance([100.0, 40.0, 90.0].into()) < 0.05, || {
        format!("Set position to (100, 40, 90) left it at {at}")
    })
}

fn push() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let push = r.add(Op::Push);
    r.set(push, 2, Value::Position([1.0, 0.0, 0.0]));
    r.set(push, 3, Value::Number(60.0));
    r.link(start, 0, push, 0);
    let (mut s, p) = prop_with(Owner::Model, 10.0, &["Pushed by physics", "Box"], r)?;
    s.play()?;
    let a = s.pose(&p)?.position;
    s.wait(1.0);
    let b = s.pose(&p)?.position;
    want(b.x - a.x > 0.5, || {
        format!(
            "a push across should move it across; it went {:.2} m",
            b.x - a.x
        )
    })
}

fn show_text() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let show = r.add(Op::ShowText);
    let text = r.value(Op::Text, Value::Text("Hello there".into()));
    r.link(start, 0, show, 0);
    r.link(text, 0, show, 1);
    let mut s = scene(r, 0.2)?;
    let shown = s.game().shown_text().map(str::to_owned);
    want(shown.as_deref() == Some("Hello there"), || {
        format!("Show text should show \"Hello there\"; the strip shows {shown:?}")
    })?;
    s.wait(8.0);
    let shown = s.game().shown_text().map(str::to_owned);
    want(shown.is_none(), || {
        format!("the text should go after a few seconds; it still shows {shown:?} after 8 s")
    })
}

fn stop_play() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let wait = r.add(Op::Wait);
    r.set(wait, 1, Value::Number(0.5));
    let stop = r.add(Op::StopPlay);
    r.link(start, 0, wait, 0);
    r.link(wait, 0, stop, 0);
    let mut s = Stage::new();
    s.start_player(1.7);
    s.rules(SCENE, r.done("Stop"));
    s.play()?;
    s.wait(0.3);
    want(s.h.app.playing(), || {
        "play stopped before the Wait ended".into()
    })?;
    s.wait(0.5);
    want(!s.h.app.playing(), || {
        "Stop play should stop playing, as the Stop button does; it's still playing".into()
    })
}

fn if_box() -> R {
    for yes in [true, false] {
        let mut r = Rules::new();
        let start = r.add(Op::PlayStarts);
        let is = r.add(Op::If);
        let v = r.value(Op::YesNo, Value::YesNo(yes));
        r.link(start, 0, is, 0);
        r.link(v, 0, is, 1);
        r.keep((is, 0), "yes", None);
        r.keep((is, 1), "no", None);
        let s = scene(r, 0.2)?;
        let (went, not) = if yes { ("yes", "no") } else { ("no", "yes") };
        expect(
            &s,
            went,
            1.0,
            &format!("If with {went} should go along {went}"),
        )?;
        want(!ran(&s, SCENE, not), || {
            format!("If with {went} also went along {not}")
        })?;
    }
    Ok(())
}

fn repeat() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let rep = r.add(Op::Repeat);
    r.set(rep, 1, Value::Int(5));
    r.link(start, 0, rep, 0);
    let n = r.named(Op::ChangeVariable, "n");
    r.set(n, 1, Value::Number(1.0));
    r.link(rep, 0, n, 0);
    let count = r.named(Op::GetVariable, "n");
    r.keep((rep, 1), "after", Some((count, 0)));
    let s = scene(r, 0.2)?;
    expect(
        &s,
        "n",
        5.0,
        "Repeat 5 times should run Each time five times",
    )?;
    expect(&s, "after", 5.0, "Then should go on after all five")
}

fn wait() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let w = r.add(Op::Wait);
    r.set(w, 1, Value::Number(0.5));
    r.link(start, 0, w, 0);
    let secs = r.add(Op::SecondsPlayed);
    r.keep((w, 0), "at", Some((secs, 0)));
    // Another chain keeps running meanwhile.
    let every = r.add(Op::EveryStep);
    let n = r.named(Op::ChangeVariable, "ticks");
    r.set(n, 1, Value::Number(1.0));
    r.link(every, 0, n, 0);
    let s = scene(r, 1.0)?;
    let at = var(&s, "at");
    want(at.is_some_and(|a| (0.45..0.6).contains(&a)), || {
        format!("Wait 0.5 s should go on at about 0.5 s; it went on at {at:?}")
    })?;
    want(var(&s, "ticks").unwrap_or(0.0) > 50.0, || {
        "other chains should keep running during a Wait".into()
    })
}

fn number() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let n = r.number(42.5);
    r.keep((start, 0), "v", Some((n, 0)));
    let s = scene(r, 0.2)?;
    expect(&s, "v", 42.5, "a Number box with 42.5 typed in")
}

fn me() -> R {
    // Rules on a thing: Position of This thing is where it is.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let me = r.add(Op::Me);
    let pos = r.add(Op::PositionOf);
    r.link(me, 0, pos, 0);
    let player = r.add(Op::ThePlayer);
    let ppos = r.add(Op::PositionOf);
    r.link(player, 0, ppos, 0);
    let d = r.add(Op::Distance);
    r.link(pos, 0, d, 0);
    r.link(ppos, 0, d, 1);
    r.keep((start, 0), "away", Some((d, 0)));
    let (mut s, p) = prop_with(Owner::Model, 10.0, &[], r)?;
    s.play()?;
    s.wait(0.2);
    let feet = s.game().world.player_position();
    let real = feet.distance(p.start);
    let got = s.variable(&p.key, "away");
    want(got.is_some_and(|g| (g - real).abs() < 0.3), || {
        format!(
            "This thing's position should be where it is: its distance to the player is {real:.2} m, the rules worked out {got:?}"
        )
    })
}

fn the_player() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let player = r.add(Op::ThePlayer);
    let is = r.add(Op::IsPlayer);
    r.link(player, 0, is, 0);
    let go = r.add(Op::If);
    r.link(start, 0, go, 0);
    r.link(is, 0, go, 1);
    r.keep((go, 0), "playerIsPlayer", None);
    // A thing is not the player.
    let other = r.add(Op::IsPlayer);
    r.set(other, 0, Value::Thing(ThingRef::Nobody));
    let go2 = r.add(Op::If);
    r.link(start, 0, go2, 0);
    r.link(other, 0, go2, 1);
    r.keep((go2, 0), "nobodyIsPlayer", None);
    // Distance from the player to a point 3 m above them.
    let ppos = r.add(Op::PositionOf);
    r.link(player, 0, ppos, 0);
    let d = r.add(Op::Distance);
    r.link(ppos, 0, d, 0);
    r.keep((start, 0), "d", Some((d, 0)));
    let s = scene(r, 0.2)?;
    expect(
        &s,
        "playerIsPlayer",
        1.0,
        "Is the player of The player should be yes",
    )?;
    want(!ran(&s, SCENE, "nobodyIsPlayer"), || {
        "Is the player said yes for no thing at all".into()
    })?;
    let feet = s.game().world.player_position();
    expect(
        &s,
        "d",
        feet.length(),
        "Distance from the player to (0, 0, 0)",
    )
}

fn sum(op: Op, a: f32, b: f32, out: f32) -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let x = r.add(op);
    r.set(x, 0, Value::Number(a));
    r.set(x, 1, Value::Number(b));
    r.keep((start, 0), "v", Some((x, 0)));
    let s = scene(r, 0.2)?;
    expect(&s, "v", out, &format!("{} of {a} and {b}", op.word().title))
}

fn yes_no(op: Op, cases: &[(f32, f32, bool)]) -> R {
    for &(a, b, yes) in cases {
        let mut r = Rules::new();
        let start = r.add(Op::PlayStarts);
        let x = r.add(op);
        r.set(x, 0, Value::Number(a));
        r.set(x, 1, Value::Number(b));
        let go = r.add(Op::If);
        r.link(start, 0, go, 0);
        r.link(x, 0, go, 1);
        r.keep((go, 0), "yes", None);
        let s = scene(r, 0.2)?;
        let got = ran(&s, SCENE, "yes");
        want(got == yes, || {
            format!(
                "{} with {a} and {b} said {}",
                op.word().title,
                if got { "yes" } else { "no" }
            )
        })?;
    }
    Ok(())
}

fn not() -> R {
    for v in [true, false] {
        let mut r = Rules::new();
        let start = r.add(Op::PlayStarts);
        let x = r.add(Op::Not);
        r.set(x, 0, Value::YesNo(v));
        let go = r.add(Op::If);
        r.link(start, 0, go, 0);
        r.link(x, 0, go, 1);
        r.keep((go, 0), "yes", None);
        let s = scene(r, 0.2)?;
        want(ran(&s, SCENE, "yes") == !v, || {
            format!("Not of {v} gave {v}")
        })?;
    }
    Ok(())
}

fn both(op: Op, table: [bool; 4]) -> R {
    for (i, (a, b)) in [(false, false), (false, true), (true, false), (true, true)]
        .into_iter()
        .enumerate()
    {
        let mut r = Rules::new();
        let start = r.add(Op::PlayStarts);
        let x = r.add(op);
        r.set(x, 0, Value::YesNo(a));
        r.set(x, 1, Value::YesNo(b));
        let go = r.add(Op::If);
        r.link(start, 0, go, 0);
        r.link(x, 0, go, 1);
        r.keep((go, 0), "yes", None);
        let s = scene(r, 0.2)?;
        let got = ran(&s, SCENE, "yes");
        want(got == table[i], || {
            format!("{} of {a} and {b} gave {got}", op.word().title)
        })?;
    }
    Ok(())
}

fn random() -> R {
    let pick = || -> Result<Vec<f32>, String> {
        let mut r = Rules::new();
        let every = r.add(Op::EveryStep);
        let x = r.add(Op::Random);
        r.set(x, 0, Value::Number(10.0));
        r.set(x, 1, Value::Number(20.0));
        let n = r.named(Op::ChangeVariable, "i");
        r.set(n, 1, Value::Number(1.0));
        r.link(every, 0, n, 0);
        r.keep((n, 0), "last", Some((x, 0)));
        let mut s = scene(r, 0.0)?;
        let mut seen = Vec::new();
        for _ in 0..20 {
            s.h.frames(1);
            if let Some(v) = var(&s, "last") {
                seen.push(v);
            }
        }
        Ok(seen)
    };
    let a = pick()?;
    let b = pick()?;
    want(a.iter().all(|v| (10.0..=20.0).contains(v)), || {
        format!("Random number from 10 to 20 picked {a:?}")
    })?;
    want(a.windows(2).any(|w| w[0] != w[1]), || {
        format!("Random number picked the same number every step: {a:?}")
    })?;
    want(a == b, || {
        format!("the same game should pick the same numbers each time: {a:?} then {b:?}")
    })
}

fn seconds_played() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    let secs = r.add(Op::SecondsPlayed);
    r.keep((every, 0), "s", Some((secs, 0)));
    let s = scene(r, 2.0)?;
    let played = s.game().world.clock.seconds() as f32;
    let got = var(&s, "s").unwrap_or(-1.0);
    want(
        (got - played).abs() <= 1.0 / 60.0 + 1e-3 && played > 1.9,
        || format!("Seconds played said {got:.3} after {played:.3} s of play"),
    )
}

fn variables() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let set = r.named(Op::SetVariable, "x");
    r.set(set, 1, Value::Number(3.0));
    r.link(start, 0, set, 0);
    let ch = r.named(Op::ChangeVariable, "x");
    r.set(ch, 1, Value::Number(-1.5));
    r.link(set, 0, ch, 0);
    let get = r.named(Op::GetVariable, "x");
    r.keep((ch, 0), "y", Some((get, 0)));
    let fresh = r.named(Op::GetVariable, "neverSet");
    let then = r.keep((start, 0), "fresh", Some((fresh, 0)));
    let _ = then;
    let s = scene(r, 0.2)?;
    expect(&s, "x", 1.5, "Set variable x to 3, then Change it by -1.5")?;
    expect(&s, "y", 1.5, "Variable x read after that")?;
    expect(&s, "fresh", 0.0, "a variable nobody set should start at 0")
}
