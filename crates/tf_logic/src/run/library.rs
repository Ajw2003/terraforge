//! Unity's library in the graph: Mathf, Vector2, Color, Position's vector
//! maths and string methods, each giving what Unity and .NET give.

use tf_core::glam::{Vec2, Vec3, Vec4};

use crate::node::Value;
use crate::vocab::{Op, PinKind};

const OVERFLOW_ABS: &str =
    "the smallest int has no positive int to match it, so C# stops with an OverflowException here.";

/// Unity's Mathf.Clamp01.
fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Abs, Min, Max and Clamp on an int or a float, as Mathf does.
pub(super) fn mathf_same(op: Op, kind: PinKind, v: &[Value]) -> Result<Value, String> {
    let get = |i: usize| v.get(i).cloned().unwrap_or(Value::Number(0.0));
    if kind == PinKind::Int {
        let x = |i: usize| get(i).int();
        return Ok(Value::Int(match op {
            Op::Abs => x(0).checked_abs().ok_or(OVERFLOW_ABS)?,
            Op::Min => x(0).min(x(1)),
            Op::Max => x(0).max(x(1)),
            // Unity checks Min first, then Max, so Min above Max gives Max.
            _ => {
                let (val, lo, hi) = (x(0), x(1), x(2));
                if val < lo {
                    lo
                } else if val > hi {
                    hi
                } else {
                    val
                }
            }
        }));
    }
    let x = |i: usize| get(i).number();
    Ok(Value::Number(match op {
        Op::Abs => x(0).abs(),
        // Mathf.Min and Max: a < b ? a : b, so a NaN B wins.
        Op::Min => {
            if x(0) < x(1) {
                x(0)
            } else {
                x(1)
            }
        }
        Op::Max => {
            if x(0) > x(1) {
                x(0)
            } else {
                x(1)
            }
        }
        _ => {
            let (val, lo, hi) = (x(0), x(1), x(2));
            if val < lo {
                lo
            } else if val > hi {
                hi
            } else {
                val
            }
        }
    }))
}

/// The one-float and two-float Mathf boxes.
pub(super) fn mathf_float(op: Op, a: f32, b: f32) -> Value {
    // Unity works these out in double and turns the answer into a float.
    let d = f64::from(a);
    match op {
        // Math.Round: a half goes to the even number.
        Op::Round => Value::Number(d.round_ties_even() as f32),
        Op::Floor => Value::Number(d.floor() as f32),
        Op::Ceil => Value::Number(d.ceil() as f32),
        Op::RoundToInt => Value::Int(to_int(d.round_ties_even())),
        Op::FloorToInt => Value::Int(to_int(d.floor())),
        Op::Sqrt => Value::Number(d.sqrt() as f32),
        Op::Pow => Value::Number(d.powf(f64::from(b)) as f32),
        Op::Sin => Value::Number(d.sin() as f32),
        Op::Cos => Value::Number(d.cos() as f32),
        Op::Pi => Value::Number(std::f32::consts::PI),
        _ => Value::Number(0.0),
    }
}

/// `(int)` on a double, as .NET 9 and later do it: too big gives the
/// biggest int, too small the smallest, and NaN gives 0. Rust's `as` does
/// the same.
fn to_int(d: f64) -> i32 {
    d as i32
}

/// Lerp on a float, Position, Vector2 or Color.
pub(super) fn lerp(kind: PinKind, a: &Value, b: &Value, t: f32) -> Value {
    let t = clamp01(t);
    match kind {
        PinKind::Position => {
            let (a, b) = (Vec3::from(a.position()), Vec3::from(b.position()));
            Value::Position((a + (b - a) * t).to_array())
        }
        PinKind::Vector2 => {
            let (a, b) = (Vec2::from(a.vector2()), Vec2::from(b.vector2()));
            Value::Vector2((a + (b - a) * t).to_array())
        }
        PinKind::Color => {
            let (a, b) = (Vec4::from(a.color()), Vec4::from(b.color()));
            Value::Color((a + (b - a) * t).to_array())
        }
        _ => {
            let (a, b) = (a.number(), b.number());
            Value::Number(a + (b - a) * t)
        }
    }
}

/// Unity's Mathf.MoveTowardsAngle: degrees, the short way round, never
/// past the target.
pub(super) fn move_towards_angle(from: f32, to: f32, most: f32) -> f32 {
    let delta = delta_angle(from, to);
    if -most < delta && delta < most {
        return to;
    }
    let to = from + delta;
    if (to - from).abs() <= most {
        to
    } else {
        from + (to - from).signum() * most
    }
}

/// Unity's Mathf.DeltaAngle: the shortest turn from one angle to another,
/// degrees, from -180 to 180.
fn delta_angle(from: f32, to: f32) -> f32 {
    // Mathf.Repeat(t, 360): t - floor(t / 360) * 360.
    let t = to - from;
    let mut d = (t - (t / 360.0).floor() * 360.0).clamp(0.0, 360.0);
    if d > 180.0 {
        d -= 360.0;
    }
    d
}

/// MoveTowards on a float, Position or Vector2, as Unity writes it.
pub(super) fn move_towards(kind: PinKind, from: &Value, to: &Value, most: f32) -> Value {
    fn vector<const N: usize>(from: [f32; N], to: [f32; N], most: f32) -> [f32; N] {
        let mut d = [0.0; N];
        for i in 0..N {
            d[i] = to[i] - from[i];
        }
        let sq: f32 = d.iter().map(|x| x * x).sum();
        if sq == 0.0 || (most >= 0.0 && sq <= most * most) {
            return to;
        }
        let dist = sq.sqrt();
        let mut out = from;
        for i in 0..N {
            out[i] = from[i] + d[i] / dist * most;
        }
        out
    }
    match kind {
        PinKind::Position => Value::Position(vector(from.position(), to.position(), most)),
        PinKind::Vector2 => Value::Vector2(vector(from.vector2(), to.vector2(), most)),
        _ => {
            let (a, b) = (from.number(), to.number());
            Value::Number(if (b - a).abs() <= most {
                b
            } else {
                a + if b - a >= 0.0 { most } else { -most }
            })
        }
    }
}

/// Length of, Direction of and Dot on a Position or Vector2.
pub(super) fn vector(op: Op, kind: PinKind, a: &Value, b: &Value) -> Value {
    let (av, bv): (Vec<f32>, Vec<f32>) = if kind == PinKind::Vector2 {
        (a.vector2().to_vec(), b.vector2().to_vec())
    } else {
        (a.position().to_vec(), b.position().to_vec())
    };
    let length = av.iter().map(|x| x * x).sum::<f32>().sqrt();
    match op {
        Op::VectorLength => Value::Number(length),
        Op::Dot => Value::Number(av.iter().zip(&bv).map(|(x, y)| x * y).sum()),
        _ => {
            // Unity: zero when the length is 1e-5 or less.
            let unit: Vec<f32> = if length > 1e-5 {
                av.iter().map(|x| x / length).collect()
            } else {
                vec![0.0; av.len()]
            };
            if kind == PinKind::Vector2 {
                Value::Vector2([unit[0], unit[1]])
            } else {
                Value::Position([unit[0], unit[1], unit[2]])
            }
        }
    }
}

/// Vector2 and Color + and -, and their == (Unity's is a near match).
pub(super) fn add_sub(op: Op, kind: PinKind, a: &Value, b: &Value) -> Option<Value> {
    let sign = if op == Op::Add { 1.0 } else { -1.0 };
    match kind {
        PinKind::Vector2 => Some(Value::Vector2(
            (Vec2::from(a.vector2()) + Vec2::from(b.vector2()) * sign).to_array(),
        )),
        PinKind::Color => Some(Value::Color(
            (Vec4::from(a.color()) + Vec4::from(b.color()) * sign).to_array(),
        )),
        _ => None,
    }
}

/// Unity's `==` on Vector2 and Color: closer than about 0.00001.
pub(super) fn near(kind: PinKind, a: &Value, b: &Value) -> Option<bool> {
    match kind {
        PinKind::Vector2 => Some(
            (Vec2::from(a.vector2()) - Vec2::from(b.vector2())).length_squared() < 9.999_999_4e-11,
        ),
        PinKind::Color => {
            Some((Vec4::from(a.color()) - Vec4::from(b.color())).length_squared() < 9.999_999_4e-11)
        }
        PinKind::Rotation => Some(crate::rotation::same(a.rotation(), b.rotation())),
        _ => None,
    }
}

/// Part of text: .NET's Substring, with its exception.
pub(super) fn substring(t: &str, start: i32, len: i32) -> Result<String, String> {
    // .NET counts UTF-16 units; letters outside the basic set count twice.
    let units: Vec<u16> = t.encode_utf16().collect();
    let n = units.len() as i64;
    let (s, l) = (i64::from(start), i64::from(len));
    if s < 0 || l < 0 || s + l > n {
        return Err(format!(
            "the text has {n} letters, so Start {start} and Length {len} go past it. C# stops here too (ArgumentOutOfRangeException)."
        ));
    }
    Ok(String::from_utf16_lossy(
        &units[s as usize..(s + l) as usize],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_takes_a_half_to_the_even_number_as_unity_does() {
        assert_eq!(mathf_float(Op::Round, 2.5, 0.0), Value::Number(2.0));
        assert_eq!(mathf_float(Op::Round, 3.5, 0.0), Value::Number(4.0));
        assert_eq!(mathf_float(Op::RoundToInt, -2.5, 0.0), Value::Int(-2));
        assert_eq!(mathf_float(Op::FloorToInt, -2.1, 0.0), Value::Int(-3));
        assert_eq!(mathf_float(Op::Ceil, -2.7, 0.0), Value::Number(-2.0));
    }

    #[test]
    fn clamp_and_abs_on_ints() {
        let ints = |v: &[i32]| v.iter().map(|n| Value::Int(*n)).collect::<Vec<_>>();
        assert_eq!(
            mathf_same(Op::Clamp, PinKind::Int, &ints(&[12, 0, 10])),
            Ok(Value::Int(10))
        );
        assert!(mathf_same(Op::Abs, PinKind::Int, &ints(&[i32::MIN])).is_err());
    }

    #[test]
    fn lerp_keeps_t_between_0_and_1() {
        let v = lerp(
            PinKind::Number,
            &Value::Number(0.0),
            &Value::Number(10.0),
            2.0,
        );
        assert_eq!(v, Value::Number(10.0));
    }

    #[test]
    fn move_towards_angle_goes_the_short_way() {
        // Unity: MoveTowardsAngle(350, 10, 5) is 355, (10, 350, 5) is 5.
        assert!((move_towards_angle(350.0, 10.0, 5.0) - 355.0).abs() < 1e-4);
        assert!((move_towards_angle(10.0, 350.0, 5.0) - 5.0).abs() < 1e-4);
        assert_eq!(move_towards_angle(10.0, 12.0, 5.0), 12.0);
        assert!((move_towards_angle(0.0, 180.0, 5.0) - 5.0).abs() < 1e-4);
    }

    #[test]
    fn move_towards_stops_on_the_target() {
        let v = move_towards(
            PinKind::Position,
            &Value::Position([0.0; 3]),
            &Value::Position([0.0, 0.0, 1.0]),
            5.0,
        );
        assert_eq!(v, Value::Position([0.0, 0.0, 1.0]));
    }

    #[test]
    fn substring_past_the_end_is_csharps_error() {
        assert_eq!(substring("Hello", 1, 3), Ok("ell".into()));
        assert!(substring("Hello", 3, 5).is_err());
    }
}
