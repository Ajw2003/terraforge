//! Drop Motion's `/game` feed: what the runtime sends (one JSON message per
//! event) and what a game sends back. The messages are in Drop Motion's
//! `docs/4-systems/GameFeed.md`.

use serde_json::Value;

/// The most phones Drop Motion seats.
pub const SEATS: usize = 8;

/// One message from the runtime.
#[derive(Clone, Debug, PartialEq)]
pub enum FeedMessage {
    /// The first message: the seats already in use and their names.
    Hello {
        players: Vec<usize>,
        names: Vec<String>,
    },
    Joined {
        seat: usize,
        name: String,
    },
    Left {
        seat: usize,
    },
    /// A motion reading: acceleration in g with gravity, spin in degrees a
    /// second, the phone's turn when the page sends it. All in the phone's
    /// own frame.
    Motion {
        seat: usize,
        accel: [f32; 3],
        gyro: [f32; 3],
        quat: Option<[f32; 4]>,
    },
    /// The buttons (one bit each, see [`BUTTONS`]) and both sticks, -1 to 1.
    Pad {
        seat: usize,
        buttons: u32,
        sticks: [f32; 4],
    },
}

/// The phone's buttons by bit, in the wire order of Drop Motion's
/// `controller/js/gamepad-state.js`, with the names the Logic graph shows.
pub const BUTTONS: [&str; 18] = [
    "A", "B", "X", "Y", "LB", "RB", "Select", "Start", "Home", "LS", "RS", "Up", "Down", "Left",
    "Right", "LT", "RT", "Centre",
];

/// The bit for a button name ("A", "select"), ignoring case.
pub fn button_bit(name: &str) -> Option<u32> {
    let name = name.trim();
    BUTTONS
        .iter()
        .position(|b| b.eq_ignore_ascii_case(name))
        .map(|i| 1 << i)
}

/// Buttons that make the way the phone is held straight ahead: Select, and
/// Centre on the Wii layout. The same as Drop Motion's samples.
pub const RECENTRE_BUTTONS: u32 = (1 << 6) | (1 << 17);

/// Buttons held for a throw: A or B, as in the stone sample.
pub const THROW_BUTTONS: u32 = 1 | (1 << 1);

fn seat(v: &Value) -> Option<usize> {
    let s = v.get("slot")?.as_u64()? as usize;
    (s < SEATS).then_some(s)
}

fn numbers<const N: usize>(v: Option<&Value>) -> Option<[f32; N]> {
    let list = v?.as_array()?;
    if list.len() != N {
        return None;
    }
    let mut out = [0.0; N];
    for (o, x) in out.iter_mut().zip(list) {
        let n = x.as_f64()? as f32;
        if !n.is_finite() {
            return None;
        }
        *o = n;
    }
    Some(out)
}

/// Read one message. Anything else, or anything out of range, is `None`.
pub fn parse(text: &str) -> Option<FeedMessage> {
    let v: Value = serde_json::from_str(text).ok()?;
    match v.get("type")?.as_str()? {
        "HELLO" => {
            let players = v
                .get("players")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_u64)
                        .map(|s| s as usize)
                        .filter(|s| *s < SEATS)
                        .collect()
                })
                .unwrap_or_default();
            let names = v
                .get("names")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|n| n.as_str().unwrap_or("").to_owned())
                        .collect()
                })
                .unwrap_or_default();
            Some(FeedMessage::Hello { players, names })
        }
        "PLAYER_JOINED" => Some(FeedMessage::Joined {
            seat: seat(&v)?,
            name: v
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        }),
        "PLAYER_LEFT" => Some(FeedMessage::Left { seat: seat(&v)? }),
        "MOTION" => Some(FeedMessage::Motion {
            seat: seat(&v)?,
            accel: numbers(v.get("accel"))?,
            gyro: numbers(v.get("gyro"))?,
            quat: numbers(v.get("quat")),
        }),
        "PAD" => Some(FeedMessage::Pad {
            seat: seat(&v)?,
            buttons: v.get("buttons")?.as_u64()? as u32,
            sticks: numbers(v.get("sticks")).unwrap_or([0.0; 4]),
        }),
        _ => None,
    }
}

/// A buzz for one phone: strength 0 to 1, for up to two seconds.
pub fn rumble(seat: usize, strength: f32, seconds: f32) -> String {
    let strength = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ms = if seconds.is_finite() {
        (seconds * 1000.0).round().clamp(0.0, 2000.0) as u32
    } else {
        0
    };
    format!("{{\"type\":\"RUMBLE\",\"slot\":{seat},\"strength\":{strength},\"ms\":{ms}}}")
}

/// A motion message for pretend phones and tests, in the phone's frame.
pub fn motion_json(seat: usize, accel: [f32; 3], gyro: [f32; 3], quat: [f32; 4]) -> String {
    format!(
        "{{\"type\":\"MOTION\",\"slot\":{seat},\"seq\":0,\"ts\":0,\"accel\":[{},{},{}],\"gyro\":[{},{},{}],\"quat\":[{},{},{},{}]}}",
        accel[0], accel[1], accel[2], gyro[0], gyro[1], gyro[2], quat[0], quat[1], quat[2], quat[3]
    )
}
