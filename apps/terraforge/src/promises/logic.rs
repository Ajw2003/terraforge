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
        Op::PlaySoundLooping
        | Op::StopSound
        | Op::SetSoundVolume
        | Op::SetSoundPitch
        | Op::IsSoundPlaying => t::sounds(),
        Op::ClipEnds
        | Op::PlayClip
        | Op::CrossfadeClip
        | Op::StopClip
        | Op::SetClipSpeed
        | Op::IsClipPlaying => t::clips(),
        Op::PlayEffect | Op::StopEffects => t::effects(),
        Op::SetColour => t::colour(),
        Op::SetSunColour | Op::SetSunBrightness => t::sunlight(),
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
        // ---- Frames, a thing's life, timers and game speed ----
        Op::EveryFrame => every_frame(),
        Op::AfterEveryStep => after_every_step(),
        Op::WhenMade => when_made(),
        Op::WhenShown | Op::WhenHidden | Op::WhenDestroyed => life(),
        Op::SomethingStopsTouching => t::stops_touching(),
        Op::StartRepeatingTimer => repeating_timer(),
        Op::StopTimer => stop_timer(),
        Op::SetRulesOn | Op::RulesOn => rules_on(),
        Op::WaitUntil => wait_until(),
        Op::StopWaiting => stop_waiting(),
        Op::GameSpeed | Op::SetGameSpeed => game_speed(),
        // ---- Layers ----
        Op::LayerOf | Op::SetLayer => t::set_layer(),
        Op::LayerNamed | Op::LayerMask => t::layer_names(),
        Op::IgnoreLayers => t::ignore_layers(),
        // ---- Scenes and saving ----
        Op::SaveInt
        | Op::SaveFloat
        | Op::SaveString
        | Op::LoadInt
        | Op::LoadFloat
        | Op::LoadString
        | Op::HasSaved
        | Op::DeleteSaved
        | Op::DeleteAllSaved => saved_values(),
        Op::ToJson | Op::FromJson => v::json(),
        Op::LoadScene | Op::SceneName => levels(),
        // ---- The player ----
        Op::WalkPlayer => t::walk_player(),
        Op::IsOnGround | Op::JumpSpeed => t::jump_and_ground(),
        Op::PlayerFacing | Op::SetPlayerFacing => t::facing(),
        Op::PlayAnimation | Op::SetAnimationSpeed | Op::PlayingAnimation | Op::StrideOf => {
            t::animations()
        }
        Op::Atan2 => v::atan2(),
        Op::Rad2Deg => v::rad2deg(),
        Op::MoveTowardsAngle => v::move_towards_angle(),
        Op::ClampLength => v::clamp_length(),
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
    let kept = r.keep((t, 0), "touched", None);
    let speed = r.keep((kept, 0), "speed", Some((t, 4)));
    let parts = r.add(Op::PositionParts);
    r.link(t, 3, parts, 0);
    r.keep((speed, 0), "normalY", Some((parts, 1)));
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
    })?;
    // It fell 2 m: about 6.3 m/s. Normal points away from the ball.
    let speed = s.variable(&target.key, "speed").unwrap_or(0.0);
    want((4.5..8.0).contains(&speed), || {
        format!("a ball falling 2 m hits at about 6.3 m/s, but Speed says {speed:.2}")
    })?;
    let y = s.variable(&target.key, "normalY").unwrap_or(0.0);
    want(y < -0.9, || {
        format!(
            "Normal should point away from the ball above, straight down; its up part is {y:.2}"
        )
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

// ---- Frames, late steps, a thing's life, timers and game speed ------------

/// A Change variable box adding 1 to `name` after `flow`.
fn count(r: &mut Rules, flow: (super::stage::Box, usize), name: &str) {
    let up = r.named(Op::ChangeVariable, name);
    r.set(up, 1, Value::Number(1.0));
    r.link(flow.0, flow.1, up, 0);
}

/// An If on `yes` after `flow`; returns the If (out 0 is its yes way).
fn when_yes(
    r: &mut Rules,
    flow: (super::stage::Box, usize),
    yes: super::stage::Box,
) -> super::stage::Box {
    let iff = r.add(Op::If);
    r.link(flow.0, flow.1, iff, 0);
    r.link(yes, 0, iff, 1);
    iff
}

fn every_frame() -> R {
    let mut r = Rules::new();
    let f = r.add(Op::EveryFrame);
    count(&mut r, (f, 0), "frames");
    let total = r.named(Op::ChangeVariable, "seconds");
    r.link(f, 0, total, 0);
    r.link(f, 1, total, 1);
    let s = scene(r, 1.0)?;
    let frames = var(&s, "frames").unwrap_or(0.0);
    want((55.0..=65.0).contains(&frames), || {
        format!("a second of play draws 60 frames, but Every frame started {frames} times")
    })?;
    let seconds = var(&s, "seconds").unwrap_or(0.0);
    want((0.9..1.1).contains(&seconds), || {
        format!(
            "Seconds of every frame in a second of play should add up to 1; they add up to {seconds:.2}"
        )
    })
}

fn after_every_step() -> R {
    // After every step is added first, so only its lateness puts it last.
    let mut r = Rules::new();
    let late = r.add(Op::AfterEveryStep);
    let get = r.named(Op::GetVariable, "steps");
    r.keep((late, 0), "seen", Some((get, 0)));
    let every = r.add(Op::EveryStep);
    count(&mut r, (every, 0), "steps");
    let s = scene(r, 0.5)?;
    let steps = var(&s, "steps").unwrap_or(0.0);
    want(steps > 10.0, || {
        format!("Every step ran {steps} times in 0.5 s")
    })?;
    expect(
        &s,
        "seen",
        steps,
        "After every step reads what that step's Every step counted",
    )
}

fn when_made() -> R {
    // The prop's rules tell the scene they started; the scene copies the prop.
    let mut mine = Rules::new();
    let made = mine.add(Op::WhenMade);
    let tell = mine.named(Op::SendMessage, "made");
    mine.link(made, 0, tell, 0);
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(8.0);
    let p = s.add(Owner::Model, cube(), at, 0.0);
    s.physics(&p, &[])?;
    s.rules(&p.key, mine.done("Rules"));
    let mut r = Rules::new();
    let got = r.named(Op::MessageArrives, "made");
    count(&mut r, (got, 0), "made");
    // When play starts sees the scene's own When this is made already run.
    let own = r.add(Op::WhenMade);
    count(&mut r, (own, 0), "sceneMade");
    let start = r.add(Op::PlayStarts);
    let before = r.named(Op::GetVariable, "sceneMade");
    let kept = r.keep((start, 0), "madeFirst", Some((before, 0)));
    let name =
        s.h.app
            .models
            .doc
            .list
            .get(p.play_id & !super::stage::MODEL_BIT)
            .map(|m| m.name.clone())
            .unwrap_or_default();
    let it = r.named(Op::FindByName, &name);
    let copy = r.add(Op::MakeCopy);
    r.link(kept, 0, copy, 0);
    r.link(it, 0, copy, 1);
    let at = r.add(Op::PositionOf);
    r.link(it, 0, at, 0);
    r.link(at, 0, copy, 2);
    s.rules(SCENE, r.done("Rules"));
    s.play()?;
    s.wait(0.5);
    stopped(&s)?;
    expect(
        &s,
        "madeFirst",
        1.0,
        "When this is made runs before When play starts",
    )?;
    expect(&s, "sceneMade", 1.0, "When this is made runs once")?;
    expect(
        &s,
        "made",
        2.0,
        "When this is made runs for the thing at the start of play and again for its copy",
    )
}

fn life() -> R {
    let mut mine = Rules::new();
    for (op, msg) in [
        (Op::WhenHidden, "hidden"),
        (Op::WhenShown, "shown"),
        (Op::WhenDestroyed, "destroyed"),
    ] {
        let e = mine.add(op);
        let tell = mine.named(Op::SendMessage, msg);
        mine.link(e, 0, tell, 0);
    }
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(8.0);
    let p = s.add(Owner::Model, cube(), at, 0.0);
    s.physics(&p, &[])?;
    s.rules(&p.key, mine.done("Rules"));
    let name =
        s.h.app
            .models
            .doc
            .list
            .get(p.play_id & !super::stage::MODEL_BIT)
            .map(|m| m.name.clone())
            .unwrap_or_default();
    let mut r = Rules::new();
    for msg in ["hidden", "shown", "destroyed"] {
        let got = r.named(Op::MessageArrives, msg);
        count(&mut r, (got, 0), msg);
    }
    let start = r.add(Op::PlayStarts);
    let it = r.named(Op::FindByName, &name);
    let mut flow = (start, 0);
    for (op, wait) in [(Op::Hide, true), (Op::Show, true), (Op::Destroy, false)] {
        let b = r.add(op);
        r.link(flow.0, flow.1, b, 0);
        r.link(it, 0, b, 1);
        flow = (b, 0);
        if wait {
            let w = r.add(Op::Wait);
            r.set(w, 1, Value::Number(0.4));
            r.link(flow.0, flow.1, w, 0);
            flow = (w, 0);
        }
    }
    s.rules(SCENE, r.done("Rules"));
    s.play()?;
    s.wait(0.2);
    stopped(&s)?;
    expect(&s, "hidden", 1.0, "When hidden, after Hide")?;
    expect(&s, "shown", 0.0, "When shown, before Show")?;
    s.wait(0.4);
    expect(&s, "shown", 1.0, "When shown, after Show")?;
    expect(&s, "destroyed", 0.0, "When destroyed, before Destroy")?;
    s.wait(0.4);
    expect(&s, "destroyed", 1.0, "When destroyed, after Destroy")?;
    expect(&s, "hidden", 1.0, "When hidden, once for one Hide")
}

fn repeating_timer() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let t = r.named(Op::StartRepeatingTimer, "T");
    r.set(t, 1, Value::Number(0.3));
    r.set(t, 2, Value::Number(0.2));
    r.link(start, 0, t, 0);
    let ends = r.named(Op::TimerEnds, "T");
    count(&mut r, (ends, 0), "rang");
    let s = scene(r, 1.0)?;
    expect(
        &s,
        "rang",
        4.0,
        "a timer first after 0.3 s then every 0.2 s ends at 0.3, 0.5, 0.7 and 0.9 s in a second",
    )
}

fn stop_timer() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let t = r.named(Op::StartRepeatingTimer, "T");
    r.set(t, 1, Value::Number(0.2));
    r.set(t, 2, Value::Number(0.2));
    r.link(start, 0, t, 0);
    let w = r.add(Op::Wait);
    r.set(w, 1, Value::Number(0.5));
    r.link(t, 0, w, 0);
    let stop = r.named(Op::StopTimer, "T");
    r.link(w, 0, stop, 0);
    let ends = r.named(Op::TimerEnds, "T");
    count(&mut r, (ends, 0), "rang");
    let s = scene(r, 1.5)?;
    expect(
        &s,
        "rang",
        2.0,
        "a timer every 0.2 s stopped at 0.5 s ends twice, at 0.2 and 0.4 s, and never again",
    )
}

fn rules_on() -> R {
    let mut r = Rules::new();
    let every = r.add(Op::EveryStep);
    count(&mut r, (every, 0), "ticks");
    let start = r.add(Op::PlayStarts);
    let on = r.add(Op::RulesOn);
    let iff = when_yes(&mut r, (start, 0), on);
    let first = r.keep((iff, 0), "onFirst", None);
    let w = r.add(Op::Wait);
    r.set(w, 1, Value::Number(0.3));
    r.link(first, 0, w, 0);
    let off = r.add(Op::SetRulesOn);
    r.set(off, 1, Value::YesNo(false));
    r.link(w, 0, off, 0);
    let on2 = r.add(Op::RulesOn);
    let not = r.add(Op::Not);
    r.link(on2, 0, not, 0);
    let iff2 = when_yes(&mut r, (off, 0), not);
    r.keep((iff2, 0), "offAfter", None);
    let mut s = scene(r, 0.5)?;
    expect(&s, "onFirst", 1.0, "These rules are on, when play starts")?;
    expect(
        &s,
        "offAfter",
        1.0,
        "These rules are on, after Turn these rules on or off with On unticked (the chain goes on)",
    )?;
    let ticks = var(&s, "ticks").unwrap_or(0.0);
    want((15.0..25.0).contains(&ticks), || {
        format!(
            "Every step should run until the rules are turned off at 0.3 s (about 18 steps); it ran {ticks} times"
        )
    })?;
    s.wait(0.5);
    expect(
        &s,
        "ticks",
        ticks,
        "Every step after the rules were turned off",
    )
}

fn wait_until() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let w = r.add(Op::WaitUntil);
    r.link(start, 0, w, 0);
    let secs = r.add(Op::SecondsPlayed);
    let more = r.add(Op::IsMore);
    r.link(secs, 0, more, 0);
    r.set(more, 1, Value::Number(0.5));
    r.link(more, 0, w, 1);
    r.keep((w, 0), "at", Some((secs, 0)));
    let every = r.add(Op::EveryStep);
    count(&mut r, (every, 0), "ticks");
    let s = scene(r, 1.0)?;
    let at = var(&s, "at");
    want(at.is_some_and(|a| (0.5..0.56).contains(&a)), || {
        format!(
            "Wait until Seconds played is more than 0.5 should go on just after 0.5 s; it went on at {at:?}"
        )
    })?;
    want(var(&s, "ticks").unwrap_or(0.0) > 50.0, || {
        "other chains should keep running during a Wait until".into()
    })
}

fn stop_waiting() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let w = r.add(Op::Wait);
    r.set(w, 1, Value::Number(0.5));
    r.link(start, 0, w, 0);
    r.keep((w, 0), "late", None);
    let start2 = r.add(Op::PlayStarts);
    let w2 = r.add(Op::Wait);
    r.set(w2, 1, Value::Number(0.2));
    r.link(start2, 0, w2, 0);
    let stop = r.add(Op::StopWaiting);
    r.link(w2, 0, stop, 0);
    r.keep((stop, 0), "stopped", None);
    let s = scene(r, 1.0)?;
    expect(&s, "stopped", 1.0, "Stop waiting chains goes on along Then")?;
    want(var(&s, "late").unwrap_or(0.0) == 0.0, || {
        "a chain waiting at Wait 0.5 s went on after Stop waiting chains at 0.2 s".into()
    })
}

fn game_speed() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let set = r.add(Op::SetGameSpeed);
    r.set(set, 1, Value::Number(0.5));
    r.link(start, 0, set, 0);
    let speed = r.add(Op::GameSpeed);
    r.keep((set, 0), "speed", Some((speed, 0)));
    let every = r.add(Op::EveryStep);
    let secs = r.add(Op::SecondsPlayed);
    r.keep((every, 0), "played", Some((secs, 0)));
    let s = scene(r, 1.0)?;
    expect(&s, "speed", 0.5, "Game speed after Set game speed 0.5")?;
    let played = var(&s, "played").unwrap_or(0.0);
    want((0.4..0.6).contains(&played), || {
        format!(
            "at game speed 0.5 a second of play should be half a second of game; Seconds played is {played:.2}"
        )
    })?;
    // At 0 the game stops, and a key still starts it again.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let stop = r.add(Op::SetGameSpeed);
    r.set(stop, 1, Value::Number(0.0));
    r.link(start, 0, stop, 0);
    let every = r.add(Op::EveryStep);
    count(&mut r, (every, 0), "ticks");
    let key = r.named(Op::KeyPressed, "E");
    let go = r.add(Op::SetGameSpeed);
    r.set(go, 1, Value::Number(1.0));
    r.link(key, 0, go, 0);
    let mut s = scene(r, 0.5)?;
    let ticks = var(&s, "ticks").unwrap_or(0.0);
    want(ticks <= 1.0, || {
        format!("at game speed 0 no steps should run; Every step ran {ticks} times")
    })?;
    s.h.hold(&["E"], 5);
    s.wait(0.5);
    let after = var(&s, "ticks").unwrap_or(0.0);
    want(after > 20.0, || {
        format!(
            "E pressed at game speed 0 should set the speed back to 1; Every step ran {after} times after"
        )
    })
}

// ---- Saved values and levels ------------------------------------------------

/// A Stage whose saved values are kept in its own folder.
fn saving_stage() -> Stage {
    let mut s = Stage::new();
    s.start_player(1.7);
    s
}

fn text(r: &mut Rules, t: &str) -> super::stage::Box {
    r.value(Op::Text, Value::Text(t.into()))
}

/// A box of `op` with its Key typed in.
fn keyed(r: &mut Rules, op: Op, key_pin: usize, key: &str) -> super::stage::Box {
    let b = r.add(op);
    r.set(b, key_pin, Value::Text(key.into()));
    b
}

fn saved_values() -> R {
    let mut s = saving_stage();
    // First play: save three values, and one that is deleted again.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let a = keyed(&mut r, Op::SaveInt, 1, "best");
    r.set(a, 2, Value::Int(7));
    let b = keyed(&mut r, Op::SaveFloat, 1, "volume");
    r.set(b, 2, Value::Number(0.25));
    let c = keyed(&mut r, Op::SaveString, 1, "name");
    r.set(c, 2, Value::Text("Aj".into()));
    let d = keyed(&mut r, Op::SaveInt, 1, "gone");
    r.set(d, 2, Value::Int(1));
    let e = keyed(&mut r, Op::DeleteSaved, 1, "gone");
    let mut flow = (start, 0);
    for x in [a, b, c, d, e] {
        r.link(flow.0, flow.1, x, 0);
        flow = (x, 0);
    }
    s.rules(SCENE, r.done("Rules"));
    s.play()?;
    s.wait(0.2);
    stopped(&s)?;
    s.click("Stop")?;
    // Second play, after the game closed: read them back.
    s.app().logic.behaviours.clear();
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let best = keyed(&mut r, Op::LoadInt, 0, "best");
    r.set(best, 1, Value::Int(-1));
    let k1 = r.keep((start, 0), "best", Some((best, 0)));
    let vol = keyed(&mut r, Op::LoadFloat, 0, "volume");
    r.set(vol, 1, Value::Number(-1.0));
    let k2 = r.keep((k1, 0), "volume", Some((vol, 0)));
    let missing = keyed(&mut r, Op::LoadInt, 0, "nothing here");
    r.set(missing, 1, Value::Int(3));
    let k3 = r.keep((k2, 0), "missing", Some((missing, 0)));
    let name = keyed(&mut r, Op::LoadString, 0, "name");
    r.set(name, 1, Value::Text("nobody".into()));
    let aj = text(&mut r, "Aj");
    let same = r.add(Op::IsEqual);
    r.link(name, 0, same, 0);
    r.link(aj, 0, same, 1);
    let i1 = when_yes(&mut r, (k3, 0), same);
    let k4 = r.keep((i1, 0), "nameBack", None);
    let has = keyed(&mut r, Op::HasSaved, 0, "best");
    let i2 = when_yes(&mut r, (k4, 0), has);
    let k5 = r.keep((i2, 0), "hasBest", None);
    let has_gone = keyed(&mut r, Op::HasSaved, 0, "gone");
    let not_gone = r.add(Op::Not);
    r.link(has_gone, 0, not_gone, 0);
    let i3 = when_yes(&mut r, (k5, 0), not_gone);
    let k6 = r.keep((i3, 0), "goneGone", None);
    let all = r.add(Op::DeleteAllSaved);
    r.link(k6, 0, all, 0);
    let has_after = keyed(&mut r, Op::HasSaved, 0, "best");
    let none = r.add(Op::Not);
    r.link(has_after, 0, none, 0);
    let i4 = when_yes(&mut r, (all, 0), none);
    r.keep((i4, 0), "allGone", None);
    s.rules(SCENE, r.done("Rules"));
    s.play()?;
    s.wait(0.2);
    stopped(&s)?;
    expect(
        &s,
        "best",
        7.0,
        "Load int \"best\", saved as 7 in the play before",
    )?;
    expect(
        &s,
        "volume",
        0.25,
        "Load float \"volume\", saved as 0.25 in the play before",
    )?;
    expect(
        &s,
        "missing",
        3.0,
        "Load int of a key nothing is saved under gives its Default, 3",
    )?;
    expect(
        &s,
        "nameBack",
        1.0,
        "Load string \"name\" gives \"Aj\", saved in the play before",
    )?;
    expect(&s, "hasBest", 1.0, "Has saved value \"best\"")?;
    expect(
        &s,
        "goneGone",
        1.0,
        "Has saved value \"gone\" is false after Delete saved value",
    )?;
    expect(
        &s,
        "allGone",
        1.0,
        "Has saved value \"best\" is false after Delete all saved values",
    )
}

fn levels() -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    let dir = s.dir().to_owned();
    // Level2: says which scene is playing.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let name = r.add(Op::SceneName);
    let two = text(&mut r, "Level2");
    let same = r.add(Op::IsEqual);
    r.link(name, 0, same, 0);
    r.link(two, 0, same, 1);
    let iff = when_yes(&mut r, (start, 0), same);
    r.keep((iff, 0), "inTwo", None);
    s.rules(SCENE, r.done("Rules"));
    want(s.app().save_scene_to(&dir.join("Level2.tfscene")), || {
        "couldn't save Level2".into()
    })?;
    // Level1: checks its own name, then loads Level2.
    s.app().logic.behaviours.clear();
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let name = r.add(Op::SceneName);
    let one = text(&mut r, "Level1");
    let same = r.add(Op::IsEqual);
    r.link(name, 0, same, 0);
    r.link(one, 0, same, 1);
    let iff = when_yes(&mut r, (start, 0), same);
    let kept = r.keep((iff, 0), "inOne", None);
    let load = r.named(Op::LoadScene, "Level2");
    r.link(kept, 0, load, 0);
    s.rules(SCENE, r.done("Rules"));
    want(s.app().save_scene_to(&dir.join("Level1.tfscene")), || {
        "couldn't save Level1".into()
    })?;
    let mine = s.h.app.logic.behaviours.clone();
    s.play()?;
    s.wait(0.3);
    stopped(&s)?;
    want(s.h.app.playing_scene_name() == "Level2", || {
        format!(
            "Load scene Level2 should play Level2; {} is playing",
            s.h.app.playing_scene_name()
        )
    })?;
    expect(
        &s,
        "inTwo",
        1.0,
        "Scene name in Level2, loaded by Load scene",
    )?;
    s.click("Stop")?;
    let loads = |b: &tf_logic::Behaviours| {
        b.get(SCENE)
            .into_iter()
            .flatten()
            .any(|b| b.graph.nodes().iter().any(|n| n.kind.op == Op::LoadScene))
    };
    want(loads(&s.h.app.logic.behaviours) && loads(&mine), || {
        "Stop should bring back the scene being worked on; its rules are Level2's".into()
    })?;
    want(s.h.app.playing_scene_name() == "Level1", || {
        format!(
            "after Stop the scene is {}, not Level1",
            s.h.app.playing_scene_name()
        )
    })
}
