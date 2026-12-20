//! Maths and comparing in the types C# has, with C#'s answers: ints wrap
//! round when they get too big and divide without a fraction, an int
//! divided by 0 is an error, a float divided by 0 is Infinity.

use tf_core::glam::Vec3;

use crate::node::Value;
use crate::vocab::{Op, PinKind};

const DIVIDE_BY_ZERO: &str = "an int can't be divided by 0, so C# stops with a DivideByZeroException here. Check for 0 first with If, or make one of them a float to get Infinity.";

/// `a op b` for Add, Take away, Times, Divide and Remainder, worked in `kind`.
pub(super) fn arith(op: Op, kind: PinKind, a: &Value, b: &Value) -> Result<Value, String> {
    Ok(match kind {
        PinKind::Int | PinKind::Char => {
            let (x, y) = (a.int(), b.int());
            Value::Int(match op {
                Op::Add => x.wrapping_add(y),
                Op::Subtract => x.wrapping_sub(y),
                Op::Multiply => x.wrapping_mul(y),
                Op::Divide if y == 0 => return Err(DIVIDE_BY_ZERO.into()),
                Op::Remainder if y == 0 => return Err(DIVIDE_BY_ZERO.into()),
                // int.MinValue / -1 is too big for an int: C# stops too.
                Op::Divide => x.checked_div(y).ok_or(
                    "the answer is too big for an int, so C# stops with an OverflowException here.",
                )?,
                Op::Remainder => x.checked_rem(y).unwrap_or(0),
                _ => 0,
            })
        }
        PinKind::Number => {
            let (x, y) = (a.number(), b.number());
            Value::Number(match op {
                Op::Add => x + y,
                Op::Subtract => x - y,
                Op::Multiply => x * y,
                Op::Divide => x / y,
                Op::Remainder => x % y,
                _ => 0.0,
            })
        }
        PinKind::Double => {
            let (x, y) = (a.double(), b.double());
            Value::Double(match op {
                Op::Add => x + y,
                Op::Subtract => x - y,
                Op::Multiply => x * y,
                Op::Divide => x / y,
                Op::Remainder => x % y,
                _ => 0.0,
            })
        }
        PinKind::Text if op == Op::Add => Value::Text(a.text() + &b.text()),
        PinKind::Position if matches!(op, Op::Add | Op::Subtract) => {
            let (x, y) = (Vec3::from(a.position()), Vec3::from(b.position()));
            Value::Position(if op == Op::Add { x + y } else { x - y }.to_array())
        }
        _ => Value::default_for(kind).unwrap_or(Value::Number(0.0)),
    })
}

/// `a op b` for the comparing boxes, worked in `kind`. Floats are compared
/// exactly, as in C#.
pub(super) fn compare(op: Op, kind: PinKind, a: &Value, b: &Value) -> bool {
    let a = a.cast(kind);
    let b = b.cast(kind);
    let order = match kind {
        PinKind::Int | PinKind::Number | PinKind::Double | PinKind::Char => {
            a.double().partial_cmp(&b.double())
        }
        _ => None,
    };
    use std::cmp::Ordering::*;
    match op {
        Op::IsEqual => order.map_or(a == b, |o| o == Equal),
        Op::IsNotEqual => order.map_or(a != b, |o| o != Equal),
        Op::IsMore => order == Some(Greater),
        Op::IsLess => order == Some(Less),
        Op::AtLeast => matches!(order, Some(Greater | Equal)),
        Op::AtMost => matches!(order, Some(Less | Equal)),
        _ => false,
    }
}

/// int.Parse and float.Parse: an error for text that isn't a number, as in C#.
pub(super) fn parse(op: Op, t: &str) -> Result<Value, String> {
    let t = t.trim();
    let bad = || {
        format!(
            "\"{t}\" isn't a {}, so C# stops with a FormatException here.",
            if op == Op::ReadInt {
                "whole number"
            } else {
                "number"
            }
        )
    };
    if op == Op::ReadInt {
        t.parse::<i32>().map(Value::Int).map_err(|_| bad())
    } else {
        t.parse::<f32>().map(Value::Number).map_err(|_| bad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ints_divide_like_csharp() {
        let v = |n| Value::Int(n);
        assert_eq!(arith(Op::Divide, PinKind::Int, &v(7), &v(2)), Ok(v(3)));
        assert_eq!(arith(Op::Divide, PinKind::Int, &v(-7), &v(2)), Ok(v(-3)));
        assert_eq!(arith(Op::Remainder, PinKind::Int, &v(-7), &v(3)), Ok(v(-1)));
        assert!(arith(Op::Divide, PinKind::Int, &v(1), &v(0)).is_err());
        assert!(arith(Op::Divide, PinKind::Int, &v(i32::MIN), &v(-1)).is_err());
        assert_eq!(
            arith(Op::Add, PinKind::Int, &v(i32::MAX), &v(1)),
            Ok(v(i32::MIN))
        );
    }

    #[test]
    fn floats_divide_by_zero_to_infinity() {
        let r = arith(
            Op::Divide,
            PinKind::Number,
            &Value::Number(1.0),
            &Value::Number(0.0),
        );
        assert_eq!(r, Ok(Value::Number(f32::INFINITY)));
        assert_eq!(
            arith(
                Op::Divide,
                PinKind::Number,
                &Value::Int(7),
                &Value::Number(2.0)
            ),
            Ok(Value::Number(3.5))
        );
    }

    #[test]
    fn text_joins_and_compares() {
        let t = |s: &str| Value::Text(s.into());
        assert_eq!(
            arith(Op::Add, PinKind::Text, &t("Ring "), &Value::Int(3)),
            Ok(t("Ring 3"))
        );
        assert!(compare(Op::IsEqual, PinKind::Text, &t("a"), &t("a")));
        assert!(!compare(
            Op::IsEqual,
            PinKind::Number,
            &Value::Number(0.1),
            &Value::Number(0.1000001)
        ));
        assert!(compare(
            Op::AtLeast,
            PinKind::Number,
            &Value::Int(3),
            &Value::Number(3.0)
        ));
    }

    #[test]
    fn parse_like_csharp() {
        assert_eq!(parse(Op::ReadInt, " 42 "), Ok(Value::Int(42)));
        assert!(parse(Op::ReadInt, "4.5").is_err());
        assert_eq!(parse(Op::ReadFloat, "2.5"), Ok(Value::Number(2.5)));
    }
}
