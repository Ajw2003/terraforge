//! Promises of Logic's value boxes: maths, text, turning one type into
//! another, variables, lists and arrays, loops, Switch, your own methods,
//! enums and structs, rotations and the log. Each check plays a small game
//! and reads what the boxes gave into fields, as Logic mode builds them.

use super::logic::{behaviour, field, fixable, gives, is, lit, on_scene, stops, val};
use super::stage::{R, Rules, Stage, want};
use tf_logic::{
    Behaviour, Elem, EnumDef, Field, MethodDef, Op, Param, PinKind, StructDef, ThingRef, Value,
};

type B = super::stage::Box;

fn n(x: f32) -> Value {
    Value::Number(x)
}
fn i(x: i32) -> Value {
    Value::Int(x)
}
fn t(x: &str) -> Value {
    Value::Text(x.into())
}
fn p(x: f32, y: f32, z: f32) -> Value {
    Value::Position([x, y, z])
}
fn yes(b: bool) -> Value {
    Value::YesNo(b)
}
fn ints(v: &[i32]) -> Vec<Value> {
    v.iter().map(|x| i(*x)).collect()
}

/// Play rules that, when play starts, keep each (name, box, out pin, type)
/// in a field of that name.
fn read(
    build: impl FnOnce(&mut Rules) -> Vec<(&'static str, B, usize, PinKind)>,
) -> Result<Stage, String> {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let outs = build(&mut r);
    let mut fields = Vec::new();
    for (name, b, out, kind) in outs {
        r.keep((start, 0), name, Some((b, out)));
        fields.push(field(name, kind));
    }
    on_scene(behaviour(r, fields)?, 0.1)
}

/// A box of `op` with its inputs from value boxes.
fn boxed(r: &mut Rules, op: Op, ins: &[Value]) -> B {
    let b = r.add(op);
    for (pin, v) in ins.iter().enumerate() {
        let l = lit(r, v.clone());
        r.link(l, 0, b, pin);
    }
    b
}

/// Link flow boxes one after another from `from`; the last one's Then.
fn chain(r: &mut Rules, from: (B, usize), boxes: &[B]) -> (B, usize) {
    let mut at = from;
    for b in boxes {
        r.link(at.0, at.1, *b, 0);
        at = (*b, 0);
    }
    at
}

pub fn literals() -> R {
    let s = read(|r| {
        vec![
            ("a", lit(r, i(-2)), 0, PinKind::Int),
            ("b", lit(r, Value::Double(1.0 / 3.0)), 0, PinKind::Double),
            ("c", lit(r, Value::Char('A')), 0, PinKind::Char),
        ]
    })?;
    is(&s, "a", i(-2), "an int box with -2 typed in")?;
    is(
        &s,
        "b",
        Value::Double(1.0 / 3.0),
        "a double box holding a third, to a double's digits",
    )?;
    is(&s, "c", Value::Char('A'), "a char box with A typed in")
}

pub fn nobody() -> R {
    let s = read(|r| {
        let nobody = r.add(Op::Nobody);
        let player = r.add(Op::IsPlayer);
        r.link(nobody, 0, player, 0);
        vec![
            ("who", nobody, 0, PinKind::Thing),
            ("isPlayer", player, 0, PinKind::YesNo),
        ]
    })?;
    is(&s, "who", Value::Thing(ThingRef::Nobody), "Nobody")?;
    is(&s, "isPlayer", yes(false), "Is the player of Nobody")
}

pub fn position_parts() -> R {
    let s = read(|r| {
        let parts = boxed(r, Op::PositionParts, &[p(1.0, 2.0, 3.0)]);
        vec![
            ("x", parts, 0, PinKind::Number),
            ("y", parts, 1, PinKind::Number),
            ("z", parts, 2, PinKind::Number),
        ]
    })?;
    is(&s, "x", n(1.0), "X of (1, 2, 3)")?;
    is(&s, "y", n(2.0), "Y of (1, 2, 3)")?;
    is(&s, "z", n(3.0), "Z of (1, 2, 3)")
}

pub fn vector2() -> R {
    let s = read(|r| {
        let v = boxed(r, Op::MakeVector2, &[n(3.0), n(4.0)]);
        let parts = r.add(Op::Vector2Parts);
        r.link(v, 0, parts, 0);
        vec![
            ("v", v, 0, PinKind::Vector2),
            ("x", parts, 0, PinKind::Number),
            ("y", parts, 1, PinKind::Number),
        ]
    })?;
    is(&s, "v", Value::Vector2([3.0, 4.0]), "Vector2 of 3 and 4")?;
    is(&s, "x", n(3.0), "x of (3, 4)")?;
    is(&s, "y", n(4.0), "y of (3, 4)")
}

pub fn color() -> R {
    let s = read(|r| {
        let c = boxed(r, Op::MakeColor, &[n(0.2), n(0.4), n(0.6), n(1.0)]);
        let parts = r.add(Op::ColorParts);
        r.link(c, 0, parts, 0);
        vec![
            ("c", c, 0, PinKind::Color),
            ("r", parts, 0, PinKind::Number),
            ("g", parts, 1, PinKind::Number),
            ("b", parts, 2, PinKind::Number),
            ("a", parts, 3, PinKind::Number),
        ]
    })?;
    is(
        &s,
        "c",
        Value::Color([0.2, 0.4, 0.6, 1.0]),
        "Color of 0.2, 0.4, 0.6, 1",
    )?;
    for (name, v) in [("r", 0.2), ("g", 0.4), ("b", 0.6), ("a", 1.0)] {
        is(&s, name, n(v), &format!("{name} of that colour"))?;
    }
    Ok(())
}

/// Add works on ints, doubles and positions, and joins text.
pub fn add_any_type() -> R {
    gives(
        Op::Add,
        0,
        &[
            (&[i(7), i(2)], i(9)),
            (
                &[Value::Double(0.5), Value::Double(0.25)],
                Value::Double(0.75),
            ),
            (&[p(1.0, 2.0, 3.0), p(1.0, 1.0, 1.0)], p(2.0, 3.0, 4.0)),
            (&[t("Ring "), t("3")], t("Ring 3")),
        ],
    )
}

pub fn same_for_any_type() -> R {
    gives(
        Op::IsEqual,
        0,
        &[
            (&[t("Bow"), t("Bow")], yes(true)),
            (&[t("Bow"), t("bow")], yes(false)),
            (&[i(3), i(3)], yes(true)),
            (&[n(0.1), n(0.1000001)], yes(false)),
        ],
    )
}

pub fn divide() -> R {
    gives(
        Op::Divide,
        0,
        &[
            (&[n(7.0), n(2.0)], n(3.5)),
            (&[i(7), i(2)], i(3)),
            (&[n(7.0), n(0.0)], n(f32::INFINITY)),
        ],
    )?;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let d = boxed(&mut r, Op::Divide, &[i(7), i(0)]);
    r.keep((start, 0), "r", Some((d, 0)));
    stops(
        r,
        vec![field("r", PinKind::Int)],
        "DivideByZero",
        "an int divided by 0",
    )
}

pub fn remainder() -> R {
    gives(
        Op::Remainder,
        0,
        &[(&[i(7), i(3)], i(1)), (&[n(7.5), n(2.0)], n(1.5))],
    )?;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let d = boxed(&mut r, Op::Remainder, &[i(7), i(0)]);
    r.keep((start, 0), "r", Some((d, 0)));
    stops(
        r,
        vec![field("r", PinKind::Int)],
        "DivideByZero",
        "an int remainder of 0",
    )
}

pub fn negate() -> R {
    gives(
        Op::Negate,
        0,
        &[(&[i(3)], i(-3)), (&[i(-3)], i(3)), (&[n(2.5)], n(-2.5))],
    )
}

pub fn scale() -> R {
    gives(
        Op::Scale,
        0,
        &[(&[p(1.0, 2.0, 3.0), n(2.0)], p(2.0, 4.0, 6.0))],
    )
}

pub fn vector_length() -> R {
    gives(
        Op::VectorLength,
        0,
        &[
            (&[p(3.0, 4.0, 0.0)], n(5.0)),
            (&[Value::Vector2([6.0, 8.0])], n(10.0)),
        ],
    )
}

pub fn normalize() -> R {
    gives(
        Op::Normalize,
        0,
        &[
            (&[p(0.0, 3.0, 4.0)], p(0.0, 0.6, 0.8)),
            (&[p(0.0, 0.0, 0.0)], p(0.0, 0.0, 0.0)),
            (&[Value::Vector2([0.0, 2.0])], Value::Vector2([0.0, 1.0])),
        ],
    )
}

pub fn dot() -> R {
    let x = p(1.0, 0.0, 0.0);
    gives(
        Op::Dot,
        0,
        &[
            (&[x.clone(), x.clone()], n(1.0)),
            (&[x.clone(), p(0.0, 1.0, 0.0)], n(0.0)),
            (&[x, p(-1.0, 0.0, 0.0)], n(-1.0)),
        ],
    )
}

pub fn cross() -> R {
    // Unity: Vector3.Cross(Vector3.right, Vector3.up) is Vector3.forward.
    gives(
        Op::Cross,
        0,
        &[(&[p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0)], p(0.0, 0.0, 1.0))],
    )
}

pub fn abs() -> R {
    gives(
        Op::Abs,
        0,
        &[(&[i(-3)], i(3)), (&[n(-2.5)], n(2.5)), (&[n(4.0)], n(4.0))],
    )
}

pub fn min_max() -> R {
    gives(
        Op::Min,
        0,
        &[(&[i(3), i(7)], i(3)), (&[n(2.5), n(-1.0)], n(-1.0))],
    )?;
    gives(
        Op::Max,
        0,
        &[(&[i(3), i(7)], i(7)), (&[n(2.5), n(-1.0)], n(2.5))],
    )
}

pub fn clamp() -> R {
    gives(
        Op::Clamp,
        0,
        &[
            (&[i(12), i(0), i(10)], i(10)),
            (&[i(-1), i(0), i(10)], i(0)),
            (&[i(5), i(0), i(10)], i(5)),
            (&[n(0.5), n(1.0), n(2.0)], n(1.0)),
        ],
    )
}

pub fn round() -> R {
    gives(
        Op::Round,
        0,
        &[
            (&[n(2.5)], n(2.0)),
            (&[n(3.5)], n(4.0)),
            (&[n(2.4)], n(2.0)),
        ],
    )?;
    gives(
        Op::RoundToInt,
        0,
        &[(&[n(2.5)], i(2)), (&[n(3.5)], i(4)), (&[n(-2.6)], i(-3))],
    )
}

pub fn floor() -> R {
    gives(Op::Floor, 0, &[(&[n(2.7)], n(2.0)), (&[n(-2.1)], n(-3.0))])?;
    gives(Op::FloorToInt, 0, &[(&[n(2.7)], i(2)), (&[n(-2.1)], i(-3))])
}

pub fn ceil() -> R {
    gives(Op::Ceil, 0, &[(&[n(2.1)], n(3.0)), (&[n(-2.7)], n(-2.0))])
}

pub fn sqrt() -> R {
    gives(
        Op::Sqrt,
        0,
        &[(&[n(9.0)], n(3.0)), (&[n(-1.0)], n(f32::NAN))],
    )
}

pub fn pow() -> R {
    gives(
        Op::Pow,
        0,
        &[(&[n(2.0), n(3.0)], n(8.0)), (&[n(9.0), n(0.5)], n(3.0))],
    )
}

pub fn trig() -> R {
    let half = std::f32::consts::FRAC_PI_2;
    gives(Op::Sin, 0, &[(&[n(0.0)], n(0.0)), (&[n(half)], n(1.0))])?;
    gives(
        Op::Cos,
        0,
        &[(&[n(0.0)], n(1.0)), (&[n(std::f32::consts::PI)], n(-1.0))],
    )?;
    gives(Op::Pi, 0, &[(&[], n(std::f32::consts::PI))])
}

pub fn lerp() -> R {
    gives(
        Op::Lerp,
        0,
        &[
            (&[n(10.0), n(20.0), n(0.5)], n(15.0)),
            (&[n(10.0), n(20.0), n(0.0)], n(10.0)),
            (&[n(10.0), n(20.0), n(2.0)], n(20.0)),
            (
                &[p(0.0, 0.0, 0.0), p(2.0, 4.0, 6.0), n(0.5)],
                p(1.0, 2.0, 3.0),
            ),
            (
                &[
                    Value::Color([0.0, 0.0, 0.0, 1.0]),
                    Value::Color([1.0, 0.5, 0.0, 1.0]),
                    n(0.5),
                ],
                Value::Color([0.5, 0.25, 0.0, 1.0]),
            ),
        ],
    )
}

pub fn move_towards() -> R {
    gives(
        Op::MoveTowards,
        0,
        &[
            (&[n(0.0), n(10.0), n(3.0)], n(3.0)),
            (&[n(9.0), n(10.0), n(3.0)], n(10.0)),
            (
                &[p(0.0, 0.0, 0.0), p(0.0, 0.0, 10.0), n(4.0)],
                p(0.0, 0.0, 4.0),
            ),
        ],
    )
}

pub fn pick_one() -> R {
    gives(
        Op::PickOne,
        0,
        &[
            (&[yes(true), i(1), i(2)], i(1)),
            (&[yes(false), i(1), i(2)], i(2)),
            (&[yes(false), t("a"), t("b")], t("b")),
        ],
    )
}

pub fn join() -> R {
    gives(
        Op::Join,
        0,
        &[
            (&[t("Ring "), i(3)], t("Ring 3")),
            (&[t("Lives: "), n(2.5)], t("Lives: 2.5")),
        ],
    )
}

pub fn text_with_values() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let text = r.named(Op::TextWithValues, "Score: {score} of {best}");
    r.keep((start, 0), "line", Some((text, 0)));
    let mut score = field("score", PinKind::Int);
    score.start = i(5);
    let mut best = field("best", PinKind::Int);
    best.start = i(12);
    let s = on_scene(
        behaviour(r, vec![field("line", PinKind::Text), score, best])?,
        0.1,
    )?;
    is(
        &s,
        "line",
        t("Score: 5 of 12"),
        "Text with values \"Score: {score} of {best}\"",
    )
}

pub fn text_methods() -> R {
    gives(
        Op::TextLength,
        0,
        &[(&[t("Hello")], i(5)), (&[t("")], i(0))],
    )?;
    gives(Op::ToUpper, 0, &[(&[t("Hi")], t("HI"))])?;
    gives(Op::ToLower, 0, &[(&[t("Hi")], t("hi"))])?;
    gives(
        Op::TextContains,
        0,
        &[
            (&[t("Hello"), t("ell")], yes(true)),
            (&[t("Hello"), t("ELL")], yes(false)),
        ],
    )?;
    gives(
        Op::Replace,
        0,
        &[(&[t("a-b-c"), t("-"), t("+")], t("a+b+c"))],
    )
}

pub fn substring() -> R {
    gives(
        Op::Substring,
        0,
        &[
            (&[t("Hello"), i(1), i(3)], t("ell")),
            (&[t("Hello"), i(0), i(5)], t("Hello")),
        ],
    )?;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let b = boxed(&mut r, Op::Substring, &[t("Hello"), i(3), i(5)]);
    r.keep((start, 0), "r", Some((b, 0)));
    stops(
        r,
        vec![field("r", PinKind::Text)],
        "ArgumentOutOfRange",
        "Part of text past the end",
    )
}

pub fn convert() -> R {
    gives(
        Op::ToInt,
        0,
        &[
            (&[n(2.9)], i(2)),
            (&[n(-2.9)], i(-2)),
            (&[Value::Double(7.99)], i(7)),
        ],
    )?;
    gives(
        Op::ToFloat,
        0,
        &[(&[i(3)], n(3.0)), (&[Value::Double(2.5)], n(2.5))],
    )?;
    gives(
        Op::ToDouble,
        0,
        &[
            (&[i(3)], Value::Double(3.0)),
            (&[n(2.5)], Value::Double(2.5)),
        ],
    )?;
    gives(
        Op::ToText,
        0,
        &[
            (&[n(2.5)], t("2.5")),
            (&[yes(true)], t("True")),
            (&[i(-4)], t("-4")),
        ],
    )
}

pub fn read_from_text() -> R {
    gives(Op::ReadInt, 0, &[(&[t("42")], i(42)), (&[t("-7")], i(-7))])?;
    gives(Op::ReadFloat, 0, &[(&[t("2.5")], n(2.5))])?;
    for (op, kind) in [
        (Op::ReadInt, PinKind::Int),
        (Op::ReadFloat, PinKind::Number),
    ] {
        let mut r = Rules::new();
        let start = r.add(Op::PlayStarts);
        let b = boxed(&mut r, op, &[t("abc")]);
        r.keep((start, 0), "r", Some((b, 0)));
        stops(
            r,
            vec![field("r", kind)],
            "FormatException",
            &format!("{} of \"abc\"", op.word().title),
        )?;
    }
    Ok(())
}

pub fn debug_log() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let log = r.add(Op::DebugLog);
    let msg = lit(&mut r, t("Door opened"));
    r.link(start, 0, log, 0);
    r.link(msg, 0, log, 1);
    let s = on_scene(behaviour(r, vec![])?, 0.2)?;
    let shown =
        s.h.app
            .play
            .session
            .as_ref()
            .and_then(|p| p.printed.clone());
    want(
        shown.as_deref().is_some_and(|l| l.contains("Door opened")),
        || {
            format!(
                "Write to the log \"Door opened\" should show the line in the strip; it shows {shown:?}"
            )
        },
    )
}

// ---- Flow -------------------------------------------------------------------

pub fn switch() -> R {
    // Cases 1 and 2, then default.
    for (value, took) in [(2, 1), (1, 0), (7, 2)] {
        let mut r = Rules::new();
        let start = r.add(Op::PlayStarts);
        let sw = r.add(Op::Switch);
        let v = lit(&mut r, i(value));
        r.link(start, 0, sw, 0);
        r.link(v, 0, sw, 1);
        for out in 0..3 {
            let set = r.named(Op::SetVariable, "way");
            r.set(set, 1, i(out));
            r.link(sw, out as usize, set, 0);
        }
        let s = on_scene(behaviour(r, vec![field("way", PinKind::Int)])?, 0.1)?;
        let way = ["case 1", "case 2", "default"][took as usize];
        is(
            &s,
            "way",
            i(took),
            &format!("Switch on {value} should go along {way}"),
        )?;
    }
    Ok(())
}

/// A Local variable `i` of type int starting at `v`, after `from`.
fn local(r: &mut Rules, name: &str, ty: PinKind, v: Value) -> B {
    let b = r.named(Op::LocalVariable, name);
    r.0.node_mut(b).unwrap().kind.ty = Some(ty);
    r.set(b, 1, v);
    b
}

pub fn while_box() -> R {
    // int i = 0; while (i < 3) { i++; } turns = i;  and a while that is false at once.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let l = local(&mut r, "i", PinKind::Int, i(0));
    let w = r.add(Op::While);
    let less = r.add(Op::IsLess);
    let get = r.named(Op::GetVariable, "i");
    let three = lit(&mut r, i(3));
    r.link(get, 0, less, 0);
    r.link(three, 0, less, 1);
    r.link(less, 0, w, 1);
    let up = r.named(Op::CountUp, "i");
    chain(&mut r, (start, 0), &[l, w]);
    r.link(w, 0, up, 0);
    let get2 = r.named(Op::GetVariable, "i");
    r.keep((w, 1), "turns", Some((get2, 0)));
    let never = r.add(Op::While);
    r.set(never, 1, yes(false));
    let inside = r.named(Op::CountUp, "never");
    r.link(start, 0, never, 0);
    r.link(never, 0, inside, 0);
    let s = on_scene(
        behaviour(
            r,
            vec![field("turns", PinKind::Int), field("never", PinKind::Int)],
        )?,
        0.1,
    )?;
    is(&s, "turns", i(3), "While i < 3, add 1 to i: i after")?;
    is(
        &s,
        "never",
        i(0),
        "a While that is false at once runs Each time",
    )
}

/// A list field `xs` of ints with these items added when play starts;
/// returns the rules, the flow after the adds, and a box reading `xs`.
fn list_of(items: &[i32]) -> (Rules, (B, usize), B) {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let xs = r.named(Op::GetVariable, "xs");
    let mut at = (start, 0);
    for x in items {
        let add = r.add(Op::ListAdd);
        r.link(xs, 0, add, 1);
        r.set(add, 2, i(*x));
        at = chain(&mut r, at, &[add]);
    }
    (r, at, xs)
}

fn xs_field() -> Field {
    field("xs", PinKind::List(Elem::Int))
}

fn list(items: &[i32]) -> Value {
    Value::List(tf_logic::Items::new(Elem::Int, ints(items)))
}

pub fn for_each() -> R {
    let (mut r, at, xs) = list_of(&[1, 2, 3]);
    let each = r.add(Op::ForEach);
    r.link(xs, 0, each, 1);
    chain(&mut r, at, &[each]);
    let sum = r.named(Op::ChangeVariable, "sum");
    r.link(each, 0, sum, 0);
    r.link(each, 2, sum, 1);
    let turns = r.named(Op::CountUp, "turns");
    r.link(sum, 0, turns, 0);
    r.keep((each, 1), "after", None);
    let s = on_scene(
        behaviour(
            r,
            vec![
                xs_field(),
                field("sum", PinKind::Int),
                field("turns", PinKind::Int),
                field("after", PinKind::Number),
            ],
        )?,
        0.1,
    )?;
    is(&s, "turns", i(3), "For each over [1, 2, 3]: turns")?;
    is(
        &s,
        "sum",
        i(6),
        "For each over [1, 2, 3]: the items added up",
    )?;
    is(
        &s,
        "after",
        n(1.0),
        "For each goes on along Then after the last item",
    )
}

/// Repeat 10 times; when i is 3, `op` (Break or Continue); else count.
fn loop_with(op: Op) -> Result<Stage, String> {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let rep = r.add(Op::Repeat);
    r.set(rep, 1, i(5));
    r.link(start, 0, rep, 0);
    let is3 = r.add(Op::IsEqual);
    let three = lit(&mut r, i(3));
    r.link(rep, 2, is3, 0);
    r.link(three, 0, is3, 1);
    let iff = r.add(Op::If);
    r.link(rep, 0, iff, 0);
    r.link(is3, 0, iff, 1);
    let leave = r.add(op);
    r.link(iff, 0, leave, 0);
    let count = r.named(Op::CountUp, "count");
    r.link(iff, 1, count, 0);
    r.keep((rep, 1), "after", None);
    on_scene(
        behaviour(
            r,
            vec![
                field("count", PinKind::Int),
                field("after", PinKind::Number),
            ],
        )?,
        0.1,
    )
}

pub fn break_box() -> R {
    let s = loop_with(Op::Break)?;
    is(
        &s,
        "count",
        i(3),
        "Repeat 5 times with Break when i is 3: turns counted",
    )?;
    is(
        &s,
        "after",
        n(1.0),
        "after Break the loop goes on along Then",
    )
}

pub fn continue_box() -> R {
    let s = loop_with(Op::Continue)?;
    is(
        &s,
        "count",
        i(4),
        "Repeat 5 times with Continue when i is 3: turns counted",
    )?;
    is(&s, "after", n(1.0), "after the loop it goes on along Then")
}

// ---- Variables ----------------------------------------------------------------

pub fn local_variable() -> R {
    // int lives = 3; lives += 2; result = lives;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let l = local(&mut r, "lives", PinKind::Int, i(3));
    let add = r.named(Op::ChangeVariable, "lives");
    r.set(add, 1, i(2));
    let at = chain(&mut r, (start, 0), &[l, add]);
    let get = r.named(Op::GetVariable, "lives");
    r.keep(at, "result", Some((get, 0)));
    let s = on_scene(behaviour(r, vec![field("result", PinKind::Int)])?, 0.1)?;
    is(
        &s,
        "result",
        i(5),
        "a Local variable lives starting at 3, changed by 2",
    )
}

pub fn count() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let take = r.named(Op::TakeFromVariable, "coins");
    r.set(take, 1, i(3));
    let up = r.named(Op::CountUp, "up");
    let up2 = r.named(Op::CountUp, "up");
    let down = r.named(Op::CountDown, "down");
    let fup = r.named(Op::CountUp, "f");
    chain(&mut r, (start, 0), &[take, up, up2, down, fup]);
    let mut coins = field("coins", PinKind::Int);
    coins.start = i(10);
    let mut f = field("f", PinKind::Number);
    f.start = n(0.5);
    let s = on_scene(
        behaviour(
            r,
            vec![
                coins,
                field("up", PinKind::Int),
                field("down", PinKind::Int),
                f,
            ],
        )?,
        0.1,
    )?;
    is(&s, "coins", i(7), "Take 3 from coins, which was 10")?;
    is(&s, "up", i(2), "Count up twice from 0")?;
    is(&s, "down", i(-1), "Count down once from 0")?;
    is(&s, "f", n(1.5), "Count up a float that was 0.5")
}

// ---- Lists and arrays -----------------------------------------------------------

pub fn list_add() -> R {
    // xs = new List<int>(); xs.Add(5); xs.Add(6); xs.Add(7);
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let fresh = r.add(Op::NewList);
    r.0.node_mut(fresh).unwrap().kind.ty = Some(PinKind::List(Elem::Int));
    let set = r.named(Op::SetVariable, "xs");
    r.link(fresh, 0, set, 1);
    let mut at = chain(&mut r, (start, 0), &[set]);
    let count0 = r.add(Op::ListCount);
    let xs = r.named(Op::GetVariable, "xs");
    r.link(xs, 0, count0, 0);
    at = (r.keep(at, "empty", Some((count0, 0))), 0);
    for x in [5, 6, 7] {
        let add = r.add(Op::ListAdd);
        r.link(xs, 0, add, 1);
        r.set(add, 2, i(x));
        at = chain(&mut r, at, &[add]);
    }
    let count = r.add(Op::ListCount);
    r.link(xs, 0, count, 0);
    at = (r.keep(at, "count", Some((count, 0))), 0);
    let get = r.add(Op::GetItem);
    r.link(xs, 0, get, 0);
    r.set(get, 1, i(1));
    r.keep(at, "second", Some((get, 0)));
    let s = on_scene(
        behaviour(
            r,
            vec![
                xs_field(),
                field("empty", PinKind::Int),
                field("count", PinKind::Int),
                field("second", PinKind::Int),
            ],
        )?,
        0.1,
    )?;
    is(&s, "empty", i(0), "Count of a New list")?;
    is(&s, "xs", list(&[5, 6, 7]), "Add 5, 6 and 7 to the list")?;
    is(&s, "count", i(3), "Count of the list")?;
    is(&s, "second", i(6), "Get item 1 (counting from 0)")?;
    // Past the end stops play.
    let (mut r, at, xs) = list_of(&[5]);
    let get = r.add(Op::GetItem);
    r.link(xs, 0, get, 0);
    r.set(get, 1, i(3));
    r.keep(at, "r", Some((get, 0)));
    stops(
        r,
        vec![xs_field(), field("r", PinKind::Int)],
        "ArgumentOutOfRange",
        "Get item 3 of a list of one",
    )
}

/// After the list is made from `items`, run `op` with these inputs from pin
/// 2 on, and give the list.
fn list_after(items: &[i32], op: Op, ins: &[Value]) -> Result<Stage, String> {
    let (mut r, at, xs) = list_of(items);
    let b = r.add(op);
    r.link(xs, 0, b, 1);
    for (k, v) in ins.iter().enumerate() {
        r.set(b, 2 + k, v.clone());
    }
    chain(&mut r, at, &[b]);
    on_scene(behaviour(r, vec![xs_field()])?, 0.1)
}

pub fn list_insert() -> R {
    let s = list_after(&[5, 7], Op::ListInsert, &[i(1), i(6)])?;
    is(&s, "xs", list(&[5, 6, 7]), "Insert 6 at 1 into [5, 7]")
}

pub fn list_remove() -> R {
    let s = list_after(&[5, 6, 5], Op::ListRemove, &[i(5)])?;
    is(
        &s,
        "xs",
        list(&[6, 5]),
        "Remove 5 from [5, 6, 5] takes the first",
    )?;
    let s = list_after(&[5, 6], Op::ListRemove, &[i(9)])?;
    is(
        &s,
        "xs",
        list(&[5, 6]),
        "Remove 9 from [5, 6] changes nothing",
    )?;
    let s = list_after(&[5, 6, 7], Op::ListRemoveAt, &[i(0)])?;
    is(&s, "xs", list(&[6, 7]), "Remove at 0 from [5, 6, 7]")?;
    let s = list_after(&[5, 6, 7], Op::ListClear, &[])?;
    is(&s, "xs", list(&[]), "Clear list")?;
    let (mut r, at, xs) = list_of(&[5]);
    let b = r.add(Op::ListRemoveAt);
    r.link(xs, 0, b, 1);
    r.set(b, 2, i(4));
    chain(&mut r, at, &[b]);
    stops(
        r,
        vec![xs_field()],
        "ArgumentOutOfRange",
        "Remove at 4 from a list of one",
    )
}

pub fn list_find() -> R {
    let (mut r, at, xs) = list_of(&[5, 6, 7]);
    let mut at = at;
    for (name, op, item) in [
        ("has6", Op::ListContains, 6),
        ("has9", Op::ListContains, 9),
        ("at7", Op::ListIndexOf, 7),
        ("at9", Op::ListIndexOf, 9),
    ] {
        let b = r.add(op);
        r.link(xs, 0, b, 0);
        r.set(b, 1, i(item));
        at = (r.keep(at, name, Some((b, 0))), 0);
    }
    let s = on_scene(
        behaviour(
            r,
            vec![
                xs_field(),
                field("has6", PinKind::YesNo),
                field("has9", PinKind::YesNo),
                field("at7", PinKind::Int),
                field("at9", PinKind::Int),
            ],
        )?,
        0.1,
    )?;
    is(&s, "has6", yes(true), "List contains 6, in [5, 6, 7]")?;
    is(&s, "has9", yes(false), "List contains 9, in [5, 6, 7]")?;
    is(&s, "at7", i(2), "Number of item 7 in [5, 6, 7]")?;
    is(&s, "at9", i(-1), "Number of item 9 in [5, 6, 7]")
}

pub fn set_item() -> R {
    let s = list_after(&[5, 6, 7], Op::SetItem, &[i(1), i(9)])?;
    is(&s, "xs", list(&[5, 9, 7]), "Set item 1 to 9 in [5, 6, 7]")
}

pub fn sort_and_reverse() -> R {
    let s = list_after(&[3, 1, 2], Op::ListSort, &[])?;
    is(&s, "xs", list(&[1, 2, 3]), "Sort [3, 1, 2]")?;
    let s = list_after(&[3, 1, 2], Op::ListReverse, &[])?;
    is(&s, "xs", list(&[2, 1, 3]), "Reverse [3, 1, 2]")
}

pub fn array() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let make = r.add(Op::NewArray);
    r.0.node_mut(make).unwrap().kind.ty = Some(PinKind::Array(Elem::Int));
    r.set(make, 0, i(3));
    let set = r.named(Op::SetVariable, "slots");
    r.link(make, 0, set, 1);
    let at = chain(&mut r, (start, 0), &[set]);
    let get = r.named(Op::GetVariable, "slots");
    let len = r.add(Op::ArrayLength);
    r.link(get, 0, len, 0);
    r.keep(at, "len", Some((len, 0)));
    let s = on_scene(
        behaviour(
            r,
            vec![
                field("slots", PinKind::Array(Elem::Int)),
                field("len", PinKind::Int),
            ],
        )?,
        0.1,
    )?;
    is(
        &s,
        "slots",
        Value::Array(tf_logic::Items::new(Elem::Int, ints(&[0, 0, 0]))),
        "New array of 3 ints",
    )?;
    is(&s, "len", i(3), "Length of that array")
}

// ---- Your own methods, enums and structs ----------------------------------------

fn param(name: &str, kind: PinKind) -> Param {
    Param {
        name: name.into(),
        kind,
    }
}

/// A behaviour with its boxes in step with its methods, enums and structs,
/// then linked by `link`.
fn ready(
    r: Rules,
    fields: Vec<Field>,
    types: impl FnOnce(&mut Behaviour),
    link: impl FnOnce(&mut Behaviour),
) -> Result<Behaviour, String> {
    let mut b = r.done("Rules");
    b.fields = fields;
    types(&mut b);
    b.sync_boxes();
    link(&mut b);
    b.sync_boxes();
    fixable(&b)?;
    Ok(b)
}

fn connect(b: &mut Behaviour, from: B, out: usize, to: B, inp: usize) {
    b.graph
        .connect(
            tf_graph::OutPin {
                node: from,
                pin: out,
            },
            tf_graph::InPin { node: to, pin: inp },
        )
        .unwrap_or_else(|e| panic!("can't link: {e:?}"));
}

pub fn method() -> R {
    // int Twice(int n) { return n * 2; }   result = Twice(21);
    let mut r = Rules::new();
    let m = r.named(Op::Method, "Twice");
    let times = r.add(Op::Multiply);
    let two = lit(&mut r, i(2));
    let ret = r.named(Op::Return, "Twice");
    let start = r.add(Op::PlayStarts);
    let call = r.named(Op::Call, "Twice");
    let set = r.named(Op::SetVariable, "result");
    let b = ready(
        r,
        vec![field("result", PinKind::Int)],
        |b| {
            b.methods.push(MethodDef {
                public: false,
                name: "Twice".into(),
                params: vec![param("n", PinKind::Int)],
                returns: Some(PinKind::Int),
            })
        },
        |b| {
            connect(b, m, 0, ret, 0);
            connect(b, m, 1, times, 0);
            connect(b, two, 0, times, 1);
            connect(b, times, 0, ret, 1);
            connect(b, start, 0, call, 0);
            connect(b, call, 0, set, 0);
            connect(b, call, 1, set, 1);
            b.graph.node_mut(call).unwrap().kind.values[1] = Some(i(21));
        },
    )?;
    let s = on_scene(b, 0.1)?;
    is(
        &s,
        "result",
        i(42),
        "Call Twice with 21, where Twice gives back n times 2",
    )
}

fn weapons(b: &mut Behaviour) {
    b.enums.push(EnumDef {
        name: "Weapon".into(),
        values: vec!["Sword".into(), "Bow".into(), "Wand".into()],
    });
}

pub fn enum_value() -> R {
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let bow = r.add(Op::EnumValue);
    {
        let k = &mut r.0.node_mut(bow).unwrap().kind;
        k.ty = Some(PinKind::Enum(0));
        k.constant = Some(Value::Enum {
            ty: 0,
            index: 1,
            label: Default::default(),
        });
    }
    let set = r.named(Op::SetVariable, "weapon");
    let b = ready(r, vec![field("weapon", PinKind::Enum(0))], weapons, |b| {
        connect(b, start, 0, set, 0);
        connect(b, bow, 0, set, 1);
    })?;
    let s = on_scene(b, 0.1)?;
    let got = val(&s, "weapon").map(|v| v.text());
    want(got.as_deref() == Some("Bow"), || {
        format!("Enum value Weapon.Bow kept in a field reads {got:?}")
    })
}

pub fn structs() -> R {
    // boss = new Enemy { name = "Ogre", health = 50 }; boss.health = boss.health - 10; left = boss.health;
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let set_boss = r.named(Op::SetVariable, "boss");
    let make = r.add(Op::NewStruct);
    r.0.node_mut(make).unwrap().kind.ty = Some(PinKind::Struct(0));
    let hit = r.named(Op::SetStructField, "boss");
    let get = r.named(Op::GetVariable, "boss");
    let parts = r.add(Op::StructFields);
    let minus = r.add(Op::Subtract);
    let ten = lit(&mut r, i(10));
    let set_left = r.named(Op::SetVariable, "left");
    let get2 = r.named(Op::GetVariable, "boss");
    let parts2 = r.add(Op::StructFields);
    let set_name = r.named(Op::SetVariable, "name");
    let fields = vec![
        Field::new("boss", PinKind::Struct(0)),
        field("left", PinKind::Int),
        field("name", PinKind::Text),
    ];
    let b = ready(
        r,
        fields,
        |b| {
            b.structs.push(StructDef {
                name: "Enemy".into(),
                fields: vec![param("name", PinKind::Text), param("health", PinKind::Int)],
            })
        },
        |b| {
            connect(b, get, 0, parts, 0);
            connect(b, get2, 0, parts2, 0);
            b.sync_boxes();
            b.graph.node_mut(hit).unwrap().kind.member = "health".into();
            b.sync_boxes();
            b.graph.node_mut(make).unwrap().kind.values[0] = Some(t("Ogre"));
            b.graph.node_mut(make).unwrap().kind.values[1] = Some(i(50));
            connect(b, start, 0, set_boss, 0);
            connect(b, make, 0, set_boss, 1);
            connect(b, set_boss, 0, hit, 0);
            connect(b, parts, 1, minus, 0);
            connect(b, ten, 0, minus, 1);
            connect(b, minus, 0, hit, 1);
            connect(b, hit, 0, set_left, 0);
            connect(b, parts2, 1, set_left, 1);
            connect(b, set_left, 0, set_name, 0);
            connect(b, parts2, 0, set_name, 1);
        },
    )?;
    let s = on_scene(b, 0.1)?;
    is(
        &s,
        "name",
        t("Ogre"),
        "the name field of a New struct Enemy made with \"Ogre\"",
    )?;
    is(
        &s,
        "left",
        i(40),
        "Set field health to health - 10, from 50",
    )
}

// ---- Rotations ------------------------------------------------------------------

fn rot(r: &mut Rules, x: f32, y: f32, z: f32) -> B {
    let b = r.add(Op::MakeRotation);
    for (k, v) in [x, y, z].into_iter().enumerate() {
        r.set(b, k, n(v));
    }
    b
}

pub fn rotation_angles() -> R {
    let s = read(|r| {
        let a = rot(r, 0.0, 90.0, 0.0);
        let angles = r.add(Op::RotationAngles);
        r.link(a, 0, angles, 0);
        let b = rot(r, 30.0, 0.0, 0.0);
        let angles2 = r.add(Op::RotationAngles);
        r.link(b, 0, angles2, 0);
        let c = rot(r, 0.0, -90.0, 0.0);
        let angles3 = r.add(Op::RotationAngles);
        r.link(c, 0, angles3, 0);
        vec![
            ("y90", angles, 0, PinKind::Position),
            ("x30", angles2, 0, PinKind::Position),
            ("yNeg90", angles3, 0, PinKind::Position),
        ]
    })?;
    is(
        &s,
        "y90",
        p(0.0, 90.0, 0.0),
        "Angles of Rotation from angles (0, 90, 0)",
    )?;
    is(
        &s,
        "x30",
        p(30.0, 0.0, 0.0),
        "Angles of Rotation from angles (30, 0, 0)",
    )?;
    is(
        &s,
        "yNeg90",
        p(0.0, 270.0, 0.0),
        "Angles of Rotation from angles (0, -90, 0), each from 0 to 360",
    )
}

pub fn rotation_maths() -> R {
    let s = read(|r| {
        let y90 = rot(r, 0.0, 90.0, 0.0);
        let turn = r.add(Op::TurnPosition);
        r.link(y90, 0, turn, 0);
        r.set(turn, 1, p(0.0, 0.0, 1.0));
        let both = r.add(Op::CombineRotations);
        r.link(y90, 0, both, 0);
        r.link(y90, 0, both, 1);
        let angles = r.add(Op::RotationAngles);
        r.link(both, 0, angles, 0);
        let look = r.add(Op::LookRotation);
        r.set(look, 0, p(1.0, 0.0, 0.0));
        // A thing's front is its -Z side, its top +Y.
        let front = r.add(Op::TurnPosition);
        r.link(look, 0, front, 0);
        r.set(front, 1, p(0.0, 0.0, -1.0));
        let top = r.add(Op::TurnPosition);
        r.link(look, 0, top, 0);
        r.set(top, 1, p(0.0, 1.0, 0.0));
        vec![
            ("turned", turn, 0, PinKind::Position),
            ("twice", angles, 0, PinKind::Position),
            ("front", front, 0, PinKind::Position),
            ("top", top, 0, PinKind::Position),
        ]
    })?;
    // Unity: Quaternion.Euler(0, 90, 0) * Vector3.forward is Vector3.right.
    is(
        &s,
        "turned",
        p(1.0, 0.0, 0.0),
        "(0, 0, 1) turned by 90 degrees around Y",
    )?;
    is(
        &s,
        "twice",
        p(0.0, 180.0, 0.0),
        "90 degrees around Y combined with itself",
    )?;
    is(
        &s,
        "front",
        p(1.0, 0.0, 0.0),
        "the front (-Z) of Rotation facing (1, 0, 0)",
    )?;
    is(
        &s,
        "top",
        p(0.0, 1.0, 0.0),
        "the top of Rotation facing (1, 0, 0), kept upright",
    )
}

// ---- Angles and Vector2 lengths, for walking the player ---------------------

pub fn atan2() -> R {
    gives(
        Op::Atan2,
        0,
        &[
            (&[n(1.0), n(1.0)], n(std::f32::consts::FRAC_PI_4)),
            (&[n(1.0), n(-1.0)], n(3.0 * std::f32::consts::FRAC_PI_4)),
            (&[n(-1.0), n(0.0)], n(-std::f32::consts::FRAC_PI_2)),
        ],
    )
}

pub fn rad2deg() -> R {
    gives(Op::Rad2Deg, 0, &[(&[], n(180.0 / std::f32::consts::PI))])
}

pub fn move_towards_angle() -> R {
    gives(
        Op::MoveTowardsAngle,
        0,
        &[
            // The short way round, across 0.
            (&[n(350.0), n(10.0), n(5.0)], n(355.0)),
            (&[n(10.0), n(350.0), n(5.0)], n(5.0)),
            // Near enough: the target itself.
            (&[n(10.0), n(12.0), n(5.0)], n(12.0)),
        ],
    )
}

pub fn clamp_length() -> R {
    let v2 = |x: f32, y: f32| Value::Vector2([x, y]);
    gives(
        Op::ClampLength,
        0,
        &[
            (&[v2(3.0, 4.0), n(1.0)], v2(0.6, 0.8)),
            (&[v2(0.3, 0.4), n(1.0)], v2(0.3, 0.4)),
        ],
    )
}

pub fn json() -> R {
    // json = JsonUtility.ToJson(new Save { level = 3, name = "Aj" });
    // back = JsonUtility.FromJson<Save>(json); level = back.level;
    // partial = FromJson<Save>("{\"level\":5}"): name keeps its default.
    let mut r = Rules::new();
    let start = r.add(Op::PlayStarts);
    let make = r.add(Op::NewStruct);
    r.0.node_mut(make).unwrap().kind.ty = Some(PinKind::Struct(0));
    let to = r.add(Op::ToJson);
    let set_json = r.named(Op::SetVariable, "json");
    let from = r.add(Op::FromJson);
    r.0.node_mut(from).unwrap().kind.ty = Some(PinKind::Struct(0));
    let parts = r.add(Op::StructFields);
    let set_level = r.named(Op::SetVariable, "level");
    let partial = r.add(Op::FromJson);
    r.0.node_mut(partial).unwrap().kind.ty = Some(PinKind::Struct(0));
    let parts2 = r.add(Op::StructFields);
    let set_name = r.named(Op::SetVariable, "name");
    let fields = vec![
        field("json", PinKind::Text),
        field("level", PinKind::Int),
        field("name", PinKind::Text),
    ];
    let b = ready(
        r,
        fields,
        |b| {
            b.structs.push(StructDef {
                name: "Save".into(),
                fields: vec![param("level", PinKind::Int), param("name", PinKind::Text)],
            })
        },
        |b| {
            b.graph.node_mut(make).unwrap().kind.values[0] = Some(i(3));
            b.graph.node_mut(make).unwrap().kind.values[1] = Some(t("Aj"));
            b.graph.node_mut(partial).unwrap().kind.values[0] = Some(t("{\"level\":5}"));
            connect(b, make, 0, to, 0);
            connect(b, start, 0, set_json, 0);
            connect(b, to, 0, set_json, 1);
            connect(b, to, 0, from, 0);
            connect(b, from, 0, parts, 0);
            connect(b, partial, 0, parts2, 0);
            b.sync_boxes();
            connect(b, set_json, 0, set_level, 0);
            connect(b, parts, 0, set_level, 1);
            connect(b, set_level, 0, set_name, 0);
            connect(b, parts2, 1, set_name, 1);
        },
    )?;
    let s = on_scene(b, 0.1)?;
    is(
        &s,
        "json",
        t("{\"level\":3,\"name\":\"Aj\"}"),
        "To JSON of a Save made with level 3 and name \"Aj\"",
    )?;
    is(&s, "level", i(3), "level of From JSON of that text")?;
    is(
        &s,
        "name",
        t(""),
        "name of From JSON of text that leaves it out (its default)",
    )
}
