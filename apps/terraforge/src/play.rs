//! Play mode in the editor: the Play button and keys, the strip above the
//! view while playing, the player's controls, and drawing the running game.
//! The game itself runs in `tf_play`; nothing in the scene changes while
//! playing, and Stop just drops the running copy. docs/PLAY-MODE.md.

use eframe::egui::{self, Key, PointerButton, RichText};
use tf_core::FlyCamera;
use tf_core::glam::{Vec2, Vec3};
use tf_play::{
    Actions, Ground, PlayScene, PlayWorld, PlayerKind, Pose, Problem, SPEEDS, SceneThing,
};

use crate::app::EditorApp;
use crate::help::Note;
use crate::layout::Mode;

/// Where a model's body stands in play: the middle of its base.
fn model_base(mesh: &tf_model::Mesh) -> Vec3 {
    mesh.bounds().map_or(Vec3::ZERO, |(lo, hi)| {
        Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5)
    })
}

/// Mouse look while playing, in radians a point (before the look speed setting).
const LOOK_RADIANS_PER_POINT: f32 = 0.0035;

/// Model-mode models are told apart from placed objects by this bit.
pub(crate) const MODEL_BIT: u64 = 1 << 62;

pub const STOP_HINT: &str = "F5 or Esc stops. Your scene is unchanged.";

#[derive(Default)]
pub struct PlayState {
    pub session: Option<Session>,
    /// How the player plays and every value it plays with (player.rs).
    pub player: crate::player::PlayerDoc,
    /// Phones through Drop Motion, kept between plays (phones_ui.rs).
    pub phones: crate::phones_ui::PhonesState,
    /// Where saved values (PlayerPrefs) go instead of the user's data
    /// folder, for tests.
    pub saved_dir: Option<std::path::PathBuf>,
    /// The editor's scene and view, kept aside while Load scene plays
    /// other levels (levels.rs).
    pub home: Option<(crate::project::Home, FlyCamera)>,
    /// That scene's name.
    pub home_name: String,
    /// The mode Play was pressed in when it had no 3D view (Sound,
    /// Materials, Effects): Stop goes back to it.
    pub back_to: Option<crate::layout::Mode>,
    /// The level playing in its place, by name.
    pub level: Option<String>,
}

impl Session {
    /// Write the saved values now if they changed. A message when they
    /// couldn't be.
    pub(crate) fn keep_saved(&mut self) -> Option<String> {
        self.saved.dirty |= self.game.take_saved_changed();
        self.saved.keep(self.game.saved(), true)
    }
}

/// An effect a rule started: its own copy (so Stop effects can end it), the
/// thing it follows (None for the player), and where it stands now.
struct RuleEffect {
    on: Option<u64>,
    offset: Vec3,
    effect: tf_fx::Effect,
    sim: tf_fx::Sim,
    at: Vec3,
}

/// The world around an effect while playing: no wind or water of its own.
fn play_env() -> tf_fx::Env<'static> {
    tf_fx::Env {
        water_level: None,
        ..tf_fx::Env::calm()
    }
}

/// A sound a rule started: the name the box gave, the thing it plays from.
struct RuleVoice {
    name: String,
    from: Option<u64>,
    id: tf_sound::VoiceId,
}

/// The file a game's saved values (PlayerPrefs) live in, between plays.
struct SavedFile {
    path: Option<std::path::PathBuf>,
    /// Changed since it was last written.
    dirty: bool,
    written: Option<std::time::Instant>,
}

impl SavedFile {
    fn read(path: Option<std::path::PathBuf>) -> (Self, tf_logic::SavedValues) {
        let values = path
            .as_deref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let file = Self {
            path,
            dirty: false,
            written: None,
        };
        (file, values)
    }

    /// Writes the values when they changed, at most once a second unless
    /// `now`. A message when the file couldn't be written.
    fn keep(&mut self, values: &tf_logic::SavedValues, now: bool) -> Option<String> {
        let soon = self
            .written
            .is_some_and(|t| t.elapsed().as_secs_f32() < 1.0);
        let path = self.path.as_ref()?;
        if !self.dirty || (soon && !now) {
            return None;
        }
        self.dirty = false;
        self.written = Some(std::time::Instant::now());
        // Written beside and renamed, so a crash never leaves half a file.
        let part = path.with_extension("json.part");
        let done = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                std::fs::write(&part, serde_json::to_vec_pretty(values).unwrap_or_default())
            })
            .and_then(|()| std::fs::rename(&part, path));
        done.err()
            .map(|e| format!("The game's saved values couldn't be kept: {e}."))
    }
}

pub struct Session {
    pub game: tf_logic::Game,
    /// A mistake in a behaviour that paused play.
    pub logic_error: Option<tf_logic::LogicError>,
    /// The editor's view, put back on Stop.
    pub(crate) editor_camera: FlyCamera,
    /// The tab beside the Inspector before Play, put back on Stop, so the
    /// Phones tab opened to play doesn't hide the Inspector afterwards.
    pub(crate) right_tab: crate::layout::RightTab,
    /// The mouse turns the view without a button held.
    pub mouse_held: bool,
    /// The last problem, shown in the bottom bar.
    pub note: Option<Problem>,
    /// Slow frames dropped steps; said once.
    told_slow: bool,
    /// The last line a C# script printed.
    pub printed: Option<String>,
    /// Third-person: the character's animation, and the stand-in drawn
    /// when the scene has no character.
    walker: Option<WalkingCharacter>,
    /// The game's screens from Menus and HUD (game_ui/play.rs).
    pub ui: tf_ui::UiRun,
    /// Where the shown screens were laid out this frame, for drawing.
    pub ui_laid: Vec<(usize, tf_ui::Laid)>,
    /// Mouse buttons the game saw go down, so each gets its let go.
    buttons_down: [bool; 3],
    /// Where the game's saved values are kept between plays.
    saved: SavedFile,
    /// Sounds the rules started, while they play.
    voices: Vec<RuleVoice>,
    /// Problems already put in Notices this play, so each is told once.
    told: Vec<String>,
    /// Effects the rules started, while they play.
    effects: Vec<RuleEffect>,
    /// Shift, Control and Alt last frame.
    mods: egui::Modifiers,
    /// Gamepads, read each frame; None where the computer offers no way to.
    pads: Option<gilrs::Gilrs>,
}

/// The character third-person play walks as.
struct WalkingCharacter {
    animator: Option<tf_anim::locomotion::Animator>,
    /// The character's own clips, for the Animation boxes.
    clips: Vec<tf_anim::Clip>,
    skeleton: Option<tf_anim::Skeleton>,
    stand_in: Option<std::sync::Arc<tf_anim::Character>>,
    size: f32,
}

/// A practice person with a skeleton, for third-person play in a scene
/// with no character.
fn stand_in_person() -> tf_anim::Character {
    crate::characters::ready_person("Practice person").0
}

impl EditorApp {
    pub fn playing(&self) -> bool {
        self.play.session.is_some()
    }

    /// Whether this mode shows the world in the 3D view, so it can play.
    pub fn can_play(&self) -> bool {
        !matches!(self.mode, Mode::Materials | Mode::Effects | Mode::Sound)
    }

    /// The scene's character, which third-person play walks as.
    pub fn play_character(&self) -> Option<tf_play::PlayCharacter> {
        let ch = self.chars.doc.character.as_ref()?;
        let home = self.character_home();
        Some(tf_play::PlayCharacter {
            feet: home.position,
            turn: home.turn.to_radians(),
            height: ch.height() * home.size.max(0.001),
        })
    }

    /// Get the character ready to walk as, and say what it lacks.
    fn walking_character(&mut self) -> WalkingCharacter {
        let (shown, stand_in, size) = match &self.chars.doc.character {
            Some(c) => (c.clone(), None, self.character_home().size.max(0.001)),
            None => {
                let s = std::sync::Arc::new(stand_in_person());
                self.notices.push(
                    "There's no character in the scene, so a practice person stands in for \
                     third-person play. Bring one in from Characters mode."
                        .into(),
                );
                (s.clone(), Some(s), 1.0)
            }
        };
        let locomotion = tf_anim::locomotion::Locomotion::for_character(&shown);
        match &locomotion {
            None => self.notices.push(format!(
                "{} has no skeleton, so it glides without moving its legs. Give it one in Characters mode.",
                shown.name
            )),
            Some(l) if stand_in.is_none() => {
                if let Some(words) = l.made_words() {
                    let clips = if l.made.len() == 1 { "clip" } else { "clips" };
                    self.notices.push(format!(
                        "{} has no {words} {clips} of its own, so simple ones are used while playing.",
                        shown.name
                    ));
                }
            }
            Some(_) => {}
        }
        WalkingCharacter {
            animator: locomotion.map(tf_anim::locomotion::Animator::new),
            clips: shown.clips.clone(),
            skeleton: shown.skeleton.clone(),
            stand_in,
            size,
        }
    }

    /// Everything play starts from, read from the scene. Changes nothing.
    pub fn play_scene(&mut self) -> PlayScene {
        let hm = &self.terrain;
        let ground = Ground {
            heights: hm.heights().to_vec(),
            width: hm.width(),
            depth: hm.depth(),
            spacing: hm.spacing(),
        };
        let mut things = Vec::new();
        let mut shapes: std::collections::HashMap<u32, Option<tf_physics::Resolved>> =
            Default::default();
        for i in self.scatter.placements.iter() {
            let Some(asset) = self.scatter.library.get(tf_assets::AssetId(i.object)) else {
                continue;
            };
            let settings = self.physics.get(&asset.key, Some(asset.category));
            // Things with game rules take part even when nothing bumps into them.
            if !settings.is_active() && !self.logic.behaviours.contains_key(&asset.key) {
                continue;
            }
            let shape = shapes
                .entry(i.object)
                .or_insert_with(|| {
                    tf_engines::ObjectPhysics::for_mesh(&settings, &asset.mesh).map(|p| p.shape)
                })
                .clone();
            let (position, rotation, scale) = i.placement(&self.terrain);
            things.push(SceneThing {
                id: i.id,
                name: format!("{} {}", asset.name, i.id),
                key: asset.key.clone(),
                settings,
                shape,
                pose: Pose { position, rotation },
                scale,
            });
        }
        // A model's body stands at the middle of its base, so its Position in
        // game rules is where it is; its shape is the model as it sits in the
        // world, around that point.
        let names: Vec<(u64, String)> = self
            .models
            .doc
            .list
            .models
            .iter()
            .map(|m| (m.id, m.name.clone()))
            .collect();
        for (id, mesh) in self.models.play_meshes().to_vec() {
            let key = crate::physics_ui::model_key(id);
            let settings = self.physics.get(&key, None);
            if !settings.is_active() && !self.logic.behaviours.contains_key(&key) {
                continue;
            }
            let mut triangles = Vec::new();
            for (f, face) in mesh.faces.iter().enumerate() {
                for t in mesh.triangulate_face(f as u32) {
                    triangles.push([face.verts[t[0]], face.verts[t[1]], face.verts[t[2]]]);
                }
            }
            let flat: Vec<u32> = triangles.iter().flatten().copied().collect();
            let base = model_base(&mesh);
            let points: Vec<Vec3> = mesh.positions.iter().map(|p| *p - base).collect();
            let shape = tf_physics::resolve(&settings, &points, &flat).ok();
            let name = names
                .iter()
                .find(|(m, _)| *m == id)
                .map_or_else(|| "A model".to_owned(), |(_, n)| n.clone());
            things.push(SceneThing {
                id: MODEL_BIT | id,
                name,
                key,
                settings,
                shape,
                pose: Pose::at(base),
                scale: 1.0,
            });
        }
        let (start, yaw, pitch) = self.play_start();
        PlayScene {
            ground,
            things,
            start,
            yaw,
            pitch,
            character: self.play_character(),
        }
    }

    /// Where play starts and which way it looks (as `FlyCamera`): the free
    /// camera, and first-person set to start where the camera is, start at
    /// the editing camera; walking players otherwise start at the player.
    pub fn play_start(&self) -> (Vec3, f32, f32) {
        let p = &self.play.player;
        let at_player = match p.kind {
            PlayerKind::FreeCamera => false,
            PlayerKind::FirstPerson => !p.from_camera,
            PlayerKind::ThirdPerson => true,
        };
        if !at_player {
            return (self.camera.position, self.camera.yaw, self.camera.pitch);
        }
        let home = self.character_home();
        // The player faces +Z turned by its turn; the camera's yaw 0 faces -Z.
        (
            home.position,
            home.turn.to_radians() + std::f32::consts::PI,
            0.0,
        )
    }

    /// The file this game's saved values (PlayerPrefs) are kept in: one for
    /// each game name, in the user's data folder, as Unity keeps PlayerPrefs
    /// for each product.
    fn saved_path(&self) -> Option<std::path::PathBuf> {
        let name = match &self.game {
            Some(g) if !g.info.name.trim().is_empty() => g.info.name.clone(),
            _ => self.game_name(),
        };
        let dir = match &self.play.saved_dir {
            Some(d) => d.clone(),
            None => eframe::storage_dir("TerraForge")?.join("saved"),
        };
        Some(dir.join(format!("{}.json", crate::build_game::file_name(&name))))
    }

    pub fn start_play(&mut self) {
        if self.playing() {
            return;
        }
        // Sound, Materials and Effects have no 3D view: play from Scene, then come back.
        let back_to = (!self.can_play()).then_some(self.mode);
        if back_to.is_some() {
            self.set_mode(crate::layout::Mode::Scene);
        }
        self.play.back_to = back_to;
        // A waiting preview is kept, not lost: Play is "try what I made".
        if self.preview.is_some() {
            self.apply_preview();
            self.notices
                .push("Kept the waiting change before playing. Ctrl+Z takes it back.".into());
        }
        self.flush_logic_edits();
        if crate::csharp_ui::has_scripts(&self.logic.behaviours) {
            if self.scripts.untrusted {
                self.scripts.asking = true;
                return;
            }
            // Play starts once they are built (csharp_ui.rs).
            self.get_scripts_ready(true);
            return;
        }
        self.begin_play(None);
    }

    /// Start the running game, with the C# scripts if they are ready.
    pub fn begin_play(&mut self, scripts: Option<tf_csharp::Prepared>) {
        if self.playing() || !self.can_play() {
            return;
        }
        let host = match scripts {
            None => None,
            Some(ready) => match tf_csharp::ScriptHost::start(&ready.dotnet, &ready.dll) {
                Ok(h) => Some(h),
                Err(e) => {
                    self.message = format!("{e}. Play didn't start.");
                    return;
                }
            },
        };
        self.begin_play_with(host);
    }

    /// Start the running game, with C# scripts already running in `host`
    /// (a built game's scripts program, or ones Play just built).
    pub fn begin_play_with(&mut self, host: Option<tf_csharp::ScriptHost>) {
        if self.playing() || !self.can_play() {
            return;
        }
        let scene = self.play_scene();
        self.flush_logic_edits();
        self.flush_game_ui_edits();
        let mut world = PlayWorld::new(&scene, self.play.player.kind, self.play.player.settings);
        world.set_layers(&self.logic.layers);
        let note = world.problems.first().cloned();
        for p in &world.problems {
            self.notices.push(p.message());
        }
        self.scripts.run_error = None;
        let game = match host {
            None => tf_logic::Game::new(world, &self.logic.behaviours),
            Some(host) => {
                match tf_logic::Game::with_scripts(world, &self.logic.behaviours, Box::new(host)) {
                    Ok(g) => g,
                    Err(e) => {
                        self.message = format!("{} Play didn't start.", e.line());
                        self.notices.push(e.line());
                        return;
                    }
                }
            }
        };
        let mut game = game;
        let (saved, values) = SavedFile::read(self.saved_path());
        game.set_saved(values);
        game.set_scene_name(&self.playing_scene_name());
        game.set_phones(self.play.phones.hub.clone());
        game.set_controls(&self.logic.controls);
        let scripts = game.running_scripts();
        let walker =
            (self.play.player.kind == PlayerKind::ThirdPerson).then(|| self.walking_character());
        // Stride of boxes read how fast the feet move in each clip.
        if let Some(l) = walker.as_ref().and_then(|w| w.animator.as_ref()) {
            game.set_strides(
                tf_anim::locomotion::Gait::ALL
                    .iter()
                    .map(|g| (g.word(), l.locomotion.stride(*g))),
            );
        }
        self.play.session = Some(Session {
            game,
            logic_error: None,
            editor_camera: self.camera.clone(),
            right_tab: self.layout_state.right_tab,
            mouse_held: false,
            buttons_down: [false; 3],
            saved,
            voices: Vec::new(),
            told: Vec::new(),
            effects: Vec::new(),
            mods: egui::Modifiers::NONE,
            pads: gilrs::Gilrs::new().ok(),
            note,
            told_slow: false,
            printed: None,
            walker,
            ui: tf_ui::UiRun::new(&self.game_ui.doc),
            ui_laid: Vec::new(),
        });
        self.show_walking_character(0.0);
        // Things hidden for editing are drawn while playing.
        self.models.redraw();
        self.scatter.play_poses = Some(Default::default());
        self.scatter.objects_dirty = true;
        let from = self.play.back_to.map_or(String::new(), |m| {
            format!(
                "Showing the Scene view to play; Stop goes back to {}. ",
                m.label()
            )
        });
        self.message = from
            + &match scripts {
                0 => format!("Playing as {}. {STOP_HINT}", self.play.player.kind.word()),
                n => format!(
                    "Playing as {}, with {n} C# script{} running. {STOP_HINT}",
                    self.play.player.kind.word(),
                    if n == 1 { "" } else { "s" }
                ),
            };
    }

    pub fn stop_play(&mut self, ctx: Option<&egui::Context>) {
        let Some(mut s) = self.play.session.take() else {
            return;
        };
        if let Some(m) = s.keep_saved() {
            self.notices.push(m);
        }
        self.stop_rule_sounds(&s);
        self.camera = s.editor_camera.clone();
        self.layout_state.right_tab = s.right_tab;
        self.put_levels_away();
        // Things hidden for editing were drawn while playing: draw again.
        self.models.play_poses = None;
        self.models.play_copies.clear();
        self.models.play_tints.clear();
        self.models.redraw();
        self.chars.play = None;
        self.scatter.play_poses = None;
        self.scatter.play_copies.clear();
        self.scatter.play_tints.clear();
        self.scatter.objects_dirty = true;
        if let Some(ctx) = ctx {
            free_mouse(ctx);
        }
        self.message = "Stopped playing. Your scene is as it was.".into();
        if let Some(m) = self.play.back_to.take() {
            self.set_mode(m);
        }
    }

    pub fn toggle_play_mode(&mut self, ctx: Option<&egui::Context>) {
        if self.playing() {
            self.stop_play(ctx);
        } else {
            self.start_play();
        }
    }

    /// Play keys. Returns true while playing, so editing keys are skipped.
    pub fn play_shortcuts(&mut self, ctx: &egui::Context) -> bool {
        let typing = ctx.egui_wants_keyboard_input();
        let (f5, ctrl_p) = ctx.input_mut(|i| {
            (
                !typing && i.consume_key(egui::Modifiers::NONE, Key::F5),
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    Key::P,
                )),
            )
        });
        if f5 || ctrl_p {
            self.toggle_play_mode(Some(ctx));
        }
        if !self.playing() {
            return false;
        }
        let (esc, tab) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
                i.consume_key(egui::Modifiers::NONE, Key::Tab),
            )
        });
        if esc {
            self.stop_play(Some(ctx));
            return true;
        }
        if tab && let Some(s) = &mut self.play.session {
            s.mouse_held = false;
            free_mouse(ctx);
        }
        true
    }

    /// One frame of play in the 3D view: read the controls, run the game and
    /// point the camera through the player's eyes.
    pub fn play_frame(&mut self, ui: &egui::Ui, response: &egui::Response, dt: f32) {
        let ctx = ui.ctx().clone();
        // The game's screens go first: a press can stop play or pause it.
        let screens = self.game_ui_play_input(ui, response);
        if screens.stop {
            self.stop_play(Some(&ctx));
            self.message = "A Quit button stopped playing. Your scene is as it was.".into();
            return;
        }
        // A built game pauses under its own Paused box (game_mode.rs).
        let focused = ctx.input(|i| i.focused) || self.game.is_some();
        let look_speed = self.settings.look_speed;
        let invert = self.settings.invert_y;
        let Some(s) = &mut self.play.session else {
            return;
        };
        if !focused && !s.game.world.clock.paused {
            // Away from the window: everything waits, and the mouse is let go.
            s.game.world.clock.paused = true;
            s.mouse_held = false;
            free_mouse(&ctx);
        }
        if screens.wants_mouse && s.mouse_held {
            // A screen with buttons came up: let go of the mouse to press them.
            s.mouse_held = false;
            free_mouse(&ctx);
        }
        if response.clicked() && !s.mouse_held && !screens.wants_mouse && !screens.used_mouse {
            s.mouse_held = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::Locked));
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
        }
        let mut look = Vec2::ZERO;
        let mut moved = Vec2::ZERO;
        if s.mouse_held {
            ctx.input(|i| {
                for e in &i.raw.events {
                    if let egui::Event::MouseMoved(d) = e {
                        look += Vec2::new(d.x, d.y);
                    }
                }
            });
            moved = look;
        } else if response.hovered() {
            moved = ctx.input(|i| {
                let d = i.pointer.delta();
                Vec2::new(d.x, d.y)
            });
            if response.dragged_by(PointerButton::Secondary) {
                let d = response.drag_delta();
                look = Vec2::new(d.x, d.y);
            }
        }
        // The mouse for the game's Keys and mouse boxes and C#'s Input: in
        // pixels from the view's bottom left, up positive, as Unity's.
        let ppp = ctx.pixels_per_point();
        let rect = response.rect;
        s.game.point(tf_logic::input::Pointer {
            position: if s.mouse_held {
                None
            } else {
                response
                    .hover_pos()
                    .map(|p| tf_core::glam::Vec2::new(p.x - rect.left(), rect.bottom() - p.y) * ppp)
            },
            moved: tf_core::glam::Vec2::new(moved.x, -moved.y) * ppp,
            wheel: if response.hovered() {
                ctx.input(|i| i.smooth_scroll_delta.y) / 50.0
            } else {
                0.0
            },
        });
        look *= LOOK_RADIANS_PER_POINT * look_speed;
        if invert {
            look.y = -look.y;
        }
        let zoom = if response.hovered() {
            ctx.input(|i| i.smooth_scroll_delta.y) / 50.0
        } else {
            0.0
        };
        let mut actions = Actions {
            look,
            zoom,
            ..Default::default()
        };
        if !ctx.egui_wants_keyboard_input() {
            ctx.input(|i| {
                let key = |k| if i.key_down(k) { 1.0 } else { 0.0 };
                actions.moving = Vec2::new(key(Key::D) - key(Key::A), key(Key::W) - key(Key::S));
                actions.rise = key(Key::E) - key(Key::Q);
                actions.jump = i.key_down(Key::Space);
                actions.run = i.modifiers.shift;
            });
        }
        let mut keys = Vec::new();
        // Mouse buttons are keys Mouse0, Mouse1 and Mouse2, as Unity's
        // KeyCode; a press counts over the view, a release anywhere.
        let over = response.hovered() || s.mouse_held;
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::PointerButton {
                    button, pressed, ..
                } = e
                {
                    let n = match button {
                        PointerButton::Primary => 0,
                        PointerButton::Secondary => 1,
                        PointerButton::Middle => 2,
                        _ => continue,
                    };
                    let name = format!("Mouse{n}");
                    if *pressed && over && !screens.used_mouse {
                        s.buttons_down[n] = true;
                        keys.push(tf_logic::KeyChange::Pressed(name));
                    } else if !*pressed && s.buttons_down[n] {
                        s.buttons_down[n] = false;
                        keys.push(tf_logic::KeyChange::Released(name));
                    }
                }
            }
        });
        // Shift, Control and Alt come as changes of the modifiers.
        let mods = ctx.input(|i| i.modifiers);
        for (name, now, before) in [
            ("Shift", mods.shift, s.mods.shift),
            ("Control", mods.ctrl, s.mods.ctrl),
            ("Alt", mods.alt, s.mods.alt),
        ] {
            if now != before {
                keys.push(if now {
                    tf_logic::KeyChange::Pressed(name.into())
                } else {
                    tf_logic::KeyChange::Released(name.into())
                });
            }
        }
        s.mods = mods;
        // Gamepad buttons are keys (Pad A and the rest), as Unity's joystick
        // buttons; the first pad's sticks and triggers go to the game too.
        if let Some(pads) = &mut s.pads {
            while let Some(gilrs::Event { event, .. }) = pads.next_event() {
                let change = match event {
                    gilrs::EventType::ButtonPressed(b, _) => pad_key(b).map(|k| (true, k)),
                    gilrs::EventType::ButtonReleased(b, _) => pad_key(b).map(|k| (false, k)),
                    _ => None,
                };
                if let Some((down, k)) = change {
                    keys.push(if down {
                        tf_logic::KeyChange::Pressed(k.into())
                    } else {
                        tf_logic::KeyChange::Released(k.into())
                    });
                }
            }
            let pad = pads.gamepads().next().map(|(_, g)| {
                let axis = |a| g.value(a);
                let trigger = |b| g.button_data(b).map_or(0.0, |d| d.value());
                tf_logic::input::Pad {
                    left: tf_core::glam::Vec2::new(
                        axis(gilrs::Axis::LeftStickX),
                        axis(gilrs::Axis::LeftStickY),
                    ),
                    right: tf_core::glam::Vec2::new(
                        axis(gilrs::Axis::RightStickX),
                        axis(gilrs::Axis::RightStickY),
                    ),
                    left_trigger: trigger(gilrs::Button::LeftTrigger2),
                    right_trigger: trigger(gilrs::Button::RightTrigger2),
                }
            });
            s.game.pad(pad.unwrap_or_default());
        }
        if !ctx.egui_wants_keyboard_input() {
            ctx.input(|i| {
                for e in &i.events {
                    if let egui::Event::Key {
                        key,
                        pressed,
                        repeat: false,
                        ..
                    } = e
                    {
                        let name = key.name().to_owned();
                        keys.push(if *pressed {
                            tf_logic::KeyChange::Pressed(name)
                        } else {
                            tf_logic::KeyChange::Released(name)
                        });
                    }
                }
            });
        }
        // A screen that pauses the game holds everything still.
        let frame = if screens.pauses {
            tf_logic::GameFrame::default()
        } else {
            s.game.frame(dt, &actions, &keys)
        };
        for p in frame.problems {
            self.notices.push(p.message());
            s.note = Some(p);
        }
        if let Some(line) = s.game.take_printed().pop() {
            s.printed = Some(line);
        }
        s.saved.dirty |= s.game.take_saved_changed();
        if let Some(m) = s.saved.keep(s.game.saved(), false) {
            self.notices.push(m);
        }
        let sounds = s.game.take_sounds();
        if let Some(e) = frame.error {
            self.notices.push(e.line());
            if let Some(f) = &e.file {
                self.scripts.run_error = Some((f.clone(), e.line, e.line()));
            }
            s.logic_error = Some(e);
            s.mouse_held = false;
            free_mouse(&ctx);
        }
        if let Some(name) = s.game.take_scene_request() {
            self.load_level(&name, Some(&ctx));
            return;
        }
        if s.game.stop_requested() {
            self.stop_play(Some(&ctx));
            self.message = "A Stop play box stopped playing. Your scene is as it was.".into();
            return;
        }
        if frame.dropped && !s.told_slow {
            s.told_slow = true;
            self.notices
                .push("The computer fell behind, so play skipped ahead.".into());
        }
        let view = s.game.world.view();
        let paused = s.game.world.clock.paused;
        let speed = s.game.world.clock.speed;
        self.show_walking_character(if paused { 0.0 } else { dt * speed });
        let Some(s) = &mut self.play.session else {
            return;
        };
        self.camera.position = view.eye;
        self.camera.yaw = view.yaw;
        self.camera.pitch = view.pitch;
        let mut poses: std::collections::HashMap<u64, (Pose, f32)> = s
            .game
            .world
            .moving()
            .filter(|(id, _, _)| id & (MODEL_BIT | tf_play::COPY_BIT) == 0)
            .map(|(id, pose, scale)| (id, (pose, scale)))
            .collect();
        // Hidden and destroyed things are drawn at size 0, which draws nothing.
        poses.extend(
            s.game
                .world
                .gone()
                .filter(|id| id & MODEL_BIT == 0)
                .map(|id| (id, (Pose::at(tf_core::glam::Vec3::ZERO), 0.0))),
        );
        let colours = &s.game.looks().colours;
        let copies: Vec<(u64, Pose, f32, Option<[f32; 3]>)> = s
            .game
            .world
            .copies()
            .filter(|(_, original, _, _)| original & MODEL_BIT == 0)
            .map(|(id, original, pose, scale)| (original, pose, scale, colours.get(&id).copied()))
            .collect();
        let tints: std::collections::HashMap<u64, [f32; 3]> = colours
            .iter()
            .filter(|(id, _)| *id & (MODEL_BIT | tf_play::COPY_BIT) == 0)
            .map(|(id, c)| (*id, *c))
            .collect();
        self.show_play_models();
        if (!poses.is_empty()
            || !copies.is_empty()
            || !self.scatter.play_copies.is_empty()
            || !tints.is_empty()
            || !self.scatter.play_tints.is_empty())
            && (self.scatter.play_poses.as_ref() != Some(&poses)
                || self.scatter.play_copies != copies
                || self.scatter.play_tints != tints)
        {
            self.scatter.play_poses = Some(poses);
            self.scatter.play_copies = copies;
            self.scatter.play_tints = tints;
            self.scatter.objects_dirty = true;
        }
        self.play_rule_sounds(sounds);
        self.play_rule_animations();
        self.play_rule_effects(if paused { 0.0 } else { dt * speed });
        ctx.request_repaint();
    }

    /// Play a sound boxes and C# PlaySound: each plays the scene's sound of
    /// that name once, from where its thing is. A name the scene has no
    /// sound for is told once in Notices.
    fn play_rule_sounds(&mut self, sounds: Vec<tf_logic::SoundPlay>) {
        use tf_logic::SoundDo;
        for p in sounds {
            let Some(s) = &mut self.play.session else {
                return;
            };
            // The playing sounds this box means: its name from its thing,
            // or every sound from the thing when Stop sound names none.
            let key = tf_logic::sound_key(&p.name);
            let hits: Vec<tf_sound::VoiceId> = s
                .voices
                .iter()
                .filter(|v| {
                    v.from == p.from && (key.is_empty() || tf_logic::sound_key(&v.name) == key)
                })
                .map(|v| v.id)
                .collect();
            match p.what {
                SoundDo::Stop => {
                    self.sound
                        .with_mixer(|m| hits.iter().for_each(|&id| m.stop(id, 0.05)));
                    continue;
                }
                SoundDo::Volume(v) => {
                    self.sound
                        .with_mixer(|m| hits.iter().for_each(|&id| m.set_volume(id, v, 0.05)));
                    continue;
                }
                SoundDo::Pitch(x) => {
                    self.sound
                        .with_mixer(|m| hits.iter().for_each(|&id| m.set_pitch(id, x)));
                    continue;
                }
                SoundDo::Once | SoundDo::Loop => {}
            }
            let names: Vec<String> = self.sound.store.names().map(str::to_owned).collect();
            let Some(file) = tf_logic::find_sound(&p.name, names.iter().map(String::as_str)) else {
                let text = format!(
                    "A Play a sound box asked for {}, and this scene has no sound of that name. Pick one in the box's settings.",
                    if p.name.trim().is_empty() {
                        "no sound"
                    } else {
                        p.name.trim()
                    }
                );
                self.sound.tell(&mut self.notices, text);
                continue;
            };
            let Ok(data) = self.sound.store.sound(file) else {
                continue;
            };
            let place = match p.at {
                Some(at) => tf_sound::Place::At(at, tf_sound::Falloff::default()),
                None => tf_sound::Place::Everywhere,
            };
            let play = tf_sound::Play {
                looping: p.what == SoundDo::Loop,
                ..tf_sound::Play::once(place)
            };
            if let Some(id) = self.sound.with_mixer(|m| m.play(data, play))
                && let Some(s) = &mut self.play.session
            {
                s.voices.push(RuleVoice {
                    name: p.name.clone(),
                    from: p.from,
                    id,
                });
            }
        }
        self.follow_rule_sounds();
    }

    /// The Animation boxes play the character's clips over its walking, and
    /// the game hears which clip plays and which ended.
    fn play_rule_animations(&mut self) {
        use tf_logic::AnimDo;
        let Some(s) = &mut self.play.session else {
            return;
        };
        let asked = s.game.take_animations();
        let mut problems = Vec::new();
        let Some(w) = s.walker.as_mut().filter(|w| w.animator.is_some()) else {
            if !asked.is_empty() {
                problems.push(
                    "Animation clips boxes play the clips of the character you play as in Third-person, and this play has none to animate."
                        .to_owned(),
                );
            }
            Self::tell_once(&mut s.told, &mut self.notices, problems);
            return;
        };
        let Some(a) = w.animator.as_mut() else { return };
        for d in asked {
            match d {
                AnimDo::Play(name, fade) => {
                    match w.clips.iter().find(|c| c.name.trim().eq_ignore_ascii_case(name.trim())) {
                        Some(c) => a.play(c.clone(), fade),
                        None => problems.push(format!(
                            "A Play clip box asked for {}, and the character has no clip of that name. Make one in Characters and Rigging, or pick one in the box's settings.",
                            if name.trim().is_empty() { "no clip" } else { name.trim() }
                        )),
                    }
                }
                AnimDo::Stop => a.stop(tf_anim::locomotion::FADE),
                AnimDo::Speed(x) => a.clip_speed = x,
            }
        }
        let ended = a.take_ended();
        s.game.set_animation(a.playing().map(str::to_owned), ended);
        Self::tell_once(&mut s.told, &mut self.notices, problems);
    }

    /// Play effect and Stop effects: the scene's effect runs where its
    /// thing is, `seconds` on.
    fn play_rule_effects(&mut self, seconds: f32) {
        let Some(s) = &mut self.play.session else {
            return;
        };
        let env = play_env();
        let mut problems = Vec::new();
        for e in s.game.take_effects() {
            if e.stop {
                for r in s.effects.iter_mut().filter(|r| r.on == e.on) {
                    // No new particles from now; those out fade as they would.
                    r.effect.repeats = false;
                    r.effect.duration = r.effect.duration.min(r.sim.time);
                }
                continue;
            }
            let scene = &self.fx.effect;
            if scene.emitters.is_empty() {
                problems.push(
                    "A Play effect box ran, and this scene has no effect yet. Make one in Effects mode."
                        .to_owned(),
                );
                continue;
            }
            if !e.name.trim().is_empty() && !e.name.trim().eq_ignore_ascii_case(scene.name.trim()) {
                problems.push(format!(
                    "A Play effect box asked for {}, and this scene's effect is called {}. Pick it in the box's settings.",
                    e.name.trim(),
                    scene.name.trim()
                ));
                continue;
            }
            s.effects.push(RuleEffect {
                on: e.on,
                offset: e.offset,
                sim: tf_fx::Sim::new(scene, &env),
                effect: scene.clone(),
                at: Vec3::ZERO,
            });
        }
        let world = &s.game.world;
        for r in &mut s.effects {
            let base = match r.on {
                Some(id) => world.pose(id).map_or(r.at - r.offset, |p| p.position),
                None => world.player_position(),
            };
            r.at = base + r.offset;
            r.sim.advance(&r.effect, &env, seconds);
        }
        s.effects.retain(|r| !r.sim.finished(&r.effect));
        Self::tell_once(&mut s.told, &mut self.notices, problems);
    }

    /// The rules' effects, over the 3D view through the play camera.
    fn draw_play_effects(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        let Some(s) = &mut self.play.session else {
            return;
        };
        let effects = std::mem::take(&mut s.effects);
        let painter = ui.painter_at(rect);
        let camera = self.camera.clone();
        for r in &effects {
            // shortcut: drawn over the view, not hidden behind hills or walls; draw them in the 3D pass if that shows.
            let proj = crate::effects::Projector::for_play(&camera, rect, r.at);
            self.draw_effect(ui.ctx(), &painter, &proj, &r.effect, &r.sim);
        }
        if let Some(s) = &mut self.play.session {
            s.effects = effects;
        }
    }

    fn tell_once(told: &mut Vec<String>, notices: &mut Vec<String>, problems: Vec<String>) {
        for p in problems {
            if !told.contains(&p) {
                told.push(p.clone());
                notices.push(p);
            }
        }
    }

    /// Sounds the rules started follow their things, and the game hears
    /// which still play (Is sound playing).
    fn follow_rule_sounds(&mut self) {
        let Some(s) = &mut self.play.session else {
            return;
        };
        let world = &s.game.world;
        let voices = &mut s.voices;
        self.sound.with_mixer(|m| {
            voices.retain(|v| m.is_playing(v.id));
            for v in voices.iter() {
                if let Some(p) = v.from.and_then(|t| world.pose(t)) {
                    m.set_place(
                        v.id,
                        tf_sound::Place::At(p.position, tf_sound::Falloff::default()),
                    );
                }
            }
        });
        let playing = s.voices.iter().map(|v| (v.name.clone(), v.from)).collect();
        s.game.set_playing_sounds(playing);
    }

    /// The effects game rules are playing: where each is and how many
    /// particles it has.
    #[cfg(test)]
    pub(crate) fn playing_effects(&self) -> Vec<(Vec3, usize)> {
        self.play.session.as_ref().map_or_else(Vec::new, |s| {
            s.effects
                .iter()
                .map(|r| (r.at, r.sim.particles.len()))
                .collect()
        })
    }

    /// Play stopped or another level began: the rules' sounds fade out.
    pub(crate) fn stop_rule_sounds(&mut self, s: &Session) {
        self.sound
            .with_mixer(|m| s.voices.iter().for_each(|v| m.stop(v.id, 0.2)));
    }

    /// Draw Model-mode models where play has moved them.
    pub fn show_play_models(&mut self) {
        let Some(s) = &self.play.session else {
            return;
        };
        let poses: Vec<(u64, Pose, f32)> = s
            .game
            .world
            .moving()
            .filter(|(id, _, _)| id & MODEL_BIT != 0 && id & tf_play::COPY_BIT == 0)
            .map(|(id, pose, scale)| (id & !MODEL_BIT, pose, scale))
            .collect();
        let colours = &s.game.looks().colours;
        let copies: Vec<(u64, Pose, f32, Option<[f32; 3]>)> = s
            .game
            .world
            .copies()
            .filter(|(_, original, _, _)| original & MODEL_BIT != 0)
            .map(|(id, original, pose, scale)| {
                (
                    original & !MODEL_BIT,
                    pose,
                    scale,
                    colours.get(&id).copied(),
                )
            })
            .collect();
        let tints: std::collections::HashMap<u64, [f32; 3]> = colours
            .iter()
            .filter(|(id, _)| *id & MODEL_BIT != 0 && *id & tf_play::COPY_BIT == 0)
            .map(|(id, c)| (id & !MODEL_BIT, *c))
            .collect();
        let gone: Vec<u64> = s
            .game
            .world
            .gone()
            .filter(|id| id & MODEL_BIT != 0 && id & tf_play::COPY_BIT == 0)
            .map(|id| id & !MODEL_BIT)
            .collect();
        if poses.is_empty()
            && copies.is_empty()
            && gone.is_empty()
            && self.models.play_copies.is_empty()
            && tints.is_empty()
        {
            return;
        }
        let meshes = self.models.play_meshes();
        let matrix = |id: u64, pose: Pose, scale: f32| {
            let (_, mesh) = meshes.iter().find(|(m, _)| *m == id)?;
            let base = model_base(mesh);
            // Set size grows a model around its base, where it stands.
            Some(
                tf_core::glam::Mat4::from_scale_rotation_translation(
                    Vec3::splat(scale),
                    pose.rotation,
                    pose.position,
                ) * tf_core::glam::Mat4::from_translation(-base),
            )
        };
        let moved: std::collections::HashMap<u64, tf_core::glam::Mat4> = poses
            .into_iter()
            .filter_map(|(id, pose, scale)| Some((id, matrix(id, pose, scale)?)))
            .chain(gone.into_iter().map(|id| (id, tf_core::glam::Mat4::ZERO)))
            .collect();
        let copied: Vec<(u64, tf_core::glam::Mat4, Option<[f32; 3]>)> = copies
            .into_iter()
            .filter_map(|(id, pose, scale, tint)| Some((id, matrix(id, pose, scale)?, tint)))
            .collect();
        if self.models.play_poses.as_ref() != Some(&moved)
            || self.models.play_copies != copied
            || self.models.play_tints != tints
        {
            self.models.play_copies = copied;
            self.models.play_tints = tints;
            self.models.play_poses = Some(moved);
            // Send the models to the GPU again, in their new places.
            self.models.redraw();
        }
    }

    /// Pose and place the character third-person play walks as, `seconds`
    /// on from the last frame.
    fn show_walking_character(&mut self, seconds: f32) {
        let Some(s) = &mut self.play.session else {
            return;
        };
        let walk_speed = s.game.world.player_settings().walker.speed;
        // Game rules that play animations choose; otherwise the built-in way.
        let asked = s
            .game
            .animation()
            .and_then(|x| tf_anim::locomotion::Gait::named(&x.name).map(|g| (g, x.fade, x.speed)));
        let (Some(w), Some(m)) = (&mut s.walker, s.game.world.player_motion()) else {
            self.chars.play = None;
            return;
        };
        let pose = match (&mut w.animator, &w.skeleton) {
            (Some(a), Some(skel)) => Some(match asked {
                Some((gait, fade, speed)) => a.update_with(skel, seconds, gait, fade, speed),
                None => a.update(
                    skel,
                    seconds,
                    &tf_anim::locomotion::Moving {
                        speed: m.speed,
                        vertical_speed: m.vertical_speed,
                        on_ground: m.on_ground,
                        walk_speed,
                    },
                ),
            }),
            _ => None,
        };
        self.chars.play = Some(crate::characters::PlayShow {
            pose,
            place: tf_timeline::Place {
                position: m.feet,
                turn: m.facing.to_degrees(),
                size: w.size,
            },
            stand_in: w.stand_in.clone(),
        });
    }

    /// The strip on top of the 3D view while playing.
    pub fn play_strip(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        self.draw_play_effects(ui, rect);
        self.game_ui_play_draw(ui, rect);
        let Some(s) = &self.play.session else { return };
        let paused = s.game.world.clock.paused;
        let speed = s.game.world.clock.speed;
        let note = s.note.clone();
        let third = s.game.world.kind() == PlayerKind::ThirdPerson;
        let held = s.mouse_held;
        let logic_error = s.logic_error.clone();
        let shown = s.game.shown_text().map(str::to_owned);
        let printed = s.printed.clone();
        let strip = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 40.0));
        ui.painter()
            .rect_filled(strip, 0.0, ui.visuals().panel_fill);
        let mut stop = false;
        let mut pause = None;
        let mut step = false;
        let mut new_speed = None;
        let mut show = None;
        let mut show_rule: Option<tf_logic::LogicError> = None;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(strip.shrink2(egui::vec2(10.0, 6.0))),
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(format!("Playing: {}", self.play.player.kind.word())).strong());
                    stop = ui
                        .button("Stop")
                        .note("Stops playing. Your scene is as it was before. Key: F5 or Esc.")
                        .clicked();
                    let label = if paused { "Go on" } else { "Pause" };
                    if ui
                        .button(label)
                        .note("Everything waits while paused: physics, the player and the weather.")
                        .clicked()
                    {
                        pause = Some(!paused);
                    }
                    step = ui
                        .add_enabled(paused, egui::Button::new("Step")).disabled_note("Pause first. Then Step runs one sixtieth of a second at a time.")
                        .note("While paused, runs one sixtieth of a second.")
                        .clicked();
                    ui.label("Speed");
                    for v in SPEEDS {
                        let text = match v {
                            1.0 => "Normal",
                            0.5 => "Half",
                            _ => "Quarter",
                        };
                        if ui
                            .add(egui::Button::selectable(speed == v, text))
                            .note("Slows everything down, to see what happens.")
                            .clicked()
                        {
                            new_speed = Some(v);
                        }
                    }
                    ui.separator();
                    let how = if s.ui.wants_mouse(&self.game_ui.doc) && !held {
                        "Click the buttons on the game's screen."
                    } else if held {
                        if third {
                            "Mouse turns the camera, the wheel moves it nearer. Tab frees the mouse."
                        } else {
                            "Mouse looks. Tab frees the mouse."
                        }
                    } else {
                        "Click the view to look with the mouse, or hold the right button."
                    };
                    ui.label(how);
                    if let Some(t) = &shown {
                        ui.separator();
                        ui.label(RichText::new(t).strong().size(18.0));
                    }
                    if let Some(t) = &printed {
                        ui.separator();
                        ui.label(RichText::new(format!("C# printed: {t}")).monospace())
                            .note("The last line a C# script wrote with Console.WriteLine.");
                    }
                    if let Some(e) = &logic_error {
                        ui.separator();
                        ui.label(RichText::new(e.line()).color(ui.visuals().warn_fg_color));
                        if ui
                            .button("Show me")
                            .note("Stops playing and opens the rules where it happened.")
                            .clicked()
                        {
                            show_rule = Some(e.clone());
                        }
                    } else if let Some(p) = &note {
                        ui.separator();
                        ui.label(p.message());
                        if let Some(id) = p.thing()
                            && id & MODEL_BIT == 0
                            && ui
                                .button("Show me")
                                .note("Stops playing and selects it.")
                                .clicked()
                        {
                            show = Some(id);
                        }
                    }
                });
            },
        );
        if let Some(s) = &mut self.play.session {
            if let Some(p) = pause {
                s.game.world.clock.paused = p;
                if !p {
                    s.game.clear_error();
                    s.logic_error = None;
                }
            }
            if let Some(v) = new_speed {
                s.game.world.clock.speed = v;
            }
            if step {
                let f = s.game.step_once(&Actions::default());
                for p in f.problems {
                    s.note = Some(p);
                }
                if let Some(e) = f.error {
                    if let Some(file) = &e.file {
                        self.scripts.run_error = Some((file.clone(), e.line, e.line()));
                    }
                    s.logic_error = Some(e);
                }
            }
        }
        if stop {
            self.stop_play(Some(ui.ctx()));
        }
        if let Some(id) = show {
            self.stop_play(Some(ui.ctx()));
            self.show_placed(id);
        }
        if let Some(e) = show_rule {
            self.stop_play(Some(ui.ctx()));
            self.set_mode(Mode::Logic);
            self.logic.owner = Some(e.key.clone());
            self.logic.open = e.behaviour;
            self.logic.view = crate::graph_view::GraphView::default();
            self.logic.view.selected = e.node.into_iter().collect();
            self.message = format!("{}: {}", e.title, e.message);
            if let Some(file) = &e.file {
                self.open_script_file(file);
                self.message = e.line();
            }
        }
    }

    /// Select one placed copy and say so.
    fn show_placed(&mut self, id: u64) {
        if self.scatter.placements.iter().any(|i| i.id == id) {
            let mut pick = tf_select::Selection::default();
            pick.items.insert(tf_select::ItemId {
                kind: tf_select::ItemKind::Object,
                id,
            });
            self.set_selection(pick, "Selected the object play named".into());
            self.tool = crate::app::Tool::Select;
        }
    }

    /// The Play button and player choice, for the top bar.
    pub fn play_buttons(&mut self, ui: &mut egui::Ui) {
        if self.playing() {
            if ui
                .button("Stop")
                .note("Stops playing. Your scene is as it was before. Key: F5 or Esc.")
                .clicked()
            {
                self.stop_play(Some(ui.ctx()));
            }
            return;
        }
        let play = ui
            .button("Play")
            .note("Plays your scene: walk on it or fly through it while physics runs. Nothing in the scene changes. Key: F5 or Ctrl+P.");
        egui::ComboBox::from_id_salt("play_as")
            .selected_text(self.play.player.kind.word())
            .show_ui(ui, |ui| {
                for k in PlayerKind::ALL {
                    // Saved with the scene, so the change is a History line.
                    if ui
                        .selectable_label(self.play.player.kind == k, k.word())
                        .clicked()
                    {
                        self.set_player_kind(k);
                    }
                }
            })
            .response
            .note("How you play: First-person walks on the ground at a person's height; Third-person walks as the scene's character with the camera behind it; Free camera flies through everything.");
        if play.clicked() {
            self.start_play();
        }
    }
}

pub fn free_mouse(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::None));
    ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
}

/// A placed copy's transform while playing.
pub fn play_transform(pose: &Pose, scale: f32) -> tf_core::glam::Mat4 {
    tf_core::glam::Mat4::from_scale_rotation_translation(
        Vec3::splat(scale),
        pose.rotation,
        pose.position,
    )
}

/// A gamepad button's key name, in Unity's joystick button order (an Xbox
/// pad's layout). gilrs calls the shoulder buttons triggers.
fn pad_key(b: gilrs::Button) -> Option<&'static str> {
    use gilrs::Button as B;
    let i = match b {
        B::South => 0,
        B::East => 1,
        B::West => 2,
        B::North => 3,
        B::LeftTrigger => 4,
        B::RightTrigger => 5,
        B::Select => 6,
        B::Start => 7,
        B::LeftThumb => 8,
        B::RightThumb => 9,
        B::LeftTrigger2 => 10,
        B::RightTrigger2 => 11,
        B::DPadUp => 12,
        B::DPadDown => 13,
        B::DPadLeft => 14,
        B::DPadRight => 15,
        _ => return None,
    };
    Some(tf_logic::input::PAD_BUTTONS[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::LayoutState;
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn editor() -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_play_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        EditorApp::start(
            dir,
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        )
    }

    fn place(a: &mut EditorApp, key: &str, x: f32, z: f32) -> u64 {
        let object = a.scatter.library.by_key(key).unwrap().id.0;
        a.scatter.placements.extend([tf_scatter::Instance {
            id: 0,
            object,
            x,
            z,
            sink: 0.0,
            yaw: 0.3,
            follow_slope: 0.0,
            scale: 1.0,
        }])[0]
    }

    fn scene_bytes(a: &EditorApp) -> Vec<u8> {
        a.scene_file(None).unwrap().to_bytes()
    }

    #[test]
    fn stop_shows_the_inspector_again_after_phones_opened_to_play() {
        let mut a = editor();
        a.start_play();
        assert!(a.playing());
        a.open_right_tab(crate::layout::RightTab::Phones);
        a.stop_play(None);
        assert_eq!(a.layout_state.right_tab, crate::layout::RightTab::Inspector);
    }

    #[test]
    fn stopping_leaves_the_scene_as_it_was() {
        let mut a = editor();
        place(&mut a, "builtin:pine_tree", 20.0, 20.0);
        let rock = place(&mut a, "builtin:boulder", 30.0, 30.0);
        // A rock that gets pushed around, so play has something moving.
        a.physics.by_key.insert(
            "builtin:boulder".into(),
            tf_physics::Settings {
                moves: tf_physics::Moves::PushedByPhysics,
                ..Default::default()
            },
        );
        let before = scene_bytes(&a);
        let camera = a.camera.clone();
        let history = a.history.can_undo();
        a.start_play();
        assert!(a.playing());
        for _ in 0..180 {
            let s = a.play.session.as_mut().unwrap();
            s.game.frame(
                1.0 / 60.0,
                &Actions {
                    moving: Vec2::Y,
                    ..Default::default()
                },
                &[],
            );
            a.scatter.play_poses = Some(
                s.game
                    .world
                    .moving()
                    .map(|(id, pose, scale)| (id, (pose, scale)))
                    .collect(),
            );
            a.camera.position = s.game.world.view().eye;
        }
        assert!(a.scatter.play_poses.as_ref().unwrap().contains_key(&rock));
        a.stop_play(None);
        assert!(!a.playing());
        assert!(a.scatter.play_poses.is_none());
        assert_eq!(
            scene_bytes(&a),
            before,
            "the scene file is byte for byte the same"
        );
        assert_eq!(
            a.camera.position, camera.position,
            "the editor's view is back"
        );
        assert_eq!(a.history.can_undo(), history, "nothing went into History");
    }

    #[test]
    fn play_takes_solid_things_and_leaves_walk_through_ones() {
        let mut a = editor();
        let pine = place(&mut a, "builtin:pine_tree", 20.0, 20.0);
        let bush = place(&mut a, "builtin:bush", 25.0, 20.0);
        let scene = a.play_scene();
        assert!(
            scene
                .things
                .iter()
                .any(|t| t.id == pine && t.shape.is_some())
        );
        assert!(!scene.things.iter().any(|t| t.id == bush));
        assert_eq!(scene.ground.width, a.terrain.width());
        assert_eq!(
            scene.start,
            a.character_home().position,
            "first-person starts at the player"
        );
    }

    #[test]
    fn play_from_a_mode_without_a_view_plays_from_scene_and_comes_back() {
        let mut a = editor();
        a.mode = Mode::Sound;
        a.start_play();
        assert!(a.playing());
        assert_eq!(a.mode, Mode::Scene);
        assert!(a.message.contains("goes back to Sound"), "{}", a.message);
        a.toggle_play_mode(None);
        assert!(!a.playing());
        assert_eq!(a.mode, Mode::Sound);
        // From a mode with a view, Stop stays put.
        a.mode = Mode::Terrain;
        a.toggle_play_mode(None);
        a.toggle_play_mode(None);
        assert_eq!(a.mode, Mode::Terrain);
    }

    #[test]
    fn play_keeps_a_waiting_terrain_change() {
        let mut a = editor();
        a.mode = Mode::Terrain;
        let before = a.terrain.clone();
        let mut hills = tf_terrain::Heightmap::flat(a.terrain.width(), a.terrain.depth(), 1.0);
        tf_terrain::add_hills(&mut hills, 7, crate::app::HILL_HEIGHT);
        a.preview_new_terrain("Made a new hilly terrain", "", hills, false);
        assert!(a.preview.is_some());
        a.start_play();
        assert!(a.playing());
        a.stop_play(None);
        assert!(a.terrain != before, "the new terrain was kept");
        assert!(
            a.notices
                .iter()
                .any(|n| n.contains("Kept the waiting change"))
        );
        a.undo();
        assert!(a.terrain == before, "Ctrl+Z takes it back");
    }

    #[test]
    fn a_model_hidden_for_editing_still_plays() {
        let mut a = editor();
        a.add_shape("Crate", tf_model::Primitive::Cube { size: 1.0 });
        let id = a.models.doc.active.unwrap();
        a.physics.by_key.insert(
            crate::physics_ui::model_key(id),
            tf_physics::Settings {
                moves: tf_physics::Moves::PushedByPhysics,
                ..Default::default()
            },
        );
        a.set_thing_shown(crate::things::Thing::Model(id), false);
        assert!(a.models.world_meshes().is_empty(), "hidden in the 3D view");
        a.start_play();
        let s = a.play.session.as_ref().expect("playing");
        assert!(s.game.world.pose(MODEL_BIT | id).is_some(), "but in Play");
        a.stop_play(None);
        assert!(
            !a.thing_shown(crate::things::Thing::Model(id)),
            "still hidden after"
        );
    }

    #[test]
    fn a_model_set_to_pushed_by_physics_falls_and_is_drawn_where_it_is() {
        let mut a = editor();
        a.add_shape(
            "Ball",
            tf_model::Primitive::IcoSphere {
                radius: 0.5,
                subdivisions: 1,
            },
        );
        let id = a.models.doc.active.unwrap();
        // Lift it 3 m off the ground, so gravity has somewhere to take it.
        let start = a.models.doc.list.models[0].transform.translation;
        a.models.doc.list.models[0].transform.translation = start + Vec3::Y * 3.0;
        a.models.generation += 1;
        a.physics.by_key.insert(
            crate::physics_ui::model_key(id),
            tf_physics::Settings {
                moves: tf_physics::Moves::PushedByPhysics,
                ..Default::default()
            },
        );
        let before = scene_bytes(&a);
        a.start_play();
        for _ in 0..120 {
            let s = a.play.session.as_mut().unwrap();
            s.game.frame(1.0 / 60.0, &Actions::default(), &[]);
        }
        let s = a.play.session.as_ref().unwrap();
        let pose = s.game.world.pose(MODEL_BIT | id).expect("in play");
        // Its base started 2.5 m up (3 m lifted, less the 0.5 m radius).
        assert!(
            pose.position.y < start.y + 0.5,
            "fell: its base is at {} after starting at {}",
            pose.position,
            start + Vec3::Y * 2.5
        );
        a.show_play_models();
        let m = a.models.play_poses.as_ref().expect("drawn from play")[&id];
        let centre = start + Vec3::Y * 3.5;
        let now = m.transform_point3(centre);
        assert!(now.y < centre.y - 2.0, "drawn where it fell: {now}");
        a.stop_play(None);
        assert!(a.models.play_poses.is_none());
        assert_eq!(scene_bytes(&a), before, "the scene file is unchanged");
    }

    #[test]
    fn game_rules_move_a_model_that_physics_pushes() {
        use tf_logic::{Behaviour, LogicNode, Op, Value};
        let mut a = editor();
        a.add_shape(
            "Ball",
            tf_model::Primitive::IcoSphere {
                radius: 0.5,
                subdivisions: 1,
            },
        );
        let id = a.models.doc.active.unwrap();
        let key = crate::physics_ui::model_key(id);
        a.physics.by_key.insert(
            key.clone(),
            tf_physics::Settings {
                moves: tf_physics::Moves::PushedByPhysics,
                ..Default::default()
            },
        );
        // Every step, Move this thing 5 m across: the rules are on the ball.
        let mut rules = Behaviour::new("Roll");
        let every = rules.graph.add(LogicNode::new(Op::EveryStep), [0.0, 0.0]);
        let mut mv = LogicNode::new(Op::MoveBy);
        mv.values[2] = Some(Value::Position([5.0, 0.0, 0.0]));
        let mv = rules.graph.add(mv, [200.0, 0.0]);
        rules
            .graph
            .connect(
                tf_graph::OutPin {
                    node: every,
                    pin: 0,
                },
                tf_graph::InPin { node: mv, pin: 0 },
            )
            .unwrap();
        a.logic.behaviours.insert(key, vec![rules]);
        a.start_play();
        for _ in 0..10 {
            let s = a.play.session.as_mut().unwrap();
            s.game.step_once(&Actions::default());
        }
        let s = a.play.session.as_ref().unwrap();
        assert!(s.game.error().is_none(), "{:?}", s.game.error());
        a.show_play_models();
        let m = a.models.play_poses.as_ref().expect("drawn from play")[&id];
        let centre = a.models.doc.list.models[0].transform.translation;
        let moved = m.transform_point3(centre) - centre;
        // Drawing is smoothed between steps, so it may show the step before.
        assert!(
            (44.0..=51.0).contains(&moved.x),
            "drawn 5 m further each step: moved {moved}"
        );
    }

    #[test]
    fn saved_values_last_from_one_play_to_the_next() {
        use tf_graph::{InPin, OutPin};
        use tf_logic::{Behaviour, LogicNode, Op, SavedValue, Value};
        let dir = std::env::temp_dir().join(format!("tf_saved_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = editor();
        a.play.saved_dir = Some(dir.clone());
        // When play starts: PlayerPrefs.SetInt("plays", PlayerPrefs.GetInt("plays", 0) + 1).
        let mut rules = Behaviour::new("Counter");
        let g = &mut rules.graph;
        let start = g.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
        let mut load = LogicNode::new(Op::LoadInt);
        load.values[0] = Some(Value::Text("plays".into()));
        load.values[1] = Some(Value::Int(0));
        let load = g.add(load, [0.0, 0.0]);
        let mut plus = LogicNode::new(Op::Add);
        plus.values[1] = Some(Value::Int(1));
        let plus = g.add(plus, [0.0, 0.0]);
        let mut save = LogicNode::new(Op::SaveInt);
        save.values[1] = Some(Value::Text("plays".into()));
        let save = g.add(save, [0.0, 0.0]);
        let mut link = |a, ap, b, bp| {
            g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
                .unwrap();
        };
        link(start, 0, save, 0);
        link(load, 0, plus, 0);
        link(plus, 0, save, 2);
        a.logic
            .behaviours
            .insert(tf_logic::SCENE.into(), vec![rules]);
        for _ in 0..2 {
            a.start_play();
            let s = a.play.session.as_mut().unwrap();
            s.game.step_once(&Actions::default());
            assert!(s.game.error().is_none(), "{:?}", s.game.error());
            a.stop_play(None);
        }
        let file = dir.join("My game.json");
        let saved: tf_logic::SavedValues =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(saved.get("plays"), Some(&SavedValue::Int(2)));
    }

    #[test]
    fn a_looping_sound_plays_until_play_stops() {
        use tf_graph::{InPin, OutPin};
        use tf_logic::{Behaviour, Field, LogicNode, Op, PinKind};
        let mut a = editor();
        let beep = tf_sound::SoundData::from_mono(&[0.0, 0.5, -0.5, 0.25]);
        a.sound.store.insert(
            "engine.wav",
            tf_sound::wav_bytes(&beep.frames, tf_sound::Channels::Mono),
        );
        // When play starts: PlaySoundLooping("Engine").
        // Every step: on = IsSoundPlaying("Engine"); ShowText($"{on}").
        let mut rules = Behaviour::new("Music");
        rules.fields = vec![Field::new("on", PinKind::YesNo)];
        let g = &mut rules.graph;
        let start = g.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
        let mut looped = LogicNode::new(Op::PlaySoundLooping);
        looped.name = "Engine".into();
        let looped = g.add(looped, [0.0, 0.0]);
        let every = g.add(LogicNode::new(Op::EveryStep), [0.0, 0.0]);
        let mut playing = LogicNode::new(Op::IsSoundPlaying);
        playing.name = "Engine".into();
        let playing = g.add(playing, [0.0, 0.0]);
        let mut set = LogicNode::new(Op::SetVariable);
        set.name = "on".into();
        let set = g.add(set, [0.0, 0.0]);
        let show = g.add(LogicNode::new(Op::ShowText), [0.0, 0.0]);
        let mut text = LogicNode::new(Op::TextWithValues);
        text.name = "{on}".into();
        let text = g.add(text, [0.0, 0.0]);
        let mut link = |a, ap, b, bp| {
            g.connect(OutPin { node: a, pin: ap }, InPin { node: b, pin: bp })
                .unwrap();
        };
        link(start, 0, looped, 0);
        link(every, 0, set, 0);
        link(playing, 0, set, 1);
        link(set, 0, show, 0);
        link(text, 0, show, 1);
        a.logic
            .behaviours
            .insert(tf_logic::SCENE.into(), vec![rules]);
        a.start_play();
        let step = |a: &mut EditorApp| {
            let s = a.play.session.as_mut().unwrap();
            s.game.step_once(&Actions::default());
            assert!(s.game.error().is_none(), "{:?}", s.game.error());
            let sounds = s.game.take_sounds();
            a.play_rule_sounds(sounds);
        };
        step(&mut a);
        let id = a.play.session.as_ref().unwrap().voices[0].id;
        assert_eq!(a.sound.with_mixer(|m| m.is_playing(id)), Some(true));
        step(&mut a);
        let s = a.play.session.as_ref().unwrap();
        assert_eq!(s.game.shown_text(), Some("True"));
        a.stop_play(None);
        assert_eq!(a.sound.with_mixer(|m| m.is_playing(id)), Some(false));
    }

    fn walk_ahead(a: &mut EditorApp, steps: usize) {
        for _ in 0..steps {
            let s = a.play.session.as_mut().unwrap();
            s.game.frame(
                1.0 / 60.0,
                &Actions {
                    moving: Vec2::Y,
                    ..Default::default()
                },
                &[],
            );
            a.show_walking_character(1.0 / 60.0);
        }
    }

    #[test]
    fn play_clip_plays_the_characters_clip_until_it_ends() {
        use tf_logic::{Behaviour, LogicNode, Op};
        let mut a = editor();
        let mut hero = stand_in_person();
        hero.name = "Hero".into();
        let loco = tf_anim::locomotion::Locomotion::for_character(&hero).unwrap();
        let mut wave = loco.clip(tf_anim::locomotion::Gait::Jump).clone();
        wave.name = "Wave".into();
        wave.looping = false;
        hero.clips.push(wave);
        a.chars.doc.character = Some(std::sync::Arc::new(hero));
        a.play.player.kind = PlayerKind::ThirdPerson;
        // When play starts: PlayClip("Wave").
        let mut rules = Behaviour::new("Waver");
        let start = rules.graph.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
        let mut play = LogicNode::new(Op::PlayClip);
        play.name = "Wave".into();
        let play = rules.graph.add(play, [0.0, 0.0]);
        rules
            .graph
            .connect(
                tf_graph::OutPin {
                    node: start,
                    pin: 0,
                },
                tf_graph::InPin { node: play, pin: 0 },
            )
            .unwrap();
        a.logic
            .behaviours
            .insert(tf_logic::SCENE.into(), vec![rules]);
        a.start_play();
        a.play
            .session
            .as_mut()
            .unwrap()
            .game
            .step_once(&Actions::default());
        a.play_rule_animations();
        let playing = |a: &EditorApp| {
            let w = a.play.session.as_ref().unwrap().walker.as_ref().unwrap();
            w.animator.as_ref().unwrap().playing().map(str::to_owned)
        };
        assert_eq!(playing(&a).as_deref(), Some("Wave"));
        // A few seconds of frames: the clip ends and the walking comes back.
        for _ in 0..240 {
            a.show_walking_character(1.0 / 60.0);
            a.play_rule_animations();
        }
        assert_eq!(playing(&a), None);
        assert!(
            a.notices.iter().all(|n| !n.contains("no clip")),
            "{:?}",
            a.notices
        );
    }

    #[test]
    fn play_effect_runs_the_scenes_effect_where_its_thing_is() {
        use tf_logic::{Behaviour, LogicNode, Op};
        let mut a = editor();
        a.fx.effect = tf_fx::Preset::Sparks.effect();
        // One burst, not repeating: it ends by itself.
        a.fx.effect.repeats = false;
        let name = a.fx.effect.name.clone();
        // When play starts: PlayEffect(<the scene's effect>, Player, offset).
        let mut rules = Behaviour::new("Sparker");
        let start = rules.graph.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
        let mut play = LogicNode::new(Op::PlayEffect);
        play.name = name;
        play.values[2] = Some(tf_logic::Value::Position([0.0, 2.0, 0.0]));
        let play = rules.graph.add(play, [0.0, 0.0]);
        let player = rules.graph.add(LogicNode::new(Op::ThePlayer), [0.0, 0.0]);
        let link = |b: &mut Behaviour, x, xp, y, yp| {
            b.graph
                .connect(
                    tf_graph::OutPin { node: x, pin: xp },
                    tf_graph::InPin { node: y, pin: yp },
                )
                .unwrap();
        };
        link(&mut rules, start, 0, play, 0);
        link(&mut rules, player, 0, play, 1);
        a.logic
            .behaviours
            .insert(tf_logic::SCENE.into(), vec![rules]);
        a.start_play();
        a.play
            .session
            .as_mut()
            .unwrap()
            .game
            .step_once(&Actions::default());
        a.play_rule_effects(0.3);
        let s = a.play.session.as_ref().unwrap();
        assert_eq!(s.effects.len(), 1, "{:?}", a.notices);
        let r = &s.effects[0];
        let at = s.game.world.player_position() + Vec3::Y * 2.0;
        assert!(r.at.distance(at) < 1e-3);
        assert!(!r.sim.particles.is_empty(), "sparks fly");
        // It ends by itself once its particles are gone.
        for _ in 0..600 {
            a.play_rule_effects(0.05);
        }
        assert!(a.play.session.as_ref().unwrap().effects.is_empty());
    }

    #[test]
    fn third_person_walks_as_the_character_and_leaves_it_where_it_was() {
        let mut a = editor();
        let mut hero = stand_in_person();
        hero.name = "Hero".into();
        let height = hero.height();
        a.chars.doc.character = Some(std::sync::Arc::new(hero));
        let ground = a.terrain.sample(20.0, 20.0);
        a.chars.doc.place = Some(crate::characters::CharacterPlace {
            position: Vec3::new(20.0, ground, 20.0),
            turn: 90.0,
            size: 1.5,
        });
        a.play.player.kind = PlayerKind::ThirdPerson;
        let before = scene_bytes(&a);
        let home = a.character_placement();
        a.start_play();
        assert!(a.playing());
        let s = a.play.session.as_ref().unwrap();
        assert!((s.game.world.player_settings().walker.height - height * 1.5).abs() < 1e-3);
        let m = s.game.world.player_motion().unwrap();
        assert!(
            m.feet.distance(Vec3::new(20.0, ground, 20.0)) < 0.1,
            "starts where it stands"
        );
        assert!(
            a.notices
                .iter()
                .any(|n| n.contains("Hero has no") && n.contains("simple ones")),
            "says which clips were made: {:?}",
            a.notices
        );
        walk_ahead(&mut a, 90);
        let shown = a.chars.play.clone().expect("drawn by play");
        assert!(shown.stand_in.is_none());
        assert!(shown.pose.is_some(), "animated");
        assert!(
            shown.place.position.distance(Vec3::new(20.0, ground, 20.0)) > 2.0,
            "walked"
        );
        assert_eq!(shown.place.size, 1.5);
        assert_eq!(
            a.character_placement(),
            crate::characters::place_matrix(&shown.place)
        );
        a.stop_play(None);
        assert!(a.chars.play.is_none());
        assert_eq!(a.character_placement(), home, "back where it stood");
        assert_eq!(scene_bytes(&a), before, "the scene file is unchanged");
    }

    #[test]
    fn a_new_scene_walks_and_animates_by_the_players_boxes() {
        let mut a = editor();
        assert!(
            !a.logic.behaviours.contains_key(tf_logic::PLAYER),
            "a scene from before keeps the built-in code"
        );
        a.new_scene();
        let names: Vec<String> = a.logic.behaviours[tf_logic::PLAYER]
            .iter()
            .map(|b| b.name.clone())
            .collect();
        assert_eq!(names, ["Player movement", "Player animation"]);
        assert!(!a.has_unsaved_changes(), "a new scene isn't a change");
        a.play.player.kind = PlayerKind::ThirdPerson;
        a.start_play();
        let start = a.play.session.as_ref().unwrap().game.world.feet().unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..90 {
            let keys = if i == 0 {
                vec![tf_logic::KeyChange::Pressed("W".into())]
            } else {
                Vec::new()
            };
            let s = a.play.session.as_mut().unwrap();
            let f = s.game.frame(1.0 / 60.0, &Actions::default(), &keys);
            assert!(f.error.is_none(), "{:?}", f.error);
            seen.insert(s.game.animation().unwrap().name.clone());
            a.show_walking_character(1.0 / 60.0);
        }
        let s = a.play.session.as_ref().unwrap();
        assert!(s.game.world.player_driven());
        assert!(
            s.game.world.feet().unwrap().distance(start) > 2.0,
            "W walks it by the boxes"
        );
        assert!(seen.contains("Walk"), "the boxes played Walk: {seen:?}");
        assert!(a.chars.play.clone().unwrap().pose.is_some(), "animated");
        a.stop_play(None);
    }

    #[test]
    fn show_as_boxes_puts_the_players_code_on_an_older_scene() {
        let mut a = editor();
        a.show_player_code();
        a.flush_logic_edits();
        assert!(a.history.can_undo(), "one step in History");
        assert_eq!(a.logic.behaviours[tf_logic::PLAYER].len(), 2);
        assert_eq!(a.logic.owner.as_deref(), Some(tf_logic::PLAYER));
        a.show_player_code();
        assert_eq!(a.logic.behaviours[tf_logic::PLAYER].len(), 2, "only once");
        assert!(
            a.logic_owners().iter().any(|o| o.name == "The player"),
            "listed under Game rules on"
        );
    }

    #[test]
    fn third_person_without_a_character_has_a_stand_in() {
        let mut a = editor();
        a.play.player.kind = PlayerKind::ThirdPerson;
        a.start_play();
        assert!(a.playing());
        walk_ahead(&mut a, 10);
        let shown = a.chars.play.clone().unwrap();
        assert!(shown.stand_in.is_some());
        assert!(a.chars.shown().is_some(), "something to draw");
        assert!(
            a.notices
                .iter()
                .any(|n| n.contains("practice person stands in"))
        );
        a.stop_play(None);
        assert!(a.chars.shown().is_none());
    }
}
