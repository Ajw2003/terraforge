//! Show as C# for the Phones shelf. A phone's values are read with
//! `Phone(1).Tilt...`, as in `scripting/TerraForge.Scripting/Phones.cs`.

use tf_graph::{NodeId, OutPin};

use super::{Writer, string};
use crate::vocab::Op;

/// An event method's parameters, and the one an `if` checks the box's name
/// against.
pub(super) fn params(op: Op) -> (&'static str, Option<&'static str>) {
    match op {
        Op::PhoneSwung => ("int phone, float strength", None),
        Op::PhoneThrows => ("int phone, float power, float angle, float aim", None),
        Op::PhoneButtonPressed | Op::PhoneButtonReleased => {
            ("int phone, string button", Some("button"))
        }
        _ => ("int phone", None),
    }
}

/// The parameter an event's output pin is in C#.
pub(super) fn event_value(op: Op, pin: usize) -> String {
    match (op, pin) {
        (Op::PhoneSwung, 2) => "strength",
        (Op::PhoneThrows, 2) => "power",
        (Op::PhoneThrows, 3) => "angle",
        (Op::PhoneThrows, 4) => "aim",
        _ => "phone",
    }
    .into()
}

/// A Phones value box as C#.
pub(super) fn value(w: &Writer<'_>, event: NodeId, from: OutPin) -> String {
    let Some(src) = w.graph.node(from.node) else {
        return "default".into();
    };
    let k = &src.kind;
    let a = |p| w.expr(event, from.node, p);
    if k.op == Op::PhonesJoined {
        return "PhonesJoined".into();
    }
    let phone = format!("Phone({})", a(0));
    match (k.op, from.pin) {
        (Op::PhoneTilt, 0) => format!("{phone}.TiltMove({})", a(1)),
        (Op::PhoneTilt, 1) => format!("{phone}.LeftRight"),
        (Op::PhoneTilt, _) => format!("{phone}.AwayToward"),
        (Op::PhoneTwist, _) => format!("{phone}.Twist"),
        (Op::PhoneTurn, 0) => format!("{phone}.Turn"),
        (Op::PhoneTurn, _) => format!("{phone}.TurnDegrees"),
        (Op::PhonePointer, 0) => format!("{phone}.PointerX"),
        (Op::PhonePointer, _) => format!("{phone}.PointerY"),
        (Op::PhoneSwingSpeed, 0) => format!("{phone}.SwingSpeed"),
        (Op::PhoneSwingSpeed, _) => format!("{phone}.Swinging"),
        (Op::PhoneStick, 0) => format!("{phone}.StickMove({})", a(1)),
        (Op::PhoneStick, 1) => format!("{phone}.StickX"),
        (Op::PhoneStick, _) => format!("{phone}.StickY"),
        (Op::PhoneButtonHeld, _) => format!("{phone}.Held({})", string(k.name.trim())),
        (Op::PhoneJoined, _) => format!("{phone}.Joined"),
        _ => "default".into(),
    }
}
