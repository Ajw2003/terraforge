//! Keys, the mouse, axes and buttons while playing, as Unity's `Input` class
//! reads them: `Input.GetKey`, `GetKeyDown`, `GetMouseButton`,
//! `mousePosition`, `GetAxis("Horizontal")`, `GetButton("Jump")`.
//! docs/LOGIC.md, "Keys and the mouse".

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tf_core::glam::Vec2;

use crate::check::Issue;
use crate::node::Behaviour;
use crate::run::KeyChange;
use crate::vocab::Op;

/// Unity's Input Manager: an axis moves 3 units a second toward its keys
/// (sensitivity) and back to 0 (gravity), and jumps to 0 when turned round.
pub const AXIS_SPEED: f32 = 3.0;
/// "Mouse X" and "Mouse Y" are the mouse's movement in pixels times this, and
/// "Mouse ScrollWheel" the wheel's notches times this, as Unity's defaults.
pub const MOUSE_AXIS: f32 = 0.1;

/// A gamepad stick reads 0 until it is pushed this far, as Unity's default
/// joystick axes' dead zone.
pub const DEAD_ZONE: f32 = 0.19;

/// Unity's named axes, and the gamepad's sticks and triggers, for the Axis
/// box's picker.
pub const AXES: [&str; 11] = [
    "Horizontal",
    "Vertical",
    "Mouse X",
    "Mouse Y",
    "Mouse ScrollWheel",
    "Pad Left X",
    "Pad Left Y",
    "Pad Right X",
    "Pad Right Y",
    "Pad Left Trigger",
    "Pad Right Trigger",
];

/// Unity's default input buttons and their keys, for Is input button held.
/// The gamepad buttons are Unity's defaults too: joystick buttons 0 to 3
/// are the pad's A, B, X and Y.
pub const BUTTONS: [(&str, &[&str]); 6] = [
    ("Jump", &["space", "pady"]),
    ("Fire1", &["mouse0", "control", "pada"]),
    ("Fire2", &["mouse1", "alt", "padb"]),
    ("Fire3", &["mouse2", "shift", "padx"]),
    ("Submit", &["enter", "space", "pada"]),
    ("Cancel", &["escape", "padb"]),
];

/// The gamepad's buttons as keys, in Unity's joystick button order (an Xbox
/// pad's layout: A is button 0), then the triggers and the D-pad, which
/// Unity has no button numbers for.
pub const PAD_BUTTONS: [&str; 16] = [
    "Pad A",
    "Pad B",
    "Pad X",
    "Pad Y",
    "Pad LB",
    "Pad RB",
    "Pad Back",
    "Pad Start",
    "Pad Left Stick",
    "Pad Right Stick",
    "Pad LT",
    "Pad RT",
    "Pad Up",
    "Pad Down",
    "Pad Left",
    "Pad Right",
];

/// One of your own controls, as an entry in Unity's Input Manager: a name
/// and the keys that press it. With keys in `negative` too it is also an
/// axis from -1 to 1, eased like Horizontal. One named like a default
/// button (Jump) takes that button's place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Control {
    pub name: String,
    /// Unity's positive button: the keys that press it, or push the axis to 1.
    pub keys: Vec<String>,
    /// Unity's negative button: the keys that push the axis to -1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub negative: Vec<String>,
}

/// The game's own controls, saved with the scene's rules.
pub type Controls = Vec<Control>;

/// Key names typed in a row of the Controls section: "Space, Mouse0".
pub fn split_keys(text: &str) -> Vec<String> {
    text.split([',', ';'])
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Keys a box can name, as Terra Forge writes them, for the key picker.
pub const KEYS: [&str; 77] = [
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
    "Pad A",
    "Pad B",
    "Pad X",
    "Pad Y",
    "Pad LB",
    "Pad RB",
    "Pad Back",
    "Pad Start",
    "Pad Left Stick",
    "Pad Right Stick",
    "Pad LT",
    "Pad RT",
    "Pad Up",
    "Pad Down",
    "Pad Left",
    "Pad Right",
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
    // Unity's KeyCode.JoystickButton0 is the pad's A, and so on.
    if let Some(i) = k
        .strip_prefix("joystickbutton")
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|i| *i < 10)
    {
        return key(PAD_BUTTONS[i]);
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
    if let Some(i) = PAD_BUTTONS[..10].iter().position(|p| key(p) == k) {
        return Some(format!("JoystickButton{i}"));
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

/// The first gamepad's sticks and triggers, from the app each frame: x
/// right and y up, -1 to 1; triggers 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub left: Vec2,
    pub right: Vec2,
    pub left_trigger: f32,
    pub right_trigger: f32,
}

impl Pad {
    /// [left x, left y, right x, right y, left trigger, right trigger], for C#.
    pub fn to_array(self) -> [f32; 6] {
        [
            self.left.x,
            self.left.y,
            self.right.x,
            self.right.y,
            self.left_trigger,
            self.right_trigger,
        ]
    }
}

/// A stick axis with Unity's dead zone.
fn dead(v: f32) -> f32 {
    if v.abs() < DEAD_ZONE {
        0.0
    } else {
        v.clamp(-1.0, 1.0)
    }
}

/// The value further from 0, as Unity's GetAxis picks between two Input
/// Manager entries with one name (keys and a stick).
fn larger(a: f32, b: f32) -> f32 {
    if b.abs() > a.abs() { b } else { a }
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
    /// The first gamepad's sticks and triggers now.
    pub pad: Pad,
    /// Your own controls, and your own axes smoothed, by lower-case name.
    controls: Controls,
    own_axes: BTreeMap<String, f32>,
}

impl InputState {
    /// The game's own controls, from the scene's rules.
    pub fn set_controls(&mut self, controls: &[Control]) {
        self.controls = controls.to_vec();
        self.own_axes.clear();
    }

    pub fn controls(&self) -> &[Control] {
        &self.controls
    }

    fn own(&self, name: &str) -> Option<&Control> {
        let n = axis_name(name);
        self.controls.iter().find(|c| axis_name(&c.name) == n)
    }

    /// The keys of a button: your own control of that name, or one of
    /// Unity's defaults; none for another name.
    fn button_keys(&self, name: &str) -> Vec<String> {
        match self.own(name) {
            Some(c) => c.keys.iter().map(|k| key(k)).collect(),
            None => button_keys(name).iter().map(|k| (*k).to_owned()).collect(),
        }
    }

    /// The app's gamepad this frame.
    pub fn set_pad(&mut self, pad: Pad) {
        self.pad = pad;
    }

    /// The app's mouse this frame. Movement adds up until the next step.
    pub fn point(&mut self, p: Pointer) {
        if let Some(at) = p.position {
            self.position = at;
        }
        self.coming.moved += p.moved;
        self.coming.wheel += p.wheel;
    }

    /// A new step: these keys went down or up since the last one.
    /// Forget which keys went down or up and how far the mouse moved, once
    /// a frame has seen them, so the next frame without a step doesn't see
    /// them again.
    pub fn clear_edges(&mut self) {
        self.down.clear();
        self.up.clear();
        self.moved = Vec2::ZERO;
        self.wheel = 0.0;
    }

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
        let speed = AXIS_SPEED * seconds;
        // Only the keys ease; a stick is read as it is.
        let keys = [self.keys_axis(true), self.keys_axis(false)];
        for (v, target) in self.axes.iter_mut().zip(keys) {
            ease(v, target, speed);
        }
        let own: Vec<(String, f32)> = self
            .controls
            .iter()
            .filter(|c| !c.negative.is_empty())
            .map(|c| (axis_name(&c.name), self.axis_raw(&c.name)))
            .collect();
        for (name, target) in own {
            ease(self.own_axes.entry(name).or_default(), target, speed);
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
        if let Some(c) = self.own(name).filter(|c| !c.negative.is_empty()) {
            let on = |ks: &[String]| ks.iter().any(|k| self.held.contains(&key(k)));
            return f32::from(u8::from(on(&c.keys))) - f32::from(u8::from(on(&c.negative)));
        }
        let p = self.pad;
        match axis_name(name).as_str() {
            "horizontal" => larger(self.keys_axis(true), dead(p.left.x)),
            "vertical" => larger(self.keys_axis(false), dead(p.left.y)),
            "padleftx" => dead(p.left.x),
            "padlefty" => dead(p.left.y),
            "padrightx" => dead(p.right.x),
            "padrighty" => dead(p.right.y),
            "padlefttrigger" => p.left_trigger.clamp(0.0, 1.0),
            "padrighttrigger" => p.right_trigger.clamp(0.0, 1.0),
            "mousex" => self.moved.x * MOUSE_AXIS,
            "mousey" => self.moved.y * MOUSE_AXIS,
            "mousescrollwheel" => self.wheel * MOUSE_AXIS,
            _ => 0.0,
        }
    }

    /// `Input.GetAxis`: Horizontal and Vertical ease toward their keys.
    pub fn axis(&self, name: &str) -> f32 {
        let n = axis_name(name);
        if let Some(v) = self.own_axes.get(&n) {
            return *v;
        }
        match n.as_str() {
            "horizontal" => larger(self.axes[0], dead(self.pad.left.x)),
            "vertical" => larger(self.axes[1], dead(self.pad.left.y)),
            _ => self.axis_raw(name),
        }
    }

    /// Horizontal (A and D, Left and Right) or Vertical (S and W, Down and
    /// Up) from the keys alone: -1, 0 or 1.
    fn keys_axis(&self, horizontal: bool) -> f32 {
        let (plus, minus) = if horizontal {
            (["d", "right"], ["a", "left"])
        } else {
            (["w", "up"], ["s", "down"])
        };
        let on = |ks: [&str; 2]| ks.iter().any(|k| self.held.contains(*k));
        f32::from(u8::from(on(plus))) - f32::from(u8::from(on(minus)))
    }

    /// `Input.GetButton`: any of the button's keys is held.
    pub fn button(&self, name: &str) -> bool {
        self.button_keys(name).iter().any(|k| self.held.contains(k))
    }

    pub fn button_down(&self, name: &str) -> bool {
        self.button_keys(name).iter().any(|k| self.down.contains(k))
    }

    pub fn button_up(&self, name: &str) -> bool {
        // Up only when none of its keys is still held, as Unity's.
        !self.button(name) && self.button_keys(name).iter().any(|k| self.up.contains(k))
    }

    /// WASD, the arrows or the left stick as one direction, no longer than 1.
    pub fn move_input(&self) -> Vec2 {
        Vec2::new(self.axis_raw("Horizontal"), self.axis_raw("Vertical")).clamp_length_max(1.0)
    }
}

/// Unity's Input Manager easing: toward the keys, and 0 at once when turned round.
fn ease(v: &mut f32, target: f32, speed: f32) {
    if target != 0.0 && *v != 0.0 && v.signum() != target.signum() {
        *v = 0.0;
    }
    *v = toward(*v, target, speed);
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

/// The axis names a box can pick: Unity's and your own controls with
/// negative keys.
pub fn axis_names(controls: &[Control]) -> Vec<String> {
    let mut out: Vec<String> = AXES.iter().map(|a| (*a).to_owned()).collect();
    for c in controls.iter().filter(|c| !c.negative.is_empty()) {
        if !out.iter().any(|a| axis_name(a) == axis_name(&c.name)) {
            out.push(c.name.trim().to_owned());
        }
    }
    out
}

/// The input button names a box can pick: Unity's and your own controls.
pub fn button_names(controls: &[Control]) -> Vec<String> {
    let mut out: Vec<String> = BUTTONS.iter().map(|(b, _)| (*b).to_owned()).collect();
    for c in controls {
        if !out.iter().any(|b| axis_name(b) == axis_name(&c.name)) {
            out.push(c.name.trim().to_owned());
        }
    }
    out
}

/// A mistake in an Axis or Input button box's name, for Things to fix.
pub fn name_issue(axis: bool, name: &str, controls: &[Control]) -> Option<String> {
    let names = if axis {
        axis_names(controls)
    } else {
        button_names(controls)
    };
    if names.iter().any(|a| axis_name(a) == axis_name(name)) {
        return None;
    }
    let what = if axis { "axis" } else { "input button" };
    Some(format!(
        "There is no {what} called \"{}\". Pick one of {}, or add it under Controls in the Inspector, as in Unity's Input Manager.",
        name.trim(),
        names.join(", ")
    ))
}

/// Axis and Input button boxes whose names neither Unity nor your controls
/// have, and controls with no name, no keys or a name used twice.
pub fn control_issues(b: &Behaviour, controls: &[Control]) -> Vec<Issue> {
    let mut out = Vec::new();
    for n in b.graph.nodes() {
        let axis = matches!(n.kind.op, Op::Axis | Op::AxisRaw);
        let button = matches!(
            n.kind.op,
            Op::IsInputButtonHeld | Op::InputButtonWentDown | Op::InputButtonWentUp
        );
        if !n.kind.name.trim().is_empty()
            && (axis || button)
            && let Some(m) = name_issue(axis, &n.kind.name, controls)
        {
            out.push(Issue {
                node: Some(n.id),
                message: m,
            });
        }
    }
    for (i, c) in controls.iter().enumerate() {
        let message = if c.name.trim().is_empty() {
            Some("A control under Controls needs a name.".to_owned())
        } else if c.keys.is_empty() {
            Some(format!("The control {} needs a key.", c.name.trim()))
        } else if controls[..i]
            .iter()
            .any(|o| axis_name(&o.name) == axis_name(&c.name))
        {
            Some(format!(
                "Two controls are called {}. Rename one: Unity's Input Manager reads the first.",
                c.name.trim()
            ))
        } else {
            None
        };
        if let Some(message) = message {
            out.push(Issue {
                node: None,
                message,
            });
        }
    }
    out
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
        assert!(name_issue(true, "Mouse X", &[]).is_none());
        assert!(
            name_issue(false, "Shoot", &[])
                .unwrap()
                .contains("Jump, Fire1")
        );
    }

    #[test]
    fn your_own_controls_are_buttons_and_axes() {
        let mut i = InputState::default();
        i.set_controls(&[
            Control {
                name: "Shoot".into(),
                keys: vec!["F".into(), "Mouse0".into()],
                negative: vec![],
            },
            Control {
                name: "Throttle".into(),
                keys: vec!["UpArrow".into()],
                negative: vec!["DownArrow".into()],
            },
            Control {
                name: "Jump".into(),
                keys: vec!["J".into()],
                negative: vec![],
            },
        ]);
        let step = 1.0 / 60.0;
        i.begin_step(
            &[
                KeyChange::Pressed("Mouse0".into()),
                KeyChange::Pressed("Up".into()),
                KeyChange::Pressed("Space".into()),
            ],
            step,
        );
        assert!(i.button("shoot") && i.button_down("Shoot"));
        assert_eq!(i.axis_raw("Throttle"), 1.0);
        assert!((i.axis("Throttle") - AXIS_SPEED * step).abs() < 1e-6);
        // Jump is J now, as an edited Input Manager entry.
        assert!(!i.button("Jump"));
        assert!(name_issue(false, "Shoot", i.controls()).is_none());
        assert!(name_issue(true, "Throttle", i.controls()).is_none());
        assert!(name_issue(true, "Shoot", i.controls()).is_some());
        assert_eq!(split_keys(" Space, Mouse0;F ,"), ["Space", "Mouse0", "F"]);
    }

    #[test]
    fn a_gamepad_reads_as_unitys_joystick() {
        let mut i = InputState::default();
        i.set_pad(Pad {
            left: Vec2::new(0.5, 0.1),
            right: Vec2::new(-1.0, 0.0),
            left_trigger: 0.0,
            right_trigger: 0.75,
        });
        i.begin_step(&[KeyChange::Pressed("Pad A".into())], 1.0 / 60.0);
        // A is joystick button 0: Fire1 and Submit, as Unity's defaults.
        assert!(i.button("Fire1") && i.button("Submit") && !i.button("Jump"));
        assert!(i.held("JoystickButton0") && i.held("KeyCode.JoystickButton0"));
        assert_eq!(key_code("Pad Y").as_deref(), Some("JoystickButton3"));
        assert_eq!(key_code("Pad Up"), None);
        // The stick is read at once, past the dead zone; 0.1 is inside it.
        assert_eq!(i.axis("Horizontal"), 0.5);
        assert_eq!(i.axis_raw("Vertical"), 0.0);
        assert_eq!(i.axis("Pad Right X"), -1.0);
        assert_eq!(i.axis("Pad Right Trigger"), 0.75);
        assert_eq!(i.move_input(), Vec2::new(0.5, 0.0));
        // Keys and the stick together: the one further from 0.
        i.begin_step(&[KeyChange::Pressed("A".into())], 1.0 / 60.0);
        assert_eq!(i.axis_raw("Horizontal"), -1.0);
        assert!(name_issue(true, "Pad Left Trigger", &[]).is_none());
    }
}
