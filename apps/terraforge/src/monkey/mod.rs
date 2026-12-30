//! The app tester: presses TerraForge's real buttons, sliders, text boxes
//! and keys in random orders, many times over, and stops at the first
//! crash. Then it cuts the steps down to the shortest list that still
//! crashes and prints it, ready to save as a test.
//!
//! It finds every control by itself, from the accessibility tree that egui
//! builds each frame (the same one screen readers use), so a new panel or
//! button is tested as soon as it is drawn. Features add only what the
//! tester can't find on its own, in [`plan`]: ready-made starting states
//! (a rigged character, a model, a lake...), checks that must hold after
//! every step, and controls never to press.
//!
//! How to run it, and how to add a feature: docs/TESTING.md.
//!
//! Nothing here is built into the app; the whole module is `cfg(test)`.

pub mod plan;
mod rng;
mod run;
#[cfg(test)]
mod tests;

use eframe::egui;
use egui::accesskit::{self, Action, ActionData, ActionRequest, NodeId, Role, TreeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;

/// One thing a person could do. Written as one line of text, so a list of
/// steps can be printed, saved in a file and replayed.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Start from a ready-made state named in [`plan`].
    Setup(String),
    /// Click a control.
    Click(Widget),
    /// Right-click a control, to open its right-click menu.
    RightClick(Widget),
    /// Set a slider or number box.
    Set(Widget, f64),
    /// Type into a text box (replacing what is there).
    Type(Widget, String),
    /// Press a key, such as `ctrl+z`, `space` or `copy`.
    Key(String),
    /// Let some frames pass (playback, autosave, things that take time).
    Wait(u32),
}

/// A control, found again by its kind, its words and which one it is
/// among controls with the same kind and words (counting from 1).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Widget {
    pub role: String,
    pub label: String,
    pub nth: usize,
}

impl fmt::Display for Widget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.role, quote(&self.label))?;
        if self.nth > 1 {
            write!(f, " #{}", self.nth)?;
        }
        Ok(())
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::Setup(name) => write!(f, "setup {}", quote(name)),
            Step::Click(w) => write!(f, "click {w}"),
            Step::RightClick(w) => write!(f, "rightclick {w}"),
            Step::Set(w, v) => write!(f, "set {w} {v}"),
            Step::Type(w, text) => write!(f, "type {w} {}", quote(text)),
            Step::Key(k) => write!(f, "key {k}"),
            Step::Wait(n) => write!(f, "wait {n}"),
        }
    }
}

fn quote(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Split a step line into words; "quoted words" stay together.
fn words(line: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '"' {
            chars.next();
            let mut w = String::new();
            loop {
                match chars.next() {
                    None => return Err(format!("no closing quote in: {line}")),
                    Some('"') => break,
                    Some('\\') => match chars.next() {
                        Some('n') => w.push('\n'),
                        Some(c) => w.push(c),
                        None => return Err(format!("ends in \\: {line}")),
                    },
                    Some(c) => w.push(c),
                }
            }
            out.push(w);
        } else {
            let mut w = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                w.push(c);
                chars.next();
            }
            out.push(w);
        }
    }
    Ok(out)
}

impl std::str::FromStr for Step {
    type Err = String;

    fn from_str(line: &str) -> Result<Self, String> {
        let w = words(line)?;
        let bad = || format!("can't read the step: {line}");
        let widget = |rest: &[String]| -> Result<(Widget, usize), String> {
            let role = rest.first().ok_or_else(bad)?.clone();
            let label = rest.get(1).ok_or_else(bad)?.clone();
            let (nth, used) = match rest.get(2).and_then(|s| s.strip_prefix('#')) {
                Some(n) => (n.parse().map_err(|_| bad())?, 3),
                None => (1, 2),
            };
            Ok((Widget { role, label, nth }, used))
        };
        match w.first().map(String::as_str) {
            Some("setup") => Ok(Step::Setup(w.get(1).ok_or_else(bad)?.clone())),
            Some("click") => Ok(Step::Click(widget(&w[1..])?.0)),
            Some("rightclick") => Ok(Step::RightClick(widget(&w[1..])?.0)),
            Some("set") => {
                let (wd, used) = widget(&w[1..])?;
                let v = w.get(1 + used).ok_or_else(bad)?;
                Ok(Step::Set(wd, v.parse().map_err(|_| bad())?))
            }
            Some("type") => {
                let (wd, used) = widget(&w[1..])?;
                Ok(Step::Type(wd, w.get(1 + used).ok_or_else(bad)?.clone()))
            }
            Some("key") => Ok(Step::Key(w.get(1).ok_or_else(bad)?.clone())),
            Some("wait") => Ok(Step::Wait(
                w.get(1).ok_or_else(bad)?.parse().map_err(|_| bad())?,
            )),
            _ => Err(bad()),
        }
    }
}

/// Read a list of steps: one per line, `#` starts a comment.
pub fn parse_steps(text: &str) -> Result<Vec<Step>, String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::parse)
        .collect()
}

/// A control seen in the last frame.
#[derive(Clone, Debug)]
pub struct Seen {
    pub id: NodeId,
    pub widget: Widget,
    pub click: bool,
    /// Where it is on screen, for a right-click.
    pub rect: Option<egui::Rect>,
    /// A slider or number box: (lowest, highest) if it has them.
    pub number: Option<(Option<f64>, Option<f64>)>,
    pub text: bool,
}

/// What the app under test is: an eframe app and the plan for it.
pub trait Target: eframe::App + Sized + 'static {
    /// A new app, with its files kept in `dir`.
    fn start(dir: &std::path::Path) -> Self;
    fn plan() -> &'static plan::Plan<Self>;
    /// Called before a setup in the middle of a run, to leave anything a
    /// person would have to leave first to get there (such as playing).
    fn before_setup(&mut self) {}
}

/// Runs an app with no window: feeds it input and reads back the controls.
pub struct Harness<A: Target> {
    pub app: A,
    ctx: egui::Context,
    frame: eframe::Frame,
    time: f64,
    screen: egui::Rect,
    seen: Vec<Seen>,
    clipboard: String,
    modifiers: egui::Modifiers,
    pub frames: u64,
    /// The last frame's drawing and the pictures it uses, for a picture of
    /// the window as it is (guide step pictures).
    shapes: Vec<egui::epaint::ClippedShape>,
    pixels_per_point: f32,
    textures: crate::scene_groups::picture::Textures,
}

impl<A: Target> Harness<A> {
    pub fn new(dir: &std::path::Path) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let plan = A::plan();
        let mut h = Self {
            app: A::start(dir),
            ctx,
            frame: eframe::Frame::_new_kittest(),
            time: 0.0,
            screen: egui::Rect::from_min_size(egui::Pos2::ZERO, plan.screen),
            seen: Vec::new(),
            clipboard: String::new(),
            modifiers: egui::Modifiers::NONE,
            frames: 0,
            shapes: Vec::new(),
            pixels_per_point: 1.0,
            textures: Default::default(),
        };
        // Two frames: egui lays out on the first and settles on the second.
        h.run_frame(Vec::new(), egui::Modifiers::NONE);
        h.run_frame(Vec::new(), egui::Modifiers::NONE);
        h
    }

    /// Call something that needs egui's context (as a button press does),
    /// then let a frame pass.
    pub fn run_with_ctx(&mut self, f: impl FnOnce(&mut A, &egui::Context)) {
        f(&mut self.app, &self.ctx);
        self.run_frame(Vec::new(), egui::Modifiers::NONE);
    }

    /// Type into a text box as a person does, one more letter each frame,
    /// focusing it once at the start. Unlike [`Step::Type`], the app sees
    /// every letter, so a box that loses focus while being typed in shows
    /// here: the rest of the letters go nowhere, or somewhere else. False
    /// if the box isn't on screen.
    pub fn type_letters(&mut self, w: &Widget, text: &str) -> bool {
        self.type_keys(w, text, true)
    }

    /// Type key by key as [`Self::type_letters`] does, with Enter at the end
    /// only when `enter` (in a box of many lines Enter adds a line).
    pub fn type_keys(&mut self, w: &Widget, text: &str, enter: bool) -> bool {
        let Some(s) = self.find(w).filter(|s| s.text) else {
            return false;
        };
        let id = s.id;
        let none = egui::Modifiers::NONE;
        let focus = self.request(id, Action::Focus, None);
        self.run_frame(vec![focus], none);
        // Pick what is there, so the first letter replaces it.
        let all = egui::Modifiers::COMMAND;
        self.run_frame(vec![key_event(egui::Key::A, true, all)], all);
        self.run_frame(vec![key_event(egui::Key::A, false, all)], none);
        let mut typed = String::new();
        for c in text.chars() {
            typed.push(c);
            // Whatever has the keyboard now gets the letter.
            self.run_frame(vec![egui::Event::Text(c.to_string())], none);
        }
        if enter {
            self.run_frame(vec![key_event(egui::Key::Enter, true, none)], none);
            self.run_frame(vec![key_event(egui::Key::Enter, false, none)], none);
        } else {
            // Click away, as people do, so the box lets go of the keyboard.
            self.run_frame(vec![key_event(egui::Key::Escape, true, none)], none);
            self.run_frame(vec![key_event(egui::Key::Escape, false, none)], none);
        }
        !typed.is_empty()
    }

    /// Move the mouse to `pos` and click `button` there with real pointer
    /// events, as a person does, then let two frames pass.
    pub fn mouse_click(&mut self, pos: egui::Pos2, button: egui::PointerButton) {
        let none = egui::Modifiers::NONE;
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: none,
        };
        self.run_frame(vec![egui::Event::PointerMoved(pos)], none);
        self.run_frame(vec![press(true)], none);
        self.run_frame(vec![press(false)], none);
        self.run_frame(Vec::new(), none);
        self.run_frame(Vec::new(), none);
    }

    /// Press the left button at `from`, move to `to` in small steps and let
    /// go there, as a person drags from one dot to another.
    pub fn mouse_drag(&mut self, from: egui::Pos2, to: egui::Pos2) {
        let none = egui::Modifiers::NONE;
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: none,
        };
        self.run_frame(vec![egui::Event::PointerMoved(from)], none);
        self.run_frame(vec![button(from, true)], none);
        for i in 1..=8 {
            let pos = from + (to - from) * (i as f32 / 8.0);
            self.run_frame(vec![egui::Event::PointerMoved(pos)], none);
        }
        self.run_frame(vec![button(to, false)], none);
        self.run_frame(Vec::new(), none);
        self.run_frame(Vec::new(), none);
    }

    /// Move the mouse to `pos`, press `key` with the mouse there, then let
    /// two frames pass.
    pub fn key_at(&mut self, pos: egui::Pos2, key: egui::Key) {
        let none = egui::Modifiers::NONE;
        self.run_frame(vec![egui::Event::PointerMoved(pos)], none);
        self.run_frame(vec![key_event(key, true, none)], none);
        self.run_frame(vec![key_event(key, false, none)], none);
        self.run_frame(Vec::new(), none);
        self.run_frame(Vec::new(), none);
    }

    /// Type `text` as a keyboard does: for each letter a key press, the
    /// letter as text, and the key let go, one frame each, to whatever has
    /// the keyboard. Nothing is focused first; click a box before.
    pub fn keyboard(&mut self, text: &str) {
        let none = egui::Modifiers::NONE;
        for c in text.chars() {
            let key = egui::Key::from_name(&c.to_ascii_uppercase().to_string())
                .or_else(|| (c == ' ').then_some(egui::Key::Space));
            let mut down = Vec::new();
            if let Some(k) = key {
                down.push(key_event(k, true, none));
            }
            down.push(egui::Event::Text(c.to_string()));
            self.run_frame(down, none);
            if let Some(k) = key {
                self.run_frame(vec![key_event(k, false, none)], none);
            }
        }
    }

    /// The widget that has the keyboard, if any.
    /// Close any menu or list open over the window, as a click elsewhere
    /// would, without sending the app a key.
    pub fn close_popups(&mut self) {
        egui::Popup::close_all(&self.ctx);
        self.frames(1);
    }

    pub fn ctx_focused(&self) -> Option<egui::Id> {
        self.ctx.memory(|m| m.focused())
    }

    /// Is the control with keyboard focus a text box?
    pub fn text_edit_focused(&self) -> bool {
        self.ctx.text_edit_focused()
    }

    /// Move the mouse to `pos` and let a frame pass.
    pub fn mouse_move(&mut self, pos: egui::Pos2) {
        self.run_frame(vec![egui::Event::PointerMoved(pos)], egui::Modifiers::NONE);
    }

    /// Let one frame pass with these raw events, such as a mouse wheel
    /// turn or a mouse button going down.
    pub fn events(&mut self, events: Vec<egui::Event>) {
        self.run_frame(events, egui::Modifiers::NONE);
    }

    /// Press and let go of one key, as a keyboard does.
    pub fn press_key(&mut self, key: egui::Key) {
        let none = egui::Modifiers::NONE;
        self.run_frame(vec![key_event(key, true, none)], none);
        self.run_frame(vec![key_event(key, false, none)], none);
        self.run_frame(Vec::new(), none);
    }

    /// The window as the last frame drew it, with `extra` drawn on top (such
    /// as a guide's rings), as an RGB picture.
    pub fn window_picture(&self, extra: Vec<egui::Shape>) -> image::RgbImage {
        self.picture_of(self.shapes.clone(), extra)
    }

    /// The last frame's drawing, to make a picture of it later.
    pub fn frame_drawing(&self) -> Vec<egui::epaint::ClippedShape> {
        self.shapes.clone()
    }

    /// A picture of a frame's drawing from frame_drawing, with `extra` on top.
    pub fn picture_of(
        &self,
        mut shapes: Vec<egui::epaint::ClippedShape>,
        extra: Vec<egui::Shape>,
    ) -> image::RgbImage {
        shapes.extend(
            extra
                .into_iter()
                .map(|shape| egui::epaint::ClippedShape::new(self.screen, shape)),
        );
        crate::scene_groups::picture::to_image(
            &self.ctx,
            shapes,
            self.pixels_per_point,
            &self.textures,
            self.screen.size(),
        )
    }

    /// Where a control is on screen, if it is.
    pub fn rect_of(&self, w: &Widget) -> Option<egui::Rect> {
        self.find(w).and_then(|s| s.rect)
    }

    /// The controls on screen now.
    pub fn seen(&self) -> &[Seen] {
        &self.seen
    }

    fn run_frame(&mut self, events: Vec<egui::Event>, modifiers: egui::Modifiers) {
        let mut events = events;
        if modifiers != self.modifiers {
            events.insert(0, egui::Event::ModifiersChanged(modifiers));
            self.modifiers = modifiers;
        }
        let mut input = egui::RawInput {
            screen_rect: Some(self.screen),
            time: Some(self.time),
            predicted_dt: 1.0 / 60.0,
            events,
            focused: true,
            ..Default::default()
        };
        self.time += 1.0 / 60.0;
        self.frames += 1;
        self.app.raw_input_hook(&self.ctx, &mut input);
        let app = &mut self.app;
        let frame = &mut self.frame;
        let mut out = self.ctx.run_ui(input, |ui| app.ui(ui, frame));
        // No GPU here: keep the pictures egui would have uploaded, for
        // window_picture, and drop them.
        self.textures.apply(&out.textures_delta);
        out.textures_delta.clear();
        self.shapes = std::mem::take(&mut out.shapes);
        self.pixels_per_point = out.pixels_per_point;
        for c in &out.platform_output.commands {
            if let egui::OutputCommand::CopyText(t) = c {
                self.clipboard.clone_from(t);
            }
        }
        if let Some(update) = out.platform_output.accesskit_update {
            self.seen = read_tree(update);
        }
    }

    /// Let `n` frames pass with nothing pressed.
    pub fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.run_frame(Vec::new(), egui::Modifiers::NONE);
        }
    }

    /// Hold keys down for `n` frames, then let them go, as a person holds W
    /// to walk. Keys are egui key names: "W", "Space", "E".
    pub fn hold(&mut self, keys: &[&str], n: u32) {
        let none = egui::Modifiers::NONE;
        let keys: Vec<egui::Key> = keys
            .iter()
            .map(|k| egui::Key::from_name(k).unwrap_or_else(|| panic!("no key {k}")))
            .collect();
        let down = keys.iter().map(|k| key_event(*k, true, none)).collect();
        self.run_frame(down, none);
        self.frames(n.saturating_sub(1));
        let up = keys.iter().map(|k| key_event(*k, false, none)).collect();
        self.run_frame(up, none);
    }

    fn find(&self, w: &Widget) -> Option<&Seen> {
        self.seen.iter().find(|s| s.widget == *w)
    }

    fn request(&self, id: NodeId, action: Action, data: Option<ActionData>) -> egui::Event {
        egui::Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: id,
            data,
        })
    }

    /// Do one step. Returns false when the step's control isn't on screen
    /// (the step is then skipped, which is how replays survive changes).
    pub fn step(&mut self, step: &Step) -> bool {
        let none = egui::Modifiers::NONE;
        match step {
            Step::Setup(name) => {
                let Some(setup) = A::plan().setups.iter().find(|s| s.name == name) else {
                    return false;
                };
                self.app.before_setup();
                (setup.run)(&mut self.app);
                self.run_frame(Vec::new(), none);
            }
            Step::Click(w) => {
                let Some(s) = self.find(w).filter(|s| s.click) else {
                    return false;
                };
                let e = self.request(s.id, Action::Click, None);
                self.run_frame(vec![e], none);
            }
            Step::RightClick(w) => {
                let Some(rect) = self.find(w).filter(|s| s.click).and_then(|s| s.rect) else {
                    return false;
                };
                let pos = rect.center();
                let button = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: none,
                };
                self.run_frame(vec![egui::Event::PointerMoved(pos)], none);
                self.run_frame(vec![button(true)], none);
                self.run_frame(vec![button(false)], none);
                // Let the menu appear.
                self.run_frame(Vec::new(), none);
            }
            Step::Set(w, v) => {
                let Some(s) = self.find(w).filter(|s| s.number.is_some()) else {
                    return false;
                };
                let e = self.request(s.id, Action::SetValue, Some(ActionData::NumericValue(*v)));
                self.run_frame(vec![e], none);
            }
            Step::Type(w, text) => {
                let Some(s) = self.find(w).filter(|s| s.text) else {
                    return false;
                };
                let id = s.id;
                let focus = self.request(id, Action::Focus, None);
                self.run_frame(vec![focus], none);
                let set = self.request(
                    id,
                    Action::SetValue,
                    Some(ActionData::Value(text.as_str().into())),
                );
                self.run_frame(vec![set], none);
                // Enter, as people finish typing; then the box loses focus.
                self.run_frame(vec![key_event(egui::Key::Enter, true, none)], none);
                self.run_frame(vec![key_event(egui::Key::Enter, false, none)], none);
            }
            Step::Key(name) => {
                let Some((events, mods)) = key_events(name, &self.clipboard) else {
                    return false;
                };
                let release: Vec<_> = events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Key { key, modifiers, .. } => {
                            Some(key_event(*key, false, *modifiers))
                        }
                        _ => None,
                    })
                    .collect();
                self.run_frame(events, mods);
                self.run_frame(release, none);
            }
            Step::Wait(n) => {
                for _ in 0..*n {
                    self.run_frame(Vec::new(), none);
                }
                return true;
            }
        }
        // Let the change settle, as the app gets a frame or two after any
        // click before the next one.
        self.run_frame(Vec::new(), none);
        true
    }
}

fn key_event(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

/// The events for a key name such as `ctrl+shift+z`, `space`, `copy`.
fn key_events(name: &str, clipboard: &str) -> Option<(Vec<egui::Event>, egui::Modifiers)> {
    match name {
        "copy" => return Some((vec![egui::Event::Copy], egui::Modifiers::COMMAND)),
        // Ctrl+Shift+C and Ctrl+Shift+V: copy and paste settings.
        "shift+copy" => {
            return Some((
                vec![egui::Event::Copy],
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            ));
        }
        "shift+paste" => {
            return Some((
                vec![egui::Event::Paste(clipboard.to_owned())],
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            ));
        }
        "cut" => return Some((vec![egui::Event::Cut], egui::Modifiers::COMMAND)),
        "paste" => {
            return Some((
                vec![egui::Event::Paste(clipboard.to_owned())],
                egui::Modifiers::COMMAND,
            ));
        }
        _ => {}
    }
    let mut mods = egui::Modifiers::NONE;
    let mut parts: Vec<&str> = name.split('+').collect();
    let key = parts.pop()?;
    for p in parts {
        match p {
            "ctrl" => mods |= egui::Modifiers::COMMAND,
            "shift" => mods |= egui::Modifiers::SHIFT,
            "alt" => mods |= egui::Modifiers::ALT,
            _ => return None,
        }
    }
    let key = egui::Key::from_name(key)
        .or_else(|| egui::Key::from_name(&key.to_uppercase()))
        .or_else(|| {
            let mut c = key.chars();
            let first = c.next()?.to_uppercase().collect::<String>();
            egui::Key::from_name(&(first + c.as_str()))
        })?;
    Some((vec![key_event(key, true, mods)], mods))
}

/// Read egui's accessibility tree into a list of controls, in tree order.
fn read_tree(update: accesskit::TreeUpdate) -> Vec<Seen> {
    let Some(root) = update.tree.as_ref().map(|t| t.root) else {
        return Vec::new();
    };
    let nodes: HashMap<NodeId, &accesskit::Node> =
        update.nodes.iter().map(|(id, n)| (*id, n)).collect();
    let mut counts: HashMap<(String, String), usize> = HashMap::new();
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let Some(node) = nodes.get(&id) else { continue };
        stack.extend(node.children().iter().rev().copied());
        if node.is_hidden() || node.is_disabled() {
            continue;
        }
        let click = node.supports_action(Action::Click);
        let set = node.supports_action(Action::SetValue);
        let text =
            set && matches!(
                node.role(),
                Role::TextInput
                    | Role::MultilineTextInput
                    | Role::SearchInput
                    | Role::EmailInput
                    | Role::PasswordInput
                    | Role::NumberInput
            ) && node.numeric_value().is_none();
        let number = (set && !text).then(|| (node.min_numeric_value(), node.max_numeric_value()));
        if !click && number.is_none() && !text {
            continue;
        }
        let role = format!("{:?}", node.role());
        let label = node
            .label()
            .or_else(|| node.description())
            .or_else(|| node.placeholder())
            .unwrap_or("")
            .trim()
            .to_owned();
        // A number box's value is in its label in some widgets; numbers
        // change, so leave them out of the name.
        let label = if number.is_some() {
            label
                .trim_end_matches(|c: char| c.is_ascii_digit() || ".-+ %°".contains(c))
                .to_owned()
        } else {
            label
        };
        let n = counts.entry((role.clone(), label.clone())).or_default();
        *n += 1;
        out.push(Seen {
            id,
            widget: Widget {
                role,
                label,
                nth: *n,
            },
            click,
            rect: node.bounds().map(|b| {
                egui::Rect::from_min_max(
                    egui::pos2(b.x0 as f32, b.y0 as f32),
                    egui::pos2(b.x1 as f32, b.y1 as f32),
                )
            }),
            number,
            text,
        });
    }
    out
}

thread_local! {
    /// While set, panics on this thread are kept here instead of printed.
    static QUIET_PANIC: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
}

/// Run `f`, catching a panic as text: the message and where it happened.
pub fn catch<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        let old = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let kept = QUIET_PANIC.with(|q| {
                let mut q = q.borrow_mut();
                if let Some(slot) = q.as_mut() {
                    let msg = info
                        .payload()
                        .downcast_ref::<&str>()
                        .map(|s| (*s).to_owned())
                        .or_else(|| info.payload().downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "a panic with no message".into());
                    let at = info
                        .location()
                        .map(|l| format!("{}:{}", l.file(), l.line()))
                        .unwrap_or_default();
                    *slot = Some(format!("{msg} (at {at})"));
                    true
                } else {
                    false
                }
            });
            if !kept {
                old(info);
            }
        }));
    });
    QUIET_PANIC.with(|q| *q.borrow_mut() = Some(None));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    let msg = QUIET_PANIC.with(|q| q.borrow_mut().take().flatten());
    r.map_err(|_| msg.unwrap_or_else(|| "a panic".into()))
}
