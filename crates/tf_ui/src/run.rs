//! The UI while playing (or in the editor's Try it): which screens are up,
//! what the mouse is over, which button the keys are on, and what a press
//! does. The app gives it the laid-out screens and the mouse and keys each
//! frame; it says which buttons were pressed and what to change.

use std::collections::BTreeMap;

use crate::layout::Laid;
use crate::model::{Action, ElementId, Kind, UiDoc};

/// Keys for moving between buttons, read once a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// Enter or Space.
    pub press: bool,
}

impl Nav {
    pub fn any(&self) -> bool {
        self.up || self.down || self.left || self.right || self.press
    }
}

/// The mouse and keys for one frame, in screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub pointer: Option<[f32; 2]>,
    /// The main button is held.
    pub down: bool,
    /// The main button went down this frame.
    pub went_down: bool,
    /// The main button came up this frame.
    pub went_up: bool,
    pub nav: Nav,
}

/// What happened this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// Names of the buttons pressed, for the Logic graph and C#.
    pub pressed: Vec<String>,
    /// Values a slider, toggle or Set a value action changed.
    pub set: Vec<(String, f32)>,
    pub messages: Vec<String>,
    pub stop: bool,
    /// Screens were shown or hidden.
    pub changed: bool,
    /// What each press did, in plain words.
    pub said: Vec<String>,
}

/// The running UI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiRun {
    /// Screens up, by index, in the order they were shown.
    shown: Vec<usize>,
    hover: Option<ElementId>,
    held: Option<ElementId>,
    dragging: Option<ElementId>,
    focus: Option<ElementId>,
    /// Values the UI set itself, by lower-case name.
    values: BTreeMap<String, f32>,
}

fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

impl UiRun {
    /// The screens that are shown at start are up, and sliders and toggles
    /// hold their starting values.
    pub fn new(doc: &UiDoc) -> Self {
        let mut run = Self {
            shown: (0..doc.screens.len())
                .filter(|&i| doc.screens[i].shown_at_start)
                .collect(),
            ..Self::default()
        };
        for s in &doc.screens {
            for e in crate::model::walk(&s.elements) {
                let start = match &e.kind {
                    Kind::Slider(sl) => sl.start,
                    Kind::Toggle(t) => f32::from(u8::from(t.start_on)),
                    _ => continue,
                };
                if let Some(v) = e.kind.value() {
                    run.values.entry(key(v)).or_insert(start);
                }
            }
        }
        run
    }

    pub fn shown(&self) -> &[usize] {
        &self.shown
    }

    pub fn is_shown(&self, screen: usize) -> bool {
        self.shown.contains(&screen)
    }

    /// The order to draw shown screens in: the others first, then the ones
    /// that pause the game, each in the order they were shown.
    pub fn order(&self, doc: &UiDoc) -> Vec<usize> {
        let pauses = |i: &usize| doc.screens.get(*i).is_some_and(|s| s.pauses_game);
        let valid = |i: &&usize| **i < doc.screens.len();
        let mut out: Vec<usize> = self
            .shown
            .iter()
            .filter(valid)
            .filter(|i| !pauses(i))
            .copied()
            .collect();
        out.extend(
            self.shown
                .iter()
                .filter(valid)
                .filter(|i| pauses(i))
                .copied(),
        );
        out
    }

    /// Shows a screen by name (on top if already up). False if none has it.
    pub fn show(&mut self, doc: &UiDoc, name: &str) -> bool {
        let Some(i) = doc.screen_index(name) else {
            return false;
        };
        self.shown.retain(|&s| s != i);
        self.shown.push(i);
        true
    }

    /// Hides a screen by name. False if none has it or it wasn't up.
    pub fn hide(&mut self, doc: &UiDoc, name: &str) -> bool {
        match doc.screen_index(name) {
            Some(i) => self.hide_index(i),
            None => false,
        }
    }

    fn hide_index(&mut self, i: usize) -> bool {
        let before = self.shown.len();
        self.shown.retain(|&s| s != i);
        self.shown.len() != before
    }

    /// A screen that pauses the game is up.
    pub fn pauses_game(&self, doc: &UiDoc) -> bool {
        self.shown
            .iter()
            .any(|&i| doc.screens.get(i).is_some_and(|s| s.pauses_game))
    }

    /// A screen with something to press is up, so the mouse should be free.
    pub fn wants_mouse(&self, doc: &UiDoc) -> bool {
        self.shown
            .iter()
            .any(|&i| doc.screens.get(i).is_some_and(|s| s.has_interactive()))
    }

    /// A value the UI set itself.
    pub fn value(&self, name: &str) -> Option<f32> {
        self.values.get(&key(name)).copied()
    }

    pub fn set_value(&mut self, name: &str, v: f32) {
        self.values.insert(key(name), v);
    }

    /// The player's Menu and text size, from the game or the UI itself.
    pub fn ui_scale(&self, game: &dyn Fn(&str) -> Option<f32>) -> f32 {
        let v = game(crate::UI_SCALE)
            .or(self.value(crate::UI_SCALE))
            .unwrap_or(1.0);
        if v.is_finite() && v > 0.0 { v } else { 1.0 }
    }

    pub fn hovered(&self) -> Option<ElementId> {
        self.hover
    }

    /// The element the mouse went down on and is still held.
    pub fn held(&self) -> Option<ElementId> {
        self.held
    }

    /// The element the keys are on.
    pub fn focused(&self) -> Option<ElementId> {
        self.focus
    }

    /// One frame. `laid` holds each shown screen's layout, in
    /// [`Self::order`]; `game` answers values from the game's variables.
    pub fn frame(
        &mut self,
        doc: &UiDoc,
        laid: &[(usize, Laid)],
        input: &Input,
        game: &dyn Fn(&str) -> Option<f32>,
    ) -> Output {
        let mut out = Output::default();
        // While a screen that pauses the game is up, only the top one takes
        // the mouse and keys; otherwise every shown screen does, top first.
        let top_pausing = laid
            .iter()
            .rev()
            .find(|(i, _)| doc.screens.get(*i).is_some_and(|s| s.pauses_game))
            .map(|(i, _)| *i);
        let taking: Vec<&(usize, Laid)> = match top_pausing {
            Some(t) => laid.iter().filter(|(i, _)| *i == t).collect(),
            None => laid.iter().rev().collect(),
        };
        let interactive = |si: usize, id: ElementId| {
            doc.screens
                .get(si)
                .and_then(|s| s.find(id))
                .is_some_and(|e| e.kind.interactive())
        };
        let hit = input.pointer.and_then(|p| {
            taking.iter().find_map(|(si, l)| {
                l.items
                    .iter()
                    .rev()
                    .find(|it| it.rect.contains(p) && interactive(*si, it.id))
                    .map(|it| (*si, it.id))
            })
        });
        self.hover = hit.map(|h| h.1);

        if input.went_down {
            self.held = self.hover;
            self.dragging = hit.filter(|(si, id)| is_slider(doc, *si, *id)).map(|h| h.1);
            if self.hover.is_some() {
                self.focus = self.hover;
            }
        }
        if let (Some(id), Some(p)) = (self.dragging, input.pointer)
            && input.down
            && let Some((si, r)) = find_rect(laid, id)
        {
            self.slide_to(doc, si, id, (p[0] - r.x) / r.w.max(1.0), game, &mut out);
        }
        if input.went_up {
            if let (Some(h), Some((si, id))) = (self.held, hit)
                && h == id
            {
                self.activate(doc, si, id, game, &mut out);
            }
            self.held = None;
            self.dragging = None;
        } else if !input.down {
            self.held = None;
            self.dragging = None;
        }

        // Keys move between the buttons of the top screen that pauses the
        // game; under a HUD alone they belong to the game.
        if let Some(t) = top_pausing {
            let l = &laid.iter().find(|(i, _)| *i == t).expect("listed").1;
            let items: Vec<(ElementId, crate::Rect)> = l
                .items
                .iter()
                .filter(|it| interactive(t, it.id))
                .map(|it| (it.id, it.rect))
                .collect();
            if self
                .focus
                .is_some_and(|f| !items.iter().any(|(id, _)| *id == f))
            {
                self.focus = None;
            }
            let n = input.nav;
            if n.up || n.down || n.left || n.right {
                let slider = self.focus.filter(|&f| is_slider(doc, t, f));
                match (self.focus, slider) {
                    (_, Some(f)) if n.left || n.right => {
                        self.nudge(doc, t, f, if n.right { 1.0 } else { -1.0 }, game, &mut out)
                    }
                    (None, _) => self.focus = items.first().map(|i| i.0),
                    (Some(f), _) => {
                        let dir = if n.up {
                            [0.0, -1.0]
                        } else if n.down {
                            [0.0, 1.0]
                        } else if n.left {
                            [-1.0, 0.0]
                        } else {
                            [1.0, 0.0]
                        };
                        if let Some(next) = nearest(&items, f, dir) {
                            self.focus = Some(next);
                        }
                    }
                }
            }
            if n.press
                && let Some(f) = self.focus
            {
                self.activate(doc, t, f, game, &mut out);
            }
        } else {
            self.focus = None;
        }
        out
    }

    fn read(&self, game: &dyn Fn(&str) -> Option<f32>, name: &str) -> Option<f32> {
        game(name).or(self.value(name))
    }

    fn set(&mut self, name: &str, v: f32, out: &mut Output) {
        self.set_value(name, v);
        out.set.retain(|(n, _)| key(n) != key(name));
        out.set.push((name.trim().to_owned(), v));
    }

    fn slide_to(
        &mut self,
        doc: &UiDoc,
        si: usize,
        id: ElementId,
        frac: f32,
        game: &dyn Fn(&str) -> Option<f32>,
        out: &mut Output,
    ) {
        let Some(Kind::Slider(s)) = doc
            .screens
            .get(si)
            .and_then(|x| x.find(id))
            .map(|e| &e.kind)
        else {
            return;
        };
        let v = snap(
            s.min + frac.clamp(0.0, 1.0) * (s.max - s.min),
            s.min,
            s.max,
            s.step,
        );
        if self.read(game, &s.value) != Some(v) {
            let name = s.value.clone();
            self.set(&name, v, out);
        }
    }

    fn nudge(
        &mut self,
        doc: &UiDoc,
        si: usize,
        id: ElementId,
        by: f32,
        game: &dyn Fn(&str) -> Option<f32>,
        out: &mut Output,
    ) {
        let Some(Kind::Slider(s)) = doc
            .screens
            .get(si)
            .and_then(|x| x.find(id))
            .map(|e| &e.kind)
        else {
            return;
        };
        let step = if s.step > 0.0 {
            s.step
        } else {
            (s.max - s.min) / 20.0
        };
        let now = self.read(game, &s.value).unwrap_or(s.start);
        let v = snap(now + by * step, s.min, s.max, s.step);
        let name = s.value.clone();
        self.set(&name, v, out);
    }

    /// A press on a button or toggle.
    fn activate(
        &mut self,
        doc: &UiDoc,
        si: usize,
        id: ElementId,
        game: &dyn Fn(&str) -> Option<f32>,
        out: &mut Output,
    ) {
        let Some(e) = doc.screens.get(si).and_then(|s| s.find(id)) else {
            return;
        };
        match &e.kind {
            Kind::Button(b) => {
                out.pressed.push(e.name.trim().to_owned());
                out.said.push(format!("{} was pressed", e.name.trim()));
                for a in &b.actions {
                    out.said.push(a.sentence());
                    match a {
                        Action::ShowScreen { screen, .. } => {
                            if self.show(doc, screen) {
                                out.changed = true;
                            }
                        }
                        Action::HideScreen { screen, .. } => {
                            let done = if screen.trim().is_empty() {
                                self.hide_index(si)
                            } else {
                                self.hide(doc, screen)
                            };
                            out.changed |= done;
                        }
                        Action::SendMessage { message } => {
                            out.messages.push(message.trim().to_owned())
                        }
                        Action::SetValue { value, to } => self.set(value, *to, out),
                        Action::StopPlay => out.stop = true,
                    }
                }
            }
            Kind::Toggle(t) => {
                let now = self
                    .read(game, &t.value)
                    .unwrap_or(f32::from(u8::from(t.start_on)));
                let name = t.value.clone();
                self.set(&name, if now > 0.5 { 0.0 } else { 1.0 }, out);
            }
            _ => {}
        }
    }
}

fn is_slider(doc: &UiDoc, si: usize, id: ElementId) -> bool {
    doc.screens
        .get(si)
        .and_then(|s| s.find(id))
        .is_some_and(|e| matches!(e.kind, Kind::Slider(_)))
}

fn find_rect(laid: &[(usize, Laid)], id: ElementId) -> Option<(usize, crate::Rect)> {
    laid.iter().find_map(|(si, l)| l.rect(id).map(|r| (*si, r)))
}

fn snap(v: f32, min: f32, max: f32, step: f32) -> f32 {
    let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
    let v = if step > 0.0 {
        lo + ((v - lo) / step).round() * step
    } else {
        v
    };
    // Steps like 0.05 drift; keep four places.
    (v.clamp(lo, hi) * 10_000.0).round() / 10_000.0
}

/// The nearest item from `from` in direction `dir`, favouring ones in line.
fn nearest(
    items: &[(ElementId, crate::Rect)],
    from: ElementId,
    dir: [f32; 2],
) -> Option<ElementId> {
    let c = items.iter().find(|i| i.0 == from)?.1.centre();
    items
        .iter()
        .filter(|i| i.0 != from)
        .filter_map(|(id, r)| {
            let p = r.centre();
            let d = [p[0] - c[0], p[1] - c[1]];
            let along = d[0] * dir[0] + d[1] * dir[1];
            let aside = (d[0] * dir[1] - d[1] * dir[0]).abs();
            (along > 1.0).then_some((*id, along + 2.0 * aside))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Estimate, lay_out};
    use crate::{Rect, Scaling, ready};

    const HD: Rect = Rect::new(0.0, 0.0, 1920.0, 1080.0);

    fn game_doc() -> UiDoc {
        let mut d = UiDoc::default();
        d.add_screen(ready::hud());
        d.add_screen(ready::main_menu());
        d.add_screen(ready::pause());
        d.add_screen(ready::settings());
        d
    }

    fn laid(run: &UiRun, d: &UiDoc) -> Vec<(usize, Laid)> {
        let scale = Scaling::default().scale([1920.0, 1080.0], 1.0);
        run.order(d)
            .into_iter()
            .map(|i| (i, lay_out(&d.screens[i], HD, scale, &Estimate)))
            .collect()
    }

    fn id_of(d: &UiDoc, screen: &str, name: &str) -> ElementId {
        let s = &d.screens[d.screen_index(screen).unwrap()];
        crate::model::walk(&s.elements)
            .into_iter()
            .find(|e| e.name == name)
            .unwrap()
            .id
    }

    fn none(_: &str) -> Option<f32> {
        None
    }

    fn click(run: &mut UiRun, d: &UiDoc, at: [f32; 2]) -> Output {
        let l = laid(run, d);
        let down = Input {
            pointer: Some(at),
            down: true,
            went_down: true,
            ..Input::default()
        };
        let mut out = run.frame(d, &l, &down, &none);
        let up = Input {
            pointer: Some(at),
            went_up: true,
            ..Input::default()
        };
        let o = run.frame(d, &l, &up, &none);
        out.pressed.extend(o.pressed);
        out.set.extend(o.set);
        out.stop |= o.stop;
        out.changed |= o.changed;
        out.said.extend(o.said);
        out
    }

    fn keys(nav: Nav) -> Input {
        Input {
            nav,
            ..Input::default()
        }
    }

    fn centre_of(run: &UiRun, d: &UiDoc, screen: &str, name: &str) -> [f32; 2] {
        let id = id_of(d, screen, name);
        laid(run, d)
            .iter()
            .find_map(|(_, l)| l.rect(id))
            .unwrap()
            .centre()
    }

    fn names(run: &UiRun, d: &UiDoc) -> Vec<String> {
        run.order(d)
            .iter()
            .map(|&i| d.screens[i].name.clone())
            .collect()
    }

    #[test]
    fn starts_with_the_menu_on_top_of_the_hud() {
        let d = game_doc();
        let run = UiRun::new(&d);
        assert_eq!(names(&run, &d), ["HUD", "Main menu"]);
        assert!(run.pauses_game(&d));
        assert!(run.wants_mouse(&d));
        assert_eq!(run.value("UiScale"), Some(1.0));
    }

    #[test]
    fn play_hides_the_menu_and_the_game_goes_on() {
        let d = game_doc();
        let mut run = UiRun::new(&d);
        let at = centre_of(&run, &d, "Main menu", "Play");
        let out = click(&mut run, &d, at);
        assert_eq!(out.pressed, ["Play"]);
        assert!(out.changed);
        assert!(out.said.contains(&"Hide this screen".to_string()));
        assert!(!run.pauses_game(&d));
        assert!(!run.wants_mouse(&d));
    }

    #[test]
    fn a_press_needs_the_release_over_the_same_button() {
        let d = game_doc();
        let mut run = UiRun::new(&d);
        let at = centre_of(&run, &d, "Main menu", "Play");
        let l = laid(&run, &d);
        let down = Input {
            pointer: Some(at),
            down: true,
            went_down: true,
            ..Input::default()
        };
        run.frame(&d, &l, &down, &none);
        assert_eq!(run.held(), Some(id_of(&d, "Main menu", "Play")));
        let up = Input {
            pointer: Some([5.0, 5.0]),
            went_up: true,
            ..Input::default()
        };
        let out = run.frame(&d, &l, &up, &none);
        assert!(out.pressed.is_empty());
        assert!(run.held().is_none());
    }

    #[test]
    fn settings_opens_on_top_and_back_returns() {
        let d = game_doc();
        let mut run = UiRun::new(&d);
        let at = centre_of(&run, &d, "Main menu", "Settings");
        click(&mut run, &d, at);
        assert_eq!(names(&run, &d), ["HUD", "Main menu", "Settings"]);
        let back = centre_of(&run, &d, "Settings", "Back");
        let out = click(&mut run, &d, back);
        assert_eq!(out.pressed, ["Back"]);
        assert!(!run.is_shown(d.screen_index("Settings").unwrap()));
    }

    #[test]
    fn keys_move_between_buttons_and_press() {
        let d = game_doc();
        let mut run = UiRun::new(&d);
        let l = laid(&run, &d);
        let down = Nav {
            down: true,
            ..Nav::default()
        };
        run.frame(&d, &l, &keys(down), &none);
        assert_eq!(run.focused(), Some(id_of(&d, "Main menu", "Play")));
        run.frame(&d, &l, &keys(down), &none);
        run.frame(&d, &l, &keys(down), &none);
        assert_eq!(run.focused(), Some(id_of(&d, "Main menu", "Quit")));
        let up = Nav {
            up: true,
            ..Nav::default()
        };
        run.frame(&d, &l, &keys(up), &none);
        assert_eq!(run.focused(), Some(id_of(&d, "Main menu", "Settings")));
        let press = Nav {
            press: true,
            ..Nav::default()
        };
        let out = run.frame(&d, &l, &keys(press), &none);
        assert_eq!(out.pressed, ["Settings"]);
    }

    #[test]
    fn keys_leave_the_hud_alone() {
        let d = game_doc();
        let mut run = UiRun::new(&d);
        run.hide(&d, "Main menu");
        let l = laid(&run, &d);
        let out = run.frame(
            &d,
            &l,
            &keys(Nav {
                down: true,
                press: true,
                ..Nav::default()
            }),
            &none,
        );
        assert_eq!(out, Output::default());
        assert!(run.focused().is_none());
    }

    #[test]
    fn quit_stops_and_sliders_set_values() {
        let d = game_doc();
        let mut run = UiRun::new(&d);
        let quit = centre_of(&run, &d, "Main menu", "Quit");
        assert!(click(&mut run, &d, quit).stop);
        run.show(&d, "Settings");
        let id = id_of(&d, "Settings", "Menu and text size");
        let r = laid(&run, &d).iter().find_map(|(_, l)| l.rect(id)).unwrap();
        let out = click(&mut run, &d, [r.right() - 0.5, r.centre()[1]]);
        assert_eq!(out.set, [("UiScale".to_string(), 1.5)]);
        assert_eq!(run.ui_scale(&none), 1.5);
        // Keys nudge a focused slider one step.
        let l = laid(&run, &d);
        let left = Nav {
            left: true,
            ..Nav::default()
        };
        run.frame(&d, &l, &keys(left), &none);
        assert_eq!(run.value("uiscale"), Some(1.45));
    }

    #[test]
    fn snapping() {
        assert_eq!(snap(0.333, 0.0, 1.0, 0.05), 0.35);
        assert_eq!(snap(7.0, 0.0, 1.0, 0.0), 1.0);
        assert_eq!(snap(0.5, 1.0, 0.0, 0.25), 0.5);
    }
}
