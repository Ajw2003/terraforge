//! Clicks on the real In the scene list, with no window: frames are run
//! through egui with mouse events, and rows are found by their words in
//! egui's accessibility tree. These check what a person's clicks do, keys
//! held included, not only the functions behind them.

use crate::app::EditorApp;
use crate::layout::{LayoutState, Mode};
use crate::left_off::LeftOff;
use crate::settings::Settings;
use crate::things::Thing;
use eframe::egui::{self, accesskit};
use tf_core::glam::Vec3;
use tf_model::Primitive;
use tf_terrain::Heightmap;

/// An editor and the egui frames it runs in.
pub(crate) struct Screen {
    pub app: EditorApp,
    ctx: egui::Context,
    frame: eframe::Frame,
    time: f64,
    /// Words and place of every widget in the last frame.
    nodes: Vec<(String, egui::Rect)>,
    _dir: std::path::PathBuf,
}

impl Screen {
    /// Model mode with flat ground and models named `names`, none picked.
    pub fn with_models(names: &[&str]) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "tf_clicks_{}_{}",
            std::process::id(),
            names.join("_")
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = EditorApp::start(
            dir.clone(),
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        );
        a.set_mode(Mode::Model);
        a.terrain = Heightmap::flat(65, 65, 1.0);
        let cube = Primitive::presets()[0].1;
        for n in names {
            a.add_shape(n, cube);
        }
        a.pick_nothing();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut s = Self {
            app: a,
            ctx,
            frame: eframe::Frame::_new_kittest(),
            time: 0.0,
            nodes: Vec::new(),
            _dir: dir,
        };
        for _ in 0..3 {
            s.step(Vec::new(), egui::Modifiers::NONE);
        }
        s
    }

    pub fn model(&self, name: &str) -> u64 {
        self.app
            .models
            .doc
            .list
            .models
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.id)
            .unwrap()
    }

    /// One frame with these events and keys held.
    pub fn step(&mut self, mut events: Vec<egui::Event>, modifiers: egui::Modifiers) {
        self.time += 1.0 / 60.0;
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 1400.0),
            )),
            time: Some(self.time),
            predicted_dt: 1.0 / 60.0,
            focused: true,
            events,
            ..Default::default()
        };
        eframe::App::raw_input_hook(&mut self.app, &self.ctx, &mut input);
        let mut out = self.ctx.run_ui(input, |ui| {
            eframe::App::ui(&mut self.app, ui, &mut self.frame)
        });
        out.textures_delta.clear();
        let ppp = out.pixels_per_point;
        if let Some(update) = out.platform_output.accesskit_update {
            self.nodes = update
                .nodes
                .iter()
                .filter_map(|(_, n)| {
                    let words = n
                        .label()
                        .map(str::to_string)
                        .or_else(|| n.value().map(str::to_string))?;
                    let b: accesskit::Rect = n.bounds()?;
                    let r = egui::Rect::from_min_max(
                        egui::pos2(b.x0 as f32 / ppp, b.y0 as f32 / ppp),
                        egui::pos2(b.x1 as f32 / ppp, b.y1 as f32 / ppp),
                    );
                    Some((words, r))
                })
                .collect();
        }
    }

    /// Where the widget whose words are exactly `words` is, the topmost
    /// first (the left list comes before anything lower down).
    pub fn find(&self, words: &str) -> Option<egui::Rect> {
        self.nodes
            .iter()
            .filter(|(w, _)| w == words)
            .map(|(_, r)| *r)
            .min_by(|a, b| a.top().total_cmp(&b.top()))
    }

    /// Click the widget whose words are `words` furthest right: the one in
    /// the Inspector when the same words are also in the top bar.
    pub fn click_right(&mut self, words: &str) {
        let r = self
            .nodes
            .iter()
            .filter(|(w, _)| w == words)
            .map(|(_, r)| *r)
            .max_by(|a, b| a.left().total_cmp(&b.left()))
            .unwrap_or_else(|| panic!("no {words:?} in {:?}", self.words()));
        self.click_at(r.center(), egui::Modifiers::NONE);
    }

    /// Words of every widget, for a failing test to print.
    pub fn words(&self) -> Vec<String> {
        self.nodes.iter().map(|(w, _)| w.clone()).collect()
    }

    /// Click at `at` with `modifiers` held, over two frames as a hand does.
    pub fn click_at(&mut self, at: egui::Pos2, modifiers: egui::Modifiers) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        self.step(vec![egui::Event::PointerMoved(at)], modifiers);
        self.step(vec![button(true)], modifiers);
        self.step(vec![button(false)], modifiers);
        self.step(Vec::new(), egui::Modifiers::NONE);
    }

    /// Right-click the row whose words are `words`, to open its menu.
    pub fn right_click(&mut self, words: &str) {
        let at = self
            .find(words)
            .unwrap_or_else(|| panic!("no row {words:?} in {:?}", self.words()))
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.step(vec![egui::Event::PointerMoved(at)], egui::Modifiers::NONE);
        self.step(vec![button(true)], egui::Modifiers::NONE);
        self.step(vec![button(false)], egui::Modifiers::NONE);
        self.step(Vec::new(), egui::Modifiers::NONE);
    }

    /// Double-click the row whose words are `words`.
    pub fn double_click(&mut self, words: &str) {
        let at = self
            .find(words)
            .unwrap_or_else(|| panic!("no row {words:?} in {:?}", self.words()))
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.step(vec![egui::Event::PointerMoved(at)], egui::Modifiers::NONE);
        self.step(vec![button(true), button(false)], egui::Modifiers::NONE);
        self.step(vec![button(true), button(false)], egui::Modifiers::NONE);
        self.step(Vec::new(), egui::Modifiers::NONE);
    }

    /// Click the row whose words are `words`.
    pub fn click(&mut self, words: &str, modifiers: egui::Modifiers) {
        let r = self
            .find(words)
            .unwrap_or_else(|| panic!("no row {words:?} in {:?}", self.words()));
        self.click_at(r.center(), modifiers);
    }

    pub fn picked_models(&self) -> Vec<u64> {
        let mut v: Vec<u64> = self
            .app
            .picked_things()
            .into_iter()
            .filter_map(|t| match t {
                Thing::Model(id) => Some(id),
                _ => None,
            })
            .collect();
        v.sort();
        v
    }
}

#[test]
fn shift_click_in_the_list_adds_a_row() {
    let mut s = Screen::with_models(&["Rock", "Tree", "Hut"]);
    s.click("Rock", egui::Modifiers::NONE);
    s.click("Tree", egui::Modifiers::SHIFT);
    assert_eq!(s.picked_models(), vec![s.model("Rock"), s.model("Tree")]);
}

#[test]
fn ctrl_click_in_the_list_adds_a_row() {
    let mut s = Screen::with_models(&["Rock", "Tree", "Hut"]);
    s.click("Rock", egui::Modifiers::NONE);
    s.click("Hut", egui::Modifiers::COMMAND);
    assert_eq!(s.picked_models(), vec![s.model("Rock"), s.model("Hut")]);
}

#[test]
fn ctrl_click_again_takes_a_row_out() {
    let mut s = Screen::with_models(&["Rock", "Tree", "Hut"]);
    s.click("Rock", egui::Modifiers::NONE);
    s.click("Hut", egui::Modifiers::COMMAND);
    s.click("Rock", egui::Modifiers::COMMAND);
    assert_eq!(s.picked_models(), vec![s.model("Hut")]);
}

#[test]
fn shift_click_picks_every_row_between() {
    let mut s = Screen::with_models(&["Rock", "Tree", "Hut", "Well"]);
    s.click("Tree", egui::Modifiers::NONE);
    s.click("Well", egui::Modifiers::SHIFT);
    let want = vec![s.model("Tree"), s.model("Hut"), s.model("Well")];
    assert_eq!(s.picked_models(), want);
}

#[test]
fn the_eye_on_a_row_hides_and_shows_without_picking() {
    let mut s = Screen::with_models(&["Rock", "Tree"]);
    s.click("Hide Rock", egui::Modifiers::NONE);
    let rock = s.model("Rock");
    assert!(!s.app.thing_shown(Thing::Model(rock)));
    assert!(s.picked_models().is_empty(), "the eye doesn't pick the row");
    s.click("Show Rock", egui::Modifiers::NONE);
    assert!(s.app.thing_shown(Thing::Model(rock)));
}

#[test]
fn the_player_row_is_first_and_its_inspector_sets_how_it_plays() {
    let mut s = Screen::with_models(&["Rock"]);
    s.app.tool = crate::app::Tool::Move;
    let player = s.find("Player · First-person").expect("a Player row");
    let rock = s.find("Rock").unwrap();
    assert!(player.top() < rock.top(), "the player is listed first");
    s.click("Player · First-person", egui::Modifiers::NONE);
    assert_eq!(s.app.active_thing(), Some(Thing::Character));
    assert!(s.find("Movement").is_some(), "{:?}", s.words());
    s.click("Third-person", egui::Modifiers::NONE);
    assert_eq!(s.app.play.player.kind, tf_play::PlayerKind::ThirdPerson);
    assert!(s.find("Player · Third-person").is_some());
    s.app.undo();
    assert_eq!(s.app.play.player.kind, tf_play::PlayerKind::FirstPerson);
}

/// Type `text` into the number box on the row labelled `label` in the
/// Inspector, as a person does: click it, type, press Enter.
fn type_into(s: &mut Screen, label: &str, text: &str) {
    let row = s
        .nodes
        .iter()
        .filter(|(w, _)| w == label)
        .map(|(_, r)| *r)
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap_or_else(|| panic!("no {label:?} in {:?}", s.words()));
    // The number box sits at the right end of the row.
    s.click_at(
        egui::pos2(1600.0 - 40.0, row.center().y),
        egui::Modifiers::NONE,
    );
    let key = |k, pressed, modifiers| egui::Event::Key {
        key: k,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    let cmd = egui::Modifiers::COMMAND;
    s.step(
        vec![key(egui::Key::A, true, cmd), key(egui::Key::A, false, cmd)],
        cmd,
    );
    s.step(vec![egui::Event::Text(text.into())], egui::Modifiers::NONE);
    let none = egui::Modifiers::NONE;
    s.step(
        vec![
            key(egui::Key::Enter, true, none),
            key(egui::Key::Enter, false, none),
        ],
        none,
    );
    s.step(Vec::new(), none);
    s.step(Vec::new(), none);
}

#[test]
fn the_players_walk_speed_row_changes_its_logic_and_undoes_in_one_step() {
    let mut s = Screen::with_models(&["Rock"]);
    s.app.tool = crate::app::Tool::Move;
    tf_logic::player_code::add_to(&mut s.app.logic.behaviours);
    s.app.logic.committed = s.app.logic.behaviours.clone();
    s.click("Player · First-person", egui::Modifiers::NONE);
    let walk = |app: &EditorApp| {
        app.logic.behaviours[tf_logic::PLAYER]
            .iter()
            .find(|b| b.name == tf_logic::player_code::MOVEMENT)
            .and_then(|b| b.fields.iter().find(|f| f.name == "walkSpeed"))
            .map(|f| f.start.clone())
    };
    assert_eq!(walk(&s.app), Some(tf_logic::Value::Number(4.0)));
    type_into(&mut s, "Walk speed", "6.5");
    assert_eq!(
        walk(&s.app),
        Some(tf_logic::Value::Number(6.5)),
        "{:?}",
        s.app.message
    );
    s.app.undo();
    assert_eq!(walk(&s.app), Some(tf_logic::Value::Number(4.0)));
}

#[test]
fn a_models_public_logic_value_changes_from_its_inspector() {
    let mut s = Screen::with_models(&["Coin"]);
    s.app.tool = crate::app::Tool::Move;
    let id = s.model("Coin");
    let mut rules = tf_logic::Behaviour::new("Coin rules".to_string());
    let mut f = tf_logic::Field::new("points", tf_logic::PinKind::Number);
    f.public = true;
    f.start = tf_logic::Value::Number(1.0);
    rules.fields.push(f);
    s.app
        .logic
        .behaviours
        .insert(crate::physics_ui::model_key(id), vec![rules]);
    s.app.logic.committed = s.app.logic.behaviours.clone();
    s.click("Coin", egui::Modifiers::NONE);
    s.click_right("Logic");
    assert!(s.find("Coin rules").is_some(), "{:?}", s.words());
    type_into(&mut s, "points", "5");
    let points = &s.app.logic.behaviours[&crate::physics_ui::model_key(id)][0].fields[0].start;
    assert_eq!(*points, tf_logic::Value::Number(5.0), "{:?}", s.words());
}

#[test]
fn search_and_kind_filters_narrow_the_list_in_model_mode() {
    let mut s = Screen::with_models(&["Rock", "Tree"]);
    crate::scene_groups::set_scene_search(&s.ctx, "ro");
    s.step(Vec::new(), egui::Modifiers::NONE);
    s.step(Vec::new(), egui::Modifiers::NONE);
    assert!(s.find("Rock").is_some(), "{:?}", s.words());
    assert!(s.find("Tree").is_none(), "Tree doesn't have ro");
    crate::scene_groups::set_scene_search(&s.ctx, "");
    s.step(Vec::new(), egui::Modifiers::NONE);
    s.click("Sounds", egui::Modifiers::NONE);
    s.step(Vec::new(), egui::Modifiers::NONE);
    assert!(
        s.find("Rock").is_none(),
        "only sounds show: {:?}",
        s.words()
    );
    assert!(s.find("Player · First-person").is_none());
    s.click("All", egui::Modifiers::NONE);
    s.step(Vec::new(), egui::Modifiers::NONE);
    assert!(s.find("Rock").is_some() && s.find("Player · First-person").is_some());
}

#[test]
fn a_rows_right_click_menu_renames_and_deletes() {
    let mut s = Screen::with_models(&["Rock", "Tree"]);
    s.app.tool = crate::app::Tool::Move;
    let rock = s.model("Rock");
    s.right_click("Rock");
    s.click("Rename F2", egui::Modifiers::NONE);
    assert!(s.app.models.groups_view.renaming_model.is_some());
    s.step(vec![egui::Event::Text("y".into())], egui::Modifiers::NONE);
    let enter = |pressed| egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    s.step(vec![enter(true), enter(false)], egui::Modifiers::NONE);
    s.step(Vec::new(), egui::Modifiers::NONE);
    assert_eq!(s.app.models.doc.list.get(rock).unwrap().name, "Rocky");
    s.right_click("Tree");
    s.click("Delete Del", egui::Modifiers::NONE);
    assert!(
        s.app
            .models
            .doc
            .list
            .models
            .iter()
            .all(|m| m.name != "Tree")
    );
    s.app.undo();
    assert!(
        s.app
            .models
            .doc
            .list
            .models
            .iter()
            .any(|m| m.name == "Tree")
    );
    // Picking Tree to delete it was a step of its own, as picks are.
    s.app.undo();
    s.app.undo();
    assert_eq!(s.app.models.doc.list.get(rock).unwrap().name, "Rock");
}

#[test]
fn double_clicking_a_row_frames_it() {
    let mut s = Screen::with_models(&["Rock"]);
    let rock = s.model("Rock");
    let at = Vec3::new(50.0, 0.5, 20.0);
    s.app
        .models
        .doc
        .list
        .get_mut(rock)
        .unwrap()
        .transform
        .translation = at;
    s.app.camera.position = Vec3::new(0.0, 100.0, 0.0);
    s.step(Vec::new(), egui::Modifiers::NONE);
    s.double_click("Rock");
    assert!(
        s.app.camera.position.distance(at) < 15.0,
        "{}",
        s.app.camera.position
    );
    assert_eq!(s.picked_models(), vec![rock]);
}

#[test]
fn a_pick_in_the_view_opens_its_group_in_the_list() {
    let mut s = Screen::with_models(&["Rock", "Tree"]);
    let rock = s.model("Rock");
    s.app.pick_thing(Some(Thing::Model(rock)), false, false);
    s.app.group_picked();
    let g = s.app.models.doc.picked_group.unwrap();
    s.app.models.groups_view.shut.insert(g);
    s.app.pick_nothing();
    s.step(Vec::new(), egui::Modifiers::NONE);
    assert!(s.find("Rock").is_none(), "shut away");
    // As a click on it in the 3D view does.
    s.app.pick_thing(Some(Thing::Model(rock)), false, false);
    s.step(Vec::new(), egui::Modifiers::NONE);
    s.step(Vec::new(), egui::Modifiers::NONE);
    assert!(!s.app.models.groups_view.shut.contains(&g));
    assert!(s.find("Rock").is_some());
}

#[test]
fn a_world_row_in_model_mode_opens_it_in_scene_mode() {
    let mut s = Screen::with_models(&["Rock"]);
    s.click("Sky and weather", egui::Modifiers::NONE);
    assert_eq!(s.app.mode, Mode::Scene);
    assert_eq!(s.app.selected, crate::app::SceneItem::SkyAndWeather);
}

#[test]
fn save_as_prefab_from_the_menu_then_a_copy_from_the_drawer() {
    let mut s = Screen::with_models(&["Lamp"]);
    s.app.tool = crate::app::Tool::Move;
    s.right_click("Lamp");
    s.click("Save as prefab", egui::Modifiers::NONE);
    assert_eq!(s.app.prefabs.list.len(), 1, "{}", s.app.message);
    assert!(s.app.prefabs.open, "the drawer shows the Prefabs tab");
    // Scene mode shows the drawer; the tile is there by its name.
    s.app.set_mode(Mode::Scene);
    s.step(Vec::new(), egui::Modifiers::NONE);
    s.step(Vec::new(), egui::Modifiers::NONE);
    // The drawer's tile is the lower Lamp; the list's row is above it.
    let tile = s
        .nodes
        .iter()
        .filter(|(w, r)| w == "Lamp" && r.left() < 400.0)
        .map(|(_, r)| *r)
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .unwrap();
    let button = |pressed| egui::Event::PointerButton {
        pos: tile.center(),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    s.step(
        vec![egui::Event::PointerMoved(tile.center())],
        egui::Modifiers::NONE,
    );
    // Half a second so the menu click before isn't counted as part of a triple click.
    for _ in 0..30 {
        s.step(Vec::new(), egui::Modifiers::NONE);
    }
    s.step(vec![button(true), button(false)], egui::Modifiers::NONE);
    s.step(vec![button(true), button(false)], egui::Modifiers::NONE);
    s.step(Vec::new(), egui::Modifiers::NONE);
    let copies = s.app.copies_of(s.app.prefabs.list[0].id);
    assert_eq!(copies.len(), 1, "{:?} {}", s.words(), s.app.message);
    assert_eq!(s.app.models.doc.list.models.len(), 2);
    let _ = std::fs::remove_dir_all(s.app.prefabs.dir.clone());
}

#[test]
fn a_model_picked_in_scene_mode_shows_its_inspector() {
    let mut s = Screen::with_models(&["Crate"]);
    s.app.set_mode(Mode::Scene);
    s.step(Vec::new(), egui::Modifiers::NONE);
    s.click("Crate", egui::Modifiers::NONE);
    assert_eq!(s.picked_models(), vec![s.model("Crate")]);
    assert!(s.find("Modifiers").is_some(), "{:?}", s.words());
}

#[test]
fn a_changed_copy_reverts_from_its_right_click_menu() {
    let mut s = Screen::with_models(&["Lamp"]);
    s.app.tool = crate::app::Tool::Move;
    let lamp = s.model("Lamp");
    let g = s
        .app
        .models
        .doc
        .groups
        .make(&[crate::scene_groups::Member::Model(lamp)], "Lamp spot")
        .unwrap();
    s.app.save_as_prefab(Some(g));
    s.app.models.doc.list.get_mut(lamp).unwrap().transform.scale = Vec3::splat(2.0);
    s.app.models.touch();
    s.step(Vec::new(), egui::Modifiers::NONE);
    assert_eq!(s.app.copy_link(g), Some(crate::prefab_links::Link::Changed));
    s.right_click("Lamp spot");
    s.click("Revert to the prefab", egui::Modifiers::NONE);
    let id = s.app.prefabs.list[0].id;
    let copy = s.app.copies_of(id)[0];
    assert_eq!(
        s.app.copy_link(copy),
        Some(crate::prefab_links::Link::Follows),
        "{}",
        s.app.message
    );
    assert_eq!(s.app.group_name(copy), "Lamp spot");
    let _ = std::fs::remove_dir_all(s.app.prefabs.dir.clone());
}
