//! Keys, the mouse, axes and buttons while playing, as Unity's `Input` class
//! reads them: `Input.GetKey`, `GetKeyDown`, `GetMouseButton`,
//! `mousePosition`, `GetAxis("Horizontal")`, `GetButton("Jump")`.
//! docs/LOGIC.md, "Keys and the mouse".

use std::collections::BTreeSet;

use tf_core::glam::Vec2;

use crate::run::KeyChange;

/// Unity's Input Manager: an axis moves 3 units a second toward its keys
/// (sensitivity) and back to 0 (gravity), and jumps to 0 when turned round.
pub const AXIS_SPEED: f32 = 3.0;
/// "Mouse X" and "Mouse Y" are the mouse's movement in pixels times this, and
/// "Mouse ScrollWheel" the wheel's notches times this, as Unity's defaults.
pub const MOUSE_AXIS: f32 = 0.1;

/// Unity's named axes, for the Axis box's picker.
pub const AXES: [&str; 5] = [
    "Horizontal",
    "Vertical",
    "Mouse X",
    "Mouse Y",
    "Mouse ScrollWheel",
];

/// Unity's default input buttons and their keys, for Is input button held.
pub const BUTTONS: [(&str, &[&str]); 6] = [
    ("Jump", &["space"]),
    ("Fire1", &["mouse0", "control"]),
    ("Fire2", &["mouse1", "alt"]),
    ("Fire3", &["mouse2", "shift"]),
    ("Submit", &["enter", "space"]),
    ("Cancel", &["escape"]),
];

/// Keys a box can name, as Terra Forge writes them, for the key picker.
pub const KEYS: [&str; 61] = [
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "Space",
    "Enter",
    "Escape",
    "Tab",
    "Backspace",
    "Up",
    "Down",
    "Left",
    "Right",
    "Shift",
    "Control",
    "Alt",
    "Mouse0",
    "Mouse1",
    "Mouse2",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
];

/// A key's name in one spelling: lower case, with Unity's `KeyCode` names
/// and other common ones taken as Terra Forge's ("Return" is "enter",
/// "UpArrow" is "up", "Alpha1" is "1", "LeftShift" is "shift").
pub fn key(name: &str) -> String {
    let k: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase();
    let k = k.strip_prefix("keycode.").unwrap_or(&k).to_owned();
    if let Some(n) = k.strip_prefix("alpha").filter(|n| n.len() == 1) {
        return n.to_owned();
    }
    match k.as_str() {
        "return" | "keypadenter" => "enter",
        "uparrow" | "arrowup" => "up",
        "downarrow" | "arrowdown" => "down",
        "leftarrow" | "arrowleft" => "left",
        "rightarrow" | "arrowright" => "right",
        "leftshift" | "rightshift" => "shift",
        "leftcontrol" | "rightcontrol" | "ctrl" => "control",
        "leftalt" | "rightalt" => "alt",
        "esc" => "escape",
        "mouseleft" => "mouse0",
        "mouseright" => "mouse1",
        "mousemiddle" => "mouse2",
        _ => return k,
    }
    .to_owned()
}

/// Unity's `KeyCode` for a key, for Show as C#: `KeyCode.Space`. None for a
/// key Unity has no name for, which C# then writes as text.
pub fn key_code(name: &str) -> Option<String> {
    let k = key(name);
    let named = match k.as_str() {
        "enter" => "Return",
        "up" => "UpArrow",
        "down" => "DownArrow",
        "left" => "LeftArrow",
        "right" => "RightArrow",
        "shift" => "LeftShift",
        "control" => "LeftControl",
        "alt" => "LeftAlt",
        "space" => "Space",
        "escape" => "Escape",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "mouse0" => "Mouse0",
        "mouse1" => "Mouse1",
        "mouse2" => "Mouse2",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_owned());
    }
    let mut c = k.chars();
    match (c.next(), c.next()) {
        (Some(d), None) if d.is_ascii_digit() => Some(format!("Alpha{d}")),
        (Some(l), None) if l.is_ascii_lowercase() => Some(l.to_ascii_uppercase().to_string()),
        (Some('f'), Some(_)) if k[1..].parse::<u8>().is_ok_and(|n| (1..=15).contains(&n)) => {
            Some(k.to_uppercase())
        }
        _ => None,
    }
}

/// The mouse this frame, from the app: where it is over the game view, how
/// far it moved and the wheel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    /// Pixels from the bottom left of the game view, as Unity's
    /// `Input.mousePosition`; None leaves it where it was.
    pub position: Option<Vec2>,
    /// Pixels moved, up is positive, as Unity's.
    pub moved: Vec2,
    /// Wheel notches, away from you is positive.
    pub wheel: f32,
}

/// What is held and what changed this step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputState {
    held: BTreeSet<String>,
    down: BTreeSet<String>,
    up: BTreeSet<String>,
    pub position: Vec2,
    /// This step's movement and wheel.
    pub moved: Vec2,
    pub wheel: f32,
    /// Movement and wheel since the last step, handed over at the next one.
    coming: Pointer,
    /// Horizontal and Vertical, smoothed.
    axes: [f32; 2],
}

impl InputState {
    /// The app's mouse this frame. Movement adds up until the next step.
    pub fn point(&mut self, p: Pointer) {
        if let Some(at) = p.position {
            self.position = at;
        }
        self.coming.moved += p.moved;
        self.coming.wheel += p.wheel;
    }

    /// A new step: these keys went down or up since the last one.
    pub fn begin_step(&mut self, changes: &[KeyChange], seconds: f32) {
        self.down.clear();
        self.up.clear();
        for c in changes {
            match c {
                KeyChange::Pressed(n) => {
                    let k = key(n);
                    self.down.insert(k.clone());
                    self.held.insert(k);
                }
                KeyChange::Released(n) => {
                    let k = key(n);
                    self.up.insert(k.clone());
                    self.held.remove(&k);
                }
            }
        }
        self.moved = std::mem::take(&mut self.coming.moved);
        self.wheel = std::mem::take(&mut self.coming.wheel);
        for (i, name) in ["Horizontal", "Vertical"].into_iter().enumerate() {
            let target = self.axis_raw(name);
            let v = &mut self.axes[i];
            if target != 0.0 {
                if *v != 0.0 && v.signum() != target.signum() {
                    *v = 0.0;
                }
                *v = toward(*v, target, AXIS_SPEED * seconds);
            } else {
                *v = toward(*v, 0.0, AXIS_SPEED * seconds);
            }
        }
    }

    /// `Input.GetKey`: held now.
    pub fn held(&self, name: &str) -> bool {
        self.held.contains(&key(name))
    }

    /// `Input.GetKeyDown`: went down this step.
    pub fn went_down(&self, name: &str) -> bool {
        self.down.contains(&key(name))
    }

    /// `Input.GetKeyUp`: came up this step.
    pub fn went_up(&self, name: &str) -> bool {
        self.up.contains(&key(name))
    }

    /// `Input.GetMouseButton(0)`: 0 left, 1 right, 2 middle.
    pub fn mouse_held(&self, button: i32) -> bool {
        self.held(&format!("mouse{button}"))
    }

    /// `Input.GetAxisRaw`: -1, 0 or 1 for keys, unsmoothed for the mouse.
    pub fn axis_raw(&self, name: &str) -> f32 {
        let keys = |plus: [&str; 2], minus: [&str; 2]| {
            let on = |ks: [&str; 2]| ks.iter().any(|k| self.held.contains(*k));
            f32::from(u8::from(on(plus))) - f32::from(u8::from(on(minus)))
        };
        match axis_name(name).as_str() {
            "horizontal" => keys(["d", "right"], ["a", "left"]),
            "vertical" => keys(["w", "up"], ["s", "down"]),
            "mousex" => self.moved.x * MOUSE_AXIS,
            "mousey" => self.moved.y * MOUSE_AXIS,
            "mousescrollwheel" => self.wheel * MOUSE_AXIS,
            _ => 0.0,
        }
    }

    /// `Input.GetAxis`: Horizontal and Vertical ease toward their keys.
    pub fn axis(&self, name: &str) -> f32 {
        match axis_name(name).as_str() {
            "horizontal" => self.axes[0],
            "vertical" => self.axes[1],
            _ => self.axis_raw(name),
        }
    }

    /// `Input.GetButton`: any of the button's keys is held.
    pub fn button(&self, name: &str) -> bool {
        button_keys(name).iter().any(|k| self.held.contains(*k))
    }

    pub fn button_down(&self, name: &str) -> bool {
        button_keys(name).iter().any(|k| self.down.contains(*k))
    }

    pub fn button_up(&self, name: &str) -> bool {
        // Up only when none of its keys is still held, as Unity's.
        !self.button(name) && button_keys(name).iter().any(|k| self.up.contains(*k))
    }

    /// WASD or the arrows as one direction, no longer than 1.
    pub fn move_input(&self) -> Vec2 {
        Vec2::new(self.axis_raw("Horizontal"), self.axis_raw("Vertical")).normalize_or_zero()
    }
}

fn toward(from: f32, to: f32, step: f32) -> f32 {
    if (to - from).abs() <= step {
        to
    } else {
        from + step * (to - from).signum()
    }
}

fn axis_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
}

/// The keys of one of Unity's default buttons; none for another name.
pub fn button_keys(name: &str) -> &'static [&'static str] {
    BUTTONS
        .iter()
        .find(|(b, _)| b.eq_ignore_ascii_case(name.trim()))
        .map_or(&[], |(_, k)| k)
}

/// A mistake in an Axis or Input button box's name, for Things to fix.
pub fn name_issue(axis: bool, name: &str) -> Option<String> {
    if axis {
        if AXES.iter().any(|a| axis_name(a) == axis_name(name)) {
            return None;
        }
        return Some(format!(
            "There is no axis called \"{}\". Pick one of {}, as in Unity's Input Manager.",
            name.trim(),
            AXES.join(", ")
        ));
    }
    if !button_keys(name).is_empty() {
        return None;
    }
    let names: Vec<&str> = BUTTONS.iter().map(|(b, _)| *b).collect();
    Some(format!(
        "There is no input button called \"{}\". Pick one of {}, as in Unity's Input Manager.",
        name.trim(),
        names.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unity_and_terra_forge_key_names_are_one_key() {
        for (a, b) in [
            ("Return", "Enter"),
            ("UpArrow", "Up"),
            ("Alpha1", "1"),
            ("KeyCode.Space", "space"),
            ("LeftShift", "Shift"),
            ("Mouse Left", "Mouse0"),
        ] {
            assert_eq!(key(a), key(b), "{a} {b}");
        }
        assert_eq!(key_code("Enter").as_deref(), Some("Return"));
        assert_eq!(key_code("e").as_deref(), Some("E"));
        assert_eq!(key_code("7").as_deref(), Some("Alpha7"));
        assert_eq!(key_code("F5").as_deref(), Some("F5"));
        assert_eq!(key_code("Semicolon"), None);
    }

    #[test]
    fn an_axis_eases_toward_its_keys_and_snaps_when_turned_round() {
        let mut i = InputState::default();
        let step = 1.0 / 60.0;
        i.begin_step(&[KeyChange::Pressed("D".into())], step);
        assert!((i.axis("Horizontal") - 0.05).abs() < 1e-5);
        assert_eq!(i.axis_raw("Horizontal"), 1.0);
        for _ in 0..30 {
            i.begin_step(&[], step);
        }
        assert_eq!(i.axis("Horizontal"), 1.0);
        // Turned round: back to 0 at once, then toward -1.
        i.begin_step(
            &[
                KeyChange::Released("D".into()),
                KeyChange::Pressed("A".into()),
            ],
            step,
        );
        assert!((i.axis("Horizontal") + 0.05).abs() < 1e-5);
        assert!(i.went_down("a") && i.went_up("D") && i.held("A"));
        i.begin_step(&[KeyChange::Released("A".into())], step);
        assert!(!i.held("A"));
    }

    #[test]
    fn buttons_and_the_mouse_read_as_unitys() {
        let mut i = InputState::default();
        i.point(Pointer {
            position: Some(Vec2::new(100.0, 50.0)),
            moved: Vec2::new(4.0, -2.0),
            wheel: 1.0,
        });
        i.begin_step(&[KeyChange::Pressed("Mouse0".into())], 1.0 / 60.0);
        assert!(i.button("Fire1") && i.button_down("fire1") && i.mouse_held(0));
        assert_eq!(i.axis("Mouse X"), 0.4);
        assert_eq!(i.axis("Mouse ScrollWheel"), 0.1);
        assert_eq!(i.position, Vec2::new(100.0, 50.0));
        // Movement is this step's only.
        i.begin_step(&[KeyChange::Released("Mouse0".into())], 1.0 / 60.0);
        assert_eq!(i.moved, Vec2::ZERO);
        assert!(i.button_up("Fire1") && !i.button("Fire1"));
        assert!(name_issue(true, "Mouse X").is_none());
        assert!(name_issue(false, "Shoot").unwrap().contains("Jump, Fire1"));
    }
}
