//! Unity's `JsonUtility`: one of your structs as JSON text and back, with
//! C#'s field names, the same text the C# scripts write.

use serde_json::Value as Json;

use crate::node::{Behaviour, ThingRef, Value};
use crate::vocab::PinKind;

/// The deepest a struct holds structs, as `defs` allows.
const DEEPEST: usize = 16;

/// `JsonUtility.ToJson(value)`: fields in the order the struct names them.
pub fn to_json(b: &Behaviour, v: &Value) -> String {
    let mut out = String::new();
    write(b, v, &mut out, 0);
    out
}

fn num(out: &mut String, f: f32) {
    // f32's shortest text, as C#'s float.ToString() gives.
    if f.is_finite() {
        out.push_str(&f.to_string());
    } else {
        out.push('0');
    }
}

fn object(out: &mut String, names: &[&str], values: &[f32]) {
    out.push('{');
    for (i, (n, v)) in names.iter().zip(values).enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("\"{n}\":"));
        num(out, *v);
    }
    out.push('}');
}

fn write(b: &Behaviour, v: &Value, out: &mut String, depth: usize) {
    match v {
        Value::Number(f) => num(out, *f),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Double(d) if d.is_finite() => out.push_str(&d.to_string()),
        Value::Double(_) => out.push('0'),
        Value::YesNo(y) => out.push_str(if *y { "true" } else { "false" }),
        Value::Text(t) => out.push_str(&Json::from(t.as_str()).to_string()),
        Value::Char(c) => out.push_str(&Json::from(c.to_string()).to_string()),
        Value::Position(p) => object(out, &["X", "Y", "Z"], p),
        Value::Rotation(q) => object(out, &["X", "Y", "Z", "W"], q),
        Value::Vector2(p) => object(out, &["x", "y"], p),
        Value::Color(c) => object(out, &["r", "g", "b", "a"], c),
        Value::Enum { index, .. } => out.push_str(&index.to_string()),
        Value::Thing(_) => out.push_str("null"),
        Value::List(items) | Value::Array(items) => {
            out.push('[');
            for (i, x) in items.to_vec().iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(b, x, out, depth + 1);
            }
            out.push(']');
        }
        Value::Struct { ty, fields, .. } => {
            out.push('{');
            let def = b.structs.get(usize::from(*ty));
            if depth < DEEPEST {
                for (i, (f, x)) in def
                    .map(|d| d.fields.as_slice())
                    .unwrap_or_default()
                    .iter()
                    .zip(fields)
                    .enumerate()
                {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&Json::from(f.name.trim()).to_string());
                    out.push(':');
                    write(b, x, out, depth + 1);
                }
            }
            out.push('}');
        }
    }
}

/// `JsonUtility.FromJson<T>(text)`: fields the text leaves out keep their
/// `default`, as in Unity. An error for text that isn't JSON.
pub fn from_json(b: &Behaviour, kind: PinKind, text: &str) -> Result<Value, String> {
    let j: Json = serde_json::from_str(text)
        .map_err(|e| format!("this text isn't JSON ({e}), so it can't be turned into a struct"))?;
    Ok(b.label(read(b, kind, &j, 0)))
}

fn read(b: &Behaviour, kind: PinKind, j: &Json, depth: usize) -> Value {
    let f = |j: &Json| j.as_f64().unwrap_or(0.0) as f32;
    let field = |n: &str| j.get(n).map_or(0.0, f);
    let made = || b.default_value(kind);
    match kind {
        PinKind::Number => Value::Number(f(j)),
        PinKind::Int => Value::Int(j.as_f64().unwrap_or(0.0) as i32),
        PinKind::Double => Value::Double(j.as_f64().unwrap_or(0.0)),
        PinKind::YesNo => Value::YesNo(j.as_bool().unwrap_or(false)),
        PinKind::Text => Value::Text(j.as_str().unwrap_or_default().to_owned()),
        PinKind::Char => Value::Char(j.as_str().and_then(|s| s.chars().next()).unwrap_or('\0')),
        PinKind::Position => Value::Position([field("X"), field("Y"), field("Z")]),
        PinKind::Rotation => Value::Rotation([field("X"), field("Y"), field("Z"), field("W")]),
        PinKind::Vector2 => Value::Vector2([field("x"), field("y")]),
        PinKind::Color => Value::Color([field("r"), field("g"), field("b"), field("a")]),
        PinKind::Enum(ty) => Value::Enum {
            ty,
            index: j.as_i64().unwrap_or(0) as i32,
            label: Default::default(),
        },
        PinKind::Thing => Value::Thing(ThingRef::Nobody),
        PinKind::List(e) | PinKind::Array(e) => {
            let items: Vec<Value> = j
                .as_array()
                .filter(|_| depth < DEEPEST)
                .map(|a| a.iter().map(|x| read(b, e.kind(), x, depth + 1)).collect())
                .unwrap_or_default();
            let items = crate::Items::new(e, items);
            if matches!(kind, PinKind::List(_)) {
                Value::List(items)
            } else {
                Value::Array(items)
            }
        }
        PinKind::Struct(ty) => {
            let Value::Struct {
                mut fields, label, ..
            } = made()
            else {
                return made();
            };
            if let (Some(d), true) = (b.structs.get(usize::from(ty)), depth < DEEPEST) {
                for (i, p) in d.fields.iter().enumerate() {
                    if let (Some(x), Some(slot)) = (j.get(p.name.trim()), fields.get_mut(i)) {
                        *slot = read(b, p.kind, x, depth + 1);
                    }
                }
            }
            Value::Struct { ty, fields, label }
        }
        _ => made(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::{Param, StructDef};

    #[test]
    fn a_struct_goes_to_json_and_back() {
        let b = Behaviour {
            structs: vec![StructDef {
                name: "Save".into(),
                fields: vec![
                    Param {
                        name: "level".into(),
                        kind: PinKind::Int,
                    },
                    Param {
                        name: "health".into(),
                        kind: PinKind::Number,
                    },
                    Param {
                        name: "name".into(),
                        kind: PinKind::Text,
                    },
                    Param {
                        name: "at".into(),
                        kind: PinKind::Position,
                    },
                ],
            }],
            ..Behaviour::default()
        };
        let v = b.label(Value::Struct {
            ty: 0,
            fields: vec![
                Value::Int(3),
                Value::Number(0.1),
                Value::Text("Eden \"E\"".into()),
                Value::Position([1.0, 2.5, -3.0]),
            ],
            label: Default::default(),
        });
        let text = to_json(&b, &v);
        assert_eq!(
            text,
            r#"{"level":3,"health":0.1,"name":"Eden \"E\"","at":{"X":1,"Y":2.5,"Z":-3}}"#
        );
        assert_eq!(from_json(&b, PinKind::Struct(0), &text).unwrap(), v);
        // Left out fields keep their default, as Unity's FromJson does.
        let some = from_json(&b, PinKind::Struct(0), r#"{"level":9}"#).unwrap();
        let Value::Struct { fields, .. } = some else {
            panic!()
        };
        assert_eq!(fields[0], Value::Int(9));
        assert_eq!(fields[2], Value::Text(String::new()));
        assert!(from_json(&b, PinKind::Struct(0), "not json").is_err());
    }
}
